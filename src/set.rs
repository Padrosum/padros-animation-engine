//! Mekân parçaları: arazi, çam, ev, kule, köprü, fener, çan.

use crate::math::*;
use crate::mesh::{Grid, Mesh, Shape};

const I: M3 = M3::IDENTITY;

/// `height` her (x, z) noktasının yüksekliğidir.
pub fn terrain<E>(
    m: &mut Mesh,
    x: &[f64],
    z: &[f64],
    mut height: impl FnMut(f64, f64) -> Result<f64, E>,
) -> Result<(), E> {
    let mut p = Vec::with_capacity(x.len() * z.len());
    for &z in z {
        for &x in x {
            p.push(v(x, height(x, z)?, z));
        }
    }
    let g = Grid { rows: z.len(), cols: x.len(), p };
    let n = g.normals(false).into_iter().map(|n| -n).collect();
    m.add(&g, 20, 0.0, Some(n), None, false);
    Ok(())
}

pub fn bank(m: &mut Mesh, o: V3, size: V3) {
    m.ball(o, size, 24, 0.0, I, 26, 14);
}

pub fn pine(m: &mut Mesh, o: V3, h: f64, phase: f64) {
    m.rod(o - UP * 0.7, o + UP * h * 0.8, 0.031 * h, 22, 0.0, 8);
    let bark = Grid::lathe(&[0.04, 0.81, 1.0, 0.77, 0.27, 0.005], &[0.02, 0.08, 0.0, 0.26, 0.75, 1.0], 15);
    let flake = Grid::lathe(
        &[0.1, 0.84, 0.964, 0.948, 0.72, 0.44, 0.17, 0.003],
        &[0.15, 0.151, 0.22, 0.33, 0.51, 0.73, 0.975, 1.016],
        15,
    );
    let angle: Vec<f64> = linspace(0.0, 2.0 * PI, 15).collect();
    for j in 0..4 {
        let j = j as f64;
        let f = j / 4.0;
        let w = h * (0.234 - 0.163 * f);
        for (g, k) in [(&bark, 23), (&flake, 24)] {
            let p = Grid::from_fn(g.rows, g.cols, |r, c| {
                let (p, a) = (g.at(r, c), angle[c]);
                let y = p.y + ((7.0 * a + j * 2.0).sin() * 0.077 + 0.039 * (13.0 * a + phase).sin()) * (1.0 - p.y);
                let s = 1.0 + 0.107 * (9.0 * a + phase + j).cos() + 0.114 * (4.0 * a + phase).sin();
                v(p.x * s * w + h * 0.027 * f, y * h * (0.346 - 0.129 * f), p.z * s * w)
            });
            m.add(&p.place(I, o + UP * h * (0.146 + 0.759 * f)), k, f, None, Some(&p), true);
        }
    }
}

/// Buz sarkıtı.
pub fn frost(m: &mut Mesh, o: V3, length: f64) {
    m.shape(
        o,
        &[0.008, 0.046, 0.078, 0.099],
        &[-length, -0.37 * length, -0.13 * length, 0.0],
        Shape { n: 8, ..Shape::new(73) },
    );
}

pub fn lantern(m: &mut Mesh, o: V3) {
    m.rod(o - UP * 0.36, o + UP * 0.43, 0.031, 35, 0.0, 12);
    let n7 = |k| Shape { n: 7, ..Shape::new(k) };
    m.shape(o, &[0.01, 0.161, 0.197, 0.191, 0.047], &[-0.32, -0.258, 0.19, 0.207, 0.34], n7(35));
    m.shape(o, &[0.177, 0.208], &[-0.224, 0.155], n7(46));
    for d in [-1.0, 1.0] {
        m.rod(o + v(0.164 * d, -0.24, 0.057), o + v(0.192 * d, 0.159, 0.059), 0.017, 35, 0.0, 6);
    }
    m.ball(o + UP * 0.298, v(0.156, 0.083, 0.162), 24, 0.0, I, 10, 6);
}

/// Yerel eksende kutu dizmek için kısa yol.
struct Boxes<'a> {
    m: &'a mut Mesh,
    o: V3,
}

