//! Izgara tabanlı geometri kurucusu.

use crate::math::*;

/// Köşe: konum(3), normal(3), doku/yerel konum(3), malzeme, tohum.
pub type Vertex = [f32; 11];

/// `rows` × `cols` noktadan oluşan yüzey.
#[derive(Clone, Debug)]
pub struct Grid {
    pub rows: usize,
    pub cols: usize,
    pub p: Vec<V3>,
}

impl Grid {
    pub fn from_fn(rows: usize, cols: usize, mut f: impl FnMut(usize, usize) -> V3) -> Self {
        let mut p = Vec::with_capacity(rows * cols);
        for i in 0..rows {
            for j in 0..cols {
                p.push(f(i, j));
            }
        }
        Self { rows, cols, p }
    }
    /// Yarıçap/yükseklik profilini Y ekseni etrafında döndürür.
    pub fn lathe(r: &[f64], y: &[f64], n: usize) -> Self {
        let a: Vec<(f64, f64)> = linspace(0.0, 2.0 * PI, n).map(|a| a.sin_cos()).collect();
        Self::from_fn(r.len(), n, |i, j| v(r[i] * a[j].0, y[i], r[i] * a[j].1))
    }
    pub fn sphere(n: usize, m: usize) -> Self {
        let a: Vec<f64> = linspace(-PI / 2.0, PI / 2.0, m).collect();
        let (r, y): (Vec<f64>, Vec<f64>) = a.iter().map(|a| (a.cos(), a.sin())).unzip();
        Self::lathe(&r, &y, n)
    }
    pub fn map(mut self, f: impl Fn(V3) -> V3) -> Self {
        self.p.iter_mut().for_each(|p| *p = f(*p));
        self
    }
    /// Yerel ızgarayı döndürüp taşır.
    pub fn place(&self, r: M3, o: V3) -> Self {
        Self { p: self.p.iter().map(|&p| r * p + o).collect(), ..*self }
    }
    pub fn at(&self, i: usize, j: usize) -> V3 {
        self.p[i * self.cols + j]
    }
    pub fn normals(&self, closed: bool) -> Vec<V3> {
        let (r, c) = (self.rows, self.cols);
        let mut out = Vec::with_capacity(r * c);
        for i in 0..r {
            for j in 0..c {
                let h = if j > 0 && j < c - 1 {
                    self.at(i, j + 1) - self.at(i, j - 1)
                } else if closed {
                    self.at(i, 1) - self.at(i, c - 2)
                } else if j == 0 {
                    self.at(i, 1) - self.at(i, 0)
                } else {
                    self.at(i, c - 1) - self.at(i, c - 2)
                };
                let d = self.at((i + 1).min(r - 1), j) - self.at(i.saturating_sub(1), j);
                out.push(unit(h.cross(d)));
            }
        }
        out
    }
}

/// Mürekkep dış çizgisinin malzeme numarası.
pub const OUTLINE: i32 = 3;

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub v: Vec<Vertex>,
    pub i: Vec<u32>,
}

