use crate::config::{AppConfig, HudTheme};

pub fn base_css() -> &'static str {
    r#"
.control-window {
    background-color: #16181f;
    color: #e9ecf3;
}

.control-window headerbar {
    background-color: #1c1f29;
    border-bottom: 1px solid rgba(255, 255, 255, 0.08);
    color: #e9ecf3;
}

.control-card {
    background-color: #1f232e;
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 12px;
    padding: 14px;
}

.section-title {
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.06em;
    color: #8f9bb3;
}

.helper-text {
    font-size: 12px;
    color: #939eb2;
}

.big-clock {
    font-family: "JetBrains Mono", "Fira Code", "Noto Sans Mono", monospace;
    font-size: 46px;
    font-weight: 700;
    font-feature-settings: "tnum";
    color: #f4f7fc;
    padding: 6px 0;
}

.big-clock.clock-ringing {
    color: #ff5c6c;
}

.mode-badge-control {
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.08em;
    color: #7cc4fa;
}

.alarm-banner-btn {
    background-color: #d93644;
    background-image: none;
    color: #ffffff;
    border: 1px solid #ff7a85;
    border-radius: 10px;
    font-weight: 700;
    padding: 8px 14px;
}

.alarm-banner-btn:hover {
    background-color: #e84553;
}

.preset-btn {
    padding: 5px 10px;
    border-radius: 8px;
    font-size: 12px;
    font-weight: 600;
    background-color: #2a3040;
    background-image: none;
    color: #dce4f2;
    border: 1px solid rgba(255, 255, 255, 0.09);
}

.preset-btn:hover {
    background-color: #363e52;
}

.anchor-btn {
    padding: 7px 6px;
    border-radius: 8px;
    font-size: 12px;
    font-weight: 600;
    background-color: #262b39;
    background-image: none;
    color: #c8d2e6;
    border: 1px solid rgba(255, 255, 255, 0.08);
}

.anchor-btn:checked {
    background-color: #2c6be0;
    color: #ffffff;
    border-color: #5b92f5;
}

.lap-list {
    background-color: #171a22;
    border: 1px solid rgba(255, 255, 255, 0.07);
    border-radius: 8px;
}

.lap-row {
    font-family: "JetBrains Mono", "Fira Code", "Noto Sans Mono", monospace;
    font-feature-settings: "tnum";
    font-size: 13px;
    padding: 6px 10px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.05);
}

.quit-btn {
    color: #ff9ba3;
}

.status-pill {
    font-size: 11px;
    color: #8fd3a4;
    padding: 2px 8px;
    border-radius: 999px;
    background-color: rgba(58, 175, 108, 0.16);
}

.status-pill.status-warn {
    color: #ffd166;
    background-color: rgba(255, 183, 3, 0.16);
}

.status-pill.status-alarm {
    color: #ff7b89;
    background-color: rgba(239, 68, 68, 0.22);
}

/* Transparent shell window for overlay HUD */
window.overlay-window,
.overlay-window {
    background-color: transparent;
    background-image: none;
    box-shadow: none;
    border: none;
}
"#
}

struct ThemePalette {
    bg_rgb: (u8, u8, u8),
    border_rgba: &'static str,
    fg_hex: &'static str,
    meta_rgba: &'static str,
    accent_hex: &'static str,
    btn_bg: &'static str,
    btn_hover: &'static str,
    btn_fg: &'static str,
}

fn theme_palette(theme: HudTheme) -> ThemePalette {
    match theme {
        HudTheme::DarkGlass => ThemePalette {
            bg_rgb: (16, 18, 24),
            border_rgba: "rgba(255, 255, 255, 0.18)",
            fg_hex: "#f5f7fc",
            meta_rgba: "rgba(210, 220, 238, 0.78)",
            accent_hex: "#58a6ff",
            btn_bg: "rgba(255, 255, 255, 0.10)",
            btn_hover: "rgba(255, 255, 255, 0.22)",
            btn_fg: "#eef2fa",
        },
        HudTheme::MidnightBlue => ThemePalette {
            bg_rgb: (11, 22, 46),
            border_rgba: "rgba(96, 165, 250, 0.38)",
            fg_hex: "#eaf2ff",
            meta_rgba: "rgba(166, 206, 255, 0.85)",
            accent_hex: "#60a5fa",
            btn_bg: "rgba(96, 165, 250, 0.16)",
            btn_hover: "rgba(96, 165, 250, 0.30)",
            btn_fg: "#e0eeff",
        },
        HudTheme::AmberHud => ThemePalette {
            bg_rgb: (28, 19, 8),
            border_rgba: "rgba(251, 191, 36, 0.45)",
            fg_hex: "#ffd466",
            meta_rgba: "rgba(253, 214, 120, 0.84)",
            accent_hex: "#f59e0b",
            btn_bg: "rgba(245, 158, 11, 0.18)",
            btn_hover: "rgba(245, 158, 11, 0.34)",
            btn_fg: "#ffe8a3",
        },
        HudTheme::MatrixGreen => ThemePalette {
            bg_rgb: (7, 22, 14),
            border_rgba: "rgba(52, 211, 153, 0.45)",
            fg_hex: "#5ef2a6",
            meta_rgba: "rgba(120, 238, 178, 0.82)",
            accent_hex: "#10b981",
            btn_bg: "rgba(16, 185, 129, 0.18)",
            btn_hover: "rgba(16, 185, 129, 0.34)",
            btn_fg: "#c8ffe0",
        },
        HudTheme::HighContrast => ThemePalette {
            bg_rgb: (0, 0, 0),
            border_rgba: "rgba(255, 255, 255, 0.90)",
            fg_hex: "#ffffff",
            meta_rgba: "rgba(255, 235, 120, 0.98)",
            accent_hex: "#fde047",
            btn_bg: "rgba(255, 255, 255, 0.22)",
            btn_hover: "rgba(255, 255, 255, 0.38)",
            btn_fg: "#ffffff",
        },
    }
}

