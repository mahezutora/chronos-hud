use crate::config::{AnchorPosition, AppConfig, Mode, OverlayLayer};
use crate::engine::RunState;
use crate::style::build_overlay_css;
use gtk4::cairo;
use gtk4::gdk;
use gtk4::prelude::*;
use gtk4::{Align, Application, Box as GtkBox, Button, CssProvider, Label, Orientation, ProgressBar, Window};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::cell::Cell;
use std::rc::Rc;

#[derive(Clone)]
pub struct OverlayHud {
    window: Window,
    card: GtkBox,
    top_row: GtkBox,
    meta_label: Label,
    time_label: Label,
    controls_box: GtkBox,
    toggle_btn: Button,
    secondary_btn: Button,
    settings_btn: Button,
    alarm_row: GtkBox,
    stop_alarm_btn: Button,
    progress_bar: ProgressBar,
    click_through: Rc<Cell<bool>>,
    layer_shell_active: bool,
    alarm_ringing: Rc<Cell<bool>>,
}

impl OverlayHud {
    pub fn new(app: &Application, initial_cfg: &AppConfig) -> Self {
        let window = Window::builder()
            .application(app)
            .title("Chronos HUD Overlay")
            .decorated(false)
            .resizable(false)
            .default_width(1)
            .default_height(1)
            .build();
        window.add_css_class("overlay-window");

        let layer_shell_active = gtk4_layer_shell::is_supported();
        if layer_shell_active {
            window.init_layer_shell();
            window.set_namespace(Some("chronos-hud"));
            window.set_exclusive_zone(0);
            // Critical for gaming: never steal keyboard focus from fullscreen games.
            window.set_keyboard_mode(KeyboardMode::None);
            apply_layer_shell_props(&window, initial_cfg);
        } else {
            eprintln!(
                "chronos-hud: compositor does not support zwlr_layer_shell_v1; falling back to normal window"
            );
        }

        let card = GtkBox::builder()
            .orientation(Orientation::Vertical)
            .spacing(2)
            .build();
        card.add_css_class("hud-card");

        // Top compact row: mode badge + optional label + quick mini buttons.
        let top_row = GtkBox::builder()
            .orientation(Orientation::Horizontal)
            .spacing(8)
            .valign(Align::Center)
            .build();

        let meta_label = Label::builder()
            .label("TIMER")
            .halign(Align::Start)
            .hexpand(true)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .max_width_chars(18)
            .build();
        meta_label.add_css_class("hud-meta");

        let controls_box = GtkBox::builder()
            .orientation(Orientation::Horizontal)
            .spacing(3)
            .halign(Align::End)
            .valign(Align::Center)
            .build();

        let toggle_btn = Button::with_label("▶");
        toggle_btn.set_tooltip_text(Some("Mulai / Jeda"));
        toggle_btn.set_focusable(false);
        toggle_btn.add_css_class("hud-mini-btn");

        let secondary_btn = Button::with_label("↺");
        secondary_btn.set_tooltip_text(Some("Reset / Lap"));
        secondary_btn.set_focusable(false);
        secondary_btn.add_css_class("hud-mini-btn");

        let settings_btn = Button::with_label("⚙");
        settings_btn.set_tooltip_text(Some("Buka Kontrol & Pengaturan"));
        settings_btn.set_focusable(false);
        settings_btn.add_css_class("hud-mini-btn");

        controls_box.append(&toggle_btn);
        controls_box.append(&secondary_btn);
        controls_box.append(&settings_btn);

        top_row.append(&meta_label);
        top_row.append(&controls_box);

        // Main time display.
        let time_label = Label::builder()
            .label("05:00")
            .halign(Align::Center)
            .build();
        time_label.add_css_class("hud-time");

        // Alarm ringing row (hidden until timer finishes).
        let alarm_row = GtkBox::builder()
            .orientation(Orientation::Horizontal)
            .spacing(8)
            .halign(Align::Center)
            .valign(Align::Center)
            .visible(false)
            .build();
        alarm_row.add_css_class("hud-alarm-row");

        let alarm_label = Label::new(Some("ALARM!"));
        alarm_label.add_css_class("hud-alarm-label");

        let stop_alarm_btn = Button::with_label("Stop 🔕");
        stop_alarm_btn.set_focusable(false);
        stop_alarm_btn.add_css_class("hud-stop-btn");

        alarm_row.append(&alarm_label);
        alarm_row.append(&stop_alarm_btn);

        // Sleek bottom progress bar (Timer mode only).
        let progress_bar = ProgressBar::builder()
            .fraction(0.0)
            .hexpand(true)
            .build();
        progress_bar.add_css_class("hud-progress");

        card.append(&top_row);
        card.append(&time_label);
        card.append(&alarm_row);
        card.append(&progress_bar);

        window.set_child(Some(&card));

        let click_through = Rc::new(Cell::new(initial_cfg.click_through));
        let ct_clone = Rc::clone(&click_through);
        window.connect_map(move |win| {
            apply_input_region(win, ct_clone.get());
        });

        let hud = Self {
            window,
            card,
            top_row,
            meta_label,
            time_label,
            controls_box,
            toggle_btn,
            secondary_btn,
            settings_btn,
            alarm_row,
            stop_alarm_btn,
            progress_bar,
            click_through,
            layer_shell_active,
            alarm_ringing: Rc::new(Cell::new(false)),
        };

        hud.set_quick_visible(initial_cfg.show_quick_controls);
        hud.progress_bar.set_visible(initial_cfg.show_progress_bar);
        hud
    }

