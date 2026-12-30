//! The reel's sound: a short click for each font that passes the middle, made here rather than
//! kept in a file. Only Windows plays it so far; elsewhere the button does not show.
#![cfg_attr(not(windows), allow(dead_code))]
use std::path::{Path, PathBuf};

/// Whether this system can play it.
pub const PLAYS: bool = cfg!(windows);

/// Samples per second.
const RATE: u32 = 44_100;
/// Length of a click in seconds.
const CLICK: f32 = 0.07;
/// Clicks closer together than this run into a buzz, so the later one is left out.
const APART: f64 = 0.016;
/// Most clicks heard at once.
const VOICES: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    Ratchet,
    Soft,
    Off,
}

impl Sound {
    /// Its name on the button, also what `sound.txt` holds.
    pub fn as_str(self) -> &'static str {
        match self {
            Sound::Ratchet => "ratchet",
            Sound::Soft => "soft",
            Sound::Off => "off",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Sound::Ratchet => Sound::Soft,
            Sound::Soft => Sound::Off,
            Sound::Off => Sound::Ratchet,
        }
    }

    /// The sound stored at `path`; a missing or unknown value means the ratchet.
    pub fn read(path: &Path) -> Self {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        [Sound::Soft, Sound::Off].into_iter().find(|s| s.as_str() == text.trim()).unwrap_or(Sound::Ratchet)
    }

    pub fn write(self, path: &Path) -> std::io::Result<()> {
        path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(path, self.as_str()))
    }
}

/// Where the choice is saved; empty when there is no settings folder.
pub fn file() -> PathBuf {
    crate::platform::app_data_dir().map(|d| d.join("sound.txt")).unwrap_or_default()
}

/// Small random numbers from 0 to 1, for noise and so no two clicks are quite the same.
struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32
    }
}

/// One click, its loudest sample at 1: a burst of noise and two ringing tones, then the pawl
/// falling into place 9 ms later.
fn click(sound: Sound) -> Vec<f32> {
    // Pitch and fade of each tone, then loudness and fade of the noise.
    let (f1, d1, f2, d2, loud, fade) = match sound {
        Sound::Ratchet => (2600.0, 0.0035, 430.0, 0.010, 0.7, 0.0016),
        Sound::Soft => (900.0, 0.005, 210.0, 0.016, 0.22, 0.0012),
        Sound::Off => return Vec::new(),
    };
    let mut noise = Noise(0x9E37_79B9);
    let mut hiss = || noise.next() * 2.0 - 1.0;
    let mut out: Vec<f32> = (0..(RATE as f32 * CLICK) as usize)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let tone = |f: f32, d: f32| (std::f32::consts::TAU * f * t).sin() * (-t / d).exp();
            let fall = t - 0.009;
            let second = if fall > 0.0 { 0.28 * hiss() * (-fall / fade).exp() } else { 0.0 };
            (t / 0.0004).min(1.0) * (hiss() * loud * (-t / fade).exp() + 0.4 * tone(f1, d1) + 0.55 * tone(f2, d2) + second)
        })
        .collect();
    let top = out.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    out.iter_mut().for_each(|v| *v /= top);
    out
}

/// One click being heard: where it is, how fast it runs (its pitch) and how loud.
struct Voice {
    soft: bool,
    at: f32,
    step: f32,
    gain: f32,
}

/// Adds the clicks in progress into one stream.
struct Mixer {
    clicks: [Vec<f32>; 2],
    voices: Vec<Voice>,
    noise: Noise,
}

impl Mixer {
    fn new() -> Self {
        Self { clicks: [click(Sound::Ratchet), click(Sound::Soft)], voices: Vec::new(), noise: Noise(0x2545_F491) }
    }

    /// Starts a click; at `speed` fonts per second it is a little higher and louder, and at the
    /// end of the list much lower.
    fn start(&mut self, sound: Sound, speed: f32, end: bool) {
        if sound == Sound::Off {
            return;
        }
        if self.voices.len() == VOICES {
            self.voices.remove(0);
        }
        let pitch = if end { 0.55 } else { 1.0 };
        let step = pitch * (0.96 + self.noise.next() * 0.08 + (speed * 0.004).min(0.12));
        self.voices.push(Voice { soft: sound == Sound::Soft, at: 0.0, step, gain: (0.16 + speed * 0.016).min(0.5) });
    }

    fn silent(&self) -> bool {
        self.voices.is_empty()
    }

