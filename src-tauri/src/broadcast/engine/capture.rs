//! Captures one window or one screen through the system.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows::Foundation::TypedEventHandler;
use windows::Graphics::Capture::{
    Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession,
};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::Graphics::Gdi::HMONITOR;
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::Win32::System::WinRT::Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::core::{Interface, Result, factory};

use super::graphics::Graphics;

const BUFFERS: i32 = 3;
const FORMAT: DirectXPixelFormat = DirectXPixelFormat::B8G8R8A8UIntNormalized;
/// Older than this, the clock comparison is not believed.
const MAX_AGE: Duration = Duration::from_millis(500);

/// A system handle as a number, so it can move between threads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    Window(isize),
    Screen(isize),
}

/// The latest picture of the target. With a window, nothing else on the screen is ever read.
pub struct Capture {
    device: IDirect3DDevice,
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    /// Tells when the window closes, for as long as it is kept.
    _item: GraphicsCaptureItem,
    size: SizeInt32,
    latest: Option<Direct3D11CaptureFrame>,
    is_closed: Arc<AtomicBool>,
}

impl Capture {
    pub fn start(graphics: &Graphics, target: Target) -> Result<Self> {
        unsafe {
            let interop = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
            let item: GraphicsCaptureItem = match target {
                Target::Window(handle) => interop.CreateForWindow(HWND(handle as *mut _))?,
                Target::Screen(handle) => interop.CreateForMonitor(HMONITOR(handle as *mut _))?,
            };
            let device: IDirect3DDevice =
                CreateDirect3D11DeviceFromDXGIDevice(&graphics.device.cast::<IDXGIDevice>()?)?.cast()?;
            let size = item.Size()?;
            let size = SizeInt32 { Width: size.Width.max(1), Height: size.Height.max(1) };
            let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&device, FORMAT, BUFFERS, size)?;
            let session = pool.CreateCaptureSession(&item)?;
            let is_closed = Arc::new(AtomicBool::new(false));
            let closed = is_closed.clone();
            item.Closed(&TypedEventHandler::new(move |_, _| {
                closed.store(true, Ordering::Relaxed);
                Ok(())
            }))?;
            // Hides the coloured frame around the window. Older Windows 10 versions cannot.
            let _ = session.SetIsBorderRequired(false);
            session.StartCapture()?;
            Ok(Self { device, pool, session, _item: item, size, latest: None, is_closed })
        }
    }

    pub fn is_closed(&self) -> bool {
        self.is_closed.load(Ordering::Relaxed)
    }

    /// Moves on to the newest picture. Returns when it appeared on the screen, if there was one.
    pub fn refresh(&mut self) -> Result<Option<Instant>> {
        let mut is_new = false;
        while let Ok(frame) = self.pool.TryGetNextFrame() {
            if let Some(old) = self.latest.replace(frame) {
                old.Close()?;
            }
            is_new = true;
        }
        let Some(latest) = self.latest.as_ref().filter(|_| is_new) else { return Ok(None) };
        let shown = moment(latest.SystemRelativeTime()?.Duration);
        let size = latest.ContentSize()?;
        if size != self.size && size.Width > 0 && size.Height > 0 {
            self.size = size;
            self.pool.Recreate(&self.device, FORMAT, BUFFERS, size)?;
        }
        Ok(Some(shown))
    }

    /// The newest picture and the size of its used part.
    pub fn picture(&self) -> Result<Option<(ID3D11Texture2D, u32, u32)>> {
        let Some(frame) = &self.latest else { return Ok(None) };
        let access: IDirect3DDxgiInterfaceAccess = frame.Surface()?.cast()?;
        let texture: ID3D11Texture2D = unsafe { access.GetInterface()? };
        // Right after a resize the texture still has the old size.
        let (size, actual) = (frame.ContentSize()?, unsafe {
            let mut description = Default::default();
            texture.GetDesc(&mut description);
            description
        });
        let width = (size.Width.max(1) as u32).min(actual.Width);
        let height = (size.Height.max(1) as u32).min(actual.Height);
        Ok(Some((texture, width, height)))
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}

/// Converts a system time in units of 100 ns.
fn moment(system_time: i64) -> Instant {
    let (mut counter, mut frequency) = (0, 0);
    unsafe {
        let _ = QueryPerformanceCounter(&mut counter);
        let _ = QueryPerformanceFrequency(&mut frequency);
    }
    let now = Instant::now();
    let counter = i128::from(counter) * 10_000_000 / i128::from(frequency.max(1));
    let age = Duration::from_nanos(u64::try_from((counter - i128::from(system_time)) * 100).unwrap_or(0));
    now.checked_sub(age.min(MAX_AGE)).unwrap_or(now)
}
