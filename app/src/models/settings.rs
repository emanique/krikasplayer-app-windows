use crate::config::AppConfig;
use crate::mpv_integration::NativePlaybackBridge;
use crate::{
    AppModel, AppModelField, MainWindow, OmniphonyAudioSettings as SlintOmniphonyAudioSettings,
};
use core_env::DesktopEnv;
use playback_mpv::{OmniphonyAudioSettings as PlaybackOmniphonyAudioSettings, SpatialAudioMode};
use serde::{Deserialize, Serialize};
use server_connector::{AppServerConnector, ServerConnector};
use slint::ComponentHandle;
use slint::Model as _;
use std::sync::{Arc, Mutex};
use stremio_core::{
    models::{common::Loadable, data_export::DataExport},
    runtime::{
        Runtime, RuntimeAction,
        msg::{Action, ActionCtx, ActionLoad, ActionStreamingServer},
    },
    types::{
        profile::Settings as ProfileSettings, server_urls::ServerUrlsBucket,
        streaming_server::Settings as StreamingServerSettings,
    },
};

const SPATIAL_AUDIO_MODE_SETTING: &str = "spatial_audio_mode";
const OMNIPHONY_AUDIO_SETTING: &str = "omniphony_audio_settings";

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
struct StoredOmniphonyAudioSettings {
    headphones: bool,
    hrir_source: String,
    sofa_path: String,
    pinna_preset: String,
    pinna_d_scale_pct: u16,
    pinna_depth_pct: u16,
    prtf_frequency_scale_pct: u16,
    prtf_depth_pct: u16,
    unit_scale_m: f32,
    head_radius_m: f32,
    reflections_enabled: bool,
    reflection_level: f32,
    room_width_m: f32,
    room_depth_m: f32,
    room_height_m: f32,
    reverb_enabled: bool,
    reverb_level: f32,
    reverb_rt60_s: f32,
    reverb_predelay_ms: f32,
    air_absorption: bool,
    tracking_address: String,
    tracking_format: String,
    tracking_smoothing: f32,
    tracking_invert: bool,
    osc_rx_port: u16,
}

impl Default for StoredOmniphonyAudioSettings {
    fn default() -> Self {
        let defaults = PlaybackOmniphonyAudioSettings::default();
        Self {
            headphones: defaults.headphones,
            hrir_source: defaults.hrir_source,
            sofa_path: defaults.sofa_path,
            pinna_preset: defaults.pinna_preset,
            pinna_d_scale_pct: defaults.pinna_d_scale_pct,
            pinna_depth_pct: defaults.pinna_depth_pct,
            prtf_frequency_scale_pct: defaults.prtf_frequency_scale_pct,
            prtf_depth_pct: defaults.prtf_depth_pct,
            unit_scale_m: defaults.unit_scale_m,
            head_radius_m: defaults.head_radius_m,
            reflections_enabled: defaults.reflections_enabled,
            reflection_level: defaults.reflection_level,
            room_width_m: defaults.room_width_m,
            room_depth_m: defaults.room_depth_m,
            room_height_m: defaults.room_height_m,
            reverb_enabled: defaults.reverb_enabled,
            reverb_level: defaults.reverb_level,
            reverb_rt60_s: defaults.reverb_rt60_s,
            reverb_predelay_ms: defaults.reverb_predelay_ms,
            air_absorption: defaults.air_absorption,
            tracking_address: defaults.tracking_address,
            tracking_format: defaults.tracking_format,
            tracking_smoothing: defaults.tracking_smoothing,
            tracking_invert: defaults.tracking_invert,
            osc_rx_port: defaults.osc_rx_port,
        }
    }
}

impl StoredOmniphonyAudioSettings {
    fn sanitize(mut self) -> Self {
        let playback: PlaybackOmniphonyAudioSettings = self.clone().into();
        let playback = playback.sanitized();
        self = playback.into();
        self
    }
}

impl From<StoredOmniphonyAudioSettings> for PlaybackOmniphonyAudioSettings {
    fn from(value: StoredOmniphonyAudioSettings) -> Self {
        Self {
            headphones: value.headphones,
            hrir_source: value.hrir_source,
            sofa_path: value.sofa_path,
            pinna_preset: value.pinna_preset,
            pinna_d_scale_pct: value.pinna_d_scale_pct,
            pinna_depth_pct: value.pinna_depth_pct,
            prtf_frequency_scale_pct: value.prtf_frequency_scale_pct,
            prtf_depth_pct: value.prtf_depth_pct,
            unit_scale_m: value.unit_scale_m,
            head_radius_m: value.head_radius_m,
            reflections_enabled: value.reflections_enabled,
            reflection_level: value.reflection_level,
            room_width_m: value.room_width_m,
            room_depth_m: value.room_depth_m,
            room_height_m: value.room_height_m,
            reverb_enabled: value.reverb_enabled,
            reverb_level: value.reverb_level,
            reverb_rt60_s: value.reverb_rt60_s,
            reverb_predelay_ms: value.reverb_predelay_ms,
            air_absorption: value.air_absorption,
            tracking_address: value.tracking_address,
            tracking_format: value.tracking_format,
            tracking_smoothing: value.tracking_smoothing,
            tracking_invert: value.tracking_invert,
            osc_rx_port: value.osc_rx_port,
        }
    }
}

impl From<PlaybackOmniphonyAudioSettings> for StoredOmniphonyAudioSettings {
    fn from(value: PlaybackOmniphonyAudioSettings) -> Self {
        Self {
            headphones: value.headphones,
            hrir_source: value.hrir_source,
            sofa_path: value.sofa_path,
            pinna_preset: value.pinna_preset,
            pinna_d_scale_pct: value.pinna_d_scale_pct,
            pinna_depth_pct: value.pinna_depth_pct,
            prtf_frequency_scale_pct: value.prtf_frequency_scale_pct,
            prtf_depth_pct: value.prtf_depth_pct,
            unit_scale_m: value.unit_scale_m,
            head_radius_m: value.head_radius_m,
            reflections_enabled: value.reflections_enabled,
            reflection_level: value.reflection_level,
            room_width_m: value.room_width_m,
            room_depth_m: value.room_depth_m,
            room_height_m: value.room_height_m,
            reverb_enabled: value.reverb_enabled,
            reverb_level: value.reverb_level,
            reverb_rt60_s: value.reverb_rt60_s,
            reverb_predelay_ms: value.reverb_predelay_ms,
            air_absorption: value.air_absorption,
            tracking_address: value.tracking_address,
            tracking_format: value.tracking_format,
            tracking_smoothing: value.tracking_smoothing,
            tracking_invert: value.tracking_invert,
            osc_rx_port: value.osc_rx_port,
        }
    }
}

impl From<&StoredOmniphonyAudioSettings> for SlintOmniphonyAudioSettings {
    fn from(value: &StoredOmniphonyAudioSettings) -> Self {
        Self {
            headphones: value.headphones,
            hrir_source: value.hrir_source.clone().into(),
            sofa_path: value.sofa_path.clone().into(),
            pinna_preset: value.pinna_preset.clone().into(),
            pinna_d_scale_pct: f32::from(value.pinna_d_scale_pct),
            pinna_depth_pct: f32::from(value.pinna_depth_pct),
            prtf_frequency_scale_pct: f32::from(value.prtf_frequency_scale_pct),
            prtf_depth_pct: f32::from(value.prtf_depth_pct),
            unit_scale_m: value.unit_scale_m,
            head_radius_cm: value.head_radius_m * 100.0,
            reflections_enabled: value.reflections_enabled,
            reflection_level: value.reflection_level,
            room_width_m: value.room_width_m,
            room_depth_m: value.room_depth_m,
            room_height_m: value.room_height_m,
            reverb_enabled: value.reverb_enabled,
            reverb_level: value.reverb_level,
            reverb_rt60_s: value.reverb_rt60_s,
            reverb_predelay_ms: value.reverb_predelay_ms,
            air_absorption: value.air_absorption,
            tracking_address: value.tracking_address.clone().into(),
            tracking_format: value.tracking_format.clone().into(),
            tracking_smoothing: value.tracking_smoothing,
            tracking_invert: value.tracking_invert,
            osc_rx_port: i32::from(value.osc_rx_port),
        }
    }
}

fn spatial_audio_mode_from_value(value: &str) -> Option<SpatialAudioMode> {
    match value.trim().to_ascii_lowercase().as_str() {
        "disabled" => Some(SpatialAudioMode::Disabled),
        "omniphony" | "omniphony 3d" | "omniphony-spatial" => {
            Some(SpatialAudioMode::OmniphonySpatial)
        }
        "binaural-hrtf" | "binaural hrtf" => Some(SpatialAudioMode::BinauralHrtf),
        "surround-matrix" | "7.1 virtual surround" => Some(SpatialAudioMode::SurroundMatrix),
        _ => None,
    }
}

fn spatial_audio_mode_id(mode: SpatialAudioMode) -> &'static str {
    match mode {
        SpatialAudioMode::Disabled => "disabled",
        SpatialAudioMode::OmniphonySpatial => "omniphony",
        SpatialAudioMode::BinauralHrtf => "binaural-hrtf",
        SpatialAudioMode::SurroundMatrix => "surround-matrix",
    }
}

fn spatial_audio_mode_label(mode: SpatialAudioMode) -> &'static str {
    match mode {
        SpatialAudioMode::Disabled => "Disabled",
        SpatialAudioMode::OmniphonySpatial => "Omniphony 3D",
        SpatialAudioMode::BinauralHrtf => "Binaural HRTF",
        SpatialAudioMode::SurroundMatrix => "7.1 Virtual Surround",
    }
}

fn mutate_omniphony_settings(
    state: &Arc<Mutex<StoredOmniphonyAudioSettings>>,
    update: impl FnOnce(&mut StoredOmniphonyAudioSettings),
) -> StoredOmniphonyAudioSettings {
    let mut settings = state
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    update(&mut settings);
    *settings = settings.clone().sanitize();
    settings.clone()
}

fn apply_omniphony_settings(
    settings: StoredOmniphonyAudioSettings,
    ui: Option<&MainWindow>,
    playback: Option<&NativePlaybackBridge>,
) {
    if let Some(ui) = ui {
        ui.set_settings_omniphony_audio((&settings).into());
        ui.set_settings_spatial_audio_status("Applying Omniphony settings…".into());
    }
    if let Some(playback) = playback {
        playback.configure_omniphony_audio(settings.clone().into());
    }
    tokio::spawn(async move {
        let serialized = match serde_json::to_string(&settings) {
            Ok(serialized) => serialized,
            Err(error) => {
                tracing::warn!(%error, "could not serialize Omniphony audio settings");
                return;
            }
        };
        if let Err(error) = crate::db::set_setting(OMNIPHONY_AUDIO_SETTING, &serialized).await {
            tracing::warn!(%error, "could not persist Omniphony audio settings");
        }
    });
}

fn change_omniphony_string(settings: &mut StoredOmniphonyAudioSettings, key: &str, value: &str) {
    match key {
        "hrir_source" => settings.hrir_source = value.to_owned(),
        "sofa_path" => settings.sofa_path = value.trim().to_owned(),
        "pinna_preset" => settings.pinna_preset = value.to_owned(),
        "tracking_address" => settings.tracking_address = value.trim().to_owned(),
        "tracking_format" => settings.tracking_format = value.to_owned(),
        _ => tracing::warn!(key, "ignored unknown Omniphony string setting"),
    }
}

fn change_omniphony_number(settings: &mut StoredOmniphonyAudioSettings, key: &str, value: f32) {
    match key {
        "pinna_d_scale_pct" => settings.pinna_d_scale_pct = value.round() as u16,
        "pinna_depth_pct" => settings.pinna_depth_pct = value.round() as u16,
        "prtf_frequency_scale_pct" => {
            settings.prtf_frequency_scale_pct = value.round() as u16;
        }
        "prtf_depth_pct" => settings.prtf_depth_pct = value.round() as u16,
        "unit_scale_m" => settings.unit_scale_m = value,
        "head_radius_cm" => settings.head_radius_m = value / 100.0,
        "reflection_level" => settings.reflection_level = value,
        "room_width_m" => settings.room_width_m = value,
        "room_depth_m" => settings.room_depth_m = value,
        "room_height_m" => settings.room_height_m = value,
        "reverb_level" => settings.reverb_level = value,
        "reverb_rt60_s" => settings.reverb_rt60_s = value,
        "reverb_predelay_ms" => settings.reverb_predelay_ms = value,
        "tracking_smoothing" => settings.tracking_smoothing = value,
        "osc_rx_port" => settings.osc_rx_port = value.round().clamp(1.0, 65_535.0) as u16,
        _ => tracing::warn!(key, "ignored unknown Omniphony numeric setting"),
    }
}

fn change_omniphony_bool(settings: &mut StoredOmniphonyAudioSettings, key: &str, value: bool) {
    match key {
        "headphones" => settings.headphones = value,
        "reflections_enabled" => settings.reflections_enabled = value,
        "reverb_enabled" => settings.reverb_enabled = value,
        "air_absorption" => settings.air_absorption = value,
        "tracking_invert" => settings.tracking_invert = value,
        _ => tracing::warn!(key, "ignored unknown Omniphony boolean setting"),
    }
}

pub(crate) fn update_profile_settings(
    runtime: &Arc<Runtime<DesktopEnv, AppModel>>,
    update: impl FnOnce(&mut ProfileSettings),
) {
    let Ok(model) = runtime.model() else {
        return;
    };
    let mut settings = model.ctx.profile.settings.clone();
    drop(model);
    update(&mut settings);
    runtime.dispatch(RuntimeAction {
        field: Some(AppModelField::Ctx),
        action: Action::Ctx(ActionCtx::UpdateSettings(settings)),
    });
}

struct InterfaceLanguage {
    name: &'static str,
    locale: &'static str,
    code: &'static str,
}

const INTERFACE_LANGUAGES: &[InterfaceLanguage] = &[
    InterfaceLanguage {
        name: "العربية",
        locale: "ar-AR",
        code: "ara",
    },
    InterfaceLanguage {
        name: "Беларуская",
        locale: "be-BY",
        code: "bel",
    },
    InterfaceLanguage {
        name: "български език",
        locale: "bg-BG",
        code: "bul",
    },
    InterfaceLanguage {
        name: "বাংলা",
        locale: "bn-BD",
        code: "ben",
    },
    InterfaceLanguage {
        name: "català",
        locale: "ca-ES",
        code: "cat",
    },
    InterfaceLanguage {
        name: "čeština",
        locale: "cs-CZ",
        code: "ces",
    },
    InterfaceLanguage {
        name: "dansk",
        locale: "da-DK",
        code: "dan",
    },
    InterfaceLanguage {
        name: "Deutsch",
        locale: "de-DE",
        code: "deu",
    },
    InterfaceLanguage {
        name: "ελληνικά",
        locale: "el-GR",
        code: "ell",
    },
    InterfaceLanguage {
        name: "English",
        locale: "en-US",
        code: "eng",
    },
    InterfaceLanguage {
        name: "Esperanto",
        locale: "eo-EO",
        code: "epo",
    },
    InterfaceLanguage {
        name: "español",
        locale: "es-ES",
        code: "spa",
    },
    InterfaceLanguage {
        name: "Eesti",
        locale: "et-EE",
        code: "est",
    },
    InterfaceLanguage {
        name: "euskara",
        locale: "eu-ES",
        code: "eus",
    },
    InterfaceLanguage {
        name: "فارسی",
        locale: "fa-IR",
        code: "fas",
    },
    InterfaceLanguage {
        name: "Suomi",
        locale: "fi-FI",
        code: "fin",
    },
    InterfaceLanguage {
        name: "Français",
        locale: "fr-FR",
        code: "fra",
    },
    InterfaceLanguage {
        name: "עברית",
        locale: "he-IL",
        code: "heb",
    },
    InterfaceLanguage {
        name: "हिन्दी",
        locale: "hi-IN",
        code: "hin",
    },
    InterfaceLanguage {
        name: "hrvatski jezik",
        locale: "hr-HR",
        code: "hrv",
    },
    InterfaceLanguage {
        name: "magyar",
        locale: "hu-HU",
        code: "hun",
    },
    InterfaceLanguage {
        name: "Bahasa Indonesia",
        locale: "id-ID",
        code: "ind",
    },
    InterfaceLanguage {
        name: "italiano",
        locale: "it-IT",
        code: "ita",
    },
    InterfaceLanguage {
        name: "日本語 (にほんご)",
        locale: "ja-JP",
        code: "jpn",
    },
    InterfaceLanguage {
        name: "한국어",
        locale: "ko-KR",
        code: "kor",
    },
    InterfaceLanguage {
        name: "Lietuvių",
        locale: "lt-LT",
        code: "lit",
    },
    InterfaceLanguage {
        name: "македонски јазик",
        locale: "mk-MK",
        code: "mkd",
    },
    InterfaceLanguage {
        name: "ဗမာစာ",
        locale: "my-BM",
        code: "mya",
    },
    InterfaceLanguage {
        name: "नेपाली",
        locale: "ne-NP",
        code: "nep",
    },
    InterfaceLanguage {
        name: "Norsk bokmål",
        locale: "nb-NO",
        code: "nob",
    },
    InterfaceLanguage {
        name: "Nederlands",
        locale: "nl-NL",
        code: "nld",
    },
    InterfaceLanguage {
        name: "Norsk nynorsk",
        locale: "nn-NO",
        code: "nno",
    },
    InterfaceLanguage {
        name: "ਪੰਜਾਬੀ",
        locale: "pa-IN",
        code: "pan",
    },
    InterfaceLanguage {
        name: "język polski",
        locale: "pl-PL",
        code: "pol",
    },
    InterfaceLanguage {
        name: "português Brazil",
        locale: "pt-BR",
        code: "por",
    },
    InterfaceLanguage {
        name: "português",
        locale: "pt-PT",
        code: "por",
    },
    InterfaceLanguage {
        name: "Română",
        locale: "ro-RO",
        code: "ron",
    },
    InterfaceLanguage {
        name: "русский язык",
        locale: "ru-RU",
        code: "rus",
    },
    InterfaceLanguage {
        name: "Slovenčina",
        locale: "sk-SK",
        code: "slk",
    },
    InterfaceLanguage {
        name: "slovenski jezik",
        locale: "sl-SL",
        code: "slv",
    },
    InterfaceLanguage {
        name: "српски језик",
        locale: "sr-RS",
        code: "srp",
    },
    InterfaceLanguage {
        name: "Svenska",
        locale: "sv-SE",
        code: "swe",
    },
    InterfaceLanguage {
        name: "தமிழ்",
        locale: "ta-IN",
        code: "tam",
    },
    InterfaceLanguage {
        name: "తెలుగు",
        locale: "te-IN",
        code: "tel",
    },
    InterfaceLanguage {
        name: "Türkçe",
        locale: "tr-TR",
        code: "tur",
    },
    InterfaceLanguage {
        name: "українська мова",
        locale: "uk-UA",
        code: "ukr",
    },
    InterfaceLanguage {
        name: "اُرْدُو",
        locale: "ur-PK",
        code: "urd",
    },
    InterfaceLanguage {
        name: "Tiếng Việt",
        locale: "vi-VN",
        code: "vie",
    },
    InterfaceLanguage {
        name: "中文(中华人民共和国)",
        locale: "zh-CN",
        code: "zho",
    },
    InterfaceLanguage {
        name: "中文(香港特别行政區)",
        locale: "zh-HK",
        code: "zho",
    },
    InterfaceLanguage {
        name: "中文(台灣)",
        locale: "zh-TW",
        code: "zho",
    },
];

