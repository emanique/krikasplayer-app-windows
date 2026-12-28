//! Each server signs its own certificate. The authority that signs it is read from the server on the
//! first connection, kept on this computer, and from then on it is the only one accepted for that
//! server. See `docs/https-for-apps.md` in the repository of the central server.

use core_env::servers::{self, HTTP_PORT};
use serde_json::Value;
use std::{collections::HashMap, time::Duration};
use url::Url;

const AUTHORITIES_SETTING: &str = "server_authorities";
const TIMEOUT: Duration = Duration::from_secs(5);

/// The server shows an authority that is not the one this computer accepted before.
#[derive(Debug, PartialEq)]
pub struct CertificateChanged;

/// Before anything is asked to a server.
pub async fn load() {
    let saved = crate::db::get_setting(AUTHORITIES_SETTING).await.ok().flatten();
    let saved: HashMap<String, String> = saved.and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
    for (host, pem) in saved {
        if let Err(error) = servers::accept_authority(&host, &pem) {
            tracing::warn!(%error, "a saved server certificate cannot be used");
        }
    }
}

async fn save() {
    let text = serde_json::to_string(&servers::authorities()).unwrap_or_default();
    if let Err(error) = crate::db::set_setting(AUTHORITIES_SETTING, &text).await {
        tracing::warn!(%error, "the server certificates were not saved");
    }
}

/// The person accepts that the server at `url` has another certificate.
pub async fn forget(url: &Url) {
    if let Some(host) = servers::host_of(url.as_str()) {
        servers::forget_authority(&host);
        save().await;
    }
}

/// An address of the time when the servers shared a certificate with a public name, which is gone:
/// `https://192-168-1-5.name:12470` was the server at 192.168.1.5.
pub fn without_certificate_name(url: &Url) -> Option<Url> {
    let host = url.host_str()?;
    let (ip, domain) = host.split_once('.')?;
    if !domain.ends_with("stremio.rocks") {
        return None;
    }
    let ip: std::net::Ipv4Addr = ip.replace('-', ".").parse().ok()?;
    Url::parse(&format!("http://{ip}:{HTTP_PORT}/")).ok()
}

fn client() -> reqwest::Client {
    servers::client_builder()
        .no_proxy()
        .timeout(TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap_or_default()
}

async fn answers(client: &reqwest::Client, address: &Url) -> bool {
    let Ok(url) = address.join("heartbeat") else { return false };
    client.get(url).send().await.is_ok_and(|answer| answer.status().is_success())
}

async fn text(client: &reqwest::Client, url: Url) -> Option<String> {
    client.get(url).send().await.ok()?.error_for_status().ok()?.text().await.ok()
}

/// The address to use for the server at `url`: the https one when the server has it, after its
/// authority was accepted.
pub async fn secure(url: &Url) -> Result<Url, CertificateChanged> {
    if crate::local_server::is_local(url) {
        return Ok(url.clone());
    }
    let client = client();
    if url.scheme() == "https" && answers(&client, url).await {
        return Ok(url.clone());
    }
    let Some(host) = url.host_str() else { return Ok(url.clone()) };
    let plain = if url.scheme() == "https" {
        Url::parse(&format!("http://{host}:{HTTP_PORT}/")).unwrap_or_else(|_| url.clone())
    } else {
        url.clone()
    };
    secure_from(&client, &plain).await.map(|found| found.unwrap_or_else(|| url.clone()))
}

/// `None` when the server at `plain` has no https, or is off.
async fn secure_from(client: &reqwest::Client, plain: &Url) -> Result<Option<Url>, CertificateChanged> {
    let Some(described) = (match plain.join("dashboard.json") {
        Ok(address) => text(client, address).await,
        Err(_) => None,
    }) else {
        return Ok(None);
    };
    let described: Value = serde_json::from_str(&described).unwrap_or_default();
    let server = &described["server"];
    let (Some(expected), Some(offered)) = (
        server["httpsAuthority"].as_str().map(str::to_lowercase),
        server["httpsAddress"].as_str().and_then(|address| Url::parse(address).ok()),
    ) else {
        return Ok(None);
    };
    let mut addresses = Vec::new();
    // First as the person wrote it: the server may have more than one address.
    let mut same_host = offered.clone();
    if same_host.set_host(plain.host_str()).is_ok() {
        addresses.push(same_host);
    }
    if !addresses.contains(&offered) {
        addresses.push(offered);
    }
    for address in addresses {
        let Some(host) = servers::host_of(address.as_str()) else { continue };
        let known = servers::authority_of(&host);
        if let Some(pem) = &known {
            if servers::fingerprint(pem).ok().as_ref() != Some(&expected) {
                return Err(CertificateChanged);
            }
        } else {
            let pem = match plain.join("https/ca.pem") {
                Ok(address) => text(client, address).await.unwrap_or_default(),
                Err(_) => String::new(),
            };
            if servers::fingerprint(&pem).ok().as_ref() != Some(&expected) {
                return Err(CertificateChanged);
            }
            if let Err(error) = servers::accept_authority(&host, &pem) {
                tracing::warn!(%error, "the certificate of the server cannot be used");
                continue;
            }
        }
        if answers(client, &address).await {
            if known.is_none() {
                save().await;
            }
            return Ok(Some(address));
        }
        if known.is_none() {
            servers::forget_authority(&host);
        }
    }
    // Its secure port does not answer: a server never used with it goes on in http for now.
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_with_the_shared_certificate_go_back_to_the_number() {
        let old = Url::parse("https://192-168-1-5.abc.stremio.rocks:12470/").unwrap();
        assert_eq!(without_certificate_name(&old).unwrap().as_str(), "http://192.168.1.5:11470/");
        assert!(without_certificate_name(&Url::parse("https://192.168.1.5:12470/").unwrap()).is_none());
        assert!(without_certificate_name(&Url::parse("https://home.example.com/").unwrap()).is_none());
    }
}
