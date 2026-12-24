//! The graphics card: draws the captured picture into the one that is streamed and into the preview.

use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST, ID3DBlob,
};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_NV12, DXGI_FORMAT_R8_UNORM, DXGI_FORMAT_R8G8_UNORM, DXGI_FORMAT_R8G8B8A8_UNORM,
    DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    DXGI_MEMORY_SEGMENT_GROUP_LOCAL, DXGI_QUERY_VIDEO_MEMORY_INFO, IDXGIAdapter3, IDXGIDevice,
};
use windows::core::{Interface, PCSTR, Result, s};

/// Preview size. Small, because every picture travels to the interface.
pub const PREVIEW_WIDTH: u32 = 640;
pub const PREVIEW_HEIGHT: u32 = 360;
/// Lets streaming keep its pace while a game uses the whole card.
const GPU_PRIORITY: i32 = 7;

const SHADERS: &str = r"
Texture2D source : register(t0);
SamplerState smooth_sampler : register(s0);
cbuffer Shape : register(b0) { float2 used; float2 spread; float2 origin; float2 unused; };

struct Corner { float4 position : SV_Position; float2 at : TEXCOORD0; };

Corner cover(uint id : SV_VertexID) {
    Corner corner;
    corner.at = float2((id << 1) & 2, id & 2);
    corner.position = float4(corner.at * float2(2, -2) + float2(-1, 1), 0, 1);
    return corner;
}

// Colours come multiplied by their opacity, as the pictures of the widgets are stored.
float4 color_at(float2 at) {
    float2 middle = origin + at * used;
    float4 sum = source.Sample(smooth_sampler, middle + spread * float2(-1, -1))
        + source.Sample(smooth_sampler, middle + spread * float2(1, -1))
        + source.Sample(smooth_sampler, middle + spread * float2(-1, 1))
        + source.Sample(smooth_sampler, middle + spread * float2(1, 1));
    return sum / 4;
}

float4 color(Corner corner) : SV_Target { return color_at(corner.at); }

// BT.709, limited range.
float4 luma(Corner corner) : SV_Target {
    float4 color = color_at(corner.at);
    return float4(dot(color.rgb, float3(0.182586, 0.614231, 0.062007)) + 0.062745 * color.a, 0, 0, color.a);
}

float4 chroma(Corner corner) : SV_Target {
    float4 color = color_at(corner.at);
    float blue = dot(color.rgb, float3(-0.100644, -0.338572, 0.439216));
    float red = dot(color.rgb, float3(0.439216, -0.398942, -0.040274));
    return float4(float2(blue, red) + 0.501961 * color.a, 0, color.a);
}
";

const BLACK: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
const BLACK_LUMA: [f32; 4] = [16.0 / 255.0; 4];
const BLACK_CHROMA: [f32; 4] = [128.0 / 255.0; 4];

pub struct Graphics {
    pub device: ID3D11Device,
    pub context: ID3D11DeviceContext,
    pub adapter: String,
    /// PCI number of the card's maker.
    pub vendor: u32,
    pub is_hardware: bool,
}

impl Graphics {
    /// Falls back to the software renderer on machines without a graphics card.
    pub fn open() -> Result<Self> {
        let hardware = create_device(D3D_DRIVER_TYPE_HARDWARE, D3D11_CREATE_DEVICE_VIDEO_SUPPORT);
        let is_hardware = hardware.is_ok();
        let device = hardware.or_else(|_| create_device(D3D_DRIVER_TYPE_WARP, D3D11_CREATE_DEVICE_FLAG(0)))?;
        unsafe {
            // The encoder uses the same device on threads of its own.
            let _ = device.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
            let dxgi: IDXGIDevice = device.cast()?;
            let _ = dxgi.SetGPUThreadPriority(GPU_PRIORITY);
            let description = dxgi.GetAdapter()?.GetDesc()?;
            let adapter = String::from_utf16_lossy(&description.Description).trim_end_matches('\0').to_owned();
            let context = device.GetImmediateContext()?;
            Ok(Self { context, device, adapter, vendor: description.VendorId, is_hardware })
        }
    }

