//! Reads picture files: PNG, JPEG, WebP, BMP and the first frame of a GIF.

use std::path::Path;

use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICBitmapFrameDecode, IWICBitmapSource, IWICImagingFactory,
    WICBitmapCacheOnLoad, WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom, WICBitmapTransformFlipHorizontal,
    WICBitmapTransformFlipVertical, WICBitmapTransformOptions, WICBitmapTransformRotate0, WICBitmapTransformRotate90,
    WICBitmapTransformRotate180, WICBitmapTransformRotate270, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PropVariantToUInt16};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::core::{HSTRING, Interface, Result, w};

/// Larger pictures are made smaller while they are read, to save memory on the graphics card.
const LONGEST_EDGE: u32 = 2560;

/// Blue, green, red and opacity of every pixel. The colours are multiplied by the opacity.
pub struct Pixels {
    pub colors: Vec<u8>,
    pub size: (u32, u32),
}

/// Reads a picture and turns it the right way up.
pub fn read(path: &Path) -> Result<Pixels> {
    unsafe {
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let path = HSTRING::from(path);
        let decoder = factory.CreateDecoderFromFilename(&path, None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
        let frame = decoder.GetFrame(0)?;
        let turn = turn_of(&frame);

        let (mut width, mut height) = (0, 0);
        frame.GetSize(&mut width, &mut height)?;
        let mut picture: IWICBitmapSource = frame.cast()?;
        let longest = width.max(height);
        if longest > LONGEST_EDGE {
            let shrink = |length: u32| (u64::from(length) * u64::from(LONGEST_EDGE) / u64::from(longest)).max(1) as u32;
            let scaler = factory.CreateBitmapScaler()?;
            scaler.Initialize(&picture, shrink(width), shrink(height), WICBitmapInterpolationModeFant)?;
            picture = scaler.cast()?;
        }
        let converter = factory.CreateFormatConverter()?;
        converter.Initialize(
            &picture,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;
        picture = converter.cast()?;
        if turn != WICBitmapTransformRotate0 {
            // Turning asks for pixels out of order, which is slow without a copy in memory.
            let copy = factory.CreateBitmapFromSource(&picture, WICBitmapCacheOnLoad)?;
            let turner = factory.CreateBitmapFlipRotator()?;
            turner.Initialize(&copy, turn)?;
            picture = turner.cast()?;
        }
        picture.GetSize(&mut width, &mut height)?;
        let mut colors = vec![0; width as usize * height as usize * 4];
        picture.CopyPixels(std::ptr::null(), width * 4, &mut colors)?;
        Ok(Pixels { colors, size: (width, height) })
    }
}

/// Phones store photos as they were held and note how to turn them.
fn turn_of(frame: &IWICBitmapFrameDecode) -> WICBitmapTransformOptions {
    let noted = || unsafe {
        let mut value = PROPVARIANT::default();
        let notes = frame.GetMetadataQueryReader()?;
        notes.GetMetadataByName(w!("/app1/ifd/{ushort=274}"), &mut value)?;
        PropVariantToUInt16(&value)
    };
    match noted().unwrap_or(1) {
        2 => WICBitmapTransformFlipHorizontal,
        3 => WICBitmapTransformRotate180,
        4 => WICBitmapTransformFlipVertical,
        5 => WICBitmapTransformOptions(WICBitmapTransformRotate270.0 | WICBitmapTransformFlipHorizontal.0),
        6 => WICBitmapTransformRotate90,
        7 => WICBitmapTransformOptions(WICBitmapTransformRotate90.0 | WICBitmapTransformFlipHorizontal.0),
        8 => WICBitmapTransformRotate270,
        _ => WICBitmapTransformRotate0,
    }
}
