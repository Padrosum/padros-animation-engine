//! Saç, şapka ve aksesuarlar.

use super::{Spec, Style};
use crate::math::*;
use crate::mesh::{Grid, Mesh, Shape};
use crate::stage::Stage;

#[derive(Clone, Copy)]
pub struct Rig {
    pub head: V3,
    pub h: M3,
    pub hip: V3,
    pub b: M3,
}

impl Rig {
    fn on_head(&self, x: f64, y: f64, z: f64) -> V3 {
        self.head + self.h * v(x, y, z)
    }
    fn on_body(&self, x: f64, y: f64, z: f64) -> V3 {
        self.hip + self.b * v(x, y, z)
    }
}

/// Tornalanmış şapka parçası.
struct Part<'a> {
    k: i32,
    n: usize,
    depth: f64,
    r: &'a [f64],
    y: &'a [f64],
}

fn part<'a>(k: i32, n: usize, depth: f64, r: &'a [f64], y: &'a [f64]) -> Part<'a> {
    Part { k, n, depth, r, y }
}

pub fn wear(s: &mut Stage, t: f64, spec: &Spec, slot: f64, rig: Rig) {
    let Rig { head, h, .. } = rig;
    // Tornalanmış parçalar tablo hâlinde; gerisi aşağıda elle kuruluyor.
    let parts: &[Part] = match spec.style {
        Style::Skier => &[
            part(
                6,
                61,
                0.913,
                &[0.02, 0.52, 0.513, 0.471, 0.403, 0.28, 0.13, 0.01],
                &[0.206, 0.206, 0.31, 0.397, 0.47, 0.516, 0.531, 0.534],
            ),
            part(
                7,
                61,
                0.935,
                &[0.01, 0.563, 0.58, 0.58, 0.564, 0.42, 0.001],
                &[0.154, 0.154, 0.184, 0.28, 0.293, 0.297, 0.297],
            ),
        ],
        Style::Fur => &[
            part(
                6,
                49,
                1.0,
                &[0.01, 0.50, 0.53, 0.52, 0.45, 0.27, 0.01],
                &[0.148, 0.148, 0.23, 0.46, 0.548, 0.59, 0.594],
            ),
            part(7, 49, 1.0, &[0.01, 0.592, 0.613, 0.606, 0.01], &[0.115, 0.115, 0.163, 0.252, 0.252]),
        ],
        Style::Knit => &[
            part(
                6,
                49,
                1.0,
                &[0.01, 0.5, 0.477, 0.39, 0.29, 0.145, 0.01],
                &[0.199, 0.2, 0.323, 0.445, 0.501, 0.534, 0.54],
            ),
            part(7, 49, 1.0, &[0.01, 0.51, 0.51, 0.499, 0.01], &[0.171, 0.171, 0.229, 0.311, 0.311]),
        ],
        Style::Mayor => &[
            part(
                6,
                41,
                1.0,
                &[0.01, 0.507, 0.518, 0.496, 0.438, 0.32, 0.19, 0.01],
                &[0.152, 0.152, 0.234, 0.316, 0.426, 0.469, 0.487, 0.494],
            ),
            part(7, 41, 0.93, &[0.01, 0.54, 0.554, 0.548, 0.01], &[0.084, 0.084, 0.147, 0.252, 0.256]),
        ],
        Style::Gunner => &[part(
            6,
            43,
            1.0,
            &[0.02, 0.478, 0.497, 0.462, 0.418, 0.274, 0.001],
            &[0.144, 0.144, 0.276, 0.462, 0.599, 0.691, 0.737],
        )],
        Style::Baker => &[
            part(
                6,
                49,
                1.0,
                &[0.01, 0.446, 0.475, 0.49, 0.514, 0.52, 0.486, 0.348, 0.01],
                &[0.216, 0.216, 0.25, 0.69, 0.718, 0.895, 0.981, 1.037, 1.05],
            ),
            part(7, 49, 1.0, &[0.01, 0.477, 0.48, 0.01], &[0.213, 0.213, 0.311, 0.311]),
        ],
        Style::Bowler => &[
            part(
                6,
                53,
                1.0,
                &[0.01, 0.478, 0.478, 0.444, 0.355, 0.217, 0.01],
                &[0.224, 0.224, 0.378, 0.478, 0.556, 0.589, 0.601],
            ),
            part(7, 55, 1.0, &[0.01, 0.531, 0.571, 0.579, 0.522, 0.01], &[0.202, 0.202, 0.222, 0.255, 0.25, 0.25]),
        ],
        Style::Brim | Style::Scarf => &[
            part(6, 45, 1.0, &[0.01, 0.464, 0.463, 0.447, 0.412, 0.01], &[0.286, 0.286, 0.36, 0.541, 0.603, 0.62]),
            part(7, 57, 1.0, &[0.01, 0.642, 0.722, 0.721, 0.624, 0.01], &[0.272, 0.272, 0.301, 0.327, 0.316, 0.316]),
        ],
        _ => &[],
    };
    for p in parts {
        s.mesh.shape(head, p.r, p.y, Shape { k: p.k, c: slot, r: h, n: p.n, depth: p.depth });
    }

    match spec.style {
        Style::Skier => s.mesh.ball(rig.on_head(-0.078, 0.529, 0.0), V3::splat(0.071), 6, slot, h, 21, 15),
        Style::Curl => curl(&mut s.mesh, slot, rig),
        Style::Swept => {
            hair(&mut s.mesh, head, h, -1.0, slot);
            for d in [-1.0, 1.0] {
                let o = rig.on_head(d * 0.185 + 0.041, 0.349 - 0.031 * d, 0.24);
                s.mesh.ball(o, v(0.277 - 0.046 * d, 0.129, 0.222), 6, slot, h * roll(-d * 0.364), 33, 17);
            }
        }
        Style::Guest => hair(&mut s.mesh, head, h, 1.0, slot),
        Style::Mayor => stocking(&mut s.mesh, t, slot, rig),
        Style::Gunner => gunner(s, t, slot, rig),
        Style::Owner | Style::Waiter | Style::Driver => {
            hair(&mut s.mesh, head, h, if spec.style == Style::Owner { 1.0 } else { -1.0 }, slot);
            formal(&mut s.mesh, spec.style, rig);
        }
        Style::Flat => {
            let q = Grid::lathe(
                &[0.01, 0.507, 0.525, 0.508, 0.42, 0.287, 0.01],
                &[0.207, 0.207, 0.336, 0.469, 0.598, 0.698, 0.722],
                49,
            )
            .map(|p| {
                let z = p.z + 0.077 * (p.y * 5.0).sin();
                v(p.x, p.y - 0.169 * z, z)
            });
            s.mesh.add(&q.place(h, head), 6, slot, None, Some(&q), true);
            s.mesh.shape(
                rig.on_head(0.0, 0.0, 0.119),
                &[0.01, 0.491, 0.498, 0.487, 0.01],
                &[0.192, 0.192, 0.216, 0.242, 0.242],
                Shape { k: 7, c: slot, r: h, n: 49, depth: 1.22 },
            );
        }
        _ => {}
    }
}