    /// Memory of the card that this program uses. A game needs the rest.
    pub fn memory_mb(&self) -> Option<u32> {
        let mut memory = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
        unsafe {
            let adapter: IDXGIAdapter3 = self.device.cast::<IDXGIDevice>().ok()?.GetAdapter().ok()?.cast().ok()?;
            adapter.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut memory).ok()?;
        }
        Some((memory.CurrentUsage >> 20) as u32)
    }

    pub fn texture(&self, format: DXGI_FORMAT, width: u32, height: u32, is_readable: bool) -> Result<ID3D11Texture2D> {
        let (usage, bind, access) = if is_readable {
            (D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0 as u32)
        } else {
            (D3D11_USAGE_DEFAULT, D3D11_BIND_RENDER_TARGET.0 as u32, 0)
        };
        self.create_texture(format, width, height, usage, bind, access)
    }

    fn create_texture(
        &self,
        format: DXGI_FORMAT,
        width: u32,
        height: u32,
        usage: D3D11_USAGE,
        bind: u32,
        access: u32,
    ) -> Result<ID3D11Texture2D> {
        let description = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: usage,
            BindFlags: bind,
            CPUAccessFlags: access,
            MiscFlags: 0,
        };
        let mut texture = None;
        unsafe { self.device.CreateTexture2D(&description, None, Some(&mut texture))? };
        Ok(texture.expect("a created texture"))
    }

    /// A transparent picture that is drawn into and then laid over the captured one.
    pub fn layer(&self, width: u32, height: u32) -> Result<ID3D11Texture2D> {
        let bind = D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE;
        self.create_texture(DXGI_FORMAT_B8G8R8A8_UNORM, width, height, D3D11_USAGE_DEFAULT, bind.0 as u32, 0)
    }

    /// Copies rows out of a readable texture. With `wait` off, `None` means that it is not ready yet.
    pub fn read(&self, texture: &ID3D11Texture2D, row: usize, rows: usize, wait: bool, out: &mut Vec<u8>) -> Result<bool> {
        const STILL_DRAWING: windows::core::HRESULT = windows::Win32::Graphics::Dxgi::DXGI_ERROR_WAS_STILL_DRAWING;
        let flags = if wait { 0 } else { D3D11_MAP_FLAG_DO_NOT_WAIT.0 as u32 };
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        unsafe {
            match self.context.Map(texture, 0, D3D11_MAP_READ, flags, Some(&mut mapped) ){
                Err(error) if error.code() == STILL_DRAWING => return Ok(false),
                other => other?,
            }
            for line in 0..rows {
                let start = mapped.pData.cast::<u8>().add(line * mapped.RowPitch as usize);
                out.extend_from_slice(std::slice::from_raw_parts(start, row));
            }
            self.context.Unmap(texture, 0);
        }
        Ok(true)
    }
}

fn create_device(driver: D3D_DRIVER_TYPE, extra: D3D11_CREATE_DEVICE_FLAG) -> Result<ID3D11Device> {
    let mut device = None;
    let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT | extra;
    unsafe {
        D3D11CreateDevice(None, driver, HMODULE::default(), flags, None, D3D11_SDK_VERSION, Some(&mut device), None, None)?;
    }
    Ok(device.expect("a created device"))
}

/// A captured picture. `width` and `height` are the used part of the texture.
pub struct Source<'a> {
    pub texture: &'a ID3D11Texture2D,
    pub width: u32,
    pub height: u32,
}

/// The widgets: a transparent picture and the parts of it that have something on them.
pub type Layer<'a> = (&'a ID3D11Texture2D, &'a [Area]);

/// Where a picture for the encoder goes: brightness and colour in separate planes.
pub struct Planes {
    luma: ID3D11RenderTargetView,
    chroma: ID3D11RenderTargetView,
    width: u32,
    height: u32,
}

impl Planes {
    /// Two textures of their own, which every card can read back.
    pub fn separate(graphics: &Graphics, width: u32, height: u32) -> Result<(Self, ID3D11Texture2D, ID3D11Texture2D)> {
        let luma = graphics.texture(DXGI_FORMAT_R8_UNORM, width, height, false)?;
        let chroma = graphics.texture(DXGI_FORMAT_R8G8_UNORM, width / 2, height / 2, false)?;
        let planes =
            Self { luma: view(graphics, &luma, None)?, chroma: view(graphics, &chroma, None)?, width, height };
        Ok((planes, luma, chroma))
    }

