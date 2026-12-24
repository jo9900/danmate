//! Brings sounds that arrive on different threads together into one.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Everything is mixed as stereo float samples at this rate.
pub const SAMPLE_RATE: usize = 48_000;
pub const CHANNELS: usize = 2;
/// Frames mixed at a time: 10 ms.
pub const BLOCK_FRAMES: usize = SAMPLE_RATE / 100;
pub const BLOCK_SAMPLES: usize = BLOCK_FRAMES * CHANNELS;
/// Sound held back so that a late packet does not leave a gap.
pub const DELAY_BLOCKS: usize = 3;

const TARGET_SAMPLES: usize = DELAY_BLOCKS * BLOCK_SAMPLES;
/// Beyond this the reader jumps back to the target, so delay never builds up.
const MAX_SAMPLES: usize = TARGET_SAMPLES * 3;
/// A longer pause is a program that went quiet, not a gap in its sound.
const LONGEST_GAP: Duration = Duration::from_millis(200);

/// How strongly the reading speed follows the amount of waiting sound.
const SPEED_CORRECTION: f64 = 0.000_002;
/// Small enough that nobody hears a change in pitch.
const MAX_SPEED_CHANGE: f64 = 0.003;
/// Share of each new measurement: smooths over about three seconds.
const LEVEL_SMOOTHING: f64 = 0.003;
/// Samples the curve between two frames needs on top of the ones read.
const CURVE_SAMPLES: usize = 3 * CHANNELS;

/// Carries one source's samples from its capture thread to the mixer.
///
/// Every device has a clock of its own. The buffer is read a tiny bit faster or slower
/// so that it neither runs dry nor grows during hours of streaming.
#[derive(Default)]
pub struct SourceBuffer {
    samples: VecDeque<f32>,
    is_primed: bool,
    dry_since: Option<Instant>,
    breaks: u64,
    /// Position between the first two waiting frames, 0 to 1.
    position: f64,
    /// Smoothed amount of waiting samples.
    level: f64,
}

impl SourceBuffer {
    pub fn write(&mut self, samples: &[f32]) {
        self.samples.extend(samples);
        self.limit();
    }

    pub fn write_silence(&mut self, count: usize) {
        self.samples.extend(std::iter::repeat_n(0.0, count));
        self.limit();
    }

    fn limit(&mut self) {
        if self.samples.len() > MAX_SAMPLES {
            self.samples.drain(..self.samples.len() - TARGET_SAMPLES);
            self.level = TARGET_SAMPLES as f64;
            self.breaks += u64::from(self.is_primed);
        }
    }

    /// Audible gaps and jumps so far.
    pub fn breaks(&self) -> u64 {
        self.breaks
    }

    /// Adds one block to `mix`, sliding from the previous volume to the new one, and returns its peak.
    pub fn mix_into(&mut self, mix: &mut [f32], from_gain: f32, to_gain: f32) -> f32 {
        if !self.is_primed && !self.prime() {
            return 0.0;
        }
        self.level += (self.samples.len() as f64 - self.level) * LEVEL_SMOOTHING;
        let excess = self.level - TARGET_SAMPLES as f64;
        let speed = 1.0 + (excess * SPEED_CORRECTION).clamp(-MAX_SPEED_CHANGE, MAX_SPEED_CHANGE);

        let frames = mix.len() / CHANNELS;
        let gain_step = (to_gain - from_gain) / frames as f32;
        let mut peak = 0.0_f32;
        for (index, out) in mix.as_chunks_mut::<CHANNELS>().0.iter_mut().enumerate() {
            if self.samples.len() < CHANNELS + CURVE_SAMPLES {
                self.is_primed = false;
                self.dry_since = Some(Instant::now());
                break;
            }
            let gain = from_gain + gain_step * index as f32;
            for (channel, out) in out.iter_mut().enumerate() {
                let value = self.sample_at(channel) * gain;
                peak = peak.max(value.abs());
                *out += value;
            }
            self.position += speed;
            let whole = self.position as usize;
            self.samples.drain(..whole * CHANNELS);
            self.position -= whole as f64;
        }
        peak
    }

    /// Waits until enough sound is there to start with.
    fn prime(&mut self) -> bool {
        if self.samples.len() < TARGET_SAMPLES {
            return false;
        }
        self.is_primed = true;
        self.level = self.samples.len() as f64;
        if self.dry_since.take().is_some_and(|since| since.elapsed() < LONGEST_GAP) {
            self.breaks += 1;
        }
        true
    }

    /// A Catmull-Rom curve through the four waiting frames around the position.
    fn sample_at(&self, channel: usize) -> f32 {
        let at = |frame: usize| self.samples[frame * CHANNELS + channel];
        let (before, start, end, after) = (at(0), at(1), at(2), at(3));
        let t = self.position as f32;
        let slope = 0.5 * (end - before);
        let square = before - 2.5 * start + 2.0 * end - 0.5 * after;
        let cube = 0.5 * (after - before) + 1.5 * (start - end);
        ((cube * t + square) * t + slope) * t + start
    }
}

