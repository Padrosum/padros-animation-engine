//! Sahne tanımı: planlar, oyuncular, ses işaretleri.

use crate::camera::{Shot, View};
use crate::character::Spec;
use crate::math::*;
use crate::stage::Stage;
use anyhow::{Context, Result, ensure};
use std::collections::HashSet;
use std::ops::Range;
use std::sync::Arc;

/// Sahnenin davranışı. `animate` zamanın saf fonksiyonu olmalı: kareler sırasız ve paralel hesaplanır.
pub trait Story: Send + Sync {
    /// Durağan dünyayı bir kez kurar.
    fn world(&self, stage: &mut Stage) -> Result<()>;
    /// `t` anındaki oyuncuları ve parçacıkları ekler.
    fn animate(&self, stage: &mut Stage, t: f64) -> Result<()>;
}

pub const FPS: u32 = 30;

#[derive(Clone)]
pub struct Scene {
    pub length: f64,
    pub shots: Vec<Shot>,
    pub cast: Vec<Spec>,
    pub cues: Vec<(f64, String)>,
    /// Kayıttaki başlangıç noktası (saniye).
    pub audio_start: f64,
    pub music: f64,
    pub signs: Vec<String>,
    /// `deform` ve `paint` tanımlayan isteğe bağlı WGSL.
    pub shader: Option<String>,
    pub story: Arc<dyn Story>,
}

impl Scene {
    pub fn validate(&self) -> Result<()> {
        ensure!(self.length > 0.0 && self.audio_start >= 0.0, "length pozitif, audio_start sıfır ya da büyük olmalı");
        let starts: Vec<i64> = self.shots.iter().map(|s| frame_at(s.desc.start, FPS)).collect();
        ensure!(starts.first() == Some(&0), "ilk plan sıfırıncı karede başlamalı");
        ensure!(
            starts.windows(2).all(|w| w[0] < w[1]) && *starts.last().unwrap() < self.end(),
            "planlar artan sırada ve sahne bitmeden başlamalı"
        );
        let mut seen = HashSet::new();
        ensure!(self.shots.iter().all(|s| seen.insert(&s.desc.name)), "plan adları benzersiz olmalı");
        let mut seen = HashSet::new();
        ensure!(self.cast.iter().all(|c| seen.insert(&c.name)), "oyuncu adları benzersiz olmalı");
        self.cast.iter().try_for_each(Spec::validate)?;
        for (_, cue) in &self.cues {
            ensure!(
                crate::audio::CUES.contains(&cue.as_str()),
                "bilinmeyen ses \"{cue}\" ({})",
                crate::audio::CUES.join(", ")
            );
        }
        Ok(())
    }
    fn end(&self) -> i64 {
        frame_at(self.length, FPS)
    }
    pub fn frames(&self) -> Range<i64> {
        0..self.end()
    }
    pub fn shot_frames(&self, name: &str) -> Result<Range<i64>> {
        let i =
            self.shots.iter().position(|s| s.desc.name == name).with_context(|| format!("\"{name}\" adlı plan yok"))?;
        let end = self.shots.get(i + 1).map_or(self.end(), |s| frame_at(s.desc.start, FPS));
        Ok(frame_at(self.shots[i].desc.start, FPS)..end)
    }
    pub fn shot_index(&self, frame: i64) -> usize {
        self.shots.iter().rposition(|s| frame_at(s.desc.start, FPS) <= frame).unwrap_or(0)
    }
    /// `t` anını kurar.
    pub fn stage(&self, t: f64, shot: &Shot, view: &View) -> Result<Stage> {
        let mut s = Stage::new(t, view.eye, &shot.desc.name);
        self.story.animate(&mut s, t).with_context(|| format!("{t:.3}. saniye"))?;
        s.validate().with_context(|| format!("{t:.3}. saniye"))?;
        Ok(s)
    }
}
