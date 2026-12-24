//! Turns the mixed sound into AAC with the encoder that comes with Windows.

use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::core::{GUID, Result};

use super::video_encoder::{bytes_of, memory_sample, process_output};
use crate::broadcast::mixing::{BLOCK_FRAMES, CHANNELS, SAMPLE_RATE};

pub const KBPS: u32 = 160;
/// 100 ns units, the clock of Media Foundation.
const BLOCK_TICKS: i64 = (BLOCK_FRAMES * 10_000_000 / SAMPLE_RATE) as i64;
const BYTES_PER_FRAME: u32 = (CHANNELS * size_of::<i16>()) as u32;

pub struct SoundEncoder(IMFTransform);

impl SoundEncoder {
    pub fn start() -> Result<Self> {
        unsafe {
            MFStartup(MF_VERSION, MFSTARTUP_LITE)?;
            let transform: IMFTransform = CoCreateInstance(&AACMFTEncoder, None, CLSCTX_ALL)?;
            let input = audio_type(&MFAudioFormat_PCM, SAMPLE_RATE as u32 * BYTES_PER_FRAME)?;
            input.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, BYTES_PER_FRAME)?;
            transform.SetInputType(0, &input, 0)?;
            transform.SetOutputType(0, &audio_type(&MFAudioFormat_AAC, KBPS * 1000 / 8)?, 0)?;
            transform.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
            Ok(Self(transform))
        }
    }

    /// Takes one block and returns finished pieces with their time in ms.
    pub fn encode(&self, block: u64, samples: &[i16]) -> Result<Vec<(i64, Vec<u8>)>> {
        let bytes: Vec<u8> = samples.iter().flat_map(|sample| sample.to_le_bytes()).collect();
        let sample = memory_sample(&bytes)?;
        let mut finished = Vec::new();
        unsafe {
            sample.SetSampleTime(block as i64 * BLOCK_TICKS)?;
            sample.SetSampleDuration(BLOCK_TICKS)?;
            self.0.ProcessInput(0, &sample, 0)?;
            while let Some(output) = process_output(&self.0)? {
                finished.push((output.GetSampleTime()? / 10_000, bytes_of(&output)?));
            }
        }
        Ok(finished)
    }
}

fn audio_type(subtype: &GUID, bytes_per_second: u32) -> Result<IMFMediaType> {
    unsafe {
        let kind = MFCreateMediaType()?;
        kind.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
        kind.SetGUID(&MF_MT_SUBTYPE, subtype)?;
        kind.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
        kind.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, SAMPLE_RATE as u32)?;
        kind.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, CHANNELS as u32)?;
        kind.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, bytes_per_second)?;
        Ok(kind)
    }
}
