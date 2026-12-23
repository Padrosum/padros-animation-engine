//! Ölçümler: kafa oranı, kenar ışığı, ayak kayması, kamera.

use crate::camera::Metrics;
use crate::math::*;
use crate::render::Renderer;
use crate::review;
use crate::scene::{FPS, Scene};
use anyhow::{Result, ensure};
use image::RgbImage;
use rayon::prelude::*;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
use std::ops::Range;
use std::path::Path;

/// Kabul sınırları.
pub const RIM_GAIN: f64 = 20.0;
pub const SLIP_PX: f64 = 2.0;
pub const JERK_PCT: f64 = 5.0;
pub const TURN_DEG: f64 = 0.1;

#[derive(Clone, Debug, Serialize)]
pub struct Head {
    pub width: u32,
    pub height: u32,
    pub ratio: f64,
    pub band: (f64, f64),
    pub passed: bool,
}
#[derive(Clone, Debug, Serialize)]
pub struct Rim {
    pub rim_y: f64,
    pub cheek_y: f64,
    pub gain_pct: f64,
    pub samples: usize,
    pub passed: bool,
}
#[derive(Clone, Debug, Serialize)]
pub struct Camera {
    #[serde(flatten)]
    pub metrics: Metrics,
    pub passed: bool,
}
#[derive(Clone, Debug, Serialize)]
pub struct Step {
    pub frame: i64,
    pub actor: String,
    pub side: i32,
    pub plant: i64,
    pub held: bool,
    /// Topuk ve burnun 1080×1920 ekran konumu.
    pub screen: [[f64; 2]; 2],
    pub slip_px: f64,
}
#[derive(Clone, Debug, Serialize)]
pub struct Feet {
    pub max_px: f64,
    pub samples: usize,
    pub held: usize,
    pub passed: bool,
}
#[derive(Clone, Debug, Serialize)]
pub struct Report {
    pub head: BTreeMap<String, Head>,
    pub rim: BTreeMap<String, Rim>,
    pub camera: BTreeMap<String, Camera>,
    pub feet: Feet,
    pub passed: bool,
    #[serde(skip)]
    pub steps: Vec<Step>,
}

fn report(group: &str, name: &str, ok: bool, detail: String) -> bool {
    println!("{group:7} {name:16} {}  {detail}", if ok { "GEÇTİ" } else { "KALDI" });
    ok
}

/// Basan ayakların, ilk bastığı noktaya göre ekrandaki kayması.
pub fn contacts(scene: &Scene, shot: usize, frames: Range<i64>) -> Result<Vec<Step>> {
    let shot = &scene.shots[shot];
    let stages: Vec<_> = frames
        .into_par_iter()
        .map(|f| {
            let t = f as f64 / FPS as f64;
            let view = shot.view(t);
            Ok((f, view, scene.stage(t, shot, &view)?.contacts))
        })
        .collect::<Result<_>>()?;
    let mut fixed: HashMap<(String, i32, i64), (i64, [V3; 2])> = HashMap::new();
    let mut rows = vec![];
    for (f, view, list) in stages {
        for c in list {
            let now = [c.heel, c.toe];
            let entry = fixed.entry((c.actor.clone(), c.side, c.plant)).or_insert((f, now));
            if f > entry.0 + 1 {
                *entry = (f, now);
            }
            let held = entry.0 == f - 1;
            entry.0 = f;
            let first = entry.1;
            let px = |p: V3| view.screen(p) * glam::dvec2(540.0, 960.0);
            let behind = first.iter().any(|&p| (p - view.eye).dot(-view.basis.z_axis) < 0.06);
            let outside = first.iter().all(|&p| px(p).x.abs() > 600.0 || px(p).y.abs() > 1060.0);
            if behind || outside {
                continue;
            }
            // Ekran kartına giden değer 32 bit; ölçüm de onu görmeli.
            let screen = now.map(|p| px(p.as_vec3().as_dvec3()));
            let slip = (0..2).map(|i| (screen[i] - px(first[i])).length()).fold(0.0, f64::max);
            rows.push(Step {
                frame: f,
                actor: c.actor,
                side: c.side,
                plant: c.plant,
                held,
                screen: screen.map(|p| p.to_array()),
                slip_px: slip,
            });
        }
    }
    Ok(rows)
}

fn median(x: &mut [f64]) -> f64 {
    if x.is_empty() {
        return 0.0;
    }
    x.sort_by(f64::total_cmp);
    let m = x.len() / 2;
    if x.len() % 2 == 1 { x[m] } else { (x[m - 1] + x[m]) / 2.0 }
}

