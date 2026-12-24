//! Captures the sound of one program or one device on a thread of its own.

use std::mem::ManuallyDrop;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::thread::JoinHandle;
use std::time::Duration;

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
    AUDCLNT_STREAMFLAGS_EVENTCALLBACK, AUDCLNT_STREAMFLAGS_LOOPBACK, AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
    AUDIOCLIENT_ACTIVATION_PARAMS, AUDIOCLIENT_ACTIVATION_PARAMS_0, AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
    AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS, ActivateAudioInterfaceAsync, IActivateAudioInterfaceAsyncOperation,
    IActivateAudioInterfaceCompletionHandler, IActivateAudioInterfaceCompletionHandler_Impl, IAudioCaptureClient,
    IAudioClient, IMMDeviceEnumerator, MMDeviceEnumerator, PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
    VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, WAVEFORMATEX,
};
use windows::Win32::Media::Multimedia::WAVE_FORMAT_IEEE_FLOAT;
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0};
use windows::Win32::System::Com::{BLOB, CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
use windows::Win32::System::Threading::{AvSetMmThreadCharacteristicsW, CreateEventW, WaitForSingleObject};
use windows::Win32::System::Variant::VT_BLOB;
use windows::core::{Error, HSTRING, IUnknown, Interface, Ref, Result, implement, w};

use super::devices::AudioDevice;
use crate::broadcast::mixing::{CHANNELS, SAMPLE_RATE, SourceBuffer};
use crate::logs;

const LOG_SCOPE: &str = "broadcast";

/// 200 ms in units of 100 ns: room for a thread that is held up.
const DEVICE_BUFFER: i64 = 2_000_000;
/// A silent app never signals, so waiting has a limit.
const WAIT_MS: u32 = 100;
const ACTIVATION_LIMIT: Duration = Duration::from_secs(5);

#[derive(Clone, Debug, PartialEq)]
pub enum AudioInput {
    /// A process and everything it started.
    Program(u32),
    /// A microphone, a virtual sound card or an output.
    Device(AudioDevice),
}

/// Runs until dropped.
pub struct AudioCapture {
    pub buffer: Arc<Mutex<SourceBuffer>>,
    stopping: Arc<AtomicBool>,
    failure: Arc<Mutex<Option<Error>>>,
    thread: Option<JoinHandle<()>>,
}

impl AudioCapture {
    /// Returns once sound is being captured, or with the reason why not.
    pub fn start(input: AudioInput) -> Result<Self> {
        let buffer = Arc::new(Mutex::new(SourceBuffer::default()));
        let stopping = Arc::new(AtomicBool::new(false));
        let failure = Arc::new(Mutex::new(None));
        let (ready, started) = mpsc::channel();
        let thread = std::thread::spawn({
            let (buffer, stopping, failure) = (buffer.clone(), stopping.clone(), failure.clone());
            move || {
                let stream = Stream::open(&input);
                let _ = ready.send(stream.as_ref().map(|_| ()).map_err(Error::clone));
                let Ok(stream) = stream else { return };
                if let Err(error) = stream.run(&buffer, &stopping) {
                    *failure.lock().unwrap_or_else(PoisonError::into_inner) = Some(error);
                }
            }
        });
        let capture = Self { buffer, stopping, failure, thread: Some(thread) };
        started.recv().unwrap_or_else(|_| Err(Error::from_thread()))?;
        Ok(capture)
    }

    /// Why the stream ended by itself, for example an unplugged microphone.
    pub fn failure(&self) -> Option<Error> {
        self.failure.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

impl Drop for AudioCapture {
    fn drop(&mut self) {
        self.stopping.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Stream {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    due: HANDLE,
}

impl Stream {
    fn open(input: &AudioInput) -> Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            put_sound_first();
            let (client, extra_flags) = match input {
                AudioInput::Program(id) => (activate_program(*id)?, AUDCLNT_STREAMFLAGS_LOOPBACK),
                AudioInput::Device(device) => {
                    (activate_device(device)?, if device.is_output { AUDCLNT_STREAMFLAGS_LOOPBACK } else { 0 })
                }
            };
            let flags = extra_flags
                | AUDCLNT_STREAMFLAGS_EVENTCALLBACK
                | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
                | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, DEVICE_BUFFER, 0, &float_format(), None)?;
            let due = CreateEventW(None, false, false, None)?;
            client.SetEventHandle(due)?;
            let capture = client.GetService()?;
            client.Start()?;
            Ok(Self { client, capture, due })
        }
    }

    fn run(&self, buffer: &Mutex<SourceBuffer>, stopping: &AtomicBool) -> Result<()> {
        while !stopping.load(Ordering::Relaxed) {
            unsafe { WaitForSingleObject(self.due, WAIT_MS) };
            self.fetch(buffer)?;
        }
        Ok(())
    }

    fn fetch(&self, buffer: &Mutex<SourceBuffer>) -> Result<()> {
        unsafe {
            while self.capture.GetNextPacketSize()? > 0 {
                let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0, 0);
                self.capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
                let count = frames as usize * CHANNELS;
                if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 {
                    buffer.lock().unwrap_or_else(PoisonError::into_inner).write_silence(count);
                } else {
                    buffer.lock().unwrap_or_else(PoisonError::into_inner).write(std::slice::from_raw_parts(data.cast(), count));
                }
                self.capture.ReleaseBuffer(frames)?;
            }
        }
        Ok(())
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        unsafe {
            let _ = self.client.Stop();
            let _ = CloseHandle(self.due);
        }
    }
}

/// Keeps the calling thread on time while a game uses the whole processor. Ends with the thread.
pub fn put_sound_first() {
    let mut task = 0;
    if let Err(error) = unsafe { AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut task) } {
        logs::warn(LOG_SCOPE, &format!("sound runs without priority: {error}"));
    }
}

