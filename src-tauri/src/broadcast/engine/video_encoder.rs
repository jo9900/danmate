//! Turns pictures into H.264, on the graphics card where possible.

use std::collections::VecDeque;
use std::mem::ManuallyDrop;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D11::{D3D11_BIND_RENDER_TARGET, D3D11_USAGE_DEFAULT, ID3D11Texture2D};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R8_UNORM, DXGI_FORMAT_R8G8_UNORM};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree};
use windows::Win32::System::Variant::VARIANT;
use windows::core::{Error, GUID, Interface, PWSTR, Result};

use super::graphics::{Graphics, Layer, Painter, Planes, Source};
use crate::broadcast::Format;
use crate::broadcast::flv::{ParameterSets, is_keyframe};
use crate::logs;

const LOG_SCOPE: &str = "broadcast";
const KEYFRAME_SECONDS: u32 = 2;
/// Pictures the encoder may hold on to.
const POOL_SIZE: u32 = 12;
/// Pictures waiting for a software encoder that is behind.
const MAX_WAITING: usize = 2;
/// 100 ns units, the clock of Media Foundation.
const TICKS_PER_SECOND: i64 = 10_000_000;

/// One finished picture.
pub struct EncodedPicture {
    /// H.264 with start codes.
    pub data: Vec<u8>,
    pub is_key: bool,
    /// Comes with keyframes.
    pub header: Option<ParameterSets>,
    pub time_ms: u32,
    pub captured: Instant,
}

type Output = Box<dyn Fn(EncodedPicture) + Send + Sync>;

/// COM objects of Media Foundation that are free to be used from any thread.
struct Shared<T>(T);
unsafe impl<T> Send for Shared<T> {}
unsafe impl<T> Sync for Shared<T> {}

#[derive(Default)]
struct Pending {
    /// Inputs an asynchronous encoder is ready to take.
    credits: u32,
    waiting: VecDeque<Shared<IMFSample>>,
    captured: VecDeque<(i64, Instant)>,
}

struct State {
    transform: Shared<IMFTransform>,
    codec: Option<Shared<ICodecAPI>>,
    pending: Mutex<Pending>,
    changed: Condvar,
    is_stopping: AtomicBool,
    has_failed: AtomicBool,
    dropped: AtomicU64,
    encoded: AtomicU64,
    delay_ms: AtomicU32,
    bits_per_second: AtomicU32,
    output: Output,
}

pub struct VideoEncoder {
    pub name: String,
    pub is_hardware: bool,
    state: Arc<State>,
    pictures: Pictures,
    thread: Option<JoinHandle<()>>,
}

/// Where pictures are drawn before they are encoded.
enum Pictures {
    /// In video memory, handed over without a copy.
    OnCard { allocator: IMFVideoSampleAllocatorEx, _manager: IMFDXGIDeviceManager },
    /// Copied to main memory for the software encoder.
    InMemory { planes: Planes, luma: [ID3D11Texture2D; 2], chroma: [ID3D11Texture2D; 2], buffer: Vec<u8> },
}

impl VideoEncoder {
    /// Tries every hardware encoder first, then the one that comes with Windows.
    pub fn start(graphics: &Graphics, format: &Format, output: Output) -> Result<Self> {
        unsafe { MFStartup(MF_VERSION, MFSTARTUP_LITE)? };
        let output = Arc::new(output);
        if Planes::supports_nv12(graphics) {
            for (name, activate) in hardware_encoders(graphics.vendor) {
                let forward = output.clone();
                match Self::hardware(graphics, format, &name, &activate, Box::new(move |picture| forward(picture))) {
                    Ok(encoder) => return Ok(encoder),
                    Err(error) => logs::warn(LOG_SCOPE, &format!("{name} cannot be used: {error}")),
                }
            }
        }
        Self::software(graphics, format, Box::new(move |picture| output(picture)))
    }