fn legacy_language_code(value: &str) -> &str {
    match value {
        "ar" => "ara",
        "be" => "bel",
        "bg" => "bul",
        "bn" => "ben",
        "ca" => "cat",
        "cs" | "cze" => "ces",
        "da" => "dan",
        "de" | "ger" => "deu",
        "el" | "gre" => "ell",
        "en" => "eng",
        "eo" => "epo",
        "es" => "spa",
        "et" => "est",
        "eu" | "baq" => "eus",
        "fa" | "per" => "fas",
        "fi" => "fin",
        "fr" | "fre" => "fra",
        "he" => "heb",
        "hi" => "hin",
        "hr" | "scr" => "hrv",
        "hu" => "hun",
        "id" => "ind",
        "it" => "ita",
        "ja" => "jpn",
        "ko" => "kor",
        "lt" => "lit",
        "mk" | "mac" => "mkd",
        "my" | "bur" => "mya",
        "nb" => "nob",
        "ne" => "nep",
        "nl" | "dut" => "nld",
        "nn" => "nno",
        "pa" => "pan",
        "pl" => "pol",
        "pt" => "por",
        "ro" | "rum" => "ron",
        "ru" => "rus",
        "sk" | "slo" => "slk",
        "sl" => "slv",
        "sr" | "scc" => "srp",
        "sv" => "swe",
        "ta" => "tam",
        "te" => "tel",
        "tr" => "tur",
        "uk" => "ukr",
        "ur" => "urd",
        "vi" => "vie",
        "zh" | "chi" => "zho",
        _ => value,
    }
}

fn find_interface_language(value: &str) -> Option<&'static InterfaceLanguage> {
    let value = value.trim();
    INTERFACE_LANGUAGES
        .iter()
        .find(|language| {
            language.name == value
                || language.locale.eq_ignore_ascii_case(value)
                || language.code.eq_ignore_ascii_case(value)
        })
        .or_else(|| {
            let normalized = value.to_ascii_lowercase();
            let code = legacy_language_code(&normalized);
            INTERFACE_LANGUAGES
                .iter()
                .find(|language| language.code == code)
        })
}

fn interface_language_code(value: &str) -> String {
    find_interface_language(value)
        .map(|language| language.locale)
        .unwrap_or_else(|| value.trim())
        .to_owned()
}

fn language_code(value: &str) -> String {
    find_interface_language(value)
        .map(|language| language.code)
        .unwrap_or_else(|| value.trim())
        .to_owned()
}

fn language_display(value: &str) -> String {
    find_interface_language(value)
        .map(|language| language.name)
        .unwrap_or(value)
        .to_owned()
}

fn map_interface_language_to_locale(value: &str) -> &'static str {
    find_interface_language(value)
        .map(|language| language.locale)
        .unwrap_or("en-US")
}

fn interface_language_options() -> slint::ModelRc<slint::SharedString> {
    let preferred_locale = sys_locale::get_locale()
        .map(|locale| locale.replace('_', "-"))
        .and_then(|locale| {
            INTERFACE_LANGUAGES
                .iter()
                .find(|language| language.locale.eq_ignore_ascii_case(&locale))
                .or_else(|| {
                    let language_code = locale.get(..2)?;
                    INTERFACE_LANGUAGES.iter().find(|language| {
                        language
                            .locale
                            .get(..2)
                            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(language_code))
                    })
                })
        })
        .map(|language| language.locale)
        .unwrap_or("en-US");

    let mut languages = INTERFACE_LANGUAGES.iter().collect::<Vec<_>>();
    languages.sort_by_key(|language| language.name.to_lowercase());
    if let Some(index) = languages
        .iter()
        .position(|language| language.locale == preferred_locale)
    {
        let preferred = languages.remove(index);
        languages.insert(0, preferred);
    }

    let names = languages
        .into_iter()
        .map(|language| slint::SharedString::from(language.name))
        .collect::<Vec<_>>();
    slint::ModelRc::new(slint::VecModel::from(names))
}

fn format_cache_size(bytes: f64) -> String {
    if bytes <= 0.0 {
        "No Caching".to_string()
    } else if bytes >= 1024.0 * 1024.0 * 1024.0 * 1024.0 {
        "Infinite".to_string()
    } else {
        let gb = bytes / 1024.0 / 1024.0 / 1024.0;
        format!("{:.1} GiB", gb)
    }
}

fn color_to_hex(color: slint::Color) -> String {
    format!(
        "#{:02X}{:02X}{:02X}{:02X}",
        color.red(),
        color.green(),
        color.blue(),
        color.alpha()
    )
}

fn update_streaming_server_settings(
    runtime: &Arc<Runtime<DesktopEnv, AppModel>>,
    update: impl FnOnce(&mut StreamingServerSettings),
) {
    let Ok(model) = runtime.model() else {
        return;
    };
    let Loadable::Ready(mut settings) = model.streaming_server.settings.clone() else {
        return;
    };
    drop(model);
    update(&mut settings);
    runtime.dispatch(RuntimeAction {
        field: Some(AppModelField::StreamingServer),
        action: Action::StreamingServer(ActionStreamingServer::UpdateSettings(settings)),
    });
}

/// Shows the options of the selected streaming server (read from its /settings), as the web player does.
fn load_server_options(conn: Arc<AppServerConnector>, ui_weak: slint::Weak<MainWindow>) {
    tokio::spawn(async move {
        match conn.get_settings_snapshot().await {
            Ok(snapshot) => {
                let settings = snapshot.settings;
                let server_version = snapshot.server_version;
                let cache_size_str = format_cache_size(settings.cache_size);
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = ui_weak.upgrade() {
                        ui.set_torrent_cache_size(cache_size_str.into());
                        ui.set_settings_streaming_seeding(settings.seeding_enabled);
                        ui.set_settings_streaming_dht(settings.bt_enable_dht);
                        ui.set_settings_streaming_pex(settings.bt_enable_pex);
                        ui.set_settings_streaming_lsd(settings.bt_enable_lsd);
                        ui.set_settings_server_version(server_version.into());
                        let max_conn = settings.bt_max_connections;
                        let profile_str = if max_conn >= 200 {
                            "Ultra Fast"
                        } else if max_conn >= 100 {
                            "Fast"
                        } else {
                            "Default"
                        };
                        ui.set_settings_torrent_profile(profile_str.into());
                    }
                });
            }
            Err(error) => tracing::warn!(%error, url = %conn.server_url(), "could not load streaming server options"),
        }
    });
}

fn current_auth_key(runtime: &Arc<Runtime<DesktopEnv, AppModel>>) -> Option<String> {
    let model = runtime.model().ok()?;
    model.ctx.profile.auth.as_ref().map(|auth| auth.key.0.clone())
}

fn set_account_status(ui_weak: &slint::Weak<MainWindow>, message: String) {
    let ui_weak = ui_weak.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_settings_account_profiles_status(message.into());
        }
    });
}

/// Loads the account profiles and their avatar images into the Manage profiles page.
static PICK_PROFILE_ON_START: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn refresh_account_profiles(runtime: Arc<Runtime<DesktopEnv, AppModel>>, ui_weak: slint::Weak<MainWindow>, status: Option<String>) {
    tokio::spawn(async move {
        let Some(key) = current_auth_key(&runtime) else {
            PICK_PROFILE_ON_START.store(false, std::sync::atomic::Ordering::Relaxed);
            set_account_status(&ui_weak, "Log in with your Stremio account to manage profiles.".to_owned());
            return;
        };
        let listed = match crate::account_profiles::list(&key).await {
            Ok(listed) => listed,
            Err(error) => {
                PICK_PROFILE_ON_START.store(false, std::sync::atomic::Ordering::Relaxed);
                set_account_status(&ui_weak, format!("Could not load profiles: {error}"));
                return;
            }
        };
        let mut images = Vec::new();
        for profile in &listed.profiles {
            let path = match profile.image_url() {
                Some(url) => crate::account_profiles::cached_image(&url).await,
                None => None,
            };
            images.push(path);
        }
        let mut avatars = Vec::new();
        for index in 0..crate::account_profiles::AVATAR_COUNT {
            avatars.push(crate::account_profiles::cached_image(&crate::account_profiles::avatar_url(index)).await);
        }
        let can_manage = listed.current_is_master || crate::account_profiles::stored_master_key().await.is_some();
        let _ = slint::invoke_from_event_loop(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let items: Vec<crate::AccountProfileItem> = listed
                .profiles
                .iter()
                .zip(images)
                .map(|(profile, path)| {
                    let image = path.and_then(|p| slint::Image::load_from_path(&p).ok());
                    crate::AccountProfileItem {
                        id: profile.id.clone().into(),
                        name: profile.name.clone().into(),
                        has_image: image.is_some(),
                        image: image.unwrap_or_default(),
                        is_master: profile.is_master,
                        current: profile.current,
                        has_pin: profile.has_pin,
                        avatar: profile.avatar.unwrap_or(-1),
                    }
                })
                .collect();
            let avatar_images: Vec<slint::Image> = avatars
                .into_iter()
                .map(|p| p.and_then(|p| slint::Image::load_from_path(&p).ok()).unwrap_or_default())
                .collect();
            if let Some(current) = items.iter().find(|item| item.current) {
                ui.set_account_profile_name(current.name.clone());
                ui.set_account_profile_image(current.image.clone());
                ui.set_has_account_profile_image(current.has_image);
            } else {
                ui.set_account_profile_name("".into());
                ui.set_has_account_profile_image(false);
            }
            let pick_on_start = PICK_PROFILE_ON_START.swap(false, std::sync::atomic::Ordering::Relaxed);
            let profile_count = items.len();
            ui.set_settings_account_profiles(slint::ModelRc::new(slint::VecModel::from(items)));
            if pick_on_start && profile_count > 1 {
                ui.set_profile_picker_open(true);
            }
            ui.set_settings_account_avatar_images(slint::ModelRc::new(slint::VecModel::from(avatar_images)));
            ui.set_settings_account_can_manage(can_manage);
            ui.set_settings_account_profiles_status(status.unwrap_or_default().into());
        });
    });
}

pub(crate) const SERVER_CHOICE_SETTING: &str = "streaming_server_choice";

pub(crate) const TRANSCODING_MODE_SETTING: &str = "transcoding_mode";
const SERVER_LIST_SETTING: &str = "streaming_server_list";
const LOCAL_SERVER_URL: &str = "http://127.0.0.1:11470/";
/// Servers saved in the app (its own DB), so a server stays in the list after switching to
/// another one, for every account and profile. Only the user removes them; the local one stays.
static SAVED_SERVERS: std::sync::RwLock<Vec<String>> = std::sync::RwLock::new(Vec::new());
static REMOVED_SERVERS: std::sync::RwLock<Vec<String>> = std::sync::RwLock::new(Vec::new());

fn is_local_server(url: &str) -> bool {
    url::Url::parse(url).ok().and_then(|u| u.host_str().map(|h| h == "127.0.0.1" || h == "localhost")).unwrap_or(false)
}

fn normalize_server(url: &str) -> Option<String> {
    url::Url::parse(url.trim()).ok().map(|u| u.to_string())
}

async fn load_saved_servers() {
    let stored = crate::db::get_setting(SERVER_LIST_SETTING).await.ok().flatten();
    let mut list: Vec<String> = stored.as_deref().and_then(|v| serde_json::from_str(v).ok()).unwrap_or_default();
    if let Some(choice) = crate::db::get_setting(SERVER_CHOICE_SETTING).await.ok().flatten().and_then(|c| normalize_server(&c)) {
        if !list.contains(&choice) { list.push(choice); }
    }
    if !list.iter().any(|u| u == LOCAL_SERVER_URL) { list.insert(0, LOCAL_SERVER_URL.to_owned()); }
    let _ = crate::db::set_setting(SERVER_LIST_SETTING, &serde_json::to_string(&list).unwrap_or_default()).await;
    if let Ok(mut saved) = SAVED_SERVERS.write() { *saved = list; }
}

async fn change_saved_servers(url: String, keep: bool) {
    let Some(url) = normalize_server(&url) else { return };
    if !keep && is_local_server(&url) { return; }
    let mut list = SAVED_SERVERS.read().map(|l| l.clone()).unwrap_or_default();
    list.retain(|u| u != &url);
    if keep { list.push(url.clone()); }
    if let Ok(mut removed) = REMOVED_SERVERS.write() {
        removed.retain(|u| u != &url);
        if !keep { removed.push(url.clone()); }
    }
    let _ = crate::db::set_setting(SERVER_LIST_SETTING, &serde_json::to_string(&list).unwrap_or_default()).await;
    if let Ok(mut saved) = SAVED_SERVERS.write() { *saved = list; }
}

fn push_server_list(ui_weak: slint::Weak<MainWindow>) {
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = ui_weak.upgrade() {
            let mut urls: Vec<String> = ui.get_settings_streaming_server_urls().iter().map(|s| s.to_string()).collect();
            for saved in SAVED_SERVERS.read().map(|l| l.clone()).unwrap_or_default() {
                if !urls.contains(&saved) { urls.push(saved); }
            }
            let removed = REMOVED_SERVERS.read().map(|l| l.clone()).unwrap_or_default();
            urls.retain(|u| !removed.contains(u) || is_local_server(u));
            urls.sort_unstable();
            urls.dedup();
            ui.set_settings_streaming_server_urls(slint::ModelRc::new(slint::VecModel::from(
                urls.into_iter().map(slint::SharedString::from).collect::<Vec<_>>(),
            )));
        }
    });
}
static SERVER_TRANSCODE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static SERVER_BASE: std::sync::RwLock<String> = std::sync::RwLock::new(String::new());

/// "Central server" transcoding: play the server's HLS (converted on the server GPU) instead of
/// the original file, when the selected server is remote and the URL is served by it.
pub(crate) fn server_transcode_url(url: String) -> String {
    if !SERVER_TRANSCODE.load(std::sync::atomic::Ordering::Relaxed) {
        return url;
    }
    let base = SERVER_BASE.read().map(|b| b.trim_end_matches('/').to_owned()).unwrap_or_default();
    let remote = url::Url::parse(&base)
        .ok()
        .and_then(|u| u.host_str().map(|h| h != "127.0.0.1" && h != "localhost"))
        .unwrap_or(false);
    if !remote || !url.starts_with(&base) || url.contains("/hlsv2/") {
        return url;
    }
    let id = url[base.len()..].trim_start_matches('/').split('/').next().unwrap_or("app").to_owned();
    let encoded: String = url::form_urlencoded::byte_serialize(url.as_bytes()).collect();
    // The app keeps multichannel audio (up to 5.1); browsers get stereo.
    format!("{base}/hlsv2/{id}/master.m3u8?mediaURL={encoded}&forceTranscoding=1&maxAudioChannels=6")
}

