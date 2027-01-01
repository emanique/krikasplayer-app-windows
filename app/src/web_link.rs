//! Opens the pages and the videos of the network in the program that the system has for them.

use anyhow::{Context, Result, bail};
use url::Url;

/// Opens `address`, which has to be one of `http` or `https`.
pub(crate) fn open(address: &str) -> Result<()> {
    // The browser and the other players do not know the certificate of the server.
    let url = parse(&core_env::servers::plain_address(address))?;
    open::that(url.as_str()).context("the system did not open the address")
}

fn parse(address: &str) -> Result<Url> {
    let url = Url::parse(address).context("not an address")?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none_or(str::is_empty) {
        bail!("only http and https addresses are opened");
    }
    Ok(url)
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn only_the_addresses_of_the_network_are_opened() {
        for address in [
            "https://example.com/a?b=c",
            "HTTP://192.168.1.5:11470/hls/x.m3u8",
            "http://127.0.0.1:11470/0123/0",
        ] {
            assert!(parse(address).is_ok(), "{address}");
        }
        for address in [
            "",
            "file:///C:/Windows/System32/calc.exe",
            "file://localhost/C:/Windows/System32/calc.exe",
            "file://server/share/a.exe",
            r"C:\Windows\System32\calc.exe",
            "C:/Windows/System32/calc.exe",
            r"\\server\share\a.exe",
            "//server/share/a.exe",
            "calc.exe",
            "ms-settings:display",
            "search-ms:query=a",
            "javascript:alert(1)",
            "magnet:?xt=urn:btih:0123",
        ] {
            assert!(parse(address).is_err(), "{address}");
        }
    }

    #[test]
    fn what_is_opened_is_the_address_as_it_was_read() {
        assert_eq!(parse(" https:\\\\example.com\\a b ").unwrap().as_str(), "https://example.com/a%20b");
    }
}
