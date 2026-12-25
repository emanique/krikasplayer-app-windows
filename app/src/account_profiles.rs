//! Stremio account profiles (the same "premiumPrefs" profiles that the web player manages).
//!
//! The profiles live on the Stremio API, so every client of the account (web player,
//! apps, TV) sees the same list. Switching to a profile asks the API for that
//! profile's auth key and logs the core in with it; the master account key is kept
//! locally so the app can always get back to the master account.

use anyhow::{Context, Result, anyhow};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;

const API_URL: &str = "https://api.strem.io/api/";
const MASTER_KEY_SETTING: &str = "account_profiles_master_key";
pub const AVATAR_COUNT: i32 = 12;

pub fn avatar_url(index: i32) -> String {
    format!("https://www.stremio.com/images/avatars/avatar-{index}.png")
}

pub fn gravatar_url(hash: &str) -> String {
    format!("https://gravatar.com/avatar/{hash}?s=256&r=g&d=404")
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProfileData {
    name: Option<String>,
    has_pin: Option<bool>,
    can_manage_addons: Option<bool>,
    avatar: Option<i32>,
    gravatar: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AccountProfile {
    pub id: String,
    pub name: String,
    pub has_pin: bool,
    pub can_manage_addons: bool,
    pub avatar: Option<i32>,
    pub gravatar: Option<String>,
    pub is_master: bool,
    pub current: bool,
}

impl AccountProfile {
    pub fn image_url(&self) -> Option<String> {
        if let Some(index) = self.avatar.filter(|i| (0..AVATAR_COUNT).contains(i)) {
            return Some(avatar_url(index));
        }
        self.gravatar.as_deref().map(|g| {
            if g.starts_with("https://") { g.to_owned() } else { gravatar_url(g) }
        })
    }
}

#[derive(Debug, Clone)]
pub struct AccountProfiles {
    pub profiles: Vec<AccountProfile>,
    /// Id of the account that is logged in now.
    pub current_id: String,
    /// True when the logged-in user is the master account (not a sub-profile).
    pub current_is_master: bool,
}

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .unwrap_or_default()
}

async fn call(path: &str, body: Value) -> Result<Value> {
    let response: Value = client()
        .post(format!("{API_URL}{path}"))
        .json(&body)
        .send()
        .await
        .with_context(|| format!("Stremio API {path} request failed"))?
        .json()
        .await
        .with_context(|| format!("Stremio API {path} returned invalid JSON"))?;
    if let Some(result) = response.get("result") {
        return Ok(result.clone());
    }
    let message = response
        .pointer("/error/message")
        .and_then(Value::as_str)
        .unwrap_or("unknown error");
    Err(anyhow!("{message}"))
}

pub async fn stored_master_key() -> Option<String> {
    crate::db::get_setting(MASTER_KEY_SETTING).await.ok().flatten().filter(|k| !k.is_empty())
}

async fn store_master_key(key: &str) {
    if let Err(error) = crate::db::set_setting(MASTER_KEY_SETTING, key).await {
        tracing::warn!(%error, "could not store the master account key");
    }
}

pub async fn forget_master_key() {
    let _ = crate::db::set_setting(MASTER_KEY_SETTING, "").await;
}

/// The key used for managing profiles: the master key when we are inside a sub-profile,
/// otherwise the current key (which then is the master).
pub async fn management_key(current_key: &str, current_is_master: bool) -> String {
    if current_is_master {
        store_master_key(current_key).await;
        return current_key.to_owned();
    }
    stored_master_key().await.unwrap_or_else(|| current_key.to_owned())
}

/// Lists the account profiles. `current_key` is the auth key the app is logged in with.
pub async fn list(current_key: &str) -> Result<AccountProfiles> {
    let user = call("getUser", json!({ "type": "GetUser", "authKey": current_key })).await?;
    let current_id = user.get("_id").and_then(Value::as_str).unwrap_or_default().to_owned();
    let parent_id = user.get("parent_id").and_then(Value::as_str).map(str::to_owned);
    let current_is_master = parent_id.is_none();

    // A sub-profile only sees itself in its own user record, so read the list from the master.
    let owner = if current_is_master {
        store_master_key(current_key).await;
        user
    } else if let Some(master_key) = stored_master_key().await {
        call("getUser", json!({ "type": "GetUser", "authKey": master_key })).await.unwrap_or(user)
    } else {
        user
    };
    let master_id = owner.get("_id").and_then(Value::as_str).unwrap_or_default().to_owned();
    let map: HashMap<String, ProfileData> = owner
        .pointer("/premiumPrefs/userProfiles")
        .cloned()
        .map(serde_json::from_value)
        .transpose()
        .unwrap_or_default()
        .unwrap_or_default();

    let mut profiles: Vec<AccountProfile> = map
        .into_iter()
        .map(|(id, data)| AccountProfile {
            is_master: id == master_id,
            current: id == current_id,
            name: data.name.unwrap_or_else(|| "Profile".to_owned()),
            has_pin: data.has_pin.unwrap_or(false),
            can_manage_addons: data.can_manage_addons.unwrap_or(id == master_id),
            avatar: data.avatar,
            gravatar: data.gravatar,
            id,
        })
        .collect();
    if !profiles.iter().any(|p| p.is_master) && !master_id.is_empty() {
        let email = owner.get("email").and_then(Value::as_str).unwrap_or("Admin");
        profiles.push(AccountProfile {
            id: master_id.clone(),
            name: email.split('@').next().unwrap_or(email).to_owned(),
            has_pin: false,
            can_manage_addons: true,
            avatar: None,
            gravatar: None,
            is_master: true,
            current: master_id == current_id,
        });
    }
    // Decision: every profile shares the account add-ons, so sub-profiles may always manage them.
    if current_is_master {
        for p in profiles.iter_mut().filter(|p| !p.is_master && !p.can_manage_addons) {
            let ok = call("premiumPrefs/updateProfile", json!({
                "type": "UpdateProfile", "authKey": current_key, "profileId": p.id, "name": p.name,
                "canManageAddons": true, "avatar": p.avatar, "gravatarHash": p.gravatar,
            })).await.is_ok();
            if ok { p.can_manage_addons = true; }
        }
    }
    // Decision: all profiles share the master's add-ons. Copy the master's collection to each sub-profile.
    if current_is_master {
        if let Ok(collection) = call("addonCollectionGet", json!({ "type": "AddonCollectionGet", "authKey": current_key, "update": true })).await {
            if let Some(addons) = collection.get("addons").cloned().filter(|a| a.as_array().is_some_and(|v| !v.is_empty())) {
                for p in profiles.iter().filter(|p| !p.is_master) {
                    if let Err(error) = call("premiumPrefs/setProfileAddons", json!({
                        "type": "SetProfileAddons", "authKey": current_key, "profileId": p.id, "addons": addons,
                    })).await {
                        tracing::warn!(profile_id = %p.id, %error, "could not copy add-ons to profile");
                    }
                }
            }
        }
    }
    profiles.sort_by(|a, b| b.is_master.cmp(&a.is_master).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(AccountProfiles { profiles, current_id, current_is_master })
}

fn opt_pin(pin: &str) -> Value {
    if pin.is_empty() { Value::Null } else { json!(pin) }
}

pub async fn create(master_key: &str, name: &str, avatar: Option<i32>, pin: &str, can_manage_addons: bool) -> Result<()> {
    call("premiumPrefs/createProfile", json!({
        "type": "CreateProfile", "authKey": master_key, "name": name, "cloneAddons": true,
        "pin": opt_pin(pin), "canManageAddons": can_manage_addons, "avatar": avatar, "gravatarHash": null,
    })).await.map(|_| ())
}

pub async fn update(master_key: &str, profile_id: &str, name: &str, avatar: Option<i32>, pin: &str) -> Result<()> {
    call("premiumPrefs/updateProfile", json!({
        "type": "UpdateProfile", "authKey": master_key, "profileId": profile_id, "name": name,
        "pin": opt_pin(pin), "canManageAddons": true, "avatar": avatar, "gravatarHash": null,
    })).await.map(|_| ())
}

pub async fn delete(master_key: &str, profile_id: &str) -> Result<()> {
    call("premiumPrefs/deleteProfile", json!({
        "type": "DeleteProfile", "authKey": master_key, "profileId": profile_id,
    })).await.map(|_| ())
}

/// Returns the auth key to log in with for `profile_id`.
pub async fn authenticate(master_key: &str, profile_id: &str, pin: &str) -> Result<String> {
    let result = call("premiumPrefs/authenticateProfile", json!({
        "type": "AuthenticateProfile", "authKey": master_key, "profileId": profile_id, "pin": pin,
    })).await?;
    result.get("authKey").and_then(Value::as_str).map(str::to_owned)
        .ok_or_else(|| anyhow!("the API did not return a profile key"))
}

/// Downloads an avatar image into the app cache and returns the file path.
pub async fn cached_image(url: &str) -> Option<std::path::PathBuf> {
    let dir = std::env::temp_dir().join("stremio-native-avatars");
    let _ = tokio::fs::create_dir_all(&dir).await;
    let name: String = url.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    let ext = if url.contains(".png") { "png" } else { "jpg" };
    let path = dir.join(format!("{}.{ext}", &name[name.len().saturating_sub(80)..]));
    if tokio::fs::metadata(&path).await.is_ok() {
        return Some(path);
    }
    let bytes = client().get(url).send().await.ok()?.error_for_status().ok()?.bytes().await.ok()?;
    tokio::fs::write(&path, &bytes).await.ok()?;
    Some(path)
}