fn float_format() -> WAVEFORMATEX {
    let block = (CHANNELS * size_of::<f32>()) as u16;
    WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_IEEE_FLOAT as u16,
        nChannels: CHANNELS as u16,
        nSamplesPerSec: SAMPLE_RATE as u32,
        nAvgBytesPerSec: SAMPLE_RATE as u32 * u32::from(block),
        nBlockAlign: block,
        wBitsPerSample: 32,
        cbSize: 0,
    }
}

fn activate_device(device: &AudioDevice) -> Result<IAudioClient> {
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        devices.GetDevice(&HSTRING::from(&device.id))?.Activate(CLSCTX_ALL, None)
    }
}

fn activate_program(process_id: u32) -> Result<IAudioClient> {
    let mut target = AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                TargetProcessId: process_id,
                ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
            },
        },
    };
    // Never dropped: clearing it would free `target`, which lives on the stack.
    let params = ManuallyDrop::new(PROPVARIANT {
        Anonymous: PROPVARIANT_0 {
            Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 {
                vt: VT_BLOB,
                Anonymous: PROPVARIANT_0_0_0 {
                    blob: BLOB {
                        cbSize: size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32,
                        pBlobData: (&raw mut target).cast(),
                    },
                },
                ..Default::default()
            }),
        },
    });
    let (done, finished) = mpsc::channel();
    let handler: IActivateAudioInterfaceCompletionHandler = Activation(done).into();
    unsafe {
        let operation = ActivateAudioInterfaceAsync(
            VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
            &IAudioClient::IID,
            Some(&raw const *params),
            &handler,
        )?;
        if finished.recv_timeout(ACTIVATION_LIMIT).is_err() {
            return Err(windows::Win32::Foundation::ERROR_TIMEOUT.into());
        }
        let mut status = windows::core::HRESULT(0);
        let mut client: Option<IUnknown> = None;
        operation.GetActivateResult(&mut status, &mut client)?;
        status.ok()?;
        client.ok_or_else(Error::from_thread)?.cast()
    }
}

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Activation(mpsc::Sender<()>);

impl IActivateAudioInterfaceCompletionHandler_Impl for Activation_Impl {
    fn ActivateCompleted(&self, _operation: Ref<IActivateAudioInterfaceAsyncOperation>) -> Result<()> {
        let _ = self.0.send(());
        Ok(())
    }
}
