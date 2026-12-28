//! Continue Watching opens the source that the server in use has in its cache, and between equals
//! the one opened last on that server by any device. A device remembers only its own last source:
//! it is opened when the server has nothing of the title.

use serde_json::Value;
use std::time::Duration;
use stremio_core::types::{
    resource::{Stream, StreamSource},
    streams::StreamsItem,
};
use url::Url;

const TIMEOUT: Duration = Duration::from_secs(4);

/// How much of a file the server has. The order matters: more is better.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Kept {
    Nothing,
    Part,
    All,
}

/// `list` is the answer of `/cache/list` and `files` the one of `/cache/{hash}/files`.
fn kept(list: &Value, files: &Value, hash: &str, index: u64) -> Kept {
    let file = files["files"]
        .as_array()
        .and_then(|all| all.iter().find(|file| file["idx"].as_u64() == Some(index)));
    let Some(file) = file.filter(|file| file["present"] == true) else {
        return Kept::Nothing;
    };
    let torrent_complete = list["items"].as_array().is_some_and(|all| {
        all.iter().any(|item| {
            item["infoHash"].as_str().is_some_and(|h| h.eq_ignore_ascii_case(hash))
                && item["progress"].as_f64().unwrap_or_default() >= 0.995
        })
    });
    if torrent_complete || file["central"]["complete"] == true { Kept::All } else { Kept::Part }
}

/// The source to open instead of `remembered`, when the server has more of it. With the same on
/// both sides the remembered one stays.
fn better(sources: &[(Value, Kept)], remembered: &str) -> Option<Value> {
    let is_remembered = |source: &Value| {
        source["infoHash"].as_str().is_some_and(|hash| hash.eq_ignore_ascii_case(remembered))
    };
    let own = sources
        .iter()
        .filter(|(source, _)| is_remembered(source))
        .map(|(_, kept)| *kept)
        .max()
        .unwrap_or(Kept::Nothing);
    let most = sources.iter().map(|(_, kept)| *kept).max()?;
    if most <= own {
        return None;
    }
    sources.iter().find(|(_, kept)| *kept == most).map(|(source, _)| source.clone())
}

fn address(server: &Url, path: &[&str]) -> Option<Url> {
    let mut url = server.clone();
    url.path_segments_mut().ok()?.pop_if_empty().extend(path);
    Some(url)
}

async fn get(client: &reqwest::Client, url: Url) -> Option<Value> {
    client.get(url).send().await.ok()?.error_for_status().ok()?.json().await.ok()
}

/// Source in the answer of `/myplaylist/resume`, unless it is the one `remembered`.
fn chosen(answer: &Value, remembered: &str) -> Option<Value> {
    let hash = answer["source"]["infoHash"].as_str()?;
    if hash.eq_ignore_ascii_case(remembered) {
        return None;
    }
    Some(serde_json::json!({ "name": "MyPlaylist", "infoHash": hash, "fileIdx": answer["source"]["fileIdx"] }))
}

async fn search(server: &Url, media_type: &str, video_id: &str, remembered: &str) -> Option<Value> {
    let client = core_env::servers::client_builder().timeout(TIMEOUT).build().ok()?;
    let id = format!("{video_id}.json");
    let mut resume = address(server, &["myplaylist", "resume", media_type, &id])?;
    if !remembered.is_empty() {
        resume.query_pairs_mut().append_pair("remembered", remembered);
    }
    if let Some(answer) = get(&client, resume).await {
        return chosen(&answer, remembered);
    }
    // Servers before /myplaylist/resume.
    let answer = get(&client, address(server, &["myplaylist", "stream", media_type, &id])?).await?;
    let sources = answer["streams"].as_array().filter(|all| !all.is_empty())?;
    let list = get(&client, address(server, &["cache", "list"])?).await?;
    let mut found = Vec::with_capacity(sources.len());
    for source in sources {
        let (Some(hash), Some(index)) = (source["infoHash"].as_str(), source["fileIdx"].as_u64()) else {
            continue;
        };
        let files = get(&client, address(server, &["cache", hash, "files"])?).await.unwrap_or_default();
        found.push((source.clone(), kept(&list, &files, hash, index)));
    }
    better(&found, remembered)
}

