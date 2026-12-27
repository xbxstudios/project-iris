//! The GPU side. Every frame goes through one adjustment pass into `canvas`, and every output reads `canvas`.
//! The preview is a DirectComposition layer under the transparent interface, so video never passes through it.
use crate::{
    decode::{Decoder, Frame},
    glide::{Glide, Place, Rect, CURVE, GLIDE, STEP},
    look::{Color, Look, Params, View, GLOW},
    record::{Plan, RecordEvent, Recording},
    stream::{Output, Streaming},
    webcam::Feed,
};
use anyhow::{anyhow, Context, Result};
use iris_camera::link::{H, W};
use std::{
    path::Path,
    sync::Mutex,
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::{HMODULE, HWND, POINT},
    Graphics::{
        Direct3D::{Fxc::*, *},
        Direct3D11::*,
        DirectComposition::*,
        Dxgi::{Common::*, IDXGIDevice},
    },
};
use windows_core::{Interface, PCSTR};

/// A small picture without adjustments, for the framing control. RGBA rows, top first.
pub struct Thumb {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

struct Source {
    tex: ID3D11Texture2D,
    coded: (u32, u32),
    size: (u32, u32),
    views: [Option<ID3D11ShaderResourceView>; 2],
    color: Color,
}
struct Canvas {
    target: ID3D11RenderTargetView,
    view: ID3D11ShaderResourceView,
    tex: ID3D11Texture2D,
    size: (u32, u32),
}

/// One plane of the webcam frame: drawn on the graphics card, then copied to normal memory.
struct Plane {
    target: ID3D11RenderTargetView,
    tex: ID3D11Texture2D,
    stage: ID3D11Texture2D,
}
/// What a plane holds where there is no picture.
const EMPTY: [[f32; 4]; 2] = [[16.0 / 255.0; 4], [128.0 / 255.0; 4]];

/// The blurred copy behind the preview changes at most this often.
const GLOW_EVERY: Duration = Duration::from_millis(66);

struct Layer {
    dc: IDCompositionDevice,
    _target: IDCompositionTarget,
    root: IDCompositionVisual,
    black: IDCompositionVisual,
    video: Piece,
    /// The dark, blurred copy, stretched over the preview section around the video.
    glow: Piece,
    surface: Option<(IDCompositionSurface, u32, u32)>,
    blurred: (IDCompositionSurface, Option<Instant>),
    attached: bool,
}
/// Something that fills a rectangle with round corners, and glides with it.
struct Piece {
    frame: IDCompositionVisual,
    clip: IDCompositionRectangleClip,
    content: IDCompositionVisual,
    glide: Glide,
    gliding: bool,
}

struct Inner {
    dev: ID3D11Device,
    ctx: ID3D11DeviceContext,
    vs: ID3D11VertexShader,
    adjust: ID3D11PixelShader,
    show: ID3D11PixelShader,
    glow: ID3D11PixelShader,
    sampler: ID3D11SamplerState,
    consts: ID3D11Buffer,
    source: Option<Source>,
    canvas: Option<Canvas>,
    thumb: Option<(ID3D11RenderTargetView, ID3D11Texture2D, ID3D11Texture2D, u32, u32)>,
    look: Look,
    turned: i32,
    layer: Option<Layer>,
    visible: bool,
    feed: Feed,
    planes: Option<[Plane; 2]>,
    split: [ID3D11PixelShader; 2],
    recording: Option<Recording>,
    streaming: Streaming,
}
// The device is created thread-safe and everything else is behind the mutex.
unsafe impl Send for Inner {}
pub struct Engine(Mutex<Inner>);

fn compile(entry: &[u8], target: &[u8]) -> Result<ID3DBlob> {
    let src = include_bytes!("shader.hlsl");
    let (mut code, mut err) = (None, None);
    unsafe {
        let r = D3DCompile(
            src.as_ptr() as _,
            src.len(),
            PCSTR::null(),
            None,
            None,
            PCSTR(entry.as_ptr()),
            PCSTR(target.as_ptr()),
            D3DCOMPILE_OPTIMIZATION_LEVEL3,
            0,
            &mut code,
            Some(&mut err),
        );
        r.map_err(|e| {
            anyhow!("shader: {}", err.map_or(e.to_string(), |b| String::from_utf8_lossy(bytes(&b)).into_owned()))
        })?;
    }
    code.ok_or_else(|| anyhow!("shader produced nothing"))
}
fn bytes(b: &ID3DBlob) -> &[u8] {
    unsafe { std::slice::from_raw_parts(b.GetBufferPointer() as _, b.GetBufferSize()) }
}

impl Inner {
    fn texture(
        &self,
        w: u32,
        h: u32,
        format: DXGI_FORMAT,
        bind: i32,
        staging: bool,
        mips: bool,
    ) -> Result<ID3D11Texture2D> {
        let d = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: if mips { 0 } else { 1 },
            ArraySize: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: if staging { D3D11_USAGE_STAGING } else { D3D11_USAGE_DEFAULT },
            BindFlags: bind as u32,
            CPUAccessFlags: if staging { D3D11_CPU_ACCESS_READ.0 as u32 } else { 0 },
            MiscFlags: if mips { D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32 } else { 0 },
        };
        let mut t = None;
        unsafe {
            self.dev.CreateTexture2D(&d, None, Some(&mut t))?;
        }
        Ok(t.unwrap())
    }
    fn target(&self, t: &ID3D11Texture2D) -> Result<ID3D11RenderTargetView> {
        let mut r = None;
        unsafe {
            self.dev.CreateRenderTargetView(t, None, Some(&mut r))?;
        }
        Ok(r.unwrap())
    }
    fn plane(&self, t: &ID3D11Texture2D, f: DXGI_FORMAT) -> Result<Option<ID3D11ShaderResourceView>> {
        let d = D3D11_SHADER_RESOURCE_VIEW_DESC {
            Format: f,
            ViewDimension: D3D11_SRV_DIMENSION_TEXTURE2D,
            Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 {
                Texture2D: D3D11_TEX2D_SRV { MostDetailedMip: 0, MipLevels: 1 },
            },
        };
        let mut v = None;
        unsafe {
            self.dev.CreateShaderResourceView(t, Some(&d), Some(&mut v))?;
        }
        Ok(v)
    }

    fn draw(
        &self,
        target: &ID3D11RenderTargetView,
        area: [f32; 4],
        ps: &ID3D11PixelShader,
        views: &[Option<ID3D11ShaderResourceView>],
    ) {
        let vp = D3D11_VIEWPORT {
            TopLeftX: area[0],
            TopLeftY: area[1],
            Width: area[2],
            Height: area[3],
            MinDepth: 0.0,
            MaxDepth: 1.0,
        };
        unsafe {
            let c = &self.ctx;
            c.OMSetRenderTargets(Some(&[Some(target.clone())]), None);
            c.RSSetViewports(Some(&[vp]));
            c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            c.VSSetShader(&self.vs, None);
            c.PSSetShader(ps, None);
            c.PSSetConstantBuffers(0, Some(&[Some(self.consts.clone())]));
            c.PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
            c.PSSetShaderResources(0, Some(views));
            c.Draw(3, 0);
            c.PSSetShaderResources(0, Some(&[None, None]));
            c.OMSetRenderTargets(None, None);
        }
    }

