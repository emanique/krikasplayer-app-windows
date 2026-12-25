//! Theme list shared with the web player (Settings -> Interface -> Theme).
//! Same ids, names and order as the web; the choice is kept in the account
//! settings (interfaceTheme), so the app and the web player use the same theme.

/// (id, name, accent, background, secondary background, card, card border, text)
pub const THEMES: &[(&str, &str, &str, &str, &str, &str, &str, &str)] = &[
    ("blueberry", "Blueberry", "#7b5bf5", "#0c0b11", "#1a173e", "#0f0d20", "#2c2a3b", "#ffffffe6"),
    ("night", "Night", "#7b5bf5", "#0c0b11", "#1d1b25", "#100f16", "#2c2b31", "#f9f9f9"),
    ("ocean", "Ocean", "#5b7ff5", "#040e1c", "#1e324b", "#08101d", "#252c37", "#f9f9f9"),
    ("lime", "Lime", "#d1f600", "#020302", "#101200", "#151713", "#30322f", "#f9f9f9"),
    ("vulcano", "Vulcano", "#bb3d24", "#080302", "#200808", "#1d0908", "#372625", "#f9f9f9"),
    ("paper", "Paper", "#7b5bf5", "#bdbdbd", "#f7f4f4", "#e8e8e8", "#cfcfcf", "#161616"),
    ("dracula", "Dracula Dark", "#bd93f9", "#282a36", "#44475a", "#21222c", "#6272a4", "#f8f8f2"),
    ("nord", "Nordic Frost (Nord)", "#88c0d0", "#2e3440", "#3b4252", "#434c5e", "#4c566a", "#eceff4"),
    ("catppuccin", "Catppuccin Mocha", "#cba6f7", "#1e1e2e", "#181825", "#313244", "#45475a", "#cdd6f4"),
    ("tokyo-night", "Tokyo Night", "#7aa2f7", "#1a1b26", "#24283b", "#1f2335", "#414868", "#c0caf5"),
    ("cyberpunk", "Cyberpunk Neon", "#ff007f", "#0d0221", "#02010a", "#190a38", "#2b0b57", "#00f5d4"),
    ("rose-pine", "Rose Pine Moon", "#ea9a97", "#232136", "#2a273f", "#393552", "#44415a", "#e0def4"),
    ("gruvbox", "Gruvbox Dark", "#fe8019", "#1d2021", "#282828", "#3c3836", "#504945", "#ebdbb2"),
    ("midnight-blue", "Midnight Blue Studio", "#3b82f6", "#0b132b", "#1c2541", "#111b36", "#1e294b", "#ffffff"),
    ("emerald", "Emerald Cyber", "#10b981", "#064e3b", "#047857", "#065f46", "#059669", "#ffffff"),
    ("sunset-crimson", "Sunset Crimson", "#f43f5e", "#4c0519", "#881337", "#9f1239", "#be123c", "#ffffff"),
    ("snow", "Snow Light Mode", "#6366f1", "#f8fafc", "#e2e8f0", "#ffffff", "#cbd5e1", "#0f172a"),
    ("cream-coral", "Cream & Coral Warm", "#f97316", "#fafaf9", "#f5f5f4", "#ffffff", "#e7e5e4", "#1c1917"),
    ("oled", "OLED Pitch Black", "#a855f7", "#000000", "#121212", "#181818", "#282828", "#ffffff"),
    ("christmas", "Christmas", "#ffd38a", "#051314", "#0d3730", "#0c2623", "#293f3b", "#fff9eb"),
    ("newyear", "New Year", "#f8d598", "#060b1b", "#142246", "#101933", "#2d344a", "#fffbf3"),
    ("valentine", "Valentine's Day", "#ffb9b6", "#130c1a", "#2d1729", "#241423", "#3e2f3c", "#fff7f5"),
    ("easter", "Easter", "#9be8cc", "#100d20", "#231937", "#1e1630", "#393148", "#fff9f6"),
    ("solstice", "Solstice", "#ffcf78", "#0b1126", "#1b203f", "#161c37", "#32374d", "#fffaef"),
    ("halloween", "Halloween", "#ffba68", "#100c1e", "#251937", "#1f162f", "#3a3146", "#fff8ef"),
];

pub fn by_id(id: &str) -> Option<(usize, &'static (&'static str, &'static str, &'static str, &'static str, &'static str, &'static str, &'static str, &'static str))> {
    THEMES.iter().enumerate().find(|(_, t)| t.0 == id)
}

pub fn by_name(name: &str) -> Option<(usize, &'static (&'static str, &'static str, &'static str, &'static str, &'static str, &'static str, &'static str, &'static str))> {
    THEMES.iter().enumerate().find(|(_, t)| t.1 == name)
}
