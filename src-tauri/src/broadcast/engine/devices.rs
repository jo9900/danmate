//! Sound devices, and the programs that are using them.

use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::{
    DEVICE_STATE_ACTIVE, EDataFlow, IAudioSessionControl2, IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator,
    MMDeviceEnumerator, eCapture, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, STGM_READ};
use windows::core::{Interface, Result};

#[derive(Clone, Debug, PartialEq)]
pub struct AudioDevice {
    pub id: String,
    pub name: String,
    /// Speakers and the like, captured as what they play.
    pub is_output: bool,
}

fn enumerator() -> Result<IMMDeviceEnumerator> {
    unsafe {
        // Fails when the thread already uses the other threading model, which is fine too.
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
    }
}

fn active(flow: EDataFlow) -> Result<Vec<IMMDevice>> {
    unsafe {
        let devices = enumerator()?.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
        (0..devices.GetCount()?).map(|index| devices.Item(index)).collect()
    }
}

/// Microphones, virtual sound cards and outputs that are plugged in and enabled.
pub fn audio_devices() -> Vec<AudioDevice> {
    [(eCapture, false), (eRender, true)]
        .into_iter()
        .flat_map(|(flow, is_output)| {
            active(flow).unwrap_or_default().into_iter().filter_map(move |device| describe(&device, is_output).ok())
        })
        .collect()
}

fn describe(device: &IMMDevice, is_output: bool) -> Result<AudioDevice> {
    unsafe {
        let id = device.GetId()?;
        let text = id.to_string().unwrap_or_default();
        CoTaskMemFree(Some(id.0.cast()));
        let name = device.OpenPropertyStore(STGM_READ)?.GetValue(&PKEY_Device_FriendlyName)?.to_string();
        Ok(AudioDevice { id: text, name, is_output })
    }
}

/// Processes with an open sound stream, even without a window.
pub fn sounding_processes() -> Vec<u32> {
    let sessions_of = |device: &IMMDevice| -> Result<Vec<u32>> {
        unsafe {
            let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
            let sessions = manager.GetSessionEnumerator()?;
            (0..sessions.GetCount()?)
                .map(|index| sessions.GetSession(index)?.cast::<IAudioSessionControl2>()?.GetProcessId())
                .collect()
        }
    };
    let mut ids: Vec<u32> =
        active(eRender).unwrap_or_default().iter().flat_map(|device| sessions_of(device).unwrap_or_default()).collect();
    // Zero is Windows' own notification sounds.
    ids.retain(|&id| id != 0);
    ids
}