impl Boxes<'_> {
    fn put(&mut self, at: [f64; 3], size: [f64; 3], k: i32) {
        self.with(at, size, k, 0.0, I);
    }
    fn with(&mut self, at: [f64; 3], size: [f64; 3], k: i32, c: f64, r: M3) {
        self.m.cube(self.o + V3::from_array(at), V3::from_array(size), k, c, r);
    }
}

#[derive(Clone, Copy, Debug)]
pub struct House {
    pub w: f64,
    pub h: f64,
    /// Duvar tonu, 0..1.
    pub tone: f64,
    pub shop: bool,
}

impl Default for House {
    fn default() -> Self {
        Self { w: 8.0, h: 7.0, tone: 0.5, shop: false }
    }
}

/// Karlı ahşap ev; bacanın ağzını döndürür.
pub fn house(m: &mut Mesh, o: V3, spec: House) -> V3 {
    let House { w, h, tone: c, shop } = spec;
    let d = 0.86 * w;
    let front = d * 0.5;
    let mut b = Boxes { m, o };
    b.with([0.0, 0.5 * h - 0.35, 0.0], [w, h + 0.7, d], 47, c, I);
    b.with([0.0, h * 0.87, 0.0], [w + 0.12, h * 0.31, d + 0.11], 44, c, I);
    let windows = [h * 0.38, h * 0.84];
    for s in [-1.0, 1.0] {
        b.put([s * w * 0.48, h / 2.0, 0.0], [0.28, h, d + 0.23], 44);
        b.put([0.0, h * 0.64, s * front], [w + 0.37, 0.21, 0.23], 44);
        b.put([0.0, h * 0.68, s * (front + 0.09)], [w + 0.44, 0.14, 0.27], 24);
        for x in [-0.31 * w, 0.0, 0.31 * w] {
            for y in windows {
                if x == 0.0 && y < h * 0.4 {
                    continue;
                }
                b.put([x, y, s * d * 0.51], [1.56, 1.79, 0.21], 44);
                b.put([x, y, s * (d * 0.51 + 0.1)], [1.24, 1.45, 0.09], 46);
                b.put([x, y, s * (d * 0.51 + 0.16)], [0.08, 1.48, 0.06], 44);
                b.put([x, y + 0.22, s * (d * 0.51 + 0.16)], [1.24, 0.08, 0.07], 44);
                b.put([x, y - 0.8, s * (d * 0.51 + 0.18)], [1.72, 0.17, 0.46], 24);
            }
        }
        b.put([0.0, 1.64, s * d * 0.51], [1.68, 3.55, 0.29], 44);
        b.put([0.0, 2.1, s * (d * 0.51 + 0.16)], [1.21, 1.4, 0.09], 46);
        for j in 0..7 {
            let j = j as f64;
            b.with([0.0, h + (j + 0.35) * w * 0.038, 0.0], [w * (1.0 - j / 7.0), 0.044 * w, d], 44, c, I);
        }
        let r = roll(-s * 0.48);
        // Üst katmanlar birer parmak taşar; aynı düzlemde kalsalar alınlık titrer.
        for (y, k, lip) in [(0.0, 44, 0.0), (0.21, 45, 0.03), (0.51, 24, 0.06)] {
            b.with([s * 0.286 * w, h + 0.119 * w + y, 0.0], [w * 0.68, 0.43, d + 1.5 + lip], k, c, r);
        }
        for x in [-1.0, 1.0] {
            b.put([s * w * 0.512, h * 0.432, x * d * 0.23], [0.17, 1.69, 1.18], 46);
            b.put([s * w * 0.535, h * 0.45, x * d * 0.23], [0.12, 0.099, 1.23], 44);
        }
        b.put([s * w * 0.56, h - 0.04 * w + 0.42, 0.0], [0.45, 0.48, d + 1.53], 24);
    }
    b.put([0.23 * w, h + 0.18 * w, 0.0], [1.05, w * 0.45, 1.13], 38);
    b.put([0.23 * w, h + 0.4 * w, 0.0], [1.37, 0.28, 1.4], 35);
    b.put([0.23 * w, h + 0.4 * w + 0.2, 0.0], [1.45, 0.21, 1.43], 24);
    for s in [-1.0, 1.0] {
        for i in 0..15 {
            let i = i as f64;
            let at = o + v(s * 0.565 * w, h - 0.04 * w + 0.42, (d + 1.22) * (i / 14.0 - 0.5));
            frost(b.m, at, 0.31 + 0.64 * (i * 1.94 + w).sin().powi(4));
        }
        let x = s * 0.31 * w;
        for y in windows {
            if shop && y < h * 0.4 {
                continue;
            }
            for e in [-1.0, 1.0] {
                b.put([x + e * 0.952, y, d * 0.51 + 0.122], [0.368, 1.686, 0.118], 75);
                for dy in [-0.59, 0.59] {
                    b.put([x + e * 0.952, y + dy, d * 0.51 + 0.2], [0.345, 0.051, 0.041], 44);
                }
            }
            b.put([x, y - 0.977, d * 0.51 + 0.264], [1.78, 0.306, 0.56], 32);
            b.m.ball(o + v(x, y - 0.741, d * 0.51 + 0.323), v(0.93, 0.139, 0.328), 24, 0.0, I, 12, 6);
        }
    }
    lantern(b.m, o + v(-1.217, 2.52, front + 0.436));
    b.put([-1.217, 2.95, front + 0.21], [0.071, 0.071, 0.72], 35);
    if shop {
        shopfront(&mut b, w, front)
    } else {
        woodpile(&mut b, w, front)
    }
    o + v(0.23 * w, h + 0.4 * w + 0.34, 0.0)
}

