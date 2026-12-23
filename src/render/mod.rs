//! wgpu ile ekransız çizim: gölge, model, parçacık, alan derinliği ve örtücü birikimi.

mod setup;

use crate::camera::View;
use crate::character::{self, Spec};
use crate::light;
use crate::math::*;
use crate::scene::{FPS, Scene};
use crate::stage::{MAX_MATERIALS, MAX_SOLES, Stage};
use crate::text::{self, Word};
use anyhow::{Context, Result, ensure};
use bytemuck::Zeroable;
use image::RgbImage;
use rayon::prelude::*;
use setup::{Gpu, Pipelines, Target};
use std::collections::VecDeque;
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum Quality {
    /// 540 × 960
    Draft,
    /// 1080 × 1920
    Preview,
    /// 2160 × 3840
    Final,
}

impl Quality {
    pub fn width(self) -> u32 {
        [540, 1080, 2160][self as usize]
    }
    /// Kareden büyük çizip küçültmek kenarları yumuşatır.
    fn internal(self) -> (u32, u32) {
        [(810, 1440), (1350, 2400), (2700, 4800)][self as usize]
    }
    pub fn name(self) -> &'static str {
        ["draft", "preview", "final"][self as usize]
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Globals {
    vp: [[f32; 4]; 4],
    solar: [[f32; 4]; 4],
    local_sun: [[f32; 4]; 4],
    basis: [[f32; 4]; 3],
    eye: [f32; 3],
    lens: f32,
    light: [f32; 3],
    tm: f32,
    burst: [f32; 3],
    flash: f32,
    sec: f32,
    storm: f32,
    dawn: f32,
    wide: f32,
    rim_gain: f32,
    glint: f32,
    normal_blend: f32,
    pad_count: f32,
    focus: f32,
    blur: f32,
    weight: f32,
    mip_offset: f32,
    size: [f32; 2],
    out_size: [f32; 2],
    user: [f32; 8],
    palette: [[f32; 4]; MAX_MATERIALS * 9],
    pads: [[f32; 4]; MAX_SOLES * 2],
}

fn v4(p: V3) -> [f32; 4] {
    p.as_vec3().extend(0.0).to_array()
}

/// Örtücünün tek örneği.
struct Sample {
    view: View,
    stage: Stage,
    weight: f64,
}

/// CPU'da hazırlanmış kare.
pub struct Frame {
    pub index: i64,
    shot: usize,
    samples: Vec<Sample>,
}

pub struct Renderer {
    pub scene: Scene,
    pub words: Vec<Word>,
    pub quality: Quality,
    pub w: u32,
    pub h: u32,
    gpu: Gpu,
    pipes: Pipelines,
    target: Target,
    land: Option<setup::Buffers>,
    actors: setup::Buffers,
    spray: wgpu::Buffer,
    shot: Option<usize>,
    solar: glam::DMat4,
    free: Vec<wgpu::Buffer>,
}

impl Renderer {
    pub fn new(scene: Scene, quality: Quality, words: &[Word]) -> Result<Self> {
        scene.validate()?;
        let gpu = Gpu::new()?;
        let mut world = Stage::new(0.0, V3::ZERO, "");
        scene.story.world(&mut world).context("dünya kurulamadı")?;
        world.validate()?;
        let pipes = Pipelines::new(&gpu, scene.shader.as_deref())?;
        let w = quality.width();
        let h = w * 16 / 9;
        let target = Target::new(&gpu, &pipes, quality.internal(), (w, h), quality == Quality::Final, &scene.signs);
        let land = (!world.mesh.i.is_empty()).then(|| {
            let mut b = setup::Buffers::new(&gpu, 0, 0);
            b.write(&gpu, bytemuck::cast_slice(&world.mesh.v), &world.mesh.i);
            b
        });
        let actors = setup::Buffers::new(&gpu, 6_000_000, 2_000_000);
        let spray = setup::vertex_buffer(&gpu, 490_000);
        let words = words.iter().filter(|w| w.s >= scene.audio_start).cloned().collect();
        Ok(Self {
            scene,
            words,
            quality,
            w,
            h,
            gpu,
            pipes,
            target,
            land,
            actors,
            spray,
            shot: None,
            solar: glam::DMat4::IDENTITY,
            free: vec![],
        })
    }
    pub fn adapter(&self) -> &str {
        &self.gpu.name
    }

