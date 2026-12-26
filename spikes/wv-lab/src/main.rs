//! Throwaway spike. `recv`: WebRTC inside WebView2, frames handed to Rust. `overlay`: native GPU video behind Tauri's UI.
#[path = "../../shared.rs"]
mod shared;
use std::{sync::{*, atomic::*}, time::*};
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, WebMessageReceivedEventHandler};
use windows::{core::*, Win32::{Foundation::*, Graphics::{Direct3D::*, Direct3D11::*, DirectComposition::*, Dxgi::{Common::*, *}}, System::Com::CoTaskMemFree}};

fn device() -> Result<(ID3D11Device, ID3D11DeviceContext)> { unsafe {
    let (mut d, mut c) = (None, None);
    D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d), None, Some(&mut c))?; Ok((d.unwrap(), c.unwrap()))
} }
#[derive(Default)] struct Stat { seen: Vec<f64>, copied: Vec<f64>, host: Vec<f64>, upload: Vec<f64>, n: u32, drops: u32, fmt: String, extra: String, errs: Vec<String>, tex: Option<(ID3D11Texture2D, u32)> }
struct Send_<T>(T); unsafe impl<T> Send for Send_<T> {}

fn recv(app: &tauri::App, secs: u64) {
    let u: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(std::path::Path::new(&std::env::var("LOCALAPPDATA").unwrap()).join("IrisSpike/urls.json")).unwrap()).unwrap();
    let url = u["tailscale"].as_str().unwrap().replace("/?k=", "/rx?k=");
    let w = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into())).title("Iris spike: WebView2 receiver").inner_size(960.0, 540.0).focused(false).build().unwrap();
    let st = Arc::new(Mutex::new(Send_(Stat::default()))); let s2 = st.clone(); let t0 = Instant::now();
    w.with_webview(move |wv| unsafe {
        let (dev, ctx) = device().unwrap();
        // Same COM pointers, different binding crate versions.
        let core: ICoreWebView2 = std::mem::transmute(wv.controller().CoreWebView2().unwrap()); let env0: ICoreWebView2Environment = std::mem::transmute(wv.environment()); let env: ICoreWebView2Environment12 = env0.cast().unwrap();
        let buf = env.CreateSharedBuffer((3840 * 2160 * 3 / 2 * 3) as u64).unwrap(); let mut p = std::ptr::null_mut(); buf.Buffer(&mut p).unwrap();
        let c17: ICoreWebView2_17 = core.cast().unwrap(); let mut posted = false; let mut tok = 0;
        core.add_WebMessageReceived(&WebMessageReceivedEventHandler::create(Box::new(move |_, a| {
            let mut s = PWSTR::null(); a.unwrap().TryGetWebMessageAsString(&mut s)?; let m = s.to_string().unwrap_or_default(); CoTaskMemFree(Some(s.0 as _));
            let now = shared::now_ms(); let mut g = st.lock().unwrap(); let g = &mut g.0;
            let Ok(v) = serde_json::from_str::<serde_json::Value>(&m) else { g.extra = m; return Ok(()) };
            if v["drop"].is_number() { g.drops += 1; } else if let Some(e) = v["err"].as_str() { g.errs.push(e.into()); } else if v["stats"].is_object() { g.extra = v["stats"].to_string(); }
            else if let Some(ts) = v["ts"].as_u64() {
                let (w, h, off) = (v["W"].as_u64().unwrap() as u32, v["H"].as_u64().unwrap() as u32, v["off"].as_u64().unwrap() as usize);
                if g.tex.as_ref().map(|t| t.1) != Some(h) { let mut t = None; dev.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_NV12, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32, ..Default::default() }, None, Some(&mut t))?; g.tex = Some((t.unwrap(), h)); }
                let c = Instant::now(); ctx.UpdateSubresource(&g.tex.as_ref().unwrap().0, 0, None, p.add(off) as _, w, 0); ctx.Flush();
                g.fmt = format!("{} {w}x{h}", v["fmt"].as_str().unwrap_or("?")); g.n += 1;
                if t0.elapsed().as_secs() > 9 { g.upload.push(c.elapsed().as_secs_f64() * 1e3); g.seen.push(v["seen"].as_f64().unwrap_or(-1.0)); g.copied.push((v["copied"].as_u64().unwrap() as u32).wrapping_sub(ts as u32) as f64); g.host.push(now.wrapping_sub(ts as u32) as f64); }
            } Ok(())
        })), &mut tok).unwrap();
        // The page navigates after launch, so hand over the buffer once its document exists.
        core.add_DOMContentLoaded_(move || { if !posted { posted = true; } let _ = c17.PostSharedBufferToScript(&buf, COREWEBVIEW2_SHARED_BUFFER_ACCESS_READ_WRITE, PCWSTR::null()); });
        core.Navigate(&HSTRING::from(url)).unwrap();
    }).unwrap();
    let h = app.handle().clone();
    std::thread::spawn(move || { std::thread::sleep(Duration::from_secs(secs)); let mut g = s2.lock().unwrap(); let g = &mut g.0;
        println!("frames={} dropped={} format={} stats={} errors={:?}", g.n, g.drops, g.fmt, g.extra, g.errs.iter().take(2).collect::<Vec<_>>());
        println!("latency at JS decoded frame   {}\nlatency after copyTo to shared {}\nlatency at Rust                {}\nupload to GPU ms               {}", shared::summary(&mut g.seen), shared::summary(&mut g.copied), shared::summary(&mut g.host), shared::summary(&mut g.upload)); h.exit(0); });
}
trait Dom { unsafe fn add_DOMContentLoaded_(&self, f: impl FnMut() + 'static); }
impl Dom for ICoreWebView2 { unsafe fn add_DOMContentLoaded_(&self, mut f: impl FnMut() + 'static) {
    let c: ICoreWebView2_2 = self.cast().unwrap(); let mut t = 0;
    c.add_DOMContentLoaded(&webview2_com::DOMContentLoadedEventHandler::create(Box::new(move |_, _| { f(); Ok(()) })), &mut t).unwrap();
} }

/// Captures this window only, never the desktop.
fn shot(hwnd: isize, path: &str) { unsafe {
    use windows::Win32::{Graphics::Gdi::*, Storage::Xps::*, UI::WindowsAndMessaging::*};
    let h = HWND(hwnd as _); let mut r = RECT::default(); GetWindowRect(h, &mut r).unwrap(); let (w, hh) = (r.right - r.left, r.bottom - r.top);
    let dc = GetDC(None); let m = CreateCompatibleDC(Some(dc)); let b = CreateCompatibleBitmap(dc, w, hh); SelectObject(m, b.into());
    let ok = PrintWindow(h, m, PRINT_WINDOW_FLAGS(2)).as_bool();
    let mut bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -hh, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let mut px = vec![0u8; (w * hh * 4) as usize]; GetDIBits(m, b, 0, hh as u32, Some(px.as_mut_ptr() as _), &mut bi, DIB_RGB_COLORS);
    let at = |x: i32, y: i32| { let i = ((y * w + x) * 4) as usize; (px[i + 2], px[i + 1], px[i]) };
    println!("own-window capture ok={ok} {w}x{hh}: video area={:?} translucent label={:?} panel={:?}", at(w / 2, hh * 3 / 4), at(60, 88), at(w - 60, hh * 3 / 4));
    let mut f = format!("P6 {w} {hh} 255\n").into_bytes(); for c in px.chunks(4) { f.extend([c[2], c[1], c[0]]); } std::fs::write(path, f).unwrap();
    let _ = DeleteObject(b.into()); let _ = DeleteDC(m); ReleaseDC(None, dc);
} }
fn overlay(app: &tauri::App, secs: u64) {
    let html = "document.documentElement.style.background='transparent';document.body.style.cssText='margin:0;background:transparent;font:16px Segoe UI;color:#eee';document.body.innerHTML='<div style=\"position:fixed;right:0;top:0;bottom:0;width:200px;background:#1b1b1b;padding:16px\">Opaque panel</div><div style=\"position:fixed;left:40px;top:40px;padding:12px;background:rgba(0,0,0,.5)\">Translucent UI over native video</div>'";
    let w = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into())).title("Iris spike: overlay").inner_size(960.0, 540.0).position(80.0, 80.0).transparent(true).focused(false)
        .initialization_script(format!("addEventListener('DOMContentLoaded',()=>{{{html}}})")).build().unwrap();
    let hwnd = w.hwnd().unwrap().0 as isize; let h = app.handle().clone(); let w2 = w.clone();
    std::thread::spawn(move || unsafe {
        let r: Result<()> = (|| {
            let (dev, ctx) = device()?; let dx: IDXGIDevice = dev.cast()?; let f: IDXGIFactory2 = dx.GetAdapter()?.GetParent()?; let sz = w2.inner_size().unwrap();
            let sc = f.CreateSwapChainForComposition(&dev, &DXGI_SWAP_CHAIN_DESC1 { Width: sz.width, Height: sz.height, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2, Scaling: DXGI_SCALING_STRETCH, SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD, AlphaMode: DXGI_ALPHA_MODE_IGNORE, ..Default::default() }, None)?;
            let dc: IDCompositionDevice = DCompositionCreateDevice(&dx)?; let tg = dc.CreateTargetForHwnd(HWND(hwnd as _), false)?; let v = dc.CreateVisual()?; v.SetContent(&sc)?; tg.SetRoot(&v)?; dc.Commit()?;
            let bb: ID3D11Texture2D = sc.GetBuffer(0)?; let mut rt = None; dev.CreateRenderTargetView(&bb, None, Some(&mut rt))?; let rt = rt.unwrap();
            let (t, mut n, mut iv, mut last) = (Instant::now(), 0u32, vec![], Instant::now());
            let out = std::env::args().nth(3); let mut shot_done = false;
            while t.elapsed().as_secs() < secs { if n > 200 && !shot_done { shot_done = true; if let Some(o) = out.clone() { std::thread::spawn(move || shot(hwnd, &o)); } } let x = (n % 120) as f32 / 120.0; ctx.ClearRenderTargetView(&rt, &[0.1 + 0.2 * x, 0.55, 0.35, 1.0]); sc.Present(1, DXGI_PRESENT(0)).ok()?; iv.push(last.elapsed().as_secs_f64() * 1e3); last = Instant::now(); n += 1; }
            println!("inner={}x{} scale={} presented {n} frames in {secs}s, interval_ms {}", sz.width, sz.height, w2.scale_factor().unwrap(), shared::summary(&mut iv)); Ok(())
        })(); if let Err(e) = r { println!("overlay error {e:?}"); } h.exit(0);
    });
}
fn main() {
    let a: Vec<String> = std::env::args().collect(); let secs = a.get(2).and_then(|x| x.parse().ok()).unwrap_or(10); let ov = a.get(1).is_some_and(|x| x == "overlay");
    tauri::Builder::default().setup(move |app| { if ov { overlay(app, secs) } else { recv(app, secs) } let _ = app.get_webview_window("main"); Ok(()) }).run(tauri::generate_context!()).unwrap();
}
#[allow(unused)] static UNUSED: AtomicBool = AtomicBool::new(false);