pub fn build_overlay_css(cfg: &AppConfig) -> String {
    let p = theme_palette(cfg.theme);
    let alpha = cfg.opacity.clamp(0.25, 1.0);
    let font_size = cfg.font_size.clamp(14, 48);
    let pad_y = (font_size / 4).clamp(5, 12);
    let pad_x = (font_size / 2).clamp(9, 18);
    let meta_size = (font_size / 2).clamp(9, 13);
    let btn_size = (font_size - 4).clamp(18, 26);

    let (r, g, b) = p.bg_rgb;

    format!(
        r#"
.hud-card {{
    background-color: rgba({r}, {g}, {b}, {alpha:.2});
    border: 1px solid {border};
    border-radius: 12px;
    padding: {pad_y}px {pad_x}px;
    box-shadow: 0 4px 16px rgba(0, 0, 0, 0.45);
}}

.hud-card.alarm-ringing {{
    background-color: rgba(125, 20, 28, 0.92);
    border: 2px solid #ff707c;
}}

.hud-card.alarm-flash {{
    background-color: rgba(185, 92, 12, 0.95);
    border: 2px solid #ffe066;
}}

.hud-meta {{
    font-family: "Inter", "Noto Sans", sans-serif;
    font-size: {meta_size}px;
    font-weight: 700;
    letter-spacing: 0.06em;
    color: {meta};
    text-shadow: 0 1px 2px rgba(0, 0, 0, 0.80);
}}

.hud-time {{
    font-family: "JetBrains Mono", "Fira Code", "Noto Sans Mono", monospace;
    font-feature-settings: "tnum";
    font-size: {font_size}px;
    font-weight: 700;
    color: {fg};
    text-shadow: 0 1px 3px rgba(0, 0, 0, 0.85);
    padding: 0;
    margin: 0;
}}

.hud-card.alarm-ringing .hud-time,
.hud-card.alarm-flash .hud-time {{
    color: #ffffff;
}}

.hud-mini-btn {{
    min-width: {btn_size}px;
    min-height: {btn_size}px;
    padding: 1px 4px;
    margin: 0;
    border-radius: 6px;
    background-color: {btn_bg};
    background-image: none;
    color: {btn_fg};
    border: 1px solid rgba(255, 255, 255, 0.12);
    font-size: 11px;
    box-shadow: none;
}}

.hud-mini-btn:hover {{
    background-color: {btn_hover};
}}

.hud-alarm-row {{
    margin-top: 2px;
}}

.hud-alarm-label {{
    font-size: 11px;
    font-weight: 800;
    letter-spacing: 0.07em;
    color: #ffffff;
    text-shadow: 0 1px 2px rgba(0, 0, 0, 0.85);
}}

.hud-stop-btn {{
    min-height: 22px;
    padding: 2px 8px;
    border-radius: 6px;
    background-color: #ffffff;
    background-image: none;
    color: #9e1c26;
    font-size: 11px;
    font-weight: 800;
    border: none;
    box-shadow: none;
}}

.hud-stop-btn:hover {{
    background-color: #ffe5e7;
}}

.hud-progress trough {{
    min-height: 3px;
    border-radius: 999px;
    background-color: rgba(255, 255, 255, 0.16);
    border: none;
    margin-top: 3px;
}}

.hud-progress progress {{
    min-height: 3px;
    border-radius: 999px;
    background-color: {accent};
    background-image: none;
    border: none;
}}

.hud-card.alarm-ringing .hud-progress progress,
.hud-card.alarm-flash .hud-progress progress {{
    background-color: #ffe066;
}}
"#,
        border = p.border_rgba,
        meta = p.meta_rgba,
        fg = p.fg_hex,
        btn_bg = p.btn_bg,
        btn_hover = p.btn_hover,
        btn_fg = p.btn_fg,
        accent = p.accent_hex,
    )
}
