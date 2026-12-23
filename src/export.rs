//! H.264 + AAC dışa aktarma.

use crate::audio;
use crate::render::{Quality, Renderer};
use crate::review;
use anyhow::{Context, Result, ensure};
use std::io::Write;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Instant;

/// Çıkışta silinen geçici dosya.
struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

pub fn render(r: &mut Renderer, voice: Option<&Path>, frames: Range<i64>, dest: &Path) -> Result<()> {
    let start = Instant::now();
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let wav = Scratch(dest.with_extension("partial.wav"));
    let partial = Scratch(dest.with_extension("partial.mp4"));
    audio::write_wav(&wav.0, &audio::mix(&r.scene, voice, &frames)?)?;

    let mut c = audio::ffmpeg();
    // Kareler standart girdiden gelir, -nostdin burada zararsız.
    c.args(["-loglevel", "error", "-y", "-f", "rawvideo", "-pixel_format", "rgb24"]);
    c.args(["-s", &format!("{}x{}", r.w, r.h), "-r", "30", "-i", "pipe:0", "-i"]).arg(&wav.0);
    c.args(["-c:v", "libx264", "-preset", if r.quality == Quality::Final { "slow" } else { "fast" }]);
    c.args(["-crf", if r.quality == Quality::Draft { "17" } else { "14" }]);
    c.args(["-vf", "scale=out_color_matrix=bt709,format=yuv420p"]);
    c.args(["-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709"]);
    c.args(["-c:a", "aac", "-b:a", "256k", "-movflags", "+faststart"]).arg(&partial.0);
    let mut child = c.stdin(Stdio::piped()).spawn().context("ffmpeg çalıştırılamadı; kurulu mu?")?;
    let mut pipe = child.stdin.take().unwrap();
    let total = frames.end - frames.start;
    let drawn = r.stream(frames.clone(), |f, im| {
        let i = f - frames.start;
        if i % 30 == 0 {
            println!("{i}/{total} kare | {:.1} sn", start.elapsed().as_secs_f64());
        }
        pipe.write_all(&im).context("ffmpeg kareleri kabul etmedi")
    });
    drop(pipe);
    let status = child.wait()?;
    drawn?;
    ensure!(status.success(), "H.264 kodlaması başarısız");
    if let Some((_, peak)) = review::decode(&partial.0)? {
        ensure!(peak <= -1.0, "gerçek tepe {peak} dBTP; -1'i aşmamalı");
    }
    std::fs::rename(&partial.0, dest)?;
    println!("{} | {total} kare | {:.1} sn", dest.display(), start.elapsed().as_secs_f64());
    Ok(())
}
