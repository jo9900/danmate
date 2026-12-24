//! The graphics card: draws the parts of a scene into the picture that is streamed and into the preview.

use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST, ID3DBlob,
};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_NV12, DXGI_FORMAT_R8_UNORM, DXGI_FORMAT_R8G8_UNORM,
    DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    DXGI_MEMORY_SEGMENT_GROUP_LOCAL, DXGI_QUERY_VIDEO_MEMORY_INFO, IDXGIAdapter3, IDXGIDevice,
};
use windows::core::{Interface, PCSTR, Result, s};

use crate::broadcast::scene::Place;

/// Lets streaming keep its pace while a game uses the whole card.
const GPU_PRIORITY: i32 = 7;

const SHADERS: &str = r"
Texture2D source : register(t0);
SamplerState smooth_sampler : register(s0);
cbuffer Shape : register(b0) { float2 used; float2 spread; float2 origin; float opacity; float unused; };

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
    return sum / 4 * opacity;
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
        self.create_texture(&D3D11_TEXTURE2D_DESC {
            Format: format,
            Usage: usage,
            BindFlags: bind,
            CPUAccessFlags: access,
            ..plain(width, height)
        })
    }

    fn create_texture(&self, description: &D3D11_TEXTURE2D_DESC) -> Result<ID3D11Texture2D> {
        let mut texture = None;
        unsafe { self.device.CreateTexture2D(description, None, Some(&mut texture))? };
        Ok(texture.expect("a created texture"))
    }

    /// A transparent picture that is drawn into and then used as a part of a scene.
    pub fn layer(&self, width: u32, height: u32) -> Result<ID3D11Texture2D> {
        self.create_texture(&plain(width, height))
    }

    /// A picture from memory (BGRA, colours multiplied by opacity) that stays sharp at any smaller size.
    pub fn still(&self, pixels: &[u8], width: u32, height: u32) -> Result<ID3D11Texture2D> {
        let texture = self.create_texture(&D3D11_TEXTURE2D_DESC {
            MipLevels: 0,
            MiscFlags: D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32,
            ..plain(width, height)
        })?;
        let mut view = None;
        unsafe {
            self.context.UpdateSubresource(&texture, 0, None, pixels.as_ptr().cast(), width * 4, 0);
            self.device.CreateShaderResourceView(&texture, None, Some(&mut view))?;
            self.context.GenerateMips(&view.expect("a created view"));
        }
        Ok(texture)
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

fn plain(width: u32, height: u32) -> D3D11_TEXTURE2D_DESC {
    D3D11_TEXTURE2D_DESC {
        Width: width,
        Height: height,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).0 as u32,
        CPUAccessFlags: 0,
        MiscFlags: 0,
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

/// One part of the finished picture.
pub struct Piece {
    pub texture: ID3D11Texture2D,
    /// The used part of the texture, from its upper left corner.
    pub size: (u32, u32),
    pub place: Place,
    pub opacity: f32,
}

/// Where a finished picture goes: brightness and colour in separate planes.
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
                Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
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

    /// Fills the planes with the pieces on black, the first one at the back.
    pub fn paint(&self, graphics: &Graphics, pieces: &[Piece], planes: &Planes) -> Result<()> {
        let context = &graphics.context;
        unsafe {
            context.ClearRenderTargetView(&planes.luma, &BLACK_LUMA);
            context.ClearRenderTargetView(&planes.chroma, &BLACK_CHROMA);
        }
        self.paint_all(graphics, pieces, (planes.width, planes.height), |area| {
            self.draw(context, &planes.luma, &self.luma, area);
            self.draw(context, &planes.chroma, &self.chroma, area.halved());
        })
    }

    /// Keeps what the pieces look like at this moment.
    pub fn snapshot(&self, graphics: &Graphics, pieces: &[Piece], size: (u32, u32)) -> Result<ID3D11Texture2D> {
        let texture = graphics.layer(size.0, size.1)?;
        let target = view(graphics, &texture, None)?;
        unsafe { graphics.context.ClearRenderTargetView(&target, &BLACK) };
        self.paint_all(graphics, pieces, size, |area| self.draw(&graphics.context, &target, &self.color, area))?;
        Ok(texture)
    }

    fn paint_all(
        &self,
        graphics: &Graphics,
        pieces: &[Piece],
        (width, height): (u32, u32),
        draw: impl Fn(Area),
    ) -> Result<()> {
        let context = &graphics.context;
        // Also for captured pictures: edges and corners of windows can be transparent.
        unsafe { context.OMSetBlendState(&self.over, None, u32::MAX) };
        for piece in pieces {
            let area = Area::of(piece.place, width, height);
            self.prepare(graphics, piece, area.width)?;
            draw(area);
        }
        self.release(context);
        Ok(())
    }

    /// Points the shaders at one piece.
    fn prepare(&self, graphics: &Graphics, piece: &Piece, target_width: u32) -> Result<()> {
        let mut picture = None;
        unsafe { graphics.device.CreateShaderResourceView(&piece.texture, None, Some(&mut picture))? };
        let description = describe(&piece.texture);
        let (width, height) = (description.Width as f32, description.Height as f32);
        // Shrinking to less than half skips pixels unless the samples spread out or smaller copies exist.
        let ratio = piece.size.0 as f32 / target_width as f32;
        let spread = if ratio > 2.0 && description.MipLevels == 1 { ratio / 4.0 } else { 0.0 };
        let shape: [f32; 8] = [
            piece.size.0 as f32 / width,
            piece.size.1 as f32 / height,
            spread / width,
            spread / height,
            0.0,
            0.0,
            piece.opacity,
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

/// The picture for the interface, in the size it is shown there: brightness, then colour, as in NV12.
pub struct Preview {
    planes: Planes,
    luma: [ID3D11Texture2D; 2],
    chroma: [ID3D11Texture2D; 2],
    is_waiting: bool,
}

impl Preview {
    pub fn new(graphics: &Graphics, (width, height): (u32, u32)) -> Result<Self> {
        let (planes, luma, chroma) = Planes::separate(graphics, width, height)?;
        let luma = [luma, graphics.texture(DXGI_FORMAT_R8_UNORM, width, height, true)?];
        let chroma = [chroma, graphics.texture(DXGI_FORMAT_R8G8_UNORM, width / 2, height / 2, true)?];
        Ok(Self { planes, luma, chroma, is_waiting: false })
    }

    pub fn size(&self) -> (u32, u32) {
        (self.planes.width, self.planes.height)
    }

    /// Hands back the picture drawn last time and draws the next one, so nothing waits for the card.
    /// Width and height come first, four bytes each.
    pub fn next(&mut self, graphics: &Graphics, painter: &Painter, pieces: &[Piece]) -> Result<Option<Vec<u8>>> {
        let mut picture = None;
        if self.is_waiting {
            let (row, rows) = (self.planes.width as usize, self.planes.height as usize);
            let mut bytes = Vec::with_capacity(8 + row * rows * 3 / 2);
            bytes.extend_from_slice(&self.planes.width.to_le_bytes());
            bytes.extend_from_slice(&self.planes.height.to_le_bytes());
            if !graphics.read(&self.luma[1], row, rows, false, &mut bytes)?
                || !graphics.read(&self.chroma[1], row, rows / 2, false, &mut bytes)?
            {
                return Ok(None);
            }
            picture = Some(bytes);
        }
        painter.paint(graphics, pieces, &self.planes)?;
        unsafe {
            graphics.context.CopyResource(&self.luma[1], &self.luma[0]);
            graphics.context.CopyResource(&self.chroma[1], &self.chroma[0]);
        }
        self.is_waiting = true;
        Ok(picture)
    }
}

fn describe(texture: &ID3D11Texture2D) -> D3D11_TEXTURE2D_DESC {
    let mut description = D3D11_TEXTURE2D_DESC::default();
    unsafe { texture.GetDesc(&mut description) };
    description
}

fn compile(entry: PCSTR, model: PCSTR) -> Result<Vec<u8>> {
    let mut code: Option<ID3DBlob> = None;
    unsafe {
        D3DCompile(SHADERS.as_ptr().cast(), SHADERS.len(), None, None, None, entry, model, 0, 0, &mut code, None)?;
        let code = code.expect("compiled code");
        Ok(std::slice::from_raw_parts(code.GetBufferPointer().cast(), code.GetBufferSize()).to_vec())
    }
}

/// Pixels of the finished picture. Edges are even, as the colour plane needs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub left: u32,
    pub top: u32,
    pub width: u32,
    pub height: u32,
}

impl Area {
    pub fn of(place: Place, width: u32, height: u32) -> Self {
        let edge = |share: f32, whole: u32| ((share.clamp(0.0, 1.0) * whole as f32 / 2.0).round() as u32 * 2).min(whole);
        let span = |start: f32, length: f32, whole: u32| {
            let first = edge(start, whole).min(whole - 2);
            (first, edge(start + length, whole).max(first + 2) - first)
        };
        let (left, width) = span(place.x, place.width, width);
        let (top, height) = span(place.y, place.height, height);
        Self { left, top, width, height }
    }

    fn halved(self) -> Self {
        Self { left: self.left / 2, top: self.top / 2, width: self.width / 2, height: self.height / 2 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn areas_are_even_and_inside() {
        assert_eq!(Area::of(Place::WHOLE, 1280, 720), Area { left: 0, top: 0, width: 1280, height: 720 });
        let corner = Area::of(Place { x: 0.9995, y: 0.3333, width: 0.2, height: 0.3333 }, 1280, 720);
        assert_eq!(corner.left + corner.width, 1280);
        assert_eq!((corner.top % 2, corner.height % 2, corner.width), (0, 0, 2));
    }
}
