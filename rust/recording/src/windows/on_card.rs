//! What the graphics card does with pictures of the screen: it turns HDR into normal colors, and those into what encoders
//! work with. That is a lot less to copy and to hand to FFmpeg than the colors of every pixel. Each picture is read a
//! moment later, once the card is done with it, so a recording never waits for a busy one.

use super::screen::Card;
use crate::{Error, Result, Size};
use oddsnap_core::geometry::Rect;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::rc::Rc;
use std::sync::OnceLock;
use windows::core::{s, w, Interface, HRESULT, PCSTR};
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::DXGI_ERROR_WAS_STILL_DRAWING;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};

/// How many pictures can be on their way at once.
pub const SLOTS: usize = 3;

// Colors are stored at half the size. Players expect each to lie on the left pixel of its pair.
const SHADER: &str = "
cbuffer Settings : register(b0) { int2 Corner; float White; float Unused; };
Texture2D<float4> Source : register(t0);
static const float3 Light = float3(0.2126, 0.7152, 0.0722);

float4 Triangle(uint id : SV_VertexID) : SV_Position
{
    float2 uv = float2((id << 1) & 2, id & 2);
    return float4(uv * float2(2, -2) + float2(-1, 1), 0, 1);
}

float Brightness(float4 position : SV_Position) : SV_Target
{
    return (16 + 219 * dot(Source.Load(int3(position.xy, 0)).rgb, Light)) / 255;
}

float3 Row(int2 at)
{
    return Source.Load(int3(max(at.x - 1, 0), at.y, 0)).rgb + 2 * Source.Load(int3(at, 0)).rgb + Source.Load(int3(at.x + 1, at.y, 0)).rgb;
}

float2 Colors(float4 position : SV_Position) : SV_Target
{
    int2 at = int2(position.xy) * 2;
    float3 color = (Row(at) + Row(at + int2(0, 1))) / 8;
    float light = dot(color, Light);
    return (128 + 224 * float2((color.b - light) / 1.8556, (color.r - light) / 1.5748)) / 255;
}

float4 Normal(float4 position : SV_Position) : SV_Target
{
    float3 color = min(Source.Load(int3(int2(position.xy) + Corner, 0)).rgb, 65504);
    // All three together, which is what keeps the hue of what is brighter than white.
    color = saturate(color / max(White, max(color.r, max(color.g, color.b))));
    float3 encoded = color <= 0.0031308 ? color * 12.92 : 1.055 * pow(max(color, 1e-6), 1 / 2.4) - 0.055;
    return float4(encoded, 1);
}
";

struct Compiled {
    triangle: Vec<u8>,
    brightness: Vec<u8>,
    colors: Vec<u8>,
    normal: Vec<u8>,
}

type Compile = unsafe extern "system" fn(
    *const c_void, usize, PCSTR, *const c_void, *mut c_void, PCSTR, PCSTR, u32, u32, *mut *mut c_void, *mut *mut c_void,
) -> HRESULT;