/// Converts to 16 bit, bending loud peaks instead of cutting them off.
pub fn to_pcm(mix: &[f32]) -> Vec<i16> {
    mix.iter().map(|&sample| (soften(sample) * f32::from(i16::MAX)) as i16).collect()
}

fn soften(sample: f32) -> f32 {
    const KNEE: f32 = 0.8;
    let level = sample.abs();
    if level <= KNEE {
        return sample;
    }
    let room = 1.0 - KNEE;
    (KNEE + room * ((level - KNEE) / room).tanh()).copysign(sample)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_for_the_delay_before_playing() {
        let mut buffer = SourceBuffer::default();
        let mut mix = vec![0.0; BLOCK_SAMPLES];
        buffer.write(&vec![0.5; TARGET_SAMPLES - 2]);
        assert_eq!(buffer.mix_into(&mut mix, 1.0, 1.0), 0.0);
        buffer.write(&[0.5, 0.5]);
        assert_eq!(buffer.mix_into(&mut mix, 1.0, 1.0), 0.5);
        assert!(mix.iter().all(|&sample| sample == 0.5));
    }

    #[test]
    fn sources_add_up_with_their_own_volume() {
        let mut mix = vec![0.0; BLOCK_SAMPLES];
        for gain in [1.0, 0.5] {
            let mut buffer = SourceBuffer::default();
            buffer.write(&vec![0.2; TARGET_SAMPLES]);
            buffer.mix_into(&mut mix, gain, gain);
        }
        assert!(mix.iter().all(|&sample| (sample - 0.3).abs() < 1e-6));
    }

    #[test]
    fn volume_changes_slide() {
        let mut mix = vec![0.0; BLOCK_SAMPLES];
        let mut buffer = SourceBuffer::default();
        buffer.write(&vec![1.0; TARGET_SAMPLES]);
        buffer.mix_into(&mut mix, 1.0, 0.0);
        assert!(mix.windows(2).all(|pair| pair[0] >= pair[1] && pair[0] - pair[1] < 0.01));
    }

    #[test]
    fn different_clocks_do_not_break_the_sound() {
        // One device delivers 0.1 % too much, the other too little, for a minute and a half.
        for surplus in [1_i32, -1] {
            let mut buffer = SourceBuffer::default();
            buffer.write(&vec![0.1; TARGET_SAMPLES]);
            for block in 0..9_000 {
                let extra = if block % 2 == 0 { surplus * CHANNELS as i32 } else { 0 };
                buffer.write(&vec![0.1; (BLOCK_SAMPLES as i32 + extra) as usize]);
                buffer.mix_into(&mut [0.0; BLOCK_SAMPLES], 1.0, 1.0);
            }
            assert_eq!(buffer.breaks(), 0);
            assert!(buffer.is_primed);
        }
    }

    #[test]
    fn a_tone_stays_clean_at_a_changed_speed() {
        let mut buffer = SourceBuffer { level: TARGET_SAMPLES as f64, position: 0.5, ..SourceBuffer::default() };
        let tone = |time: f64| (time * 1000.0 * std::f64::consts::TAU / SAMPLE_RATE as f64).sin() as f32;
        buffer.samples = (0..TARGET_SAMPLES / CHANNELS).flat_map(|frame| [tone(frame as f64); CHANNELS]).collect();
        buffer.is_primed = true;
        let mut mix = [0.0; BLOCK_SAMPLES];
        buffer.mix_into(&mut mix, 1.0, 1.0);
        for (frame, sample) in mix.chunks_exact(CHANNELS).enumerate() {
            assert!((sample[0] - tone(frame as f64 + 1.5)).abs() < 0.001);
        }
    }

    #[test]
    fn delay_does_not_build_up() {
        let mut buffer = SourceBuffer::default();
        for _ in 0..1000 {
            buffer.write(&[0.1; BLOCK_SAMPLES]);
        }
        assert!(buffer.samples.len() <= MAX_SAMPLES);
        assert_eq!(buffer.breaks(), 0, "nothing was playing yet");
    }

    #[test]
    fn short_gap_counts_once() {
        let mut buffer = SourceBuffer::default();
        buffer.write(&vec![0.1; TARGET_SAMPLES]);
        for _ in 0..=DELAY_BLOCKS {
            buffer.mix_into(&mut [0.0; BLOCK_SAMPLES], 1.0, 1.0);
        }
        buffer.write(&vec![0.1; TARGET_SAMPLES]);
        buffer.mix_into(&mut [0.0; BLOCK_SAMPLES], 1.0, 1.0);
        assert_eq!(buffer.breaks(), 1);
    }

    #[test]
    fn loud_mix_stays_in_range_and_quiet_mix_is_untouched() {
        assert_eq!(to_pcm(&[0.5])[0], (0.5 * f32::from(i16::MAX)) as i16);
        let loud = to_pcm(&[3.0, -3.0]);
        assert!(loud[0] > 32_000 && loud[1] < -32_000);
    }
}
