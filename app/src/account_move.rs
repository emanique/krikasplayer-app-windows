//! Whoever goes on to another server can take the library, the positions, the add-ons and the
//! profiles along. Nothing changes on the server that is left.

use crate::{
    Access, MainWindow,
    accounts::{self, AskError, ask, with_access},
    i18n::{tr, tr_with},
};
use anyhow::Context as _;
use core_env::servers;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use slint::ComponentHandle;
use std::{collections::HashMap, path::Path, sync::Mutex, time::Duration};
use url::Url;

const PREVIOUS_SETTING: &str = "account_move_previous";
const ANSWERS_SETTING: &str = "account_move_answers";
const TIMEOUT: Duration = Duration::from_secs(8);
const IMPORT_TIMEOUT: Duration = Duration::from_secs(60);

/// What an account has on the server at `from`. The main profile comes first.
#[derive(Clone)]
struct Offer {
    from: Url,
    to: Url,
    people: Vec<Person>,
}

/// One profile. `data` has its library and add-ons, as in an exported file. With a PIN it stays,
/// and `data` is empty.
#[derive(Clone)]
struct Person {
    id: String,
    name: String,
    avatar: Option<i64>,
    has_pin: bool,
    items: usize,
    data: Vec<Value>,
}

static OFFER: Mutex<Option<Offer>> = Mutex::new(None);

fn host(url: &str) -> String {
    servers::host_of(url).unwrap_or_default()
}

fn local() -> Url {
    Url::parse("http://127.0.0.1:11470/").expect("a valid address")
}

pub(crate) fn install(ui: &MainWindow) {
    let access = ui.global::<Access>();
    access.on_bring(|| {
        let offer = OFFER.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone();
        let Some(offer) = offer else { return };
        tokio::spawn(async move {
            match bring(&offer).await {
                Ok(()) => {
                    answered(&offer, true).await;
                    with_access(|access| {
                        access.set_offer_busy(false);
                        access.set_offer_open(false);
                    });
                    accounts::reload().await;
                }
                Err(error) => {
                    tracing::warn!(%error, "the account was not brought");
                    with_access(move |access| {
                        access.set_offer_busy(false);
                        access.set_offer_error(error.to_string().into());
                    });
                }
            }
        });
    });
    access.on_leave_behind(|| {
        let offer = OFFER.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).take();
        if let Some(offer) = offer {
            tokio::spawn(async move { answered(&offer, false).await });
        }
    });
}

async fn answers() -> HashMap<String, bool> {
    let saved = crate::db::get_setting(ANSWERS_SETTING).await.ok().flatten();
    saved.and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

async fn save_answers(answers: &HashMap<String, bool>) {
    let _ = crate::db::set_setting(ANSWERS_SETTING, &serde_json::to_string(answers).unwrap_or_default()).await;
}

/// `server` is being left for another one. Who said "not now" is asked again.
pub(crate) async fn leaving(server: &Url) {
    let _ = crate::db::set_setting(PREVIOUS_SETTING, server.as_str()).await;
    let mut answers = answers().await;
    answers.retain(|_, is_brought| *is_brought);
    save_answers(&answers).await;
    OFFER.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).take();
    with_access(|access| access.set_offer_open(false));
}

fn answer_name(offer: &Offer) -> String {
    format!("{}:{}", host(offer.to.as_str()), offer.people.first().map_or("", |person| person.id.as_str()))
}

async fn answered(offer: &Offer, is_brought: bool) {
    let mut answers = answers().await;
    answers.insert(answer_name(offer), is_brought);
    save_answers(&answers).await;
}

/// The main account that went in the server at `to` can receive what the person had before.
pub(crate) async fn check(to: Url, key: String) {
    let user = match ask(&to, "getUser", json!({ "authKey": key }), TIMEOUT).await {
        Ok(user) if user["parent_id"].is_null() => user,
        _ => return,
    };
    let previous = crate::db::get_setting(PREVIOUS_SETTING).await.ok().flatten();
    let mut sources: Vec<Url> = previous.and_then(|url| Url::parse(&url).ok()).into_iter().collect();
    sources.push(local());
    let answers = answers().await;
    let mut seen = vec![host(to.as_str())];
    for from in sources {
        let name = host(from.as_str());
        if seen.contains(&name) {
            continue;
        }
        seen.push(name);
        let people = if crate::local_server::is_local(&from) {
            of_this_computer(&from).await
        } else {
            of_server(&from).await.unwrap_or_default()
        };
        let offer = Offer { from, to: to.clone(), people };
        if !offer.people.iter().any(|person| person.items > 0) || answers.contains_key(&answer_name(&offer)) {
            continue;
        }
        let Ok(library) = library_of(&to, &key).await else { return };
        if has_news(&offer, &library, &profile_names(&user)) {
            show(offer);
        }
        return;
    }
}