fn compiled() -> Result<&'static Compiled> {
    static ALL: OnceLock<std::result::Result<Compiled, String>> = OnceLock::new();
    let compile = || -> windows::core::Result<Compiled> {
        // SAFETY: the type is that of d3dcompiler.h, and what it makes is owned here.
        unsafe {
            // Only loaded for this, and it stays.
            let library = LoadLibraryExW(w!("d3dcompiler_47.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)?;
            let address = GetProcAddress(library, s!("D3DCompile")).ok_or_else(windows::core::Error::from_thread)?;
            let compile: Compile = std::mem::transmute(address);
            let make = |name: PCSTR, kind: PCSTR| -> windows::core::Result<Vec<u8>> {
                let (mut made, null) = (std::ptr::null_mut(), std::ptr::null_mut());
                let text = SHADER.as_ptr().cast();
                compile(text, SHADER.len(), PCSTR::null(), std::ptr::null(), null, name, kind, 0, 0, &mut made, std::ptr::null_mut()).ok()?;
                let made = ID3DBlob::from_raw(made);
                Ok(std::slice::from_raw_parts(made.GetBufferPointer().cast::<u8>(), made.GetBufferSize()).to_vec())
            };
            Ok(Compiled {
                triangle: make(s!("Triangle"), s!("vs_4_0"))?,
                brightness: make(s!("Brightness"), s!("ps_4_0"))?,
                colors: make(s!("Colors"), s!("ps_4_0"))?,
                normal: make(s!("Normal"), s!("ps_4_0"))?,
            })
        }
    };
    ALL.get_or_init(|| compile().map_err(|error| error.to_string())).as_ref().map_err(Error::new)
}

fn describe(format: DXGI_FORMAT, size: Size, bind: D3D11_BIND_FLAG) -> D3D11_TEXTURE2D_DESC {
    D3D11_TEXTURE2D_DESC {
        Width: size.w as u32,
        Height: size.h as u32,
        MipLevels: 1,
        ArraySize: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        BindFlags: bind.0 as u32,
        ..Default::default()
    }
}

fn made<T>(make: impl FnOnce(Option<*mut Option<T>>) -> windows::core::Result<()>) -> Result<T> {
    let mut result = None;
    make(Some(&mut result))?;
    result.ok_or_else(|| Error::new("The graphics card gave no memory."))
}

impl Card {
    pub(super) fn texture(&self, format: DXGI_FORMAT, size: Size, bind: D3D11_BIND_FLAG) -> Result<ID3D11Texture2D> {
        // SAFETY: the description is complete, and the result has a place.
        made(|to| unsafe { self.device.CreateTexture2D(&describe(format, size, bind), None, to) })
    }

    pub(super) fn readable(&self, format: DXGI_FORMAT, size: Size) -> Result<ID3D11Texture2D> {
        let description = D3D11_TEXTURE2D_DESC {
            Usage: D3D11_USAGE_STAGING,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            ..describe(format, size, D3D11_BIND_FLAG(0))
        };
        // SAFETY: as above.
        made(|to| unsafe { self.device.CreateTexture2D(&description, None, to) })
    }

    fn target(&self, texture: &ID3D11Texture2D) -> Result<ID3D11RenderTargetView> {
        // SAFETY: as above.
        made(|to| unsafe { self.device.CreateRenderTargetView(texture, None, to) })
    }

    fn pixel_shader(&self, code: &[u8]) -> Result<ID3D11PixelShader> {
        // SAFETY: as above.
        made(|to| unsafe { self.device.CreatePixelShader(code, None, to) })
    }

    fn painter(self: &Rc<Self>) -> Result<Painter> {
        let code = &compiled()?.triangle;
        // SAFETY: as above.
        let triangle = made(|to| unsafe { self.device.CreateVertexShader(code, None, to) })?;
        Ok(Painter { card: self.clone(), threads: self.context.cast()?, triangle })
    }
}

/// Fills textures with what a shader makes of another one.
struct Painter {
    card: Rc<Card>,
    threads: ID3D11Multithread,
    triangle: ID3D11VertexShader,
}

impl Painter {
    /// `then` runs before anyone else can use the card.
    fn paint(&self, from: &ID3D11Texture2D, to: &[(&ID3D11PixelShader, &ID3D11RenderTargetView, Size)], then: impl FnOnce(&ID3D11DeviceContext)) -> Result<()> {
        let context = &self.card.context;
        // SAFETY: plain calls with objects that are alive.
        unsafe {
            let view = made(|to| self.card.device.CreateShaderResourceView(from, None, to))?;
            // The capture service of Windows draws with the same device on its own thread, and may not come in between.
            self.threads.Enter();
            context.IASetInputLayout(None);
            context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            context.VSSetShader(&self.triangle, None);
            context.PSSetShaderResources(0, Some(&[Some(view)]));
            for (shader, target, size) in to {
                context.OMSetRenderTargets(Some(&[Some((*target).clone())]), None);
                context.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: size.w as f32, Height: size.h as f32, MaxDepth: 1.0, ..Default::default() }]));
                context.PSSetShader(*shader, None);
                context.Draw(3, 0);
            }
            context.PSSetShaderResources(0, Some(&[None]));
            context.OMSetRenderTargets(None, None);
            then(context);
            self.threads.Leave();
        }
        Ok(())
    }
}

/// Makes normal colors of HDR ones, as `oddsnap_core::light::Mapper` does without the card.
pub struct Normal {
    painter: Painter,
    shader: ID3D11PixelShader,
    settings: ID3D11Buffer,
}