/// Add-on subtitles go through the selected remote server, which keeps a shared copy of
/// each subtitle chosen (with the film) for every account and profile.
pub(crate) fn server_subtitle_url(url: String) -> String {
    let base = SERVER_BASE.read().map(|b| b.trim_end_matches('/').to_owned()).unwrap_or_default();
    let remote = url::Url::parse(&base)
        .ok()
        .and_then(|u| u.host_str().map(|h| h != "127.0.0.1" && h != "localhost"))
        .unwrap_or(false);
    if !remote || !(url.starts_with("http://") || url.starts_with("https://")) || url.starts_with(&base) {
        return url;
    }
    let encoded: String = url::form_urlencoded::byte_serialize(url.as_bytes()).collect();
    format!("{base}/subtitles.srt?from={encoded}")
}

// ── Server Config: Dashboard and Cache Config of the selected streaming server ──
// Everything is read from and saved on the server itself (pins, cache size), so the
// values stay there for every app and the web player, even without this app.

fn sc_base() -> String {
    SERVER_BASE.read().map(|b| b.trim_end_matches('/').to_owned()).unwrap_or_default()
}

fn sc_is_local(base: &str) -> bool {
    url::Url::parse(base)
        .ok()
        .and_then(|u| u.host_str().map(|h| h == "127.0.0.1" || h == "localhost"))
        .unwrap_or(true)
}

fn sc_bytes(b: f64) -> String {
    let gb = b / 1024.0 / 1024.0 / 1024.0;
    if gb >= 1.0 { format!("{gb:.1} GB") } else { format!("{:.0} MB", b / 1024.0 / 1024.0) }
}

fn sc_speed(b: f64) -> String {
    let mb = b / 1024.0 / 1024.0;
    if mb >= 1.0 { format!("{mb:.1} MB/s") } else { format!("{:.0} KB/s", b / 1024.0) }
}

fn sc_uptime(secs: u64) -> String {
    let (d, h, m) = (secs / 86400, (secs % 86400) / 3600, (secs % 3600) / 60);
    if d > 0 { format!("up {d}d {h}h") } else if h > 0 { format!("up {h}h {m}m") } else { format!("up {m}m") }
}

fn sc_ago(iso: &str) -> String {
    let Ok(t) = chrono::DateTime::parse_from_rfc3339(iso) else { return String::new() };
    let secs = (chrono::Utc::now() - t.with_timezone(&chrono::Utc)).num_seconds().max(0);
    if secs < 120 { "now".into() } else if secs < 7200 { format!("{} min ago", secs / 60) } else if secs < 172800 { format!("{} h ago", secs / 3600) } else { format!("{} days ago", secs / 86400) }
}

async fn sc_get(client: &reqwest::Client, url: &str) -> Result<serde_json::Value, String> {
    let resp = client.get(url).send().await.map_err(|e| e.to_string())?;
    let status = resp.status();
    if !status.is_success() {
        let text = resp.text().await.unwrap_or_default();
        return Err(if text.is_empty() { status.to_string() } else { text });
    }
    resp.json::<serde_json::Value>().await.map_err(|e| e.to_string())
}

async fn sc_refresh(client: &reqwest::Client, ui_weak: &slint::Weak<MainWindow>, filter: i32, error: Option<String>) {
    let base = sc_base();
    let kind = if sc_is_local(&base) { "Local server (this device)" } else { "Central server" };
    let dash = sc_get(client, &format!("{base}/dashboard.json")).await;
    let list = sc_get(client, &format!("{base}/cache/list")).await;
    let mut d = crate::ServerDash { kind: kind.into(), url: base.clone().into(), ..Default::default() };
    let mut torrents = Vec::new();
    let mut items = Vec::new();
    match &dash {
        Ok(v) => {
            d.online = true;
            let s = &v["server"];
            d.version = format!("v{}", s["version"].as_str().unwrap_or("?")).into();
            d.uptime = sc_uptime(s["uptimeSecs"].as_u64().unwrap_or(0)).into();
            let c = &v["cache"];
            let used = c["used"].as_f64().unwrap_or(0.0);
            let limit = c["limit"].as_f64().unwrap_or(0.0);
            let pinned = c["pinnedBytes"].as_f64().unwrap_or(0.0);
            d.cache_text = format!("{} used", sc_bytes(used)).into();
            d.cache_sub = if limit > 0.0 { format!("limit {}", sc_bytes(limit)) } else { "no limit".into() }.into();
            d.cache_fraction = if limit > 0.0 { (used / limit) as f32 } else { 0.0 };
            d.pinned_fraction = if limit > 0.0 { (pinned / limit) as f32 } else { 0.0 };
            d.pinned_text = format!("{} pinned", sc_bytes(pinned)).into();
            let n = &v["network"];
            d.net_text = format!("↓ {}", sc_speed(n["downloadSpeed"].as_f64().unwrap_or(0.0))).into();
            d.net_sub = format!("↑ {} · {} peers", sc_speed(n["uploadSpeed"].as_f64().unwrap_or(0.0)), n["peers"].as_u64().unwrap_or(0)).into();
            d.torrents_text = format!("{} in cache", c["count"].as_u64().unwrap_or(0)).into();
            d.torrents_sub = format!("{} downloading · {} pinned", c["downloading"].as_u64().unwrap_or(0), c["pinned"].as_u64().unwrap_or(0)).into();
            let enc: Vec<String> = v["transcoding"]["encoders"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect()).unwrap_or_default();
            let profile = v["transcoding"]["profile"].as_str().unwrap_or("").to_owned();
            d.transcode_text = if profile.is_empty() || profile == "none" || profile == "disabled" { "CPU".to_owned() } else { format!("GPU {}", profile.to_uppercase()) }.into();
            d.transcode_sub = format!("{} HLS sessions", v["transcoding"]["hlsSessions"].as_u64().unwrap_or(0)).into();
            d.encoders = if enc.is_empty() { "none".into() } else { enc.join(", ") }.into();
            d.profile = match s["maxConnections"].as_u64() { Some(c) if c >= 400 => format!("Ultra Fast ({c} connections)"), Some(c) if c >= 200 => format!("Fast ({c} connections)"), Some(c) => format!("Default ({c} connections)"), None => "?".into() }.into();
            d.memory = s["rssBytes"].as_f64().map(sc_bytes).unwrap_or_default().into();
            d.interfaces = s["interfaces"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", ")).unwrap_or_default().into();
            d.myplaylist = format!("{} films from the cache, shared by every account", c["count"].as_u64().unwrap_or(0)).into();
            d.subtitles = format!("{}", c["subtitles"].as_u64().unwrap_or(0)).into();
            d.proxy = if s["proxyStreams"].as_bool() == Some(true) { "On" } else { "Off" }.into();
            let playing: Vec<String> = v["playing"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect()).unwrap_or_default();
            for t in v["torrents"].as_array().cloned().unwrap_or_default() {
                let hash = t["infoHash"].as_str().unwrap_or("").to_lowercase();
                let title = t["title"].as_str().or(t["name"].as_str()).unwrap_or(&hash).to_owned();
                torrents.push(crate::ServerTorrentRow {
                    title: title.into(),
                    progress: t["progress"].as_f64().unwrap_or(0.0) as f32,
                    speed: sc_speed(t["downloadSpeed"].as_f64().unwrap_or(0.0)).into(),
                    peers: format!("{} peers", t["peers"].as_u64().unwrap_or(0)).into(),
                    playing: playing.contains(&hash),
                });
            }
        }
        Err(e) => {
            d.status = format!("The server did not answer the Server Config request ({e}).").into();
        }
    }
    if let Ok(v) = &list {
        for it in v["items"].as_array().cloned().unwrap_or_default() {
            let state = it["state"].as_str().unwrap_or("");
            let pinned = it["pinned"].as_bool() == Some(true);
            let keep = match filter { 1 => pinned, 2 => state == "downloading", 3 => state == "complete", _ => true };
            if !keep { continue; }
            let progress = it["progress"].as_f64().unwrap_or(0.0);
            let playing = it["playing"].as_bool() == Some(true);
            let pct = (progress * 100.0).round();
            let state_text = if playing { format!("Playing · {pct}%") } else { match state { "complete" => "Complete".to_owned(), "downloading" => format!("Downloading {pct}% · {}", sc_speed(it["downloadSpeed"].as_f64().unwrap_or(0.0))), _ => format!("Stopped at {pct}%") } };
            let name = it["name"].as_str().unwrap_or("").to_owned();
            let title = it["title"].as_str().map(str::to_owned).unwrap_or_else(|| name.clone());
            let subs = it["subtitles"].as_u64().unwrap_or(0);
            let last = it["lastActivity"].as_str().map(sc_ago).unwrap_or_default();
            let detail = format!("{name} · {subs} subtitles · {last}");
            let (sub_label, sub_action) = sc_subtitle_button(&it["central"], false);
            items.push(crate::ServerCacheItem {
                sub_label: sub_label.into(),
                sub_action: sub_action.into(),
                hash: it["infoHash"].as_str().unwrap_or("").into(),
                title: title.into(),
                detail: detail.into(),
                size: sc_bytes(it["size"].as_f64().unwrap_or(0.0)).into(),
                state: state_text.into(),
                progress: progress as f32,
                complete: state == "complete",
                downloading: state == "downloading",
                pinned,
                playing,
            });
        }
    }
    // A status line (result of an action) stays visible for 12 s.
    {
        let mut st = SC_STATUS.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(e) = error {
            *st = Some((e, std::time::Instant::now()));
        }
        if let Some((msg, at)) = st.as_ref() {
            if at.elapsed().as_secs() < 12 {
                d.status = msg.clone().into();
            } else {
                *st = None;
            }
        }
    }
    let ui_weak = ui_weak.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_settings_sc_dash(d);
            ui.set_settings_sc_torrents(std::rc::Rc::new(slint::VecModel::from(torrents)).into());
            ui.set_settings_sc_items(std::rc::Rc::new(slint::VecModel::from(items)).into());
        }
    });
}

/// (visible, filter) of the Server Config pages, read on the UI thread.
async fn sc_view(ui_weak: &slint::Weak<MainWindow>) -> (bool, i32) {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let ui_weak = ui_weak.clone();
    let _ = slint::invoke_from_event_loop(move || {
        let v = ui_weak.upgrade().map(|ui| {
            let c = ui.get_settings_active_category();
            (c == 9 || c == 10, ui.get_settings_sc_filter())
        });
        let _ = tx.send(v.unwrap_or((false, 0)));
    });
    rx.await.unwrap_or((false, 0))
}

// Server settings page: every variable of the selected server that can be changed (POST /settings).
struct ScField {
    key: &'static str,
    label: &'static str,
    desc: &'static str,
    kind: &'static str,
    unit: &'static str,
    options: &'static [(&'static str, &'static str)],
}

const fn scf(key: &'static str, label: &'static str, desc: &'static str, kind: &'static str, unit: &'static str) -> ScField {
    ScField { key, label, desc, kind, unit, options: &[] }
}

const SC_ENCRYPTION: &[(&str, &str)] = &[("Permitir", "0"), ("Exigir", "1"), ("Desligar", "2")];
const SC_PROXY: &[(&str, &str)] = &[("Nenhum", "0"), ("SOCKS4", "1"), ("SOCKS5", "2"), ("SOCKS5 com palavra-passe", "3"), ("HTTP", "4"), ("HTTP com palavra-passe", "5")];

const SC_FIELDS: &[ScField] = &[
    scf("", "Cache e reprodução", "", "section", ""),
    scf("cacheSize", "Tamanho da cache (GB)", "Espaço máximo em disco para os filmes descarregados. Acima disto, apaga os mais antigos (nunca os fixados). 0 = sem cache.", "number", "GB"),
    scf("proxyStreamsEnabled", "Proxy de streams", "Os links HTTP dos addons passam pelo servidor. Necessário para o web player tocar tudo.", "bool", ""),
    scf("transcodeProfile", "Perfil de transcodificação", "Hardware que converte o vídeo para HLS quando o cliente não suporta o formato. VAAPI = GPU Intel do servidor.", "select", ""),
    scf("seedingEnabled", "Partilhar (seeding)", "Envia aos outros peers as partes já descarregadas. Desligado poupa upload.", "bool", ""),
    scf("centralSubsAuto", "Central Subtitle automático", "Quando um filme acaba de descarregar, o servidor faz a legenda em português a partir do áudio (Whisper + tradução local). Leva cerca de 25 min por filme. Desligado (normal): só quando carrega em \"Make subtitle\" no Cache Config.", "bool", ""),
    scf("", "Rede torrent", "", "section", ""),
    scf("btMaxConnections", "Máximo de ligações", "Quantos peers BitTorrent ao mesmo tempo. 35 = Normal, 200 = Rápido, 400 = Ultra rápido. Não limita os clientes da rede interna.", "number", ""),
    scf("btMinPeersForStable", "Peers para stream estável", "Número de peers a partir do qual o servidor considera o stream estável e deixa de procurar mais.", "number", ""),
    scf("btDownloadSpeedSoftLimit", "Velocidade em segundo plano (MB/s)", "Ao sair a meio de um filme ou episódio, o download continua a esta velocidade até ficar completo (só se foi visto mais de um minuto). Abranda enquanto se vê outro que ainda esteja a descarregar. 0 = pára ao sair.", "number", "MB/s"),
    scf("btDownloadSpeedHardLimit", "Limite máximo de download (MB/s)", "Velocidade máxima de download de todos os torrents juntos. 0 = sem limite.", "number", "MB/s"),
    scf("btHandshakeTimeout", "Tempo de ligação a um peer (ms)", "Quanto espera pela resposta de um peer novo antes de desistir dele.", "number", ""),
    scf("btRequestTimeout", "Tempo de pedido de uma parte (ms)", "Quanto espera por uma parte do ficheiro antes de a pedir a outro peer.", "number", ""),
    scf("btEnableDht", "DHT", "Encontra peers sem depender dos trackers. Recomendado ligado.", "bool", ""),
    scf("btEnablePex", "Troca de peers (PEX)", "Os peers ligados indicam outros peers. Recomendado ligado.", "bool", ""),
    scf("btEnableLsd", "Descoberta local (LSD)", "Procura peers na rede local (outros clientes torrent em casa).", "bool", ""),
    ScField { key: "btEncryptionMode", label: "Encriptação", desc: "Permitir aceita peers com e sem encriptação. Exigir pode esconder o tráfego do operador mas reduz peers.", kind: "select", unit: "", options: SC_ENCRYPTION },
    scf("btAnonymousMode", "Modo anónimo", "Não envia a identificação do cliente aos peers e trackers. Pode reduzir peers.", "bool", ""),
    scf("btAllowMultipleConnectionsPerIp", "Várias ligações por IP", "Aceita mais de um peer com o mesmo IP (útil atrás de NAT).", "bool", ""),
    scf("btValidateHttpsTrackers", "Validar trackers HTTPS", "Verifica os certificados dos trackers HTTPS.", "bool", ""),
    scf("btSsrfMitigation", "Protecção SSRF", "Impede que trackers ou peers façam o servidor contactar endereços da rede interna.", "bool", ""),
    scf("", "Trackers e descoberta de peers", "", "section", ""),
    scf("trackersSourceUrl", "URL da lista de trackers", "Lista pública de trackers (um por linha) que o servidor descarrega, testa e ordena pelos mais rápidos. Vazio = lista por defeito (ngosang trackers_best).", "text", ""),
    scf("trackersMax", "Trackers a usar da lista", "Quantos dos trackers mais rápidos da lista são juntados a cada torrent. Mais trackers = mais peers, mas mais tráfego.", "number", ""),
    scf("trackersRefreshHours", "Actualização da lista (h)", "De quantas em quantas horas a lista é descarregada e testada outra vez.", "number", ""),
    scf("extraTrackers", "Trackers adicionais", "Trackers seus, separados por vírgula, juntados a todos os torrents além da lista.", "text", ""),
    scf("cachedTrackers", "Trackers em uso", "Os trackers da lista que estão a ser usados agora.", "readonly", ""),
    scf("trackersLastUpdated", "Lista actualizada em", "Última vez que a lista foi descarregada e testada.", "readonly", ""),
    scf("", "Interfaces e portas", "", "section", ""),
    scf("btListenInterfaces", "Interfaces de escuta", "Endereços e portas onde o servidor recebe peers. Ex.: 0.0.0.0:42000-42010,[::]:42000-42010. Abra estas portas no router para mais peers.", "text", ""),
    scf("btOutgoingInterfaces", "Interfaces de saída", "Placa de rede usada para ligar aos peers (por ex. uma VPN). Vazio = automática.", "text", ""),
    scf("btOutgoingPort", "Porta de saída", "Primeira porta local usada para ligar aos peers. 0 = qualquer.", "number", ""),
    scf("btNumOutgoingPorts", "Número de portas de saída", "Quantas portas a partir da porta de saída. 0 = qualquer.", "number", ""),
    scf("", "Proxy do torrent", "", "section", ""),
    ScField { key: "btProxyType", label: "Tipo de proxy", desc: "Envia o tráfego torrent por um proxy. Nenhum = ligação directa.", kind: "select", unit: "", options: SC_PROXY },
    scf("btProxyHost", "Endereço do proxy", "Nome ou IP do proxy.", "text", ""),
    scf("btProxyPort", "Porta do proxy", "Porta do proxy.", "number", ""),
    scf("btProxyUsername", "Utilizador do proxy", "Só para os tipos com palavra-passe.", "text", ""),
    scf("btProxyPassword", "Palavra-passe do proxy", "Só para os tipos com palavra-passe. Fica guardada no servidor.", "password", ""),
    scf("btProxyHostnames", "Resolver nomes no proxy", "Os nomes (trackers) são resolvidos pelo proxy e não pelo DNS local.", "bool", ""),
    scf("btProxyPeerConnections", "Peers pelo proxy", "As ligações aos peers também passam pelo proxy.", "bool", ""),
    scf("btProxyTrackerConnections", "Trackers pelo proxy", "Os pedidos aos trackers passam pelo proxy.", "bool", ""),
    scf("btProxySendHostInConnect", "Enviar nome no CONNECT", "Para proxies HTTP: envia o nome em vez do IP no pedido CONNECT.", "bool", ""),
    scf("", "Acesso remoto e actualizações", "", "section", ""),
    scf("remoteHttps", "Endpoint HTTPS (IP)", "IP usado no certificado *.stremio.rocks (o acesso https:12470 das TVs). Mudar só se o IP do servidor mudar.", "text", ""),
    scf("autoUpdateEnabled", "Actualizações automáticas", "Manter desligado: este servidor tem alterações locais que uma actualização apagaria.", "bool", ""),
    scf("updateChannel", "Canal de actualizações", "stable ou beta. Só conta se as actualizações automáticas estiverem ligadas.", "text", ""),
    scf("updateCheckIntervalHours", "Intervalo de verificação (h)", "De quantas em quantas horas procura actualizações.", "number", ""),
    scf("", "Informação (só leitura)", "", "section", ""),
    scf("serverVersion", "Versão do servidor", "Versão do programa do servidor.", "readonly", ""),
    scf("appPath", "Programa", "Onde está o executável do servidor.", "readonly", ""),
    scf("cacheRoot", "Pasta da cache", "Onde ficam os filmes, os .torrent e as legendas guardadas.", "readonly", ""),
];