fn show(offer: Offer) {
    let text = describe(&offer);
    *OFFER.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(offer);
    with_access(move |access| {
        access.set_offer_text(text.into());
        access.set_offer_error("".into());
        access.set_offer_busy(false);
        access.set_offer_open(true);
    });
}

fn describe(offer: &Offer) -> String {
    let from = if crate::local_server::is_local(&offer.from) {
        tr("on this device")
    } else {
        tr_with("on the server %s", &[&host(offer.from.as_str())])
    };
    let names = |has_pin: bool| {
        let names: Vec<&str> = offer.people.iter().skip(1).filter(|p| p.has_pin == has_pin).map(|p| p.name.as_str()).collect();
        names.join(", ")
    };
    let items: usize = offer.people.iter().map(|person| person.items).sum();
    let mut text = tr_with("The account you had %s has %s titles in its library. ", &[&from, &items.to_string()]);
    text.push_str(&tr("They can be added to this account, with where you stopped and your add-ons. "));
    let (open, locked) = (names(false), names(true));
    if !open.is_empty() {
        text.push_str(&tr_with("Its profiles come too: %s. ", &[&open]));
    }
    if !locked.is_empty() {
        text.push_str(&tr_with("With a PIN, these stay there: %s. ", &[&locked]));
    }
    text.push_str(&tr("Nothing is erased on either side."));
    text
}

async fn library_of(server: &Url, key: &str) -> Result<Vec<Value>, AskError> {
    let body = json!({ "authKey": key, "collection": "libraryItem", "all": true });
    Ok(ask(server, "datastoreGet", body, TIMEOUT).await?.as_array().cloned().unwrap_or_default())
}

/// Read from the files: that server is off while another one is in use.
async fn of_this_computer(from: &Url) -> Vec<Person> {
    let key = accounts::saved_key(from).await;
    let folder = crate::paths::get().streaming_server().join("accounts");
    tokio::task::spawn_blocking(move || {
        let content = |name: &str| std::fs::read_to_string(Path::new(&folder).join(name)).ok();
        let index = content("index.json").and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
        read_files(&index, key.as_deref(), |id| serde_json::from_str(&content(&format!("{id}.json"))?).ok())
    })
    .await
    .unwrap_or_default()
}

/// `index` and `belongings` are files of the server (accounts.rs), and `key` the session of this
/// computer.
fn read_files(index: &Value, key: Option<&str>, belongings: impl Fn(&str) -> Option<Value>) -> Vec<Person> {
    let empty = Map::new();
    let users = index["users"].as_object().unwrap_or(&empty);
    let current = key.and_then(|key| {
        let session: String = Sha256::digest(key.as_bytes()).iter().map(|byte| format!("{byte:02x}")).collect();
        users.get(index["sessions"][session.as_str()].as_str()?)
    });
    let main = match current {
        Some(current) => Some(current["parent"].as_str().and_then(|parent| users.get(parent)).unwrap_or(current)),
        // Nobody is logged in: it is only clear whose it is with a single account.
        None => {
            let mut mains = users.values().filter(|user| user["parent"].is_null());
            mains.next().filter(|_| mains.next().is_none())
        }
    };
    let Some(main) = main else { return Vec::new() };
    let mut profiles: Vec<&Value> = users.values().filter(|user| user["parent"].is_string() && user["parent"] == main["id"]).collect();
    profiles.sort_by_key(|user| user["registered"].as_str().unwrap_or_default());
    std::iter::once(main)
        .chain(profiles)
        .enumerate()
        .map(|(position, user)| {
            let id = user["id"].as_str().unwrap_or_default();
            let has_pin = position > 0 && !user["pin"].is_null();
            let own = if has_pin { None } else { belongings(id) }.unwrap_or_default();
            let library: Vec<Value> = own["library"].as_object().map(|all| all.values().cloned().collect()).unwrap_or_default();
            let name = user["name"].as_str().filter(|name| !name.is_empty());
            let email = user["email"].as_str().unwrap_or_default();
            Person {
                id: id.to_owned(),
                name: name.unwrap_or_else(|| email.split('@').next().unwrap_or_default()).to_owned(),
                avatar: user["avatar"].as_i64(),
                has_pin,
                items: library.len(),
                data: data_of(library, own["addons"].as_array(), "127.0.0.1"),
            }
        })
        .collect()
}