    /// The two planes of one NV12 texture, as hardware encoders take it.
    pub fn of_nv12(graphics: &Graphics, texture: &ID3D11Texture2D, slice: u32, width: u32, height: u32) -> Result<Self> {
        let plane = |format| {
            let description = D3D11_RENDER_TARGET_VIEW_DESC {
                Format: format,
                ViewDimension: D3D11_RTV_DIMENSION_TEXTURE2DARRAY,
                Anonymous: D3D11_RENDER_TARGET_VIEW_DESC_0 {
                    Texture2DArray: D3D11_TEX2D_ARRAY_RTV { MipSlice: 0, FirstArraySlice: slice, ArraySize: 1 },
                },
            };
            view(graphics, texture, Some(description))
        };
        Ok(Self { luma: plane(DXGI_FORMAT_R8_UNORM)?, chroma: plane(DXGI_FORMAT_R8G8_UNORM)?, width, height })
    }

    /// Whether this card can draw into NV12 at all.
    pub fn supports_nv12(graphics: &Graphics) -> bool {
        let wanted = D3D11_FORMAT_SUPPORT_RENDER_TARGET.0 as u32;
        graphics.is_hardware
            && unsafe { graphics.device.CheckFormatSupport(DXGI_FORMAT_NV12) }.is_ok_and(|support| support & wanted != 0)
    }
}

fn view(
    graphics: &Graphics,
    texture: &ID3D11Texture2D,
    description: Option<D3D11_RENDER_TARGET_VIEW_DESC>,
) -> Result<ID3D11RenderTargetView> {
    let mut view = None;
    let description = description.as_ref().map(std::ptr::from_ref);
    unsafe { graphics.device.CreateRenderTargetView(texture, description, Some(&mut view))? };
    Ok(view.expect("a created view"))
}

pub struct Painter {
    cover: ID3D11VertexShader,
    color: ID3D11PixelShader,
    luma: ID3D11PixelShader,
    chroma: ID3D11PixelShader,
    sampler: ID3D11SamplerState,
    shape: ID3D11Buffer,
    /// Lets what is below show through.
    over: ID3D11BlendState,
}