const SC_GB: f64 = 1024.0 * 1024.0 * 1024.0;
const SC_MB: f64 = 1024.0 * 1024.0;

static SC_ENCODERS: std::sync::RwLock<Vec<String>> = std::sync::RwLock::new(Vec::new());

fn sc_norm(v: &serde_json::Value) -> String {
    v.as_str().map(str::to_owned).unwrap_or_else(|| v.to_string()).to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

fn sc_transcode_options() -> Vec<(String, serde_json::Value)> {
    let mut out = vec![("Automático".to_owned(), serde_json::Value::Null)];
    for e in SC_ENCODERS.read().map(|l| l.clone()).unwrap_or_default() {
        out.push((e.to_uppercase(), serde_json::Value::String(e)));
    }
    out.push(("Software (CPU)".to_owned(), serde_json::Value::String("none".into())));
    out
}

fn sc_display(f: &ScField, v: &serde_json::Value) -> String {
    match f.kind {
        "number" => {
            let n = v.as_f64().unwrap_or(0.0);
            match f.unit {
                "GB" => format!("{}", (n / SC_GB * 10.0).round() / 10.0),
                "MB/s" => format!("{}", (n / SC_MB * 10.0).round() / 10.0),
                _ => format!("{}", n.round() as i64),
            }
        }
        "select" => {
            let n = sc_norm(v);
            match f.key {
                "btEncryptionMode" => if n.starts_with("req") || n.starts_with("forc") { "Exigir" } else if n.starts_with("dis") { "Desligar" } else { "Permitir" }.to_owned(),
                "btProxyType" => {
                    let pw = n.contains("pw") || n.contains("password");
                    if n.starts_with("socks4") { "SOCKS4" } else if n.starts_with("socks5") { if pw { "SOCKS5 com palavra-passe" } else { "SOCKS5" } } else if n.starts_with("http") { if pw { "HTTP com palavra-passe" } else { "HTTP" } } else { "Nenhum" }.to_owned()
                }
                _ => sc_transcode_options().into_iter().find(|(_, val)| val == v).map(|(l, _)| l).unwrap_or_else(|| n.to_uppercase()),
            }
        }
        "readonly" => match v {
            serde_json::Value::Array(a) => format!("{} trackers", a.len()),
            serde_json::Value::Number(n) if f.key == "trackersLastUpdated" => chrono::DateTime::from_timestamp(n.as_i64().unwrap_or(0), 0).map(|t| t.with_timezone(&chrono::Local).format("%d/%m/%Y %H:%M").to_string()).unwrap_or_default(),
            serde_json::Value::String(s) => s.clone(),
            other => other.to_string(),
        },
        _ => match v {
            serde_json::Value::Array(a) => a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", "),
            serde_json::Value::Null => String::new(),
            serde_json::Value::String(s) => s.clone(),
            other => other.to_string(),
        },
    }
}

fn sc_parse(f: &ScField, text: &str) -> Option<serde_json::Value> {
    let text = text.trim();
    match f.kind {
        "bool" => Some(serde_json::Value::Bool(text == "true")),
        "number" => {
            let n: f64 = text.replace(',', ".").parse().ok().filter(|n: &f64| n.is_finite() && *n >= 0.0)?;
            Some(match f.unit {
                "GB" => serde_json::json!(n * SC_GB),
                "MB/s" => serde_json::json!(n * SC_MB),
                _ => serde_json::json!(n.round() as u64),
            })
        }
        "select" => {
            if f.key == "transcodeProfile" {
                sc_transcode_options().into_iter().find(|(l, _)| l == text).map(|(_, v)| v)
            } else {
                f.options.iter().find(|(l, _)| *l == text).and_then(|(_, v)| v.parse::<u64>().ok()).map(|n| serde_json::json!(n))
            }
        }
        "text" | "password" => Some(serde_json::Value::String(text.to_owned())),
        _ => None,
    }
}

async fn sc_load_settings(client: &reqwest::Client, ui_weak: &slint::Weak<MainWindow>, status: Option<String>) {
    let base = sc_base();
    if let Ok(d) = sc_get(client, &format!("{base}/device-info")).await {
        let list: Vec<String> = d["availableHardwareAccelerations"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect()).unwrap_or_default();
        if let Ok(mut enc) = SC_ENCODERS.write() { *enc = list; }
    }
    let settings = sc_get(client, &format!("{base}/settings")).await;
    let values = settings.as_ref().map(|s| s["values"].clone()).unwrap_or(serde_json::Value::Null);
    type RowData = ([slint::SharedString; 5], bool, Vec<slint::SharedString>);
    let rows: Vec<RowData> = SC_FIELDS
        .iter()
        .map(|f| {
            let v = &values[f.key];
            let options: Vec<slint::SharedString> = if f.key == "transcodeProfile" {
                sc_transcode_options().into_iter().map(|(l, _)| l.into()).collect()
            } else {
                f.options.iter().map(|(l, _)| (*l).into()).collect()
            };
            (
                [
                    f.key.into(),
                    f.label.into(),
                    f.desc.into(),
                    f.kind.into(),
                    if f.kind == "section" { String::new() } else { sc_display(f, v) }.into(),
                ],
                v.as_bool() == Some(true),
                options,
            )
        })
        .collect();
    let status = match (&settings, status) {
        (Err(e), _) => Some(format!("The server did not answer ({e}).")),
        (_, s) => s,
    };
    let ui_weak = ui_weak.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = ui_weak.upgrade() {
            let rows: Vec<crate::ServerSettingRow> = rows
                .into_iter()
                .map(|([key, label, description, kind, value], on, options)| crate::ServerSettingRow {
                    key,
                    label,
                    description,
                    kind,
                    value,
                    on,
                    options: std::rc::Rc::new(slint::VecModel::from(options)).into(),
                })
                .collect();
            ui.set_settings_sc_settings(std::rc::Rc::new(slint::VecModel::from(rows)).into());
            let mut dash = ui.get_settings_sc_dash();
            dash.status = status.unwrap_or_default().into();
            ui.set_settings_sc_dash(dash);
        }
    });
}

async fn sc_save_setting(client: &reqwest::Client, key: &str, text: &str) -> String {
    let Some(f) = SC_FIELDS.iter().find(|f| f.key == key && f.kind != "section" && f.kind != "readonly") else {
        return format!("{key}: cannot be changed.");
    };
    let Some(value) = sc_parse(f, text) else {
        return format!("{}: invalid value.", f.label);
    };
    let base = sc_base();
    let mut body = serde_json::Map::new();
    body.insert(key.to_owned(), value);
    let body = serde_json::Value::Object(body);
    match client.post(format!("{base}/settings")).json(&body).send().await {
        Ok(r) => match r.json::<serde_json::Value>().await {
            Ok(v) if v["success"].as_bool() == Some(false) => format!("{}: {}", f.label, v["error"].as_str().unwrap_or("not saved")),
            Ok(_) => {
                let _ = crate::db::insert_log("INFO", &format!("Server settings: {key} changed on {base}")).await;
                format!("{}: saved on the server.", f.label)
            }
            Err(e) => format!("{}: {e}", f.label),
        },
        Err(e) => format!("{}: {e}", f.label),
    }
}

// ── Server Config: live charts, files and subtitles of a film, uploads ──

/// Last samples of /system.json (2 s apart): cpu %, memory %, gpu %, disk io B/s, temp °C.
static SC_HIST: std::sync::Mutex<std::collections::VecDeque<[Option<f64>; 5]>> = std::sync::Mutex::new(std::collections::VecDeque::new());
static SC_STATUS: std::sync::Mutex<Option<(String, std::time::Instant)>> = std::sync::Mutex::new(None);
static SC_ACCOUNT_THEME: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
static SC_OPEN: std::sync::RwLock<String> = std::sync::RwLock::new(String::new());
static SC_FILM: std::sync::Mutex<Option<std::path::PathBuf>> = std::sync::Mutex::new(None);
static SC_FILM_SUBS: std::sync::Mutex<Vec<std::path::PathBuf>> = std::sync::Mutex::new(Vec::new());
const SC_SAMPLES: usize = 60;

fn sc_enc(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

/// SVG-like path commands for a 240x64 view box: (line, area).
fn sc_paths(values: &[Option<f64>], max: Option<f64>) -> (String, String) {
    let nums: Vec<f64> = values.iter().map(|v| v.unwrap_or(0.0)).collect();
    if nums.len() < 2 {
        return (String::new(), String::new());
    }
    let top = max.unwrap_or_else(|| nums.iter().cloned().fold(1.0, f64::max) * 1.15).max(0.0001);
    let step = 240.0 / (SC_SAMPLES as f64 - 1.0);
    let offset = SC_SAMPLES - nums.len();
    let pts: Vec<(f64, f64)> = nums
        .iter()
        .enumerate()
        .map(|(i, v)| ((offset + i) as f64 * step, 64.0 - (v.min(top) / top) * 60.0 - 2.0))
        .collect();
    let mut line = format!("M {:.1} {:.1}", pts[0].0, pts[0].1);
    for p in &pts[1..] {
        line.push_str(&format!(" L {:.1} {:.1}", p.0, p.1));
    }
    let area = format!("M {:.1} 64 L {} L 240 64 Z", pts[0].0, line[2..].replace(" L ", " L "));
    (line, area)
}

/// Button that makes the Portuguese subtitles of a complete film or episode: (label, action).
/// Both are empty when there is nothing to make; without an action the label is only the state.
fn sc_subtitle_button(central: &serde_json::Value, again: bool) -> (String, String) {
    if central["complete"].as_bool() != Some(true) || central["available"].as_bool() == Some(false) {
        return Default::default();
    }
    let (label, action) = match central["state"].as_str().unwrap_or("none") {
        "running" => (format!("Making {}%", central["progress"].as_u64().unwrap_or(0)), ""),
        "queued" => ("Cancel subtitle".to_string(), "central-cancel"),
        "done" if again => ("Make again".to_string(), "central-gen"),
        "done" => ("Subtitle ready".to_string(), ""),
        "failed" => ("Try again".to_string(), "central-gen"),
        _ => ("Make subtitle".to_string(), "central-gen"),
    };
    (label, action.to_string())
}

fn sc_color(hex: u32) -> slint::Color {
    slint::Color::from_rgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

fn sc_charts(sys: &serde_json::Value) -> Vec<crate::ServerChart> {
    let sample = [
        sys["cpu"].as_f64(),
        match (sys["memUsed"].as_f64(), sys["memTotal"].as_f64()) { (Some(u), Some(t)) if t > 0.0 => Some(u / t * 100.0), _ => None },
        sys["gpu"]["load"].as_f64(),
        match (sys["disk"]["readRate"].as_f64(), sys["disk"]["writeRate"].as_f64()) { (Some(r), Some(w)) => Some(r + w), _ => None },
        sys["temp"].as_f64(),
    ];
    let hist: Vec<[Option<f64>; 5]> = {
        let mut h = SC_HIST.lock().unwrap_or_else(|e| e.into_inner());
        h.push_back(sample);
        while h.len() > SC_SAMPLES {
            h.pop_front();
        }
        h.iter().cloned().collect()
    };
    let series = |i: usize| hist.iter().map(|s| s[i]).collect::<Vec<_>>();
    let mk = |label: &str, value: String, sub: String, i: usize, max: Option<f64>, color: u32| {
        let (line, area) = sc_paths(&series(i), max);
        crate::ServerChart { label: label.into(), value: value.into(), sub: sub.into(), line: line.into(), area: area.into(), color: sc_color(color) }
    };
    let na = || "n/a".to_string();
    let temps = sys["temps"].as_array().map(|a| {
        a.iter()
            .take(3)
            .filter_map(|t| Some(format!("{} {:.0}°", t["label"].as_str()?.replace(" Composite", "").replace(" Package id 0", ""), t["temp"].as_f64()?)))
            .collect::<Vec<_>>()
            .join(" · ")
    }).unwrap_or_default();
    vec![
        mk("CPU", sample[0].map(|v| format!("{v:.0}%")).unwrap_or_else(na), format!("{} threads", sys["cpuCount"].as_u64().unwrap_or(0)), 0, Some(100.0), 0x7b9cff),
        mk("MEMORY", sample[1].map(|v| format!("{v:.0}%")).unwrap_or_else(na), format!("{} of {}", sc_bytes(sys["memUsed"].as_f64().unwrap_or(0.0)), sc_bytes(sys["memTotal"].as_f64().unwrap_or(0.0))), 1, Some(100.0), 0x3cc47c),
        mk("GPU", sample[2].map(|v| format!("{v:.0}%")).unwrap_or_else(na), if sys["gpu"].is_null() { "no GPU reading on this server".into() } else if let Some(name) = sys["gpu"]["name"].as_str() { name.to_string() } else { format!("{} of {} MHz", sys["gpu"]["freqMhz"].as_u64().unwrap_or(0), sys["gpu"]["maxMhz"].as_u64().unwrap_or(0)) }, 2, Some(100.0), 0xc77dff),
        mk("DISK", if sys["disk"].is_null() { na() } else { format!("{} of {}", sc_bytes(sys["disk"]["used"].as_f64().unwrap_or(0.0)), sc_bytes(sys["disk"]["total"].as_f64().unwrap_or(0.0))) }, format!("read {} · write {}", sc_speed(sys["disk"]["readRate"].as_f64().unwrap_or(0.0)), sc_speed(sys["disk"]["writeRate"].as_f64().unwrap_or(0.0))), 3, None, 0xe8c66a),
        mk("TEMPERATURE", sample[4].map(|v| format!("{v:.0} °C")).unwrap_or_else(na), temps, 4, Some(100.0), 0xff8a5c),
    ]
}

async fn sc_refresh_extra(client: &reqwest::Client, ui_weak: &slint::Weak<MainWindow>) {
    let base = sc_base();
    let charts = match sc_get(client, &format!("{base}/system.json")).await {
        Ok(sys) => sc_charts(&sys),
        Err(_) => Vec::new(),
    };
    let open = SC_OPEN.read().map(|s| s.clone()).unwrap_or_default();
    let mut files = Vec::new();
    if !open.is_empty() {
        if let Ok(v) = sc_get(client, &format!("{base}/cache/{open}/files")).await {
            for f in v["files"].as_array().cloned().unwrap_or_default() {
                files.push(("FILM".to_string(), f["path"].as_str().unwrap_or("").to_string(), sc_bytes(f["size"].as_f64().unwrap_or(0.0)), f["idx"].as_u64().unwrap_or(0).to_string(), f["present"].as_bool() == Some(true), sc_subtitle_button(&f["central"], true)));
            }
            if let Ok(c) = sc_get(client, &format!("{base}/cache/{open}/central")).await {
                let state = c["state"].as_str().unwrap_or("none").to_string();
                let lang = c["language"].as_str().map(|l| l.to_uppercase()).unwrap_or_default();
                let stage = match c["stage"].as_str().unwrap_or("") { "audio" => "extracting the audio", "transcribe" => "transcribing the audio", "translate" => "translating to Portuguese", s => s }.to_string();
                let text = if c["available"].as_bool() != Some(true) {
                    "Whisper is not installed on this server.".to_string()
                } else {
                    match state.as_str() {
                        "queued" => "Waiting in line (one film at a time).".to_string(),
                        "running" => format!("Making it: {stage} {}%{}", c["progress"].as_u64().unwrap_or(0), if lang.is_empty() { String::new() } else { format!(" · film in {lang}") }),
                        "failed" => format!("Failed: {}", c["error"].as_str().unwrap_or("unknown error")),
                        // Each film or episode has its own button: nothing to tell here.
                        _ => String::new(),
                    }
                };
                if !text.is_empty() {
                    files.push(("PT".to_string(), text, String::new(), state, false, Default::default()));
                }
            }
            for s in v["subtitles"].as_array().cloned().unwrap_or_default() {
                files.push(("SUB".to_string(), s["name"].as_str().unwrap_or("").to_string(), format!("{} KB", (s["size"].as_f64().unwrap_or(0.0) / 1024.0).round().max(1.0)), s["path"].as_str().unwrap_or("").to_string(), true, Default::default()));
            }
        }
    }
    let ui_weak = ui_weak.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_settings_sc_charts(std::rc::Rc::new(slint::VecModel::from(charts)).into());
            let rows: Vec<crate::ServerFileRow> = files
                .into_iter()
                .map(|(kind, name, size, key, present, (sub_label, sub_action))| crate::ServerFileRow { kind: kind.into(), name: name.into(), size: size.into(), key: key.into(), present, sub_label: sub_label.into(), sub_action: sub_action.into() })
                .collect();
            ui.set_settings_sc_files(std::rc::Rc::new(slint::VecModel::from(rows)).into());
            ui.set_settings_sc_open_hash(open.into());
        }
    });
}

