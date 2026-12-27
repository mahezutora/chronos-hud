use crate::config::AlarmSound;
use std::f64::consts::PI;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

const SAMPLE_RATE: u32 = 44_100;
const MAX_REPEAT_LOOPS: usize = 30;

const SYSTEM_OCEAN_ALARM: &str = "/usr/share/sounds/ocean/stereo/alarm-clock-elapsed.oga";
const SYSTEM_FREEDESKTOP_ALARM: &str = "/usr/share/sounds/freedesktop/stereo/alarm-clock-elapsed.oga";
const SYSTEM_BELL: &str = "/usr/share/sounds/ocean/stereo/bell.oga";

#[derive(Clone, Default)]
pub struct AlarmPlayer {
    active: Arc<AtomicBool>,
    generation: Arc<AtomicU64>,
    child: Arc<Mutex<Option<Child>>>,
}

impl AlarmPlayer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn play(&self, sound: &AlarmSound, volume: f64, repeat: bool) {
        self.stop();

        let path = resolve_sound_path(sound);
        let Some(audio_path) = path else {
            eprintln!("chronos-hud: no alarm sound file available");
            return;
        };

        let clamped_vol = volume.clamp(0.0, 1.0);
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        self.active.store(true, Ordering::SeqCst);

        let active = Arc::clone(&self.active);
        let gen_ref = Arc::clone(&self.generation);
        let child_slot = Arc::clone(&self.child);

        thread::spawn(move || {
            let max_loops = if repeat { MAX_REPEAT_LOOPS } else { 1 };
            for i in 0..max_loops {
                if !active.load(Ordering::SeqCst) || gen_ref.load(Ordering::SeqCst) != generation {
                    break;
                }

                let spawned = spawn_audio_player(&audio_path, clamped_vol);
                let Some(mut child) = spawned else {
                    eprintln!("chronos-hud: failed to spawn pw-play or paplay");
                    break;
                };

                {
                    let mut guard = child_slot.lock().unwrap_or_else(|e| e.into_inner());
                    if !active.load(Ordering::SeqCst) || gen_ref.load(Ordering::SeqCst) != generation
                    {
                        let _ = child.kill();
                        let _ = child.wait();
                        break;
                    }
                    *guard = Some(child);
                }

                // Poll lightly so stop() can kill the child without holding the mutex across wait.
                loop {
                    if !active.load(Ordering::SeqCst) || gen_ref.load(Ordering::SeqCst) != generation
                    {
                        kill_child_slot(&child_slot);
                        return;
                    }
                    let finished = {
                        let mut guard = child_slot.lock().unwrap_or_else(|e| e.into_inner());
                        match guard.as_mut() {
                            Some(c) => matches!(c.try_wait(), Ok(Some(_)) | Err(_)),
                            None => true,
                        }
                    };
                    if finished {
                        let mut guard = child_slot.lock().unwrap_or_else(|e| e.into_inner());
                        *guard = None;
                        break;
                    }
                    thread::sleep(Duration::from_millis(50));
                }

                if i + 1 < max_loops {
                    // ~700ms pause between repeats, interruptible every 50ms.
                    for _ in 0..14 {
                        if !active.load(Ordering::SeqCst)
                            || gen_ref.load(Ordering::SeqCst) != generation
                        {
                            return;
                        }
                        thread::sleep(Duration::from_millis(50));
                    }
                }
            }

            if gen_ref.load(Ordering::SeqCst) == generation {
                active.store(false, Ordering::SeqCst);
            }
        });
    }

    pub fn stop(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        self.active.store(false, Ordering::SeqCst);
        kill_child_slot(&self.child);
    }
}

fn kill_child_slot(slot: &Arc<Mutex<Option<Child>>>) {
    let mut guard = slot.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(mut child) = guard.take() {
        let _ = child.kill();
        let _ = child.wait();
    }
}

