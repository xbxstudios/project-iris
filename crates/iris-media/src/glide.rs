//! Where the preview sits in the window, and how it moves there together with the interface.
use serde::Deserialize;
use std::time::Instant;
use ts_rs::TS;

/// Where the picture belongs in the window, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, TS)]
pub struct Place {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub radius: f32,
    /// Left, top, right and bottom of the preview section around it. The blurred copy fills that and nothing else.
    pub stage: [f32; 4],
    #[serde(default)]
    pub glide: bool,
}

/// The interface moves its panel with the same curve (`--smooth` in the stylesheet), sampled at equal steps, and for as
/// long (`GLIDE` in `app.tsx`).
pub(crate) const CURVE: [f32; 37] = [
    0.0, 0.029, 0.097, 0.186, 0.282, 0.376, 0.466, 0.547, 0.619, 0.682, 0.736, 0.782, 0.821, 0.854, 0.881, 0.903,
    0.921, 0.936, 0.949, 0.959, 0.967, 0.973, 0.979, 0.983, 0.986, 0.989, 0.991, 0.993, 0.995, 0.996, 0.997, 0.997,
    0.998, 0.998, 0.999, 0.999, 1.0,
];
pub(crate) const GLIDE: f32 = 0.4;
pub(crate) const STEP: f32 = GLIDE / (CURVE.len() - 1) as f32;

pub(crate) type Rect = [f32; 4]; // left, top, right, bottom

fn eased(secs: f32) -> f32 {
    let p = (secs / STEP).max(0.0);
    let i = p as usize;
    if i + 1 >= CURVE.len() {
        1.0
    } else {
        CURVE[i] + (CURVE[i + 1] - CURVE[i]) * (p - i as f32)
    }
}
fn mix(a: Rect, b: Rect, t: f32) -> Rect {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// The way from where the picture was to where it belongs.
#[derive(Debug, Clone, Default)]
pub struct Glide {
    from: Rect,
    pub(crate) to: Rect,
    start: Option<Instant>,
    pub radius: f32,
}
impl Glide {
    /// Left, top, right and bottom at this moment.
    pub fn now(&self) -> [f32; 4] {
        self.start.map_or(self.to, |s| mix(self.from, self.to, eased(s.elapsed().as_secs_f32())))
    }
    pub fn to(&self) -> [f32; 4] {
        self.to
    }
    pub fn moving(&self) -> bool {
        self.start.is_some_and(|s| s.elapsed().as_secs_f32() < GLIDE)
    }
    /// Heads for a new place from wherever the picture is right now. Gives the start, the end, and whether it glides or jumps.
    pub fn place(&mut self, p: Place) -> ([f32; 4], [f32; 4], bool) {
        let (from, to) = (self.now(), [p.x, p.y, p.x + p.w, p.y + p.h]);
        let shape = |r: Rect| (r[2] - r[0]) / (r[3] - r[1]).max(1.0);
        // A new shape would stretch on the way, so that case jumps.
        self.head(to, p.radius, p.glide && (shape(from) / shape(to) - 1.0).abs() < 0.02)
    }
    /// The same for the preview section. It changes its shape, because only its left edge moves.
    pub fn stage(&mut self, p: Place) -> ([f32; 4], [f32; 4], bool) {
        self.head(p.stage, p.radius, p.glide)
    }
    fn head(&mut self, to: Rect, radius: f32, glide: bool) -> (Rect, Rect, bool) {
        let from = self.now();
        let glide = glide && from[2] > from[0];
        *self = Self { from, to, start: glide.then(Instant::now), radius };
        (from, to, glide)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn glide_starts_and_ends_in_place() {
        assert_eq!((eased(0.0), eased(GLIDE), eased(9.0)), (0.0, 1.0, 1.0));
        assert!((1..100).all(|i| eased(i as f32 / 100.0 * GLIDE) >= eased((i - 1) as f32 / 100.0 * GLIDE)));
        assert_eq!(mix([0.0, 0.0, 10.0, 10.0], [10.0, 0.0, 30.0, 20.0], 0.5), [5.0, 0.0, 20.0, 15.0]);
    }
}