/// With the session that this computer keeps there.
async fn of_server(from: &Url) -> Result<Vec<Person>, AskError> {
    let Some(key) = accounts::saved_key(from).await else { return Ok(Vec::new()) };
    let user = ask(from, "getUser", json!({ "authKey": key }), TIMEOUT).await?;
    let own_id = user["_id"].as_str().unwrap_or_default();
    let mut people = Vec::new();
    let empty = Map::new();
    let profiles = user["premiumPrefs"]["userProfiles"].as_object().unwrap_or(&empty);
    let mut ordered: Vec<(&String, &Value)> = profiles.iter().collect();
    ordered.sort_by_key(|(id, profile)| (id.as_str() != own_id, profile["name"].as_str().unwrap_or_default().to_lowercase()));
    for (id, profile) in ordered {
        let is_own = id == own_id;
        if !is_own && !user["parent_id"].is_null() {
            continue;
        }
        let has_pin = !is_own && profile["hasPin"] == true;
        let mut person = Person {
            id: id.clone(),
            name: profile["name"].as_str().unwrap_or_default().to_owned(),
            avatar: profile["avatar"].as_i64(),
            has_pin,
            items: 0,
            data: Vec::new(),
        };
        if !has_pin {
            let profile_key = if is_own { key.clone() } else { open_profile(from, &key, id).await? };
            let library = library_of(from, &profile_key).await?;
            let addons = ask(from, "addonCollectionGet", json!({ "authKey": profile_key }), TIMEOUT).await?;
            person.items = library.len();
            person.data = data_of(library, addons["addons"].as_array(), &host(from.as_str()));
            if !is_own {
                let _ = ask(from, "logout", json!({ "authKey": profile_key }), TIMEOUT).await;
            }
        }
        people.push(person);
    }
    Ok(people)
}

async fn open_profile(server: &Url, key: &str, id: &str) -> Result<String, AskError> {
    let opened = ask(server, "premiumPrefs/authenticateProfile", json!({ "authKey": key, "profileId": id, "pin": "" }), TIMEOUT).await?;
    opened["authKey"].as_str().map(str::to_owned).ok_or(AskError::Unreachable)
}

/// The add-ons of the server that is left, at `from`, stay with it: the new one brings its own.
fn data_of(library: Vec<Value>, addons: Option<&Vec<Value>>, from: &str) -> Vec<Value> {
    let is_left = |addon: &&Value| {
        let host = host(addon["transportUrl"].as_str().unwrap_or_default());
        host == "127.0.0.1" || host == from
    };
    let addons = addons.into_iter().flatten().filter(|addon| !is_left(addon)).cloned();
    library.into_iter().chain(addons).collect()
}

fn profile_names(user: &Value) -> Vec<String> {
    let profiles = user["premiumPrefs"]["userProfiles"].as_object();
    profiles.into_iter().flat_map(Map::values).filter_map(|profile| profile["name"].as_str().map(str::to_owned)).collect()
}

/// Something in the main profile that `library` does not have, or has older, or a profile that is
/// not among `names`. Who goes back to a server that already has everything is not asked.
fn has_news(offer: &Offer, library: &[Value], names: &[String]) -> bool {
    let changes = |items: &[Value]| -> HashMap<String, String> {
        items
            .iter()
            .filter_map(|item| Some((item["_id"].as_str()?.to_owned(), item["_mtime"].as_str().unwrap_or_default().to_owned())))
            .collect()
    };
    let known = changes(library);
    let Some((main, others)) = offer.people.split_first() else { return false };
    changes(&main.data).iter().any(|(id, changed)| known.get(id).is_none_or(|known| known < changed))
        || others.iter().any(|person| !person.has_pin && person.items > 0 && !names.contains(&person.name))
}

