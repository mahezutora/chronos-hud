mod alarm;
mod config;
mod control_window;
mod engine;
mod overlay;
mod style;

use alarm::{AlarmPlayer, send_notification};
use config::{AppConfig, Mode};
use control_window::{ControlCallbacks, ControlWindow};
use engine::{RunState, StopwatchEngine, TimerEngine, TimerEvent, format_duration};
use gtk4::gdk;
use gtk4::gio;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{Application, CssProvider};
use overlay::OverlayHud;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

const APP_ID: &str = "dev.khayyam.chronos-hud";
const TICK_MS: u64 = 50;

struct AppState {
    config: AppConfig,
    timer: TimerEngine,
    stopwatch: StopwatchEngine,
    alarm: AlarmPlayer,
    alarm_flash: bool,
    flash_ticks: u8,
}

impl AppState {
    fn new(config: AppConfig) -> Self {
        let mut timer = TimerEngine::new(config.timer_duration());
        timer.set_label(config.timer_label.clone());
        timer.set_auto_loop(config.timer_auto_loop);
        Self {
            config,
            timer,
            stopwatch: StopwatchEngine::new(),
            alarm: AlarmPlayer::new(),
            alarm_flash: false,
            flash_ticks: 0,
        }
    }
}

struct UiHandle {
    overlay: OverlayHud,
    control: ControlWindow,
    dynamic_css: CssProvider,
}

fn print_help() {
    println!(
        "Chronos HUD v{}\n\
Compact Wayland overlay timer & stopwatch HUD (stays above fullscreen games).\n\n\
USAGE:\n\
    chronos-hud [OPTIONS]\n\n\
OPTIONS:\n\
    --overlay-only    Start with only the overlay visible (hide control panel)\n\
    -h, --help        Show this help message\n\
    -V, --version     Show version information",
        env!("CARGO_PKG_VERSION")
    );
}