fn woodpile(b: &mut Boxes, w: f64, front: f64) {
    for j in 0..3 {
        for i in 0..5 - j {
            let (i, j) = (i as f64, j as f64);
            b.m.shape(
                b.o + v(-w * 0.39 + 0.333 * i + 0.16 * j, 0.166 + j * 0.288, front + 0.562),
                &[0.164, 0.164, 0.16, 0.001],
                &[-0.43, 0.44, 0.49, 0.49],
                Shape { r: tilt(PI / 2.0), n: 10, ..Shape::new(74) },
            );
        }
    }
    b.put([-w * 0.39 + 0.647, 0.978, front + 0.562], [1.38, 0.157, 1.08], 24);
}

fn shopfront(b: &mut Boxes, w: f64, front: f64) {
    let o = b.o;
    for i in 0..24 {
        let x = w / 2.0 - 0.13 - i as f64 * 0.333;
        let c = (i % 2) as f64;
        b.with([x, 3.87, front + 0.92], [0.334, 0.14, 2.22], 36, c, tilt(0.26));
        b.m.ball(o + v(x, 3.56, front + 1.99), v(0.176, 0.272, 0.098), 36, c, I, 15, 10);
    }
    b.put([0.82, 5.0, front + 0.52], [6.36, 1.43, 0.2], 48);
    b.put([0.82, 5.0, front + 0.64], [6.14, 1.23, 0.1], 51);
    for i in 0..29 {
        let i = i as f64;
        frost(b.m, o + v(i * 0.267 - 3.66, 3.55, front + 1.94), 0.117 + 0.256 * (i * 3.71).cos().powi(4));
    }
    for x in [-2.46, 2.46] {
        b.put([x, 1.96, front + 0.33], [2.64, 2.39, 0.24], 44);
        b.put([x, 1.96, front + 0.48], [2.41, 2.19, 0.12], 46);
        for y in [1.51, 2.33] {
            b.put([x, y, front + 0.662], [2.37, 0.064, 0.305], 44);
            for j in 0..4 {
                let at = o + v(x - 0.848 + j as f64 * 0.562, y + 0.125, front + 0.656);
                b.m.ball(at, v(0.245, 0.144, 0.184), 48, 0.0, I, 10, 7);
            }
        }
        for j in 0..5 {
            let at = o + v(x - 0.86 + 0.43 * j as f64, 1.11, front + 0.7);
            b.m.ball(at, v(0.26, 0.26, 0.7), 48, 0.0, tilt(-0.83), 15, 10);
        }
    }
}

