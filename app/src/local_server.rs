//! The streaming server built into the app. It runs, and holds its port, only while it is the
//! server chosen in Settings; with a remote server chosen nothing listens on this device.

use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::{Mutex, PoisonError};

static WANTED: AtomicBool = AtomicBool::new(false);
static PORT: AtomicU16 = AtomicU16::new(stream_server::DEFAULT_HTTP_PORT);
static RUNNING: Mutex<Option<stream_server::ServerHandle>> = Mutex::new(None);

/// Sets the port used from the next start on.
pub fn set_port(port: u16) {
    PORT.store(port, Ordering::SeqCst);
}

/// True when `url` is served by the app itself (requests to it never leave the process).
pub fn is_local(url: &url::Url) -> bool {
    matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"))
}

/// Starts or stops the built-in server, and returns when that is done. With several calls at
/// the same time the last one decides.
pub async fn set_wanted(wanted: bool) -> anyhow::Result<()> {
    WANTED.store(wanted, Ordering::SeqCst);
    tokio::task::spawn_blocking(apply)
        .await
        .map_err(|error| anyhow::anyhow!("stream-server task failed: {error}"))?
}

/// Stops the server at the end of the app.
pub fn shutdown() -> anyhow::Result<()> {
    WANTED.store(false, Ordering::SeqCst);
    apply()
}

fn apply() -> anyhow::Result<()> {
    let mut running = RUNNING.lock().unwrap_or_else(PoisonError::into_inner);
    if WANTED.load(Ordering::SeqCst) {
        if running.is_none() {
            *running = Some(start()?);
        }
        return Ok(());
    }
    let Some(handle) = running.take() else {
        return Ok(());
    };
    tracing::info!("stopping the built-in stream-server");
    if let Err(error) = handle.shutdown() {
        tracing::warn!(%error, "stream-server was already stopped");
    }
    let result = handle.join();
    // They keep the state of the stopped server, and with it the torrent session and its ports.
    core_env::reset_in_process_router();
    server_connector::reset_in_process_router();
    tracing::info!(source = ?result?, "stream-server stopped");
    Ok(())
}

fn start() -> anyhow::Result<stream_server::ServerHandle> {
    let paths = crate::paths::get();
    let address = std::net::SocketAddr::from(([127, 0, 0, 1], PORT.load(Ordering::SeqCst)));
    tracing::info!(%address, "launching stream-server engine");
    stream_server::start(stream_server::ServerConfig {
        http_addr: address,
        config_dir: Some(paths.streaming_server().to_path_buf()),
        cache_dir: Some(paths.streaming_server_cache().to_path_buf()),
        print_startup: true,
        init_logging: false,
        ..stream_server::ServerConfig::embedded()
    })
    .map_err(|error| anyhow::anyhow!("failed to start stream-server: {error:#}"))
}

/// Prepares yt-dlp for trailers, which the built-in server does when it starts.
pub fn prepare_ytdlp() {
    tokio::spawn(async {
        if let Err(error) =
            stream_server::ytdlp::resolve(crate::paths::get().streaming_server()).await
        {
            tracing::warn!(%error, "could not prepare yt-dlp; YouTube trailers will be unavailable");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::is_local;

    #[test]
    fn only_loopback_is_the_built_in_server() {
        let local = |value: &str| is_local(&url::Url::parse(value).unwrap());
        assert!(local("http://127.0.0.1:11470/"));
        assert!(local("http://localhost:11470/"));
        assert!(!local("http://192.168.1.10:11470/"));
        assert!(!local("https://192-168-1-10.abc123.stremio.rocks:12470/"));
    }

    /// TCP and UDP ports held by this process.
    #[cfg(windows)]
    fn open_ports() -> Vec<String> {
        let output = std::process::Command::new("netstat").arg("-ano").output().unwrap();
        let pid = std::process::id().to_string();
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(|line| line.split_whitespace().collect::<Vec<_>>())
            .filter(|parts| parts.last() == Some(&pid.as_str()))
            .filter(|parts| parts[0] == "UDP" || parts.contains(&"LISTENING"))
            .map(|parts| format!("{} {}", parts[0], parts[1]))
            .collect()
    }

    #[cfg(windows)]
    #[tokio::test(flavor = "multi_thread")]
    async fn starts_stops_and_starts_again_without_leaving_ports_open() {
        use server_connector::AppServerConnector;
        const TEST_PORT: u16 = 21_470;
        let root = std::env::temp_dir().join(format!("stremio-local-server-{}", std::process::id()));
        crate::paths::initialize_at(root.clone()).unwrap();
        super::set_port(TEST_PORT);
        let http = format!("TCP 127.0.0.1:{TEST_PORT}");
        let connector = AppServerConnector::new(format!("http://127.0.0.1:{TEST_PORT}"), reqwest::Client::new());
        let before = open_ports();
        for round in 1..=2 {
            super::set_wanted(true).await.unwrap();
            // Asking twice is the same as asking once.
            super::set_wanted(true).await.unwrap();
            connector.get_settings_snapshot().await.unwrap();
            tokio::time::sleep(std::time::Duration::from_secs(3)).await;
            let running = open_ports();
            println!("round {round} running: {running:?}");
            assert!(running.contains(&http));

            let clock = std::time::Instant::now();
            super::set_wanted(false).await.unwrap();
            let stopped = open_ports();
            println!("round {round} stopped in {:?}: {stopped:?}", clock.elapsed());
            assert_eq!(stopped, before);
            assert!(connector.get_settings_snapshot().await.is_err());
        }
        let _ = std::fs::remove_dir_all(root);
    }
}
