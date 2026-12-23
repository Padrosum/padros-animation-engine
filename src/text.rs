//! Fredoka Bold ile altyazı, tabela ve etiket.

use crate::math::{ease, sat};
use ab_glyph::{Font, FontRef, PxScale, ScaleFont, VariableFont, point};
use image::{GrayImage, Rgb, RgbImage, Rgba, RgbaImage, imageops};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// Kayıttaki bir sözcük ve zamanı (saniye).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Word {
    pub w: String,
    pub s: f64,
    pub e: f64,
}

fn font() -> &'static FontRef<'static> {
    static FONT: OnceLock<FontRef<'static>> = OnceLock::new();
    FONT.get_or_init(|| {
        let mut f = FontRef::try_from_slice(include_bytes!("../assets/Fredoka.ttf")).expect("gömülü yazı tipi");
        f.set_variation(b"wght", 700.0);
        f
    })
}

/// `size` em yüksekliğidir (piksel).
fn scale(size: f32) -> PxScale {
    let f = font();
    PxScale::from(size * f.height_unscaled() / f.units_per_em().unwrap_or(1000.0))
}

/// Fredoka'da ğ, ş ve İ yok: taban harf ile ayrı işaretten kurulur.
fn parts(c: char) -> (char, Option<char>) {
    match c {
        'ğ' => ('g', Some('˘')),
        'Ğ' => ('G', Some('˘')),
        'ş' => ('s', Some('¸')),
        'Ş' => ('S', Some('¸')),
        'İ' => ('I', Some('.')),
        _ => (c, None),
    }
}

/// Yazı tipinde ya da birleşik harflerde karşılığı olmayan karakterler.
pub fn missing(text: &str) -> Vec<char> {
    let mut out: Vec<char> =
        text.chars().filter(|&c| !c.is_whitespace() && font().glyph_id(parts(c).0).0 == 0).collect();
    out.sort();
    out.dedup();
    out
}

pub fn width(text: &str, size: f32) -> f32 {
    let f = font().as_scaled(scale(size));
    let mut prev = None;
    text.chars().fold(0.0, |x, c| {
        let id = f.glyph_id(parts(c).0);
        let kern = prev.replace(id).map_or(0.0, |p| f.kern(p, id));
        x + kern + f.h_advance(id)
    })
}

/// Tek satır yazının kapsama değerleri; her glif `put(x, y, kapsama)` ile bildirilir.
fn raster(text: &str, size: f32, x0: f32, baseline: f32, mut put: impl FnMut(i32, i32, f32)) {
    let f = font().as_scaled(scale(size));
    let mut x = x0;
    let mut prev = None;
    let glyph =
        |c: char, x: f32, y: f32| font().outline_glyph(f.glyph_id(c).with_scale_and_position(scale(size), point(x, y)));
    let mut draw = |o: ab_glyph::OutlinedGlyph| {
        let b = o.px_bounds();
        o.draw(|gx, gy, c| put(gx as i32 + b.min.x as i32, gy as i32 + b.min.y as i32, c));
    };
    for c in text.chars() {
        let (base, mark) = parts(c);
        let id = f.glyph_id(base);
        x += prev.replace(id).map_or(0.0, |p| f.kern(p, id));
        let body = glyph(base, x, baseline);
        if let (Some(b), Some(m)) = (body.as_ref().map(|o| o.px_bounds()), mark)
            && let Some(at) = glyph(m, x, baseline).map(|o| o.px_bounds())
        {
            let dx = (b.min.x + b.max.x - at.min.x - at.max.x) / 2.0;
            // Üst işaretler harfin tepesinden az yukarıda durur; çengel kendi yerinde kalır.
            let dy = if m == '¸' { 0.0 } else { b.min.y - 0.045 * size - at.max.y };
            glyph(m, x + dx, baseline + dy).into_iter().for_each(&mut draw);
        }
        body.into_iter().for_each(&mut draw);
        x += f.h_advance(id);
    }
}