    fn develop(&self, target: &ID3D11RenderTargetView, size: (u32, u32), v: &View, l: &Look, taps: u32) -> Result<()> {
        let s = self.source.as_ref().ok_or_else(|| anyhow!("no picture yet"))?;
        let p = Params::new(s.size, s.coded, s.color, v, l, size, taps);
        unsafe {
            self.ctx.UpdateSubresource(&self.consts, 0, None, &p as *const _ as _, 0, 0);
        }
        self.draw(target, [0.0, 0.0, size.0 as f32, size.1 as f32], &self.adjust, &s.views);
        Ok(())
    }

    /// Runs the adjustment pass and refreshes the preview.
    fn compose(&mut self) -> Result<()> {
        let Some(s) = &self.source else { return Ok(()) };
        let v = View::new(s.size.0, s.size.1, self.turned, &self.look);
        if self.canvas.as_ref().map(|c| c.size) != Some((v.width, v.height)) {
            let tex = self.texture(
                v.width,
                v.height,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0,
                false,
                true,
            )?;
            let mut view = None;
            unsafe {
                self.dev.CreateShaderResourceView(&tex, None, Some(&mut view))?;
            }
            self.canvas =
                Some(Canvas { target: self.target(&tex)?, view: view.unwrap(), tex, size: (v.width, v.height) });
        }
        let c = self.canvas.as_ref().unwrap();
        self.develop(&c.target, c.size, &v, &self.look, 1)?;
        unsafe {
            self.ctx.GenerateMips(&c.view);
        }
        let shown = self.present();
        self.webcam()?;
        shown
    }

    /// Draws the picture as separate brightness and color planes, centered on black when the shapes differ.
    fn split(&self, c: &Canvas, (tw, th): (u32, u32), targets: [&ID3D11RenderTargetView; 2]) {
        let (tw, th) = (tw as f32, th as f32);
        let k = (tw / c.size.0 as f32).min(th / c.size.1 as f32);
        // Even sizes and positions, so both planes line up.
        let even = |v: f32| (v / 2.0).round() * 2.0;
        let (w, h) = (even(c.size.0 as f32 * k), even(c.size.1 as f32 * k));
        let (x, y) = (even((tw - w) / 2.0), even((th - h) / 2.0));
        for (i, t) in targets.into_iter().enumerate() {
            let s = [1.0, 0.5][i];
            unsafe {
                self.ctx.ClearRenderTargetView(t, &EMPTY[i]);
            }
            self.draw(t, [x * s, y * s, w * s, h * s], &self.split[i], &[Some(c.view.clone())]);
        }
    }

    /// The same into one NV12 texture of an array, for an encoder.
    fn split_into(&self, c: &Canvas, size: (u32, u32), t: &ID3D11Texture2D, slice: u32) -> Result<()> {
        let view = |f| -> Result<ID3D11RenderTargetView> {
            let d = D3D11_RENDER_TARGET_VIEW_DESC {
                Format: f,
                ViewDimension: D3D11_RTV_DIMENSION_TEXTURE2DARRAY,
                Anonymous: D3D11_RENDER_TARGET_VIEW_DESC_0 {
                    Texture2DArray: D3D11_TEX2D_ARRAY_RTV { MipSlice: 0, FirstArraySlice: slice, ArraySize: 1 },
                },
            };
            let mut v = None;
            unsafe {
                self.dev.CreateRenderTargetView(t, Some(&d), Some(&mut v))?;
            }
            Ok(v.unwrap())
        };
        self.split(c, size, [&view(DXGI_FORMAT_R8_UNORM)?, &view(DXGI_FORMAT_R8G8_UNORM)?]);
        Ok(())
    }

    /// Hands the finished picture to the OBS feed, while somebody watches it.
    fn stream(&mut self, time: i64) -> Result<()> {
        let Some(c) = &self.canvas else { return Ok(()) };
        // Taken out, so drawing can use the rest.
        let mut s = std::mem::take(&mut self.streaming);
        let r = s.frame(&self.dev, c.size, time, |t, slice, size| self.split_into(c, size, t, slice));
        self.streaming = s;
        r
    }

    /// Adds the finished picture to the recording. Its size stays the one it started with.
    fn record(&mut self, time: i64) -> Result<()> {
        let Some(mut r) = self.recording.take() else { return Ok(()) };
        let (Some(c), size) = (&self.canvas, r.size) else {
            self.recording = Some(r);
            return Ok(());
        };
        if r.frame(time, |t, slice| self.split_into(c, size, t, slice))? {
            self.recording = Some(r);
        }
        Ok(())
    }

