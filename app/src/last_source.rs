//! The source played last for each film and episode is kept in the account, so that Continue Watching
//! opens it on any device. The web player and the other apps write and read the same thing.

use crate::{AppModel, accounts::ask_current};
use core_env::DesktopEnv;
use serde_json::{Value, json};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use stremio_core::{
    deep_links::StreamDeepLinks,
    models::player::Selected,
    runtime::Runtime,
    types::{
        profile::Settings,
        resource::{Stream, StreamSource},
    },
};

/// The app opens what this computer remembers when the server takes longer.
const TIMEOUT: Duration = Duration::from_secs(3);

static SAVED: Mutex<Option<(String, String)>> = Mutex::new(None);

/// What identifies a source in every app: the file of a torrent, or the address.
fn source_id(stream: &Stream) -> Option<String> {
    match &stream.source {
        StreamSource::Torrent { info_hash, file_idx, .. } => {
            let index = file_idx.map(|index| index.to_string()).unwrap_or_default();
            Some(format!("{}:{index}", hex::encode(info_hash)))
        }
        StreamSource::Url { url } => Some(url.to_string()),
        _ => None,
    }
}

/// The body of the request, without the key of the account. `None` for a channel, and for what was
/// opened without a title.
fn body(selected: &Selected) -> Option<(String, Value)> {
    let (stream, stream_request, meta_request) =
        (&selected.stream, selected.stream_request.as_ref()?, selected.meta_request.as_ref()?);
    if meta_request.path.r#type == "tv" {
        return None;
    }
    // The settings only matter for the external player.
    let links = StreamDeepLinks::from((stream, stream_request, meta_request, None, &Settings::default()));
    let link = links.player.split_once("/player/")?.1.to_owned();
    let source = json!({
        "link": link,
        "sourceId": source_id(stream),
        "addon": stream_request.base,
        "name": stream.name,
        "description": stream.description,
        "fileName": stream.behavior_hints.filename,
    });
    Some((stream_request.path.id.clone(), source))
}

/// Keeps the source that is opened in the player, once.
pub fn save(key: Option<String>, selected: &Selected) {
    let (Some(key), Some((video_id, source))) = (key, body(selected)) else { return };
    let link = source["link"].as_str().unwrap_or_default().to_owned();
    let this = (format!("{key}/{video_id}"), link);
    {
        let mut saved = SAVED.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if saved.as_ref() == Some(&this) {
            return;
        }
        *saved = Some(this);
    }
    tokio::spawn(async move {
        let request = json!({ "authKey": key, "videoId": video_id, "source": source });
        if let Err(error) = ask_current("saveLastSource", request).await {
            tracing::warn!(%error, "the last source was not saved in the account");
        }
    });
}

/// The player is closed: the same source is saved again the next time.
pub fn closed() {
    SAVED.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).take();
}

/// The link of the source played last on any device.
pub async fn find(runtime: &Arc<Runtime<DesktopEnv, AppModel>>, video_id: &str) -> Option<String> {
    let key = runtime.model().ok()?.ctx.profile.auth.as_ref()?.key.0.clone();
    let request = json!({ "authKey": key, "videoId": video_id });
    let answer = tokio::time::timeout(TIMEOUT, ask_current("getLastSource", request)).await.ok()?.ok()?;
    answer["source"]["link"].as_str().map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use stremio_core::types::addon::{ResourcePath, ResourceRequest};

    fn selected(media_type: &str) -> Selected {
        let request = |resource: &str, id: &str| {
            ResourceRequest::new(
                "https://addon.test/manifest.json".parse().unwrap(),
                ResourcePath::without_extra(resource, media_type, id),
            )
        };
        let stream = json!({ "infoHash": "0123456789ABCDEF0123456789abcdef01234567", "fileIdx": 2, "name": "Film" });
        Selected {
            stream: serde_json::from_value(stream).unwrap(),
            stream_request: Some(request("stream", "tt1:1:2")),
            meta_request: Some(request("meta", "tt1")),
            subtitles_path: None,
        }
    }

    #[test]
    fn the_link_is_the_one_of_the_web_player() {
        let (video, source) = body(&selected("series")).unwrap();
        assert_eq!(video, "tt1:1:2");
        assert_eq!(source["sourceId"], "0123456789abcdef0123456789abcdef01234567:2");
        let link = source["link"].as_str().unwrap();
        assert_eq!(link.split('/').count(), 6);
        assert!(link.ends_with("/series/tt1/tt1%3A1%3A2"));
        assert!(crate::deep_link::player_from_link(link, "tt1:1:2").is_some());
        assert!(crate::deep_link::player_from_link(link, "tt1:1:3").is_none());
    }

    #[test]
    fn a_channel_is_not_kept() {
        assert!(body(&selected("tv")).is_none());
    }
}