fn sc_set_busy(ui_weak: &slint::Weak<MainWindow>, text: String) {
    let ui_weak = ui_weak.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_settings_sc_busy(text.into());
        }
    });
}

fn sc_show_upload(ui_weak: &slint::Weak<MainWindow>) {
    let film = SC_FILM.lock().ok().and_then(|f| f.clone()).map(|p| {
        let size = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
        format!("{} · {}", p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), sc_bytes(size as f64))
    });
    let subs = SC_FILM_SUBS.lock().map(|s| s.iter().filter_map(|p| p.file_name().map(|n| n.to_string_lossy().to_string())).collect::<Vec<_>>().join(", ")).unwrap_or_default();
    let ui_weak = ui_weak.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_settings_sc_upload_film(film.unwrap_or_default().into());
            ui.set_settings_sc_upload_subs(subs.into());
        }
    });
}

#[cfg(windows)]
async fn sc_pick(videos: bool, many: bool) -> Vec<std::path::PathBuf> {
    let dialog = if videos {
        rfd::AsyncFileDialog::new().set_title("Choose a film").add_filter("Video", &["mkv", "mp4", "avi", "mov", "m4v", "webm", "ts", "wmv", "mpg", "mpeg"])
    } else {
        rfd::AsyncFileDialog::new().set_title("Choose subtitles").add_filter("Subtitles", &["srt", "vtt", "ass", "ssa", "sub"])
    };
    if many {
        dialog.pick_files().await.unwrap_or_default().into_iter().map(|f| f.path().to_path_buf()).collect()
    } else {
        dialog.pick_file().await.map(|f| vec![f.path().to_path_buf()]).unwrap_or_default()
    }
}

#[cfg(not(windows))]
async fn sc_pick(_videos: bool, _many: bool) -> Vec<std::path::PathBuf> {
    Vec::new()
}

/// Streams a file to the server with progress shown in `sc-busy`.
async fn sc_upload(ui_weak: &slint::Weak<MainWindow>, url: String, path: &std::path::Path) -> Result<serde_json::Value, String> {
    use futures::StreamExt;
    let file = tokio::fs::File::open(path).await.map_err(|e| e.to_string())?;
    let total = file.metadata().await.map_err(|e| e.to_string())?.len();
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let sent = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let last = Arc::new(std::sync::Mutex::new(std::time::Instant::now()));
    let ui2 = ui_weak.clone();
    let (sent2, name2) = (sent.clone(), name.clone());
    let stream = tokio_util::io::ReaderStream::with_capacity(file, 256 * 1024).map(move |chunk| {
        if let Ok(c) = &chunk {
            let done = sent2.fetch_add(c.len() as u64, std::sync::atomic::Ordering::Relaxed) + c.len() as u64;
            let mut l = last.lock().unwrap_or_else(|e| e.into_inner());
            if l.elapsed().as_millis() > 500 || done == total {
                *l = std::time::Instant::now();
                sc_set_busy(&ui2, format!("Sending {name2}: {:.0}% ({} of {})", done as f64 / total.max(1) as f64 * 100.0, sc_bytes(done as f64), sc_bytes(total as f64)));
            }
        }
        chunk
    });
    let client = reqwest::Client::builder().connect_timeout(std::time::Duration::from_secs(10)).build().map_err(|e| e.to_string())?;
    let resp = client
        .post(url)
        .header(reqwest::header::CONTENT_LENGTH, total)
        .body(reqwest::Body::wrap_stream(stream))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(if text.is_empty() { status.to_string() } else { text });
    }
    Ok(serde_json::from_str(&text).unwrap_or(serde_json::Value::Null))
}

/// Saves a file of the server in this computer's Downloads folder.
async fn sc_download(ui_weak: &slint::Weak<MainWindow>, url: String, name: &str) -> Result<std::path::PathBuf, String> {
    use tokio::io::AsyncWriteExt;
    let dir = dirs::download_dir().or_else(dirs::home_dir).ok_or("no Downloads folder")?;
    let clean: String = name.chars().map(|c| if c.is_control() || "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect();
    let clean = clean.rsplit(" · ").next().unwrap_or(&clean).to_string();
    let mut target = dir.join(&clean);
    let (stem, ext) = match clean.rsplit_once('.') { Some((s, e)) => (s.to_string(), format!(".{e}")), None => (clean.clone(), String::new()) };
    let mut n = 1;
    while target.exists() {
        target = dir.join(format!("{stem} ({n}){ext}"));
        n += 1;
    }
    let client = reqwest::Client::builder().connect_timeout(std::time::Duration::from_secs(10)).build().map_err(|e| e.to_string())?;
    let mut resp = client.get(url).send().await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(resp.text().await.unwrap_or_default());
    }
    let total = resp.content_length().unwrap_or(0);
    let part = target.with_extension("part");
    let mut file = tokio::fs::File::create(&part).await.map_err(|e| e.to_string())?;
    let mut done: u64 = 0;
    let mut last = std::time::Instant::now();
    while let Some(chunk) = resp.chunk().await.map_err(|e| e.to_string())? {
        file.write_all(&chunk).await.map_err(|e| e.to_string())?;
        done += chunk.len() as u64;
        if last.elapsed().as_millis() > 500 {
            last = std::time::Instant::now();
            sc_set_busy(ui_weak, format!("Downloading {clean}: {:.0}% ({} of {})", done as f64 / total.max(1) as f64 * 100.0, sc_bytes(done as f64), sc_bytes(total as f64)));
        }
    }
    file.flush().await.map_err(|e| e.to_string())?;
    drop(file);
    tokio::fs::rename(&part, &target).await.map_err(|e| e.to_string())?;
    Ok(target)
}

/// Actions of the Cache Config page that are not simple GETs. Returns a status line.
async fn sc_file_action(client: &reqwest::Client, ui_weak: &slint::Weak<MainWindow>, action: &str, arg: &str) -> Option<String> {
    let base = sc_base();
    let mut parts = arg.splitn(3, '|');
    let (hash, key, name) = (parts.next().unwrap_or("").to_string(), parts.next().unwrap_or("").to_string(), parts.next().unwrap_or("").to_string());
    match action {
        "files" => {
            if let Ok(mut o) = SC_OPEN.write() {
                *o = hash;
            }
            let ui_weak2 = ui_weak.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = ui_weak2.upgrade() {
                    ui.set_settings_sc_files(std::rc::Rc::new(slint::VecModel::<crate::ServerFileRow>::default()).into());
                }
            });
            None
        }
        "dl-file" | "dl-sub" => {
            let url = if action == "dl-file" { format!("{base}/cache/{hash}/file/{key}") } else { format!("{base}/cache/{hash}/subtitle?path={}", sc_enc(&key)) };
            let name = if action == "dl-sub" && !name.contains('.') { format!("{name}.srt") } else { name };
            sc_set_busy(ui_weak, format!("Downloading {name}..."));
            let r = sc_download(ui_weak, url, &name).await;
            sc_set_busy(ui_weak, String::new());
            Some(match r { Ok(p) => format!("Saved in {}", p.display()), Err(e) => format!("Download failed: {e}") })
        }
        "central-gen" | "central-cancel" => {
            let make = action == "central-gen";
            let file = if key.is_empty() { String::new() } else { format!("?idx={key}") };
            let r = sc_get(client, &format!("{base}/cache/{hash}/central/{}{file}", if make { "generate" } else { "delete" })).await;
            Some(match r {
                Ok(_) if make => "Portuguese subtitles queued. They take about 25 minutes for each film or episode.".into(),
                Ok(_) => "Taken out of the queue.".into(),
                Err(e) => format!("Central Subtitle: {e}"),
            })
        }
        "del-sub" => {
            let r = sc_get(client, &format!("{base}/cache/{hash}/subtitle/delete?path={}", sc_enc(&key))).await;
            Some(match r { Ok(_) => "Subtitle deleted from the server.".into(), Err(e) => format!("Could not delete the subtitle: {e}") })
        }
        "add-subs" => {
            let list = sc_pick(false, true).await;
            let mut sent = 0;
            for p in &list {
                let fname = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                if sc_upload(ui_weak, format!("{base}/cache/{hash}/subtitle/upload?name={}", sc_enc(&fname)), p).await.is_ok() {
                    sent += 1;
                }
            }
            sc_set_busy(ui_weak, String::new());
            if list.is_empty() { None } else { Some(format!("{sent} of {} subtitle(s) sent.", list.len())) }
        }
        "pick-film" => {
            if let Some(p) = sc_pick(true, false).await.into_iter().next() {
                if let Ok(mut f) = SC_FILM.lock() { *f = Some(p); }
            }
            sc_show_upload(ui_weak);
            None
        }
        "pick-film-subs" => {
            let list = sc_pick(false, true).await;
            if !list.is_empty() {
                if let Ok(mut s) = SC_FILM_SUBS.lock() { *s = list; }
            }
            sc_show_upload(ui_weak);
            None
        }
        "clear-film-subs" => {
            if let Ok(mut s) = SC_FILM_SUBS.lock() { s.clear(); }
            sc_show_upload(ui_weak);
            None
        }
        "send-film" => {
            let Some(film) = SC_FILM.lock().ok().and_then(|f| f.clone()) else { return None };
            let subs = SC_FILM_SUBS.lock().map(|s| s.clone()).unwrap_or_default();
            let fname = film.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let result = sc_upload(ui_weak, format!("{base}/cache/upload?name={}", sc_enc(&fname)), &film).await;
            let status = match result {
                Ok(v) => {
                    let ih = v["infoHash"].as_str().unwrap_or("").to_string();
                    let mut ok = 0;
                    for p in &subs {
                        let sname = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                        if sc_upload(ui_weak, format!("{base}/cache/{ih}/subtitle/upload?name={}", sc_enc(&sname)), p).await.is_ok() {
                            ok += 1;
                        }
                    }
                    if let Ok(mut f) = SC_FILM.lock() { *f = None; }
                    if let Ok(mut s) = SC_FILM_SUBS.lock() { s.clear(); }
                    sc_show_upload(ui_weak);
                    let _ = crate::db::insert_log("INFO", &format!("Server Config: film {fname} sent to {base} ({ih}), {ok} subtitle(s)")).await;
                    format!("{fname} is on the server{}.", if subs.is_empty() { String::new() } else { format!(" with {ok} subtitle(s)") })
                }
                Err(e) => format!("Upload failed: {e}"),
            };
            sc_set_busy(ui_weak, String::new());
            Some(status)
        }
        _ => None,
    }
}

// ── Theme shared with the web player (account setting interfaceTheme) ──

fn theme_apply(ui: &MainWindow, id: &str) -> bool {
    let Some((idx, t)) = crate::themes_shared::by_id(id) else { return false };
    let parse = |h: &str| crate::config::parse_color(h).unwrap_or(slint::Color::from_rgb_u8(0, 0, 0));
    let text = parse(t.7);
    let card = parse(t.5);
    let mut current = crate::config::load_config();
    let th = &mut current.theme;
    th.theme_id = id.to_string();
    th.active_preset_idx = idx as i32;
    th.accent = t.2.to_string();
    th.background = t.3.to_string();
    th.secondary_background = t.4.to_string();
    th.card_background = t.5.to_string();
    th.card_border = t.6.to_string();
    th.text_primary = t.7.to_string();
    let hx = |c: slint::Color| format!("#{:02X}{:02X}{:02X}{:02X}", c.red(), c.green(), c.blue(), c.alpha());
    th.text_secondary = hx(text.with_alpha(0.7));
    th.text_muted = hx(text.with_alpha(0.5));
    th.modal_background = t.5.to_string();
    th.sidebar_background = hx(card.with_alpha(0.85));
    th.control_background = hx(text.with_alpha(0.08));
    th.overlay = hx(text.with_alpha(0.08));
    th.overlay_hover = hx(text.with_alpha(0.14));
    th.divider = hx(text.with_alpha(0.12));
    crate::config::save_config(&current);
    crate::apply_theme(ui, &current);
    ui.global::<crate::Theme>().set_active_preset_idx(idx as i32);
    ui.set_settings_interface_theme(t.1.into());
    true
}

fn setup_interface_theme(ui: &MainWindow, runtime: &Arc<Runtime<DesktopEnv, AppModel>>) {
    let names: Vec<slint::SharedString> = crate::themes_shared::THEMES.iter().map(|t| t.1.into()).collect();
    ui.set_settings_interface_theme_options(std::rc::Rc::new(slint::VecModel::from(names)).into());
    let current = crate::config::load_config().theme.theme_id;
    let name = crate::themes_shared::by_id(if current.is_empty() { "blueberry" } else { &current }).map(|(_, t)| t.1).unwrap_or("Blueberry");
    ui.set_settings_interface_theme(name.into());
    let runtime = runtime.clone();
    let ui_weak = ui.as_weak();
    ui.on_settings_change_interface_theme(move |name| {
        let Some((_, t)) = crate::themes_shared::by_name(name.as_str()) else { return };
        let id = t.0.to_string();
        if let Some(ui) = ui_weak.upgrade() {
            theme_apply(&ui, &id);
        }
        let rt = runtime.clone();
        tokio::spawn(async move {
            let model = rt.model().expect("model read failed");
            let mut settings = model.ctx.profile.settings.clone();
            drop(model);
            settings.interface_theme = Some(id);
            rt.dispatch(RuntimeAction { field: None, action: Action::Ctx(ActionCtx::UpdateSettings(settings)) });
        });
    });
}

/// Follows the theme chosen in the account (web player or another device).
fn sync_interface_theme(ui: &MainWindow, settings: &ProfileSettings) {
    let Some(id) = settings.interface_theme.as_deref() else { return };
    let mut last = SC_ACCOUNT_THEME.lock().unwrap_or_else(|e| e.into_inner());
    if last.as_deref() == Some(id) {
        return;
    }
    *last = Some(id.to_string());
    drop(last);
    if crate::config::load_config().theme.theme_id != id {
        theme_apply(ui, id);
    }
}

fn setup_server_config(ui: &MainWindow, runtime: &Arc<Runtime<DesktopEnv, AppModel>>) {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(8))
        .build()
        .unwrap_or_default();
    let wake = Arc::new(tokio::sync::Notify::new());
    {
        let client = client.clone();
        let ui_weak = ui.as_weak();
        let wake = wake.clone();
        ui.on_settings_sc_action(move |action, hash| {
            let action = action.to_string();
            let hash = hash.to_string();
            let client = client.clone();
            let ui_weak = ui_weak.clone();
            let wake = wake.clone();
            tokio::spawn(async move {
                if matches!(action.as_str(), "files" | "central-gen" | "central-cancel" | "dl-file" | "dl-sub" | "del-sub" | "add-subs" | "pick-film" | "pick-film-subs" | "clear-film-subs" | "send-film") {
                    let status = sc_file_action(&client, &ui_weak, &action, &hash).await;
                    if let Some(status) = status {
                        let (_, filter) = sc_view(&ui_weak).await;
                        sc_refresh(&client, &ui_weak, filter, Some(status)).await;
                    }
                    sc_refresh_extra(&client, &ui_weak).await;
                    wake.notify_one();
                    return;
                }
                if action == "settings" {
                    sc_refresh(&client, &ui_weak, 0, None).await;
                    sc_load_settings(&client, &ui_weak, None).await;
                    return;
                }
                if action != "refresh" && !hash.is_empty() {
                    let base = sc_base();
                    let path = match action.as_str() {
                        "pin" => format!("/cache/{hash}/pin?on=1"),
                        "unpin" => format!("/cache/{hash}/pin?on=0"),
                        "stop" => format!("/cache/{hash}/stop"),
                        "resume" => format!("/cache/{hash}/resume"),
                        "delete" => format!("/cache/{hash}/delete"),
                        _ => return,
                    };
                    let result = sc_get(&client, &format!("{base}{path}")).await;
                    let _ = crate::db::insert_log("INFO", &format!("Server Config: {action} {hash} -> {}", if result.is_ok() { "ok" } else { "failed" })).await;
                    if let Err(e) = result {
                        let (_, filter) = sc_view(&ui_weak).await;
                        sc_refresh(&client, &ui_weak, filter, Some(format!("Could not {action}: {e}"))).await;
                        return;
                    }
                }
                wake.notify_one();
            });
        });
    }
    {
        let client = client.clone();
        let ui_weak = ui.as_weak();
        let runtime = runtime.clone();
        ui.on_settings_sc_setting_save(move |key, value| {
            let (key, value) = (key.to_string(), value.to_string());
            let client = client.clone();
            let ui_weak = ui_weak.clone();
            let runtime = runtime.clone();
            tokio::spawn(async move {
                let status = sc_save_setting(&client, &key, &value).await;
                // The core keeps a copy of the server settings and sends all of it back on
                // its next change (Streaming page); reload it so it never restores old values.
                runtime.dispatch(RuntimeAction {
                    field: Some(AppModelField::StreamingServer),
                    action: Action::StreamingServer(ActionStreamingServer::Reload),
                });
                sc_load_settings(&client, &ui_weak, Some(status)).await;
            });
        });
    }
    let ui_weak = ui.as_weak();
    tokio::spawn(async move {
        loop {
            let (visible, filter) = sc_view(&ui_weak).await;
            if visible {
                sc_refresh(&client, &ui_weak, filter, None).await;
                sc_refresh_extra(&client, &ui_weak).await;
            }
            let _ = tokio::time::timeout(std::time::Duration::from_secs(2), wake.notified()).await;
        }
    });
}

