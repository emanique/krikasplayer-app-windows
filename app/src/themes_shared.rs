//! Theme list shared with the web player (Settings -> Interface -> Theme).
//! Same ids, names and order as the web; the choice is kept in the account
//! settings (interfaceTheme), so the app and the web player use the same theme.

/// (id, name, accent, background, secondary background, card, card border, text)
pub const THEMES: &[(&str, &str, &str, &str, &str, &str, &str, &str)] = &[
    ("krikas", "KriKas", "#ff801a", "#17121c", "#3a201e", "#261d27", "#40353b", "#fff4e6"),
    ("blueberry", "Blue Hour", "#7aa8ff", "#101626", "#1f2f54", "#182138", "#2c3650", "#ecf2ff"),
    ("night", "Harbour Night", "#e2b268", "#111316", "#262a30", "#1c1f24", "#34373d", "#eef0f2"),
    ("ocean", "Open Sea", "#54d6c8", "#061c24", "#0a4854", "#0a2c36", "#1e444c", "#e6f8f8"),
    ("lime", "Seaweed", "#bcde5c", "#111910", "#2c421e", "#1b2718", "#32402b", "#f1f7e6"),
    ("vulcano", "Ember", "#ff6842", "#1c0c0c", "#581814", "#2e1413", "#472a27", "#ffeee6"),
    ("paper", "Dry Sand", "#ce5212", "#faf3e8", "#f0e0c8", "#fffbf4", "#ebe4da", "#30221c"),
    ("dracula", "Dracula Dark", "#bd93f9", "#282a36", "#44475a", "#21222c", "#3b3c44", "#f8f8f2"),
    ("nord", "Nordic Frost (Nord)", "#88c0d0", "#2e3440", "#3b4252", "#434c5e", "#576070", "#eceff4"),
    ("catppuccin", "Catppuccin Mocha", "#cba6f7", "#1e1e2e", "#181825", "#313244", "#444659", "#cdd6f4"),
    ("tokyo-night", "Tokyo Night", "#7aa2f7", "#1a1b26", "#24283b", "#1f2335", "#32374c", "#c0caf5"),
    ("cyberpunk", "Cyberpunk Neon", "#ff007f", "#0d0221", "#02010a", "#190a38", "#16264b", "#00f5d4"),
    ("rose-pine", "Rose Pine Moon", "#ea9a97", "#232136", "#2a273f", "#393552", "#4d4965", "#e0def4"),
    ("gruvbox", "Gruvbox Dark", "#fe8019", "#1d2021", "#282828", "#3c3836", "#514c45", "#ebdbb2"),
    ("midnight-blue", "Midnight Blue Studio", "#3b82f6", "#0b132b", "#1c2541", "#111b36", "#2e364e", "#ffffff"),
    ("emerald", "Emerald Cyber", "#10b981", "#064e3b", "#047857", "#065f46", "#24725c", "#ffffff"),
    ("sunset-crimson", "Sunset Crimson", "#f43f5e", "#4c0519", "#881337", "#9f1239", "#ab2e51", "#ffffff"),
    ("snow", "Snow Light Mode", "#6366f1", "#f8fafc", "#e2e8f0", "#ffffff", "#e2e3e5", "#0f172a"),
    ("cream-coral", "Cream & Coral Warm", "#f97316", "#fafaf9", "#f5f5f4", "#ffffff", "#e4e3e3", "#1c1917"),
    ("oled", "OLED Pitch Black", "#a855f7", "#000000", "#121212", "#181818", "#343434", "#ffffff"),
];

pub fn by_id(id: &str) -> Option<(usize, &'static (&'static str, &'static str, &'static str, &'static str, &'static str, &'static str, &'static str, &'static str))> {
    THEMES.iter().enumerate().find(|(_, t)| t.0 == id)
}

/// The theme with this id or, when the app has no such theme (the seasonal ones of
/// other apps), the first of the list.
pub fn by_id_or_default(id: &str) -> (usize, &'static (&'static str, &'static str, &'static str, &'static str, &'static str, &'static str, &'static str, &'static str)) {
    by_id(id).unwrap_or((0, &THEMES[0]))
}

pub fn by_name(name: &str) -> Option<(usize, &'static (&'static str, &'static str, &'static str, &'static str, &'static str, &'static str, &'static str, &'static str))> {
    THEMES.iter().enumerate().find(|(_, t)| t.1 == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_theme_gives_the_default() {
        assert_eq!(by_id_or_default("christmas").1.0, "krikas");
        assert_eq!(by_id_or_default("nord").1.0, "nord");
    }
}
