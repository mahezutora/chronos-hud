use crate::config::{AlarmSound, AnchorPosition, AppConfig, HudTheme, Mode, OverlayLayer};
use crate::engine::{LapEntry, RunState, format_duration};
use gtk4::gdk;
use gtk4::gio;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{
    Align, Application, ApplicationWindow, Box as GtkBox, Button, DropDown, Entry, FileDialog,
    FileFilter, Grid, HeaderBar, Label, ListBox, ListBoxRow, Orientation, PolicyType, Scale,
    ScrolledWindow, SelectionMode, SpinButton, Stack, StackSwitcher, StackTransitionType, Switch,
    ToggleButton,
};
use std::cell::Cell;
use std::rc::Rc;

pub type ConfigUpdater = Box<dyn FnOnce(&mut AppConfig)>;

#[derive(Clone)]
pub struct ControlCallbacks {
    pub on_mode_change: Rc<dyn Fn(Mode)>,
    pub on_timer_duration_change: Rc<dyn Fn(u32, u32, u32)>,
    pub on_timer_preset: Rc<dyn Fn(u32, u32, u32)>,
    pub on_timer_label_change: Rc<dyn Fn(String)>,
    pub on_timer_auto_loop: Rc<dyn Fn(bool)>,
    pub on_toggle_active: Rc<dyn Fn()>,
    pub on_reset_active: Rc<dyn Fn()>,
    pub on_add_time: Rc<dyn Fn(u64)>,
    pub on_stopwatch_lap: Rc<dyn Fn()>,
    pub on_stop_alarm: Rc<dyn Fn()>,
    pub on_config_updated: Rc<dyn Fn(ConfigUpdater)>,
    pub on_test_alarm: Rc<dyn Fn()>,
    pub on_quit: Rc<dyn Fn()>,
    pub is_overlay_visible: Rc<dyn Fn() -> bool>,
}

#[derive(Clone)]
pub struct ControlWindow {
    window: ApplicationWindow,
    syncing: Rc<Cell<bool>>,
    mode_timer_btn: ToggleButton,
    mode_sw_btn: ToggleButton,
    mode_stack: Stack,
    status_pill: Label,
    clock_label: Label,
    alarm_banner_btn: Button,
    timer_toggle_btn: Button,
    sw_toggle_btn: Button,
    hours_spin: SpinButton,
    mins_spin: SpinButton,
    secs_spin: SpinButton,
    lap_list: ListBox,
    last_lap_count: Rc<Cell<usize>>,
}

