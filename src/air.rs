//! Kar, nefes, duman, kar tozu ve kırık parçalar.

use crate::math::*;
use crate::mesh::{Grid, Mesh};
use crate::rng::Rng;
use std::sync::OnceLock;

/// Tek parçacık: konum, yarıçap, saydamlık, tür, gürültü tohumu.
pub type Particle = [f32; 7];

pub const FLAKE: f64 = 0.0;
pub const POWDER: f64 = 1.0;
pub const STEAM: f64 = 2.0;
pub const SMOKE: f64 = 3.0;

#[derive(Clone, Debug, Default)]
pub struct Air {
    pub rows: Vec<Particle>,
}

impl Air {
    pub fn emit(&mut self, p: V3, r: f64, a: f64, kind: f64, seed: f64) {
        self.rows.push([p.x, p.y, p.z, r, a, kind, seed].map(|x| x as f32));
    }
    pub fn breath(&mut self, head: V3, h: M3, t: f64) {
        for i in 0..19 {
            let u = (i as f64 / 19.0 + t * 1.67).rem_euclid(1.0);
            let p = head + h * v(0.032 * (9.0 * u).cos(), -0.228 + u * 0.284, 0.57 + 0.88 * u);
            let a = 0.132 * (1.0 - u) * (0.64 + 0.36 * (7.0 * t).sin());
            self.emit(p, 0.046 + 0.155 * u, a, STEAM, u);
        }
    }
    pub fn smoke(&mut self, o: V3, t: f64, r: f64) {
        for i in 0..35 {
            let a = i as f64 / 35.0;
            let u = (a + t * 0.51).rem_euclid(1.0);
            let p = v(0.71 * u + 0.072 * (9.0 * u + t * 4.0).cos(), u * 2.9, 0.13 * (10.0 * u).sin());
            let alpha = if r > 3.0 { 0.78 } else { 0.38 };
            self.emit(o + r * p, r * (0.18 + 0.58 * u), alpha * (1.0 - u), SMOKE, a);
        }
    }
    /// Kamerayı saran, döngülü kar hacmi.
    pub fn snow(&mut self, eye: V3, t: f64, count: usize, span: f64) {
        let [a, b, c, d, e] = columns(128, count);
        for i in 0..count {
            let p = v(a[i] * span + t * 0.53, b[i] * span - t * 1.6, c[i] * span + t * 0.13);
            let p = eye + (p - eye).map(|x| x.rem_euclid(span)) - V3::splat(span * 0.5);
            self.emit(p, 0.009 + 0.028 * d[i].powi(3), 0.5 + 0.48 * e[i], FLAKE, e[i]);
        }
    }
    /// Kar patlaması; `age` 0..1 dışında bir şey üretmez.
    pub fn powder(&mut self, o: V3, age: f64, size: f64) {
        if !(0.0..1.0).contains(&age) {
            return;
        }
        let [a, b, c, d] = columns(268, 90);
        for i in 0..90 {
            let p = v(a[i] * 2.0 - 1.0, 2.0 * b[i] - age, c[i] * 2.0 - 1.0);
            let r = size * (0.045 + 0.32 * age) * (0.5 + d[i]);
            self.emit(o + size * age * p, r, 0.55 * (1.0 - age), POWDER, a[i]);
        }
    }
}

fn columns<const N: usize>(seed: u32, count: usize) -> [Vec<f64>; N] {
    let mut rng = Rng::new(seed);
    std::array::from_fn(|_| (0..count).map(|_| rng.random()).collect())
}

/// Kırık kar/buz blokları.
pub fn chunks() -> &'static [Grid] {
    static CHUNKS: OnceLock<Vec<Grid>> = OnceLock::new();
    CHUNKS.get_or_init(|| {
        let mut rng = Rng::new(42);
        const SCALE: [f64; 7] = [0.0, 0.81, 0.94, 1.0, 0.946, 0.83, 0.0];
        const Y: [f64; 7] = [-0.97, -0.97, -0.79, 0.72, 0.93, 1.0, 1.0];
        (0..129)
            .map(|_| {
                let a: [f64; 6] = std::array::from_fn(|i| i as f64 * PI / 3.0 + rng.range(-0.2, 0.2));
                let corner: [V3; 6] = std::array::from_fn(|i| v(a[i].sin(), 0.0, a[i].cos()) * rng.range(0.78, 1.22));
                let ring: [V3; 12] = std::array::from_fn(|i| {
                    let j = i / 2;
                    let next = if i % 2 == 0 { (j + 5) % 6 } else { (j + 1) % 6 };
                    corner[j].lerp(corner[next], 0.087)
                });
                let mut p = Grid::from_fn(7, 13, |i, j| {
                    let q = ring[j % 12] * SCALE[i];
                    v(q.x, Y[i], q.z)
                });
                for i in 2..4 {
                    for j in 0..12 {
                        let r = 0.057;
                        p.p[i * 13 + j] += v(rng.range(-r, r), rng.range(-r, r), rng.range(-r, r));
                    }
                    p.p[i * 13 + 12] = p.p[i * 13];
                }
                p
            })
            .collect()
    })
}

pub fn slab(m: &mut Mesh, i: usize, center: V3, size: V3, r: M3) {
    let all = chunks();
    let i = i % all.len();
    let q = all[i].clone().map(|p| p * size);
    m.add(&q.place(r, center), 43, (71.0 * i as f64).sin(), None, Some(&q), true);
}
