//! Sentezlenen efektler, küçük pizzicato vals ve ses düzeyi.

use crate::math::*;
use crate::rng::Rng;
use crate::scene::{FPS, Scene};
use anyhow::{Context, Result, bail, ensure};
use std::collections::VecDeque;
use std::io::Write;
use std::ops::Range;
use std::path::Path;
use std::process::{Command, Stdio};

pub const RATE: usize = 48_000;
pub const CUES: [&str; 9] = ["step", "chime", "pass", "ski", "wind", "click", "thump", "crack", "rumble"];
/// Hedef gürlük (LUFS).
const TARGET: f64 = -14.0;

const SR: f64 = RATE as f64;
type Stereo = Vec<[f64; 2]>;

pub fn ffmpeg() -> Command {
    let mut c = Command::new("ffmpeg");
    c.args(["-hide_banner", "-nostdin"]);
    c
}

/// ffmpeg'i çalıştırıp çıktısını verir; hata metnini kaybetmez.
pub fn run(mut c: Command) -> Result<std::process::Output> {
    let out = c.output().context("ffmpeg çalıştırılamadı; kurulu mu?")?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let tail: Vec<&str> = err.lines().rev().take(6).collect();
        bail!("ffmpeg hata verdi:\n{}", tail.into_iter().rev().collect::<Vec<_>>().join("\n"));
    }
    Ok(out)
}

/// EBU R128 ölçümü: (LUFS, gerçek tepe dBTP). Sessizlikte `None`.
pub fn meter(input: &[&str], pcm: Option<Vec<u8>>) -> Result<Option<(f64, f64)>> {
    let mut c = Command::new("ffmpeg");
    c.args(["-hide_banner", "-nostats", "-xerror"]).args(input);
    c.args(["-af", "ebur128=peak=true:framelog=verbose", "-f", "null", "-"]);
    c.stdin(if pcm.is_some() { Stdio::piped() } else { Stdio::null() });
    let mut child =
        c.stdout(Stdio::null()).stderr(Stdio::piped()).spawn().context("ffmpeg çalıştırılamadı; kurulu mu?")?;
    let feed = pcm.map(|data| {
        let mut pipe = child.stdin.take().unwrap();
        std::thread::spawn(move || pipe.write_all(&data))
    });
    let out = child.wait_with_output()?;
    if let Some(f) = feed {
        let _ = f.join();
    }
    let log = String::from_utf8_lossy(&out.stderr).into_owned();
    ensure!(out.status.success(), "ses ölçülemedi:\n{log}");
    let last = |key: &str, unit: &str| -> Option<f64> {
        let line = log.lines().rev().find(|l| l.trim_start().starts_with(key) && l.contains(unit))?;
        line.trim_start()[key.len()..].trim().split(' ').next()?.parse().ok()
    };
    let lufs = last("I:", "LUFS").context("ölçüm okunamadı")?;
    Ok(last("Peak:", "dBFS").filter(|p| p.is_finite()).map(|peak| (lufs, peak)))
}

fn clock(sec: f64) -> Vec<f64> {
    (0..(SR * sec) as usize).map(|i| i as f64 / SR).collect()
}
fn osc(t: &[f64], f: impl Fn(f64) -> f64) -> Vec<f64> {
    let mut phase = 0.0;
    t.iter()
        .map(|&t| {
            phase += f(t) * 2.0 * PI / SR;
            phase.sin()
        })
        .collect()
}
fn gate(t: f64, attack: f64, decay: f64) -> f64 {
    (1.0 - (-t / attack).exp()) * (-t / decay).exp()
}