impl ControlWindow {
    pub fn new(app: &Application, cfg: &AppConfig, cbs: ControlCallbacks) -> Self {
        let window = ApplicationWindow::builder()
            .application(app)
            .title("Chronos HUD")
            .default_width(480)
            .default_height(640)
            .build();
        window.add_css_class("control-window");

        let syncing = Rc::new(Cell::new(false));
        let last_lap_count = Rc::new(Cell::new(0));

        // Main stack across 3 tabs.
        let main_stack = Stack::builder()
            .transition_type(StackTransitionType::Crossfade)
            .transition_duration(120)
            .build();

        let header = HeaderBar::new();
        let switcher = StackSwitcher::builder().stack(&main_stack).build();
        header.set_title_widget(Some(&switcher));

        let quit_btn = Button::with_label("Quit");
        quit_btn.set_tooltip_text(Some("Hentikan overlay dan keluar"));
        quit_btn.add_css_class("quit-btn");
        {
            let on_quit = Rc::clone(&cbs.on_quit);
            quit_btn.connect_clicked(move |_| on_quit());
        }
        header.pack_end(&quit_btn);
        window.set_titlebar(Some(&header));

        // ============================================================
        // TAB 1: Timer & Stopwatch
        // ============================================================
        let tab_clock = GtkBox::builder()
            .orientation(Orientation::Vertical)
            .spacing(12)
            .margin_top(14)
            .margin_bottom(14)
            .margin_start(14)
            .margin_end(14)
            .build();

        // Mode toggle + status pill card.
        let top_bar = GtkBox::builder()
            .orientation(Orientation::Horizontal)
            .spacing(10)
            .valign(Align::Center)
            .build();

        let mode_box = GtkBox::builder()
            .orientation(Orientation::Horizontal)
            .spacing(0)
            .build();
        mode_box.add_css_class("linked");

        let mode_timer_btn = ToggleButton::with_label("Timer");
        mode_timer_btn.set_active(cfg.last_mode == Mode::Timer);
        let mode_sw_btn = ToggleButton::with_label("Stopwatch");
        mode_sw_btn.set_group(Some(&mode_timer_btn));
        mode_sw_btn.set_active(cfg.last_mode == Mode::Stopwatch);
        mode_box.append(&mode_timer_btn);
        mode_box.append(&mode_sw_btn);

        let spacer = GtkBox::new(Orientation::Horizontal, 0);
        spacer.set_hexpand(true);

        let status_pill = Label::new(Some("IDLE"));
        status_pill.add_css_class("status-pill");

        top_bar.append(&mode_box);
        top_bar.append(&spacer);
        top_bar.append(&status_pill);
        tab_clock.append(&top_bar);

        // Big live preview clock card.
        let clock_card = GtkBox::builder()
            .orientation(Orientation::Vertical)
            .spacing(6)
            .build();
        clock_card.add_css_class("control-card");

        let clock_label = Label::new(Some("05:00"));
        clock_label.add_css_class("big-clock");
        clock_label.set_halign(Align::Center);

        let alarm_banner_btn = Button::with_label("🔕  Matikan Alarm");
        alarm_banner_btn.add_css_class("alarm-banner-btn");
        alarm_banner_btn.set_halign(Align::Center);
        alarm_banner_btn.set_visible(false);
        {
            let on_stop = Rc::clone(&cbs.on_stop_alarm);
            alarm_banner_btn.connect_clicked(move |_| on_stop());
        }

        clock_card.append(&clock_label);
        clock_card.append(&alarm_banner_btn);
        tab_clock.append(&clock_card);

        // Stack for Timer vs Stopwatch specific controls.
        let mode_stack = Stack::builder()
            .transition_type(StackTransitionType::Crossfade)
            .transition_duration(100)
            .build();

        // --- Timer panel ---
        let timer_panel = GtkBox::builder()
            .orientation(Orientation::Vertical)
            .spacing(12)
            .build();

        // Primary action buttons.
        let timer_actions = GtkBox::builder()
            .orientation(Orientation::Horizontal)
            .spacing(8)
            .homogeneous(true)
            .build();
        let timer_toggle_btn = Button::with_label("▶  Start");
        timer_toggle_btn.add_css_class("suggested-action");
        let timer_reset_btn = Button::with_label("↺  Reset");
        let timer_plus1_btn = Button::with_label("+1m");
        let timer_plus5_btn = Button::with_label("+5m");
        timer_actions.append(&timer_toggle_btn);
        timer_actions.append(&timer_reset_btn);
        timer_actions.append(&timer_plus1_btn);
        timer_actions.append(&timer_plus5_btn);
        timer_panel.append(&timer_actions);

        // Duration inputs card.
        let dur_card = GtkBox::builder()
            .orientation(Orientation::Vertical)
            .spacing(10)
            .build();
        dur_card.add_css_class("control-card");

        let dur_title = Label::new(Some("DURASI TIMER"));
        dur_title.add_css_class("section-title");
        dur_title.set_halign(Align::Start);
        dur_card.append(&dur_title);

        let hms_grid = Grid::builder()
            .column_spacing(10)
            .row_spacing(4)
            .column_homogeneous(true)
            .build();

        let h_lbl = Label::new(Some("Jam"));
        h_lbl.add_css_class("helper-text");
        let m_lbl = Label::new(Some("Menit"));
        m_lbl.add_css_class("helper-text");
        let s_lbl = Label::new(Some("Detik"));
        s_lbl.add_css_class("helper-text");

        let hours_spin = SpinButton::with_range(0.0, 23.0, 1.0);
        hours_spin.set_value(f64::from(cfg.timer_hours));
        let mins_spin = SpinButton::with_range(0.0, 59.0, 1.0);
        mins_spin.set_value(f64::from(cfg.timer_minutes));
        let secs_spin = SpinButton::with_range(0.0, 59.0, 1.0);
        secs_spin.set_value(f64::from(cfg.timer_seconds));

        hms_grid.attach(&h_lbl, 0, 0, 1, 1);
        hms_grid.attach(&m_lbl, 1, 0, 1, 1);
        hms_grid.attach(&s_lbl, 2, 0, 1, 1);
        hms_grid.attach(&hours_spin, 0, 1, 1, 1);
        hms_grid.attach(&mins_spin, 1, 1, 1, 1);
        hms_grid.attach(&secs_spin, 2, 1, 1, 1);
        dur_card.append(&hms_grid);

        // Quick presets (2 rows x 4 columns).
        let presets: [(&str, u32, u32, u32); 8] = [
            ("1m", 0, 1, 0),
            ("5m", 0, 5, 0),
            ("10m", 0, 10, 0),
            ("15m", 0, 15, 0),
            ("25m", 0, 25, 0),
            ("30m", 0, 30, 0),
            ("45m", 0, 45, 0),
            ("1h", 1, 0, 0),
        ];
        let preset_grid = Grid::builder()
            .column_spacing(6)
            .row_spacing(6)
            .column_homogeneous(true)
            .build();
        for (idx, (label, h, m, s)) in presets.iter().enumerate() {
            let btn = Button::with_label(label);
            btn.add_css_class("preset-btn");
            let on_preset = Rc::clone(&cbs.on_timer_preset);
            let h_val = *h;
            let m_val = *m;
            let s_val = *s;
            let hs = hours_spin.clone();
            let ms = mins_spin.clone();
            let ss = secs_spin.clone();
            let sync = Rc::clone(&syncing);
            btn.connect_clicked(move |_| {
                sync.set(true);
                hs.set_value(f64::from(h_val));
                ms.set_value(f64::from(m_val));
                ss.set_value(f64::from(s_val));
                sync.set(false);
                on_preset(h_val, m_val, s_val);
            });
            preset_grid.attach(&btn, (idx % 4) as i32, (idx / 4) as i32, 1, 1);
        }
        dur_card.append(&preset_grid);
        timer_panel.append(&dur_card);

        // Label + Auto-loop card.
        let opts_card = GtkBox::builder()
            .orientation(Orientation::Vertical)
            .spacing(10)
            .build();
        opts_card.add_css_class("control-card");

        let label_title = Label::new(Some("LABEL OPSIONAL"));
        label_title.add_css_class("section-title");
        label_title.set_halign(Align::Start);
        let label_entry = Entry::builder()
            .placeholder_text("Contoh: Boss Respawn, Pomodoro, Istirahat")
            .text(&cfg.timer_label)
            .build();
        opts_card.append(&label_title);
        opts_card.append(&label_entry);

        let loop_row = make_switch_row("Auto-loop (ulang otomatis saat selesai)", cfg.timer_auto_loop);
        opts_card.append(&loop_row.0);
        timer_panel.append(&opts_card);

        // Wire timer callbacks.
        {
            let on_toggle = Rc::clone(&cbs.on_toggle_active);
            timer_toggle_btn.connect_clicked(move |_| on_toggle());
        }
        {
            let on_reset = Rc::clone(&cbs.on_reset_active);
            timer_reset_btn.connect_clicked(move |_| on_reset());
        }
        {
            let on_add = Rc::clone(&cbs.on_add_time);
            timer_plus1_btn.connect_clicked(move |_| on_add(60));
        }
        {
            let on_add = Rc::clone(&cbs.on_add_time);
            timer_plus5_btn.connect_clicked(move |_| on_add(300));
        }
        {
            let hs = hours_spin.clone();
            let ms = mins_spin.clone();
            let ss = secs_spin.clone();
            let on_dur = Rc::clone(&cbs.on_timer_duration_change);
            let sync = Rc::clone(&syncing);
            let emit_dur = move || {
                if !sync.get() {
                    on_dur(
                        hs.value_as_int().clamp(0, 23) as u32,
                        ms.value_as_int().clamp(0, 59) as u32,
                        ss.value_as_int().clamp(0, 59) as u32,
                    );
                }
            };
            let e1 = emit_dur.clone();
            hours_spin.connect_value_changed(move |_| e1());
            let e2 = emit_dur.clone();
            mins_spin.connect_value_changed(move |_| e2());
            secs_spin.connect_value_changed(move |_| emit_dur());
        }
        {
            let on_lbl = Rc::clone(&cbs.on_timer_label_change);
            label_entry.connect_changed(move |e| on_lbl(e.text().to_string()));
        }
        {
            let on_loop = Rc::clone(&cbs.on_timer_auto_loop);
            loop_row.1.connect_state_set(move |_, state| {
                on_loop(state);
                glib::Propagation::Proceed
            });
        }

        // --- Stopwatch panel ---
        let sw_panel = GtkBox::builder()
            .orientation(Orientation::Vertical)
            .spacing(12)
            .build();

        let sw_actions = GtkBox::builder()
            .orientation(Orientation::Horizontal)
            .spacing(8)
            .homogeneous(true)
            .build();
        let sw_toggle_btn = Button::with_label("▶  Start");
        sw_toggle_btn.add_css_class("suggested-action");
        let sw_lap_btn = Button::with_label("⚑  Lap");
        let sw_reset_btn = Button::with_label("↺  Reset");
        sw_actions.append(&sw_toggle_btn);
        sw_actions.append(&sw_lap_btn);
        sw_actions.append(&sw_reset_btn);
        sw_panel.append(&sw_actions);

        let lap_card = GtkBox::builder()
            .orientation(Orientation::Vertical)
            .spacing(8)
            .vexpand(true)
            .build();
        lap_card.add_css_class("control-card");

        let lap_title = Label::new(Some("RIWAYAT LAP"));
        lap_title.add_css_class("section-title");
        lap_title.set_halign(Align::Start);
        lap_card.append(&lap_title);

        let lap_list = ListBox::builder()
            .selection_mode(SelectionMode::None)
            .build();
        lap_list.add_css_class("lap-list");

        let lap_scroll = ScrolledWindow::builder()
            .hscrollbar_policy(PolicyType::Never)
            .vscrollbar_policy(PolicyType::Automatic)
            .min_content_height(210)
            .vexpand(true)
            .child(&lap_list)
            .build();
        lap_card.append(&lap_scroll);
        sw_panel.append(&lap_card);

        {
            let on_toggle = Rc::clone(&cbs.on_toggle_active);
            sw_toggle_btn.connect_clicked(move |_| on_toggle());
        }
        {
            let on_lap = Rc::clone(&cbs.on_stopwatch_lap);
            sw_lap_btn.connect_clicked(move |_| on_lap());
        }
        {
            let on_reset = Rc::clone(&cbs.on_reset_active);
            sw_reset_btn.connect_clicked(move |_| on_reset());
        }

        mode_stack.add_named(&timer_panel, Some("timer"));
        mode_stack.add_named(&sw_panel, Some("stopwatch"));
        mode_stack.set_visible_child_name(match cfg.last_mode {
            Mode::Timer => "timer",
            Mode::Stopwatch => "stopwatch",
        });

        {
            let on_mode = Rc::clone(&cbs.on_mode_change);
            let ms = mode_stack.clone();
            mode_timer_btn.connect_toggled(move |btn| {
                if btn.is_active() {
                    ms.set_visible_child_name("timer");
                    on_mode(Mode::Timer);
                }
            });
        }
        {
            let on_mode = Rc::clone(&cbs.on_mode_change);
            let ms = mode_stack.clone();
            mode_sw_btn.connect_toggled(move |btn| {
                if btn.is_active() {
                    ms.set_visible_child_name("stopwatch");
                    on_mode(Mode::Stopwatch);
                }
            });
        }

        tab_clock.append(&mode_stack);

        // ============================================================
        // TAB 2: Overlay Settings
        // ============================================================
        let tab_overlay = build_overlay_tab(cfg, &cbs);

        // ============================================================
        // TAB 3: Alarm Settings
        // ============================================================
        let tab_alarm = build_alarm_tab(&window, cfg, &cbs);

        main_stack.add_titled(&tab_clock, Some("clock"), "Timer");
        main_stack.add_titled(&tab_overlay, Some("overlay"), "Overlay");
        main_stack.add_titled(&tab_alarm, Some("alarm"), "Alarm");

        window.set_child(Some(&main_stack));

        // Keep overlay running over games if user closes the control window.
        let is_vis = Rc::clone(&cbs.is_overlay_visible);
        window.connect_close_request(move |win| {
            if is_vis() {
                win.set_visible(false);
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });

        Self {
            window,
            syncing,
            mode_timer_btn,
            mode_sw_btn,
            mode_stack,
            status_pill,
            clock_label,
            alarm_banner_btn,
            timer_toggle_btn,
            sw_toggle_btn,
            hours_spin,
            mins_spin,
            secs_spin,
            lap_list,
            last_lap_count,
        }
    }

    pub fn present(&self) {
        self.window.present();
    }

    pub fn set_visible(&self, visible: bool) {
        self.window.set_visible(visible);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_display(
        &self,
        mode: Mode,
        time_text: &str,
        run_state: RunState,
        is_running: bool,
        laps: &[LapEntry],
    ) {
        if self.clock_label.text().as_str() != time_text {
            self.clock_label.set_text(time_text);
        }

        let target_page = match mode {
            Mode::Timer => "timer",
            Mode::Stopwatch => "stopwatch",
        };
        if self.mode_stack.visible_child_name().as_deref() != Some(target_page) {
            self.mode_stack.set_visible_child_name(target_page);
            self.mode_timer_btn.set_active(mode == Mode::Timer);
            self.mode_sw_btn.set_active(mode == Mode::Stopwatch);
        }

        let ringing = run_state == RunState::Ringing;
        self.alarm_banner_btn.set_visible(ringing);
        if ringing {
            if !self.clock_label.has_css_class("clock-ringing") {
                self.clock_label.add_css_class("clock-ringing");
            }
        } else {
            self.clock_label.remove_css_class("clock-ringing");
        }

        let (pill_text, pill_class) = match (mode, run_state, is_running) {
            (_, RunState::Ringing, _) => ("ALARM!", Some("status-alarm")),
            (Mode::Timer, RunState::Running, _) | (Mode::Stopwatch, _, true) => ("RUNNING", None),
            (Mode::Timer, RunState::Paused, _) => ("PAUSED", Some("status-warn")),
            _ => ("IDLE", Some("status-warn")),
        };
        if self.status_pill.text().as_str() != pill_text {
            self.status_pill.set_text(pill_text);
        }
        self.status_pill.remove_css_class("status-warn");
        self.status_pill.remove_css_class("status-alarm");
        if let Some(cls) = pill_class {
            self.status_pill.add_css_class(cls);
        }

        let btn_text = if is_running {
            "⏸  Pause"
        } else if matches!(mode, Mode::Timer) && run_state == RunState::Paused {
            "▶  Resume"
        } else {
            "▶  Start"
        };
        if self.timer_toggle_btn.label().as_deref() != Some(btn_text) {
            self.timer_toggle_btn.set_label(btn_text);
        }
        if self.sw_toggle_btn.label().as_deref() != Some(btn_text) {
            self.sw_toggle_btn.set_label(btn_text);
        }

        // Update lap list only when count changes (append newest at top).
        if laps.len() != self.last_lap_count.get() {
            while let Some(child) = self.lap_list.first_child() {
                self.lap_list.remove(&child);
            }
            for entry in laps.iter().rev() {
                let row = ListBoxRow::new();
                row.set_activatable(false);
                row.set_selectable(false);
                let hbox = GtkBox::builder()
                    .orientation(Orientation::Horizontal)
                    .spacing(12)
                    .build();
                hbox.add_css_class("lap-row");

                let idx_lbl = Label::new(Some(&format!("#{:02}", entry.index)));
                idx_lbl.set_halign(Align::Start);
                let split_lbl = Label::new(Some(&format!(
                    "+{}",
                    format_duration(entry.split, true, false)
                )));
                split_lbl.set_hexpand(true);
                split_lbl.set_halign(Align::Center);
                let total_lbl = Label::new(Some(&format_duration(entry.total, true, false)));
                total_lbl.set_halign(Align::End);

                hbox.append(&idx_lbl);
                hbox.append(&split_lbl);
                hbox.append(&total_lbl);
                row.set_child(Some(&hbox));
                self.lap_list.append(&row);
            }
            self.last_lap_count.set(laps.len());
        }
    }

    pub fn sync_timer_spinners(&self, hours: u32, mins: u32, secs: u32) {
        self.syncing.set(true);
        self.hours_spin.set_value(f64::from(hours));
        self.mins_spin.set_value(f64::from(mins));
        self.secs_spin.set_value(f64::from(secs));
        self.syncing.set(false);
    }
}

fn build_overlay_tab(cfg: &AppConfig, cbs: &ControlCallbacks) -> ScrolledWindow {
    let content = GtkBox::builder()
        .orientation(Orientation::Vertical)
        .spacing(12)
        .margin_top(14)
        .margin_bottom(14)
        .margin_start(14)
        .margin_end(14)
        .build();

    // Visibility & Layer card.
    let vis_card = GtkBox::builder()
        .orientation(Orientation::Vertical)
        .spacing(10)
        .build();
    vis_card.add_css_class("control-card");

    let vis_title = Label::new(Some("TAMPILAN & LAYER WAYLAND"));
    vis_title.add_css_class("section-title");
    vis_title.set_halign(Align::Start);
    vis_card.append(&vis_title);

    let show_row = make_switch_row("Tampilkan Overlay HUD", cfg.overlay_visible);
    vis_card.append(&show_row.0);
    {
        let on_upd = Rc::clone(&cbs.on_config_updated);
        show_row.1.connect_state_set(move |_, state| {
            on_upd(Box::new(move |c| c.overlay_visible = state));
            glib::Propagation::Proceed
        });
    }

    let layer_row = GtkBox::builder()
        .orientation(Orientation::Horizontal)
        .spacing(10)
        .valign(Align::Center)
        .build();
    let layer_lbl = Label::builder()
        .label("Layer Mode")
        .hexpand(true)
        .halign(Align::Start)
        .build();
    let layer_dd = DropDown::from_strings(&[
        OverlayLayer::Overlay.label(),
        OverlayLayer::Top.label(),
    ]);
    layer_dd.set_selected(match cfg.overlay_layer {
        OverlayLayer::Overlay => 0,
        OverlayLayer::Top => 1,
    });
    layer_row.append(&layer_lbl);
    layer_row.append(&layer_dd);
    vis_card.append(&layer_row);
    {
        let on_upd = Rc::clone(&cbs.on_config_updated);
        layer_dd.connect_selected_notify(move |dd| {
            let layer = if dd.selected() == 0 {
                OverlayLayer::Overlay
            } else {
                OverlayLayer::Top
            };
            on_upd(Box::new(move |c| c.overlay_layer = layer));
        });
    }

    let ct_row = make_switch_row("Click-Through (Gaming Lock)", cfg.click_through);
    vis_card.append(&ct_row.0);
    let ct_hint = Label::builder()
        .label("Saat aktif, klik mouse tembus langsung ke game di belakang overlay. Untuk membuka panel ini lagi, jalankan ulang Chronos HUD dari launcher atau terminal.")
        .wrap(true)
        .halign(Align::Start)
        .xalign(0.0)
        .build();
    ct_hint.add_css_class("helper-text");
    vis_card.append(&ct_hint);
    {
        let on_upd = Rc::clone(&cbs.on_config_updated);
        ct_row.1.connect_state_set(move |_, state| {
            on_upd(Box::new(move |c| c.click_through = state));
            glib::Propagation::Proceed
        });
    }
    content.append(&vis_card);

    // Position & Monitor card.
    let pos_card = GtkBox::builder()
        .orientation(Orientation::Vertical)
        .spacing(10)
        .build();
    pos_card.add_css_class("control-card");

    let pos_title = Label::new(Some("POSISI & MONITOR"));
    pos_title.add_css_class("section-title");
    pos_title.set_halign(Align::Start);
    pos_card.append(&pos_title);

    let anchor_grid = Grid::builder()
        .column_spacing(6)
        .row_spacing(6)
        .column_homogeneous(true)
        .build();
    let mut first_btn: Option<ToggleButton> = None;
    for (idx, pos) in AnchorPosition::ALL.iter().enumerate() {
        let btn = ToggleButton::with_label(pos.label());
        btn.add_css_class("anchor-btn");
        if let Some(ref first) = first_btn {
            btn.set_group(Some(first));
        } else {
            first_btn = Some(btn.clone());
        }
        btn.set_active(cfg.anchor == *pos);
        let target = *pos;
        let on_upd = Rc::clone(&cbs.on_config_updated);
        btn.connect_toggled(move |b| {
            if b.is_active() {
                on_upd(Box::new(move |c| c.anchor = target));
            }
        });
        anchor_grid.attach(&btn, (idx % 3) as i32, (idx / 3) as i32, 1, 1);
    }
    pos_card.append(&anchor_grid);

    let mx_row = make_scale_row(
        "Margin X",
        0.0,
        400.0,
        2.0,
        f64::from(cfg.margin_x),
        |v| format!("{} px", v.round() as i32),
    );
    pos_card.append(&mx_row.0);
    {
        let on_upd = Rc::clone(&cbs.on_config_updated);
        let val_lbl = mx_row.2.clone();
        mx_row.1.connect_value_changed(move |s| {
            let v = s.value().round() as i32;
            val_lbl.set_text(&format!("{v} px"));
            on_upd(Box::new(move |c| c.margin_x = v));
        });
    }

    let my_row = make_scale_row(
        "Margin Y",
        0.0,
        400.0,
        2.0,
        f64::from(cfg.margin_y),
        |v| format!("{} px", v.round() as i32),
    );
    pos_card.append(&my_row.0);
    {
        let on_upd = Rc::clone(&cbs.on_config_updated);
        let val_lbl = my_row.2.clone();
        my_row.1.connect_value_changed(move |s| {
            let v = s.value().round() as i32;
            val_lbl.set_text(&format!("{v} px"));
            on_upd(Box::new(move |c| c.margin_y = v));
        });
    }

    // Monitor dropdown.
    let mut mon_connectors: Vec<Option<String>> = vec![None];
    let mut mon_labels: Vec<String> = vec!["Auto (Default)".to_string()];
    if let Some(display) = gdk::Display::default() {
        let monitors = display.monitors();
        for i in 0..monitors.n_items() {
            if let Some(obj) = monitors.item(i)
                && let Ok(mon) = obj.downcast::<gdk::Monitor>()
            {
                let conn = mon.connector().map(|s| s.to_string()).unwrap_or_default();
                if !conn.is_empty() {
                    let model = mon
                        .model()
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| "Monitor".to_string());
                    mon_labels.push(format!("{conn} — {model}"));
                    mon_connectors.push(Some(conn));
                }
            }
        }
    }
    let mon_str_refs: Vec<&str> = mon_labels.iter().map(String::as_str).collect();
    let mon_dd = DropDown::from_strings(&mon_str_refs);
    let selected_mon = mon_connectors
        .iter()
        .position(|c| c.as_deref() == cfg.monitor_connector.as_deref())
        .unwrap_or(0);
    mon_dd.set_selected(selected_mon as u32);
    let mon_row = GtkBox::builder()
        .orientation(Orientation::Horizontal)
        .spacing(10)
        .valign(Align::Center)
        .build();
    let mon_lbl = Label::builder()
        .label("Monitor")
        .hexpand(true)
        .halign(Align::Start)
        .build();
    mon_row.append(&mon_lbl);
    mon_row.append(&mon_dd);
    pos_card.append(&mon_row);
    {
        let on_upd = Rc::clone(&cbs.on_config_updated);
        let conns = Rc::new(mon_connectors);
        mon_dd.connect_selected_notify(move |dd| {
            let conn = conns.get(dd.selected() as usize).cloned().flatten();
            on_upd(Box::new(move |c| c.monitor_connector = conn));
        });
    }

    content.append(&pos_card);

    // Appearance card.
    let app_card = GtkBox::builder()
        .orientation(Orientation::Vertical)
        .spacing(10)
        .build();
    app_card.add_css_class("control-card");

    let app_title = Label::new(Some("TAMPILAN HUD"));
    app_title.add_css_class("section-title");
    app_title.set_halign(Align::Start);
    app_card.append(&app_title);

    let font_row = make_scale_row(
        "Ukuran Font",
        16.0,
        160.0,
        1.0,
        f64::from(cfg.font_size),
        |v| format!("{} px", v.round() as i32),
    );
    app_card.append(&font_row.0);
    {
        let on_upd = Rc::clone(&cbs.on_config_updated);
        let val_lbl = font_row.2.clone();
        font_row.1.connect_value_changed(move |s| {
            let v = s.value().round() as i32;
            val_lbl.set_text(&format!("{v} px"));
            on_upd(Box::new(move |c| c.font_size = v));
        });
    }

    let op_row = make_scale_row("Opasitas", 25.0, 100.0, 1.0, cfg.opacity * 100.0, |v| {
        format!("{}%", v.round() as i32)
    });
    app_card.append(&op_row.0);
    {
        let on_upd = Rc::clone(&cbs.on_config_updated);
        let val_lbl = op_row.2.clone();
        op_row.1.connect_value_changed(move |s| {
            let pct = s.value().round() as i32;
            val_lbl.set_text(&format!("{pct}%"));
            on_upd(Box::new(move |c| c.opacity = f64::from(pct) / 100.0));
        });
    }

    let theme_labels: Vec<&str> = HudTheme::ALL.iter().map(|t| t.label()).collect();
    let theme_dd = DropDown::from_strings(&theme_labels);
    theme_dd.set_selected(cfg.theme.to_index());
    let theme_row = GtkBox::builder()
        .orientation(Orientation::Horizontal)
        .spacing(10)
        .valign(Align::Center)
        .build();
    let theme_lbl = Label::builder()
        .label("Tema")
        .hexpand(true)
        .halign(Align::Start)
        .build();
    theme_row.append(&theme_lbl);
    theme_row.append(&theme_dd);
    app_card.append(&theme_row);
    {
        let on_upd = Rc::clone(&cbs.on_config_updated);
        theme_dd.connect_selected_notify(move |dd| {
            let theme = HudTheme::from_index(dd.selected());
            on_upd(Box::new(move |c| c.theme = theme));
        });
    }

    let ms_row = make_switch_row("Tampilkan Milidetik (0.1 dtk)", cfg.show_milliseconds);
    app_card.append(&ms_row.0);
    {
        let on_upd = Rc::clone(&cbs.on_config_updated);
        ms_row.1.connect_state_set(move |_, state| {
            on_upd(Box::new(move |c| c.show_milliseconds = state));
            glib::Propagation::Proceed
        });
    }

    let prog_row = make_switch_row("Tampilkan Progress Bar Timer", cfg.show_progress_bar);
    app_card.append(&prog_row.0);
    {
        let on_upd = Rc::clone(&cbs.on_config_updated);
        prog_row.1.connect_state_set(move |_, state| {
            on_upd(Box::new(move |c| c.show_progress_bar = state));
            glib::Propagation::Proceed
        });
    }

    let qb_row = make_switch_row("Tampilkan Tombol Cepat di Overlay", cfg.show_quick_controls);
    app_card.append(&qb_row.0);
    {
        let on_upd = Rc::clone(&cbs.on_config_updated);
        qb_row.1.connect_state_set(move |_, state| {
            on_upd(Box::new(move |c| c.show_quick_controls = state));
            glib::Propagation::Proceed
        });
    }

    content.append(&app_card);

    ScrolledWindow::builder()
        .hscrollbar_policy(PolicyType::Never)
        .vscrollbar_policy(PolicyType::Automatic)
        .child(&content)
        .build()
}

fn build_alarm_tab(
    parent: &ApplicationWindow,
    cfg: &AppConfig,
    cbs: &ControlCallbacks,
) -> ScrolledWindow {
    let content = GtkBox::builder()
        .orientation(Orientation::Vertical)
        .spacing(12)
        .margin_top(14)
        .margin_bottom(14)
        .margin_start(14)
        .margin_end(14)
        .build();

    let sound_card = GtkBox::builder()
        .orientation(Orientation::Vertical)
        .spacing(10)
        .build();
    sound_card.add_css_class("control-card");

    let title = Label::new(Some("SUARA & NOTIFIKASI ALARM"));
    title.add_css_class("section-title");
    title.set_halign(Align::Start);
    sound_card.append(&title);

    let sound_dd = DropDown::from_strings(&AlarmSound::LABELS);
    sound_dd.set_selected(cfg.alarm_sound.to_index());
    let sound_row = GtkBox::builder()
        .orientation(Orientation::Horizontal)
        .spacing(10)
        .valign(Align::Center)
        .build();
    let sound_lbl = Label::builder()
        .label("Suara Alarm")
        .hexpand(true)
        .halign(Align::Start)
        .build();
    sound_row.append(&sound_lbl);
    sound_row.append(&sound_dd);
    sound_card.append(&sound_row);

    let custom_path_state = Rc::new(std::cell::RefCell::new(
        cfg.alarm_sound
            .custom_path()
            .unwrap_or_default()
            .to_string(),
    ));

    let custom_row = GtkBox::builder()
        .orientation(Orientation::Horizontal)
        .spacing(8)
        .valign(Align::Center)
        .build();
    let custom_lbl = Label::builder()
        .label(
            cfg.alarm_sound
                .custom_path()
                .unwrap_or("Belum ada file custom"),
        )
        .hexpand(true)
        .halign(Align::Start)
        .ellipsize(gtk4::pango::EllipsizeMode::Start)
        .build();
    custom_lbl.add_css_class("helper-text");
    let browse_btn = Button::with_label("Browse...");
    custom_row.append(&custom_lbl);
    custom_row.append(&browse_btn);
    sound_card.append(&custom_row);

    {
        let on_upd = Rc::clone(&cbs.on_config_updated);
        let cp = Rc::clone(&custom_path_state);
        sound_dd.connect_selected_notify(move |dd| {
            let path = cp.borrow().clone();
            let sound = AlarmSound::from_index(dd.selected(), &path);
            on_upd(Box::new(move |c| c.alarm_sound = sound));
        });
    }

    {
        let parent_clone = parent.clone();
        let on_upd = Rc::clone(&cbs.on_config_updated);
        let cp = Rc::clone(&custom_path_state);
        let cl = custom_lbl.clone();
        let dd = sound_dd.clone();
        browse_btn.connect_clicked(move |_| {
            let filter = FileFilter::new();
            filter.set_name(Some("Audio Files (WAV, OGG, OGA, MP3, FLAC)"));
            filter.add_mime_type("audio/*");
            filter.add_pattern("*.wav");
            filter.add_pattern("*.ogg");
            filter.add_pattern("*.oga");
            filter.add_pattern("*.mp3");
            filter.add_pattern("*.flac");

            let filters = gio::ListStore::new::<FileFilter>();
            filters.append(&filter);

            let dialog = FileDialog::builder()
                .title("Pilih File Suara Alarm")
                .filters(&filters)
                .build();

            let on_upd_inner = Rc::clone(&on_upd);
            let cp_inner = Rc::clone(&cp);
            let cl_inner = cl.clone();
            let dd_inner = dd.clone();
            dialog.open(Some(&parent_clone), gio::Cancellable::NONE, move |res| {
                if let Ok(file) = res
                    && let Some(path) = file.path()
                {
                    let p_str = path.to_string_lossy().to_string();
                    *cp_inner.borrow_mut() = p_str.clone();
                    cl_inner.set_text(&p_str);
                    dd_inner.set_selected(6);
                    on_upd_inner(Box::new(move |c| {
                        c.alarm_sound = AlarmSound::Custom(p_str);
                    }));
                }
            });
        });
    }

    let vol_row = make_scale_row(
        "Volume",
        0.0,
        100.0,
        1.0,
        cfg.alarm_volume * 100.0,
        |v| format!("{}%", v.round() as i32),
    );
    sound_card.append(&vol_row.0);
    {
        let on_upd = Rc::clone(&cbs.on_config_updated);
        let val_lbl = vol_row.2.clone();
        vol_row.1.connect_value_changed(move |s| {
            let pct = s.value().round() as i32;
            val_lbl.set_text(&format!("{pct}%"));
            on_upd(Box::new(move |c| c.alarm_volume = f64::from(pct) / 100.0));
        });
    }

    let rep_row = make_switch_row("Ulangi Alarm Sampai Dimatikan", cfg.alarm_repeat);
    sound_card.append(&rep_row.0);
    {
        let on_upd = Rc::clone(&cbs.on_config_updated);
        rep_row.1.connect_state_set(move |_, state| {
            on_upd(Box::new(move |c| c.alarm_repeat = state));
            glib::Propagation::Proceed
        });
    }

    let notif_row = make_switch_row("Kirim Notifikasi Desktop", cfg.alarm_desktop_notify);
    sound_card.append(&notif_row.0);
    {
        let on_upd = Rc::clone(&cbs.on_config_updated);
        notif_row.1.connect_state_set(move |_, state| {
            on_upd(Box::new(move |c| c.alarm_desktop_notify = state));
            glib::Propagation::Proceed
        });
    }

    content.append(&sound_card);

    // Test & stop controls.
    let action_card = GtkBox::builder()
        .orientation(Orientation::Horizontal)
        .spacing(10)
        .homogeneous(true)
        .build();
    action_card.add_css_class("control-card");

    let test_btn = Button::with_label("🔊  Test Sound");
    test_btn.add_css_class("suggested-action");
    let stop_btn = Button::with_label("🔕  Stop Alarm");

    {
        let on_test = Rc::clone(&cbs.on_test_alarm);
        test_btn.connect_clicked(move |_| on_test());
    }
    {
        let on_stop = Rc::clone(&cbs.on_stop_alarm);
        stop_btn.connect_clicked(move |_| on_stop());
    }

    action_card.append(&test_btn);
    action_card.append(&stop_btn);
    content.append(&action_card);

    let tip_lbl = Label::builder()
        .label("Audio diputar lewat PipeWire (pw-play) dengan fallback ke PulseAudio (paplay). Suara built-in dihasilkan otomatis di ~/.cache/chronos-hud/.")
        .wrap(true)
        .halign(Align::Start)
        .xalign(0.0)
        .build();
    tip_lbl.add_css_class("helper-text");
    content.append(&tip_lbl);

    ScrolledWindow::builder()
        .hscrollbar_policy(PolicyType::Never)
        .vscrollbar_policy(PolicyType::Automatic)
        .child(&content)
        .build()
}

fn make_switch_row(label: &str, active: bool) -> (GtkBox, Switch) {
    let row = GtkBox::builder()
        .orientation(Orientation::Horizontal)
        .spacing(10)
        .valign(Align::Center)
        .build();
    let lbl = Label::builder()
        .label(label)
        .hexpand(true)
        .halign(Align::Start)
        .build();
    let sw = Switch::builder()
        .active(active)
        .valign(Align::Center)
        .build();
    row.append(&lbl);
    row.append(&sw);
    (row, sw)
}

fn make_scale_row<F: Fn(f64) -> String>(
    label: &str,
    min: f64,
    max: f64,
    step: f64,
    initial: f64,
    fmt: F,
) -> (GtkBox, Scale, Label) {
    let outer = GtkBox::builder()
        .orientation(Orientation::Vertical)
        .spacing(2)
        .build();
    let header = GtkBox::builder()
        .orientation(Orientation::Horizontal)
        .spacing(8)
        .build();
    let lbl = Label::builder()
        .label(label)
        .hexpand(true)
        .halign(Align::Start)
        .build();
    let val_lbl = Label::new(Some(&fmt(initial)));
    val_lbl.add_css_class("helper-text");
    header.append(&lbl);
    header.append(&val_lbl);

    let scale = Scale::with_range(Orientation::Horizontal, min, max, step);
    scale.set_draw_value(false);
    scale.set_hexpand(true);
    scale.set_value(initial);

    outer.append(&header);
    outer.append(&scale);
    (outer, scale, val_lbl)
}