fn setup_transcoding_mode(ui: &MainWindow) {
    ui.on_settings_change_transcoding_mode(|mode| {
        let central = mode.as_str() == "Central server";
        SERVER_TRANSCODE.store(central, std::sync::atomic::Ordering::Relaxed);
        let value = if central { "central" } else { "local" };
        tokio::spawn(async move { let _ = crate::db::set_setting(TRANSCODING_MODE_SETTING, value).await; });
    });
    let ui_weak = ui.as_weak();
    tokio::spawn(async move {
        let central = crate::db::get_setting(TRANSCODING_MODE_SETTING).await.ok().flatten().as_deref() == Some("central");
        SERVER_TRANSCODE.store(central, std::sync::atomic::Ordering::Relaxed);
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = ui_weak.upgrade() {
                ui.set_settings_transcoding_mode(if central { "Central server" } else { "Local (this device)" }.into());
            }
        });
    });
}

/// Keeps the streaming server chosen in Settings when the account or profile changes:
/// a new profile comes with the default local server, which would download again locally.
fn keep_server_choice(ui: &MainWindow, runtime: &Arc<Runtime<DesktopEnv, AppModel>>) {
    let runtime = runtime.clone();
    let ui_weak = ui.as_weak();
    tokio::spawn(async move {
        loop {
            let stored = crate::db::get_setting(SERVER_CHOICE_SETTING).await.ok().flatten();
            if stored.is_none() {
                // First run with this rule: adopt a remote server in use.
                let current = runtime.model().ok().map(|m| m.ctx.profile.settings.streaming_server_url.clone());
                if let Some(c) = current.filter(|c| c.host_str().is_some_and(|h| h != "127.0.0.1" && h != "localhost")) {
                    let _ = crate::db::set_setting(SERVER_CHOICE_SETTING, c.as_str()).await;
                }
            }
            let stored = match stored { Some(v) => Some(v), None => crate::db::get_setting(SERVER_CHOICE_SETTING).await.ok().flatten() };
            if let Some(choice) = stored {
                if let Ok(url) = url::Url::parse(choice.trim()) {
                    let current = runtime.model().ok().map(|m| m.ctx.profile.settings.streaming_server_url.clone());
                    if current.is_some_and(|c| c != url) {
                        tracing::info!(url = %url, "restoring chosen streaming server after profile change");
                        update_profile_settings(&runtime, |settings| settings.streaming_server_url = url);
                        let value = choice.trim().trim_end_matches('/').to_owned();
                        let ui_weak = ui_weak.clone();
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(ui) = ui_weak.upgrade() { ui.set_server_url(value.into()); }
                        });
                    }
                }
            }
            if let Some(current) = runtime.model().ok().map(|m| m.ctx.profile.settings.streaming_server_url.to_string()) {
                if let Ok(mut base) = SERVER_BASE.write() { *base = current; }
            }
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        }
    });
}

fn setup_account_profiles(ui: &MainWindow, runtime: &Arc<Runtime<DesktopEnv, AppModel>>) {
    {
        // Show the active account profile (name and avatar) in the top-right menu, as the web player does.
        let runtime = runtime.clone();
        let ui_weak = ui.as_weak();
        tokio::spawn(async move {
            // Wait (up to 15 s) for the stored login to load.
            for _ in 0..30 {
                tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                if current_auth_key(&runtime).is_some() {
                    break;
                }
            }
            // At startup, an account with profiles stops on "Who's watching?".
            PICK_PROFILE_ON_START.store(true, std::sync::atomic::Ordering::Relaxed);
            refresh_account_profiles(runtime, ui_weak, None);
        });
    }
    ui.on_settings_account_profiles_refresh({
        let runtime = runtime.clone();
        let ui_weak = ui.as_weak();
        move || refresh_account_profiles(runtime.clone(), ui_weak.clone(), None)
    });
    ui.on_settings_account_profile_save({
        let runtime = runtime.clone();
        let ui_weak = ui.as_weak();
        move |id, name, avatar, pin| {
            let runtime = runtime.clone();
            let ui_weak = ui_weak.clone();
            let (id, name, pin) = (id.to_string(), name.trim().to_string(), pin.trim().to_string());
            let avatar = (avatar >= 0).then_some(avatar);
            tokio::spawn(async move {
                let Some(key) = current_auth_key(&runtime) else { return };
                if name.is_empty() {
                    set_account_status(&ui_weak, "Enter a profile name.".to_owned());
                    return;
                }
                if !pin.is_empty() && (pin.len() != 4 || !pin.chars().all(|c| c.is_ascii_digit())) {
                    set_account_status(&ui_weak, "The PIN must have 4 digits.".to_owned());
                    return;
                }
                let is_master = runtime.model().ok().and_then(|m| m.ctx.profile.auth.as_ref().map(|_| ())).is_some()
                    && crate::account_profiles::list(&key).await.map(|l| l.current_is_master).unwrap_or(false);
                let master = crate::account_profiles::management_key(&key, is_master).await;
                let result = if id.is_empty() {
                    crate::account_profiles::create(&master, &name, avatar, &pin, true).await
                } else {
                    crate::account_profiles::update(&master, &id, &name, avatar, &pin).await
                };
                match result {
                    Ok(()) => {
                        let _ = slint::invoke_from_event_loop({
                            let ui_weak = ui_weak.clone();
                            move || if let Some(ui) = ui_weak.upgrade() { ui.set_settings_account_selected_id("".into()); }
                        });
                        refresh_account_profiles(runtime, ui_weak, Some("Profile saved.".to_owned()));
                    }
                    Err(error) => set_account_status(&ui_weak, format!("Could not save the profile: {error}")),
                }
            });
        }
    });
    ui.on_settings_account_profile_delete({
        let runtime = runtime.clone();
        let ui_weak = ui.as_weak();
        move |id| {
            let runtime = runtime.clone();
            let ui_weak = ui_weak.clone();
            let id = id.to_string();
            tokio::spawn(async move {
                let Some(key) = current_auth_key(&runtime) else { return };
                let listed = crate::account_profiles::list(&key).await;
                let is_master = listed.as_ref().map(|l| l.current_is_master).unwrap_or(false);
                if listed.as_ref().is_ok_and(|l| l.profiles.iter().any(|p| p.id == id && (p.is_master || p.current))) {
                    set_account_status(&ui_weak, "The admin profile and the active profile cannot be deleted.".to_owned());
                    return;
                }
                let master = crate::account_profiles::management_key(&key, is_master).await;
                match crate::account_profiles::delete(&master, &id).await {
                    Ok(()) => {
                        let _ = slint::invoke_from_event_loop({
                            let ui_weak = ui_weak.clone();
                            move || if let Some(ui) = ui_weak.upgrade() { ui.set_settings_account_selected_id("".into()); }
                        });
                        refresh_account_profiles(runtime, ui_weak, Some("Profile deleted.".to_owned()));
                    }
                    Err(error) => set_account_status(&ui_weak, format!("Could not delete the profile: {error}")),
                }
            });
        }
    });
    ui.on_settings_account_profile_switch({
        let runtime = runtime.clone();
        let ui_weak = ui.as_weak();
        move |id, pin| {
            let runtime = runtime.clone();
            let ui_weak = ui_weak.clone();
            let (id, pin) = (id.to_string(), pin.trim().to_string());
            tokio::spawn(async move {
                let Some(key) = current_auth_key(&runtime) else { return };
                let listed = match crate::account_profiles::list(&key).await {
                    Ok(listed) => listed,
                    Err(error) => {
                        set_account_status(&ui_weak, format!("Could not load profiles: {error}"));
                        return;
                    }
                };
                if listed.current_id == id {
                    set_account_status(&ui_weak, "This profile is already active.".to_owned());
                    return;
                }
                let master = crate::account_profiles::management_key(&key, listed.current_is_master).await;
                let target_is_master = listed.profiles.iter().any(|p| p.id == id && p.is_master);
                let token = if target_is_master {
                    Ok(master)
                } else {
                    crate::account_profiles::authenticate(&master, &id, &pin).await
                };
                match token {
                    Ok(token) => {
                        tracing::info!(profile_id = %id, "switching Stremio account profile");
                        // Keep the chosen streaming server: the new profile starts with the default local one.
                        let kept_server = runtime.model().ok().map(|m| m.ctx.profile.settings.streaming_server_url.clone());
                        runtime.dispatch(RuntimeAction {
                            field: None,
                            action: Action::Ctx(ActionCtx::Authenticate(
                                stremio_core::types::api::AuthRequest::LoginWithToken { token },
                            )),
                        });
                        let _ = slint::invoke_from_event_loop({
                            let ui_weak = ui_weak.clone();
                            move || if let Some(ui) = ui_weak.upgrade() { ui.set_settings_account_selected_id("".into()); }
                        });
                        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                        if let Some(url) = kept_server {
                            update_profile_settings(&runtime, |settings| settings.streaming_server_url = url);
                        }
                        refresh_account_profiles(runtime, ui_weak, Some("Profile switched.".to_owned()));
                    }
                    Err(error) => set_account_status(&ui_weak, format!("Could not switch profile: {error}")),
                }
            });
        }
    });
}

