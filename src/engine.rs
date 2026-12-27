use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunState {
    Idle,
    Running,
    Paused,
    Ringing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerEvent {
    None,
    AlarmTriggered,
    Looped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LapEntry {
    pub index: usize,
    pub split: Duration,
    pub total: Duration,
}

#[derive(Debug, Clone)]
pub struct TimerEngine {
    configured: Duration,
    remaining_base: Duration,
    started_at: Option<Instant>,
    state: RunState,
    overtime_started: Option<Instant>,
    label: String,
    auto_loop: bool,
}

impl TimerEngine {
    pub fn new(configured: Duration) -> Self {
        Self {
            configured,
            remaining_base: configured,
            started_at: None,
            state: RunState::Idle,
            overtime_started: None,
            label: String::new(),
            auto_loop: false,
        }
    }

    pub fn state(&self) -> RunState {
        self.state
    }

    pub fn set_label(&mut self, label: String) {
        self.label = label;
    }

    pub fn set_auto_loop(&mut self, auto_loop: bool) {
        self.auto_loop = auto_loop;
    }

    pub fn set_duration(&mut self, duration: Duration) {
        self.configured = duration;
        if matches!(self.state, RunState::Idle | RunState::Ringing) {
            self.remaining_base = duration;
            self.started_at = None;
            self.overtime_started = None;
            self.state = RunState::Idle;
        }
    }

    pub fn start_or_resume(&mut self) {
        self.start_or_resume_at(Instant::now());
    }

    pub fn start_or_resume_at(&mut self, now: Instant) {
        match self.state {
            RunState::Idle => {
                if self.configured.is_zero() {
                    return;
                }
                self.remaining_base = self.configured;
                self.started_at = Some(now);
                self.overtime_started = None;
                self.state = RunState::Running;
            }
            RunState::Paused => {
                if self.remaining_base.is_zero() {
                    return;
                }
                self.started_at = Some(now);
                self.state = RunState::Running;
            }
            RunState::Ringing => {
                if self.configured.is_zero() {
                    return;
                }
                self.remaining_base = self.configured;
                self.started_at = Some(now);
                self.overtime_started = None;
                self.state = RunState::Running;
            }
            RunState::Running => {}
        }
    }

    pub fn pause(&mut self) {
        self.pause_at(Instant::now());
    }

    pub fn pause_at(&mut self, now: Instant) {
        if self.state == RunState::Running {
            let rem = self.remaining_at(now);
            self.remaining_base = rem;
            self.started_at = None;
            self.state = RunState::Paused;
        }
    }

    pub fn toggle(&mut self) {
        match self.state {
            RunState::Running => self.pause(),
            RunState::Idle | RunState::Paused | RunState::Ringing => self.start_or_resume(),
        }
    }

    pub fn reset(&mut self) {
        self.remaining_base = self.configured;
        self.started_at = None;
        self.overtime_started = None;
        self.state = RunState::Idle;
    }

    pub fn add_time(&mut self, delta: Duration) {
        self.add_time_at(delta, Instant::now());
    }

    pub fn add_time_at(&mut self, delta: Duration, now: Instant) {
        match self.state {
            RunState::Idle => {
                self.configured = self.configured.saturating_add(delta);
                self.remaining_base = self.configured;
            }
            RunState::Paused => {
                self.remaining_base = self.remaining_base.saturating_add(delta);
                if self.remaining_base > self.configured {
                    self.configured = self.remaining_base;
                }
            }
            RunState::Running => {
                let rem = self.remaining_at(now).saturating_add(delta);
                self.remaining_base = rem;
                self.started_at = Some(now);
                if rem > self.configured {
                    self.configured = rem;
                }
            }
            RunState::Ringing => {
                self.remaining_base = delta;
                self.started_at = Some(now);
                self.overtime_started = None;
                self.state = RunState::Running;
            }
        }
    }

    pub fn dismiss_alarm(&mut self) {
        if self.state == RunState::Ringing {
            self.reset();
        }
    }

    pub fn remaining(&self) -> Duration {
        self.remaining_at(Instant::now())
    }

    pub fn remaining_at(&self, now: Instant) -> Duration {
        match self.state {
            RunState::Running => {
                let elapsed = self
                    .started_at
                    .map(|t| now.saturating_duration_since(t))
                    .unwrap_or(Duration::ZERO);
                self.remaining_base.saturating_sub(elapsed)
            }
            RunState::Ringing => Duration::ZERO,
            RunState::Idle | RunState::Paused => self.remaining_base,
        }
    }

    pub fn overtime(&self) -> Duration {
        self.overtime_at(Instant::now())
    }

    pub fn overtime_at(&self, now: Instant) -> Duration {
        match self.state {
            RunState::Ringing => self
                .overtime_started
                .map(|t| now.saturating_duration_since(t))
                .unwrap_or(Duration::ZERO),
            _ => Duration::ZERO,
        }
    }

    pub fn progress(&self) -> f64 {
        self.progress_at(Instant::now())
    }

    pub fn progress_at(&self, now: Instant) -> f64 {
        if self.configured.is_zero() {
            return 0.0;
        }
        let rem = self.remaining_at(now).as_secs_f64();
        let total = self.configured.as_secs_f64();
        (1.0 - rem / total).clamp(0.0, 1.0)
    }

    pub fn tick(&mut self) -> TimerEvent {
        self.tick_at(Instant::now())
    }

    pub fn tick_at(&mut self, now: Instant) -> TimerEvent {
        if self.state != RunState::Running {
            return TimerEvent::None;
        }
        let rem = self.remaining_at(now);
        if rem.is_zero() {
            if self.auto_loop && !self.configured.is_zero() {
                self.remaining_base = self.configured;
                self.started_at = Some(now);
                TimerEvent::Looped
            } else {
                self.remaining_base = Duration::ZERO;
                self.started_at = None;
                self.overtime_started = Some(now);
                self.state = RunState::Ringing;
                TimerEvent::AlarmTriggered
            }
        } else {
            TimerEvent::None
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct StopwatchEngine {
    accumulated: Duration,
    started_at: Option<Instant>,
    running: bool,
    laps: Vec<LapEntry>,
    last_lap_total: Duration,
}

impl StopwatchEngine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    pub fn laps(&self) -> &[LapEntry] {
        &self.laps
    }

    pub fn start_or_resume(&mut self) {
        self.start_or_resume_at(Instant::now());
    }

    pub fn start_or_resume_at(&mut self, now: Instant) {
        if !self.running {
            self.started_at = Some(now);
            self.running = true;
        }
    }

    pub fn pause(&mut self) {
        self.pause_at(Instant::now());
    }

    pub fn pause_at(&mut self, now: Instant) {
        if self.running {
            self.accumulated = self.elapsed_at(now);
            self.started_at = None;
            self.running = false;
        }
    }

    pub fn toggle(&mut self) {
        if self.running {
            self.pause();
        } else {
            self.start_or_resume();
        }
    }

    pub fn reset(&mut self) {
        self.accumulated = Duration::ZERO;
        self.started_at = None;
        self.running = false;
        self.laps.clear();
        self.last_lap_total = Duration::ZERO;
    }

    pub fn lap(&mut self) -> Option<LapEntry> {
        self.lap_at(Instant::now())
    }

    pub fn lap_at(&mut self, now: Instant) -> Option<LapEntry> {
        let total = self.elapsed_at(now);
        if total.is_zero() && !self.running {
            return None;
        }
        let split = total.saturating_sub(self.last_lap_total);
        self.last_lap_total = total;
        let entry = LapEntry {
            index: self.laps.len() + 1,
            split,
            total,
        };
        self.laps.push(entry);
        Some(entry)
    }

    pub fn elapsed(&self) -> Duration {
        self.elapsed_at(Instant::now())
    }

    pub fn elapsed_at(&self, now: Instant) -> Duration {
        if self.running {
            let delta = self
                .started_at
                .map(|t| now.saturating_duration_since(t))
                .unwrap_or(Duration::ZERO);
            self.accumulated.saturating_add(delta)
        } else {
            self.accumulated
        }
    }
}

pub fn format_duration(d: Duration, show_ms: bool, force_hours: bool) -> String {
    let total_secs = d.as_secs();
    let hours = total_secs / 3600;
    let minutes = (total_secs % 3600) / 60;
    let seconds = total_secs % 60;
    let tenths = d.subsec_millis() / 100;

    if hours > 0 || force_hours {
        if show_ms {
            format!("{hours:02}:{minutes:02}:{seconds:02}.{tenths}")
        } else {
            format!("{hours:02}:{minutes:02}:{seconds:02}")
        }
    } else if show_ms {
        format!("{minutes:02}:{seconds:02}.{tenths}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timer_countdown_pause_resume_and_ring() {
        let t0 = Instant::now();
        let mut timer = TimerEngine::new(Duration::from_secs(10));
        assert_eq!(timer.state(), RunState::Idle);
        assert_eq!(timer.remaining_at(t0), Duration::from_secs(10));
        assert!((timer.progress_at(t0) - 0.0).abs() < 1e-6);

        timer.start_or_resume_at(t0);
        assert_eq!(timer.state(), RunState::Running);

        let t1 = t0 + Duration::from_secs(4);
        assert_eq!(timer.remaining_at(t1), Duration::from_secs(6));
        assert!((timer.progress_at(t1) - 0.4).abs() < 1e-6);
        assert_eq!(timer.tick_at(t1), TimerEvent::None);

        timer.pause_at(t1);
        assert_eq!(timer.state(), RunState::Paused);

        // Time passes while paused; remaining should not change.
        let t2 = t1 + Duration::from_secs(30);
        assert_eq!(timer.remaining_at(t2), Duration::from_secs(6));

        timer.start_or_resume_at(t2);
        let t3 = t2 + Duration::from_secs(6);
        assert_eq!(timer.remaining_at(t3), Duration::ZERO);
        assert_eq!(timer.tick_at(t3), TimerEvent::AlarmTriggered);
        assert_eq!(timer.state(), RunState::Ringing);
        assert!((timer.progress_at(t3) - 1.0).abs() < 1e-6);

        // Overtime tracks elapsed since alarm fired.
        let t4 = t3 + Duration::from_secs(5);
        assert_eq!(timer.overtime_at(t4), Duration::from_secs(5));

        timer.dismiss_alarm();
        assert_eq!(timer.state(), RunState::Idle);
        assert_eq!(timer.remaining_at(t4), Duration::from_secs(10));
    }

    #[test]
    fn timer_auto_loop_restarts_without_stopping() {
        let t0 = Instant::now();
        let mut timer = TimerEngine::new(Duration::from_secs(5));
        timer.set_auto_loop(true);
        timer.start_or_resume_at(t0);

        let t1 = t0 + Duration::from_secs(5);
        assert_eq!(timer.tick_at(t1), TimerEvent::Looped);
        assert_eq!(timer.state(), RunState::Running);
        assert_eq!(timer.remaining_at(t1), Duration::from_secs(5));
    }

    #[test]
    fn timer_add_time_works_while_running_and_ringing() {
        let t0 = Instant::now();
        let mut timer = TimerEngine::new(Duration::from_secs(10));
        timer.start_or_resume_at(t0);
        let t1 = t0 + Duration::from_secs(3);
        timer.add_time_at(Duration::from_secs(60), t1);
        assert_eq!(timer.remaining_at(t1), Duration::from_secs(67));

        let t2 = t1 + Duration::from_secs(67);
        assert_eq!(timer.tick_at(t2), TimerEvent::AlarmTriggered);
        timer.add_time_at(Duration::from_secs(30), t2);
        assert_eq!(timer.state(), RunState::Running);
        assert_eq!(timer.remaining_at(t2), Duration::from_secs(30));
    }

    #[test]
    fn stopwatch_tracks_elapsed_and_laps() {
        let t0 = Instant::now();
        let mut sw = StopwatchEngine::new();
        assert!(!sw.is_running());
        assert_eq!(sw.lap_at(t0), None);

        sw.start_or_resume_at(t0);
        let t1 = t0 + Duration::from_millis(2500);
        let lap1 = sw.lap_at(t1).expect("lap 1");
        assert_eq!(lap1.index, 1);
        assert_eq!(lap1.split, Duration::from_millis(2500));
        assert_eq!(lap1.total, Duration::from_millis(2500));

        let t2 = t1 + Duration::from_millis(1200);
        sw.pause_at(t2);
        let t3 = t2 + Duration::from_secs(10);
        assert_eq!(sw.elapsed_at(t3), Duration::from_millis(3700));

        sw.start_or_resume_at(t3);
        let t4 = t3 + Duration::from_millis(300);
        let lap2 = sw.lap_at(t4).expect("lap 2");
        assert_eq!(lap2.index, 2);
        assert_eq!(lap2.split, Duration::from_millis(1500));
        assert_eq!(lap2.total, Duration::from_millis(4000));
        assert_eq!(sw.laps().len(), 2);

        sw.reset();
        assert!(!sw.is_running());
        assert_eq!(sw.elapsed_at(t4), Duration::ZERO);
        assert!(sw.laps().is_empty());
    }

    #[test]
    fn format_duration_cases() {
        assert_eq!(format_duration(Duration::from_secs(0), false, false), "00:00");
        assert_eq!(format_duration(Duration::from_secs(300), false, false), "05:00");
        assert_eq!(
            format_duration(Duration::from_millis(9400), true, false),
            "00:09.4"
        );
        assert_eq!(
            format_duration(Duration::from_secs(3600 + 23 * 60 + 45), false, false),
            "01:23:45"
        );
        assert_eq!(
            format_duration(Duration::from_millis(3_661_700), true, true),
            "01:01:01.7"
        );
        assert_eq!(format_duration(Duration::from_secs(75), false, true), "00:01:15");
    }
}