    fn hardware(graphics: &Graphics, format: &Format, name: &str, activate: &IMFActivate, output: Output) -> Result<Self> {
        unsafe {
            let transform: IMFTransform = activate.ActivateObject()?;
            let attributes = transform.GetAttributes()?;
            let is_async = attributes.GetUINT32(&MF_TRANSFORM_ASYNC).unwrap_or(0) != 0;
            if !is_async {
                return Err(MF_E_TRANSFORM_ASYNC_LOCKED.into());
            }
            attributes.SetUINT32(&MF_TRANSFORM_ASYNC_UNLOCK, 1)?;
            let (mut token, mut manager) = (0, None);
            MFCreateDXGIDeviceManager(&mut token, &mut manager)?;
            let manager = manager.expect("a created manager");
            manager.ResetDevice(&graphics.device, token)?;
            transform.ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, manager.as_raw() as usize)?;

            let codec = configure(&transform, format)?;
            let allocator = picture_pool(&manager, format)?;
            let state = State::new(transform, codec, format, output);
            let events: Shared<IMFMediaEventGenerator> = Shared(state.transform.0.cast()?);
            begin(&state.transform.0)?;
            let thread = std::thread::spawn({
                let state = state.clone();
                move || state.follow_events(&events)
            });
            Ok(Self {
                name: name.to_owned(),
                is_hardware: true,
                state,
                pictures: Pictures::OnCard { allocator, _manager: manager },
                thread: Some(thread),
            })
        }
    }

    fn software(graphics: &Graphics, format: &Format, output: Output) -> Result<Self> {
        let transform: IMFTransform = unsafe { CoCreateInstance(&CLSID_MSH264EncoderMFT, None, CLSCTX_ALL)? };
        let codec = configure(&transform, format)?;
        let (planes, luma, chroma) = Planes::separate(graphics, format.width, format.height)?;
        let pictures = Pictures::InMemory {
            planes,
            luma: [luma, graphics.texture(DXGI_FORMAT_R8_UNORM, format.width, format.height, true)?],
            chroma: [chroma, graphics.texture(DXGI_FORMAT_R8G8_UNORM, format.width / 2, format.height / 2, true)?],
            buffer: Vec::new(),
        };
        let state = State::new(transform, codec, format, output);
        begin(&state.transform.0)?;
        let thread = std::thread::spawn({
            let state = state.clone();
            move || state.encode_waiting()
        });
        Ok(Self { name: "Microsoft H.264".to_owned(), is_hardware: false, state, pictures, thread: Some(thread) })
    }

    /// Draws and hands over the picture with this number. Skips it when the encoder is behind.
    #[expect(clippy::too_many_arguments, reason = "one picture and everything that is drawn into it")]
    pub fn encode(
        &mut self,
        graphics: &Graphics,
        painter: &Painter,
        source: Option<&Source<'_>>,
        layer: Option<Layer<'_>>,
        format: &Format,
        index: u64,
        captured: Instant,
    ) -> Result<()> {
        if self.state.has_failed.load(Ordering::Relaxed) {
            return Err(MF_E_TRANSFORM_STREAM_CHANGE.into());
        }
        if !self.state.has_room(self.is_hardware, Duration::from_secs(1) / format.fps / 2) {
            self.state.dropped.fetch_add(1, Ordering::Relaxed);
            return Ok(());
        }
        let sample = match &mut self.pictures {
            Pictures::OnCard { allocator, .. } => {
                let sample = match unsafe { allocator.AllocateSample() } {
                    Err(error) if error.code() == MF_E_SAMPLEALLOCATOR_EMPTY => {
                        self.state.dropped.fetch_add(1, Ordering::Relaxed);
                        return Ok(());
                    }
                    other => other?,
                };
                let (texture, slice) = texture_of(&sample)?;
                let planes = Planes::of_nv12(graphics, &texture, slice, format.width, format.height)?;
                painter.paint(graphics, source, layer, &planes)?;
                sample
            }
            Pictures::InMemory { planes, luma, chroma, buffer } => {
                painter.paint(graphics, source, layer, planes)?;
                unsafe {
                    graphics.context.CopyResource(&luma[1], &luma[0]);
                    graphics.context.CopyResource(&chroma[1], &chroma[0]);
                }
                let (row, rows) = (format.width as usize, format.height as usize);
                buffer.clear();
                graphics.read(&luma[1], row, rows, true, buffer)?;
                graphics.read(&chroma[1], row, rows / 2, true, buffer)?;
                memory_sample(buffer)?
            }
        };
        let time = index as i64 * TICKS_PER_SECOND / i64::from(format.fps);
        unsafe {
            sample.SetSampleTime(time)?;
            sample.SetSampleDuration(TICKS_PER_SECOND / i64::from(format.fps))?;
        }
        self.state.submit(sample, time, captured, self.is_hardware)
    }

    pub fn set_bitrate(&self, bits_per_second: u32) {
        if self.state.bits_per_second.swap(bits_per_second, Ordering::Relaxed) != bits_per_second {
            self.state.set(&CODECAPI_AVEncCommonMeanBitRate, bits_per_second.into());
        }
    }

    pub fn request_keyframe(&self) {
        self.state.set(&CODECAPI_AVEncVideoForceKeyFrame, 1_u32.into());
    }

    /// Pictures left out because the encoder could not keep up.
    pub fn dropped(&self) -> u64 {
        self.state.dropped.load(Ordering::Relaxed)
    }

    /// Of the latest picture.
    pub fn delay_ms(&self) -> u32 {
        self.state.delay_ms.load(Ordering::Relaxed)
    }

    pub fn encoded(&self) -> u64 {
        self.state.encoded.load(Ordering::Relaxed)
    }
}