fn main() -> glib::ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let mut overlay_only = false;
    for arg in args.iter().skip(1) {
        match arg.as_str() {
            "-h" | "--help" => {
                print_help();
                return glib::ExitCode::SUCCESS;
            }
            "-V" | "--version" => {
                println!("chronos-hud {}", env!("CARGO_PKG_VERSION"));
                return glib::ExitCode::SUCCESS;
            }
            "--overlay-only" => {
                overlay_only = true;
            }
            _ => {}
        }
    }

    let app = Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::FLAGS_NONE)
        .build();

    let state = Rc::new(RefCell::new(AppState::new(AppConfig::load())));
    let ui_slot: Rc<RefCell<Option<UiHandle>>> = Rc::new(RefCell::new(None));

    {
        let state = Rc::clone(&state);
        let ui_slot = Rc::clone(&ui_slot);
        app.connect_activate(move |app| {
            // Subsequent launches simply bring the control window to front.
            if let Some(ref ui) = *ui_slot.borrow() {
                ui.control.present();
                return;
            }

            let initial_cfg = state.borrow().config.clone();

            // Register base + dynamic CSS providers once on the default display.
            let base_css = CssProvider::new();
            base_css.load_from_data(style::base_css());
            let dynamic_css = CssProvider::new();
            dynamic_css.load_from_data(&style::build_overlay_css(&initial_cfg));
            if let Some(display) = gdk::Display::default() {
                gtk4::style_context_add_provider_for_display(
                    &display,
                    &base_css,
                    gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
                );
                gtk4::style_context_add_provider_for_display(
                    &display,
                    &dynamic_css,
                    gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
                );
            }

            let overlay = OverlayHud::new(app, &initial_cfg);

            // Build callbacks shared by ControlWindow and OverlayHud.
            let cbs = build_callbacks(app, &state, &ui_slot);
            let control = ControlWindow::new(app, &initial_cfg, cbs.clone());

            {
                let on_toggle = Rc::clone(&cbs.on_toggle_active);
                overlay.connect_toggle(move || on_toggle());
            }
            {
                let state_sec = Rc::clone(&state);
                let on_reset = Rc::clone(&cbs.on_reset_active);
                let on_lap = Rc::clone(&cbs.on_stopwatch_lap);
                overlay.connect_secondary(move || {
                    let mode = state_sec.borrow().config.last_mode;
                    match mode {
                        Mode::Timer => on_reset(),
                        Mode::Stopwatch => on_lap(),
                    }
                });
            }
            {
                let ctrl = control.clone();
                overlay.connect_open_controls(move || ctrl.present());
            }
            {
                let on_stop = Rc::clone(&cbs.on_stop_alarm);
                overlay.connect_stop_alarm(move || on_stop());
            }

            overlay.apply_config(&initial_cfg, &dynamic_css);
            overlay.present_if_visible(&initial_cfg);

            if overlay_only && initial_cfg.overlay_visible {
                control.set_visible(false);
            } else {
                control.present();
            }

            *ui_slot.borrow_mut() = Some(UiHandle {
                overlay,
                control,
                dynamic_css,
            });

            refresh_views(&state, &ui_slot);

            // 50ms drift-free UI & alarm tick loop.
            let state_tick = Rc::clone(&state);
            let ui_tick = Rc::clone(&ui_slot);
            glib::timeout_add_local(Duration::from_millis(TICK_MS), move || {
                let (event, sound, vol, repeat, notify, label, is_ringing) = {
                    let mut st = state_tick.borrow_mut();
                    let ev = st.timer.tick();
                    let ringing = st.timer.state() == RunState::Ringing;
                    if ringing {
                        st.flash_ticks = st.flash_ticks.wrapping_add(1);
                        if st.flash_ticks >= 10 {
                            st.flash_ticks = 0;
                            st.alarm_flash = !st.alarm_flash;
                        }
                    } else {
                        st.flash_ticks = 0;
                        st.alarm_flash = false;
                    }
                    (
                        ev,
                        st.config.alarm_sound.clone(),
                        st.config.alarm_volume,
                        st.config.alarm_repeat,
                        st.config.alarm_desktop_notify,
                        st.config.timer_label.clone(),
                        ringing,
                    )
                };

                match event {
                    TimerEvent::AlarmTriggered => {
                        state_tick.borrow().alarm.play(&sound, vol, repeat);
                        if notify {
                            let body = if label.trim().is_empty() {
                                "Waktu timer telah habis!".to_string()
                            } else {
                                format!("Timer selesai: {}", label.trim())
                            };
                            send_notification("Chronos HUD — Alarm!", &body);
                        }
                    }
                    TimerEvent::Looped => {
                        // Single chime without continuous repeat when auto-looping.
                        state_tick.borrow().alarm.play(&sound, vol, false);
                        if notify {
                            let body = if label.trim().is_empty() {
                                "Siklus timer selesai, mulai ulang otomatis.".to_string()
                            } else {
                                format!("Siklus selesai: {} (ulang otomatis)", label.trim())
                            };
                            send_notification("Chronos HUD — Loop", &body);
                        }
                    }
                    TimerEvent::None => {
                        let _ = is_ringing;
                    }
                }

                refresh_views(&state_tick, &ui_tick);
                glib::ControlFlow::Continue
            });
        });
    }

    {
        let state = Rc::clone(&state);
        app.connect_shutdown(move |_| {
            let st = state.borrow();
            st.alarm.stop();
            st.config.save();
        });
    }

    // Pass empty argv to GTK so our custom CLI flags (--overlay-only) don't trigger GApplication errors.
    app.run_with_args(&args[..1])
}

