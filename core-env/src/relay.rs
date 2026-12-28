//! mpv cannot check the certificate that a server made for itself. It reads from an address inside
//! this computer instead, and the connection to the server is made here, with the certificate
//! checked. The addresses in a playlist have no host, so that mpv asks for them here too.

use std::{
    collections::HashMap,
    io,
    net::TcpListener as StdListener,
    sync::{Arc, LazyLock, Mutex},
    time::Duration,
};

use rustls::pki_types::ServerName;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};
use tokio_rustls::TlsConnector;
use url::Url;

use crate::{TOKIO_HANDLE, servers};

const TOKEN_HEADER: &str = "X-Relay-Token";
const HEAD_TIMEOUT: Duration = Duration::from_secs(10);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_HEAD_BYTES: usize = 32 * 1024;

/// What mpv has to open in place of an address.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Relayed {
    pub url: String,
    /// Goes with every request: the parts of a playlist do not have the token in their address.
    pub header: String,
}

struct Relay {
    port: u16,
    host: String,
    server_port: u16,
}

static RELAYS: LazyLock<Mutex<HashMap<String, Relay>>> = LazyLock::new(Default::default);
/// Without it nothing is answered: other programs of this computer reach the address too.
static TOKEN: LazyLock<String> = LazyLock::new(|| {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("the system gives random numbers");
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
});

fn relays() -> std::sync::MutexGuard<'static, HashMap<String, Relay>> {
    RELAYS.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The address inside this computer for `url`, when it is of a server with a certificate of its own.
pub fn to_mpv(url: &str) -> Option<Relayed> {
    if !url.starts_with("https://") {
        return None;
    }
    let host = servers::host_of(url)?;
    servers::authority_of(&host)?;
    let parsed = Url::parse(url).ok()?;
    let server_port = parsed.port_or_known_default()?;
    let port = match open(&host, server_port) {
        Ok(port) => port,
        Err(error) => {
            tracing::error!(%error, "could not open the connection for mpv");
            return None;
        }
    };
    let path = &url[url.find("://")? + 3..];
    let path = path.find('/').map_or("/", |start| &path[start..]);
    Some(Relayed {
        url: format!("http://127.0.0.1:{port}/~{}{path}", *TOKEN),
        header: format!("{TOKEN_HEADER}: {}", *TOKEN),
    })
}

/// The address of the server behind one that mpv knows.
pub fn from_mpv(url: &str) -> Option<String> {
    let rest = url.strip_prefix("http://127.0.0.1:")?;
    let (port, path) = rest.split_once('/')?;
    let port: u16 = port.parse().ok()?;
    let relays = relays();
    let relay = relays.values().find(|relay| relay.port == port)?;
    let path = path.strip_prefix('~').and_then(|path| path.strip_prefix(TOKEN.as_str())).map_or(path, |path| path.trim_start_matches('/'));
    Some(format!("https://{}:{}/{path}", relay.host, relay.server_port))
}

fn open(host: &str, server_port: u16) -> io::Result<u16> {
    let key = format!("{host}:{server_port}");
    let mut relays = relays();
    if let Some(relay) = relays.get(&key) {
        return Ok(relay.port);
    }
    let handle = TOKIO_HANDLE.get().ok_or_else(|| io::Error::other("no runtime"))?;
    let listener = StdListener::bind(("127.0.0.1", 0))?;
    listener.set_nonblocking(true)?;
    let port = listener.local_addr()?.port();
    let _runtime = handle.enter();
    let listener = TcpListener::from_std(listener)?;
    let target: Arc<str> = host.into();
    handle.spawn(async move {
        loop {
            let Ok((client, _)) = listener.accept().await else {
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            };
            let target = target.clone();
            tokio::spawn(async move {
                if let Err(error) = serve(client, &target, server_port).await {
                    tracing::debug!(%error, "a connection of mpv ended");
                }
            });
        }
    });
    relays.insert(key, Relay { port, host: host.to_owned(), server_port });
    Ok(port)
}