/// Şakaklarda alçalan, enseyi saran saç çizgisi.
fn hair(m: &mut Mesh, head: V3, h: M3, side: f64, slot: f64) {
    let a: Vec<f64> = linspace(0.0, 2.0 * PI, 81).collect();
    let line: Vec<f64> = a
        .iter()
        .map(|a| {
            let c = a.cos();
            let l = 0.295 + 0.026 * (4.0 * a + 0.8 * side).cos()
                - 0.305 * (1.0 - c)
                - 0.12 * (-((c - 0.34) / 0.14).powi(2)).exp();
            (l / 0.53).acos()
        })
        .collect();
    let q = Grid::from_fn(17, 81, |i, j| {
        // İlk satır kenarı içeri kıvırır, kalanlar kenardan tepeye çıkar.
        let row = if i == 0 { 15 } else { 16 - i };
        let angle = row as f64 / 15.0 * line[j];
        let p = v(0.546 * angle.sin() * a[j].sin(), 0.535 * angle.cos(), 0.525 * angle.sin() * a[j].cos());
        if i == 0 { p * 0.865 } else { p }
    });
    m.add(&q.place(h, head), 6, slot, None, Some(&q), true);
}

fn curl(m: &mut Mesh, slot: f64, rig: Rig) {
    let mut prev = rig.on_head(0.0, 0.448, 0.0);
    for a in linspace(0.0, 1.6 * PI, 24) {
        let tip =
            rig.on_head(0.095 - 0.094 * a.cos() * (-0.15 * a).exp(), 0.574 + 0.087 * a.sin() * (-0.12 * a).exp(), 0.0);
        m.rod(prev, tip, 0.022, 17, slot, 9);
        m.ball(tip, V3::splat(0.022), 17, slot, M3::IDENTITY, 8, 6);
        prev = tip;
    }
}

/// Uçuşan uzun külah ve ponponu.
fn stocking(m: &mut Mesh, t: f64, slot: f64, rig: Rig) {
    let a: Vec<f64> = linspace(0.0, 1.0, 18).collect();
    let q = Grid::from_fn(18, 18, |i, j| {
        let a = a[i];
        let p = v(0.07 + 0.574 * a, 0.39 + 0.139 * (a * PI).sin() - 0.155 * a, -0.05 * a);
        if i == 0 || i == 17 {
            return p;
        }
        let ang = 2.0 * PI * j as f64 / 17.0;
        let r = (0.216 * (1.0 - a) + 0.039) * (a * 6.0).min(1.0);
        p + r * (v((a * 2.15).sin(), (a * 2.15).cos(), 0.0) * ang.cos() + V3::Z * ang.sin())
    });
    m.add(&q.place(rig.h, rig.head), 6, slot, None, Some(&q), true);
    let pom = rig.on_head(0.675, 0.192 + 0.052 * (16.0 * t).sin(), -0.039);
    m.ball(pom, V3::splat(0.148), 7, slot, rig.h, 15, 10);
    for j in 0..10 {
        let (s, c) = (j as f64 * 0.628).sin_cos();
        m.ball(pom + rig.h * v(0.114 * c, 0.114 * s, 0.011), V3::splat(0.048), 7, slot, rig.h, 9, 7);
    }
}

