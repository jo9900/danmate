//! MeloTTS through sherpa-onnx, on the processor only.

use std::fs;
use std::path::Path;

use mp3lame_encoder::{max_required_buffer_size, Bitrate, Builder, FlushNoGap, MonoPcm, Quality};
use sherpa_onnx::{
    GenerationConfig, OfflineTts, OfflineTtsConfig, OfflineTtsModelConfig, OfflineTtsVitsModelConfig,
};

use crate::text::{is_speakable, Rewriter};

/// Relative to the working directory: the speech library cannot be trusted
/// with a full Windows path that contains Chinese characters.
const MODEL_DIR: &str = "model";
const READINGS_FILE: &str = "readings.txt";
/// Used when there is no readings file next to the model.
const DEFAULT_READINGS: &[u8] = include_bytes!("../assets/readings.txt");
const RULES: [&str; 4] = ["phone.fst", "date.fst", "number.fst", "new_heteronym.fst"];
const MAX_THREADS: usize = 4;
/// MeloTTS's own defaults.
const NOISE_SCALE: f32 = 0.6;
const NOISE_SCALE_DURATION: f32 = 0.8;
const MIN_SPEED: f32 = 0.5;
const MAX_SPEED: f32 = 2.0;

pub struct Engine {
    tts: OfflineTts,
    rewriter: Rewriter,
    /// StreamerPal asks again for the same line when the first answer was too slow.
    last: Option<(String, f32, Vec<u8>)>,
}

fn model_file(name: &str) -> String {
    format!("{MODEL_DIR}/{name}")
}

/// Half the logical processors at most, so a game keeps the rest.
fn thread_count() -> i32 {
    let available = std::thread::available_parallelism().map_or(2, usize::from);
    i32::try_from((available / 2).clamp(1, MAX_THREADS)).unwrap_or(1)
}

impl Engine {
    pub fn load() -> Option<Self> {
        let lexicon = fs::read_to_string(model_file("lexicon.txt")).ok()?;
        if !Path::new(&model_file("model.onnx")).is_file() {
            return None;
        }
        let readings = fs::read(READINGS_FILE).unwrap_or_else(|_| DEFAULT_READINGS.to_vec());
        let config = OfflineTtsConfig {
            model: OfflineTtsModelConfig {
                vits: OfflineTtsVitsModelConfig {
                    model: Some(model_file("model.onnx")),
                    lexicon: Some(model_file("lexicon.txt")),
                    tokens: Some(model_file("tokens.txt")),
                    noise_scale: NOISE_SCALE,
                    noise_scale_w: NOISE_SCALE_DURATION,
                    ..Default::default()
                },
                num_threads: thread_count(),
                provider: Some("cpu".to_owned()),
                ..Default::default()
            },
            rule_fsts: Some(RULES.map(model_file).join(",")),
            max_num_sentences: 1,
            ..Default::default()
        };
        Some(Self {
            tts: OfflineTts::create(&config)?,
            rewriter: Rewriter::new(&String::from_utf8_lossy(&readings), &lexicon),
            last: None,
        })
    }

    pub fn speak(&mut self, text: &str, speed: f32) -> Result<Vec<u8>, &'static str> {
        let speed = if speed.is_finite() { speed.clamp(MIN_SPEED, MAX_SPEED) } else { 1.0 };
        if let Some((last_text, last_speed, audio)) = &self.last {
            if last_text == text && *last_speed == speed {
                return Ok(audio.clone());
            }
        }
        let spoken = self.rewriter.rewrite(text);
        if !is_speakable(&spoken) {
            return Err("nothing to read in this text");
        }
        let options = GenerationConfig { speed, ..Default::default() };
        let audio = self
            .tts
            .generate_with_config(&spoken, &options, None::<fn(&[f32], f32) -> bool>)
            .ok_or("speech synthesis failed")?;
        if audio.samples().is_empty() {
            return Err("nothing to read in this text");
        }
        let mp3 = encode_mp3(audio.samples(), audio.sample_rate()).ok_or("MP3 encoding failed")?;
        self.last = Some((text.to_owned(), speed, mp3.clone()));
        Ok(mp3)
    }
}

fn encode_mp3(samples: &[f32], sample_rate: i32) -> Option<Vec<u8>> {
    let mut builder = Builder::new()?;
    builder.set_num_channels(1).ok()?;
    builder.set_sample_rate(u32::try_from(sample_rate).ok()?).ok()?;
    builder.set_brate(Bitrate::Kbps128).ok()?;
    builder.set_quality(Quality::Good).ok()?;
    let mut encoder = builder.build().ok()?;

    let mut output = Vec::with_capacity(max_required_buffer_size(samples.len()));
    encoder.encode_to_vec(MonoPcm(samples), &mut output).ok()?;
    encoder.flush_to_vec::<FlushNoGap>(&mut output).ok()?;
    Some(output)
}