    fn fill(&mut self, out: &mut [i16]) {
        for sample in out {
            let mut sum = 0.0;
            for v in &mut self.voices {
                let click = &self.clicks[usize::from(v.soft)];
                let i = v.at as usize;
                let (a, b) = (click.get(i).copied().unwrap_or(0.0), click.get(i + 1).copied().unwrap_or(0.0));
                sum += (a + (b - a) * v.at.fract()) * v.gain;
                v.at += v.step;
            }
            *sample = (sum.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
        }
        let len = self.clicks[0].len() as f32;
        self.voices.retain(|v| v.at < len);
    }
}

/// A click asked for: which (`Off` only opens the sound card), at what speed and when.
struct Tick {
    sound: Sound,
    speed: f32,
    end: bool,
    asked: std::time::Instant,
}

/// Plays clicks from a thread of its own, so the sound card never holds the window up.
#[derive(Default)]
pub struct Player {
    ticks: Option<std::sync::mpsc::Sender<Tick>>,
    last: f64,
}

impl Player {
    /// A font passed the middle at `speed` fonts per second, or the reel hit its `end`. `now` is
    /// the window's clock.
    pub fn tick(&mut self, sound: Sound, speed: f32, end: bool, now: f64) {
        if !PLAYS || sound == Sound::Off || (0.0..APART).contains(&(now - self.last)) {
            return;
        }
        self.last = now;
        self.send(Tick { sound, speed, end, asked: std::time::Instant::now() });
    }

    /// Opens the sound card ahead of the first click: the first time can take long enough for
    /// the clicks after it to be lost.
    pub fn wake(&mut self, sound: Sound) {
        if PLAYS && sound != Sound::Off && self.ticks.is_none() {
            self.send(Tick { sound: Sound::Off, speed: 0.0, end: false, asked: std::time::Instant::now() });
        }
    }

    fn send(&mut self, tick: Tick) {
        let ticks = self.ticks.get_or_insert_with(|| {
            let (tx, rx) = std::sync::mpsc::channel();
            #[cfg(windows)]
            std::thread::spawn(move || speaker::run(&rx));
            #[cfg(not(windows))]
            drop::<std::sync::mpsc::Receiver<Tick>>(rx);
            tx
        });
        let _ = ticks.send(tick);
    }
}

#[cfg(windows)]
mod speaker {
    use std::sync::mpsc::{Receiver, RecvTimeoutError};
    use std::time::{Duration, Instant};

    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::Media::Audio::{
        CALLBACK_EVENT, HWAVEOUT, WAVE_FORMAT_PCM, WAVE_MAPPER, WAVEFORMATEX, WAVEHDR, WHDR_DONE, waveOutClose, waveOutOpen, waveOutPrepareHeader,
        waveOutReset, waveOutUnprepareHeader, waveOutWrite,
    };
    use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

    use super::{Mixer, RATE, Tick};

    /// Four parts of 10 ms wait in line: short enough to feel immediate, long enough not to break up.
    const PARTS: usize = 4;
    const PART: usize = RATE as usize / 100;
    /// Quiet for this long, the sound card is let go.
    const IDLE: Duration = Duration::from_secs(5);
    /// A click later than this would only be heard out of step.
    const LATE: Duration = Duration::from_millis(80);
    /// Without a sound card, or with one that stopped answering, it is not tried again before this.
    const RETRY: Duration = Duration::from_secs(5);

    struct Part {
        header: WAVEHDR,
        samples: [i16; PART],
    }

    /// The open sound card.
    struct Card {
        out: HWAVEOUT,
        done: HANDLE,
        /// Windows keeps the address of each part while it plays, so they never move.
        parts: Vec<Box<Part>>,
    }

    const HEADER: u32 = size_of::<WAVEHDR>() as u32;

    impl Card {
        fn open() -> Option<Self> {
            let format = WAVEFORMATEX {
                wFormatTag: WAVE_FORMAT_PCM as u16,
                nChannels: 1,
                nSamplesPerSec: RATE,
                nAvgBytesPerSec: RATE * 2,
                nBlockAlign: 2,
                wBitsPerSample: 16,
                cbSize: 0,
            };
            // SAFETY: an unnamed auto-reset event with default security.
            let done = unsafe { CreateEventW(std::ptr::null(), 0, 0, std::ptr::null()) };
            if done.is_null() {
                return None;
            }
            let mut out: HWAVEOUT = std::ptr::null_mut();
            // SAFETY: `out` and `format` are live locals, and `done` stays open until the card is closed.
            if unsafe { waveOutOpen(&raw mut out, WAVE_MAPPER, &raw const format, done as usize, 0, CALLBACK_EVENT) } != 0 {
                // SAFETY: opened above and used by nothing else.
                unsafe { CloseHandle(done) };
                return None;
            }
            let mut card = Card { out, done, parts: Vec::new() };
            for _ in 0..PARTS {
                let mut part = Box::new(Part { header: WAVEHDR::default(), samples: [0; PART] });
                part.header.lpData = part.samples.as_mut_ptr().cast();
                part.header.dwBufferLength = (PART * 2) as u32;
                // SAFETY: the header points at samples in the same box, which outlives its use (see `drop`).
                if unsafe { waveOutPrepareHeader(out, &raw mut part.header, HEADER) } != 0 {
                    return None;
                }
                // Free to be filled.
                part.header.dwFlags |= WHDR_DONE;
                card.parts.push(part);
            }
            Some(card)
        }