impl Drop for VideoEncoder {
    fn drop(&mut self) {
        self.state.is_stopping.store(true, Ordering::Relaxed);
        self.state.changed.notify_all();
        unsafe {
            let _ = self.state.transform.0.ProcessMessage(MFT_MESSAGE_NOTIFY_END_OF_STREAM, 0);
            let _ = self.state.transform.0.ProcessMessage(MFT_MESSAGE_COMMAND_FLUSH, 0);
            // Also ends the wait for the next event.
            if let Ok(shutdown) = self.state.transform.0.cast::<IMFShutdown>() {
                let _ = shutdown.Shutdown();
            }
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl State {
    fn new(transform: IMFTransform, codec: Option<ICodecAPI>, format: &Format, output: Output) -> Arc<Self> {
        Arc::new(Self {
            transform: Shared(transform),
            codec: codec.map(Shared),
            pending: Mutex::new(Pending::default()),
            changed: Condvar::new(),
            is_stopping: AtomicBool::new(false),
            has_failed: AtomicBool::new(false),
            dropped: AtomicU64::new(0),
            encoded: AtomicU64::new(0),
            delay_ms: AtomicU32::new(0),
            bits_per_second: AtomicU32::new(format.video_kbps * 1000),
            output,
        })
    }

    fn pending(&self) -> std::sync::MutexGuard<'_, Pending> {
        self.pending.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn set(&self, setting: &GUID, value: VARIANT) {
        if let Some(codec) = &self.codec {
            let _ = unsafe { codec.0.SetValue(setting, &value) };
        }
    }

    fn has_room(&self, is_async: bool, patience: Duration) -> bool {
        let is_full = |pending: &mut Pending| {
            if is_async { pending.credits == 0 } else { pending.waiting.len() >= MAX_WAITING }
        };
        let waited = self.changed.wait_timeout_while(self.pending(), patience, is_full);
        let (mut pending, _) = waited.unwrap_or_else(|poisoned| poisoned.into_inner());
        !is_full(&mut pending)
    }

    fn submit(&self, sample: IMFSample, time: i64, captured: Instant, is_async: bool) -> Result<()> {
        let mut pending = self.pending();
        pending.captured.push_back((time, captured));
        if !is_async {
            pending.waiting.push_back(Shared(sample));
            self.changed.notify_all();
            return Ok(());
        }
        pending.credits -= 1;
        drop(pending);
        unsafe { self.transform.0.ProcessInput(0, &sample, 0) }
    }

    /// Runs beside a hardware encoder, which says itself when it needs or has something.
    fn follow_events(&self, events: &Shared<IMFMediaEventGenerator>) {
        const NEEDS_INPUT: u32 = METransformNeedInput.0 as u32;
        const HAS_OUTPUT: u32 = METransformHaveOutput.0 as u32;
        while !self.is_stopping.load(Ordering::Relaxed) {
            let event = unsafe { events.0.GetEvent(MEDIA_EVENT_GENERATOR_GET_EVENT_FLAGS(0)).and_then(|event| event.GetType()) };
            let result = match event {
                Ok(NEEDS_INPUT) => {
                    self.pending().credits += 1;
                    self.changed.notify_all();
                    Ok(())
                }
                Ok(HAS_OUTPUT) => self.take_output().map(|_| ()),
                Ok(_) => Ok(()),
                Err(error) => Err(error),
            };
            if let Err(error) = result {
                self.fail(&error);
                return;
            }
        }
    }

    /// Runs beside the software encoder and does its work.
    fn encode_waiting(&self) {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        loop {
            let waiting = self.changed.wait_while(self.pending(), |pending| {
                pending.waiting.is_empty() && !self.is_stopping.load(Ordering::Relaxed)
            });
            let sample = waiting.unwrap_or_else(|poisoned| poisoned.into_inner()).waiting.pop_front();
            if self.is_stopping.load(Ordering::Relaxed) {
                return;
            }
            let Some(sample) = sample else { continue };
            self.changed.notify_all();
            let result = unsafe { self.transform.0.ProcessInput(0, &sample.0, 0) }.and_then(|()| {
                while self.take_output()? {}
                Ok(())
            });
            if let Err(error) = result {
                self.fail(&error);
                return;
            }
        }
    }

    fn fail(&self, error: &Error) {
        if !self.is_stopping.load(Ordering::Relaxed) {
            logs::error(LOG_SCOPE, &format!("video encoder stopped: {error}"));
            self.has_failed.store(true, Ordering::Relaxed);
        }
    }

    /// Fetches one finished picture. False when there is none.
    fn take_output(&self) -> Result<bool> {
        match process_output(&self.transform.0) {
            Ok(Some(sample)) => {
                self.deliver(&sample)?;
                Ok(true)
            }
            Ok(None) => Ok(false),
            Err(error) => Err(error),
        }
    }

    fn deliver(&self, sample: &IMFSample) -> Result<()> {
        let time = unsafe { sample.GetSampleTime()? };
        let captured = {
            let mut pending = self.pending();
            while pending.captured.front().is_some_and(|(other, _)| *other < time) {
                pending.captured.pop_front();
            }
            pending.captured.pop_front().map_or_else(Instant::now, |(_, captured)| captured)
        };
        self.encoded.fetch_add(1, Ordering::Relaxed);
        self.delay_ms.store(captured.elapsed().as_millis() as u32, Ordering::Relaxed);
        let data = bytes_of(sample)?;
        let is_key = is_keyframe(&data);
        let header = if is_key { ParameterSets::find(&data).or_else(|| self.header()) } else { None };
        (self.output)(EncodedPicture { data, is_key, header, time_ms: (time / 10_000) as u32, captured });
        Ok(())
    }

    /// For encoders that do not repeat the parameter sets in front of each keyframe.
    fn header(&self) -> Option<ParameterSets> {
        unsafe {
            let kind = self.transform.0.GetOutputCurrentType(0).ok()?;
            let mut header = vec![0; kind.GetBlobSize(&MF_MT_MPEG_SEQUENCE_HEADER).ok()? as usize];
            kind.GetBlob(&MF_MT_MPEG_SEQUENCE_HEADER, &mut header, None).ok()?;
            ParameterSets::find(&header)
        }
    }
}

/// Fetches one output sample from any transform. `None` when it needs more input first.
pub fn process_output(transform: &IMFTransform) -> Result<Option<IMFSample>> {
    unsafe {
        loop {
            let info = transform.GetOutputStreamInfo(0)?;
            let provides = (MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 | MFT_OUTPUT_STREAM_CAN_PROVIDE_SAMPLES.0) as u32;
            let sample = if info.dwFlags & provides == 0 {
                let sample = MFCreateSample()?;
                sample.AddBuffer(&MFCreateMemoryBuffer(info.cbSize.max(1 << 16))?)?;
                Some(sample)
            } else {
                None
            };
            let mut output = [MFT_OUTPUT_DATA_BUFFER { pSample: ManuallyDrop::new(sample), ..Default::default() }];
            let mut status = 0;
            let result = transform.ProcessOutput(0, &mut output, &mut status);
            let [mut output] = output;
            ManuallyDrop::drop(&mut output.pEvents);
            let sample = ManuallyDrop::take(&mut output.pSample);
            match result {
                Ok(()) => return Ok(sample),
                Err(error) if error.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => return Ok(None),
                Err(error) if error.code() == MF_E_TRANSFORM_STREAM_CHANGE => {
                    transform.SetOutputType(0, &transform.GetOutputAvailableType(0, 0)?, 0)?;
                }
                Err(error) => return Err(error),
            }
        }
    }
}

pub fn bytes_of(sample: &IMFSample) -> Result<Vec<u8>> {
    unsafe {
        let buffer = sample.ConvertToContiguousBuffer()?;
        let (mut data, mut length) = (std::ptr::null_mut(), 0);
        buffer.Lock(&mut data, None, Some(&mut length))?;
        let bytes = std::slice::from_raw_parts(data, length as usize).to_vec();
        buffer.Unlock()?;
        Ok(bytes)
    }
}

pub fn memory_sample(bytes: &[u8]) -> Result<IMFSample> {
    unsafe {
        let buffer = MFCreateMemoryBuffer(bytes.len() as u32)?;
        let mut data = std::ptr::null_mut();
        buffer.Lock(&mut data, None, None)?;
        data.copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
        buffer.Unlock()?;
        buffer.SetCurrentLength(bytes.len() as u32)?;
        let sample = MFCreateSample()?;
        sample.AddBuffer(&buffer)?;
        Ok(sample)
    }
}

/// The ones made for the card that draws come first: pictures reach them without a detour.
fn hardware_encoders(vendor: u32) -> Vec<(String, IMFActivate)> {
    let output = MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: MFVideoFormat_H264 };
    let flags = MFT_ENUM_FLAG_HARDWARE | MFT_ENUM_FLAG_SORTANDFILTER;
    let (mut list, mut count) = (std::ptr::null_mut(), 0);
    unsafe {
        if MFTEnumEx(MFT_CATEGORY_VIDEO_ENCODER, flags, None, Some(&output), &mut list, &mut count).is_err() {
            return Vec::new();
        }
        let mut found: Vec<IMFActivate> = (0..count as usize).filter_map(|index| list.add(index).read()).collect();
        let wanted = format!("VEN_{vendor:04X}");
        found.sort_by_key(|activate| {
            !text_of(activate, &MFT_ENUM_HARDWARE_VENDOR_ID_Attribute).is_ok_and(|text| text.eq_ignore_ascii_case(&wanted))
        });
        let encoders = found
            .into_iter()
            .map(|activate| (text_of(&activate, &MFT_FRIENDLY_NAME_Attribute).unwrap_or_default(), activate))
            .collect();
        CoTaskMemFree(Some(list.cast()));
        encoders
    }
}

fn text_of(activate: &IMFActivate, attribute: &GUID) -> Result<String> {
    let (mut raw, mut length) = (PWSTR::null(), 0);
    unsafe {
        activate.GetAllocatedString(attribute, &mut raw, &mut length)?;
        let text = raw.to_string().unwrap_or_default();
        CoTaskMemFree(Some(raw.0.cast()));
        Ok(text)
    }
}

const fn pair(high: u32, low: u32) -> u64 {
    (high as u64) << 32 | low as u64
}

fn video_type(subtype: &GUID, format: &Format) -> Result<IMFMediaType> {
    unsafe {
        let kind = MFCreateMediaType()?;
        kind.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        kind.SetGUID(&MF_MT_SUBTYPE, subtype)?;
        kind.SetUINT64(&MF_MT_FRAME_SIZE, pair(format.width, format.height))?;
        kind.SetUINT64(&MF_MT_FRAME_RATE, pair(format.fps, 1))?;
        kind.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pair(1, 1))?;
        kind.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
        kind.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
        kind.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?;
        kind.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32)?;
        kind.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32)?;
        Ok(kind)
    }
}

