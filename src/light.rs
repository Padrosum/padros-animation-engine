//! Güneş ön ayarları ve gölge izdüşümü.

use crate::math::*;
use glam::DMat4;

/// Işık ön ayarı: yön, şafak sıcaklığı, gece/fırtına miktarı.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sun {
    pub dir: V3,
    pub dawn: f64,
    pub storm: f64,
}

pub const NAMES: [&str; 5] = ["dawn", "noon", "dusk", "night", "alpine"];

pub fn sun(name: &str) -> Option<Sun> {
    let (d, dawn, storm) = match name {
        "dawn" => ([-0.942, 0.255, 0.206], 1.0, 0.0),
        "noon" => ([-0.697, 0.68, 0.221], 0.0, 0.0),
        "dusk" => ([0.856, 0.24, -0.35], 0.86, 0.24),
        "night" => ([0.45, 0.62, -0.64], 0.0, 0.94),
        "alpine" => ([-0.824, 0.557, -0.105], 0.0, 0.0),
        _ => return None,
    };
    Some(Sun { dir: unit(V3::from_array(d)), dawn, storm })
}

/// Güneşten dik izdüşüm; derinlik 0..1. `snap` verilirse gölge kenarı teksel ızgarasına oturur.
pub fn projection(o: V3, scale: f64, z: V3, snap: Option<u32>) -> DMat4 {
    let x = unit(UP.cross(z));
    let y = z.cross(x);
    let row = |a: V3, k: f64, add: f64| (a / k).extend(add - (a / k).dot(o));
    let (mut rx, mut ry) = (row(x, scale, 0.0), row(y, scale, 0.0));
    if let Some(size) = snap {
        let half = size as f64 / 2.0;
        rx.w = (rx.w * half).round_ties_even() / half;
        ry.w = (ry.w * half).round_ties_even() / half;
    }
    DMat4::from_cols(rx, ry, row(-z, 2.0 * scale, 0.5), glam::DVec4::W).transpose()
}