async fn serve(mut client: TcpStream, host: &str, port: u16) -> io::Result<()> {
    let head = tokio::time::timeout(HEAD_TIMEOUT, read_head(&mut client)).await??;
    let Some(request) = rewrite_head(&head, &TOKEN, &format!("{host}:{port}")) else {
        return client.write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
    };
    let server = tokio::time::timeout(CONNECT_TIMEOUT, async {
        let plain = TcpStream::connect((host, port)).await?;
        let name = ServerName::try_from(host.to_owned()).map_err(io::Error::other)?;
        TlsConnector::from(servers::tls()).connect(name, plain).await
    })
    .await;
    let mut server = match server {
        Ok(Ok(server)) => server,
        failed => {
            tracing::warn!(error = ?failed.err(), host, "the server did not accept the connection for mpv");
            return client.write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
        }
    };
    server.write_all(request.as_bytes()).await?;
    server.flush().await?;
    // mpv closes the connection when it seeks: then both ends, and the server stops sending.
    let (mut from_mpv, mut to_mpv) = client.split();
    let mut ignored = [0u8; 1024];
    let closed = async {
        while from_mpv.read(&mut ignored).await? != 0 {}
        Ok::<_, io::Error>(())
    };
    tokio::select! {
        copied = tokio::io::copy(&mut server, &mut to_mpv) => copied.map(|_| ()),
        closed = closed => closed,
    }
}

async fn read_head(client: &mut TcpStream) -> io::Result<String> {
    let mut head = Vec::with_capacity(1024);
    while !head.ends_with(b"\r\n\r\n") {
        if head.len() > MAX_HEAD_BYTES {
            return Err(io::Error::other("not a request"));
        }
        head.push(client.read_u8().await?);
    }
    String::from_utf8(head).map_err(io::Error::other)
}

/// The request as the server at `host` has to receive it, or `None` when it does not bring `token`,
/// in its address or in a header.
fn rewrite_head(head: &str, token: &str, host: &str) -> Option<String> {
    let mut lines = head.trim_end().split("\r\n");
    let mut first = lines.next()?.splitn(3, ' ');
    let (method, mut path, version) = (first.next()?, first.next()?, first.next()?);
    let mut allowed = false;
    if let Some(rest) = path.strip_prefix("/~").and_then(|path| path.strip_prefix(token)) {
        allowed = true;
        path = if rest.is_empty() { "/" } else { rest };
    }
    let mut request = format!("{method} {path} {version}\r\nHost: {host}\r\n");
    for line in lines {
        let (name, value) = line.split_once(':')?;
        if name.eq_ignore_ascii_case(TOKEN_HEADER) {
            allowed |= value.trim() == token;
        } else if !name.eq_ignore_ascii_case("host") && !name.eq_ignore_ascii_case("connection") {
            request.push_str(line);
            request.push_str("\r\n");
        }
    }
    request.push_str("Connection: close\r\n\r\n");
    allowed.then_some(request)
}

#[cfg(test)]
mod tests {
    use super::rewrite_head;

    #[test]
    fn only_requests_with_the_token_go_on_and_without_it() {
        let host = "192.168.1.5:12470";
        let head = "GET /~abc/a/b?c=d HTTP/1.1\r\nHost: 127.0.0.1:5\r\nRange: bytes=0-\r\nConnection: keep-alive\r\n\r\n";
        let expected = "GET /a/b?c=d HTTP/1.1\r\nHost: 192.168.1.5:12470\r\nRange: bytes=0-\r\nConnection: close\r\n\r\n";
        assert_eq!(rewrite_head(head, "abc", host).as_deref(), Some(expected));

        let by_header = "GET /part.ts HTTP/1.1\r\nx-relay-token: abc\r\n\r\n";
        assert_eq!(
            rewrite_head(by_header, "abc", host).as_deref(),
            Some("GET /part.ts HTTP/1.1\r\nHost: 192.168.1.5:12470\r\nConnection: close\r\n\r\n")
        );
        assert_eq!(rewrite_head(by_header, "abd", host), None);
        assert_eq!(rewrite_head("GET /a HTTP/1.1\r\n\r\n", "abc", host), None);
    }
}