/// Constant bitrate, no pictures that wait for later ones, and one keyframe every two seconds.
fn configure(transform: &IMFTransform, format: &Format) -> Result<Option<ICodecAPI>> {
    let codec = transform.cast::<ICodecAPI>().ok();
    let bits = format.video_kbps * 1000;
    if let Some(codec) = &codec {
        let settings: [(&GUID, VARIANT); 6] = [
            (&CODECAPI_AVEncCommonRateControlMode, (eAVEncCommonRateControlMode_CBR.0 as u32).into()),
            (&CODECAPI_AVEncCommonMeanBitRate, bits.into()),
            (&CODECAPI_AVEncCommonBufferSize, bits.into()),
            (&CODECAPI_AVLowLatencyMode, true.into()),
            (&CODECAPI_AVEncMPVDefaultBPictureCount, 0_u32.into()),
            (&CODECAPI_AVEncMPVGOPSize, (KEYFRAME_SECONDS * format.fps).into()),
        ];
        for (setting, value) in settings {
            // Not every encoder knows every setting.
            let _ = unsafe { codec.SetValue(setting, &value) };
        }
    }
    unsafe {
        let output = video_type(&MFVideoFormat_H264, format)?;
        output.SetUINT32(&MF_MT_AVG_BITRATE, bits)?;
        output.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32)?;
        transform.SetOutputType(0, &output, 0)?;
        transform.SetInputType(0, &video_type(&MFVideoFormat_NV12, format)?, 0)?;
    }
    Ok(codec)
}