/// `wool` verilirse çana atkı sarılır.
pub fn bell(m: &mut Mesh, o: V3, wool: bool) {
    m.shape(
        o,
        &[0.02, 0.69, 0.74, 0.72, 0.56, 0.47, 0.44, 0.33, 0.13, 0.01],
        &[0.13, 0.02, 0.08, 0.17, 0.32, 0.78, 0.96, 1.14, 1.2, 1.36],
        Shape::new(48),
    );
    m.ball(o, V3::splat(0.172), 48, 0.0, I, 15, 10);
    m.rod(o + UP * 1.1, o + UP * 1.61, 0.083, 35, 0.0, 12);
    if !wool {
        return;
    }
    for j in 0..6 {
        let j = j as f64;
        let r = 0.802 - 0.055 * j;
        m.ball(o + UP * (0.11 + 0.171 * j), v(r, 0.162, r), 53, j, rot(j * 1.66) * roll(0.053), 29, 10);
    }
    m.ball(o + v(0.0, 0.42, 0.67), V3::splat(0.132), 32, 0.0, I, 15, 10);
    for s in [-1.0, 1.0] {
        m.ball(o + v(s * 0.23, 0.45, 0.61), v(0.24, 0.144, 0.127), 32, 0.0, roll(s * 0.39), 15, 10);
        m.rod(o + v(s * 0.04, 0.44, 0.67), o + v(s * 0.245, -0.03, 0.82), 0.068, 32, 0.0, 12);
    }
}

/// Saat kulesi; `o` üst platformun ortasıdır, gövde aşağı iner.
pub fn tower(m: &mut Mesh, o: V3) {
    let angle = |i: i32| -0.41 + 0.264 * i as f64;
    let step = |i: i32| o + v(3.49 * angle(i).sin(), 0.435 * i as f64, 3.49 * angle(i).cos());
    let n = |k, n| Shape { n, ..Shape::new(k) };
    m.shape(o, &[2.73, 2.69, 2.47, 2.39, 2.42], &[-12.6, -11.41, -11.17, -0.65, -0.22], Shape { c: 0.84, ..n(47, 17) });
    for y in [-11.56, -8.77, -4.95, -0.51] {
        m.shape(o, &[2.47, 2.66, 2.68, 2.44], &[y - 0.31, y - 0.24, y, y + 0.09], n(44, 17));
    }
    for i in 0..8 {
        let a = rot(PI * i as f64 / 4.0);
        let local = |x, y, z| o + a * v(x, y, z);
        m.cube(local(0.0, -7.03, 2.42), v(0.91, 2.49, 0.21), 44, 0.0, a);
        m.cube(local(0.0, -7.03, 2.54), v(0.67, 2.18, 0.06), 46, 0.0, a);
        m.cube(local(0.0, -7.03, 2.59), v(0.103, 2.24, 0.06), 35, 0.0, a);
        if i % 2 == 0 {
            let c = local(0.0, -2.61, 2.47);
            m.ball(c, v(1.39, 1.39, 0.17), 48, 0.0, a, 33, 10);
            m.ball(c + a.z_axis * 0.115, v(1.24, 1.24, 0.12), 57, 0.0, a, 33, 10);
            for j in 0..12 {
                let h = a * roll(j as f64 * PI / 6.0);
                m.cube(c + h * v(0.0, 1.02, 0.244), v(0.08, 0.26, 0.05), 35, 0.0, h);
            }
            let hub = c + a.z_axis * 0.263;
            for (turn, len) in [(0.22, 0.91), (-2.01, 0.67)] {
                m.rod(hub, hub + (a * roll(turn)).y_axis * len, 0.061, 35, 0.0, 12);
            }
        }
    }
    m.shape(o, &[0.001, 2.94, 3.08, 3.09, 3.05, 0.001], &[-0.65, -0.65, -0.48, -0.23, 0.0, 0.0], n(44, 41));
    let rail = |i: i32| step(i) + rot(angle(i)).z_axis * 0.775;
    for i in -27..1 {
        let a = rot(angle(i));
        m.cube(step(i) - UP * 0.149, v(1.26, 0.295, 1.61), 44, 0.74, a);
        m.cube(step(i) - UP * 0.041, v(1.26, 0.078, 1.62), 44, 0.31, a);
        if i < -1 {
            m.rod(rail(i) - UP * 0.22, rail(i) + UP * 0.77, 0.053, 44, 0.0, 12);
            m.rod(rail(i) + UP * 0.76, rail(i + 1) + UP * 0.76, 0.062, 44, 0.0, 12);
        }
    }
    let mut b = Boxes { m, o };
    let x = -2.26;
    for z in [-1.4, 1.4] {
        b.put([x, 2.78, z], [0.23, 5.55, 0.23], 44);
        b.m.rod(o + v(x, 3.59, z), o + v(1.38, 5.36, z), 0.12, 44, 0.0, 12);
        b.put([x, 0.34, z], [0.37, 0.69, 0.37], 35);
        b.put([x, 0.74, z], [0.38, 0.09, 0.38], 48);
        b.m.rod(o + v(x, 4.1, z), o + v(x * 0.4, 5.4, z), 0.14, 44, 0.0, 12);
    }
    b.put([0.0, 5.43, 0.0], [5.3, 0.33, 4.78], 44);
    b.put([0.0, 5.65, 0.0], [5.64, 0.24, 5.04], 24);
    m.shape(o, &[3.49, 2.67, 1.26, 0.71, 0.29, 0.02], &[5.69, 5.86, 6.53, 7.56, 9.68, 10.36], n(59, 9));
    m.shape(o, &[2.88, 1.62, 0.76, 0.35, 0.01], &[5.91, 6.44, 7.56, 9.6, 10.45], n(24, 9));
    m.ball(o + UP * 10.48, V3::splat(0.35), 48, 0.0, I, 15, 10);
    for i in 0..47 {
        let i = i as f64;
        let a = i * 2.0 * PI / 47.0;
        frost(m, o + v(2.94 * a.sin(), 5.725, 2.94 * a.cos()), 0.3 + 0.663 * (8.9 * i).cos().powi(6));
    }
    for i in -27..-2 {
        m.rod(rail(i) + UP * 0.82, rail(i + 1) + UP * 0.82, 0.053, 24, 0.0, 12);
        if i % 7 == 0 {
            lantern(m, rail(i) + UP * 1.17);
        }
    }
    lantern(m, o + v(x, 1.717, 1.626));
    bell(m, o + v(-0.36, 3.84, 0.12), false);
}