    /// Hands the picture to the virtual webcam, centered on black when its shape differs from 16:9.
    fn webcam(&mut self) -> Result<()> {
        if !self.feed.live || self.feed.wanted().is_none() {
            return Ok(());
        }
        if self.planes.is_none() {
            let make = |f, w, h| -> Result<Plane> {
                let tex = self.texture(w, h, f, D3D11_BIND_RENDER_TARGET.0, false, false)?;
                Ok(Plane { target: self.target(&tex)?, tex, stage: self.texture(w, h, f, 0, true, false)? })
            };
            self.planes = Some([
                make(DXGI_FORMAT_R8_UNORM, W as u32, H as u32)?,
                make(DXGI_FORMAT_R8G8_UNORM, W as u32 / 2, H as u32 / 2)?,
            ]);
        }
        let (Some(c), Some(planes)) = (&self.canvas, &self.planes) else { return Ok(()) };
        self.split(c, (W as u32, H as u32), [&planes[0].target, &planes[1].target]);
        for p in planes {
            unsafe {
                self.ctx.CopyResource(&p.stage, &p.tex);
            }
        }
        let Some(link) = self.feed.wanted() else { return Ok(()) };
        link.write(|out| -> Result<()> {
            let (y, uv) = out.split_at_mut(W * H);
            for (p, out) in planes.iter().zip([y, uv]) {
                unsafe {
                    let mut m = D3D11_MAPPED_SUBRESOURCE::default();
                    self.ctx.Map(&p.stage, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
                    for (i, row) in out.chunks_exact_mut(W).enumerate() {
                        row.copy_from_slice(std::slice::from_raw_parts(
                            (m.pData as *const u8).add(i * m.RowPitch as usize),
                            W,
                        ));
                    }
                    self.ctx.Unmap(&p.stage, 0);
                }
            }
            Ok(())
        })
    }

    /// Draws the canvas at exactly the size it is shown, then hands picture and position to Windows in one step.
    fn present(&mut self) -> Result<()> {
        if let Some(l) = &mut self.layer {
            l.settle()?;
        }
        let (Some(c), Some(l)) = (&self.canvas, &self.layer) else { return Ok(()) };
        let (w, h) = (
            ((l.video.glide.to[2] - l.video.glide.to[0]).round() as u32).clamp(1, 8192),
            ((l.video.glide.to[3] - l.video.glide.to[1]).round() as u32).clamp(1, 8192),
        );
        let view = c.view.clone();
        unsafe {
            if l.surface.as_ref().map(|s| (s.1, s.2)) != Some((w, h)) {
                let s = l.dc.CreateSurface(w, h, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_ALPHA_MODE_IGNORE)?;
                l.video.content.SetContent(&s)?;
                self.layer.as_mut().unwrap().surface = Some((s, w, h));
            }
            let l = self.layer.as_ref().unwrap();
            let s = &l.surface.as_ref().unwrap().0;
            let mut at = POINT::default();
            let t: ID3D11Texture2D = s.BeginDraw(None, &mut at)?;
            let drawn = self
                .target(&t)
                .map(|rt| self.draw(&rt, [at.x as f32, at.y as f32, w as f32, h as f32], &self.show, &[Some(view)]));
            s.EndDraw()?;
            drawn?;
            if self.visible && (!l.attached || l.blurred.1.is_none_or(|t| t.elapsed() >= GLOW_EVERY)) {
                self.glow()?;
            }
            let l = self.layer.as_ref().unwrap();
            if self.visible != l.attached {
                if self.visible {
                    l.root.AddVisual(&l.glow.frame, true, &l.black)?;
                    l.root.AddVisual(&l.video.frame, true, &l.glow.frame)?;
                } else {
                    l.root.RemoveVisual(&l.video.frame)?;
                    l.root.RemoveVisual(&l.glow.frame)?;
                }
                self.layer.as_mut().unwrap().attached = self.visible;
            }
            self.layer.as_ref().unwrap().dc.Commit()?;
        }
        Ok(())
    }

    /// Refreshes the blurred copy behind the preview. No other output ever sees it.
    fn glow(&mut self) -> Result<()> {
        let (Some(c), Some(l)) = (&self.canvas, &self.layer) else { return Ok(()) };
        let (s, mut at) = (&l.blurred.0, POINT::default());
        unsafe {
            let t: ID3D11Texture2D = s.BeginDraw(None, &mut at)?;
            let area = [at.x as f32, at.y as f32, GLOW.0 as f32, GLOW.1 as f32];
            let drawn = self.target(&t).map(|rt| self.draw(&rt, area, &self.glow, &[Some(c.view.clone())]));
            s.EndDraw()?;
            drawn?;
        }
        self.layer.as_mut().unwrap().blurred.1 = Some(Instant::now());
        Ok(())
    }
}

impl Layer {
    fn new(dev: &ID3D11Device, hwnd: HWND) -> Result<Self> {
        unsafe {
            let dc: IDCompositionDevice = DCompositionCreateDevice(&dev.cast::<IDXGIDevice>()?)?;
            // Not topmost, which puts it under the interface.
            let target = dc.CreateTargetForHwnd(hwnd, false)?;
            let (root, video, glow) = (dc.CreateVisual()?, Piece::new(&dc)?, Piece::new(&dc)?);
            // The window itself is see-through, so this layer is its black background.
            let (black, grow, mut at) = (dc.CreateVisual()?, dc.CreateScaleTransform()?, POINT::default());
            let s = dc.CreateSurface(8, 8, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_ALPHA_MODE_IGNORE)?;
            let (t, mut rt): (ID3D11Texture2D, _) = (s.BeginDraw(None, &mut at)?, None);
            dev.CreateRenderTargetView(&t, None, Some(&mut rt))?;
            dev.GetImmediateContext()?.ClearRenderTargetView(rt.as_ref().unwrap(), &[0.0, 0.0, 0.0, 1.0]);
            s.EndDraw()?;
            black.SetContent(&s)?;
            grow.SetScaleX2(4000.0)?;
            grow.SetScaleY2(4000.0)?;
            black.SetTransform(&grow)?;
            root.AddVisual(&black, false, None)?;
            let blurred = dc.CreateSurface(GLOW.0, GLOW.1, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_ALPHA_MODE_IGNORE)?;
            glow.content.SetContent(&blurred)?;
            target.SetRoot(&root)?;
            dc.Commit()?;
            Ok(Self {
                dc,
                _target: target,
                root,
                black,
                video,
                glow,
                surface: None,
                blurred: (blurred, None),
                attached: false,
            })
        }
    }
    fn place(&mut self, p: Place) -> Result<()> {
        let way = self.video.glide.place(p);
        self.video.go(&self.dc, way, (p.w, p.h), 0.0)?;
        let way = self.glow.glide.stage(p);
        self.glow.go(&self.dc, way, INNER, 1.0)
    }
    /// Ends what has arrived, so nothing of a glide can stay behind.
    fn settle(&mut self) -> Result<()> {
        let v = self.video.glide.to;
        for (x, size, rim) in [(&mut self.video, (v[2] - v[0], v[3] - v[1]), 0.0), (&mut self.glow, INNER, 1.0)] {
            if x.gliding && !x.glide.moving() {
                x.go(&self.dc, (x.glide.to, x.glide.to, false), size, rim)?;
            }
        }
        Ok(())
    }
}
/// The blurred copy without its outer texels, which fade out and so lie outside the section.
const INNER: (f32, f32) = ((GLOW.0 - 2) as f32, (GLOW.1 - 2) as f32);

fn curve(dc: &IDCompositionDevice, a: f32, b: f32) -> Result<IDCompositionAnimation> {
    unsafe {
        let n = dc.CreateAnimation()?;
        for (i, w) in CURVE.windows(2).enumerate() {
            n.AddCubic((i as f32 * STEP) as f64, a + (b - a) * w[0], (b - a) * (w[1] - w[0]) / STEP, 0.0, 0.0)?;
        }
        n.End(GLIDE as f64, b)?;
        Ok(n)
    }
}

impl Piece {
    fn new(dc: &IDCompositionDevice) -> Result<Self> {
        unsafe {
            let (frame, content, clip) = (dc.CreateVisual()?, dc.CreateVisual()?, dc.CreateRectangleClip()?);
            content.SetBitmapInterpolationMode(DCOMPOSITION_BITMAP_INTERPOLATION_MODE_LINEAR)?;
            frame.SetClip(&clip)?;
            frame.SetBorderMode(DCOMPOSITION_BORDER_MODE_SOFT)?;
            frame.AddVisual(&content, true, None)?;
            Ok(Self { frame, clip, content, glide: Glide::default(), gliding: false })
        }
    }