    /// Mode label + quick buttons live in the top row. Hidden by default so the
    /// overlay shows nothing but the number, like the Steam overlay.
    fn set_quick_visible(&self, visible: bool) {
        self.top_row.set_visible(visible);
        self.controls_box.set_visible(visible);
    }

    pub fn present_if_visible(&self, cfg: &AppConfig) {
        if cfg.overlay_visible {
            self.window.present();
            self.apply_click_through(cfg.click_through);
        } else {
            self.window.set_visible(false);
        }
    }

    pub fn apply_config(&self, cfg: &AppConfig, dynamic_css_provider: &CssProvider) {
        dynamic_css_provider.load_from_data(&build_overlay_css(cfg));

        if self.layer_shell_active {
            apply_layer_shell_props(&self.window, cfg);
        }

        self.set_quick_visible(cfg.show_quick_controls);
        self.apply_click_through(cfg.click_through);
        self.stop_alarm_btn.set_visible(!cfg.click_through);

        if cfg.overlay_visible {
            self.window.set_visible(true);
            // Re-apply region after showing to be safe on Wayland surfaces.
            self.apply_click_through(cfg.click_through);
        } else {
            self.window.set_visible(false);
        }
    }

    pub fn apply_click_through(&self, enabled: bool) {
        self.click_through.set(enabled);
        apply_input_region(&self.window, enabled);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_display(
        &self,
        mode: Mode,
        time_text: &str,
        timer_label: &str,
        is_running: bool,
        run_state: RunState,
        progress: f64,
        show_progress_bar: bool,
        show_quick_controls: bool,
        alarm_flash: bool,
    ) {
        let meta = match mode {
            Mode::Timer => {
                if timer_label.trim().is_empty() {
                    "TIMER".to_string()
                } else {
                    format!("TIMER · {}", timer_label.trim())
                }
            }
            Mode::Stopwatch => "STOPWATCH".to_string(),
        };
        if self.meta_label.text().as_str() != meta {
            self.meta_label.set_text(&meta);
        }
        if self.time_label.text().as_str() != time_text {
            self.time_label.set_text(time_text);
        }

        let play_icon = if is_running { "⏸" } else { "▶" };
        if self.toggle_btn.label().as_deref() != Some(play_icon) {
            self.toggle_btn.set_label(play_icon);
        }

        let (sec_icon, sec_tip) = match mode {
            Mode::Timer => ("↺", "Reset Timer"),
            Mode::Stopwatch => ("⚑", "Catat Lap"),
        };
        if self.secondary_btn.label().as_deref() != Some(sec_icon) {
            self.secondary_btn.set_label(sec_icon);
            self.secondary_btn.set_tooltip_text(Some(sec_tip));
        }

        self.set_quick_visible(show_quick_controls);

        let show_bar = mode == Mode::Timer && show_progress_bar;
        self.progress_bar.set_visible(show_bar);
        if show_bar {
            self.progress_bar.set_fraction(progress.clamp(0.0, 1.0));
        }

        let ringing = run_state == RunState::Ringing;
        let prev_ringing = self.alarm_ringing.replace(ringing);
        if ringing != prev_ringing {
            self.alarm_row.set_visible(ringing);
            self.stop_alarm_btn.set_visible(!self.click_through.get());
        }

        if ringing {
            if !self.card.has_css_class("alarm-ringing") {
                self.card.add_css_class("alarm-ringing");
            }
            if alarm_flash {
                if !self.card.has_css_class("alarm-flash") {
                    self.card.add_css_class("alarm-flash");
                }
            } else {
                self.card.remove_css_class("alarm-flash");
            }
        } else {
            self.card.remove_css_class("alarm-ringing");
            self.card.remove_css_class("alarm-flash");
        }
    }

    pub fn connect_toggle<F: Fn() + 'static>(&self, f: F) {
        self.toggle_btn.connect_clicked(move |_| f());
    }

