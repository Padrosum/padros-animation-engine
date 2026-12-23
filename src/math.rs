//! Vektör yardımcıları, yumuşatma eğrileri ve kamera yolu.

use glam::{DMat3, DVec3};

pub type V3 = DVec3;
pub type M3 = DMat3;
pub const UP: V3 = V3::Y;
pub const PI: f64 = std::f64::consts::PI;

pub fn v(x: f64, y: f64, z: f64) -> V3 {
    V3::new(x, y, z)
}
/// Y ekseni etrafında dönüş.
pub fn rot(a: f64) -> M3 {
    M3::from_rotation_y(a)
}
/// X ekseni etrafında dönüş.
pub fn tilt(a: f64) -> M3 {
    M3::from_rotation_x(a)
}
/// Z ekseni etrafında dönüş.
pub fn roll(a: f64) -> M3 {
    M3::from_rotation_z(a)
}
pub fn unit(a: V3) -> V3 {
    a / a.length().max(1e-10)
}
pub fn sat(x: f64) -> f64 {
    x.clamp(0.0, 1.0)
}
pub fn ease(a: f64, b: f64, x: f64) -> f64 {
    let t = sat((x - a) / (b - a));
    t * t * (3.0 - 2.0 * t)
}
pub fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
/// Yerel Y eksenini verilen yöne çeviren taban.
pub fn align(y: V3) -> M3 {
    let y = unit(y);
    let x = unit(y.cross(if y.z.abs() < 0.97 { V3::Z } else { V3::X }));
    M3::from_cols(x, y, x.cross(y))
}
pub fn linspace(a: f64, b: f64, n: usize) -> impl Iterator<Item = f64> + Clone {
    let step = if n > 1 { (b - a) / (n - 1) as f64 } else { 0.0 };
    (0..n).map(move |i| a + step * i as f64)
}
/// Zamanı kare numarasına çevirir (yarımda çifte yuvarlar).
pub fn frame_at(t: f64, fps: u32) -> i64 {
    (t * fps as f64).round_ties_even() as i64
}

/// Biçim koruyan parçalı kübik (PCHIP); anahtarlar arasında taşma yapmaz.
pub struct Pchip {
    x: Vec<f64>,
    y: Vec<f64>,
    d: Vec<f64>,
}

impl Pchip {
    pub fn new(x: &[f64], y: &[f64]) -> Self {
        let n = x.len();
        assert!(n >= 2 && n == y.len(), "en az iki anahtar gerekir");
        let h: Vec<f64> = x.windows(2).map(|w| w[1] - w[0]).collect();
        let m: Vec<f64> = y.windows(2).zip(&h).map(|(w, h)| (w[1] - w[0]) / h).collect();
        let mut d = vec![m[0]; n];
        if n > 2 {
            for i in 1..n - 1 {
                let (a, b) = (m[i - 1], m[i]);
                d[i] = if a * b <= 0.0 {
                    0.0
                } else {
                    let (w1, w2) = (2.0 * h[i] + h[i - 1], h[i] + 2.0 * h[i - 1]);
                    (w1 + w2) / (w1 / a + w2 / b)
                };
            }
            d[0] = Self::edge(h[0], h[1], m[0], m[1]);
            d[n - 1] = Self::edge(h[n - 2], h[n - 3], m[n - 2], m[n - 3]);
        }
        Self { x: x.to_vec(), y: y.to_vec(), d }
    }
    fn edge(h0: f64, h1: f64, m0: f64, m1: f64) -> f64 {
        let sign = |x: f64| if x == 0.0 { 0.0 } else { x.signum() };
        let d = ((2.0 * h0 + h1) * m0 - h0 * m1) / (h0 + h1);
        if sign(d) != sign(m0) {
            0.0
        } else if sign(m0) != sign(m1) && d.abs() > 3.0 * m0.abs() {
            3.0 * m0
        } else {
            d
        }
    }
    pub fn at(&self, x: f64) -> f64 {
        let i = self.x.partition_point(|&k| k <= x).clamp(1, self.x.len() - 1) - 1;
        let h = self.x[i + 1] - self.x[i];
        let t = (x - self.x[i]) / h;
        let (t2, t3) = (t * t, t * t * t);
        (2.0 * t3 - 3.0 * t2 + 1.0) * self.y[i]
            + (t3 - 2.0 * t2 + t) * h * self.d[i]
            + (3.0 * t2 - 2.0 * t3) * self.y[i + 1]
            + (t3 - t2) * h * self.d[i + 1]
    }
}

