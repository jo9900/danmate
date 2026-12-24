//! The sounds the streamer added: keeps each one open, mixes them and encodes the mix.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::E_ACCESSDENIED;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL};
use windows::core::Result;

use super::audio::{AudioCapture, AudioInput};
use super::devices::audio_devices;
use super::sound_encoder::SoundEncoder;
use super::system::Processes;
use super::{Clock, Exit};
use crate::broadcast::flv::audio_body;
use crate::broadcast::mixing::{BLOCK_SAMPLES, DELAY_BLOCKS, SourceBuffer, to_pcm};
use crate::broadcast::outlet::Packet;
use crate::broadcast::rtmp::MediaKind;
use crate::broadcast::{SoundChoice, SoundInput, SoundState, SoundStatus};
use crate::logs;

const LOG_SCOPE: &str = "broadcast";
const BLOCK_TIME: Duration = Duration::from_millis(10);
/// How often missing programs and devices are looked for.
const LOOK_AGAIN: Duration = Duration::from_secs(2);
/// After a longer pause of the whole computer the sound starts fresh instead of catching up.
const MAX_CATCH_UP: u64 = 50;
/// The mix holds sound that was captured this long before, plus what the encoder adds.
const SOUND_AGE_MS: i64 = DELAY_BLOCKS as i64 * 10;

struct Source {
    choice: SoundChoice,
    captures: Vec<(AudioInput, AudioCapture)>,
    state: SoundState,
    gain: f32,
    /// Loudest sample since the interface last asked.
    peak: f32,
}

impl Source {
    fn wanted_gain(&self) -> f32 {
        if self.choice.is_muted { 0.0 } else { self.choice.volume.clamp(0.0, 2.0).powi(2) }
    }
}

#[derive(Default)]
struct Shared {
    sources: Mutex<Vec<Source>>,
    mix_peak: Mutex<f32>,
    is_stopping: AtomicBool,
    is_encoding: AtomicBool,
    is_changed: Mutex<bool>,
    wake: Condvar,
    breaks: AtomicU64,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Runs until dropped.
pub struct Sounds {
    shared: Arc<Shared>,
    threads: Vec<JoinHandle<()>>,
}

impl Sounds {
    pub fn start(clock: Clock, exit: Exit) -> Self {
        let shared = Arc::new(Shared::default());
        let (keeper, mixer) = (shared.clone(), shared.clone());
        let threads =
            vec![std::thread::spawn(move || keeper.keep_open()), std::thread::spawn(move || mixer.mix(clock, &exit))];
        Self { shared, threads }
    }

    /// Takes over the whole list. Sounds that stay keep playing without a gap.
    pub fn set(&self, choices: Vec<SoundChoice>) {
        let mut removed = Vec::new();
        {
            let mut sources = lock(&self.shared.sources);
            let mut old = std::mem::take(&mut *sources);
            for choice in choices {
                match old.iter().position(|source| source.choice.input == choice.input) {
                    Some(index) => sources.push(Source { choice, ..old.swap_remove(index) }),
                    None => sources.push(Source {
                        choice,
                        captures: Vec::new(),
                        state: SoundState::Waiting,
                        gain: 0.0,
                        peak: 0.0,
                    }),
                }
            }
            removed.append(&mut old);
        }
        // Closing a capture waits for its thread, so the mixer must not.
        drop(removed);
        *lock(&self.shared.is_changed) = true;
        self.shared.wake.notify_all();
    }

    pub fn set_encoding(&self, is_encoding: bool) {
        self.shared.is_encoding.store(is_encoding, Ordering::Relaxed);
    }

    /// State and loudness of every source, and the loudness of the mix.
    pub fn status(&self) -> (Vec<SoundStatus>, f32) {
        let sources = lock(&self.shared.sources)
            .iter_mut()
            .map(|source| SoundStatus {
                id: source.choice.id.clone(),
                state: source.state,
                peak: std::mem::take(&mut source.peak),
            })
            .collect();
        (sources, std::mem::take(&mut *lock(&self.shared.mix_peak)))
    }