/// Dördüncü derece Butterworth bant geçiren süzgecin iki ikinci derece bölümü (kazançsız).
fn bandpass(lo: f64, hi: f64) -> [[f64; 2]; 2] {
    let warp = |f: f64| 2.0 * SR * (PI * f / SR).tan();
    let (a, b) = (warp(lo), warp(hi));
    // Alçak geçiren prototip kutbu (-√½ + i√½) banda taşınır; eşlenikler bölümün içindedir.
    let half = (b - a) / 2.0 * std::f64::consts::FRAC_1_SQRT_2;
    let p = (-half, half);
    let (re, im) = (p.0 * p.0 - p.1 * p.1 - a * b, 2.0 * p.0 * p.1);
    let mag = re.hypot(im);
    let root = (((mag + re) / 2.0).max(0.0).sqrt(), ((mag - re) / 2.0).max(0.0).sqrt().copysign(im));
    [1.0, -1.0].map(|s| {
        let (x, y) = (p.0 + s * root.0, p.1 + s * root.1);
        // Çift doğrusal dönüşüm: z = (2fs + s) / (2fs - s)
        let k = 2.0 * SR;
        let d = (k - x).powi(2) + y * y;
        let zr = ((k + x) * (k - x) - y * y) / d;
        let zi = 2.0 * k * y / d;
        [-2.0 * zr, zr * zr + zi * zi]
    })
}

struct Synth {
    out: Stereo,
    rng: Rng,
}

