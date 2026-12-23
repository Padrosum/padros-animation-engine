//! Planlar, kamera yolu ve hareket ölçümleri.

use crate::light::{self, Sun};
use crate::math::*;
use anyhow::{Result, ensure};
use glam::{DMat4, DQuat, DVec4};

/// Kamera anahtarı: zaman, göz, hedef, dikey görüş açısı (derece), yatış (derece).
#[derive(Clone, Copy, Debug)]
pub struct Key {
    pub t: f64,
    pub eye: V3,
    pub aim: V3,
    pub fov: f64,
    pub bank: f64,
}

#[derive(Clone, Debug)]
pub struct ShotDesc {
    pub name: String,
    pub start: f64,
    pub keys: Vec<Key>,
    pub light: String,
    /// Durağan gölgenin merkezi ve yarı genişliği.
    pub shadow: (V3, f64),
    /// Yumuşatma genişliği (saniye).
    pub sd: f64,
    /// Fazladan örtücü örneği alan aralıklar.
    pub fast: Vec<(f64, f64)>,
    pub rush: Vec<(f64, f64)>,
    pub rim: f64,
}

impl Default for ShotDesc {
    fn default() -> Self {
        Self {
            name: String::new(),
            start: 0.0,
            keys: vec![],
            light: "noon".into(),
            shadow: (V3::ZERO, 24.0),
            sd: 0.145,
            fast: vec![],
            rush: vec![],
            rim: 1.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Shot {
    pub desc: ShotDesc,
    pub sun: Sun,
    path: Path<9>,
}

/// Belli bir andaki kamera.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub eye: V3,
    /// Sütunlar: sağ, yukarı, geri.
    pub basis: M3,
    pub lens: f64,
    pub vp: DMat4,
    pub focus: f64,
}

impl View {
    pub fn new(eye: V3, dir: V3, focus: f64, fov: f64, bank: f64) -> Self {
        let dir = unit(dir);
        let right = unit(dir.cross(UP));
        let basis = M3::from_cols(right, right.cross(dir), -dir) * roll(bank.to_radians());
        let lens = (fov / 2.0).to_radians().tan();
        let (near, far) = (0.06, 900.0);
        // Ters derinlik: yakın düzlem 1, uzak düzlem 0. Uzaktaki yüzeyler titremez.
        let proj = DMat4::from_cols(
            DVec4::new(16.0 / 9.0 / lens, 0.0, 0.0, 0.0),
            DVec4::new(0.0, 1.0 / lens, 0.0, 0.0),
            DVec4::new(0.0, 0.0, near / (far - near), -1.0),
            DVec4::new(0.0, 0.0, near * far / (far - near), 0.0),
        );
        let inv = basis.transpose();
        let view = DMat4::from_mat3(inv) * DMat4::from_translation(-eye);
        Self { eye, basis, lens, vp: proj * view, focus }
    }
    /// Dünya noktasının -1..1 ekran konumu.
    pub fn screen(&self, p: V3) -> glam::DVec2 {
        let c = self.vp * p.extend(1.0);
        c.truncate().truncate() / c.w.max(0.001)
    }
}

/// Bir planın kamera ölçümleri.
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Metrics {
    pub distance: f64,
    pub speed: f64,
    pub acceleration: f64,
    pub jerk: f64,
    pub rotation_step_degrees: f64,
    pub isolated_rotation_deg: f64,
    pub isolated_jerk_pct: f64,
}

impl Shot {
    pub fn new(desc: ShotDesc) -> Result<Self> {
        let name = &desc.name;
        let sun = light::sun(&desc.light);
        ensure!(sun.is_some(), "{name}: bilinmeyen ışık \"{}\" ({})", desc.light, light::NAMES.join(", "));
        ensure!(desc.shadow.1 > 0.0 && desc.sd > 0.0, "{name}: gölge boyu ve sd pozitif olmalı");
        ensure!(desc.keys.len() >= 2, "{name}: en az iki kamera anahtarı gerekir");
        ensure!(desc.keys.windows(2).all(|k| k[0].t < k[1].t), "{name}: anahtar zamanları artmalı");
        let mut rows = Vec::new();
        for k in &desc.keys {
            let d = k.aim - k.eye;
            ensure!(d.x.hypot(d.z) >= 1e-8, "{name}: kamera tam yukarı ya da aşağı bakamaz");
            ensure!(k.fov > 0.0 && k.fov < 180.0, "{name}: görüş açısı 0-180 arasında olmalı");
            let u = unit(d);
            rows.push((k.t, [k.eye.x, k.eye.y, k.eye.z, u.x, u.y, u.z, d.length(), k.fov, k.bank]));
        }
        Ok(Self { path: Path::new(&rows, desc.sd), sun: sun.unwrap(), desc })
    }
    pub fn view(&self, t: f64) -> View {
        let a = self.path.at(t, 0);
        View::new(v(a[0], a[1], a[2]), v(a[3], a[4], a[5]), a[6], a[7], a[8])
    }
    pub fn metrics(&self, times: &[f64]) -> Metrics {
        let max = |x: &[f64]| x.iter().copied().fold(0.0, f64::max);
        let isolated = |x: &[f64]| x.windows(3).map(|w| w[1] - w[0].max(w[2])).fold(0.0, f64::max);
        let size = |order| -> Vec<f64> {
            times
                .iter()
                .map(|&t| {
                    let a = self.path.at(t, order);
                    v(a[0], a[1], a[2]).length()
                })
                .collect()
        };
        let views: Vec<View> = times.iter().map(|&t| self.view(t)).collect();
        let steps: Vec<f64> = views
            .windows(2)
            .map(|w| {
                let q = DQuat::from_mat3(&(w[1].basis * w[0].basis.transpose()));
                2.0 * q.xyz().length().atan2(q.w.abs()).to_degrees()
            })
            .collect();
        let jerk = size(3);
        Metrics {
            distance: views.windows(2).map(|w| (w[1].eye - w[0].eye).length()).sum(),
            speed: max(&size(1)),
            acceleration: max(&size(2)),
            jerk: max(&jerk),
            rotation_step_degrees: max(&steps),
            isolated_rotation_deg: isolated(&steps),
            // Neredeyse düz giden kamerada sayısal gürültüyü yüzdeye çevirme.
            isolated_jerk_pct: 100.0 * isolated(&jerk) / max(&jerk).max(1e-3),
        }
    }
}
