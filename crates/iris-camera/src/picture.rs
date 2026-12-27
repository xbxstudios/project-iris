//! What the webcam shows, the same on every system.
pub const W: usize = 1920;
pub const H: usize = 1080;
/// One NV12 frame: a full-size brightness plane, then a half-size color plane.
pub const LEN: usize = W * H * 3 / 2;

/// Shown while no phone is connected: a quiet camera outline on black.
pub fn placeholder() -> Vec<u8> {
    let mut d = vec![16u8; LEN];
    d[W * H..].fill(128);
    // Distance to a rounded box, and to a circle. The outline is where one of them is near zero.
    let boxed = |x: f32, y: f32, w: f32, h: f32, r: f32| {
        let (a, b) = ((x.abs() - w + r).max(0.0), (y.abs() - h + r).max(0.0));
        (a * a + b * b).sqrt() + (x.abs() - w + r).max(y.abs() - h + r).min(0.0) - r
    };
    let ink = |x: usize, y: usize| {
        let (x, y) = (x as f32 + 0.5 - W as f32 / 2.0, y as f32 + 0.5 - H as f32 / 2.0);
        let body = boxed(x, y - 8.0, 104.0, 74.0, 28.0).min(boxed(x, y + 66.0, 40.0, 22.0, 12.0));
        let line = |d: f32| (4.5 - d.abs() + 0.5).clamp(0.0, 1.0);
        line(body).max(line((x * x + (y - 8.0).powi(2)).sqrt() - 34.0))
    };
    // The app's light violet, dimmed so it stays in the background.
    let (ly, lu, lv) = (92.0, 158.0, 134.0);
    for y in H / 2 - 100..H / 2 + 100 {
        for x in W / 2 - 120..W / 2 + 120 {
            let a = ink(x, y);
            d[y * W + x] = (16.0 + (ly - 16.0) * a) as u8;
            if x % 2 == 0 && y % 2 == 0 {
                let i = W * H + y / 2 * W + x;
                d[i] = (128.0 + (lu - 128.0) * a) as u8;
                d[i + 1] = (128.0 + (lv - 128.0) * a) as u8;
            }
        }
    }
    d
}
