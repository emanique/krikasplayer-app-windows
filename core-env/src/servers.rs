//! The server that keeps the accounts, and the servers with a certificate authority of their own.
//!
//! `stremio_core` has the address of the accounts API built in. Nothing goes there: those requests
//! are sent to the server the person chose, and fail while there is none.
//!
//! Each server signs its own certificate. Its authority is kept on this computer, and is the only
//! one accepted for that server; it is good for nothing else. See `docs/https-for-apps.md` in the
//! repository of the central server.

use std::{
    collections::HashMap,
    fmt,
    sync::{Arc, LazyLock, OnceLock, RwLock},
};

use rustls::{
    CertificateError, ClientConfig, DigitallySignedStruct, Error as TlsError, RootCertStore, SignatureScheme,
    client::{
        WebPkiServerVerifier,
        danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    },
    crypto::{CryptoProvider, aws_lc_rs},
    pki_types::{CertificateDer, ServerName, UnixTime, pem::PemObject},
};
use sha2::{Digest, Sha256};
use url::Url;

/// Hosts of the services built in the core. Requests to these go to the chosen server or nowhere.
const API_HOSTS: [&str; 2] = ["api.strem.io", "likes.stremio.com"];
/// Services with no counterpart in the server.
const GONE_HOSTS: [&str; 1] = ["link.stremio.com"];

pub const HTTP_PORT: u16 = 11470;

struct Authority {
    pem: String,
    verifier: Arc<WebPkiServerVerifier>,
}

#[derive(Default)]
struct Servers {
    accounts: Option<Url>,
    /// By host, in lower case.
    authorities: HashMap<String, Authority>,
}

static SERVERS: LazyLock<RwLock<Servers>> = LazyLock::new(Default::default);
static TLS: OnceLock<Arc<ClientConfig>> = OnceLock::new();

fn read() -> std::sync::RwLockReadGuard<'static, Servers> {
    SERVERS.read().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn write() -> std::sync::RwLockWriteGuard<'static, Servers> {
    SERVERS.write().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn provider() -> Arc<CryptoProvider> {
    static PROVIDER: LazyLock<Arc<CryptoProvider>> = LazyLock::new(|| Arc::new(aws_lc_rs::default_provider()));
    PROVIDER.clone()
}

/// Name that identifies a server in what this computer keeps about it. It is the same with and
/// without https.
pub fn host_of(url: &str) -> Option<String> {
    let host = Url::parse(url).ok()?.host_str()?.to_lowercase();
    Some(if host == "localhost" { "127.0.0.1".to_owned() } else { host })
}

/// The server whose accounts are used, or `None` between servers.
pub fn use_accounts_of(server: Option<&Url>) {
    write().accounts = server.cloned();
}

pub fn accounts_server() -> Option<Url> {
    read().accounts.clone()
}

/// The authority accepted for `host`, as PEM.
pub fn authority_of(host: &str) -> Option<String> {
    read().authorities.get(host).map(|authority| authority.pem.clone())
}

/// From here on only what `pem` signed is accepted for `host`.
pub fn accept_authority(host: &str, pem: &str) -> Result<(), String> {
    let certificate = CertificateDer::from_pem_slice(pem.as_bytes()).map_err(|error| error.to_string())?;
    let mut roots = RootCertStore::empty();
    roots.add(certificate).map_err(|error| error.to_string())?;
    let verifier = WebPkiServerVerifier::builder_with_provider(Arc::new(roots), provider())
        .build()
        .map_err(|error| error.to_string())?;
    write().authorities.insert(host.to_owned(), Authority { pem: pem.to_owned(), verifier });
    Ok(())
}

pub fn forget_authority(host: &str) {
    write().authorities.remove(host);
}

pub fn authorities() -> HashMap<String, String> {
    read().authorities.iter().map(|(host, authority)| (host.clone(), authority.pem.clone())).collect()
}