    pub fn connect_secondary<F: Fn() + 'static>(&self, f: F) {
        self.secondary_btn.connect_clicked(move |_| f());
    }

    pub fn connect_open_controls<F: Fn() + 'static>(&self, f: F) {
        self.settings_btn.connect_clicked(move |_| f());
    }

    pub fn connect_stop_alarm<F: Fn() + 'static>(&self, f: F) {
        self.stop_alarm_btn.connect_clicked(move |_| f());
    }
}

fn apply_layer_shell_props(window: &Window, cfg: &AppConfig) {
    let layer = match cfg.overlay_layer {
        OverlayLayer::Overlay => Layer::Overlay,
        OverlayLayer::Top => Layer::Top,
    };
    window.set_layer(layer);

    let (top, bottom, left, right) = match cfg.anchor {
        AnchorPosition::TopLeft => (true, false, true, false),
        AnchorPosition::TopCenter => (true, false, false, false),
        AnchorPosition::TopRight => (true, false, false, true),
        AnchorPosition::BottomLeft => (false, true, true, false),
        AnchorPosition::BottomCenter => (false, true, false, false),
        AnchorPosition::BottomRight => (false, true, false, true),
    };

    window.set_anchor(Edge::Top, top);
    window.set_anchor(Edge::Bottom, bottom);
    window.set_anchor(Edge::Left, left);
    window.set_anchor(Edge::Right, right);

    window.set_margin(Edge::Top, if top { cfg.margin_y } else { 0 });
    window.set_margin(Edge::Bottom, if bottom { cfg.margin_y } else { 0 });
    window.set_margin(Edge::Left, if left { cfg.margin_x } else { 0 });
    window.set_margin(Edge::Right, if right { cfg.margin_x } else { 0 });

    let monitor = find_monitor(cfg.monitor_connector.as_deref());
    window.set_monitor(monitor.as_ref());
}

fn find_monitor(connector: Option<&str>) -> Option<gdk::Monitor> {
    let target = connector?;
    if target.is_empty() {
        return None;
    }
    let display = gdk::Display::default()?;
    let monitors = display.monitors();
    for i in 0..monitors.n_items() {
        if let Some(obj) = monitors.item(i)
            && let Ok(mon) = obj.downcast::<gdk::Monitor>()
            && mon.connector().as_deref() == Some(target)
        {
            return Some(mon);
        }
    }
    None
}

fn apply_input_region(window: &Window, click_through: bool) {
    let Some(surface) = window.surface() else {
        return;
    };
    if click_through {
        let empty = cairo::Region::create();
        surface.set_input_region(Some(&empty));
    } else {
        let rect = cairo::RectangleInt::new(0, 0, i32::MAX / 2, i32::MAX / 2);
        let full = cairo::Region::create_rectangle(&rect);
        surface.set_input_region(Some(&full));
    }
}