    /// Karenin bütün örneklerini kurar. GPU kullanmaz; istenen iş parçacığında çalışır.
    fn prepare(scene: &Scene, quality: Quality, index: i64, still: bool) -> Result<Frame> {
        let at = scene.shot_index(index);
        let shot = &scene.shots[at];
        let time = index as f64 / FPS as f64;
        let inside = |r: &[(f64, f64)]| r.iter().any(|&(a, b)| (a..=b).contains(&time));
        let (fast, rush) = (inside(&shot.desc.fast), inside(&shot.desc.rush));
        let table = if quality == Quality::Draft { [2, 5, 10] } else { [5, 11, 20] };
        let mut n = table[if rush {
            2
        } else if fast {
            1
        } else {
            0
        }];
        if quality == Quality::Final {
            n *= 2;
        }
        if still {
            n = 1;
        }
        let shutter = if fast { 0.253 } else { 0.23 };
        let mut samples: Vec<Sample> = (0..n)
            .map(|i| {
                let t = (index as f64 + ((i as f64 + 0.5) / n as f64 - 0.5) * shutter) / FPS as f64;
                let view = shot.view(t);
                Ok(Sample { view, stage: scene.stage(t, shot, &view)?, weight: 1.0 / n as f64 })
            })
            .collect::<Result<_>>()?;
        // İfade kare içinde değişirse iki yüz üst üste biner; bütün örnekler ortadakine uyar.
        let mid = samples[n / 2].stage.materials.clone();
        for s in &mut samples {
            let list = &mut s.stage.materials;
            if list.len() == mid.len() && list.iter().zip(&mid).all(|(a, b)| a.0 == b.0) {
                list.clone_from(&mid);
            }
        }
        Ok(Frame { index, shot: at, samples })
    }

    fn select(&mut self, index: usize) {
        if self.shot == Some(index) {
            return;
        }
        self.shot = Some(index);
        let shot = &self.scene.shots[index];
        let (o, scale) = shot.desc.shadow;
        self.solar = light::projection(o, scale, shot.sun.dir, None);
        let mut g = Globals::zeroed();
        g.solar = self.solar.as_mat4().to_cols_array_2d();
        self.write(&g);
        let mut enc = self.gpu.encoder();
        {
            let mut pass = setup::depth_pass(&mut enc, &self.target.sun);
            if let Some(land) = &self.land {
                pass.set_pipeline(&self.pipes.depth_static);
                pass.set_bind_group(0, &self.target.globals, &[]);
                land.draw(&mut pass);
            }
        }
        self.gpu.queue.submit([enc.finish()]);
    }

    fn write(&self, g: &Globals) {
        self.gpu.queue.write_buffer(&self.target.uniform, 0, bytemuck::bytes_of(g));
    }