fn spawn_audio_player(path: &Path, volume: f64) -> Option<Child> {
    let vol_str = format!("{volume:.2}");
    if let Ok(child) = Command::new("pw-play")
        .args(["--media-role", "Alarm", "--volume", &vol_str])
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        return Some(child);
    }

    let pa_vol = ((volume * 65536.0).round() as u32).clamp(0, 65536);
    Command::new("paplay")
        .arg(format!("--volume={pa_vol}"))
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()
}

pub fn send_notification(title: &str, body: &str) {
    let _ = Command::new("notify-send")
        .args(["-a", "Chronos HUD", "-u", "critical", title, body])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

pub fn cache_dir() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_CACHE_HOME")
        && !xdg.is_empty()
    {
        return PathBuf::from(xdg).join("chronos-hud");
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join(".cache").join("chronos-hud")
}

fn resolve_sound_path(sound: &AlarmSound) -> Option<PathBuf> {
    match sound {
        AlarmSound::BuiltinBeep => ensure_builtin_wav("builtin_beep.wav", synth_beep).ok(),
        AlarmSound::BuiltinChime => ensure_builtin_wav("builtin_chime.wav", synth_chime).ok(),
        AlarmSound::BuiltinRadar => ensure_builtin_wav("builtin_radar.wav", synth_radar).ok(),
        AlarmSound::SystemOcean => fallback_existing(SYSTEM_OCEAN_ALARM),
        AlarmSound::SystemFreedesktop => fallback_existing(SYSTEM_FREEDESKTOP_ALARM),
        AlarmSound::SystemBell => fallback_existing(SYSTEM_BELL),
        AlarmSound::Custom(p) => {
            let path = PathBuf::from(p);
            if !p.is_empty() && path.is_file() {
                Some(path)
            } else {
                ensure_builtin_wav("builtin_chime.wav", synth_chime).ok()
            }
        }
    }
}

fn fallback_existing(path_str: &str) -> Option<PathBuf> {
    let p = PathBuf::from(path_str);
    if p.is_file() {
        Some(p)
    } else {
        ensure_builtin_wav("builtin_chime.wav", synth_chime).ok()
    }
}

fn ensure_builtin_wav(filename: &str, generator: fn() -> Vec<i16>) -> io::Result<PathBuf> {
    let dir = cache_dir();
    let path = dir.join(filename);
    if path.is_file() && path.metadata().map(|m| m.len() > 44).unwrap_or(false) {
        return Ok(path);
    }
    fs::create_dir_all(&dir)?;
    let samples = generator();
    let bytes = encode_wav_pcm16_mono(&samples, SAMPLE_RATE);
    fs::write(&path, bytes)?;
    Ok(path)
}

fn envelope(t: f64, dur: f64, attack: f64, release: f64) -> f64 {
    if t < 0.0 || t >= dur {
        return 0.0;
    }
    let a = if attack > 0.0 && t < attack {
        t / attack
    } else {
        1.0
    };
    let r = if release > 0.0 && t > dur - release {
        (dur - t) / release
    } else {
        1.0
    };
    a.min(r).clamp(0.0, 1.0)
}

fn synth_beep() -> Vec<i16> {
    // 3 clean digital pulses alternating 880 Hz + subtle 1320 Hz overtone.
    let total_dur = 0.90;
    let len = (total_dur * SAMPLE_RATE as f64) as usize;
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        let t = i as f64 / SAMPLE_RATE as f64;
        let pulse_idx = (t / 0.28).floor();
        let local = t - pulse_idx * 0.28;
        let sample = if pulse_idx < 3.0 && local < 0.16 {
            let env = envelope(local, 0.16, 0.008, 0.025);
            let s1 = (2.0 * PI * 880.0 * t).sin() * 0.72;
            let s2 = (2.0 * PI * 1320.0 * t).sin() * 0.28;
            (s1 + s2) * env * 0.65
        } else {
            0.0
        };
        out.push((sample * i16::MAX as f64) as i16);
    }
    out
}