fn begin(transform: &IMFTransform) -> Result<()> {
    unsafe {
        transform.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
        transform.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)
    }
}

fn picture_pool(manager: &IMFDXGIDeviceManager, format: &Format) -> Result<IMFVideoSampleAllocatorEx> {
    let mut raw = std::ptr::null_mut();
    unsafe {
        MFCreateVideoSampleAllocatorEx(&IMFVideoSampleAllocatorEx::IID, &mut raw)?;
        let allocator = IMFVideoSampleAllocatorEx::from_raw(raw);
        allocator.SetDirectXManager(manager)?;
        let mut attributes = None;
        MFCreateAttributes(&mut attributes, 2)?;
        let attributes = attributes.expect("created attributes");
        attributes.SetUINT32(&MF_SA_D3D11_BINDFLAGS, D3D11_BIND_RENDER_TARGET.0 as u32)?;
        attributes.SetUINT32(&MF_SA_D3D11_USAGE, D3D11_USAGE_DEFAULT.0 as u32)?;
        allocator.InitializeSampleAllocatorEx(4, POOL_SIZE, &attributes, &video_type(&MFVideoFormat_NV12, format)?)?;
        Ok(allocator)
    }
}

fn texture_of(sample: &IMFSample) -> Result<(ID3D11Texture2D, u32)> {
    let mut raw = std::ptr::null_mut();
    unsafe {
        let buffer: IMFDXGIBuffer = sample.GetBufferByIndex(0)?.cast()?;
        buffer.GetResource(&ID3D11Texture2D::IID, &mut raw)?;
        Ok((ID3D11Texture2D::from_raw(raw), buffer.GetSubresourceIndex()?))
    }
}
