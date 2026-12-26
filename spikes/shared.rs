// Throwaway spike code: layout shared by the camera source (service) and the host (app).
#![allow(dead_code)]
use std::sync::atomic::*;

pub const W: u32 = 1920;
pub const H: u32 = 1080;
pub const NV12_LEN: usize = (W * H * 3 / 2) as usize;
pub const SLOTS: usize = 3;
pub const CTL_NAME: &str = "Global\\IrisSpike.Ctl";
pub const EVT_NAME: &str = "Global\\IrisSpike.Frame";
pub const TEX_NAME: &str = "Global\\IrisSpike.Tex";
pub const CTL_BYTES: usize = 4096 + NV12_LEN * SLOTS;
pub const CLSID_STR: &str = "{7B1D6B0E-5C0F-4E0B-9B52-1F0C5A7E1A01}";
pub const CLSID: u128 = 0x7B1D6B0E_5C0F_4E0B_9B52_1F0C5A7E1A01;

#[repr(C)]
pub struct Ctl {
    pub producer_beat: AtomicU64, // GetTickCount64 of last frame
    pub seq: AtomicU64,
    pub latest: AtomicU32,
    pub mode: AtomicU32, // 1 = CPU memory, 2 = GPU texture
    pub generation: AtomicU32, // changes when textures are recreated
    pub src_pid: AtomicU32,
    pub src_session: AtomicU32,
    pub last_hr: AtomicI32,
    pub delivered: AtomicU64,
    pub placeholders: AtomicU64,
    pub gpu_copies: AtomicU64,
    pub cpu_copies: AtomicU64,
}
pub fn slot_offset(i: usize) -> usize { 4096 + i * NV12_LEN }

pub fn now_ms() -> u32 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u32
}
/// 40 cells along the top edge: 32 bits of time plus an 8-bit check.
pub fn draw_code(y: &mut [u8], stride: usize, w: usize, ms: u32) {
    let b = ms.to_be_bytes();
    let v = ((ms as u64) << 8) | (b[0] ^ b[1] ^ b[2] ^ b[3] ^ 0x5a) as u64;
    for i in 0..40 {
        let lum = if v >> (39 - i) & 1 == 1 { 235 } else { 16 };
        let (x0, x1) = (i * w / 40, (i + 1) * w / 40);
        for row in 0..64 { y[row * stride + x0..row * stride + x1].fill(lum); }
    }
}
pub fn read_code(y: &[u8], stride: usize, w: usize, h: usize) -> Option<u32> {
    let row = (32 * h / 1080).max(4);
    let mut v = 0u64;
    for i in 0..40 { v = v << 1 | (y[row * stride + (2 * i + 1) * w / 80] > 125) as u64; }
    let ms = (v >> 8) as u32;
    let b = ms.to_be_bytes();
    ((b[0] ^ b[1] ^ b[2] ^ b[3] ^ 0x5a) == v as u8).then_some(ms)
}
pub fn summary(v: &mut Vec<f64>) -> String {
    if v.is_empty() { return "no samples".into(); }
    v.sort_by(|a, b| a.total_cmp(b));
    let p = |q: f64| v[((v.len() - 1) as f64 * q) as usize];
    format!("n={} p50={:.1} p95={:.1} p99={:.1} max={:.1}", v.len(), p(0.5), p(0.95), p(0.99), p(1.0))
}