fn build_callbacks(
    app: &Application,
    state: &Rc<RefCell<AppState>>,
    ui_slot: &Rc<RefCell<Option<UiHandle>>>,
) -> ControlCallbacks {
    let on_mode_change = {
        let state = Rc::clone(state);
        let ui_slot = Rc::clone(ui_slot);
        Rc::new(move |mode: Mode| {
            {
                let mut st = state.borrow_mut();
                st.config.last_mode = mode;
                st.config.save();
            }
            refresh_views(&state, &ui_slot);
        })
    };

    let on_timer_duration_change = {
        let state = Rc::clone(state);
        let ui_slot = Rc::clone(ui_slot);
        Rc::new(move |h: u32, m: u32, s: u32| {
            {
                let mut st = state.borrow_mut();
                st.config.timer_hours = h;
                st.config.timer_minutes = m;
                st.config.timer_seconds = s;
                st.config.sanitize();
                let dur = st.config.timer_duration();
                if st.timer.state() == RunState::Ringing {
                    st.alarm.stop();
                }
                st.timer.set_duration(dur);
                st.config.save();
            }
            refresh_views(&state, &ui_slot);
        })
    };

    let on_timer_preset = {
        let state = Rc::clone(state);
        let ui_slot = Rc::clone(ui_slot);
        Rc::new(move |h: u32, m: u32, s: u32| {
            {
                let mut st = state.borrow_mut();
                st.config.timer_hours = h;
                st.config.timer_minutes = m;
                st.config.timer_seconds = s;
                st.config.sanitize();
                let dur = st.config.timer_duration();
                st.alarm.stop();
                st.timer.reset();
                st.timer.set_duration(dur);
                st.config.save();
            }
            if let Some(ref ui) = *ui_slot.borrow() {
                ui.control.sync_timer_spinners(h, m, s);
            }
            refresh_views(&state, &ui_slot);
        })
    };

    let on_timer_label_change = {
        let state = Rc::clone(state);
        let ui_slot = Rc::clone(ui_slot);
        Rc::new(move |label: String| {
            {
                let mut st = state.borrow_mut();
                st.config.timer_label = label.clone();
                st.timer.set_label(label);
                st.config.save();
            }
            refresh_views(&state, &ui_slot);
        })
    };

    let on_timer_auto_loop = {
        let state = Rc::clone(state);
        Rc::new(move |enabled: bool| {
            let mut st = state.borrow_mut();
            st.config.timer_auto_loop = enabled;
            st.timer.set_auto_loop(enabled);
            st.config.save();
        })
    };

    let on_toggle_active = {
        let state = Rc::clone(state);
        let ui_slot = Rc::clone(ui_slot);
        Rc::new(move || {
            {
                let mut st = state.borrow_mut();
                match st.config.last_mode {
                    Mode::Timer => {
                        if st.timer.state() == RunState::Ringing {
                            st.alarm.stop();
                        }
                        st.timer.toggle();
                    }
                    Mode::Stopwatch => st.stopwatch.toggle(),
                }
            }
            refresh_views(&state, &ui_slot);
        })
    };

    let on_reset_active = {
        let state = Rc::clone(state);
        let ui_slot = Rc::clone(ui_slot);
        Rc::new(move || {
            {
                let mut st = state.borrow_mut();
                match st.config.last_mode {
                    Mode::Timer => {
                        st.alarm.stop();
                        let dur = st.config.timer_duration();
                        st.timer.reset();
                        st.timer.set_duration(dur);
                    }
                    Mode::Stopwatch => st.stopwatch.reset(),
                }
            }
            refresh_views(&state, &ui_slot);
        })
    };

    let on_add_time = {
        let state = Rc::clone(state);
        let ui_slot = Rc::clone(ui_slot);
        Rc::new(move |secs: u64| {
            {
                let mut st = state.borrow_mut();
                if st.timer.state() == RunState::Ringing {
                    st.alarm.stop();
                }
                st.timer.add_time(Duration::from_secs(secs));
            }
            refresh_views(&state, &ui_slot);
        })
    };

    let on_stopwatch_lap = {
        let state = Rc::clone(state);
        let ui_slot = Rc::clone(ui_slot);
        Rc::new(move || {
            {
                let mut st = state.borrow_mut();
                st.stopwatch.lap();
            }
            refresh_views(&state, &ui_slot);
        })
    };

    let on_stop_alarm = {
        let state = Rc::clone(state);
        let ui_slot = Rc::clone(ui_slot);
        Rc::new(move || {
            {
                let mut st = state.borrow_mut();
                st.alarm.stop();
                st.timer.dismiss_alarm();
                st.alarm_flash = false;
                st.flash_ticks = 0;
            }
            refresh_views(&state, &ui_slot);
        })
    };

    let on_config_updated = {
        let state = Rc::clone(state);
        let ui_slot = Rc::clone(ui_slot);
        Rc::new(move |updater: Box<dyn FnOnce(&mut AppConfig)>| {
            let cfg_snapshot = {
                let mut st = state.borrow_mut();
                updater(&mut st.config);
                st.config.sanitize();
                st.config.save();
                st.config.clone()
            };
            if let Some(ref ui) = *ui_slot.borrow() {
                ui.overlay.apply_config(&cfg_snapshot, &ui.dynamic_css);
            }
            refresh_views(&state, &ui_slot);
        })
    };

    let on_test_alarm = {
        let state = Rc::clone(state);
        Rc::new(move || {
            let st = state.borrow();
            st.alarm
                .play(&st.config.alarm_sound, st.config.alarm_volume, false);
        })
    };

    let on_quit = {
        let app = app.clone();
        let state = Rc::clone(state);
        Rc::new(move || {
            {
                let st = state.borrow();
                st.alarm.stop();
                st.config.save();
            }
            app.quit();
        })
    };

    let is_overlay_visible = {
        let state = Rc::clone(state);
        Rc::new(move || state.borrow().config.overlay_visible)
    };

    ControlCallbacks {
        on_mode_change,
        on_timer_duration_change,
        on_timer_preset,
        on_timer_label_change,
        on_timer_auto_loop,
        on_toggle_active,
        on_reset_active,
        on_add_time,
        on_stopwatch_lap,
        on_stop_alarm,
        on_config_updated,
        on_test_alarm,
        on_quit,
        is_overlay_visible,
    }
}