    /// Audible gaps in all sources so far.
    pub fn breaks(&self) -> u64 {
        self.shared.breaks.load(Ordering::Relaxed)
    }
}

impl Drop for Sounds {
    fn drop(&mut self) {
        self.shared.is_stopping.store(true, Ordering::Relaxed);
        self.shared.wake.notify_all();
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

impl Shared {
    fn is_stopping(&self) -> bool {
        self.is_stopping.load(Ordering::Relaxed)
    }

    /// Opens what is missing, on a thread of its own because opening can take seconds.
    fn keep_open(&self) {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        while !self.is_stopping() {
            *lock(&self.is_changed) = false;
            self.look_again();
            let waited = self.wake.wait_timeout_while(lock(&self.is_changed), LOOK_AGAIN, |is_changed| {
                !*is_changed && !self.is_stopping()
            });
            drop(waited);
        }
    }

    fn look_again(&self) {
        let choices: Vec<SoundInput> = lock(&self.sources).iter().map(|source| source.choice.input.clone()).collect();
        if choices.is_empty() {
            return;
        }
        let processes = Processes::snapshot();
        let devices = audio_devices();
        for choice in choices {
            let wanted: Vec<AudioInput> = match &choice {
                SoundInput::Program { program } => {
                    processes.roots_named(program).into_iter().map(AudioInput::Program).collect()
                }
                SoundInput::Danmate => vec![AudioInput::Program(std::process::id())],
                SoundInput::Device { device_id } => {
                    devices.iter().filter(|device| device.id == *device_id).cloned().map(AudioInput::Device).collect()
                }
            };
            self.open_missing(&choice, &wanted);
        }
    }

    fn open_missing(&self, choice: &SoundInput, wanted: &[AudioInput]) {
        let (ended, missing) = {
            let mut sources = lock(&self.sources);
            let Some(source) = sources.iter_mut().find(|source| source.choice.input == *choice) else { return };
            let (kept, ended): (Vec<_>, Vec<_>) = std::mem::take(&mut source.captures)
                .into_iter()
                .partition(|(input, capture)| wanted.contains(input) && capture.failure().is_none());
            source.captures = kept;
            let is_open = |input: &AudioInput| source.captures.iter().any(|(open, _)| open == input);
            let missing: Vec<AudioInput> = wanted.iter().filter(|input| !is_open(input)).cloned().collect();
            (ended, missing)
        };
        drop(ended);

        let mut failure = None;
        let mut opened = Vec::new();
        for input in missing {
            match AudioCapture::start(input.clone()) {
                Ok(capture) => opened.push((input, capture)),
                Err(error) => failure = Some(error),
            }
        }

        let mut sources = lock(&self.sources);
        let Some(source) = sources.iter_mut().find(|source| source.choice.input == *choice) else { return };
        source.captures.append(&mut opened);
        let state = match &failure {
            _ if !source.captures.is_empty() => SoundState::Open,
            Some(error) if error.code() == E_ACCESSDENIED => SoundState::Denied,
            Some(_) => SoundState::Failed,
            None => SoundState::Waiting,
        };
        if state != source.state {
            source.state = state;
            let reason = failure.map(|error| format!(": {error}")).unwrap_or_default();
            logs::info(LOG_SCOPE, &format!("sound source is now {state:?}{reason}"));
        }
    }

    fn mix(&self, clock: Clock, exit: &Exit) {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        }
        let mut encoder: Option<SoundEncoder> = None;
        let mut block = clock.blocks_since(BLOCK_TIME);
        while !self.is_stopping() {
            std::thread::sleep(clock.moment(BLOCK_TIME, block).saturating_duration_since(Instant::now()));
            let now = clock.blocks_since(BLOCK_TIME);
            if now > block + MAX_CATCH_UP {
                block = now;
                encoder = None;
            }
            let mix = self.mix_block();
            if !self.is_encoding.load(Ordering::Relaxed) {
                encoder = None;
            } else if let Err(error) = send(&mut encoder, exit, block, &mix) {
                logs::error(LOG_SCOPE, &format!("sound encoder stopped: {error}"));
                encoder = None;
            }
            block += 1;
        }
    }

    fn mix_block(&self) -> [f32; BLOCK_SAMPLES] {
        let mut mix = [0.0; BLOCK_SAMPLES];
        let mut breaks = 0;
        for source in lock(&self.sources).iter_mut() {
            let gain = source.wanted_gain();
            for (_, capture) in &source.captures {
                let mut buffer: MutexGuard<'_, SourceBuffer> = lock(&capture.buffer);
                source.peak = source.peak.max(buffer.mix_into(&mut mix, source.gain, gain));
                breaks += buffer.breaks();
            }
            source.gain = gain;
        }
        self.breaks.store(breaks, Ordering::Relaxed);
        let peak = mix.iter().fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
        let mut mix_peak = lock(&self.mix_peak);
        *mix_peak = mix_peak.max(peak);
        mix
    }
}

fn send(encoder: &mut Option<SoundEncoder>, exit: &Exit, block: u64, mix: &[f32]) -> Result<()> {
    if encoder.is_none() {
        *encoder = Some(SoundEncoder::start()?);
    }
    let Some(encoder) = encoder else { return Ok(()) };
    for (time_ms, data) in encoder.encode(block, &to_pcm(mix))? {
        let Ok(time_ms) = u32::try_from(time_ms - SOUND_AGE_MS) else { continue };
        exit.push(Packet {
            kind: MediaKind::Audio,
            time_ms,
            body: audio_body(&data),
            is_key: true,
            captured: Instant::now(),
        });
    }
    Ok(())
}