/// Yazıyı ortalar; sığmıyorsa küçültür.
pub fn centered(im: &mut GrayImage, cx: f32, cy: f32, text: &str, size: f32) {
    let size = (size * im.width() as f32 / width(text, size).max(1.0)).min(size);
    let f = font().as_scaled(scale(size));
    let (w, h) = im.dimensions();
    let baseline = cy + (f.ascent() + f.descent()) / 2.0;
    raster(text, size, cx - width(text, size) / 2.0, baseline, |x, y, c| {
        if x >= 0 && y >= 0 && x < w as i32 && y < h as i32 {
            let p = &mut im.get_pixel_mut(x as u32, y as u32).0[0];
            *p = (*p).max((sat(c as f64) * 255.0) as u8);
        }
    });
}

/// Karelerin üstüne küçük, koyu konturlu etiket.
pub fn label(im: &mut RgbImage, x: f32, y: f32, text: &str, size: f32) {
    let (w, h) = im.dimensions();
    for (dx, dy, color) in [(-1., 0., 0u8), (1., 0., 0), (0., -1., 0), (0., 1., 0), (0., 0., 255)] {
        raster(text, size, x + dx, y + dy, |px, py, c| {
            if px >= 0 && py >= 0 && px < w as i32 && py < h as i32 {
                let p = im.get_pixel_mut(px as u32, py as u32);
                *p = Rgb(p.0.map(|v| (v as f32 + (color as f32 - v as f32) * c.min(1.0)) as u8));
            }
        });
    }
}

/// Her satır/sütunda en yakın dolu piksele kare uzaklık (Felzenszwalb).
fn distance_1d(f: &[f32], out: &mut [f32]) {
    let n = f.len();
    let (mut v, mut z) = (vec![0usize; n], vec![f32::INFINITY; n + 1]);
    z[0] = f32::NEG_INFINITY;
    let mut k = 0;
    for q in 1..n {
        loop {
            let p = v[k];
            let s = ((f[q] + (q * q) as f32) - (f[p] + (p * p) as f32)) / (2 * (q - p)) as f32;
            if s <= z[k] && k > 0 {
                k -= 1;
                continue;
            }
            if s > z[k] {
                k += 1;
            }
            v[k] = q;
            z[k] = if k == 0 { f32::NEG_INFINITY } else { s };
            z[k + 1] = f32::INFINITY;
            break;
        }
    }
    k = 0;
    for (q, o) in out.iter_mut().enumerate() {
        while z[k + 1] < q as f32 {
            k += 1;
        }
        let d = q as f32 - v[k] as f32;
        *o = d * d + f[v[k]];
    }
}

const SIZE: f32 = 240.0;
const STROKE: f32 = 32.0;

/// Beyaz yazı, yuvarlak koyu kontur; önceden çarpılmış alfa.
fn tile(text: &str) -> Arc<RgbaImage> {
    static CACHE: OnceLock<Mutex<HashMap<String, Arc<RgbaImage>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(t) = cache.lock().unwrap().get(text) {
        return t.clone();
    }
    let pad = STROKE + 4.0;
    let (w, h) = ((width(text, SIZE) + pad * 2.0 + 16.0) as usize, (SIZE * 1.5 + pad * 2.0) as usize);
    let mut fill = vec![0f32; w * h];
    raster(text, SIZE, pad + 8.0, pad + SIZE, |x, y, c| {
        if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h {
            let p = &mut fill[y as usize * w + x as usize];
            *p = p.max(c.min(1.0));
        }
    });
    let mut d: Vec<f32> = fill.iter().map(|&c| if c >= 0.5 { 0.0 } else { 1e9 }).collect();
    let mut col = vec![0.0; h];
    let mut res = vec![0.0; h];
    for x in 0..w {
        for y in 0..h {
            col[y] = d[y * w + x];
        }
        distance_1d(&col, &mut res);
        for y in 0..h {
            d[y * w + x] = res[y];
        }
    }
    let mut res = vec![0.0; w];
    for row in d.chunks_mut(w) {
        distance_1d(row, &mut res);
        row.copy_from_slice(&res);
    }
    let mut im = RgbaImage::new(w as u32, h as u32);
    let (mut x0, mut x1, mut y0, mut y1) = (w, 0, h, 0);
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let a = (STROKE + 0.5 - d[i].sqrt()).clamp(0.0, 1.0);
            if a > 0.0 {
                (x0, x1, y0, y1) = (x0.min(x), x1.max(x + 1), y0.min(y), y1.max(y + 1));
            }
            let mix = |ink: f32| ((ink + (255.0 - ink) * fill[i]) * a) as u8;
            im.put_pixel(x as u32, y as u32, Rgba([mix(19.0), mix(13.0), mix(28.0), (a * 255.0) as u8]));
        }
    }
    let im = if x0 < x1 {
        imageops::crop_imm(&im, x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32).to_image()
    } else {
        RgbaImage::new(1, 1)
    };
    let im = Arc::new(im);
    cache.lock().unwrap().insert(text.into(), im.clone());
    im
}