    fn globals(&self, view: &View, s: &Stage, weight: f64) -> Globals {
        let shot = &self.scene.shots[self.shot.unwrap_or(0)];
        let local = light::projection(
            view.eye - view.basis.z_axis * view.focus,
            12.0,
            shot.sun.dir,
            Some(self.target.actor_size),
        );
        let f = |x: f64| x as f32;
        let u = &s.uniforms;
        let mut g = Globals {
            vp: view.vp.as_mat4().to_cols_array_2d(),
            solar: self.solar.as_mat4().to_cols_array_2d(),
            local_sun: local.as_mat4().to_cols_array_2d(),
            basis: [v4(view.basis.x_axis), v4(view.basis.y_axis), v4(view.basis.z_axis)],
            eye: view.eye.as_vec3().to_array(),
            lens: f(view.lens),
            light: shot.sun.dir.as_vec3().to_array(),
            tm: f(u.clock),
            burst: u.burst.as_vec3().to_array(),
            flash: f(u.flash),
            sec: f(u.clock + self.scene.audio_start),
            storm: f(shot.sun.storm),
            dawn: f(shot.sun.dawn),
            wide: f(ease(12.0, 82.0, view.focus)),
            rim_gain: f(shot.desc.rim),
            glint: f(u.glint),
            normal_blend: f(u.normal_blend),
            pad_count: s.soles.len().min(MAX_SOLES) as f32,
            focus: f(view.focus),
            blur: f(0.49 + 0.46 * (1.0 - ease(3.0, 12.0, view.focus))),
            weight: f(weight),
            mip_offset: if self.quality == Quality::Final { 1.0 } else { 0.0 },
            size: [self.target.size.0 as f32, self.target.size.1 as f32],
            out_size: [self.w as f32, self.h as f32],
            user: u.user.map(|x| x as f32),
            ..Globals::zeroed()
        };
        for (j, (spec, mood)) in s.materials.iter().enumerate() {
            let who = self.scene.cast.iter().position(|c| c == spec).map_or(0, |i| i + 1);
            g.palette[j * 9] = [spec.style as u8 as f32, *mood as u8 as f32, who as f32, 0.0];
            let colors = [spec.skin, spec.body, spec.clothes, spec.hair, spec.hat, spec.cheek, spec.eyes, spec.mouth];
            for (i, c) in colors.iter().enumerate() {
                g.palette[j * 9 + 1 + i] = [c.0[0], c.0[1], c.0[2], 0.0];
            }
        }
        for (i, (heel, toe)) in s.soles.iter().take(MAX_SOLES).enumerate() {
            g.pads[2 * i] = v4(*heel);
            g.pads[2 * i + 1] = v4(*toe);
        }
        g
    }

    /// Kameraya göre arkadan öne sıralı, yakında sönen parçacıklar.
    fn sorted_spray(view: &View, s: &Stage) -> Vec<crate::air::Particle> {
        let mut rows: Vec<(f64, crate::air::Particle)> = s
            .air
            .rows
            .iter()
            .filter_map(|&p| {
                let z = (view.eye - v(p[0] as f64, p[1] as f64, p[2] as f64)).dot(view.basis.z_axis);
                let mut p = p;
                p[4] *= sat((z - 0.32) / (p[3] as f64 * 1.3 + 0.38)) as f32;
                (z > 0.09 && p[4] > 0.001).then_some((z, p))
            })
            .collect();
        rows.sort_by(|a, b| b.0.total_cmp(&a.0));
        rows.into_iter().map(|r| r.1).collect()
    }

