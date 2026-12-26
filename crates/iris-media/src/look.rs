//! Picture settings and the geometry behind them. One description drives every output.
use serde::{Deserialize, Serialize};

/// Sliders run from -50 to 50. Position runs from -1 to 1 and only matters when part of the picture is cut off.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Look {
    pub brightness: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub temperature: f32,
    /// Width divided by height. `None` keeps the camera's shape.
    pub aspect: Option<f32>,
    pub zoom: f32,
    pub x: f32,
    pub y: f32,
    /// Quarter turns clockwise.
    pub turns: i32,
    pub mirror: bool,
}

impl Default for Look {
    fn default() -> Self {
        Self { brightness: 0.0, contrast: 0.0, saturation: 0.0, temperature: 0.0, aspect: None, zoom: 1.0, x: 0.0, y: 0.0, turns: 0, mirror: false }
    }
}

/// Where each point of the finished picture comes from in the camera picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View { pub width: u32, pub height: u32, pub u: [f32; 3], pub v: [f32; 3] }

impl View {
    /// `turned` is the rotation the phone reports, in quarter turns clockwise.
    pub fn new(w: u32, h: u32, turned: i32, l: &Look) -> Self {
        let t = (turned + l.turns).rem_euclid(4);
        let (ow, oh) = if t % 2 == 0 { (w as f32, h as f32) } else { (h as f32, w as f32) };
        // Largest area of the wanted shape, then zoomed around the chosen position.
        let a = l.aspect.filter(|a| a.is_finite() && *a > 0.05).unwrap_or(ow / oh);
        let (fw, fh) = if a < ow / oh { (oh * a / ow, 1.0) } else { (1.0, ow / a / oh) };
        let z = l.zoom.clamp(1.0, 8.0);
        let (rw, rh) = (fw / z, fh / z);
        let (cx, cy) = (0.5 + l.x.clamp(-1.0, 1.0) * (1.0 - rw) / 2.0, 0.5 + l.y.clamp(-1.0, 1.0) * (1.0 - rh) / 2.0);
        // Upright position as [x, y, constant] of the finished picture.
        let s = if l.mirror { -1.0 } else { 1.0 };
        let (px, py) = ([rw * s, 0.0, cx - rw * s / 2.0], [0.0, rh, cy - rh / 2.0]);
        let flip = |p: [f32; 3]| [-p[0], -p[1], 1.0 - p[2]];
        let (u, v) = match t { 0 => (px, py), 1 => (py, flip(px)), 2 => (flip(px), flip(py)), _ => (flip(py), px) };
        let even = |x: f32| ((x / 2.0).round() as u32 * 2).max(2);
        Self { width: even(fw * ow), height: even(fh * oh), u, v }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(v: &View, x: f32, y: f32) -> (f32, f32) {
        let r = |p: [f32; 3]| ((p[0] * x + p[1] * y + p[2]) * 1000.0).round() / 1000.0;
        (r(v.u), r(v.v))
    }
    #[test]
    fn untouched_picture_maps_onto_itself() {
        let v = View::new(1920, 1080, 0, &Look::default());
        assert_eq!((v.width, v.height, at(&v, 0.0, 0.0), at(&v, 1.0, 1.0)), (1920, 1080, (0.0, 0.0), (1.0, 1.0)));
    }
    #[test]
    fn turning_and_mirroring() {
        let l = Look { turns: 1, ..Default::default() };
        let v = View::new(1920, 1080, 0, &l);
        // Clockwise: the bottom-left corner of the camera picture ends up top-left.
        assert_eq!((v.width, v.height, at(&v, 0.0, 0.0), at(&v, 1.0, 0.0)), (1080, 1920, (0.0, 1.0), (0.0, 0.0)));
        assert_eq!(View::new(1920, 1080, 1, &Look { turns: -1, ..l }), View::new(1920, 1080, 0, &Look::default()));
        let m = View::new(1920, 1080, 0, &Look { mirror: true, ..Default::default() });
        assert_eq!((at(&m, 0.0, 0.0), at(&m, 1.0, 1.0)), ((1.0, 0.0), (0.0, 1.0)));
        assert_eq!(at(&View::new(100, 100, 2, &Look::default()), 0.0, 0.0), (1.0, 1.0));
    }
    #[test]
    fn crop_and_position_stay_inside_the_picture() {
        let sq = Look { aspect: Some(1.0), x: 1.0, ..Default::default() };
        let v = View::new(1920, 1080, 0, &sq);
        assert_eq!((v.width, v.height, at(&v, 1.0, 1.0)), (1080, 1080, (1.0, 1.0)));
        for (turns, aspect, zoom, x, y) in [(0, Some(9.0 / 16.0), 3.0, -5.0, 9.0), (1, Some(4.0 / 3.0), 1.0, 1.0, -1.0), (3, None, 99.0, 1.0, 1.0), (2, Some(f32::NAN), 0.0, 0.0, 0.0)] {
            let v = View::new(1920, 1080, 0, &Look { turns, aspect, zoom, x, y, ..Default::default() });
            for (a, b) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] { let p = at(&v, a, b); assert!((0.0..=1.0).contains(&p.0) && (0.0..=1.0).contains(&p.1), "{p:?}"); }
        }
    }
}
