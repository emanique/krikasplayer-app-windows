//! The texts written by the app, in the language of the interface. The key is the English text; what
//! has no translation yet stays in English. `build.rs` gives the same files to the screens.

use std::{
    collections::HashMap,
    sync::{LazyLock, RwLock},
};

const CATALOGUES: [(&str, &str); 7] = [
    ("pt", include_str!("../assets/i18n/por.json")),
    ("es", include_str!("../assets/i18n/spa.json")),
    ("fr", include_str!("../assets/i18n/fre.json")),
    ("it", include_str!("../assets/i18n/ita.json")),
    ("de", include_str!("../assets/i18n/ger.json")),
    ("ru", include_str!("../assets/i18n/rus.json")),
    ("zh", include_str!("../assets/i18n/zho.json")),
];

static TEXTS: LazyLock<RwLock<HashMap<String, String>>> = LazyLock::new(Default::default);
static LOCALE: RwLock<String> = RwLock::new(String::new());

/// Changes the language of the screens and of [`tr`]. From the thread of the interface.
pub fn select(locale: &str) {
    if let Err(error) = slint::select_bundled_translation(locale) {
        tracing::error!(%error, %locale, "failed to select the bundled translation");
    }
    let mut current = LOCALE.write().unwrap_or_else(|poisoned| poisoned.into_inner());
    if *current == locale {
        return;
    }
    locale.clone_into(&mut current);
    let texts = catalogue(locale);
    *TEXTS.write().unwrap_or_else(|poisoned| poisoned.into_inner()) = texts;
}

fn catalogue(locale: &str) -> HashMap<String, String> {
    let language = locale.split('-').next().unwrap_or_default();
    CATALOGUES
        .iter()
        .find(|(name, _)| *name == language)
        .and_then(|(_, text)| serde_json::from_str(text).ok())
        .unwrap_or_default()
}

pub fn tr(text: &str) -> String {
    let texts = TEXTS.read().unwrap_or_else(|poisoned| poisoned.into_inner());
    texts.get(text).map_or_else(|| text.to_owned(), Clone::clone)
}

/// The name of a type of content, such as "movie", for a person.
pub fn type_name(r#type: &str) -> String {
    match r#type {
        "movie" => tr("Movies"),
        "series" => tr("Series"),
        "channel" => tr("Channels"),
        "tv" => tr("TV channels"),
        "other" | "" => tr("Others"),
        other => {
            let mut name = other.to_owned();
            if let Some(first) = name.get_mut(0..1) {
                first.make_ascii_uppercase();
            }
            tr(&name)
        }
    }
}

/// A day, as it is written in the language of the screens.
pub fn date(date: &chrono::DateTime<chrono::Utc>) -> String {
    let language = language();
    let form = match language.split('-').next() {
        None | Some("" | "en") => "%b %d, %Y",
        Some("zh" | "ja" | "ko" | "hu" | "lt") => "%Y-%m-%d",
        Some("de" | "ru" | "pl" | "cs" | "uk" | "tr" | "nb" | "nn" | "fi" | "da") => "%d.%m.%Y",
        _ => "%d/%m/%Y",
    };
    date.format(form).to_string()
}

pub fn language() -> String {
    LOCALE.read().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
}

/// Like [`tr`], with each `%s` replaced by the next of `values`.
pub fn tr_with(text: &str, values: &[&str]) -> String {
    fill(&tr(text), values)
}

/// A text with values: `tr_format!("Saved in %s", folder)`.
#[macro_export]
macro_rules! tr_format {
    ($text:literal $(, $value:expr)* $(,)?) => {
        $crate::i18n::tr_with($text, &[$($value.to_string().as_str()),*])
    };
}

fn fill(text: &str, values: &[&str]) -> String {
    let mut parts = text.split("%s");
    let mut filled = parts.next().unwrap_or_default().to_owned();
    let mut values = values.iter();
    for part in parts {
        filled.push_str(values.next().copied().unwrap_or("%s"));
        filled.push_str(part);
    }
    filled
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_catalogue_can_be_read_and_keeps_the_places_of_the_values() {
        for (language, text) in CATALOGUES {
            let texts: HashMap<String, String> = serde_json::from_str(text).expect(language);
            for (english, translated) in texts {
                assert_eq!(english.matches("%s").count(), translated.matches("%s").count(), "{language}: {english}");
                assert_eq!(english.matches("{}").count(), translated.matches("{}").count(), "{language}: {english}");
            }
        }
    }

    #[test]
    fn portuguese_of_portugal_and_of_brazil_have_texts() {
        assert_eq!(catalogue("pt-PT").get("Library").map(String::as_str), Some("Biblioteca"));
        assert!(!catalogue("pt-BR").is_empty());
        assert!(catalogue("en-US").is_empty());
    }

    #[test]
    fn values_take_their_places() {
        assert_eq!(fill("%s of %s", &["1", "%s"]), "1 of %s");
        assert_eq!(fill("nothing", &["1"]), "nothing");
    }
}