/// Karlı ahşap viyadük; `o` yürüme yüzeyinin ortası, köprü X boyunca uzanır.
pub fn bridge(m: &mut Mesh, o: V3) {
    let mut b = Boxes { m, o };
    for j in -34..35 {
        let j = j as f64;
        b.with([j * 0.626, -0.188, 0.0], [0.616, 0.376, 5.86], 44, (j * 1.32).rem_euclid(1.0), I);
    }
    for d in [-1.0, 1.0] {
        let z = d * 2.83;
        for j in -11..12 {
            let x = j as f64 * 1.88;
            b.put([x, 0.17, z], [0.18, 1.88, 0.18], 44);
            b.put([x, 1.13, z], [0.27, 0.11, 0.27], 24);
            if j % 5 == 0 {
                lantern(b.m, o + v(x, 1.537, z));
            }
            if j % 3 == 0 {
                frost(b.m, o + v(x, 0.98, z + d * 0.103), 0.314 + 0.226 * (j as f64).sin());
            }
        }
        for (y, k) in [(-0.56, 44), (0.41, 44), (0.96, 44), (1.073, 24)] {
            b.put([0.0, y, z], [42.96, if y > 0.0 { 0.14 } else { 0.63 }, 0.24], k);
        }
        let z = z * 0.83;
        for x in [-11.0, 11.0] {
            for dx in [-1.0, 1.0] {
                b.put([x + dx * 1.52, -27.86, z], [1.13, 55.14, 1.13], 44);
                for y in (0..7).map(|i| -2.0 - 7.0 * i as f64) {
                    b.m.rod(o + v(x + dx * 1.52, y, z), o + v(x - dx * 1.52, y - 7.0, z), 0.23, 44, 0.0, 12);
                }
                b.m.rod(o + v(x, -11.0, z), o + v(x + dx * 10.0, -0.66, z), 0.42, 44, 0.0, 12);
            }
        }
        for x in (-20..21).step_by(5) {
            b.put([x as f64, -1.29, d * 2.83], [0.42, 2.02, 0.36], 44);
        }
    }
}