impl Mesh {
    fn push(&mut self, p: V3, n: V3, q: V3, k: i32, c: f64) {
        let [px, py, pz] = p.as_vec3().to_array();
        let [nx, ny, nz] = n.as_vec3().to_array();
        let [qx, qy, qz] = q.as_vec3().to_array();
        self.v.push([px, py, pz, nx, ny, nz, qx, qy, qz, k as f32, c as f32]);
    }
    fn stitch(&mut self, base: u32, rows: usize, cols: usize) {
        let w = cols as u32;
        for r in 0..rows as u32 - 1 {
            for c in 0..w - 1 {
                let a = base + r * w + c;
                self.i.extend([a, a + 1, a + w, a + w, a + 1, a + w + 1]);
            }
        }
    }
    /// Yüzey ekler. `uv` yoksa dünya konumu kullanılır. Karakter malzemelerine dış çizgi giydirilir.
    pub fn add(&mut self, g: &Grid, k: i32, c: f64, n: Option<Vec<V3>>, uv: Option<&Grid>, closed: bool) {
        let n = n.unwrap_or_else(|| g.normals(closed));
        let base = self.v.len() as u32;
        for (i, (&p, &n)) in g.p.iter().zip(&n).enumerate() {
            self.push(p, n, uv.map_or(p, |u| u.p[i]), k, c);
        }
        self.stitch(base, g.rows, g.cols);
        let width: fn(V3) -> f64 = match k {
            4 => |n| 0.037 - 0.016 * n.y + 0.012 * n.x,
            6 | 7 => |_| 0.023,
            5 | 15 => |_| 0.031,
            _ => return,
        };
        let base = self.v.len() as u32;
        for (&p, &n) in g.p.iter().zip(&n) {
            let q = p + width(n) * n;
            self.push(q, n, q, OUTLINE, 0.0);
        }
        self.stitch(base, g.rows, g.cols);
    }
    pub fn ball(&mut self, o: V3, size: V3, k: i32, c: f64, r: M3, n: usize, m: usize) {
        let q = Grid::sphere(n, m);
        let nrm = q.p.iter().map(|&q| r * unit(q / size)).collect();
        let g = Grid { p: q.p.iter().map(|&q| r * (q * size) + o).collect(), ..q };
        self.add(&g, k, c, Some(nrm), Some(&q), true);
    }
    pub fn rod(&mut self, a: V3, b: V3, r: f64, k: i32, c: f64, n: usize) {
        let d = b - a;
        self.add(&Grid::lathe(&[r, r], &[0.0, d.length()], n).place(align(d), a), k, c, None, None, true);
    }
    /// Eklem noktasından geçen kavisli kol/bacak.
    pub fn limb(&mut self, a: V3, joint: V3, b: V3, side: f64, r: f64) {
        let bend = joint - (a + b) * 0.5;
        let ring: Vec<(f64, f64)> = linspace(0.0, 2.0 * PI, 15).map(|a| a.sin_cos()).collect();
        let mut n = Vec::with_capacity(17 * 15);
        let mut p = Vec::with_capacity(17 * 15);
        for t in linspace(0.0, 1.0, 17) {
            let path = a + t * (b - a) + 4.0 * t * (1.0 - t) * bend;
            let axis = unit(b - a + 4.0 * (1.0 - 2.0 * t) * bend);
            let x = unit(axis.cross(V3::Z));
            let z = x.cross(axis);
            for &(s, c) in &ring {
                let d = x * s + z * c;
                n.push(d);
                p.push(path + r * d);
            }
        }
        self.add(&Grid { rows: 17, cols: 15, p }, 8, side, Some(n), None, true);
    }
    pub fn cube(&mut self, o: V3, size: V3, k: i32, c: f64, r: M3) {
        let faces = [rot(0.0), rot(PI / 2.0), rot(PI), rot(PI * 1.5), tilt(PI / 2.0), tilt(-PI / 2.0)];
        for f in faces {
            let base = self.v.len() as u32;
            for (x, y) in [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)] {
                let corner = f * v(x, y, 0.5);
                let q = corner * size;
                // Tabela kutuları birim koordinat, ötekiler gerçek ölçü taşır.
                let uv = if matches!(k, 37 | 50 | 51) { corner } else { q };
                self.push(r * q + o, r * f.z_axis, uv, k, c);
            }
            self.stitch(base, 2, 2);
        }
    }
    pub fn shape(&mut self, o: V3, r: &[f64], y: &[f64], s: Shape) {
        let q = Grid::lathe(r, y, s.n).map(|p| v(p.x, p.y, p.z * s.depth));
        self.add(&q.place(s.r, o), s.k, s.c, None, Some(&q), true);
    }
}

/// [`Mesh::shape`] seçenekleri.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub k: i32,
    pub c: f64,
    pub r: M3,
    pub n: usize,
    pub depth: f64,
}

impl Shape {
    pub fn new(k: i32) -> Self {
        Self { k, c: 0.0, r: M3::IDENTITY, n: 37, depth: 1.0 }
    }
}
