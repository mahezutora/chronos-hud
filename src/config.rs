use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Mode {
    #[default]
    Timer,
    Stopwatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AnchorPosition {
    TopLeft,
    TopCenter,
    #[default]
    TopRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

impl AnchorPosition {
    pub const ALL: [AnchorPosition; 6] = [
        AnchorPosition::TopLeft,
        AnchorPosition::TopCenter,
        AnchorPosition::TopRight,
        AnchorPosition::BottomLeft,
        AnchorPosition::BottomCenter,
        AnchorPosition::BottomRight,
    ];

    pub fn label(self) -> &'static str {
        match self {
            AnchorPosition::TopLeft => "Top-Left",
            AnchorPosition::TopCenter => "Top-Center",
            AnchorPosition::TopRight => "Top-Right",
            AnchorPosition::BottomLeft => "Bottom-Left",
            AnchorPosition::BottomCenter => "Bottom-Center",
            AnchorPosition::BottomRight => "Bottom-Right",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum OverlayLayer {
    #[default]
    Overlay,
    Top,
}

impl OverlayLayer {
    pub fn label(self) -> &'static str {
        match self {
            OverlayLayer::Overlay => "Overlay (Di Atas Game Fullscreen)",
            OverlayLayer::Top => "Top (Window Normal)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum HudTheme {
    #[default]
    DarkGlass,
    MidnightBlue,
    AmberHud,
    MatrixGreen,
    HighContrast,
}

impl HudTheme {
    pub const ALL: [HudTheme; 5] = [
        HudTheme::DarkGlass,
        HudTheme::MidnightBlue,
        HudTheme::AmberHud,
        HudTheme::MatrixGreen,
        HudTheme::HighContrast,
    ];

    pub fn label(self) -> &'static str {
        match self {
            HudTheme::DarkGlass => "Dark Glass",
            HudTheme::MidnightBlue => "Midnight Blue",
            HudTheme::AmberHud => "Amber HUD",
            HudTheme::MatrixGreen => "Matrix Green",
            HudTheme::HighContrast => "High Contrast",
        }
    }

    pub fn from_index(idx: u32) -> Self {
        Self::ALL.get(idx as usize).copied().unwrap_or_default()
    }

    pub fn to_index(self) -> u32 {
        Self::ALL.iter().position(|&t| t == self).unwrap_or(0) as u32
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AlarmSound {
    BuiltinBeep,
    #[default]
    BuiltinChime,
    BuiltinRadar,
    SystemOcean,
    SystemFreedesktop,
    SystemBell,
    Custom(String),
}

impl AlarmSound {
    pub const LABELS: [&'static str; 7] = [
        "Built-in Chime",
        "Built-in Beep",
        "Built-in Radar",
        "KDE Ocean Alarm",
        "Freedesktop Alarm",
        "KDE Bell",
        "Custom File",
    ];

    pub fn to_index(&self) -> u32 {
        match self {
            AlarmSound::BuiltinChime => 0,
            AlarmSound::BuiltinBeep => 1,
            AlarmSound::BuiltinRadar => 2,
            AlarmSound::SystemOcean => 3,
            AlarmSound::SystemFreedesktop => 4,
            AlarmSound::SystemBell => 5,
            AlarmSound::Custom(_) => 6,
        }
    }

    pub fn from_index(idx: u32, custom_path: &str) -> Self {
        match idx {
            0 => AlarmSound::BuiltinChime,
            1 => AlarmSound::BuiltinBeep,
            2 => AlarmSound::BuiltinRadar,
            3 => AlarmSound::SystemOcean,
            4 => AlarmSound::SystemFreedesktop,
            5 => AlarmSound::SystemBell,
            _ => AlarmSound::Custom(custom_path.to_string()),
        }
    }

    pub fn custom_path(&self) -> Option<&str> {
        match self {
            AlarmSound::Custom(p) if !p.is_empty() => Some(p.as_str()),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub last_mode: Mode,
    pub timer_hours: u32,
    pub timer_minutes: u32,
    pub timer_seconds: u32,
    pub timer_label: String,
    pub timer_auto_loop: bool,
    pub overlay_visible: bool,
    pub overlay_layer: OverlayLayer,
    pub anchor: AnchorPosition,
    pub margin_x: i32,
    pub margin_y: i32,
    pub monitor_connector: Option<String>,
    pub font_size: i32,
    pub opacity: f64,
    pub show_milliseconds: bool,
    pub show_progress_bar: bool,
    pub show_quick_controls: bool,
    pub click_through: bool,
    pub theme: HudTheme,
    pub alarm_sound: AlarmSound,
    pub alarm_volume: f64,
    pub alarm_repeat: bool,
    pub alarm_desktop_notify: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            last_mode: Mode::Timer,
            timer_hours: 0,
            timer_minutes: 5,
            timer_seconds: 0,
            timer_label: String::new(),
            timer_auto_loop: false,
            overlay_visible: true,
            overlay_layer: OverlayLayer::Overlay,
            anchor: AnchorPosition::TopRight,
            margin_x: 18,
            margin_y: 18,
            monitor_connector: None,
            font_size: 72,
            opacity: 0.92,
            show_milliseconds: false,
            show_progress_bar: false,
            show_quick_controls: false,
            click_through: false,
            theme: HudTheme::DarkGlass,
            alarm_sound: AlarmSound::BuiltinChime,
            alarm_volume: 0.8,
            alarm_repeat: true,
            alarm_desktop_notify: true,
        }
    }
}

impl AppConfig {
    pub fn sanitize(&mut self) {
        self.timer_hours = self.timer_hours.min(23);
        self.timer_minutes = self.timer_minutes.min(59);
        self.timer_seconds = self.timer_seconds.min(59);
        self.margin_x = self.margin_x.clamp(0, 400);
        self.margin_y = self.margin_y.clamp(0, 400);
        self.font_size = self.font_size.clamp(16, 160);
        self.opacity = self.opacity.clamp(0.25, 1.0);
        self.alarm_volume = self.alarm_volume.clamp(0.0, 1.0);
    }

    pub fn timer_duration(&self) -> Duration {
        let total = u64::from(self.timer_hours) * 3600
            + u64::from(self.timer_minutes) * 60
            + u64::from(self.timer_seconds);
        Duration::from_secs(total)
    }

    pub fn config_path() -> PathBuf {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME")
            && !xdg.is_empty()
        {
            return PathBuf::from(xdg).join("chronos-hud").join("config.json");
        }
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        PathBuf::from(home)
            .join(".config")
            .join("chronos-hud")
            .join("config.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        Self::load_from(&path)
    }

    pub fn load_from(path: &PathBuf) -> Self {
        match fs::read_to_string(path) {
            Ok(data) => {
                let mut cfg: AppConfig = serde_json::from_str(&data).unwrap_or_default();
                cfg.sanitize();
                cfg
            }
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) {
        let path = Self::config_path();
        if let Err(err) = self.save_to(&path) {
            eprintln!("chronos-hud: failed to save config to {}: {err}", path.display());
        }
    }

    pub fn save_to(&self, path: &PathBuf) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        fs::write(path, json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_values_match_spec() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.last_mode, Mode::Timer);
        assert_eq!(cfg.timer_duration(), Duration::from_secs(300));
        assert_eq!(cfg.overlay_layer, OverlayLayer::Overlay);
        assert_eq!(cfg.anchor, AnchorPosition::TopRight);
        assert_eq!(cfg.font_size, 72);
        assert!((cfg.opacity - 0.92).abs() < f64::EPSILON);
        assert!(cfg.overlay_visible);
        assert!(!cfg.show_progress_bar);
        assert!(!cfg.show_quick_controls);
        assert!(!cfg.click_through);
        assert_eq!(cfg.alarm_sound, AlarmSound::BuiltinChime);
        assert!((cfg.alarm_volume - 0.8).abs() < f64::EPSILON);
        assert!(cfg.alarm_repeat);
        assert!(cfg.alarm_desktop_notify);
    }

    #[test]
    fn round_trip_json_serialization() {
        let cfg = AppConfig {
            last_mode: Mode::Stopwatch,
            timer_hours: 1,
            timer_minutes: 23,
            timer_seconds: 45,
            timer_label: "Boss Respawn".to_string(),
            timer_auto_loop: true,
            anchor: AnchorPosition::BottomLeft,
            theme: HudTheme::AmberHud,
            alarm_sound: AlarmSound::Custom("/tmp/custom.wav".to_string()),
            monitor_connector: Some("DP-1".to_string()),
            ..Default::default()
        };

        let json = serde_json::to_string_pretty(&cfg).expect("serialize");
        let parsed: AppConfig = serde_json::from_str(&json).expect("deserialize");

        assert_eq!(parsed.last_mode, Mode::Stopwatch);
        assert_eq!(parsed.timer_duration(), Duration::from_secs(5025));
        assert_eq!(parsed.timer_label, "Boss Respawn");
        assert!(parsed.timer_auto_loop);
        assert_eq!(parsed.anchor, AnchorPosition::BottomLeft);
        assert_eq!(parsed.theme, HudTheme::AmberHud);
        assert_eq!(
            parsed.alarm_sound,
            AlarmSound::Custom("/tmp/custom.wav".to_string())
        );
        assert_eq!(parsed.monitor_connector.as_deref(), Some("DP-1"));
    }

    #[test]
    fn sanitize_clamps_out_of_range_values() {
        let mut cfg = AppConfig {
            timer_hours: 99,
            timer_minutes: 120,
            timer_seconds: 99,
            margin_x: -50,
            margin_y: 999,
            font_size: 4,
            opacity: 2.5,
            alarm_volume: -0.5,
            ..Default::default()
        };
        cfg.sanitize();
        assert_eq!(cfg.timer_hours, 23);
        assert_eq!(cfg.timer_minutes, 59);
        assert_eq!(cfg.timer_seconds, 59);
        assert_eq!(cfg.margin_x, 0);
        assert_eq!(cfg.margin_y, 400);
        assert_eq!(cfg.font_size, 16);
        assert!((cfg.opacity - 1.0).abs() < f64::EPSILON);
        assert!((cfg.alarm_volume - 0.0).abs() < f64::EPSILON);
    }

    #[test]
    fn partial_json_uses_defaults_for_missing_fields() {
        let json = r#"{"font_size": 30, "theme": "MatrixGreen"}"#;
        let cfg: AppConfig = serde_json::from_str(json).expect("deserialize partial");
        assert_eq!(cfg.font_size, 30);
        assert_eq!(cfg.theme, HudTheme::MatrixGreen);
        assert_eq!(cfg.timer_minutes, 5);
        assert_eq!(cfg.anchor, AnchorPosition::TopRight);
    }
}