    /// Glides to its new place, or jumps there. `size` is how large the content is by itself, `rim` how much of it lies
    /// outside on every side.
    fn go(
        &mut self,
        dc: &IDCompositionDevice,
        (from, to, glide): (Rect, Rect, bool),
        size: (f32, f32),
        rim: f32,
    ) -> Result<()> {
        let scale = |r: Rect| ((r[2] - r[0]) / size.0, (r[3] - r[1]) / size.1);
        let (a, b, r) = (scale(from), scale(to), self.glide.radius);
        let (c, v) = (&self.clip, &self.content);
        unsafe {
            for f in [
                IDCompositionRectangleClip::SetTopLeftRadiusX2,
                IDCompositionRectangleClip::SetTopLeftRadiusY2,
                IDCompositionRectangleClip::SetTopRightRadiusX2,
                IDCompositionRectangleClip::SetTopRightRadiusY2,
                IDCompositionRectangleClip::SetBottomLeftRadiusX2,
                IDCompositionRectangleClip::SetBottomLeftRadiusY2,
                IDCompositionRectangleClip::SetBottomRightRadiusX2,
                IDCompositionRectangleClip::SetBottomRightRadiusY2,
            ] {
                f(c, r)?;
            }
            if glide {
                c.SetLeft(&curve(dc, from[0], to[0])?)?;
                c.SetTop(&curve(dc, from[1], to[1])?)?;
                c.SetRight(&curve(dc, from[2], to[2])?)?;
                c.SetBottom(&curve(dc, from[3], to[3])?)?;
                v.SetOffsetX(&curve(dc, from[0] - rim * a.0, to[0] - rim * b.0)?)?;
                v.SetOffsetY(&curve(dc, from[1] - rim * a.1, to[1] - rim * b.1)?)?;
                let s = dc.CreateScaleTransform()?;
                s.SetScaleX(&curve(dc, a.0, b.0)?)?;
                s.SetScaleY(&curve(dc, a.1, b.1)?)?;
                v.SetTransform(&s)?;
            } else {
                c.SetLeft2(to[0])?;
                c.SetTop2(to[1])?;
                c.SetRight2(to[2])?;
                c.SetBottom2(to[3])?;
                v.SetOffsetX2(to[0] - rim * b.0)?;
                v.SetOffsetY2(to[1] - rim * b.1)?;
                // Always a new one or none, so no scale of a glide can stay behind.
                if b == (1.0, 1.0) {
                    v.SetTransform(None)?;
                } else {
                    let s = dc.CreateScaleTransform()?;
                    s.SetScaleX2(b.0)?;
                    s.SetScaleY2(b.1)?;
                    v.SetTransform(&s)?;
                }
            }
        }
        self.gliding = glide;
        Ok(())
    }
}

impl Engine {
    /// `hwnd: None` renders without a window, for tests.
    pub fn new(hwnd: Option<isize>) -> Result<Self> {
        unsafe {
            let (mut d, mut c) = (None, None);
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut d),
                None,
                Some(&mut c),
            )
            .context("no usable graphics card")?;
            let (dev, ctx) = (d.unwrap(), c.unwrap());
            let card = dev.cast::<IDXGIDevice>()?.GetAdapter()?.GetDesc()?.Description;
            log::info!("graphics card: {}", String::from_utf16_lossy(&card).trim_end_matches('\0'));
            // The decoder uses this device from the network thread.
            let _ = ctx.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
            let (mut vs, mut adjust, mut show, mut sampler, mut consts) = (None, None, None, None, None);
            dev.CreateVertexShader(bytes(&compile(b"vs\0", b"vs_5_0\0")?), None, Some(&mut vs))?;
            dev.CreatePixelShader(bytes(&compile(b"adjust\0", b"ps_5_0\0")?), None, Some(&mut adjust))?;
            dev.CreatePixelShader(bytes(&compile(b"show\0", b"ps_5_0\0")?), None, Some(&mut show))?;
            dev.CreateSamplerState(
                &D3D11_SAMPLER_DESC {
                    Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                    AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                    MaxLOD: f32::MAX,
                    ..Default::default()
                },
                Some(&mut sampler),
            )?;
            dev.CreateBuffer(
                &D3D11_BUFFER_DESC {
                    ByteWidth: size_of::<Params>() as u32,
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                    ..Default::default()
                },
                None,
                Some(&mut consts),
            )?;
            let shader = |entry: &[u8]| -> Result<ID3D11PixelShader> {
                let mut s = None;
                dev.CreatePixelShader(bytes(&compile(entry, b"ps_5_0\0")?), None, Some(&mut s))?;
                Ok(s.unwrap())
            };
            let split = [shader(b"webcamY\0")?, shader(b"webcamUV\0")?];
            let glow = shader(b"glow\0")?;
            let layer = hwnd.map(|h| Layer::new(&dev, HWND(h as _))).transpose()?;
            Ok(Self(Mutex::new(Inner {
                dev,
                ctx,
                vs: vs.unwrap(),
                adjust: adjust.unwrap(),
                show: show.unwrap(),
                glow,
                sampler: sampler.unwrap(),
                consts: consts.unwrap(),
                source: None,
                canvas: None,
                thumb: None,
                look: Look::default(),
                turned: 0,
                layer,
                visible: false,
                feed: Feed::default(),
                planes: None,
                split,
                recording: None,
                streaming: Streaming::default(),
            })))
        }
    }

    pub(crate) fn decoder(&self) -> Result<Decoder> {
        let d = self.0.lock().unwrap().dev.clone();
        Decoder::new(&d)
    }

    /// Takes a decoded picture. Copies it first, because the decoder reuses its textures. `time` is the camera's, in 100 ns.
    pub(crate) fn frame(&self, f: &Frame, turned: i32, time: i64) -> Result<()> {
        let mut i = self.0.lock().unwrap();
        let mut d = D3D11_TEXTURE2D_DESC::default();
        unsafe {
            f.texture.GetDesc(&mut d);
        }
        if i.source.as_ref().map(|s| s.coded) != Some((d.Width, d.Height)) {
            let tex = i.texture(d.Width, d.Height, DXGI_FORMAT_NV12, D3D11_BIND_SHADER_RESOURCE.0, false, false)?;
            let views = [i.plane(&tex, DXGI_FORMAT_R8_UNORM)?, i.plane(&tex, DXGI_FORMAT_R8G8_UNORM)?];
            i.source = Some(Source { tex, coded: (d.Width, d.Height), size: (0, 0), views, color: f.color });
        }
        let ctx = i.ctx.clone();
        let s = i.source.as_mut().unwrap();
        (s.size, s.color) = ((f.width.min(d.Width).max(1), f.height.min(d.Height).max(1)), f.color);
        unsafe {
            ctx.CopySubresourceRegion(&s.tex, 0, 0, 0, 0, f.texture, f.index, None);
        }
        i.turned = turned;
        i.compose()?;
        // A broken recording must not take the live picture with it. Its thread reports the end.
        if let Err(e) = i.record(time) {
            log::error!("recording: {e:#}");
        }
        if let Err(e) = i.stream(time) {
            log::error!("OBS feed: {e:#}");
        }
        Ok(())
    }

    /// Changes the picture settings and shows them at once, even while no new frames arrive.
    pub fn set_look(&self, l: Look) -> Result<()> {
        let mut i = self.0.lock().unwrap();
        i.look = l;
        i.compose()
    }
    pub fn place(&self, p: Place) -> Result<()> {
        if !(p.w >= 1.0 && p.h >= 1.0 && p.x.is_finite() && p.y.is_finite()) {
            return Ok(());
        }
        let mut i = self.0.lock().unwrap();
        if let Some(l) = i.layer.as_mut() {
            l.place(p)?;
        }
        i.present()
    }
    pub fn show(&self, on: bool) -> Result<()> {
        let mut i = self.0.lock().unwrap();
        i.visible = on;
        i.present()
    }
    /// Whether the webcam shows the phone or its placeholder.
    pub fn set_webcam(&self, live: bool) {
        let mut i = self.0.lock().unwrap();
        if i.feed.live != live {
            i.feed.live = live;
            if live {
                if let Err(e) = i.webcam() {
                    log::error!("webcam: {e:#}");
                }
            }
        }
    }
    /// Call a few times per second. Tells whether another app is using the webcam.
    pub fn webcam_beat(&self) -> bool {
        let mut i = self.0.lock().unwrap();
        i.feed.hold();
        i.feed.log();
        crate::webcam::in_use(i.feed.wanted().is_some())
    }
    /// Forgets the last picture, so a new phone never starts on somebody else's.
    pub fn clear(&self) {
        let mut i = self.0.lock().unwrap();
        i.source = None;
        i.visible = false;
        let _ = i.present();
        i.canvas = None;
    }
    /// Size of the finished picture.
    pub fn size(&self) -> Option<(u32, u32)> {
        self.0.lock().unwrap().canvas.as_ref().map(|c| c.size)
    }

    /// Records the finished picture from the next frame on. `notify` runs on the recording's own thread.
    pub fn start_recording(
        &self,
        path: &Path,
        plan: Plan,
        notify: impl Fn(RecordEvent) + Send + 'static,
    ) -> Result<()> {
        let (dev, size) = {
            let i = self.0.lock().unwrap();
            (i.dev.clone(), i.canvas.as_ref().map(|c| c.size).context("There is no picture to record.")?)
        };
        // Opening the encoder takes a while. The live picture goes on meanwhile.
        let r = Recording::start(&dev, path, size, plan, Box::new(notify))?;
        self.0.lock().unwrap().recording = Some(r);
        Ok(())
    }
    /// The file is complete once `RecordEvent::Done` arrives.
    pub fn stop_recording(&self) {
        let r = self.0.lock().unwrap().recording.take();
        drop(r)
    }

    /// Hands every finished picture to `output` as H.264, until this is called with `None`. The encoder follows the picture's size.
    pub fn set_stream(&self, output: Option<Output>) {
        let old = {
            let mut i = self.0.lock().unwrap();
            std::mem::replace(&mut i.streaming, Streaming::to(output))
        };
        drop(old)
    }
    /// The next picture in the stream will be a full one, for somebody who just started watching.
    pub fn refresh_stream(&self) {
        self.0.lock().unwrap().streaming.refresh()
    }

    pub fn thumb(&self) -> Result<Option<Thumb>> {
        let mut i = self.0.lock().unwrap();
        let Some(s) = &i.source else { return Ok(None) };
        let plain = Look { turns: i.look.turns, ..Default::default() };
        let v = View::new(s.size.0, s.size.1, i.turned, &plain);
        let k = 240.0 / v.width.max(v.height) as f32;
        let (w, h) = (((v.width as f32 * k) as u32).max(2), ((v.height as f32 * k) as u32).max(2));
        if i.thumb.as_ref().map(|t| (t.3, t.4)) != Some((w, h)) {
            let t = i.texture(w, h, DXGI_FORMAT_R8G8B8A8_UNORM, D3D11_BIND_RENDER_TARGET.0, false, false)?;
            i.thumb = Some((i.target(&t)?, t, i.texture(w, h, DXGI_FORMAT_R8G8B8A8_UNORM, 0, true, false)?, w, h));
        }
        let (rt, tex, stage, ..) = i.thumb.as_ref().unwrap();
        i.develop(rt, (w, h), &v, &plain, 4)?;
        let rgba = i.read(tex, stage, w, h)?;
        Ok(Some(Thumb { width: w, height: h, rgba }))
    }

    /// The finished picture as BGRA rows.
    pub fn snapshot(&self) -> Result<Option<(u32, u32, Vec<u8>)>> {
        let i = self.0.lock().unwrap();
        let Some(c) = &i.canvas else { return Ok(None) };
        let stage = i.texture(c.size.0, c.size.1, DXGI_FORMAT_B8G8R8A8_UNORM, 0, true, false)?;
        Ok(Some((c.size.0, c.size.1, i.read(&c.tex, &stage, c.size.0, c.size.1)?)))
    }
}