pub fn setup(
    ui: &MainWindow,
    runtime: &Arc<Runtime<DesktopEnv, AppModel>>,
    config: &AppConfig,
    native_playback: Option<&NativePlaybackBridge>,
) {
    ui.set_settings_interface_language_options(interface_language_options());
    setup_account_profiles(ui, runtime);
    keep_server_choice(ui, runtime);
    setup_transcoding_mode(ui);
    setup_server_config(ui, runtime);
    setup_interface_theme(ui, runtime);
    {
        let ui_weak = ui.as_weak();
        tokio::spawn(async move {
            load_saved_servers().await;
            push_server_list(ui_weak);
        });
    }
    ui.set_settings_thumbnail_previews(config.thumbnail_previews_enabled);
    let omniphony_decoder_available =
        native_playback.is_some_and(NativePlaybackBridge::omniphony_decoder_available);
    ui.set_settings_omniphony_audio_available(omniphony_decoder_available);
    let default_omniphony_settings = StoredOmniphonyAudioSettings::default();
    let omniphony_settings = Arc::new(Mutex::new(default_omniphony_settings.clone()));
    ui.set_settings_omniphony_audio((&default_omniphony_settings).into());
    if let Some(playback) = native_playback {
        playback.configure_omniphony_audio(default_omniphony_settings.clone().into());
    }

    let initial_spatial_audio_mode = runtime
        .model()
        .ok()
        .filter(|model| model.ctx.profile.settings.surround_sound)
        .map_or(SpatialAudioMode::Disabled, |_| {
            SpatialAudioMode::SurroundMatrix
        });
    ui.set_settings_spatial_audio_mode(spatial_audio_mode_label(initial_spatial_audio_mode).into());
    ui.set_settings_spatial_audio_status("Checking spatial audio support…".into());
    if let Some(playback) = native_playback {
        playback.set_spatial_audio_mode(initial_spatial_audio_mode);
    }
    {
        let ui_weak = ui.as_weak();
        let native_playback = native_playback.cloned();
        let omniphony_settings = omniphony_settings.clone();
        tokio::spawn(async move {
            let stored = match crate::db::get_setting(SPATIAL_AUDIO_MODE_SETTING).await {
                Ok(value) => value,
                Err(error) => {
                    tracing::warn!(%error, "could not load spatial audio preference");
                    None
                }
            };
            let mode = stored
                .as_deref()
                .and_then(spatial_audio_mode_from_value)
                .unwrap_or(initial_spatial_audio_mode);
            if stored.is_none()
                && let Err(error) =
                    crate::db::set_setting(SPATIAL_AUDIO_MODE_SETTING, spatial_audio_mode_id(mode))
                        .await
            {
                tracing::warn!(%error, "could not initialize spatial audio preference");
            }
            let stored_omniphony = match crate::db::get_setting(OMNIPHONY_AUDIO_SETTING).await {
                Ok(Some(value)) => {
                    match serde_json::from_str::<StoredOmniphonyAudioSettings>(&value) {
                        Ok(settings) => settings.sanitize(),
                        Err(error) => {
                            tracing::warn!(%error, "could not parse Omniphony audio settings");
                            StoredOmniphonyAudioSettings::default()
                        }
                    }
                }
                Ok(None) => StoredOmniphonyAudioSettings::default(),
                Err(error) => {
                    tracing::warn!(%error, "could not load Omniphony audio settings");
                    StoredOmniphonyAudioSettings::default()
                }
            };
            {
                let mut current = omniphony_settings
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                *current = stored_omniphony.clone();
            }
            if let Some(playback) = native_playback.as_ref() {
                playback.configure_omniphony_audio(stored_omniphony.clone().into());
                playback.set_spatial_audio_mode(mode);
            }
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = ui_weak.upgrade() {
                    ui.set_settings_spatial_audio_mode(spatial_audio_mode_label(mode).into());
                    ui.set_settings_omniphony_audio((&stored_omniphony).into());
                }
            });
        });
    }

    let server_url = runtime
        .model()
        .ok()
        .map(|model| model.ctx.profile.settings.streaming_server_url.to_string())
        .unwrap_or_else(|| config.server_url.clone());
    let connector = Arc::new(AppServerConnector::new(server_url));

    // Fetch initial streaming server settings and coordinate with Turso DB
    let conn_init = connector.clone();
    let ui_weak = ui.as_weak();
    tokio::spawn(async move {
        let db_settings = crate::db::get_settings(&[
            "seeding_enabled",
            "bt_enable_dht",
            "bt_enable_pex",
            "bt_enable_lsd",
        ])
        .await
        .unwrap_or_default();
        let db_seeding = db_settings
            .get("seeding_enabled")
            .map(|value| value == "true");
        let db_dht = db_settings
            .get("bt_enable_dht")
            .map(|value| value == "true");
        let db_pex = db_settings
            .get("bt_enable_pex")
            .map(|value| value == "true");
        let db_lsd = db_settings
            .get("bt_enable_lsd")
            .map(|value| value == "true");

        let conn_init = conn_init.pinned();
        let remote = conn_init.is_remote();
        if let Ok(snapshot) = conn_init.get_settings_snapshot().await {
            let mut settings = snapshot.settings;
            let server_version = snapshot.server_version;
            let mut dirty = false;
            let seeding_value = settings.seeding_enabled.to_string();
            let dht_value = settings.bt_enable_dht.to_string();
            let pex_value = settings.bt_enable_pex.to_string();
            let lsd_value = settings.bt_enable_lsd.to_string();
            let mut missing_settings = Vec::with_capacity(4);
            if let Some(seeding) = db_seeding.filter(|_| !remote) {
                if settings.seeding_enabled != seeding {
                    settings.seeding_enabled = seeding;
                    dirty = true;
                }
            } else {
                missing_settings.push(("seeding_enabled", seeding_value.as_str()));
            }

            if let Some(dht) = db_dht.filter(|_| !remote) {
                if settings.bt_enable_dht != dht {
                    settings.bt_enable_dht = dht;
                    dirty = true;
                }
            } else {
                missing_settings.push(("bt_enable_dht", dht_value.as_str()));
            }

            if let Some(pex) = db_pex.filter(|_| !remote) {
                if settings.bt_enable_pex != pex {
                    settings.bt_enable_pex = pex;
                    dirty = true;
                }
            } else {
                missing_settings.push(("bt_enable_pex", pex_value.as_str()));
            }

            if let Some(lsd) = db_lsd.filter(|_| !remote) {
                if settings.bt_enable_lsd != lsd {
                    settings.bt_enable_lsd = lsd;
                    dirty = true;
                }
            } else {
                missing_settings.push(("bt_enable_lsd", lsd_value.as_str()));
            }

            if !remote && !missing_settings.is_empty() {
                let _ = crate::db::set_settings(&missing_settings).await;
            }

            if dirty {
                let _ = conn_init.apply_settings(settings.clone()).await;
                let _ =
                    crate::db::insert_log("INFO", "Streaming settings synchronized from Turso DB.")
                        .await;
            }

            let cache_size_str = format_cache_size(settings.cache_size);
            let seeding = settings.seeding_enabled;
            let dht = settings.bt_enable_dht;
            let pex = settings.bt_enable_pex;
            let lsd = settings.bt_enable_lsd;
            let max_conn = settings.bt_max_connections;
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = ui_weak.upgrade() {
                    ui.set_torrent_cache_size(cache_size_str.into());
                    ui.set_settings_streaming_seeding(seeding);
                    ui.set_settings_streaming_dht(dht);
                    ui.set_settings_streaming_pex(pex);
                    ui.set_settings_streaming_lsd(lsd);
                    ui.set_settings_server_version(server_version.into());

                    let profile_str = if max_conn >= 200 {
                        "Ultra Fast"
                    } else if max_conn >= 100 {
                        "Fast"
                    } else {
                        "Default"
                    };
                    ui.set_settings_torrent_profile(profile_str.into());
                }
            });
        }
    });

    // Cache size callback
    ui.on_apply_cache_settings({
        let conn = connector.clone();
        let ui_weak = ui.as_weak();
        move |val_gb| {
            let conn = conn.clone();
            let ui_weak = ui_weak.clone();
            tokio::spawn(async move {
                let conn = conn.pinned();
                if let Ok(mut settings) = conn.get_settings().await {
                    let bytes = if val_gb >= 1_000_000.0 {
                        10.0 * 1024.0 * 1024.0 * 1024.0 * 1024.0
                    } else if val_gb <= 0.0 {
                        0.0
                    } else {
                        (val_gb as f64) * 1024.0 * 1024.0 * 1024.0
                    };
                    settings.cache_size = bytes;
                    if (conn.apply_settings(settings).await).is_ok() {
                        let cache_size_str = format_cache_size(bytes);
                        let _ = crate::db::insert_log(
                            "INFO",
                            &format!("Cache size adjusted to: {}", cache_size_str),
                        )
                        .await;
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(ui) = ui_weak.upgrade() {
                                ui.set_torrent_cache_size(cache_size_str.into());
                            }
                        });
                    }
                }
            });
        }
    });

    // Interface language callback
    ui.on_settings_change_interface_language({
        let runtime = runtime.clone();
        move |lang| {
            let rt = runtime.clone();
            let lang = interface_language_code(lang.as_str());
            let locale = map_interface_language_to_locale(&lang);
            if let Err(error) = slint::select_bundled_translation(locale) {
                tracing::error!(%error, %locale, "failed to select bundled translation on language change");
            }
            tokio::spawn(async move {
                let _ = crate::db::set_setting("interface_language", &lang).await;
                let _ = crate::db::insert_log(
                    "INFO",
                    &format!("Interface language changed to: {}", lang),
                )
                .await;
                let model = rt.model().expect("model read failed");
                let mut settings = model.ctx.profile.settings.clone();
                settings.interface_language = lang;
                drop(model);

                rt.dispatch(RuntimeAction {
                    field: None,
                    action: Action::Ctx(ActionCtx::UpdateSettings(settings)),
                });
            });
        }
    });

    // Subtitles language callback
    ui.on_settings_change_subtitles_language({
        let runtime = runtime.clone();
        move |lang| {
            let rt = runtime.clone();
            let lang = language_code(lang.as_str());
            tokio::spawn(async move {
                let _ = crate::db::set_setting("subtitles_language", &lang).await;
                let _ = crate::db::insert_log(
                    "INFO",
                    &format!("Subtitles language changed to: {}", lang),
                )
                .await;
                let model = rt.model().expect("model read failed");
                let mut settings = model.ctx.profile.settings.clone();
                settings.subtitles_language = Some(lang);
                drop(model);

                rt.dispatch(RuntimeAction {
                    field: None,
                    action: Action::Ctx(ActionCtx::UpdateSettings(settings)),
                });
            });
        }
    });

    // Torrent profile callback
    ui.on_settings_change_torrent_profile({
        let conn = connector.clone();
        move |profile| {
            let conn = conn.clone();
            let profile = profile.to_string();
            tokio::spawn(async move {
                let conn = conn.pinned();
                if let Ok(mut settings) = conn.get_settings().await {
                    if profile == "default" {
                        settings.bt_max_connections = 35;
                    } else if profile == "fast" {
                        settings.bt_max_connections = 100;
                    } else if profile == "ultrafast" {
                        settings.bt_max_connections = 200;
                    }
                    let _ = crate::db::set_setting("torrent_profile", &profile).await;
                    let _ = crate::db::insert_log(
                        "INFO",
                        &format!("Torrent connections profile set to: {}", profile),
                    )
                    .await;
                    let _ = conn.apply_settings(settings).await;
                }
            });
        }
    });

    // Clear search history callback
    ui.on_settings_clear_search_history({
        let runtime = runtime.clone();
        move || {
            let rt = runtime.clone();
            tokio::spawn(async move {
                let _ = crate::db::insert_log("INFO", "Search history cleared.").await;
                rt.dispatch(RuntimeAction {
                    field: None,
                    action: Action::Ctx(ActionCtx::ClearSearchHistory),
                });
            });
        }
    });

    // Shutdown streaming server callback
    ui.on_shutdown_server(move || {
        tracing::info!("Closing the app and streaming server...");
        if let Err(error) = slint::quit_event_loop() {
            tracing::error!(%error, "failed to stop the UI event loop");
        }
    });

    // Hardware acceleration toggle callback
    ui.on_settings_change_hardware_acceleration({
        let config_cloned = config.clone();
        let runtime = runtime.clone();
        move |enabled| {
            let mut cfg = config_cloned.clone();
            cfg.hardware_acceleration = enabled;
            crate::config::save_config(&cfg);
            let rt = runtime.clone();
            tokio::spawn(async move {
                let _ = crate::db::set_setting("hardware_acceleration", &enabled.to_string()).await;
                let _ = crate::db::insert_log(
                    "INFO",
                    &format!("Hardware acceleration toggle: {}", enabled),
                )
                .await;
                if let Ok(model) = rt.model() {
                    let mut settings = model.ctx.profile.settings.clone();
                    settings.hardware_decoding = enabled;
                    drop(model);
                    rt.dispatch(RuntimeAction {
                        field: None,
                        action: Action::Ctx(ActionCtx::UpdateSettings(settings)),
                    });
                }
            });
            tracing::info!(
                "Hardware acceleration toggled to: {}. Restart required.",
                enabled
            );
        }
    });

    ui.on_settings_change_thumbnail_previews({
        let native_playback = native_playback.cloned();
        move |enabled| {
            let mut config = crate::config::load_config();
            config.thumbnail_previews_enabled = enabled;
            crate::config::save_config(&config);
            if let Some(playback) = native_playback.as_ref() {
                playback.set_thumbnail_previews_enabled(enabled);
            }
            tracing::info!(enabled, "timeline thumbnail preview preference changed");
        }
    });

    ui.on_settings_export_data({
        let runtime = runtime.clone();
        let ui_weak = ui.as_weak();
        move || {
            let authenticated = runtime
                .model()
                .ok()
                .is_some_and(|model| model.ctx.profile.auth.is_some());
            if !authenticated {
                if let Some(ui) = ui_weak.upgrade() {
                    ui.set_settings_export_loading(false);
                    ui.set_settings_export_state(1);
                    ui.set_settings_export_detail("".into());
                }
                return;
            }
            if let Some(ui) = ui_weak.upgrade() {
                ui.set_settings_export_loading(true);
                ui.set_settings_export_state(2);
                ui.set_settings_export_detail("".into());
            }
            runtime.dispatch(RuntimeAction {
                field: Some(AppModelField::DataExport),
                action: Action::Load(ActionLoad::DataExport),
            });
        }
    });

    ui.on_settings_change_binge_watching({
        let runtime = runtime.clone();
        move |value| update_profile_settings(&runtime, |settings| settings.binge_watching = value)
    });
    ui.on_settings_change_discord_rpc_enabled({
        let runtime = runtime.clone();
        move |value| {
            update_profile_settings(&runtime, |settings| settings.discord_rpc_enabled = value)
        }
    });
    ui.on_settings_change_tidb_api_key({
        let ui_weak = ui.as_weak();
        move |value| {
            if value.as_str() == "••••••••••••" {
                return;
            }
            let value = value.to_string();
            let ui_weak = ui_weak.clone();
            tokio::spawn(async move {
                if let Err(error) = crate::secure_settings::set_tidb_api_key(&value).await {
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = ui_weak.upgrade() {
                            ui.set_error_message(error.to_string().into());
                        }
                    });
                }
            });
        }
    });
    ui.on_settings_change_tidb_show_intro({
        move |value| {
            let mut cfg = crate::config::load_config();
            cfg.tidb_show_intro = value;
            crate::config::save_config(&cfg);
        }
    });
    ui.on_settings_change_tidb_show_recap({
        move |value| {
            let mut cfg = crate::config::load_config();
            cfg.tidb_show_recap = value;
            crate::config::save_config(&cfg);
        }
    });
    ui.on_settings_change_tidb_show_credits({
        move |value| {
            let mut cfg = crate::config::load_config();
            cfg.tidb_show_credits = value;
            crate::config::save_config(&cfg);
        }
    });
    ui.on_settings_change_tidb_show_preview({
        move |value| {
            let mut cfg = crate::config::load_config();
            cfg.tidb_show_preview = value;
            crate::config::save_config(&cfg);
        }
    });
    ui.on_settings_change_hide_spoilers({
        let runtime = runtime.clone();
        move |value| update_profile_settings(&runtime, |settings| settings.hide_spoilers = value)
    });
    ui.on_settings_change_gamepad_support({
        let runtime = runtime.clone();
        move |value| update_profile_settings(&runtime, |settings| settings.gamepad_support = value)
    });
    ui.on_settings_change_play_in_background({
        let runtime = runtime.clone();
        move |value| {
            update_profile_settings(&runtime, |settings| settings.play_in_background = value)
        }
    });
    ui.on_settings_change_subtitles_auto_select({
        let runtime = runtime.clone();
        move |value| {
            update_profile_settings(&runtime, |settings| settings.subtitles_auto_select = value)
        }
    });
    ui.on_settings_change_subtitles_font({
        let runtime = runtime.clone();
        move |value| {
            let value = value.trim().to_owned();
            if !value.is_empty() {
                update_profile_settings(&runtime, |settings| settings.subtitles_font = value);
            }
        }
    });
    ui.on_settings_change_subtitles_size({
        let runtime = runtime.clone();
        move |value| {
            if let Ok(value) = value.trim().parse::<u8>() {
                let value = value.clamp(50, 200);
                update_profile_settings(&runtime, |settings| settings.subtitles_size = value);
            }
        }
    });
    ui.on_settings_change_subtitles_bold({
        let runtime = runtime.clone();
        move |value| update_profile_settings(&runtime, |settings| settings.subtitles_bold = value)
    });
    ui.on_settings_change_subtitles_offset({
        let runtime = runtime.clone();
        move |value| {
            if let Ok(value) = value.trim().parse::<u8>() {
                let value = value.min(100);
                update_profile_settings(&runtime, |settings| settings.subtitles_offset = value);
            }
        }
    });
    ui.on_settings_change_seek_duration({
        let runtime = runtime.clone();
        move |value| {
            if let Ok(seconds) = value.trim().parse::<u32>() {
                let milliseconds = seconds.clamp(1, 120).saturating_mul(1_000);
                update_profile_settings(&runtime, |settings| {
                    settings.seek_time_duration = milliseconds;
                });
            }
        }
    });
    ui.on_settings_change_seek_short_duration({
        let runtime = runtime.clone();
        move |value| {
            if let Ok(seconds) = value.trim().parse::<u32>() {
                let milliseconds = seconds.clamp(1, 120).saturating_mul(1_000);
                update_profile_settings(&runtime, |settings| {
                    settings.seek_short_time_duration = milliseconds;
                });
            }
        }
    });
    ui.on_settings_change_next_video_popup_duration({
        let runtime = runtime.clone();
        move |value| {
            if let Ok(seconds) = value.trim().parse::<u32>() {
                let milliseconds = seconds.min(300).saturating_mul(1_000);
                update_profile_settings(&runtime, |settings| {
                    settings.next_video_notification_duration = milliseconds;
                });
            }
        }
    });
    ui.on_settings_change_external_player({
        let runtime = runtime.clone();
        move |value| {
            let value = value.trim().to_owned();
            update_profile_settings(&runtime, |settings| {
                settings.player_type = (!value.is_empty()
                    && !value.eq_ignore_ascii_case("built-in player"))
                .then_some(value);
            });
        }
    });
    ui.on_settings_change_audio_language({
        let runtime = runtime.clone();
        move |value| {
            let value = value.trim().to_owned();
            update_profile_settings(&runtime, |settings| {
                settings.audio_language = (!value.is_empty()).then(|| language_code(&value));
            });
        }
    });
    ui.on_settings_change_spatial_audio_mode({
        let runtime = runtime.clone();
        let native_playback = native_playback.cloned();
        let ui_weak = ui.as_weak();
        move |value| {
            let Some(mode) = spatial_audio_mode_from_value(value.as_str()) else {
                return;
            };
            if mode == SpatialAudioMode::OmniphonySpatial && !omniphony_decoder_available {
                if let Some(ui) = ui_weak.upgrade() {
                    ui.set_settings_spatial_audio_status(
                        "Omniphony 3D requires the patched libmpv runtime".into(),
                    );
                }
                return;
            }
            update_profile_settings(&runtime, |settings| {
                settings.surround_sound = mode == SpatialAudioMode::SurroundMatrix;
            });
            if let Some(playback) = native_playback.as_ref() {
                playback.set_spatial_audio_mode(mode);
            }
            if let Some(ui) = ui_weak.upgrade() {
                ui.set_settings_spatial_audio_status("Applying spatial audio mode…".into());
            }
            tokio::spawn(async move {
                if let Err(error) =
                    crate::db::set_setting(SPATIAL_AUDIO_MODE_SETTING, spatial_audio_mode_id(mode))
                        .await
                {
                    tracing::warn!(%error, "could not persist spatial audio preference");
                }
            });
        }
    });
    ui.on_settings_change_omniphony_string({
        let state = omniphony_settings.clone();
        let native_playback = native_playback.cloned();
        let ui_weak = ui.as_weak();
        move |key, value| {
            let settings = mutate_omniphony_settings(&state, |settings| {
                change_omniphony_string(settings, key.as_str(), value.as_str());
            });
            let ui = ui_weak.upgrade();
            apply_omniphony_settings(settings, ui.as_ref(), native_playback.as_ref());
        }
    });
    ui.on_settings_change_omniphony_number({
        let state = omniphony_settings.clone();
        let native_playback = native_playback.cloned();
        let ui_weak = ui.as_weak();
        move |key, value| {
            let settings = mutate_omniphony_settings(&state, |settings| {
                change_omniphony_number(settings, key.as_str(), value);
            });
            let ui = ui_weak.upgrade();
            apply_omniphony_settings(settings, ui.as_ref(), native_playback.as_ref());
        }
    });
    ui.on_settings_change_omniphony_bool({
        let state = omniphony_settings.clone();
        let native_playback = native_playback.cloned();
        let ui_weak = ui.as_weak();
        move |key, value| {
            let settings = mutate_omniphony_settings(&state, |settings| {
                change_omniphony_bool(settings, key.as_str(), value);
            });
            let ui = ui_weak.upgrade();
            apply_omniphony_settings(settings, ui.as_ref(), native_playback.as_ref());
        }
    });
    ui.on_settings_recenter_omniphony_head({
        let native_playback = native_playback.cloned();
        move || {
            if let Some(playback) = native_playback.as_ref() {
                playback.recenter_omniphony_head();
            }
        }
    });
    ui.on_settings_change_ass_subtitles_styling({
        let runtime = runtime.clone();
        move |value| {
            update_profile_settings(&runtime, |settings| settings.ass_subtitles_styling = value)
        }
    });
    ui.on_settings_change_subtitles_text_color({
        let runtime = runtime.clone();
        move |value| {
            update_profile_settings(&runtime, |settings| {
                settings.subtitles_text_color = color_to_hex(value);
            });
        }
    });
    ui.on_settings_change_subtitles_background_color({
        let runtime = runtime.clone();
        move |value| {
            update_profile_settings(&runtime, |settings| {
                settings.subtitles_background_color = color_to_hex(value);
            });
        }
    });
    ui.on_settings_change_subtitles_outline_color({
        let runtime = runtime.clone();
        move |value| {
            update_profile_settings(&runtime, |settings| {
                settings.subtitles_outline_color = color_to_hex(value);
            });
        }
    });
    ui.on_settings_toggle_trakt({
        let runtime = runtime.clone();
        move || {
            let trakt_state = runtime.model().ok().and_then(|model| {
                let user_id = model.ctx.profile.auth.as_ref()?.user.id.0.clone();
                Some((model.ctx.profile.has_trakt::<DesktopEnv>(), user_id))
            });
            let Some((has_trakt, user_id)) = trakt_state else {
                return;
            };
            if has_trakt {
                runtime.dispatch(RuntimeAction {
                    field: Some(AppModelField::Ctx),
                    action: Action::Ctx(ActionCtx::LogoutTrakt),
                });
            } else if let Err(error) =
                open::that(format!("https://www.strem.io/trakt/auth/{user_id}"))
            {
                tracing::warn!(%error, "failed to open Trakt authentication");
            }
        }
    });
    ui.on_settings_add_streaming_server_url({
        let runtime = runtime.clone();
        move |value| {
            if let Ok(url) = url::Url::parse(value.trim()) {
                runtime.dispatch(RuntimeAction {
                    field: Some(AppModelField::Ctx),
                    action: Action::Ctx(ActionCtx::AddServerUrl(url)),
                });
            }
        }
    });
    ui.on_settings_select_streaming_server_url({
        let runtime = runtime.clone();
        let ui_weak = ui.as_weak();
        let conn = connector.clone();
        move |value| {
            let value = value.trim().to_owned();
            tracing::info!(url = %value, "streaming server selected in settings");
            match url::Url::parse(&value) {
                Err(error) => tracing::warn!(url = %value, %error, "invalid streaming server url"),
                Ok(url) => {
                let local = crate::local_server::is_local(&url);
                let runtime = runtime.clone();
                let ui_weak = ui_weak.clone();
                let conn = conn.clone();
                let switch = slint::spawn_local(async move {
                // The built-in server has to answer before the app asks it anything.
                if local
                    && let Err(error) = crate::local_server::set_wanted(true).await
                {
                    tracing::error!(%error, "could not start the built-in streaming server");
                    if let Some(ui) = ui_weak.upgrade() {
                        ui.set_error_message(format!("The local server did not start: {error}").into());
                    }
                    return;
                }
                runtime.dispatch(RuntimeAction {
                    field: Some(AppModelField::Ctx),
                    action: Action::Ctx(ActionCtx::AddServerUrl(url.clone())),
                });
                update_profile_settings(&runtime, |settings| settings.streaming_server_url = url);
                if let Some(ui) = ui_weak.upgrade() {
                    ui.set_server_url(value.trim_end_matches('/').into());
                }
                conn.set_server_url(&value);
                load_server_options(conn.clone(), ui_weak.clone());
                // Remember the choice for the app, whatever account or profile is active.
                let choice = value.clone();
                let ui_list = ui_weak.clone();
                tokio::spawn(async move {
                    let _ = crate::db::set_setting(SERVER_CHOICE_SETTING, &choice).await;
                    change_saved_servers(choice, true).await;
                    push_server_list(ui_list);
                });
                if !local
                    && let Err(error) = crate::local_server::set_wanted(false).await
                {
                    tracing::warn!(%error, "the built-in streaming server did not stop cleanly");
                }
                });
                if let Err(error) = switch {
                    tracing::error!(%error, "could not change the streaming server");
                }
                }
            }
        }
    });
    ui.on_settings_search_streaming_servers({
        let ui_weak = ui.as_weak();
        move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            if ui.get_settings_server_searching() {
                return;
            }
            ui.set_settings_server_searching(true);
            ui.set_settings_server_search_status("".into());
            ui.set_settings_found_servers(Default::default());
            let ui_weak = ui_weak.clone();
            tokio::spawn(async move {
                let result = crate::lan_search::search().await;
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(ui) = ui_weak.upgrade() else { return };
                    ui.set_settings_server_searching(false);
                    let found = match result {
                        Ok(found) => found,
                        Err(error) => {
                            ui.set_settings_server_search_status(format!("The search failed: {error}.").into());
                            return;
                        }
                    };
                    tracing::info!(count = found.len(), "servers found on the network");
                    if found.is_empty() {
                        ui.set_settings_server_search_status("No central server found. It has to be on and on the same network as this computer.".into());
                    }
                    let known: Vec<String> = std::iter::once(ui.get_server_url())
                        .chain(ui.get_settings_streaming_server_urls().iter())
                        .map(|u| u.to_string())
                        .collect();
                    let rows: Vec<crate::FoundServerRow> = found
                        .into_iter()
                        .map(|server| {
                            let url = crate::lan_search::address_for(&server, &known);
                            crate::FoundServerRow { name: format!("{} (v{})", server.name, server.version).into(), url: url.into() }
                        })
                        .collect();
                    ui.set_settings_found_servers(slint::ModelRc::new(slint::VecModel::from(rows)));
                });
            });
        }
    });
    ui.on_settings_delete_streaming_server_url({
        let runtime = runtime.clone();
        let ui_weak = ui.as_weak();
        move |value| {
            if is_local_server(value.trim()) {
                return;
            }
            let ui_list = ui_weak.clone();
            let removed = value.trim().to_owned();
            if let Some(ui) = ui_weak.upgrade() {
                let current: Vec<slint::SharedString> = ui.get_settings_streaming_server_urls().iter().filter(|u| u.as_str() != removed).collect();
                ui.set_settings_streaming_server_urls(slint::ModelRc::new(slint::VecModel::from(current)));
            }
            tokio::spawn(async move {
                change_saved_servers(removed, false).await;
                push_server_list(ui_list);
            });
            if let Ok(url) = url::Url::parse(value.trim()) {
                runtime.dispatch(RuntimeAction {
                    field: Some(AppModelField::Ctx),
                    action: Action::Ctx(ActionCtx::DeleteServerUrl(url)),
                });
            }
        }
    });
    ui.on_settings_copy_remote_url(|value| {
        if let Err(error) = arboard::Clipboard::new()
            .and_then(|mut clipboard| clipboard.set_text(value.to_string()))
        {
            tracing::warn!(%error, "failed to copy remote access URL");
        }
    });
    ui.on_settings_change_streaming_https_endpoint({
        let runtime = runtime.clone();
        move |value| {
            let value = value.trim().to_owned();
            update_streaming_server_settings(&runtime, |settings| {
                settings.remote_https =
                    (!value.is_empty() && !value.eq_ignore_ascii_case("disabled")).then_some(value);
            });
        }
    });
    ui.on_settings_change_streaming_transcode_profile({
        let runtime = runtime.clone();
        move |value| {
            let value = value.trim().to_owned();
            update_streaming_server_settings(&runtime, |settings| {
                settings.transcode_profile =
                    (!value.is_empty() && !value.eq_ignore_ascii_case("disabled")).then_some(value);
            });
        }
    });
    ui.on_settings_change_pause_on_minimize({
        let runtime = runtime.clone();
        move |value| {
            update_profile_settings(&runtime, |settings| settings.pause_on_minimize = value)
        }
    });
    ui.on_settings_change_quit_on_close({
        let runtime = runtime.clone();
        move |value| update_profile_settings(&runtime, |settings| settings.quit_on_close = value)
    });

    // Custom Client Settings Callbacks
    ui.on_settings_change_seeding_enabled({
        let conn = connector.clone();
        move |enabled| {
            let conn = conn.clone();
            tokio::spawn(async move {
                let _ = crate::db::set_setting("seeding_enabled", &enabled.to_string()).await;
                let _ = crate::db::insert_log(
                    "INFO",
                    &format!("Torrent seeding changed to: {}", enabled),
                )
                .await;
                let conn = conn.pinned();
                if let Ok(mut settings) = conn.get_settings().await {
                    settings.seeding_enabled = enabled;
                    let _ = conn.apply_settings(settings).await;
                }
            });
        }
    });

    ui.on_settings_change_dht_enabled({
        let conn = connector.clone();
        move |enabled| {
            let conn = conn.clone();
            tokio::spawn(async move {
                let _ = crate::db::set_setting("bt_enable_dht", &enabled.to_string()).await;
                let _ =
                    crate::db::insert_log("INFO", &format!("DHT network changed to: {}", enabled))
                        .await;
                let conn = conn.pinned();
                if let Ok(mut settings) = conn.get_settings().await {
                    settings.bt_enable_dht = enabled;
                    let _ = conn.apply_settings(settings).await;
                }
            });
        }
    });

    ui.on_settings_change_pex_enabled({
        let conn = connector.clone();
        move |enabled| {
            let conn = conn.clone();
            tokio::spawn(async move {
                let _ = crate::db::set_setting("bt_enable_pex", &enabled.to_string()).await;
                let _ =
                    crate::db::insert_log("INFO", &format!("PEX network changed to: {}", enabled))
                        .await;
                let conn = conn.pinned();
                if let Ok(mut settings) = conn.get_settings().await {
                    settings.bt_enable_pex = enabled;
                    let _ = conn.apply_settings(settings).await;
                }
            });
        }
    });

    ui.on_settings_change_lsd_enabled({
        let conn = connector.clone();
        move |enabled| {
            let conn = conn.clone();
            tokio::spawn(async move {
                let _ = crate::db::set_setting("bt_enable_lsd", &enabled.to_string()).await;
                let _ =
                    crate::db::insert_log("INFO", &format!("LSD network changed to: {}", enabled))
                        .await;
                let conn = conn.pinned();
                if let Ok(mut settings) = conn.get_settings().await {
                    settings.bt_enable_lsd = enabled;
                    let _ = conn.apply_settings(settings).await;
                }
            });
        }
    });

    // Diagnostics Logs Callbacks
    ui.on_settings_refresh_logs({
        let conn = connector.clone();
        let ui_weak = ui.as_weak();
        move || {
            let conn = conn.clone();
            let ui_weak = ui_weak.clone();
            tokio::spawn(async move {
                let mut logs_combined = String::new();

                // 1. Fetch Local Application Logs from Turso DB
                if let Ok(db_logs) = crate::db::get_logs(100).await {
                    logs_combined.push_str("--- Local Application Logs (Turso DB) ---\n");
                    for line in db_logs.iter().rev() {
                        logs_combined.push_str(line);
                        logs_combined.push('\n');
                    }
                    logs_combined.push('\n');
                }

                // 2. Fetch Streaming Server Engine Logs
                if let Ok(logs) = conn.get_logs().await {
                    let content = logs
                        .current_human_log
                        .unwrap_or_else(|| "No engine logs available.".to_string());
                    logs_combined.push_str("--- Streaming Server Engine Logs ---\n");
                    logs_combined.push_str(&content);
                } else {
                    logs_combined.push_str(
                        "--- Streaming Server Engine Logs ---\nFailed to retrieve engine logs.",
                    );
                }

                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = ui_weak.upgrade() {
                        ui.set_settings_streaming_logs_text(logs_combined.into());
                    }
                });
            });
        }
    });

    ui.on_settings_open_logs_folder({
        let conn = connector.clone();
        move || {
            let conn = conn.clone();
            tokio::spawn(async move {
                if let Ok(logs) = conn.get_logs().await {
                    let path = logs.log_dir;
                    #[cfg(target_os = "windows")]
                    {
                        let _ = std::process::Command::new("explorer").arg(&path).spawn();
                    }
                    #[cfg(not(target_os = "windows"))]
                    {
                        let _ = std::process::Command::new("xdg-open").arg(&path).spawn();
                    }
                }
            });
        }
    });
}