fn synth_chime() -> Vec<i16> {
    // Warm harmonic C5-E5-G5-C6 arpeggiated chime with smooth exponential decay.
    let notes: [(f64, f64); 4] = [
        (0.00, 523.25), // C5
        (0.11, 659.25), // E5
        (0.22, 783.99), // G5
        (0.33, 1046.50), // C6
    ];
    let total_dur = 1.45;
    let len = (total_dur * SAMPLE_RATE as f64) as usize;
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        let t = i as f64 / SAMPLE_RATE as f64;
        let mut sum = 0.0;
        for (start, freq) in notes {
            if t >= start {
                let lt = t - start;
                let dur = total_dur - start;
                let env = envelope(lt, dur, 0.012, 0.08) * (-3.1 * lt).exp();
                let fund = (2.0 * PI * freq * lt).sin();
                let harm = (2.0 * PI * freq * 2.0 * lt).sin() * 0.22 * (-5.0 * lt).exp();
                sum += (fund + harm) * env * 0.30;
            }
        }
        let clamped = sum.clamp(-0.95, 0.95);
        out.push((clamped * i16::MAX as f64) as i16);
    }
    out
}

fn synth_radar() -> Vec<i16> {
    // Attention-grabbing gaming dual-tone pulse.
    let total_dur = 1.05;
    let len = (total_dur * SAMPLE_RATE as f64) as usize;
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        let t = i as f64 / SAMPLE_RATE as f64;
        let cycle = (t / 0.22).floor();
        let local = t - cycle * 0.22;
        let sample = if cycle < 4.0 && local < 0.14 {
            let env = envelope(local, 0.14, 0.005, 0.015);
            let freq = if (cycle as usize).is_multiple_of(2) {
                1046.5
            } else {
                1396.9
            };
            let s = (2.0 * PI * freq * t).sin() * 0.78
                + (2.0 * PI * freq * 1.5 * t).sin() * 0.22;
            s * env * 0.62
        } else {
            0.0
        };
        out.push((sample * i16::MAX as f64) as i16);
    }
    out
}

fn encode_wav_pcm16_mono(samples: &[i16], sample_rate: u32) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let riff_size = 36 + data_bytes;
    let byte_rate = sample_rate * 2;
    let mut buf = Vec::with_capacity(44 + data_bytes as usize);

    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&riff_size.to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM format
    buf.extend_from_slice(&1u16.to_le_bytes()); // Mono
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    buf.extend_from_slice(&byte_rate.to_le_bytes());
    buf.extend_from_slice(&2u16.to_le_bytes()); // Block align
    buf.extend_from_slice(&16u16.to_le_bytes()); // Bits per sample
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());

    for s in samples {
        buf.extend_from_slice(&s.to_le_bytes());
    }
    buf
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_valid_wav(bytes: &[u8]) {
        assert!(bytes.len() > 44 + SAMPLE_RATE as usize);
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WAVE");
        assert_eq!(&bytes[12..16], b"fmt ");
        assert_eq!(&bytes[36..40], b"data");

        let riff_size = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        let data_size = u32::from_le_bytes([bytes[40], bytes[41], bytes[42], bytes[43]]);
        assert_eq!(riff_size as usize, bytes.len() - 8);
        assert_eq!(data_size as usize, bytes.len() - 44);

        let sr = u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]);
        assert_eq!(sr, SAMPLE_RATE);
    }

    #[test]
    fn builtin_wav_generators_produce_valid_wavs() {
        let beep = encode_wav_pcm16_mono(&synth_beep(), SAMPLE_RATE);
        let chime = encode_wav_pcm16_mono(&synth_chime(), SAMPLE_RATE);
        let radar = encode_wav_pcm16_mono(&synth_radar(), SAMPLE_RATE);

        assert_valid_wav(&beep);
        assert_valid_wav(&chime);
        assert_valid_wav(&radar);
    }
}