impl Inner {
    fn read(&self, tex: &ID3D11Texture2D, stage: &ID3D11Texture2D, w: u32, h: u32) -> Result<Vec<u8>> {
        unsafe {
            self.ctx.CopySubresourceRegion(stage, 0, 0, 0, 0, tex, 0, None);
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            self.ctx.Map(stage, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
            let mut v = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h as usize {
                v.extend_from_slice(std::slice::from_raw_parts(
                    (m.pData as *const u8).add(y * m.RowPitch as usize),
                    w as usize * 4,
                ));
            }
            self.ctx.Unmap(stage, 0);
            Ok(v)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    /// Paints a camera frame: left half `a`, right half `b`, each as (Y, U, V).
    fn feed(e: &Engine, a: [u8; 3], b: [u8; 3]) {
        feed_sized(e, 64, 32, a, b)
    }
    fn feed_sized(e: &Engine, w: usize, h: usize, a: [u8; 3], b: [u8; 3]) {
        show(e, &paint(e, w, h, a, b), w, h)
    }
    fn show(e: &Engine, t: &ID3D11Texture2D, w: usize, h: usize) {
        e.frame(
            &Frame {
                texture: t,
                index: 0,
                width: w as u32,
                height: h as u32,
                color: Color { bt601: false, full_range: false },
            },
            0,
            START.get_or_init(Instant::now).elapsed().as_nanos() as i64 / 100,
        )
        .unwrap()
    }
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    fn paint(e: &Engine, w: usize, h: usize, a: [u8; 3], b: [u8; 3]) -> ID3D11Texture2D {
        let mut px = vec![0u8; w * h * 3 / 2];
        for y in 0..h {
            for x in 0..w {
                px[y * w + x] = if x < w / 2 { a[0] } else { b[0] };
            }
        }
        for y in 0..h / 2 {
            for x in 0..w / 2 {
                let c = if x < w / 4 { a } else { b };
                let i = w * h + y * w + x * 2;
                px[i] = c[1];
                px[i + 1] = c[2];
            }
        }
        {
            let i = e.0.lock().unwrap();
            let d = D3D11_TEXTURE2D_DESC {
                Width: w as u32,
                Height: h as u32,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_NV12,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                ..Default::default()
            };
            let mut t = None;
            unsafe {
                i.dev
                    .CreateTexture2D(
                        &d,
                        Some(&D3D11_SUBRESOURCE_DATA {
                            pSysMem: px.as_ptr() as _,
                            SysMemPitch: w as u32,
                            SysMemSlicePitch: 0,
                        }),
                        Some(&mut t),
                    )
                    .unwrap();
            }
            t.unwrap()
        }
    }
    fn rgb(e: &Engine, fx: f32, fy: f32) -> [i32; 3] {
        let (w, h, p) = e.snapshot().unwrap().unwrap();
        let i = (((fy * h as f32) as u32 * w + (fx * w as f32) as u32) * 4) as usize;
        [p[i + 2] as i32, p[i + 1] as i32, p[i] as i32]
    }
    fn near(a: [i32; 3], b: [i32; 3]) {
        assert!(a.iter().zip(b).all(|(x, y)| (x - y).abs() <= 3), "{a:?} is not {b:?}")
    }
    /// GitHub's machines have none. Windows then draws by itself, slowly, and can't decode into textures.
    fn has_graphics_card(e: &Engine) -> bool {
        const MICROSOFT: u32 = 0x1414;
        let dev = e.0.lock().unwrap().dev.clone();
        let card = unsafe { dev.cast::<IDXGIDevice>().unwrap().GetAdapter().unwrap().GetDesc().unwrap() };
        if card.VendorId == MICROSOFT {
            println!("no graphics card: speed and decoding are not checked");
        }
        card.VendorId != MICROSOFT
    }
    const RED: [u8; 3] = [63, 102, 240]; // BT.709 limited range
    const GREY: [u8; 3] = [126, 128, 128];

    #[test]
    fn colors_geometry_and_adjustments_reach_the_output() {
        let e = Engine::new(None).unwrap();
        assert!(e.snapshot().unwrap().is_none() && e.thumb().unwrap().is_none());
        feed(&e, RED, GREY);
        near(rgb(&e, 0.2, 0.5), [255, 0, 0]);
        near(rgb(&e, 0.8, 0.5), [128, 128, 128]);
        e.set_look(Look { mirror: true, ..Default::default() }).unwrap();
        near(rgb(&e, 0.8, 0.5), [255, 0, 0]);
        e.set_look(Look { turns: 1, ..Default::default() }).unwrap();
        assert_eq!(e.size(), Some((32, 64)));
        near(rgb(&e, 0.5, 0.2), [255, 0, 0]);
        e.set_look(Look { saturation: -50.0, ..Default::default() }).unwrap();
        let g = rgb(&e, 0.2, 0.5);
        assert!(g[0] == g[1] && g[1] == g[2], "no color left: {g:?}");
        e.set_look(Look { brightness: 50.0, ..Default::default() }).unwrap();
        near(rgb(&e, 0.8, 0.5), [192, 192, 192]);
        e.set_look(Look { temperature: 50.0, ..Default::default() }).unwrap();
        let w = rgb(&e, 0.8, 0.5);
        assert!(w[0] > 145 && w[2] < 110, "warmer: {w:?}");
        e.set_look(Look { aspect: Some(1.0), x: 1.0, ..Default::default() }).unwrap();
        assert_eq!(e.size(), Some((32, 32)));
        near(rgb(&e, 0.1, 0.5), [128, 128, 128]);
        let t = e.thumb().unwrap().unwrap();
        assert_eq!((t.width, t.height), (240, 120), "the thumbnail ignores the crop");
        e.clear();
        assert!(e.snapshot().unwrap().is_none());
    }

    /// The camera source runs inside this process here. The memory, the frames and the reader are the real ones.
    #[test]
    fn the_webcam_delivers_the_finished_picture_and_a_placeholder() {
        use windows::Win32::Media::MediaFoundation::*;
        use windows::Win32::System::Com::IClassFactory;
        crate::init().unwrap();
        iris_camera::link::LOCAL.store(true, std::sync::atomic::Ordering::Relaxed);
        let (src, reader) = unsafe {
            let mut p = std::ptr::null_mut();
            iris_camera::DllGetClassObject(&iris_camera::CLSID, &IClassFactory::IID, &mut p).ok().unwrap();
            let act: IMFActivate = IClassFactory::from_raw(p).CreateInstance(None).unwrap();
            let src: IMFMediaSourceEx = act.ActivateObject().unwrap();
            let mut a = std::ptr::null_mut();
            MFCreateVideoSampleAllocatorEx(&IMFVideoSampleAllocator::IID, &mut a).unwrap();
            src.cast::<IMFSampleAllocatorControl>()
                .unwrap()
                .SetDefaultAllocator(0, &IMFVideoSampleAllocator::from_raw(a))
                .unwrap();
            let r = MFCreateSourceReaderFromMediaSource(&src, None).unwrap();
            r.SetStreamSelection(0, true).unwrap();
            r.SetCurrentMediaType(0, None, &r.GetNativeMediaType(0, 1).unwrap()).unwrap();
            (src, r)
        };
        // (Y, U, V) at a point of the next frame.
        let read = |at: &[(f32, f32)]| -> Vec<[u8; 3]> {
            unsafe {
                loop {
                    let (mut flags, mut s) = (0, None);
                    reader.ReadSample(0, 0, None, Some(&mut flags), None, Some(&mut s)).unwrap();
                    assert_eq!(flags & MF_SOURCE_READERF_ERROR.0 as u32, 0);
                    let Some(s) = s else { continue };
                    let b = s.ConvertToContiguousBuffer().unwrap();
                    let (mut p, mut n) = (std::ptr::null_mut(), 0);
                    b.Lock(&mut p, None, Some(&mut n)).unwrap();
                    let d = std::slice::from_raw_parts(p, n as usize);
                    assert_eq!(d.len(), W * H * 3 / 2);
                    let v = at
                        .iter()
                        .map(|(x, y)| {
                            let (x, y) = ((x * W as f32) as usize, (y * H as f32) as usize);
                            let c = W * H + y / 2 * W + x / 2 * 2;
                            [d[y * W + x], d[c], d[c + 1]]
                        })
                        .collect();
                    b.Unlock().unwrap();
                    break v;
                }
            }
        };
        let close =
            |a: [u8; 3], b: [u8; 3]| assert!(a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 2), "{a:?} is not {b:?}");
        const BLACK: [u8; 3] = [16, 128, 128];
        let e = Engine::new(None).unwrap();
        assert!(!e.webcam_beat());
        feed(&e, RED, GREY);
        close(read(&[(0.2, 0.5)])[0], BLACK);
        std::thread::sleep(std::time::Duration::from_millis(250));
        assert!(e.webcam_beat(), "somebody is watching");
        // 2:1 picture, so there is black above and below.
        e.set_webcam(true);
        let settle = || {
            read(&[]);
            read(&[])
        };
        settle();
        let v = read(&[(0.2, 0.5), (0.8, 0.5), (0.5, 0.02)]);
        close(v[0], RED);
        close(v[1], GREY);
        close(v[2], BLACK);
        // Adjustments reach other apps too, even without a new camera frame.
        e.set_look(Look { mirror: true, ..Default::default() }).unwrap();
        settle();
        close(read(&[(0.8, 0.5)])[0], RED);
        let t = std::time::Instant::now();
        while t.elapsed().as_millis() < 900 {
            e.webcam_beat();
            close(read(&[(0.8, 0.5)])[0], RED);
        }
        let t = std::time::Instant::now();
        for _ in 0..30 {
            feed(&e, RED, GREY);
        }
        println!("webcam frame costs {:.1} ms including the test upload", t.elapsed().as_secs_f32() * 1000.0 / 30.0);
        // Phone gone, or the app crashed: the placeholder comes back.
        e.set_webcam(false);
        std::thread::sleep(std::time::Duration::from_millis(600));
        settle();
        close(read(&[(0.8, 0.5)])[0], BLACK);
        assert!(read(&[(0.5, 0.5 - 30.0 / 1080.0 + 8.0 / 1080.0)])[0][0] < 100);
        unsafe {
            src.Shutdown().unwrap();
        }
    }

    /// Every picture in a finished file: its time in milliseconds and (Y, U, V) at the given points.
    fn play(path: &std::path::Path, at: &[(f32, f32)]) -> ((usize, usize), Vec<(i64, Vec<[u8; 3]>)>) {
        use windows::Win32::Media::MediaFoundation::*;
        unsafe {
            let r = MFCreateSourceReaderFromURL(&windows_core::HSTRING::from(path), None).unwrap();
            let v = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
            let t = MFCreateMediaType().unwrap();
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).unwrap();
            t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12).unwrap();
            r.SetCurrentMediaType(v, None, &t).unwrap();
            let size = r.GetNativeMediaType(v, 0).unwrap().GetUINT64(&MF_MT_FRAME_SIZE).unwrap();
            let (w, h) = ((size >> 32) as usize, size as u32 as usize);
            let mut all = vec![];
            loop {
                let (mut flags, mut time, mut s) = (0, 0, None);
                r.ReadSample(v, 0, None, Some(&mut flags), Some(&mut time), Some(&mut s)).unwrap();
                if let Some(s) = s {
                    let stride =
                        (r.GetCurrentMediaType(v).unwrap().GetUINT64(&MF_MT_FRAME_SIZE).unwrap() >> 32) as usize;
                    let b = s.ConvertToContiguousBuffer().unwrap();
                    let (mut p, mut n) = (std::ptr::null_mut(), 0);
                    b.Lock(&mut p, None, Some(&mut n)).unwrap();
                    let d = std::slice::from_raw_parts(p, n as usize);
                    let rows = d.len() * 2 / 3 / stride;
                    all.push((
                        time / 10_000,
                        at.iter()
                            .map(|(x, y)| {
                                let (x, y) = ((x * w as f32) as usize, (y * h as f32) as usize);
                                let c = stride * rows + y / 2 * stride + x / 2 * 2;
                                [d[y * stride + x], d[c], d[c + 1]]
                            })
                            .collect(),
                    ));
                    b.Unlock().unwrap();
                }
                if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                    break ((w, h), all);
                }
            }
        }
    }

    #[test]
    fn a_recording_holds_the_finished_picture_and_survives_a_crash() {
        use crate::record::{rescue, RecordEvent};
        use std::{sync::mpsc, time::Duration};
        crate::init().unwrap();
        let dir = std::env::temp_dir().join(format!("iris-rec-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (e, file, (tx, rx)) = (Engine::new(None).unwrap(), dir.join("Iris a.mp4"), mpsc::channel());
        assert!(e.start_recording(&file, Plan::new(30), |_| {}).is_err(), "nothing to record yet");
        let run = |n: usize| {
            for _ in 0..n {
                feed_sized(&e, 640, 360, RED, GREY);
                std::thread::sleep(Duration::from_millis(33));
            }
        };
        run(1);
        e.start_recording(&file, Plan::new(30), move |x| {
            let _ = tx.send(x);
        })
        .unwrap();
        run(150);
        // What the disk holds at this moment is all a crash would leave.
        std::fs::copy(dir.join("Iris a.recording.mp4"), dir.join("Iris b.recording.mp4")).unwrap();
        // Adjustments made while recording are in the file, and a new shape keeps the file's size.
        e.set_look(Look { mirror: true, ..Default::default() }).unwrap();
        run(20);
        e.set_look(Look { aspect: Some(1.0), ..Default::default() }).unwrap();
        run(20);
        e.stop_recording();
        let mut secs = vec![];
        let done = loop {
            match rx.recv_timeout(Duration::from_secs(10)).unwrap() {
                RecordEvent::Seconds(s) => secs.push(s),
                RecordEvent::Done(r) => break r.unwrap(),
            }
        };
        assert_eq!((&done, dir.join("Iris a.recording.mp4").exists()), (&file, false));
        assert!(secs.windows(2).all(|w| w[1] == w[0] + 1) && secs.len() >= 5, "{secs:?}");
        let near =
            |a: [u8; 3], b: [u8; 3]| assert!(a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 4), "{a:?} is not {b:?}");
        let (size, all) = play(&file, &[(0.3, 0.5), (0.7, 0.5), (0.05, 0.5)]);
        assert_eq!(size, (640, 360));
        println!(
            "{} pictures, last at {} ms, {} bytes",
            all.len(),
            all.last().unwrap().0,
            std::fs::metadata(&file).unwrap().len()
        );
        assert!(all.len() >= 180 && all.windows(2).all(|w| w[1].0 > w[0].0), "{} pictures", all.len());
        near(all[60].1[0], RED);
        near(all[60].1[1], GREY);
        near(all[162].1[0], GREY);
        near(all[162].1[1], RED);
        near(all.last().unwrap().1[2], [16, 128, 128]);
        // The crashed copy is completed at the next start, and foreign files are left alone.
        std::fs::write(dir.join("other.recording.mp4"), b"mine").unwrap();
        std::fs::write(dir.join("Iris c.recording.mp4"), b"not a video").unwrap();
        assert_eq!(rescue(&dir, "Iris "), [dir.join("Iris b.mp4")]);
        assert!(dir.join("other.recording.mp4").exists() && dir.join("Iris c.recording.mp4").exists());
        let (_, saved) = play(&dir.join("Iris b.mp4"), &[(0.3, 0.5)]);
        println!("rescued {} pictures", saved.len());
        assert!(saved.len() >= 60, "{} pictures rescued", saved.len());
        near(saved[30].1[0], RED);
        // Snapshots are plain PNG files.
        let (w, h, px) = e.snapshot().unwrap().unwrap();
        crate::record::save_png(&dir.join("s.png"), w, h, &px).unwrap();
        assert!(std::fs::read(dir.join("s.png")).unwrap().starts_with(b"\x89PNG"));
        crate::record::save_jpeg(&dir.join("s.jpg"), w, h, &px).unwrap();
        assert!(std::fs::read(dir.join("s.jpg")).unwrap().starts_with(b"\xff\xd8\xff"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_recording_can_be_smaller_than_the_picture() {
        use crate::record::{Largest, Quality, RecordEvent};
        use std::{sync::mpsc, time::Duration};
        crate::init().unwrap();
        let (e, file, (tx, rx)) = (
            Engine::new(None).unwrap(),
            std::env::temp_dir().join(format!("iris-small-{}.mp4", std::process::id())),
            mpsc::channel(),
        );
        feed_sized(&e, 1920, 1080, RED, GREY);
        let plan = Plan { fps: 30, quality: Quality::High, largest: Largest::P720 };
        e.start_recording(&file, plan, move |x| {
            let _ = tx.send(x);
        })
        .unwrap();
        for _ in 0..20 {
            feed_sized(&e, 1920, 1080, RED, GREY);
            std::thread::sleep(Duration::from_millis(50));
        }
        e.stop_recording();
        while !matches!(rx.recv_timeout(Duration::from_secs(20)).unwrap(), RecordEvent::Done(r) if r.is_ok()) {}
        assert_eq!(e.size(), Some((1920, 1080)), "the live picture keeps its size");
        let (size, all) = play(&file, &[(0.02, 0.02), (0.98, 0.98)]);
        std::fs::remove_file(file).unwrap();
        assert_eq!(size, (1280, 720));
        for (seen, want) in all.last().unwrap().1.iter().zip([RED, GREY]) {
            assert!(seen.iter().zip(want).all(|(x, y)| x.abs_diff(y) <= 4), "{seen:?} is not {want:?}");
        }
    }

    #[test]
    fn records_without_a_hardware_encoder() {
        use crate::record::{RecordEvent, SOFTWARE};
        use std::{sync::mpsc, time::Duration};
        crate::init().unwrap();
        let (e, file, (tx, rx)) = (
            Engine::new(None).unwrap(),
            std::env::temp_dir().join(format!("iris-soft-{}.mp4", std::process::id())),
            mpsc::channel(),
        );
        feed_sized(&e, 640, 360, RED, GREY);
        SOFTWARE.set(true);
        e.start_recording(&file, Plan::new(30), move |x| {
            let _ = tx.send(x);
        })
        .unwrap();
        for _ in 0..40 {
            feed_sized(&e, 640, 360, RED, GREY);
            std::thread::sleep(Duration::from_millis(33));
        }
        e.stop_recording();
        while !matches!(rx.recv_timeout(Duration::from_secs(20)).unwrap(), RecordEvent::Done(r) if r.is_ok()) {}
        let (_, all) = play(&file, &[(0.3, 0.5)]);
        std::fs::remove_file(file).unwrap();
        assert!(
            all.len() >= 36 && all[20].1[0].iter().zip(RED).all(|(x, y)| x.abs_diff(y) <= 4),
            "{} {:?}",
            all.len(),
            all[20]
        );
    }

    #[test]
    fn pictures_that_arrive_unevenly_stay_in_order() {
        use crate::record::{RecordEvent, SOFTWARE};
        use std::{sync::mpsc, time::Duration};
        crate::init().unwrap();
        let (e, file, (tx, rx)) = (
            Engine::new(None).unwrap(),
            std::env::temp_dir().join(format!("iris-uneven-{}.mp4", std::process::id())),
            mpsc::channel(),
        );
        feed_sized(&e, 640, 360, RED, GREY);
        SOFTWARE.set(true);
        e.start_recording(&file, Plan::new(30), move |x| {
            let _ = tx.send(x);
        })
        .unwrap();
        for wait in [
            5, 120, 5, 60, 300, 300, 5, 33, 300, 15, 33, 1, 1, 15, 5, 120, 33, 33, 33, 120, 5, 1, 1, 300, 15, 5, 5, 5,
            300, 60, 15, 300, 120, 15, 5, 33,
        ] {
            feed_sized(&e, 640, 360, RED, GREY);
            std::thread::sleep(Duration::from_millis(wait));
        }
        e.stop_recording();
        while !matches!(rx.recv_timeout(Duration::from_secs(20)).unwrap(), RecordEvent::Done(r) if r.is_ok()) {}
        let times: Vec<_> = play(&file, &[]).1.into_iter().map(|p| p.0).collect();
        std::fs::remove_file(file).unwrap();
        assert!(times.len() >= 30 && times.windows(2).all(|w| w[1] >= w[0]), "{times:?}");
    }

    /// Decodes the feed the way the page does, and looks at the result.
    fn watch_the_feed() {
        use std::{
            sync::{mpsc, Arc},
            time::Duration,
        };
        crate::init().unwrap();
        let (e, page, (tx, rx)) = (Engine::new(None).unwrap(), Engine::new(None).unwrap(), mpsc::channel());
        let card = has_graphics_card(&page);
        let mut decoder = card.then(|| page.decoder().unwrap());
        let output = |tx: mpsc::Sender<_>| -> Output {
            Arc::new(move |key, time, data: &[u8]| {
                let _ = tx.send((key, time, data.to_vec()));
            })
        };
        e.set_stream(Some(output(tx)));
        let mut times = vec![];
        // Shows `n` pictures and returns which of the ones that came out were full, and how long the slowest took.
        let mut run = |n: usize| {
            let (mut keys, mut slowest) = (vec![], Duration::ZERO);
            for _ in 0..n {
                let t = Instant::now();
                feed_sized(&e, 640, 360, RED, GREY);
                while let Ok((key, time, data)) = rx.recv_timeout(Duration::from_millis(33).saturating_sub(t.elapsed()))
                {
                    slowest = slowest.max(t.elapsed());
                    keys.push(key);
                    times.push(time);
                    assert!(!data.is_empty());
                    if let Some(d) = &mut decoder {
                        d.feed(&data, |f| page.frame(&f, 0, time)).unwrap();
                    }
                }
            }
            (keys, slowest)
        };
        // Opening the encoder takes a moment. Pictures until then are left out.
        let mut first = vec![];
        for _ in 0..30 {
            first = run(5).0;
            if !first.is_empty() {
                break;
            }
        }
        assert!(first[0], "starts with a full picture");
        let (keys, slowest) = run(25);
        println!(
            "{} of 25 pictures, slowest took {:.1} ms, {} full",
            keys.len(),
            slowest.as_secs_f32() * 1e3,
            keys.iter().filter(|k| **k).count()
        );
        if card {
            assert!(keys.len() >= 22, "every picture comes out before the next one goes in: {}", keys.len());
            near(rgb(&page, 0.2, 0.5), [255, 0, 0]);
            near(rgb(&page, 0.8, 0.5), [128, 128, 128]);
        }
        e.refresh_stream();
        assert!(run(40).0.contains(&true), "a new viewer gets a full picture");
        // A new shape gets an encoder of its own, so there are no bars.
        e.set_look(Look { aspect: Some(1.0), mirror: true, ..Default::default() }).unwrap();
        for _ in 0..12 {
            run(10);
            if page.size() == Some((360, 360)) {
                break;
            }
        }
        if card {
            assert_eq!(page.size(), Some((360, 360)));
            near(rgb(&page, 0.8, 0.5), [255, 0, 0]);
        }
        e.set_stream(None);
        run(3);
        assert!(run(10).0.is_empty(), "nothing is encoded when nobody watches");
        assert!(times.windows(2).all(|w| w[1] > w[0]), "{times:?}");
    }
    #[test]
    fn the_feed_delivers_the_finished_picture() {
        watch_the_feed()
    }
    #[test]
    fn the_feed_works_without_a_hardware_encoder() {
        crate::record::SOFTWARE.set(true);
        watch_the_feed()
    }

    #[test]
    fn recording_4k_keeps_up() {
        use crate::record::RecordEvent;
        use std::{sync::mpsc, time::Duration};
        crate::init().unwrap();
        let (e, file, (tx, rx)) = (
            Engine::new(None).unwrap(),
            std::env::temp_dir().join(format!("iris-4k-{}.mp4", std::process::id())),
            mpsc::channel(),
        );
        let t4 = [paint(&e, 3840, 2160, RED, GREY), paint(&e, 3840, 2160, GREY, RED)];
        show(&e, &t4[0], 3840, 2160);
        e.start_recording(&file, Plan::new(30), move |x| {
            let _ = tx.send(x);
        })
        .unwrap();
        let t = Instant::now();
        let mut worst = Duration::ZERO;
        for i in 1..=90 {
            let one = Instant::now();
            show(&e, &t4[i % 2], 3840, 2160);
            if i > 5 {
                worst = worst.max(one.elapsed());
            }
            std::thread::sleep(Duration::from_millis(33 * i as u64).saturating_sub(t.elapsed()));
        }
        println!("90 pictures in {} ms, slowest took {:.1} ms", t.elapsed().as_millis(), worst.as_secs_f32() * 1e3);
        e.stop_recording();
        while !matches!(rx.recv_timeout(Duration::from_secs(20)).unwrap(), RecordEvent::Done(r) if r.is_ok()) {}
        let (size, all) = play(&file, &[]);
        std::fs::remove_file(file).unwrap();
        println!("{} in the file", all.len());
        assert!(size == (3840, 2160) && all.len() >= if has_graphics_card(&e) { 80 } else { 1 }, "{} of 90", all.len());
    }
}
