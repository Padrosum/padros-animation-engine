//! Ortak iskelet üzerinde çizgi karakterler.

mod hats;
mod spec;

pub use spec::{Color, Expression, Spec, Style};

use crate::math::*;
use crate::mesh::{Grid, Shape};
use crate::stage::{Contact, Stage};
use std::sync::OnceLock;

/// Bir ayağın yeri. `plant` yalnız ayak yerdeyken doludur.
#[derive(Clone, Copy, Debug)]
pub struct Foot {
    pub heel: V3,
    pub plant: Option<i64>,
    pub rot: Option<M3>,
}

/// Bir karedeki duruş. Açılar radyan.
#[derive(Clone, Debug, Default)]
pub struct Pose {
    pub yaw: f64,
    pub turn: f64,
    pub nod: f64,
    pub lean: f64,
    pub bank: f64,
    pub bob: f64,
    pub feet: Option<[Foot; 2]>,
    /// Ellerin dünya konumu: sol, sağ.
    pub hands: [Option<V3>; 2],
    /// Aynı karakterden birkaç tane varsa ayırt edici ad.
    pub id: Option<String>,
    pub expression: Option<Expression>,
}

struct HeadForm {
    q: Grid,
    uv: Grid,
    /// Satır başına yanak ağırlığı.
    cheek: Vec<f64>,
}

/// Çeneden tepeye halkalar: kısa düz çene, dolgun yanak, içeri çekik şakak.
fn head_form() -> &'static HeadForm {
    static HEAD: OnceLock<HeadForm> = OnceLock::new();
    HEAD.get_or_init(|| {
        let curve = Pchip::new(
            &[-0.508, -0.502, -0.48, -0.435, -0.36, -0.25, -0.145, -0.06, 0.04, 0.16, 0.29, 0.43, 0.509],
            &[0.0, 0.094, 0.192, 0.287, 0.375, 0.455, 0.501, 0.513, 0.496, 0.464, 0.401, 0.262, 0.0]
                .map(|r: f64| r * r),
        );
        let y: Vec<f64> = linspace(0.0, PI, 47).map(|a| -0.508 * a.cos()).collect();
        let r: Vec<f64> = y.iter().map(|&y| curve.at(y).max(0.0).sqrt()).collect();
        let q = Grid::lathe(&r, &y, 73).map(|p| v(p.x, p.y, p.z * 0.974));
        let uv = q.clone().map(|p| p / v(0.51, 0.47, 0.49));
        let cheek = y.iter().map(|y| (-((y + 0.208) / 0.154).powi(2)).exp()).collect();
        HeadForm { q, uv, cheek }
    })
}

/// Çıplak kafa; profilde kaybolan yanağı kameraya göre dışarı iter.
pub fn skull(s: &mut Stage, head: V3, h: M3, spec: &Spec, slot: f64) {
    let form = head_form();
    let who = spec.style as u8 as f64;
    let view = h.transpose() * unit(s.eye - head);
    let across = unit(v(view.z, 0.0, -view.x));
    let turn = -view.x;
    let size = v(0.962 * spec.ratio / 1.05, 0.935, 0.962);
    let g = Grid::from_fn(form.q.rows, form.q.cols, |i, j| {
        let q = form.q.at(i, j);
        let side = q.dot(across);
        let bulge = form.cheek[i] * (0.023 * turn + 0.011 * side + 0.034 * side * turn * turn)
            + 0.007 * (8.0 * q.y + who).sin() * side.abs();
        let mut p = q + bulge * across;
        p.y += 0.019 * q.x * (who * 2.0 + 0.6).sin();
        h * (p * size) + head
    });
    s.mesh.add(&g, 4, slot, None, Some(&form.uv), true);
}

fn mitten(s: &mut Stage, hand: V3, elbow: V3, d: f64, b: M3) {
    let arm = unit(hand - elbow);
    let m = &mut s.mesh;
    m.ball(hand, V3::splat(0.083), 8, 2.0, M3::IDENTITY, 15, 10);
    let thumb = hand + b.x_axis * (-0.064 * d) + b.z_axis * 0.039;
    m.ball(thumb, V3::splat(0.042), 8, 2.0, M3::IDENTITY, 10, 7);
    m.ball(hand - 0.072 * arm, v(0.071, 0.024, 0.071), 11, 1.0, align(arm), 12, 7);
}