impl Painter {
    pub fn new(graphics: &Graphics) -> Result<Self> {
        let device = &graphics.device;
        let pixel_shader = |name| -> Result<ID3D11PixelShader> {
            let mut shader = None;
            unsafe { device.CreatePixelShader(&compile(name, s!("ps_5_0"))?, None, Some(&mut shader))? };
            Ok(shader.expect("a created shader"))
        };
        let (mut cover, mut sampler, mut shape, mut over) = (None, None, None, None);
        unsafe {
            device.CreateVertexShader(&compile(s!("cover"), s!("vs_5_0"))?, None, Some(&mut cover))?;
            let smooth = D3D11_SAMPLER_DESC {
                Filter: D3D11_FILTER_MIN_MAG_LINEAR_MIP_POINT,
                AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                MaxLOD: f32::MAX,
                ..Default::default()
            };
            device.CreateSamplerState(&smooth, Some(&mut sampler))?;
            let buffer = D3D11_BUFFER_DESC {
                ByteWidth: size_of::<[f32; 8]>() as u32,
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                ..Default::default()
            };
            device.CreateBuffer(&buffer, None, Some(&mut shape))?;
            let mut blending = D3D11_BLEND_DESC::default();
            blending.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: D3D11_BLEND_ONE,
                DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOp: D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: D3D11_BLEND_ONE,
                DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOpAlpha: D3D11_BLEND_OP_ADD,
                RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
            };
            device.CreateBlendState(&blending, Some(&mut over))?;
        }
        Ok(Self {
            cover: cover.expect("a created shader"),
            color: pixel_shader(s!("color"))?,
            luma: pixel_shader(s!("luma"))?,
            chroma: pixel_shader(s!("chroma"))?,
            sampler: sampler.expect("a created sampler"),
            shape: shape.expect("a created buffer"),
            over: over.expect("a created blend state"),
        })
    }

    /// Fills the planes with the source in its own shape on black, and the widgets on top.
    pub fn paint(
        &self,
        graphics: &Graphics,
        source: Option<&Source<'_>>,
        layer: Option<Layer<'_>>,
        planes: &Planes,
    ) -> Result<()> {
        let context = &graphics.context;
        unsafe {
            context.ClearRenderTargetView(&planes.luma, &BLACK_LUMA);
            context.ClearRenderTargetView(&planes.chroma, &BLACK_CHROMA);
        }
        self.paint_all(graphics, source, layer, (planes.width, planes.height), |area| {
            self.draw(context, &planes.luma, &self.luma, area);
            self.draw(context, &planes.chroma, &self.chroma, area.halved());
        })
    }

    fn paint_color(
        &self,
        graphics: &Graphics,
        source: Option<&Source<'_>>,
        layer: Option<Layer<'_>>,
        target: &ID3D11RenderTargetView,
    ) -> Result<()> {
        unsafe { graphics.context.ClearRenderTargetView(target, &BLACK) };
        self.paint_all(graphics, source, layer, (PREVIEW_WIDTH, PREVIEW_HEIGHT), |area| {
            self.draw(&graphics.context, target, &self.color, area);
        })
    }

    fn paint_all(
        &self,
        graphics: &Graphics,
        source: Option<&Source<'_>>,
        layer: Option<Layer<'_>>,
        (width, height): (u32, u32),
        draw: impl Fn(Area),
    ) -> Result<()> {
        let context = &graphics.context;
        // Also for the captured picture: edges and corners of windows can be transparent.
        unsafe { context.OMSetBlendState(&self.over, None, u32::MAX) };
        if let Some(source) = source {
            let area = fit(source.width, source.height, width, height);
            let whole = Area { left: 0, top: 0, width: source.width, height: source.height };
            self.prepare(graphics, source.texture, whole, area.width)?;
            draw(area);
        }
        if let Some((texture, areas)) = layer {
            let (layer_width, layer_height) = size_of_texture(texture);
            for area in areas {
                let target = area.scaled((layer_width, layer_height), (width, height));
                self.prepare(graphics, texture, *area, target.width)?;
                draw(target);
            }
        }
        self.release(context);
        Ok(())
    }

    /// Points the shaders at one part of a texture.
    fn prepare(&self, graphics: &Graphics, texture: &ID3D11Texture2D, part: Area, target_width: u32) -> Result<()> {
        let mut picture = None;
        unsafe { graphics.device.CreateShaderResourceView(texture, None, Some(&mut picture))? };
        let (width, height) = size_of_texture(texture);
        let (width, height) = (width as f32, height as f32);
        // Shrinking to less than half skips source pixels unless the samples spread out.
        let ratio = part.width as f32 / target_width as f32;
        let spread = if ratio > 2.0 { ratio / 4.0 } else { 0.0 };
        let shape: [f32; 8] = [
            part.width as f32 / width,
            part.height as f32 / height,
            spread / width,
            spread / height,
            part.left as f32 / width,
            part.top as f32 / height,
            0.0,
            0.0,
        ];
        let context = &graphics.context;
        unsafe {
            context.UpdateSubresource(&self.shape, 0, None, shape.as_ptr().cast(), 0, 0);
            context.IASetInputLayout(None);
            context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            context.VSSetShader(&self.cover, None);
            context.PSSetConstantBuffers(0, Some(&[Some(self.shape.clone())]));
            context.PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
            context.PSSetShaderResources(0, Some(&[picture]));
        }
        Ok(())
    }

    fn draw(&self, context: &ID3D11DeviceContext, target: &ID3D11RenderTargetView, shader: &ID3D11PixelShader, area: Area) {
        let viewport = D3D11_VIEWPORT {
            TopLeftX: area.left as f32,
            TopLeftY: area.top as f32,
            Width: area.width as f32,
            Height: area.height as f32,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        };
        unsafe {
            context.OMSetRenderTargets(Some(&[Some(target.clone())]), None);
            context.RSSetViewports(Some(&[viewport]));
            context.PSSetShader(shader, None);
            context.Draw(3, 0);
        }
    }

    fn release(&self, context: &ID3D11DeviceContext) {
        unsafe {
            context.OMSetBlendState(None, None, u32::MAX);
            context.OMSetRenderTargets(None, None);
            context.PSSetShaderResources(0, Some(&[None]));
            context.Flush();
        }
    }
}