/// BT.709 doğrusal parlaklık.
fn luma(p: &image::Rgb<u8>) -> f64 {
    let lin = |c: u8| {
        let c = c as f64 / 255.0;
        if c < 0.081 { c / 4.5 } else { ((c + 0.099) / 1.099).powf(1.0 / 0.45) }
    };
    0.2126 * lin(p.0[0]) + 0.7152 * lin(p.0[1]) + 0.0722 * lin(p.0[2])
}

/// Kenar pikseli ile en yakın 17 yanak pikselinin ortancası.
fn rim_pairs(frame: &RgbImage, mask: &RgbImage, who: u8) -> Vec<(f64, f64)> {
    let (mut rim, mut cheek) = (vec![], vec![]);
    let (mut lo, mut hi) = (u32::MAX, 0);
    // Altyazı bandı ölçüme girmez.
    let band = (0.58 * mask.height() as f64) as u32..(0.79 * mask.height() as f64) as u32;
    for (x, y, p) in mask.enumerate_pixels() {
        if p.0[0] != who || band.contains(&y) {
            continue;
        }
        (lo, hi) = (lo.min(x), hi.max(x));
        if p.0[1] > 0 {
            rim.push((x, y));
        }
        if p.0[2] > 0 {
            cheek.push((x as f64, y as f64, luma(frame.get_pixel(x, y))));
        }
    }
    const K: usize = 17;
    if cheek.len() < K || rim.is_empty() {
        return vec![];
    }
    let reach = (0.15 * (hi - lo + 1) as f64).powi(2);
    rim.par_iter()
        .filter_map(|&(x, y)| {
            let mut near: Vec<(f64, f64)> = cheek
                .iter()
                .map(|c| ((c.0 - x as f64).powi(2) + (c.1 - y as f64).powi(2), c.2))
                .filter(|c| c.0 < reach)
                .collect();
            if near.len() < K {
                return None;
            }
            near.select_nth_unstable_by(K - 1, |a, b| a.0.total_cmp(&b.0));
            let mut l: Vec<f64> = near[..K].iter().map(|c| c.1).collect();
            Some((luma(frame.get_pixel(x, y)), median(&mut l)))
        })
        .collect()
}