/// Karakteri çizer; kafanın merkezini ve yönünü döndürür. `o` yerdedir.
pub fn pose(s: &mut Stage, t: f64, spec: &Spec, o: V3, p: &Pose) -> (V3, M3) {
    let slot = s.material(spec, p.expression);
    let style = spec.style;
    let a = rot(p.yaw);
    let b = a * roll(p.bank) * tilt(p.lean);
    let phase = (style as u8).min(13) as f64;
    let h = a * rot(p.turn) * roll(p.bank * 1.1 + 0.043 * (t * 4.0 + phase).sin()) * tilt(p.nod);
    let leg = match style {
        Style::Mayor => 1.184,
        Style::Owner => 1.59,
        Style::Waiter => 1.48,
        _ => 1.36,
    };
    let w = match style {
        Style::Mayor => 0.50,
        Style::Owner => 0.31,
        Style::Baker => 0.417,
        _ => 0.36,
    };
    let sway = v(0.031 * (t * 4.0 + phase).sin(), leg + 0.014 * (t * 6.0 + phase).sin() + p.bob, 0.0);
    let hip = o + a * sway;
    let head = hip + b * v(0.0, 1.49, 0.082);
    let body = |x, y, z| hip + b * v(x, y, z);

    s.mesh.shape(
        hip,
        &[0.009, 0.54, 0.78, 0.953, 1.056, 1.01, 0.934, 0.87, 0.61, 0.001].map(|r| r * w),
        &[0.0, 0.003, 0.026, 0.067, 0.25, 0.53, 0.9, 1.02, 1.1, 1.136],
        Shape { c: slot, r: b, n: 33, depth: 0.84, ..Shape::new(5) },
    );
    skull(s, head, h, spec, slot);
    hats::wear(s, t, spec, slot, hats::Rig { head, h, hip, b });

    for (i, d) in [-1.0, 1.0].into_iter().enumerate() {
        let foot =
            p.feet.map_or(Foot { heel: o + a * v(0.194 * d, 0.0, 0.056 * d), plant: Some(0), rot: None }, |f| f[i]);
        let fa = foot.rot.unwrap_or(a);
        let heel = foot.heel;
        let toe = heel + fa * v(0.086 * d, 0.0, 0.205);
        let ankle = heel + UP * 0.041;
        let thigh = body(d * 0.144, 0.06, 0.0);
        let slack = (leg - (thigh - ankle).length()).max(0.0);
        let knee = (thigh + ankle) * 0.5 + a * v(0.033 * d, 0.0, 0.081 + slack * 0.59);
        let m = &mut s.mesh;
        m.limb(ankle, knee, thigh, d, 0.029);
        if style == Style::Mayor {
            let shoe = (heel + toe) / 2.0 + UP * 0.089;
            m.ball(shoe, v(0.123, 0.058, 0.21), 15, 4.0, fa * rot(d * 0.31), 17, 11);
            m.ball(toe + UP * 0.144, V3::splat(0.073), 7, slot, M3::IDENTITY, 15, 10);
            m.ball(heel + fa * v(0.028 * d, 0.145, 0.081), v(0.113, 0.041, 0.087), 7, slot, fa, 15, 10);
        } else {
            m.rod(ankle, toe + UP * 0.041, 0.041, 8, d, 12);
            m.ball(toe + UP * 0.041, V3::splat(0.041), 8, d, M3::IDENTITY, 9, 7);
        }
        s.soles.push((heel, toe));
        if let Some(plant) = foot.plant {
            let actor = p.id.clone().unwrap_or_else(|| spec.name.clone());
            s.contacts.push(Contact { actor, side: d as i32, plant, heel, toe });
        }
        let shoulder = body((w * 0.92f64).min(0.39) * d, 0.872, 0.034);
        let hand = p.hands[i].unwrap_or_else(|| body(d * (w + 0.136), 0.036 + 0.05 * (5.0 * t + d).sin(), 0.094));
        let drop = if hand.y > hip.y + 0.3 { -0.18 } else { -0.02 };
        let elbow = (shoulder + hand) / 2.0 + b * v(0.108 * d, drop, -0.127);
        s.mesh.limb(shoulder, elbow, hand, d, 0.032);
        mitten(s, hand, shoulder, d, b);
    }
    (head, h)
}