impl Normal {
    pub fn new(card: &Rc<Card>) -> Result<Self> {
        let description = D3D11_BUFFER_DESC { ByteWidth: 16, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() };
        // SAFETY: the description is complete, and the result has a place.
        let settings = made(|to| unsafe { card.device.CreateBuffer(&description, None, to) })?;
        Ok(Self { painter: card.painter()?, shader: card.pixel_shader(&compiled()?.normal)?, settings })
    }

    /// Fills all of `to` with what `from` has from this corner on. `white` is that of the monitor, in multiples of 80 nits.
    pub fn paint(&self, from: &ID3D11Texture2D, (x, y): (i32, i32), white: f32, to: &ID3D11Texture2D, size: Size) -> Result<()> {
        let context = &self.painter.card.context;
        let settings = [x as u32, y as u32, white.to_bits(), 0];
        // SAFETY: the buffer has room for these 16 bytes.
        unsafe {
            context.UpdateSubresource(&self.settings, 0, None, settings.as_ptr().cast(), 0, 0);
            context.PSSetConstantBuffers(0, Some(&[Some(self.settings.clone())]));
        }
        self.painter.paint(from, &[(&self.shader, &self.painter.card.target(to)?, size)], |_| ())
    }
}

/// A picture on its way back from the card.
struct Slot {
    brightness: ID3D11Texture2D,
    colors: ID3D11Texture2D,
    /// These areas as they were before. Only there once something is drawn on the pictures.
    original: Option<ID3D11Texture2D>,
    areas: Vec<Rect>,
}

pub struct Converter {
    painter: Painter,
    size: Size,
    to_brightness: ID3D11PixelShader,
    to_colors: ID3D11PixelShader,
    brightness: (ID3D11Texture2D, ID3D11RenderTargetView),
    colors: (ID3D11Texture2D, ID3D11RenderTargetView),
    free: Vec<Slot>,
    waiting: VecDeque<Slot>,
}

fn half(size: Size) -> Size {
    Size::new(size.w / 2, size.h / 2)
}

fn box_of(area: Rect) -> D3D11_BOX {
    D3D11_BOX { left: area.x as u32, top: area.y as u32, front: 0, right: area.right() as u32, bottom: area.bottom() as u32, back: 1 }
}

impl Converter {
    /// For pictures of this size, which has even sides.
    pub fn new(card: &Rc<Card>, size: Size) -> Result<Self> {
        let target = |format, size| -> Result<_> {
            let texture = card.texture(format, size, D3D11_BIND_RENDER_TARGET)?;
            let view = card.target(&texture)?;
            Ok((texture, view))
        };
        let slot = || -> Result<Slot> {
            let (brightness, colors) = (card.readable(DXGI_FORMAT_R8_UNORM, size)?, card.readable(DXGI_FORMAT_R8G8_UNORM, half(size))?);
            Ok(Slot { brightness, colors, original: None, areas: Vec::new() })
        };
        Ok(Self {
            painter: card.painter()?,
            size,
            to_brightness: card.pixel_shader(&compiled()?.brightness)?,
            to_colors: card.pixel_shader(&compiled()?.colors)?,
            brightness: target(DXGI_FORMAT_R8_UNORM, size)?,
            colors: target(DXGI_FORMAT_R8G8_UNORM, half(size))?,
            free: (0..SLOTS).map(|_| slot()).collect::<Result<_>>()?,
            waiting: VecDeque::new(),
        })
    }

    pub fn device(&self) -> &ID3D11Device {
        &self.painter.card.device
    }

    /// `picture` may change as soon as this returns. `areas` are those that `read` needs the original colors of.
    pub fn add(&mut self, picture: &ID3D11Texture2D, areas: Vec<Rect>) -> Result<()> {
        let mut slot = self.free.pop().ok_or_else(|| Error::new("Every place is taken."))?;
        if !areas.is_empty() && slot.original.is_none() {
            slot.original = Some(self.painter.card.readable(DXGI_FORMAT_B8G8R8A8_UNORM, self.size)?);
        }
        slot.areas = areas;
        let targets = [(&self.to_brightness, &self.brightness.1, self.size), (&self.to_colors, &self.colors.1, half(self.size))];
        // SAFETY: every area lies inside the picture, and what is copied has the same size and kind.
        self.painter.paint(picture, &targets, |context| unsafe {
            if let Some(original) = &slot.original {
                for area in &slot.areas {
                    context.CopySubresourceRegion(original, 0, area.x as u32, area.y as u32, 0, picture, 0, Some(&box_of(*area)));
                }
            }
            context.CopyResource(&slot.brightness, &self.brightness.0);
            context.CopyResource(&slot.colors, &self.colors.0);
            context.Flush(); // or the card would only start when the picture is asked for
        })?;
        self.waiting.push_back(slot);
        Ok(())
    }