        /// Fills and queues every part that finished playing. `None` when the card refuses one,
        /// for example once headphones are pulled out; otherwise how many were queued.
        fn feed(&mut self, mixer: &mut Mixer) -> Option<usize> {
            let mut fed = 0;
            for part in &mut self.parts {
                // SAFETY: Windows changes the flags from another thread, hence the volatile read.
                if unsafe { (&raw const part.header.dwFlags).read_volatile() } & WHDR_DONE == 0 {
                    continue;
                }
                mixer.fill(&mut part.samples);
                // SAFETY: prepared in `open`, and not playing: its done flag is set.
                if unsafe { waveOutWrite(self.out, &raw mut part.header, HEADER) } != 0 {
                    return None;
                }
                fed += 1;
            }
            Some(fed)
        }
    }

    impl Drop for Card {
        fn drop(&mut self) {
            // SAFETY: the reset gives every part back before it is unprepared and freed.
            unsafe {
                waveOutReset(self.out);
                for part in &mut self.parts {
                    waveOutUnprepareHeader(self.out, &raw mut part.header, HEADER);
                }
                waveOutClose(self.out);
                CloseHandle(self.done);
            }
        }
    }

    /// Plays ticks until the window closes.
    pub fn run(ticks: &Receiver<Tick>) {
        let mut mixer = Mixer::new();
        while let Ok(first) = ticks.recv() {
            if play(ticks, &mut mixer, first).is_none() {
                mixer.voices.clear();
                let again = Instant::now() + RETRY;
                while let Some(left) = again.checked_duration_since(Instant::now()) {
                    if matches!(ticks.recv_timeout(left), Err(RecvTimeoutError::Disconnected)) {
                        return;
                    }
                }
            }
        }
    }

    /// Opens the card and plays until it has been quiet for a while; `None` when it fails.
    fn play(ticks: &Receiver<Tick>, mixer: &mut Mixer, first: Tick) -> Option<()> {
        let mut card = Card::open()?;
        // Opening can take a moment, and that must not cost the first click.
        mixer.start(first.sound, first.speed, first.end);
        let (mut heard, mut fed) = (Instant::now(), Instant::now());
        while heard.elapsed() < IDLE {
            for t in ticks.try_iter().filter(|t| t.asked.elapsed() < LATE) {
                mixer.start(t.sound, t.speed, t.end);
            }
            if !mixer.silent() {
                heard = Instant::now();
            }
            if card.feed(mixer)? > 0 {
                fed = Instant::now();
            } else if fed.elapsed() > Duration::from_secs(1) {
                return None;
            }
            // SAFETY: the event lives as long as the card.
            unsafe { WaitForSingleObject(card.done, 100) };
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicks_are_short_loud_enough_and_fade_out() {
        for sound in [Sound::Ratchet, Sound::Soft] {
            let c = click(sound);
            let top = |s: &[f32]| s.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            assert!((top(&c) - 1.0).abs() < 1e-6);
            assert_eq!(c[0], 0.0, "no pop at the start");
            assert!(top(&c[c.len() - 100..]) < 0.02, "no pop at the end");
        }
    }

    #[test]
    fn a_fast_reel_mixes_clicks_without_clipping_and_ends_in_silence() {
        let mut m = Mixer::new();
        let mut out = [0i16; 441];
        for _ in 0..60 {
            m.start(Sound::Ratchet, 60.0, false);
            m.fill(&mut out);
            assert!(m.voices.len() <= VOICES);
        }
        assert!(out.iter().any(|s| s.unsigned_abs() > 1000));
        for _ in 0..10 {
            m.fill(&mut out);
        }
        assert!(m.silent() && out.iter().all(|s| *s == 0));
        m.start(Sound::Off, 10.0, false);
        assert!(m.silent());
    }

    #[test]
    fn the_choice_goes_round_and_is_remembered() {
        let path = std::env::temp_dir().join(format!("fontcraft_sound_{}", std::process::id())).join("sound.txt");
        assert_eq!(Sound::read(&path), Sound::Ratchet);
        let mut s = Sound::Ratchet;
        for want in [Sound::Soft, Sound::Off, Sound::Ratchet] {
            s = s.next();
            s.write(&path).unwrap();
            assert_eq!((s, Sound::read(&path)), (want, want));
        }
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}
