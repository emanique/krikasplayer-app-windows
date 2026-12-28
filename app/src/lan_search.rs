//! Looks for central servers on the local network: every address of the networks this computer
//! is on is asked for `/dashboard.json`, which only our server has. The server built into the
//! apps listens on the device itself only, so it is never found.

use futures::StreamExt;
use std::net::{Ipv4Addr, SocketAddr};
use std::time::Duration;

const HTTP_PORT: u16 = 11470;
const CONNECT_TIMEOUT: Duration = Duration::from_millis(1200);
const ANSWER_TIMEOUT: Duration = Duration::from_secs(8);
const PARALLEL: usize = 128;

#[derive(Clone, Debug, PartialEq)]
pub struct FoundServer {
    pub name: String,
    pub version: String,
    pub ip: Ipv4Addr,
    /// The plain one: the certificate is accepted when the server is used.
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

fn is_at(url: &str, ip: Ipv4Addr) -> bool {
    core_env::servers::host_of(url).is_some_and(|host| host == ip.to_string())
}

/// The address to use for a server that was found: the one of `known` that leads to it, better if
/// with the certificate.
pub fn address_for(server: &FoundServer, known: &[String]) -> String {
    let mut at_server = known.iter().filter(|url| is_at(url, server.ip));
    let secure = at_server.clone().find(|url| url.starts_with("https://"));
    secure.or_else(|| at_server.next()).unwrap_or(&server.url).clone()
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
    let url = format!("http://{address}/");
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
        return Err(crate::i18n::tr("this computer is not on a local network"));
    }
    let client = core_env::servers::client_builder()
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
    fn a_server_that_was_used_keeps_its_address() {
        let ip = Ipv4Addr::new(192, 168, 1, 24);
        let (secure, plain) = ("https://192.168.1.24:12470/".to_owned(), "http://192.168.1.24:11470/".to_owned());
        let other = "https://192.168.1.10:12470/".to_owned();
        let found = FoundServer { name: String::new(), version: String::new(), ip, url: plain.clone() };
        assert_eq!(address_for(&found, &[other.clone(), plain.clone(), secure.clone()]), secure);
        assert_eq!(address_for(&found, &[other]), plain);
    }
}