async fn bring(offer: &Offer) -> anyhow::Result<()> {
    let key = accounts::main_key().await.with_context(|| tr("Log in with the main account first"))?;
    let import = async |key: &str, person: &Person| {
        if person.data.is_empty() {
            return Ok(Value::Null);
        }
        ask(&offer.to, "importData", json!({ "authKey": key, "data": person.data }), IMPORT_TIMEOUT).await
    };
    let Some((main, others)) = offer.people.split_first() else { return Ok(()) };
    import(&key, main).await?;
    for person in others.iter().filter(|person| !person.has_pin) {
        let (id, has_pin) = match profile_named(&offer.to, &key, &person.name).await? {
            Some(found) => found,
            None => {
                let body = json!({ "authKey": key, "name": person.name, "cloneAddons": true, "canManageAddons": true, "avatar": person.avatar });
                ask(&offer.to, "premiumPrefs/createProfile", body, TIMEOUT).await?;
                profile_named(&offer.to, &key, &person.name)
                    .await?
                    .with_context(|| tr_with("The profile %s could not be made", &[&person.name]))?
            }
        };
        // One with a PIN is of somebody, who may not be who is here now.
        if has_pin {
            continue;
        }
        let own = open_profile(&offer.to, &key, &id).await?;
        import(&own, person).await?;
        let _ = ask(&offer.to, "logout", json!({ "authKey": own }), TIMEOUT).await;
    }
    Ok(())
}

async fn profile_named(server: &Url, key: &str, name: &str) -> Result<Option<(String, bool)>, AskError> {
    let user = ask(server, "getUser", json!({ "authKey": key }), TIMEOUT).await?;
    let main = user["_id"].as_str().unwrap_or_default();
    let name = name.trim().to_lowercase();
    let profiles = user["premiumPrefs"]["userProfiles"].as_object();
    Ok(profiles
        .into_iter()
        .flatten()
        .find(|(id, profile)| *id != main && profile["name"].as_str().is_some_and(|other| other.to_lowercase() == name))
        .map(|(id, profile)| (id.clone(), profile["hasPin"] == true)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, changed: &str) -> Value {
        json!({ "_id": id, "_mtime": changed, "state": {} })
    }

    fn belongings(id: &str) -> Option<Value> {
        Some(json!({
            "library": { format!("tt-{id}"): item(&format!("tt-{id}"), "2026-01-02") },
            "addons": [
                { "transportUrl": "http://127.0.0.1:11470/myplaylist/manifest.json", "manifest": {} },
                { "transportUrl": "https://addon.test/manifest.json", "manifest": {} },
            ],
        }))
    }

    fn index() -> Value {
        json!({
            "users": {
                "a": { "id": "a", "email": "ana@example.test", "registered": "1", "parent": null, "pin": null, "name": null },
                "b": { "id": "b", "email": "", "registered": "3", "parent": "a", "pin": "x", "name": "Closed" },
                "c": { "id": "c", "email": "", "registered": "2", "parent": "a", "pin": null, "name": "Child" },
            },
            "sessions": {},
        })
    }

    #[test]
    fn a_profile_with_a_pin_stays_closed() {
        let people = read_files(&index(), None, belongings);
        let seen: Vec<(&str, usize, usize)> = people.iter().map(|p| (p.name.as_str(), p.items, p.data.len())).collect();
        assert_eq!(seen, [("ana", 1, 2), ("Child", 1, 2), ("Closed", 0, 0)]);
    }

    #[test]
    fn with_two_accounts_only_the_one_in_use_is_read() {
        let mut index = index();
        index["users"]["d"] = json!({ "id": "d", "email": "rui@example.test", "parent": null });
        assert!(read_files(&index, None, belongings).is_empty());
        let session: String = Sha256::digest(b"key").iter().map(|byte| format!("{byte:02x}")).collect();
        index["sessions"][session] = json!("c");
        assert_eq!(read_files(&index, Some("key"), belongings)[0].name, "ana");
    }

    #[test]
    fn nothing_is_offered_when_everything_is_already_there() {
        let offer = Offer { from: local(), to: local(), people: read_files(&index(), None, belongings) };
        let names = ["Child".to_owned()];
        assert!(has_news(&offer, &[], &names));
        assert!(has_news(&offer, &[item("tt-a", "2026-01-01")], &names));
        assert!(has_news(&offer, &[item("tt-a", "2026-01-02")], &[]));
        assert!(!has_news(&offer, &[item("tt-a", "2026-01-02")], &names));
    }
}
