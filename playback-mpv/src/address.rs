//! The app can open an address in the place of another, for a server whose certificate MPV cannot
//! check.

use std::sync::OnceLock;

/// An address for MPV and the header that goes with each request of that file.
pub type Replacement = (String, String);

struct Hook {
    to_mpv: fn(&str) -> Option<Replacement>,
    from_mpv: fn(&str) -> Option<String>,
}

static HOOK: OnceLock<Hook> = OnceLock::new();

/// `from_mpv` gives back the address that `to_mpv` replaced. Only the first call counts.
pub fn replace_addresses(
    to_mpv: fn(&str) -> Option<Replacement>,
    from_mpv: fn(&str) -> Option<String>,
) {
    let _ = HOOK.set(Hook { to_mpv, from_mpv });
}

/// What MPV has to open for `url`, and the per-file option that goes along.
pub(crate) fn to_mpv(url: &str) -> (String, Option<String>) {
    match HOOK.get().and_then(|hook| (hook.to_mpv)(url)) {
        Some((url, header)) => {
            let option = format!("http-header-fields=%{}%{header}", header.len());
            (url, Some(option))
        }
        None => (url.to_owned(), None),
    }
}

pub(crate) fn from_mpv(url: String) -> String {
    HOOK.get()
        .and_then(|hook| (hook.from_mpv)(&url))
        .unwrap_or(url)
}