    fn expose(&mut self, s: &Sample, first: bool) {
        self.write(&self.globals(&s.view, &s.stage, s.weight));
        self.actors.write(&self.gpu, bytemuck::cast_slice(&s.stage.mesh.v), &s.stage.mesh.i);
        let spray = Self::sorted_spray(&s.view, &s.stage);
        let bytes: &[u8] = bytemuck::cast_slice(&spray);
        if bytes.len() as u64 > self.spray.size() {
            self.spray = setup::vertex_buffer(&self.gpu, bytes.len() as u64 * 2);
        }
        self.gpu.queue.write_buffer(&self.spray, 0, bytes);

        let (t, p) = (&self.target, &self.pipes);
        let mut enc = self.gpu.encoder();
        {
            let mut pass = setup::depth_pass(&mut enc, &t.actor);
            pass.set_pipeline(&p.depth_local);
            pass.set_bind_group(0, &t.globals, &[]);
            self.actors.draw(&mut pass);
        }
        {
            let mut pass = setup::color_pass(&mut enc, &t.image_base, Some(&t.depth), true);
            pass.set_bind_group(0, &t.globals, &[]);
            pass.set_bind_group(1, &t.world, &[]);
            pass.set_pipeline(&p.sky);
            pass.draw(0..3, 0..1);
            pass.set_pipeline(&p.model);
            if let Some(land) = &self.land {
                land.draw(&mut pass);
            }
            self.actors.draw(&mut pass);
            if !spray.is_empty() {
                pass.set_pipeline(&p.spray);
                pass.set_vertex_buffer(0, self.spray.slice(..));
                pass.draw(0..4, 0..spray.len() as u32);
            }
        }
        for (view, bind) in &t.mips {
            let mut pass = setup::color_pass(&mut enc, view, None, true);
            pass.set_pipeline(&p.mip);
            pass.set_bind_group(0, bind, &[]);
            pass.draw(0..3, 0..1);
        }
        {
            let mut pass = setup::color_pass(&mut enc, &t.sum, None, first);
            pass.set_pipeline(&p.finish);
            pass.set_bind_group(0, &t.globals, &[]);
            pass.set_bind_group(1, &t.image_bind, &[]);
            pass.draw(0..3, 0..1);
        }
        self.gpu.queue.submit([enc.finish()]);
    }

    /// Kareyi GPU'ya gönderir; sonuç [`Self::collect`] ile alınır.
    fn submit(&mut self, frame: &Frame) -> wgpu::Buffer {
        self.select(frame.shot);
        for (i, s) in frame.samples.iter().enumerate() {
            self.expose(s, i == 0);
        }
        let t = &self.target;
        let mut enc = self.gpu.encoder();
        {
            let mut pass = setup::color_pass(&mut enc, &t.out_view, None, true);
            pass.set_pipeline(&self.pipes.resolve);
            pass.set_bind_group(0, &t.globals, &[]);
            pass.set_bind_group(1, &t.sum_bind, &[]);
            pass.draw(0..3, 0..1);
        }
        let buf = self.free.pop().unwrap_or_else(|| self.gpu.readback(self.w, self.h));
        self.gpu.copy(&mut enc, &t.out, &buf, self.w, self.h);
        self.gpu.queue.submit([enc.finish()]);
        buf.map_async(wgpu::MapMode::Read, .., |_| {});
        buf
    }

    fn collect(&mut self, buf: wgpu::Buffer) -> Result<RgbImage> {
        let im = self.gpu.pixels(&buf, self.w, self.h)?;
        buf.unmap();
        self.free.push(buf);
        Ok(im)
    }

    /// Altyazısız tek kare.
    pub fn plain(&mut self, index: i64, still: bool) -> Result<RgbImage> {
        let frame = Self::prepare(&self.scene, self.quality, index, still)?;
        let buf = self.submit(&frame);
        self.collect(buf)
    }
    pub fn draw(&mut self, index: i64, still: bool) -> Result<RgbImage> {
        let mut im = self.plain(index, still)?;
        self.caption(&mut im, index);
        Ok(im)
    }
    fn caption(&self, im: &mut RgbImage, index: i64) {
        text::caption(im, index as f64 / FPS as f64 + self.scene.audio_start, &self.words);
    }