    /// Reads the oldest picture. False when it is not ready, or there is none. `scratch` is a whole picture, and gets the
    /// original colors of the areas.
    pub fn read(&mut self, nv12: &mut [u8], wait: bool, scratch: &mut Vec<u32>) -> Result<bool> {
        let Some(slot) = self.waiting.front() else { return Ok(false) };
        let (width, pixels) = (self.size.w as usize, self.size.pixels());
        // The colors are copied last, so the rest is there when they are.
        let Some(colors) = self.map(&slot.colors, wait)? else { return Ok(false) };
        colors.copy_rows(&mut nv12[pixels..], width);
        if let Some(brightness) = self.map(&slot.brightness, true)? {
            brightness.copy_rows(&mut nv12[..pixels], width);
        }
        if let Some(original) = slot.original.as_ref().filter(|_| !slot.areas.is_empty()) {
            scratch.resize(pixels, 0);
            if let Some(original) = self.map(original, true)? {
                for area in &slot.areas {
                    for y in area.y as usize..area.bottom() as usize {
                        let to = &mut scratch[y * width + area.x as usize..][..area.w as usize];
                        crate::bytes_mut(to).copy_from_slice(original.row(y, area.x as usize * 4, area.w as usize * 4));
                    }
                }
            }
        }
        drop(colors);
        self.free.extend(self.waiting.pop_front());
        Ok(true)
    }

    fn map<'a>(&'a self, texture: &'a ID3D11Texture2D, wait: bool) -> Result<Option<Mapped<'a>>> {
        self.painter.card.map(texture, wait)
    }
}

/// A texture that the processor can read as long as this is there.
pub(super) struct Mapped<'a> {
    context: &'a ID3D11DeviceContext,
    texture: &'a ID3D11Texture2D,
    memory: D3D11_MAPPED_SUBRESOURCE,
    height: usize,
}

impl Card {
    /// None when the card is still busy with it, which only happens without `wait`.
    pub(super) fn map<'a>(&'a self, texture: &'a ID3D11Texture2D, wait: bool) -> Result<Option<Mapped<'a>>> {
        let (mut memory, mut description) = (D3D11_MAPPED_SUBRESOURCE::default(), D3D11_TEXTURE2D_DESC::default());
        let flags = if wait { 0 } else { D3D11_MAP_FLAG_DO_NOT_WAIT.0 as u32 };
        // SAFETY: both results have a place. What is mapped is given back by drop.
        unsafe {
            texture.GetDesc(&mut description);
            match self.context.Map(texture, 0, D3D11_MAP_READ, flags, Some(&mut memory)) {
                Err(error) if error.code() == DXGI_ERROR_WAS_STILL_DRAWING => return Ok(None),
                result => result?,
            }
        }
        Ok(Some(Mapped { context: &self.context, texture, memory, height: description.Height as usize }))
    }
}

impl Mapped<'_> {
    /// Rows lie further apart than they are long. The caller knows how many bytes one has.
    pub(super) fn row(&self, y: usize, from: usize, bytes: usize) -> &[u8] {
        let pitch = self.memory.RowPitch as usize;
        assert!(y < self.height && from + bytes <= pitch);
        // SAFETY: this row is in the texture, and at most as long as the space that it has.
        unsafe { std::slice::from_raw_parts(self.memory.pData.cast::<u8>().add(y * pitch + from), bytes) }
    }

    pub(super) fn copy_rows(&self, to: &mut [u8], bytes: usize) {
        for (y, to) in to.chunks_exact_mut(bytes).enumerate() {
            to.copy_from_slice(self.row(y, 0, bytes));
        }
    }
}

impl Drop for Mapped<'_> {
    fn drop(&mut self) {
        // SAFETY: it was mapped when this was made.
        unsafe { self.context.Unmap(self.texture, 0) };
    }
}