/// SHA-256 of the certificate in `pem`, in lower case hexadecimal.
pub fn fingerprint(pem: &str) -> Result<String, String> {
    let certificate = CertificateDer::from_pem_slice(pem.as_bytes()).map_err(|error| error.to_string())?;
    Ok(Sha256::digest(&certificate).iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Where a request of the core really goes.
pub(crate) fn route(uri: &http::Uri) -> Result<http::Uri, String> {
    let host = uri.host().unwrap_or_default();
    if GONE_HOSTS.contains(&host) {
        return Err("this service does not exist".to_owned());
    }
    if !API_HOSTS.contains(&host) {
        return Ok(uri.clone());
    }
    let server = accounts_server().ok_or("no server chosen")?;
    let path = uri.path_and_query().map_or("/", |path| path.as_str());
    format!("{}{path}", server.as_str().trim_end_matches('/')).parse().map_err(|error| format!("{error}"))
}

/// The address that a browser can open for one that the core built. `None` without a server.
pub fn resolve(url: &str) -> Option<String> {
    let uri = route(&url.parse().ok()?).ok()?;
    Some(plain_address(&uri.to_string()))
}

/// Checks a server with an authority of its own against that authority, and all the others as
/// the system does.
struct PerServer {
    system: Arc<dyn ServerCertVerifier>,
}

impl fmt::Debug for PerServer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("PerServer")
    }
}

impl ServerCertVerifier for PerServer {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, TlsError> {
        let own = read()
            .authorities
            .get(server_name.to_str().to_lowercase().as_str())
            .map(|authority| authority.verifier.clone());
        match own {
            Some(own) => own.verify_server_cert(end_entity, intermediates, server_name, ocsp_response, now),
            None => self.system.verify_server_cert(end_entity, intermediates, server_name, ocsp_response, now),
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        self.system.verify_tls12_signature(message, cert, dss)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        self.system.verify_tls13_signature(message, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.system.supported_verify_schemes()
    }
}

/// Refuses everything, for a system whose own certificates cannot be read.
#[derive(Debug)]
struct Nothing;

impl ServerCertVerifier for Nothing {
    fn verify_server_cert(
        &self,
        _: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, TlsError> {
        Err(CertificateError::UnknownIssuer.into())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &provider().signature_verification_algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &provider().signature_verification_algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        provider().signature_verification_algorithms.supported_schemes()
    }
}

/// The TLS settings of all the connections of the app. An authority accepted later counts too.
pub(crate) fn tls() -> Arc<ClientConfig> {
    TLS.get_or_init(|| {
        let system: Arc<dyn ServerCertVerifier> = match rustls_platform_verifier::Verifier::new(provider()) {
            Ok(verifier) => Arc::new(verifier),
            Err(error) => {
                tracing::error!(%error, "the certificates of the system cannot be read");
                Arc::new(Nothing)
            }
        };
        let config = ClientConfig::builder_with_provider(provider())
            .with_safe_default_protocol_versions()
            .expect("the provider has the default TLS versions")
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(PerServer { system }))
            .with_no_client_auth();
        Arc::new(config)
    })
    .clone()
}

/// Every client of the app starts here, so that the certificates of the servers are accepted.
pub fn client_builder() -> reqwest::ClientBuilder {
    let mut config = tls().as_ref().clone();
    config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    reqwest::Client::builder().tls_backend_preconfigured(config)
}

/// The same address in http, for what does not know the certificate of the server: another player
/// or a television.
pub fn plain_address(url: &str) -> String {
    let Ok(mut parsed) = Url::parse(url) else { return url.to_owned() };
    let known = parsed.scheme() == "https" && host_of(url).is_some_and(|host| read().authorities.contains_key(&host));
    if !known || parsed.set_scheme("http").is_err() || parsed.set_port(Some(HTTP_PORT)).is_err() {
        return url.to_owned();
    }
    parsed.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_of_the_api_only_go_to_the_chosen_server() {
        let login: http::Uri = "https://api.strem.io/api/login".parse().unwrap();
        use_accounts_of(None);
        assert!(route(&login).is_err());

        use_accounts_of(Some(&Url::parse("http://192.168.1.5:11470/").unwrap()));
        assert_eq!(route(&login).unwrap(), "http://192.168.1.5:11470/api/login");
        let likes = "https://likes.stremio.com/api/get_status?a=b&c=d".parse().unwrap();
        assert_eq!(route(&likes).unwrap(), "http://192.168.1.5:11470/api/get_status?a=b&c=d");
        assert!(route(&"https://link.stremio.com/api/v2/create".parse().unwrap()).is_err());

        let addon: http::Uri = "https://example.com:8443/manifest.json".parse().unwrap();
        assert_eq!(route(&addon).unwrap(), addon);
    }

    #[test]
    fn a_server_is_the_same_with_and_without_https() {
        assert_eq!(host_of("http://192.168.1.5:11470"), host_of("https://192.168.1.5:12470/"));
        assert_eq!(host_of("http://localhost:11470").as_deref(), Some("127.0.0.1"));
        assert!(accept_authority("192.168.1.9", "none").is_err());
        assert_eq!(plain_address("https://example.com/a?b=c"), "https://example.com/a?b=c");
    }
}