/// `item` with the source that `server` has in its cache, or as it is when there is nothing better
/// or the server does not answer in time.
pub async fn prefer_cached(server: Url, mut item: StreamsItem) -> StreamsItem {
    // Only a torrent is downloaded by the server.
    let StreamSource::Torrent { info_hash, .. } = &item.stream.source else {
        return item;
    };
    let remembered = hex::encode(info_hash);
    let source = tokio::time::timeout(TIMEOUT, search(&server, &item.r#type, &item.video_id, &remembered)).await.ok().flatten();
    let stream = source.and_then(|source| serde_json::from_value::<Stream>(source).ok());
    if let (Some(stream), Some(transport_url)) = (stream, address(&server, &["myplaylist", "manifest.json"])) {
        tracing::info!(remembered, "opening the source that is in the cache of the server");
        item.stream = stream;
        item.stream_transport_url = transport_url;
    }
    item
}

/// The source that `server` has of a title that this device has never opened.
pub async fn started_elsewhere(server: Url, media_type: String, meta_id: String, video_id: String) -> Option<StreamsItem> {
    if !meta_id.starts_with("tt") {
        return None;
    }
    let source = tokio::time::timeout(TIMEOUT, search(&server, &media_type, &video_id, "")).await.ok().flatten()?;
    serde_json::from_value(serde_json::json!({
        "stream": source,
        "type": media_type,
        "metaId": meta_id,
        "videoId": video_id,
        "metaTransportUrl": "https://v3-cinemeta.strem.io/manifest.json",
        "streamTransportUrl": address(&server, &["myplaylist", "manifest.json"])?,
        "state": null,
        "_mtime": "1970-01-01T00:00:00Z"
    }))
    .ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn source(hash: &str) -> Value {
        json!({ "infoHash": hash, "fileIdx": 0, "name": "MyPlaylist" })
    }

    #[test]
    fn the_complete_source_replaces_one_the_server_does_not_have() {
        let found = [(source("bb"), Kept::All)];
        assert_eq!(better(&found, "aa"), Some(source("bb")));
    }

    #[test]
    fn the_complete_source_replaces_one_that_only_started() {
        let found = [(source("aa"), Kept::Part), (source("bb"), Kept::All)];
        assert_eq!(better(&found, "AA"), Some(source("bb")));
    }

    #[test]
    fn the_remembered_source_stays_when_nothing_is_better() {
        assert_eq!(better(&[], "aa"), None);
        assert_eq!(better(&[(source("bb"), Kept::Nothing)], "aa"), None);
        assert_eq!(better(&[(source("bb"), Kept::All), (source("aa"), Kept::All)], "aa"), None);
        assert_eq!(better(&[(source("bb"), Kept::Part), (source("aa"), Kept::Part)], "aa"), None);
    }

    #[test]
    fn opens_what_the_server_says() {
        let answer = json!({ "source": { "infoHash": "bb", "fileIdx": 2, "kept": "part" } });
        assert_eq!(chosen(&answer, "aa").unwrap()["fileIdx"], 2);
        assert_eq!(chosen(&answer, "").unwrap()["infoHash"], "bb");
        assert_eq!(chosen(&answer, "BB"), None);
        assert_eq!(chosen(&json!({ "source": null }), "aa"), None);
    }

    #[test]
    fn reads_what_the_server_has() {
        let list = json!({ "items": [{ "infoHash": "aa", "progress": 1.0 }, { "infoHash": "bb", "progress": 0.04 }] });
        let files = json!({ "files": [{ "idx": 0, "present": true, "central": null }, { "idx": 1, "present": false }] });
        assert_eq!(kept(&list, &files, "AA", 0), Kept::All);
        assert_eq!(kept(&list, &files, "aa", 1), Kept::Nothing);
        assert_eq!(kept(&list, &files, "bb", 0), Kept::Part);
        assert_eq!(kept(&list, &Value::Null, "aa", 0), Kept::Nothing);
        let episode = json!({ "files": [{ "idx": 0, "present": true, "central": { "complete": true } }] });
        assert_eq!(kept(&list, &episode, "bb", 0), Kept::All);
    }

    #[test]
    fn the_answer_of_the_server_is_a_stream() {
        let stream = json!({
            "name": "MyPlaylist",
            "title": "Film.mkv",
            "infoHash": "0123456789abcdef0123456789abcdef01234567",
            "fileIdx": 0,
            "behaviorHints": { "bingeGroup": "myplaylist-0123" }
        });
        assert!(serde_json::from_value::<Stream>(stream).is_ok());
    }

    /// Against a real server, which it only reads: STREMIO_TEST_SERVER is its address,
    /// STREMIO_TEST_VIDEO a film it has complete and STREMIO_TEST_HASH the source it has.
    #[tokio::test]
    #[ignore = "needs a server with a complete film"]
    async fn a_real_server_gives_the_source_it_has() {
        let read = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set"));
        let hash = read("STREMIO_TEST_HASH");
        let other = "0123456789abcdef0123456789abcdef01234567";
        for (remembered, changes) in [(other, true), (hash.as_str(), false)] {
            let item: StreamsItem = serde_json::from_value(json!({
                "stream": { "infoHash": remembered, "fileIdx": 0 },
                "type": "movie",
                "metaId": read("STREMIO_TEST_VIDEO"),
                "videoId": read("STREMIO_TEST_VIDEO"),
                "metaTransportUrl": "https://v3-cinemeta.strem.io/manifest.json",
                "streamTransportUrl": "https://example.com/manifest.json",
                "state": null,
                "_mtime": "2026-12-25T00:00:00Z"
            }))
            .unwrap();
            let server = Url::parse(&read("STREMIO_TEST_SERVER")).unwrap();
            let opened = prefer_cached(server, item.clone()).await;
            assert_eq!(opened != item, changes);
            let StreamSource::Torrent { info_hash, .. } = opened.stream.source else { panic!("not a torrent") };
            assert_eq!(hex::encode(info_hash), hash);
        }
    }

    #[test]
    fn builds_addresses_with_and_without_the_last_slash() {
        for server in ["http://127.0.0.1:11470", "http://127.0.0.1:11470/"] {
            let url = address(&Url::parse(server).unwrap(), &["cache", "list"]).unwrap();
            assert_eq!(url.as_str(), "http://127.0.0.1:11470/cache/list");
        }
    }
}