/// The small picture for the interface, drawn from the same source with the same shape rules.
pub struct Preview {
    target: ID3D11Texture2D,
    view: ID3D11RenderTargetView,
    copy: ID3D11Texture2D,
    is_waiting: bool,
}

impl Preview {
    pub fn new(graphics: &Graphics) -> Result<Self> {
        let create = |readable| graphics.texture(DXGI_FORMAT_R8G8B8A8_UNORM, PREVIEW_WIDTH, PREVIEW_HEIGHT, readable);
        let target = create(false)?;
        Ok(Self { view: view(graphics, &target, None)?, target, copy: create(true)?, is_waiting: false })
    }

    /// Hands back the picture drawn last time and draws the next one, so nothing waits for the card.
    pub fn next(
        &mut self,
        graphics: &Graphics,
        painter: &Painter,
        source: Option<&Source<'_>>,
        layer: Option<Layer<'_>>,
    ) -> Result<Option<Vec<u8>>> {
        let mut pixels = Vec::new();
        if self.is_waiting {
            pixels.reserve((PREVIEW_WIDTH * PREVIEW_HEIGHT * 4) as usize);
            if !graphics.read(&self.copy, PREVIEW_WIDTH as usize * 4, PREVIEW_HEIGHT as usize, false, &mut pixels)? {
                return Ok(None);
            }
        }
        painter.paint_color(graphics, source, layer, &self.view)?;
        unsafe { graphics.context.CopyResource(&self.copy, &self.target) };
        self.is_waiting = true;
        Ok((!pixels.is_empty()).then_some(pixels))
    }
}

fn size_of_texture(texture: &ID3D11Texture2D) -> (u32, u32) {
    let mut description = D3D11_TEXTURE2D_DESC::default();
    unsafe { texture.GetDesc(&mut description) };
    (description.Width, description.Height)
}

fn compile(entry: PCSTR, model: PCSTR) -> Result<Vec<u8>> {
    let mut code: Option<ID3DBlob> = None;
    unsafe {
        D3DCompile(SHADERS.as_ptr().cast(), SHADERS.len(), None, None, None, entry, model, 0, 0, &mut code, None)?;
        let code = code.expect("compiled code");
        Ok(std::slice::from_raw_parts(code.GetBufferPointer().cast(), code.GetBufferSize()).to_vec())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub left: u32,
    pub top: u32,
    pub width: u32,
    pub height: u32,
}

impl Area {
    fn halved(self) -> Self {
        Self { left: self.left / 2, top: self.top / 2, width: self.width / 2, height: self.height / 2 }
    }

    /// The same part of a picture with another size.
    fn scaled(self, from: (u32, u32), to: (u32, u32)) -> Self {
        let across = |length: u32| ((length * to.0 + from.0 / 2) / from.0) & !1;
        let down = |length: u32| ((length * to.1 + from.1 / 2) / from.1) & !1;
        Self {
            left: across(self.left),
            top: down(self.top),
            width: across(self.width).max(2),
            height: down(self.height).max(2),
        }
    }
}

/// The largest centred area with the source's shape. Edges are even, as the colour plane needs.
fn fit(width: u32, height: u32, into_width: u32, into_height: u32) -> Area {
    let scale = f64::min(f64::from(into_width) / f64::from(width), f64::from(into_height) / f64::from(height));
    let even = |length: u32, limit: u32| (((f64::from(length) * scale).round() as u32) & !1).clamp(2, limit);
    let (width, height) = (even(width, into_width), even(height, into_height));
    Area { left: ((into_width - width) / 2) & !1, top: ((into_height - height) / 2) & !1, width, height }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_shape_fills_the_picture() {
        assert_eq!(fit(2560, 1440, 1920, 1080), Area { left: 0, top: 0, width: 1920, height: 1080 });
    }

    #[test]
    fn other_shapes_are_centred() {
        assert_eq!(fit(1024, 768, 1920, 1080), Area { left: 240, top: 0, width: 1440, height: 1080 });
        let wide = fit(3440, 1440, 1920, 1080);
        assert_eq!((wide.left, wide.width), (0, 1920));
        assert!(wide.top.abs_diff(1080 - wide.top - wide.height) <= 2);
    }
}