/// Tek başına havada kalmasın diye bir sonraki sözcükle gösterilen kısa sözcükler.
const SHORT: &[&str] = &[
    "bir", "bu", "şu", "o", "ve", "ne", "en", "çok", "hiç", "her", "iki", "üç", "ya", "the", "a", "an", "on", "in",
    "one", "to", "of", "his", "your", "he", "it", "are", "you", "and", "so", "is",
];

/// `t` anında ekranda duracak yazı ve başlangıcı.
pub fn caption_at(t: f64, words: &[Word]) -> Option<(String, f64)> {
    let i = words.iter().rposition(|w| w.s <= t + 0.016)?;
    let now = &words[i];
    if t > now.e + 0.3 {
        return None;
    }
    let mut text = now.w.trim_matches(['"', ' ']).to_string();
    if let Some(prev) = i.checked_sub(1).map(|i| &words[i])
        && SHORT.contains(&prev.w.to_lowercase().as_str())
        && now.s - prev.s < 0.3
        && text.chars().count() + prev.w.chars().count() <= 10
    {
        text = format!("{} {text}", prev.w);
    }
    (!text.is_empty()).then_some((text, now.s))
}

/// Sözcüğü zıplayarak giren altyazı olarak basar.
pub fn caption(frame: &mut RgbImage, t: f64, words: &[Word]) {
    let Some((text, start)) = caption_at(t, words) else { return };
    let im = tile(&text);
    let (fw, fh) = (frame.width() as f64, frame.height() as f64);
    let dt = t - start;
    let pop = 0.94 + 0.14 * ease(0.0, 0.044, dt) - 0.08 * ease(0.044, 0.109, dt);
    let k = (fw * 0.00054).min(fw * 0.86 / im.width() as f64) * pop;
    let size = |a: u32| ((a as f64 * k).round() as u32).max(1);
    let small = imageops::resize(&*im, size(im.width()), size(im.height()), imageops::FilterType::Triangle);
    let x0 = (frame.width() - small.width().min(frame.width())) / 2;
    let y0 = (0.685 * fh) as u32 - small.height() / 2;
    for (x, y, p) in small.enumerate_pixels() {
        if let Some(q) = frame.get_pixel_mut_checked(x0 + x, y0 + y) {
            let keep = 255 - p.0[3] as u32;
            for c in 0..3 {
                q.0[c] = (p.0[c] as u32 + (q.0[c] as u32 * keep + 127) / 255).min(255) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turkish_letters_are_covered() {
        assert_eq!(
            missing("abcçdefgğhıijklmnoöprsştuüvyzâîû ABCÇDEFGĞHIİJKLMNOÖPRSŞTUÜVYZ 0123456789 .,!?;:'\"()-"),
            vec![]
        );
        assert_eq!(missing("Ж"), vec!['Ж']);
        let ink = |t: &str| tile(t).pixels().filter(|p| p.0[0] > 200).count();
        assert!(ink("ğ") > ink("g") && ink("ş") > ink("s") && ink("İ") > ink("I"));
    }

    #[test]
    fn captions_follow_words() {
        let w = |w: &str, s, e| Word { w: w.into(), s, e };
        let words = [w("Bir", 0.0, 0.2), w("kar", 0.2, 0.5), w("düştü.", 0.6, 1.0)];
        assert_eq!(caption_at(0.1, &words).unwrap().0, "Bir");
        assert_eq!(caption_at(0.3, &words).unwrap().0, "Bir kar");
        assert_eq!(caption_at(1.2, &words).unwrap().0, "düştü.");
        assert_eq!(caption_at(1.4, &words), None);
    }
}