#[tracing::instrument(skip_all)]
pub fn sync(
    ui: &MainWindow,
    settings: &ProfileSettings,
    user_id: &str,
    trakt_authenticated: bool,
    server_urls: &ServerUrlsBucket,
    streaming_settings: Option<&StreamingServerSettings>,
) {
    let _span = tracing::info_span!("apply_ui_settings").entered();
    sync_interface_theme(ui, settings);
    let locale = map_interface_language_to_locale(&settings.interface_language);
    if let Err(error) = slint::select_bundled_translation(locale) {
        tracing::error!(%error, %locale, "failed to select bundled translation on sync");
    }
    ui.set_settings_interface_language(language_display(&settings.interface_language).into());
    ui.set_settings_subtitles_language(
        settings
            .subtitles_language
            .as_deref()
            .map(language_display)
            .unwrap_or_else(|| "English".to_string())
            .into(),
    );
    ui.set_settings_hardware_acceleration(settings.hardware_decoding);
    ui.set_settings_binge_watching(settings.binge_watching);
    ui.set_settings_discord_rpc_enabled(settings.discord_rpc_enabled);
    ui.set_settings_hide_spoilers(settings.hide_spoilers);
    ui.set_settings_gamepad_support(settings.gamepad_support);
    ui.set_settings_play_in_background(settings.play_in_background);
    ui.set_settings_subtitles_auto_select(settings.subtitles_auto_select);
    ui.set_settings_subtitles_font(settings.subtitles_font.as_str().into());
    ui.set_settings_subtitles_size(settings.subtitles_size.to_string().into());
    ui.set_settings_subtitles_bold(settings.subtitles_bold);
    ui.set_settings_subtitles_offset(settings.subtitles_offset.to_string().into());
    ui.set_settings_seek_duration((settings.seek_time_duration / 1_000).to_string().into());
    ui.set_settings_seek_short_duration(
        (settings.seek_short_time_duration / 1_000)
            .to_string()
            .into(),
    );
    ui.set_settings_next_video_popup_duration(
        (settings.next_video_notification_duration / 1_000)
            .to_string()
            .into(),
    );
    ui.set_settings_external_player(settings.player_type.as_deref().unwrap_or_default().into());
    ui.set_settings_audio_language(
        settings
            .audio_language
            .as_deref()
            .map(language_display)
            .unwrap_or_else(|| "English".to_owned())
            .into(),
    );
    ui.set_settings_ass_subtitles_styling(settings.ass_subtitles_styling);
    if let Some(color) = crate::config::parse_color(&settings.subtitles_text_color) {
        ui.set_settings_subtitles_text_color(color);
    }
    if let Some(color) = crate::config::parse_color(&settings.subtitles_background_color) {
        ui.set_settings_subtitles_background_color(color);
    }
    if let Some(color) = crate::config::parse_color(&settings.subtitles_outline_color) {
        ui.set_settings_subtitles_outline_color(color);
    }
    ui.set_settings_user_id(user_id.into());
    ui.set_settings_trakt_authenticated(trakt_authenticated);

    let mut urls = server_urls
        .items
        .keys()
        .map(url::Url::to_string)
        .collect::<Vec<_>>();
    for saved in SAVED_SERVERS.read().map(|l| l.clone()).unwrap_or_default() {
        if !urls.contains(&saved) {
            urls.push(saved);
        }
    }
    let removed = REMOVED_SERVERS.read().map(|l| l.clone()).unwrap_or_default();
    urls.retain(|u| !removed.contains(u) || is_local_server(u));
    urls.sort_unstable();
    urls.dedup();
    ui.set_settings_streaming_server_urls(slint::ModelRc::new(slint::VecModel::from(
        urls.into_iter()
            .map(slint::SharedString::from)
            .collect::<Vec<_>>(),
    )));
    if let Some(streaming_settings) = streaming_settings {
        ui.set_settings_streaming_https_endpoint(
            streaming_settings
                .remote_https
                .as_deref()
                .unwrap_or("Disabled")
                .into(),
        );
        ui.set_settings_streaming_transcode_profile(
            streaming_settings
                .transcode_profile
                .as_deref()
                .unwrap_or("Disabled")
                .into(),
        );
    }
    ui.set_settings_pause_on_minimize(settings.pause_on_minimize);
    ui.set_settings_quit_on_close(settings.quit_on_close);

    // Apply the same persisted values to the native MPV controls. A
    // stream-specific override is restored when that stream finishes loading.
    ui.set_player_seek_step_seconds(settings.seek_time_duration as f32 / 1_000.0);
    ui.set_player_subtitle_size_percent(f32::from(settings.subtitles_size));
    ui.set_player_subtitle_offset_percent(f32::from(settings.subtitles_offset));
}

#[tracing::instrument(skip_all)]
pub fn sync_data_export(
    ui: &MainWindow,
    data_export: &DataExport,
    runtime: &Arc<Runtime<DesktopEnv, AppModel>>,
) {
    let _span = tracing::info_span!("apply_data_export_state").entered();
    match data_export.export_url.as_ref().map(|(_, value)| value) {
        None => {
            ui.set_settings_export_loading(false);
        }
        Some(Loadable::Loading) => {
            ui.set_settings_export_loading(true);
            ui.set_settings_export_state(2);
            ui.set_settings_export_detail("".into());
        }
        Some(Loadable::Ready(url)) => {
            ui.set_settings_export_loading(false);
            match open::that(url.as_str()) {
                Ok(()) => {
                    ui.set_settings_export_state(3);
                    ui.set_settings_export_detail("".into());
                }
                Err(error) => {
                    tracing::error!(%error, %url, "failed to open data export");
                    ui.set_settings_export_state(4);
                    ui.set_settings_export_detail(url.as_str().into());
                }
            }
            runtime.dispatch(RuntimeAction {
                field: Some(AppModelField::DataExport),
                action: Action::Unload,
            });
        }
        Some(Loadable::Err(error)) => {
            ui.set_settings_export_loading(false);
            ui.set_settings_export_state(5);
            ui.set_settings_export_detail(format!("{error:?}").into());
        }
    }
}