const STEP: f64 = 0.002;

/// Anahtarlardan geçen, Gauss ile yumuşatılmış, üç kez türevlenebilen çok kanallı yol.
#[derive(Clone, Debug)]
pub struct Path<const N: usize> {
    start: f64,
    /// Değerler ilk anahtara göre tutulur; merkezden uzak sahnelerde türevler hassas kalır.
    base: [f64; N],
    y: Vec<[f64; N]>,
    m: Vec<[f64; N]>,
}

impl<const N: usize> Path<N> {
    pub fn new(keys: &[(f64, [f64; N])], sd: f64) -> Self {
        let x: Vec<f64> = keys.iter().map(|k| k.0).collect();
        let (first, last) = (x[0], x[x.len() - 1]);
        let start = first - 1.0;
        let n = ((last + 1.2 - start) / STEP).ceil() as usize;
        let sigma = sd / STEP;
        let radius = (4.0 * sigma + 0.5) as isize;
        let mut kernel: Vec<f64> = (-radius..=radius).map(|i| (-0.5 * (i as f64 / sigma).powi(2)).exp()).collect();
        let total: f64 = kernel.iter().sum();
        kernel.iter_mut().for_each(|k| *k /= total);

        let base = keys[0].1;
        let mut y = vec![[0.0; N]; n];
        let mut m = vec![[0.0; N]; n];
        for c in 0..N {
            let curve = Pchip::new(&x, &keys.iter().map(|k| k.1[c] - base[c]).collect::<Vec<_>>());
            let raw: Vec<f64> = (0..n).map(|i| curve.at((start + i as f64 * STEP).clamp(first, last))).collect();
            for (i, row) in y.iter_mut().enumerate() {
                row[c] = kernel
                    .iter()
                    .enumerate()
                    .map(|(j, k)| {
                        let at = i as isize + j as isize - radius;
                        k * raw[at.clamp(0, n as isize - 1) as usize]
                    })
                    .sum();
            }
            // Doğal kübik spline: uçlarda yol zaten sabit, ikinci türev sıfır.
            let mut diag = vec![4.0; n];
            let mut rhs = vec![0.0; n];
            for i in 1..n - 1 {
                rhs[i] = 6.0 * (y[i + 1][c] - 2.0 * y[i][c] + y[i - 1][c]) / (STEP * STEP);
                if i > 1 {
                    let w = 1.0 / diag[i - 1];
                    diag[i] -= w;
                    rhs[i] -= w * rhs[i - 1];
                }
            }
            for i in (1..n - 1).rev() {
                m[i][c] = (rhs[i] - m[i + 1][c]) / diag[i];
            }
        }
        Self { start, base, y, m }
    }
    /// `order` 0 konum, 1 hız, 2 ivme, 3 sarsım.
    pub fn at(&self, t: f64, order: u8) -> [f64; N] {
        let u = (t - self.start) / STEP;
        let i = (u.floor().max(0.0) as usize).min(self.y.len() - 2);
        let b = u - i as f64;
        let a = 1.0 - b;
        let h = STEP;
        std::array::from_fn(|c| {
            let (y0, y1, m0, m1) = (self.y[i][c], self.y[i + 1][c], self.m[i][c], self.m[i + 1][c]);
            match order {
                0 => self.base[c] + a * y0 + b * y1 + ((a * a * a - a) * m0 + (b * b * b - b) * m1) * h * h / 6.0,
                1 => (y1 - y0) / h + ((3.0 * b * b - 1.0) * m1 - (3.0 * a * a - 1.0) * m0) * h / 6.0,
                2 => a * m0 + b * m1,
                _ => (m1 - m0) / h,
            }
        })
    }
}
