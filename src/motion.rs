//! Yürüyüş, adımlar ve jestler.

use crate::character::{Foot, Pose, Spec, pose};
use crate::math::*;
use crate::stage::Stage;

/// Adım evresinden iki ayak üretir. Basan ayak, öteki yere inene kadar kıpırdamaz.
/// `at(adım, yön)` basılacak noktayı, `heading(adım)` ayağın yönünü verir.
pub fn steps<E>(
    phase: f64,
    contact: f64,
    mut at: impl FnMut(i64, f64) -> Result<V3, E>,
    mut heading: Option<impl FnMut(i64) -> Result<f64, E>>,
) -> Result<[Foot; 2], E> {
    let mut foot = |d: f64| {
        let offset = if d < 0.0 { 0 } else { 1 };
        let n = 2 * ((phase - offset as f64) / 2.0).floor() as i64 + offset;
        let u = phase - n as f64;
        let w = ease(contact, 2.0, u);
        let lift = if contact == 1.0 { 0.28 } else { 0.54 };
        let rot = match &mut heading {
            Some(f) => Some(rot(lerp(f(n)?, f(n + 2)?, w))),
            None => None,
        };
        Ok(Foot {
            heel: at(n, d)?.lerp(at(n + 2, d)?, w) + UP * (lift * (w * PI).sin()),
            plant: (u <= contact).then_some(n),
            rot,
        })
    };
    Ok([foot(-1.0)?, foot(1.0)?])
}

pub fn turn(t: f64, start: f64, end: f64, a: f64, b: f64) -> f64 {
    lerp(a, b, ease(start, end, t))
}
/// 0'dan 1'e çıkıp geri inen zarf.
pub fn gesture(t: f64, start: f64, end: f64) -> f64 {
    (PI * ease(start, end, t)).sin()
}

#[derive(Clone, Copy, Debug)]
pub struct Walk {
    pub origin: V3,
    pub yaw: f64,
    /// Adım boyu (dünya birimi) ve saniyedeki adım sayısı.
    pub stride: f64,
    pub cadence: f64,
    pub running: bool,
    /// Sağ elin sallama miktarı, 0..1.
    pub wave: f64,
}

impl Default for Walk {
    fn default() -> Self {
        Self { origin: V3::ZERO, yaw: 0.0, stride: 0.85, cadence: 2.3, running: false, wave: 0.0 }
    }
}

/// Düz çizgide yürütür. `extra` içinden dönüş, baş eğme, ifade ve ad alınır.
pub fn walk(s: &mut Stage, t: f64, spec: &Spec, w: Walk, extra: Pose) -> (V3, M3) {
    let phase = t * w.cadence;
    let a = rot(w.yaw);
    let run = if w.running { 1.0 } else { 0.0 };
    let at = |j: i64, d: f64| {
        Ok::<_, std::convert::Infallible>(w.origin + a * v(0.17 * d, 0.0, (j as f64 + 0.5) * w.stride))
    };
    let none = None::<fn(i64) -> Result<f64, std::convert::Infallible>>;
    let Ok(feet) = steps(phase, if w.running { 0.69 } else { 1.0 }, at, none);
    let o = w.origin + a.z_axis * phase * w.stride;
    let swing = (phase * PI).cos();
    let hand = |d: f64| o + a * v(0.476 * d, 1.52 + 0.22 * run + 0.13 * swing * swing, 0.12 + d * swing * 0.48);
    let hello = o + a * v(0.75 + 0.14 * (t * 16.0).sin(), 2.71, 0.32);
    let p = Pose {
        yaw: w.yaw,
        feet: Some(feet),
        hands: [Some(hand(-1.0)), Some(hand(1.0).lerp(hello, w.wave))],
        bob: (if w.running { 0.14 } else { 0.07 }) * (phase * PI).sin().powi(2),
        lean: if w.running { 0.16 } else { 0.043 },
        bank: 0.054 * swing,
        ..extra
    };
    pose(s, t, spec, o, &p)
}