fn gunner(s: &mut Stage, t: f64, slot: f64, rig: Rig) {
    let h = rig.h;
    let m = &mut s.mesh;
    m.ball(rig.on_head(0.0, 0.213, 0.232), v(0.478, 0.057, 0.372), 7, slot, h, 39, 10);
    for d in [-1.0, 1.0] {
        m.ball(rig.on_head(d * 0.46, 0.052, -0.023), v(0.059, 0.224, 0.205), 6, slot, h, 15, 10);
        m.ball(rig.on_head(d * 0.492, 0.018, 0.015), v(0.038, 0.142, 0.125), 7, slot, h, 15, 10);
    }
    m.ball(rig.on_head(0.0, 0.39, 0.493), v(0.087, 0.096, 0.029), 48, 0.0, h, 15, 10);
    m.ball(rig.on_head(0.0, 0.39, 0.513), v(0.056, 0.064, 0.019), 59, 0.0, h, 15, 10);
    for a in 0..3 {
        m.cube(rig.on_head(0.0, 0.39, 0.535), v(0.084, 0.012, 0.008), 57, 0.0, h * roll(a as f64 * PI / 3.0));
    }
    let scarf = s.material(&Spec::new("scarf", Style::Scarf), None);
    let m = &mut s.mesh;
    m.shape(
        rig.hip,
        &[0.16, 0.386, 0.421, 0.419, 0.377, 0.03],
        &[0.82, 0.848, 0.913, 1.04, 1.124, 1.14],
        Shape { k: 6, c: scarf, r: rig.b, n: 35, depth: 0.93 },
    );
    for j in [0.0, 1.0] {
        let q = Grid::from_fn(16, 2, |i, edge| {
            let a = i as f64 / 15.0;
            v(
                0.29 + a * (0.57 + j * 0.21),
                0.98 - a * (0.41 + j * 0.15) + 0.09 * (a * 7.0 - t * 9.0).sin() * a + 0.16 * edge as f64,
                -0.06 - 0.18 * a,
            )
        });
        m.add(&q.place(rig.b, rig.hip), 16, 12.0, None, Some(&q), false);
        fringe(m, &q, rig.b, rig.hip, 32);
    }
}

/// Atkının ucundaki püsküller.
fn fringe(m: &mut Mesh, q: &Grid, b: M3, o: V3, k: i32) {
    let n = q.rows;
    for j in 0..6 {
        let f = (j as f64 + 0.5) / 6.0;
        let a = q.at(n - 1, 0).lerp(q.at(n - 1, 1), f);
        let before = q.at(n - 2, 0).lerp(q.at(n - 2, 1), f);
        let tip = a + unit(a - before) * (0.084 + 0.016 * (4.0 * j as f64).sin());
        m.rod(o + b * a, o + b * tip, 0.009, k, 0.0, 7);
    }
}

/// Papyon, mendil, köstekli saat ve omuz kayışı.
fn formal(m: &mut Mesh, style: Style, rig: Rig) {
    let b = rig.b;
    let at = |x, y, z| rig.on_body(x, y, z);
    if style == Style::Driver {
        m.rod(at(-0.344, 0.93, 0.199), at(0.31, 0.06, 0.24), 0.068, 35, 0.0, 12);
        return;
    }
    for d in [-1.0, 1.0] {
        m.ball(at(0.103 * d, 0.857, 0.288), v(0.126, 0.082, 0.067), 32, 0.0, b * roll(d * 0.174), 15, 10);
    }
    m.ball(at(0.0, 0.857, 0.339), V3::splat(0.071), 48, 0.0, M3::IDENTITY, 15, 10);
    if style != Style::Owner {
        return;
    }
    for j in 0..3 {
        let o = at(0.102 + j as f64 * 0.036, 0.704 + 0.013 * (j % 2) as f64, 0.23);
        m.cube(o, v(0.054, 0.095, 0.028), 57, 0.0, b * roll(0.47));
    }
    m.cube(at(0.142, 0.655, 0.24), v(0.161, 0.035, 0.027), 35, 0.0, b);
    m.ball(at(-0.152, 0.316, 0.242), v(0.084, 0.084, 0.032), 48, 0.0, b, 15, 10);
    m.ball(at(-0.152, 0.316, 0.27), v(0.066, 0.066, 0.013), 57, 0.0, b, 15, 10);
    for (x, y) in [(0.019, 0.032), (-0.035, 0.007)] {
        m.rod(at(-0.152, 0.316, 0.284), at(-0.152 + x, 0.316 + y, 0.284), 0.006, 35, 0.0, 6);
    }
    for u in linspace(0.0, 1.0, 10) {
        let o = at(-0.15 + 0.18 * u, 0.387 + 0.121 * u - 0.07 * (u * PI).sin(), 0.238 + 0.045 * u);
        m.ball(o, V3::splat(0.014), 48, 0.0, M3::IDENTITY, 8, 5);
    }
}