fn refresh_views(state: &Rc<RefCell<AppState>>, ui_slot: &Rc<RefCell<Option<UiHandle>>>) {
    let ui_ref = ui_slot.borrow();
    let Some(ref ui) = *ui_ref else {
        return;
    };

    let (
        mode,
        time_text,
        timer_label,
        is_running,
        run_state,
        progress,
        show_progress,
        show_quick,
        alarm_flash,
        laps,
    ) = {
        let st = state.borrow();
        let mode = st.config.last_mode;
        let show_ms = st.config.show_milliseconds;
        let run_state = st.timer.state();
        let (text, running, prog) = match mode {
            Mode::Timer => {
                let text = if run_state == RunState::Ringing {
                    let ot = st.timer.overtime();
                    if ot >= Duration::from_secs(1) {
                        format!("+{}", format_duration(ot, show_ms, false))
                    } else {
                        format_duration(Duration::ZERO, show_ms, false)
                    }
                } else {
                    format_duration(st.timer.remaining(), show_ms, false)
                };
                (text, run_state == RunState::Running, st.timer.progress())
            }
            Mode::Stopwatch => {
                let text = format_duration(st.stopwatch.elapsed(), show_ms, false);
                (text, st.stopwatch.is_running(), 0.0)
            }
        };
        (
            mode,
            text,
            st.config.timer_label.clone(),
            running,
            run_state,
            prog,
            st.config.show_progress_bar,
            st.config.show_quick_controls,
            st.alarm_flash,
            st.stopwatch.laps().to_vec(),
        )
    };

    ui.overlay.update_display(
        mode,
        &time_text,
        &timer_label,
        is_running,
        run_state,
        progress,
        show_progress,
        show_quick,
        alarm_flash,
    );
    ui.control
        .update_display(mode, &time_text, run_state, is_running, &laps);
}