pub fn check(r: &mut Renderer, dest: &Path, video: Option<&Path>) -> Result<Report> {
    let scene = r.scene.clone();
    let mut frames = scene.frames();
    let mut shots: Vec<usize> = (0..scene.shots.len()).collect();
    const EVERY: usize = 6;
    let mut movie = None;
    if let Some(path) = video {
        review::decode(path)?;
        let (count, rate) = review::probe(path)?;
        ensure!(rate == format!("{FPS}/1"), "video {FPS} fps olmalı, {rate} bulundu");
        if count != frames.end {
            let same: Vec<_> = shots
                .iter()
                .filter_map(|&i| Some((i, scene.shot_frames(&scene.shots[i].desc.name).ok()?)))
                .filter(|(_, f)| f.end - f.start == count)
                .collect();
            ensure!(same.len() == 1, "video ya bütün sahne ya da kare sayısı benzersiz tek bir plan olmalı");
            shots = vec![same[0].0];
            frames = same[0].1.clone();
        }
        movie = Some(review::frames(path, EVERY as i64, r.w, r.h)?);
    }

    let mut head = BTreeMap::new();
    for spec in &scene.cast {
        let (width, height) = r.head_size(spec)?;
        let ratio = width as f64 / height as f64;
        let (lo, hi) = spec.band;
        let detail = format!("{width}/{height} = {ratio:.4}, hedef {lo}-{hi}");
        let passed = report("kafa", &spec.name, (lo..=hi).contains(&ratio), detail);
        head.insert(spec.name.clone(), Head { width, height, ratio, band: spec.band, passed });
    }

    let mut pairs = vec![vec![]; scene.cast.len()];
    for (i, f) in frames.clone().step_by(EVERY).enumerate() {
        let drawn;
        let frame = match &movie {
            Some(m) => m.get(i).ok_or_else(|| anyhow::anyhow!("videoda {f}. kare yok"))?,
            None => {
                drawn = r.plain(f, true)?;
                &drawn
            }
        };
        let mask = r.mask(f)?;
        for (who, p) in pairs.iter_mut().enumerate() {
            p.extend(rim_pairs(frame, &mask, who as u8 + 1));
        }
    }
    let mut rim = BTreeMap::new();
    for (spec, p) in scene.cast.iter().zip(pairs) {
        let (mut a, mut b): (Vec<f64>, Vec<f64>) = p.iter().copied().unzip();
        let mut gain: Vec<f64> = p.iter().map(|(a, b)| 100.0 * (a / b.max(1e-6) - 1.0)).collect();
        let (rim_y, cheek_y, gain_pct) = (median(&mut a), median(&mut b), median(&mut gain));
        let detail = format!("Y {rim_y:.3} / yanak {cheek_y:.3}, {gain_pct:+.1}% ({} piksel)", p.len());
        let passed = report("kenar", &spec.name, !p.is_empty() && gain_pct >= RIM_GAIN, detail);
        rim.insert(spec.name.clone(), Rim { rim_y, cheek_y, gain_pct, samples: p.len(), passed });
    }

    let mut camera = BTreeMap::new();
    let mut steps = vec![];
    for i in shots {
        let shot = &scene.shots[i];
        let range = scene.shot_frames(&shot.desc.name)?;
        let times: Vec<f64> = range.clone().map(|f| f as f64 / FPS as f64).collect();
        let m = shot.metrics(&times);
        let detail = format!(
            "hız {:.2} ivme {:.2} sarsım {:.2} dönüş {:.3}°/kare, tekil {:.3}% / {:.4}°",
            m.speed, m.acceleration, m.jerk, m.rotation_step_degrees, m.isolated_jerk_pct, m.isolated_rotation_deg
        );
        let ok = m.isolated_jerk_pct < JERK_PCT && m.isolated_rotation_deg < TURN_DEG;
        let passed = report("kamera", &shot.desc.name, ok, detail);
        camera.insert(shot.desc.name.clone(), Camera { metrics: m, passed });
        steps.extend(contacts(&scene, i, range)?);
    }
    let max_px = steps.iter().map(|s| s.slip_px).fold(0.0, f64::max);
    let held = steps.iter().filter(|s| s.held).count();
    let ok = max_px < SLIP_PX && (held > 0 || scene.cast.is_empty());
    let detail = format!("{} örnek, {held} sabit, en çok {max_px:.6} piksel", steps.len());
    let feet = Feet { max_px, samples: steps.len(), held, passed: report("ayak", "1080x1920", ok, detail) };

    let passed = feet.passed
        && head.values().all(|x| x.passed)
        && rim.values().all(|x| x.passed)
        && camera.values().all(|x| x.passed);
    let out = Report { head, rim, camera, feet, passed, steps };
    std::fs::create_dir_all(dest)?;
    write(&dest.join("feet.json"), &serde_json::json!({ "summary": out.feet, "contacts": out.steps }))?;
    write(&dest.join("checks.json"), &out)?;
    Ok(out)
}

fn write(path: &Path, data: &impl Serialize) -> Result<()> {
    Ok(std::fs::write(path, serde_json::to_string_pretty(data)? + "\n")?)
}

/// Sonucu yazar; oyuncu değişiminde bütün sürümlerin aynı yere bastığını da ölçer.
pub fn summarize(results: &[(String, Report)], out: &Path) -> Result<bool> {
    let mut ok = results.iter().all(|r| r.1.passed);
    if results.len() > 1 {
        let track = |r: &Report| -> BTreeMap<(i64, i32, i64), [[f64; 2]; 2]> {
            r.steps.iter().map(|s| ((s.frame, s.side, s.plant), s.screen)).collect()
        };
        let first = track(&results[0].1);
        let mut same = !first.is_empty();
        let mut peak = 0f64;
        for (_, r) in results {
            let t = track(r);
            same &= t.keys().eq(first.keys());
            for (k, a) in &t {
                if let Some(b) = first.get(k) {
                    peak = (0..2).map(|i| (a[i][0] - b[i][0]).hypot(a[i][1] - b[i][1])).fold(peak, f64::max);
                }
            }
        }
        let detail = format!("aynı temaslar: {}, en çok {peak:.6} piksel", if same { "evet" } else { "hayır" });
        ok &= report("ayak", "oyuncular arası", same && peak < SLIP_PX, detail);
        let all: BTreeMap<_, _> = results.iter().map(|r| (&r.0, &r.1)).collect();
        let data = serde_json::json!({ "variants": all, "same_contacts": same, "max_swap_px": peak, "passed": ok });
        write(&out.join("checks.json"), &data)?;
    }
    println!("{} {}", if ok { "GEÇTİ" } else { "KALDI" }, out.join("checks.json").display());
    Ok(ok)
}