    /// Kareleri sırayla üretir: geometri çekirdeklere dağılır, GPU arkada üç kare taşır.
    pub fn stream(&mut self, frames: Range<i64>, mut sink: impl FnMut(i64, RgbImage) -> Result<()>) -> Result<()> {
        const IN_FLIGHT: usize = 3;
        // 4K'da kare başına örnek çok; bellek için küçük öbekler.
        let chunk = if self.quality == Quality::Final { 2 } else { 8 };
        let (scene, quality) = (self.scene.clone(), self.quality);
        std::thread::scope(|scope| {
            let (tx, rx) = std::sync::mpsc::sync_channel::<Result<Frame>>(chunk);
            scope.spawn(move || {
                let all: Vec<i64> = frames.collect();
                for group in all.chunks(chunk) {
                    let ready: Vec<_> = group.par_iter().map(|&f| Self::prepare(&scene, quality, f, false)).collect();
                    for f in ready {
                        if tx.send(f).is_err() {
                            return;
                        }
                    }
                }
            });
            let mut flight = VecDeque::new();
            let mut finish = |r: &mut Self, (index, buf): (i64, wgpu::Buffer)| {
                let mut im = r.collect(buf)?;
                r.caption(&mut im, index);
                sink(index, im)
            };
            for frame in rx {
                let frame = frame?;
                let buf = self.submit(&frame);
                flight.push_back((frame.index, buf));
                if flight.len() >= IN_FLIGHT {
                    let next = flight.pop_front().unwrap();
                    finish(self, next)?;
                }
            }
            while let Some(next) = flight.pop_front() {
                finish(self, next)?;
            }
            Ok(())
        })
    }

    fn trace(&mut self, globals: &Globals, stage: &Stage, land: bool) -> Result<RgbImage> {
        self.write(globals);
        self.actors.write(&self.gpu, bytemuck::cast_slice(&stage.mesh.v), &stage.mesh.i);
        let t = &self.target;
        let (w, h) = t.size;
        let mut enc = self.gpu.encoder();
        {
            let mut pass = setup::color_pass(&mut enc, &t.trace_view, Some(&t.depth), true);
            pass.set_bind_group(0, &t.globals, &[]);
            pass.set_bind_group(1, &t.world, &[]);
            pass.set_pipeline(&self.pipes.trace);
            if let Some(b) = self.land.as_ref().filter(|_| land) {
                b.draw(&mut pass);
            }
            self.actors.draw(&mut pass);
        }
        let buf = self.gpu.readback(w, h);
        self.gpu.copy(&mut enc, &t.trace, &buf, w, h);
        self.gpu.queue.submit([enc.finish()]);
        buf.map_async(wgpu::MapMode::Read, .., |_| {});
        self.gpu.pixels(&buf, w, h)
    }

    /// Yüz/kenar/yanak etiketleri, çıktı boyutunda.
    pub fn mask(&mut self, index: i64) -> Result<RgbImage> {
        let mut frame = Self::prepare(&self.scene, self.quality, index, true)?;
        self.select(frame.shot);
        let s = frame.samples.pop().context("örnek yok")?;
        let g = self.globals(&s.view, &s.stage, 1.0);
        let im = self.trace(&g, &s.stage, true)?;
        Ok(image::imageops::resize(&im, self.w, self.h, image::imageops::FilterType::Nearest))
    }

    /// Karşıdan görünen çıplak kafanın piksel genişliği ve yüksekliği.
    pub fn head_size(&mut self, spec: &Spec) -> Result<(u32, u32)> {
        ensure!(self.scene.cast.contains(spec), "{} oyuncu listesinde değil", spec.name);
        let view = View::new(v(0.0, 0.0, 9.0), -V3::Z, 9.0, 16.0, 0.0);
        let mut s = Stage::new(0.0, view.eye, "");
        let slot = s.material(spec, None);
        character::skull(&mut s, V3::ZERO, M3::IDENTITY, spec, slot);
        let im = self.trace(&self.globals(&view, &s, 1.0), &s, false)?;
        let (mut x, mut y) = ((u32::MAX, 0), (u32::MAX, 0));
        for (px, py, p) in im.enumerate_pixels() {
            if p.0[0] > 0 {
                x = (x.0.min(px), x.1.max(px));
                y = (y.0.min(py), y.1.max(py));
            }
        }
        ensure!(x.0 <= x.1, "{}: kafa görünmüyor", spec.name);
        Ok((x.1 - x.0 + 1, y.1 - y.0 + 1))
    }
}

/// Seçilen ekran kartının adı.
pub fn adapter() -> Result<String> {
    Ok(Gpu::new()?.name)
}