impl Synth {
    /// Birim sapmalı bant sınırlı gürültü.
    fn band(&mut self, n: usize, lo: f64, hi: f64) -> Vec<f64> {
        let mut x: Vec<f64> = (0..n).map(|_| self.rng.normal()).collect();
        for [a1, a2] in bandpass(lo, hi) {
            let (mut z1, mut z2) = (0.0, 0.0);
            for s in &mut x {
                let y = *s + z1;
                z1 = z2 - a1 * y;
                z2 = -*s - a2 * y;
                *s = y;
            }
        }
        let mean = x.iter().sum::<f64>() / n.max(1) as f64;
        let std = (x.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n.max(1) as f64).sqrt().max(1e-12);
        x.iter_mut().for_each(|v| *v /= std);
        x
    }
    /// `pan` -1 sol, 1 sağ.
    fn put(&mut self, at: f64, s: impl IntoIterator<Item = f64>, pan: f64) {
        let start = (SR * at).round() as i64;
        let gain = [(0.5 - 0.46 * pan).sqrt(), (0.5 + 0.46 * pan).sqrt()];
        for (i, x) in s.into_iter().enumerate() {
            if let Some(o) = usize::try_from(start + i as i64).ok().and_then(|i| self.out.get_mut(i)) {
                o[0] += x * gain[0];
                o[1] += x * gain[1];
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn rush(&mut self, at: f64, sec: f64, lo: f64, hi: f64, vol: f64, pan: f64, attack: f64) {
        let t = clock(sec * 5.0);
        let n = self.band(t.len(), lo, hi);
        self.put(at, t.iter().zip(n).map(|(&t, n)| vol * n * gate(t, attack, sec)), pan);
    }
    fn note(&mut self, at: f64, f: f64, vol: f64, decay: f64, pan: f64) {
        let t = clock(6.0 * decay);
        let a = osc(&t, |t| f * (1.0 + 0.013 * (-66.0 * t).exp()));
        let b = osc(&t, |_| 2.01 * f);
        let c = osc(&t, |_| 3.98 * f);
        self.put(at, (0..t.len()).map(|i| (a[i] + 0.35 * b[i] + 0.14 * c[i]) * vol * gate(t[i], 0.003, decay)), pan);
    }
    fn click(&mut self, at: f64, vol: f64) {
        self.note(at, 305.0, vol, 0.032, 0.0);
        self.note(at, 1323.0, vol * 0.35, 0.021, 0.0);
        self.rush(at, 0.017, 579.0, 4648.0, vol * 0.69, 0.0, 0.0009);
    }
    fn cue(&mut self, at: f64, cue: &str) -> Result<()> {
        match cue {
            "step" => {
                self.click(at, 0.04);
                self.rush(at + 0.013, 0.044, 138.0, 1275.0, 0.039, 0.41, 0.009);
            }
            "click" => self.click(at, 0.058),
            "pass" => {
                let (dur, pitch) = (0.76, 1124.0);
                let t = clock(dur);
                let low = self.band(t.len(), 90.0, pitch);
                let high = self.band(t.len(), pitch, 3900.0);
                let tone = osc(&t, |t| 353.0 - 237.0 * t / dur);
                for d in [-1.0, 1.0] {
                    let s: Vec<f64> = (0..t.len())
                        .map(|i| {
                            let u = t[i] / dur;
                            let env = (-((u - 0.51) / 0.218f64).powi(2)).exp();
                            0.049 * env * (low[i] * 0.76 + high[i] * 0.195 + 0.22 * tone[i]) * (0.5 + d * (u - 0.5))
                        })
                        .collect();
                    self.put(at - dur / 2.0, s, d);
                }
            }
            "thump" => {
                let vol = 0.156;
                let t = clock(1.8);
                let body = osc(&t, |t| 49.0 + 181.0 * (-27.0 * t).exp());
                let n = self.band(t.len(), 32.0, 237.0);
                self.put(at, (0..t.len()).map(|i| vol * (body[i] + 0.32 * n[i]) * gate(t[i], 0.0013, 0.264)), 0.0);
                self.rush(at, 0.082, 143.0, 4056.0, vol * 0.46, 0.0, 0.001);
                self.rush(at + 0.11, 0.29, 63.0, 899.0, vol * 0.26, -0.37, 0.016);
                self.rush(at + 0.32, 0.227, 123.0, 1367.0, vol * 0.15, 0.6, 0.046);
            }
            "chime" => {
                for f in [1643.0, 2537.0, 4813.0] {
                    self.note(at, f, 0.018, 0.081, 0.31);
                }
            }
            "wind" => {
                for d in [-1.0, 1.0] {
                    self.rush(at, 1.56, 108.0, 975.0, 0.012, d, 0.25);
                }
            }
            "ski" => {
                for d in [-1.0, 1.0] {
                    let t = clock(2.4);
                    let n = t.len();
                    let (a, b, c) =
                        (self.band(n, 397.0, 1291.0), self.band(n, 1606.0, 7227.0), self.band(n, 6232.0, 11830.0));
                    let wobble = self.band(n, 27.0, 83.0);
                    let s = (0..n).map(|i| {
                        let e = (PI * t[i] / 2.4).sin().max(0.0).powf(1.1)
                            * (0.7 + 1.06 * (-((t[i] - 1.6) / 0.28f64).powi(2)).exp());
                        (0.018 * a[i] + 0.016 * b[i] + 0.007 * c[i]) * e * (1.0 + 0.31 * wobble[i])
                    });
                    self.put(at, s.collect::<Vec<_>>(), d);
                }
            }
            "crack" => {
                for i in 0..34 {
                    let dt = if i == 0 { 0.0 } else { self.rng.range(0.022, 0.69) };
                    let vol = if i == 0 { 0.097 } else { self.rng.range(0.006, 0.039) };
                    let pan = (dt * 24.0).sin() * 0.88;
                    self.rush(at + dt, 0.022, 1172.0, 9237.0, vol, pan, 0.0004);
                    self.rush(at + dt, 0.062, 172.0, 1112.0, vol * 0.92, pan, 0.0008);
                    let t = clock(0.18);
                    let f = self.rng.range(370.0, 816.0);
                    let s = osc(&t, |t| f * (-8.0 * t).exp());
                    self.put(at + dt, t.iter().zip(s).map(|(&t, s)| s * vol * gate(t, 0.001, 0.031)), pan);
                }
            }
            "rumble" => {
                let env = Pairs(&[
                    (0.0, 0.0),
                    (0.4, 0.21),
                    (0.65, 0.76),
                    (1.34, 1.23),
                    (1.81, 0.87),
                    (2.24, 0.49),
                    (2.72, 0.9),
                    (2.97, 0.29),
                    (3.55, 0.0),
                ]);
                for d in [-1.0, 1.0] {
                    let t = clock(3.68);
                    let n = t.len();
                    let layers =
                        [(0.045, 33.0, 92.0), (0.023, 93.0, 298.0), (0.012, 310.0, 910.0), (0.006, 2107.0, 6729.0)]
                            .map(|(g, lo, hi)| (g, self.band(n, lo, hi)));
                    let wobble = self.band(n, 11.0, 32.0);
                    let s: Vec<f64> = (0..n)
                        .map(|i| {
                            let snow: f64 = layers.iter().map(|(g, b)| g * b[i]).sum();
                            env.at(t[i]) * snow * (1.0 + 0.16 * wobble[i])
                        })
                        .collect();
                    self.put(at, s, d);
                    for _ in 0..18 {
                        let (dt, sec, vol) =
                            (self.rng.range(0.27, 1.76), self.rng.range(0.043, 0.16), self.rng.range(0.009, 0.058));
                        self.rush(at + dt, sec, 57.0, 230.0, vol, d, 0.009);
                    }
                }
            }
            _ => bail!("bilinmeyen ses: {cue}"),
        }
        Ok(())
    }
    /// Bir saniyelik ölçülerle kısa vals.
    fn waltz(&mut self, seconds: usize) {
        const CHORDS: [[i32; 5]; 8] = [
            [50, 57, 62, 66, 69],
            [45, 52, 61, 64, 69],
            [47, 54, 62, 66, 71],
            [43, 50, 59, 62, 67],
            [50, 57, 62, 66, 69],
            [43, 50, 59, 62, 67],
            [45, 52, 61, 64, 67],
            [50, 57, 62, 66, 69],
        ];
        const MELODY: [usize; 16] = [2, 4, 3, 2, 3, 4, 2, 3, 4, 3, 2, 3, 4, 3, 2, 4];
        let hz = |n: i32| 440.0 * 2f64.powf((n - 69) as f64 / 12.0);
        let vol = 0.0131;
        for bar in 0..seconds {
            let chord = CHORDS[bar % 8];
            let at = bar as f64;
            self.note(at, hz(chord[0]), vol * 1.52, 0.157, -0.13);
            for j in [1.0, 2.0] {
                for &n in &chord[2..] {
                    self.note(at + j / 3.0, hz(n), vol * 0.441, 0.068, 0.37);
                }
            }
            for j in 0..if bar % 4 == 0 { 2 } else { 1 } {
                let n = chord[MELODY[(bar * 2 + j) % 16]];
                self.note(at + j as f64 * 0.5, hz(n + 12), vol * 0.671, 0.117, -0.31);
            }
        }
    }
}

struct Pairs<'a>(&'a [(f64, f64)]);
impl Pairs<'_> {
    fn at(&self, x: f64) -> f64 {
        let i = self.0.partition_point(|p| p.0 <= x);
        if i == 0 || i == self.0.len() {
            return self.0[i.saturating_sub(1)].1;
        }
        let (a, b) = (self.0[i - 1], self.0[i]);
        lerp(a.1, b.1, (x - a.0) / (b.0 - a.0))
    }
}

/// Sesi tek kanal 48 kHz örneklere çözer.
pub fn decode_mono(path: &Path, start: f64, length: Option<f64>) -> Result<Vec<f32>> {
    let mut c = ffmpeg();
    c.args(["-v", "error", "-i"]).arg(path).args(["-ss", &start.to_string()]);
    if let Some(l) = length {
        c.args(["-t", &l.to_string()]);
    }
    c.args(["-ac", "1", "-ar", &RATE.to_string(), "-f", "f32le", "-"]);
    let raw = run(c)?.stdout;
    Ok(raw.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect())
}

/// Tepeleri ileriye bakarak yumuşakça bastırır.
fn limit(out: &mut Stereo) {
    const HOLD: usize = 600;
    const SMOOTH: usize = 370;
    const CEILING: f64 = 0.75;
    let n = out.len();
    let level: Vec<f64> = out.iter().map(|s| s[0].abs().max(s[1].abs())).collect();
    let mut queue: VecDeque<usize> = VecDeque::new();
    let mut gain = Vec::with_capacity(n);
    let mut next = 0;
    for i in 0..n {
        while next < n && next <= i + HOLD {
            while queue.back().is_some_and(|&b| level[b] <= level[next]) {
                queue.pop_back();
            }
            queue.push_back(next);
            next += 1;
        }
        while queue.front().is_some_and(|&f| f + HOLD < i) {
            queue.pop_front();
        }
        gain.push((CEILING / level[queue[0]].max(1e-4)).min(1.0));
    }
    let mut sum = vec![0.0; n + 1];
    for i in 0..n {
        sum[i + 1] = sum[i] + gain[i];
    }
    for (i, s) in out.iter_mut().enumerate() {
        let (a, b) = (i.saturating_sub(SMOOTH), (i + SMOOTH + 1).min(n));
        let g = (sum[b] - sum[a]) / (b - a) as f64;
        *s = s.map(|x| x * g);
    }
}

/// Konuşma, efekt ve müziği karıştırıp istenen kare aralığını döndürür.
pub fn mix(scene: &Scene, voice: Option<&Path>, frames: &Range<i64>) -> Result<Vec<[f32; 2]>> {
    let per = RATE / FPS as usize;
    let total = scene.frames().end as usize * per;
    let mut s = Synth { out: vec![[0.0; 2]; total], rng: Rng::new(1408) };
    for (at, cue) in &scene.cues {
        s.cue(*at, cue)?;
    }
    // Efektlere kısa, çapraz yansımalar.
    for (dt, g) in [(0.067, 0.098), (0.139, 0.086), (0.231, 0.039)] {
        let d = (SR * dt) as usize;
        for i in (d..total).rev() {
            let from = s.out[i - d];
            s.out[i][0] += from[1] * g;
            s.out[i][1] += from[0] * g;
        }
    }
    if scene.music > 0.0 {
        let foley = std::mem::replace(&mut s.out, vec![[0.0; 2]; total]);
        s.waltz(scene.length.ceil() as usize);
        for (o, f) in s.out.iter_mut().zip(foley) {
            *o = [o[0] * 2.89 * scene.music + f[0], o[1] * 2.89 * scene.music + f[1]];
        }
    }
    if let Some(v) = voice {
        for (o, v) in s.out.iter_mut().zip(decode_mono(v, scene.audio_start, Some(scene.length))?) {
            o[0] += v as f64;
            o[1] += v as f64;
        }
    }
    let mut out: Stereo = s.out[frames.start as usize * per..frames.end as usize * per].to_vec();
    let fade = out.len().min(2400);
    let n = out.len();
    for (i, s) in out[n - fade..].iter_mut().enumerate() {
        let g = 1.0 - i as f64 / (fade.max(2) - 1) as f64;
        *s = s.map(|x| x * g);
    }
    // Sınırlayıcı düzeyi düşürebilir; ölç, düzelt, yeniden ölç.
    for attempt in 0..3 {
        let pcm = out.iter().flatten().flat_map(|&x| (x as f32).to_le_bytes()).collect();
        let rate = RATE.to_string();
        let Some((lufs, _)) = meter(&["-f", "f32le", "-ar", &rate, "-ac", "2", "-i", "-"], Some(pcm))? else {
            break;
        };
        if attempt > 0 && (lufs - TARGET).abs() <= 0.5 {
            break;
        }
        if lufs > -70.0 {
            let g = 10f64.powf((TARGET - lufs) / 20.0);
            out.iter_mut().for_each(|s| *s = s.map(|x| x * g));
        }
        limit(&mut out);
    }
    Ok(out.into_iter().map(|s| s.map(|x| x as f32)).collect())
}

pub fn write_wav(path: &Path, data: &[[f32; 2]]) -> Result<()> {
    let bytes = (data.len() * 4) as u32;
    let mut w = Vec::with_capacity(44 + bytes as usize);
    w.extend(b"RIFF");
    w.extend((36 + bytes).to_le_bytes());
    w.extend(b"WAVEfmt ");
    w.extend(16u32.to_le_bytes());
    w.extend([1u16, 2].map(u16::to_le_bytes).concat());
    w.extend([RATE as u32, RATE as u32 * 4].map(u32::to_le_bytes).concat());
    w.extend([4u16, 16].map(u16::to_le_bytes).concat());
    w.extend(b"data");
    w.extend(bytes.to_le_bytes());
    w.extend(data.iter().flatten().flat_map(|x| ((x.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()));
    std::fs::write(path, w).with_context(|| path.display().to_string())
}
