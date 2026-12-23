//! Kontakt sayfası ve video çözme.

use crate::audio;
use crate::scene::FPS;
use crate::text;
use anyhow::{Context, Result, ensure};
use image::{Rgb, RgbImage, imageops};
use std::path::{Path, PathBuf};

/// Dosyayı baştan sona çözer, ses düzeyini bildirir.
pub fn decode(path: &Path) -> Result<Option<(f64, f64)>> {
    let p = path.to_str().context("dosya yolu UTF-8 değil")?;
    let m = audio::meter(&["-i", p, "-map", "0:v:0", "-map", "0:a:0"], None)?;
    match m {
        Some((lufs, peak)) => println!("Video ve ses çözüldü | {lufs} LUFS | tepe {peak} dBTP"),
        None => println!("Video ve ses çözüldü | ses kaydı sessiz"),
    }
    Ok(m)
}

/// Videonun kare sayısı ve kare hızı.
pub fn probe(path: &Path) -> Result<(i64, String)> {
    let out = std::process::Command::new("ffprobe")
        .args(["-v", "error", "-select_streams", "v:0", "-count_packets"])
        .args(["-show_entries", "stream=nb_read_packets,r_frame_rate", "-of", "csv=p=0"])
        .arg(path)
        .output()
        .context("ffprobe çalıştırılamadı")?;
    let text = String::from_utf8_lossy(&out.stdout);
    let (rate, count) = text.trim().split_once(',').with_context(|| format!("{} okunamadı", path.display()))?;
    Ok((count.trim_matches(',').parse()?, rate.into()))
}

/// Videodan her `every` karede birini `w`×`h` boyutunda okur.
pub fn frames(path: &Path, every: i64, w: u32, h: u32) -> Result<Vec<RgbImage>> {
    let mut c = audio::ffmpeg();
    c.args(["-v", "error", "-i"]).arg(path);
    let filter = format!(
        "select=not(mod(n\\,{every})),scale={w}:{h}:flags=area:in_color_matrix=bt709:out_range=full,format=rgb24"
    );
    c.args(["-an", "-vf", &filter, "-fps_mode", "passthrough", "-f", "rawvideo", "-"]);
    let raw = audio::run(c)?.stdout;
    let size = (w * h * 3) as usize;
    ensure!(!raw.is_empty() && raw.len() % size == 0, "{}: eksik kare", path.display());
    Ok(raw.chunks_exact(size).map(|c| RgbImage::from_raw(w, h, c.to_vec()).unwrap()).collect())
}

pub fn grid(items: &[(String, RgbImage)], path: &Path, cols: usize) -> Result<()> {
    ensure!(!items.is_empty(), "gösterilecek kare yok");
    let cols = cols.min(items.len()) as u32;
    let (w, h) = items[0].1.dimensions();
    let rows = (items.len() as u32).div_ceil(cols);
    let mut sheet = RgbImage::from_pixel(cols * (w + 5) + 5, rows * (h + 5) + 5, Rgb([18, 24, 42]));
    for (i, (name, im)) in items.iter().enumerate() {
        let i = i as u32;
        let (x, y) = (5 + i % cols * (w + 5), 5 + i / cols * (h + 5));
        imageops::replace(&mut sheet, im, x as i64, y as i64);
        text::label(&mut sheet, x as f32 + 7.0, y as f32 + 24.0, name, 22.0);
    }
    save(path, &sheet)
}

pub fn save(path: &Path, im: &RgbImage) -> Result<()> {
    if path.extension().is_some_and(|e| e == "jpg") {
        let file = std::io::BufWriter::new(std::fs::File::create(path)?);
        image::codecs::jpeg::JpegEncoder::new_with_quality(file, 94).encode_image(im)?;
    } else {
        im.save(path)?;
    }
    println!("{}", path.display());
    Ok(())
}

/// Saniyede bir kareyle kontakt sayfası.
pub fn sheet(video: &Path) -> Result<PathBuf> {
    decode(video)?;
    let (count, rate) = probe(video)?;
    println!("{count} kare, {rate} fps");
    let items: Vec<_> =
        frames(video, FPS as i64, 216, 384)?.into_iter().enumerate().map(|(i, im)| (format!("{i}s"), im)).collect();
    let stem = video.file_stem().and_then(|s| s.to_str()).unwrap_or("video");
    let path = video.with_file_name(format!("{stem}-sheet.jpg"));
    grid(&items, &path, 9)?;
    Ok(path)
}
