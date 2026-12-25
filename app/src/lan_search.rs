//! Looks for central servers on the local network: every address of the networks this computer
//! is on is asked for `/dashboard.json`, which only our server has. The server built into the
//! apps listens on the device itself only, so it is never found.

use futures::StreamExt;
use std::net::{Ipv4Addr, SocketAddr};
use std::time::Duration;

const HTTP_PORT: u16 = 11470;
const HTTPS_PORT: u16 = 12470;
const CONNECT_TIMEOUT: Duration = Duration::from_millis(1200);
const ANSWER_TIMEOUT: Duration = Duration::from_secs(8);
const PARALLEL: usize = 128;

#[derive(Clone, Debug, PartialEq)]
pub struct FoundServer {
    pub name: String,
    pub version: String,
    pub ip: Ipv4Addr,
    /// HTTPS when the server has a certificate and that address works from here.
    pub url: String,
}

/// The addresses to ask: the /24 around each private address of this computer.
fn candidates(own: &[Ipv4Addr]) -> Vec<Ipv4Addr> {
    let mut all: Vec<Ipv4Addr> = own
        .iter()
        .filter(|ip| ip.is_private())
        .flat_map(|ip| {
            let [a, b, c, _] = ip.octets();
            (1..=254).map(move |d| Ipv4Addr::new(a, b, c, d))
        })
        .collect();
    all.sort_unstable();
    all.dedup();
    all
}

fn https_url(ip: Ipv4Addr, domain: &str) -> String {
    format!("https://{}.{domain}:{HTTPS_PORT}/", ip.to_string().replace('.', "-"))
}

/// True when `url` is a server at `ip`, by its number or by its certificate name.
pub fn is_at(url: &str, ip: Ipv4Addr) -> bool {
    let Some(host) = url::Url::parse(url).ok().and_then(|u| u.host_str().map(str::to_owned)) else { return false };
    host == ip.to_string() || host.starts_with(&format!("{}.", ip.to_string().replace('.', "-")))
}

/// The address to use for a server that was found: the first of `known` that leads to it, unless
/// it is a plain one and the server now offers HTTPS.
pub fn address_for(server: &FoundServer, known: &[String]) -> String {
    known
        .iter()
        .find(|u| is_at(u, server.ip) && (u.starts_with("https://") || !server.url.starts_with("https://")))
        .unwrap_or(&server.url)
        .clone()
}

async fn ask(client: &reqwest::Client, ip: Ipv4Addr) -> Option<FoundServer> {
    let address = SocketAddr::from((ip, HTTP_PORT));
    tokio::time::timeout(CONNECT_TIMEOUT, tokio::net::TcpStream::connect(address)).await.ok()?.ok()?;
    let answer: serde_json::Value = client
        .get(format!("http://{address}/dashboard.json"))
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?
        .json()
        .await
        .ok()?;
    let server = &answer["server"];
    let version = server["version"].as_str()?.to_owned();
    answer["cache"].as_object()?;
    let mut url = format!("http://{address}/");
    if let Some(domain) = server["httpsDomain"].as_str() {
        let secure = https_url(ip, domain);
        // Some routers refuse names that lead to a local address: the plain address then.
        let works = client.get(format!("{secure}heartbeat")).send().await.is_ok_and(|r| r.status().is_success());
        if works {
            url = secure;
        }
    }
    let name = server["name"].as_str().filter(|n| !n.is_empty()).map_or_else(|| ip.to_string(), str::to_owned);
    Some(FoundServer { name, version, ip, url })
}

pub async fn search() -> Result<Vec<FoundServer>, String> {
    let own: Vec<Ipv4Addr> = if_addrs::get_if_addrs()
        .map_err(|e| e.to_string())?
        .iter()
        .filter_map(|i| match i.ip() {
            std::net::IpAddr::V4(ip) => Some(ip),
            std::net::IpAddr::V6(_) => None,
        })
        .collect();
    let all = candidates(&own);
    if all.is_empty() {
        return Err("this computer is not on a local network".to_owned());
    }
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(ANSWER_TIMEOUT)
        .build()
        .map_err(|e| e.to_string())?;
    let mut found: Vec<FoundServer> = futures::stream::iter(all)
        .map(|ip| ask(&client, ip))
        .buffer_unordered(PARALLEL)
        .filter_map(|server| async move { server })
        .collect()
        .await;
    found.sort_by_key(|server| server.ip);
    // A server on this computer answers at each of its addresses: once is enough.
    let mut own_seen = false;
    found.retain(|server| !own.contains(&server.ip) || !std::mem::replace(&mut own_seen, true));
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_only_private_networks_once() {
        let own = ["192.168.1.30", "192.168.1.20", "127.0.0.1", "8.8.8.8"].map(|ip| ip.parse().unwrap());
        let all = candidates(&own);
        assert_eq!(all.len(), 254);
        assert_eq!(all[0], Ipv4Addr::new(192, 168, 1, 1));
    }

    #[test]
    fn https_replaces_a_saved_plain_address() {
        let ip = Ipv4Addr::new(192, 168, 1, 24);
        let (secure, plain) = (https_url(ip, "abc.stremio.rocks"), "http://192.168.1.24:11470/".to_owned());
        let found = |url: &str| FoundServer { name: String::new(), version: String::new(), ip, url: url.to_owned() };
        assert_eq!(address_for(&found(&secure), std::slice::from_ref(&plain)), secure);
        assert_eq!(address_for(&found(&plain), std::slice::from_ref(&secure)), secure);
        assert_eq!(address_for(&found(&plain), std::slice::from_ref(&plain)), plain);
    }

    #[test]
    fn knows_a_server_by_both_addresses() {
        let ip = Ipv4Addr::new(192, 168, 1, 24);
        assert!(is_at(&https_url(ip, "abc.stremio.rocks"), ip));
        assert!(is_at("http://192.168.1.24:11470/", ip));
        assert!(!is_at("https://192-168-1-10.abc.stremio.rocks:12470/", ip));
    }
}
