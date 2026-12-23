//! Konuşma ve sözcük zamanları: ElevenLabs, yerel TTS ya da çevrimdışı hizalama.

use crate::audio::{self, RATE};
use crate::text::Word;
use anyhow::{Context, Result, bail, ensure};
use base64::Engine;
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;

const API: &str = "https://api.elevenlabs.io/v1/";

/// Anahtar ortamdan ya da çalışma klasöründeki `.env` dosyasından okunur; hiçbir zaman yazdırılmaz.
pub fn key() -> Option<String> {
    let clean = |s: &str| Some(s.trim().trim_matches(['"', '\'']).to_string()).filter(|s| !s.is_empty());
    if let Some(k) = std::env::var("ELEVENLABS_API_KEY").ok().as_deref().and_then(clean) {
        return Some(k);
    }
    let env = std::fs::read_to_string(".env").ok()?;
    env.lines().find_map(|l| clean(l.trim().strip_prefix("ELEVENLABS_API_KEY")?.trim_start().strip_prefix('=')?))
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(180))).build().into()
}

fn api(path: &str, body: Option<(&str, Vec<u8>)>) -> Result<Value> {
    let key = key().context("ELEVENLABS_API_KEY ortamda ya da ./.env içinde yok")?;
    let url = format!("{API}{path}");
    let mut res = match body {
        None => agent().get(&url).header("xi-api-key", &key).call(),
        Some((kind, data)) => {
            agent().post(&url).header("xi-api-key", &key).header("Content-Type", kind).send(&data[..])
        }
    }
    .context("ElevenLabs isteği başarısız")?;
    // Uzun kayıtların base64 sesi varsayılan 10 MB sınırını aşabilir.
    Ok(serde_json::from_reader(res.body_mut().with_config().limit(256 << 20).reader())?)
}

pub fn voices() -> Result<Vec<(String, String)>> {
    let data = api("voices", None)?;
    let text = |v: &Value, k: &str| v[k].as_str().unwrap_or_default().to_string();
    Ok(data["voices"].as_array().into_iter().flatten().map(|v| (text(v, "voice_id"), text(v, "name"))).collect())
}

pub fn validate(words: &[Word]) -> Result<()> {
    let mut last = 0.0;
    for w in words {
        ensure!(
            !w.w.trim().is_empty() && w.s >= last && w.e >= w.s && w.e.is_finite(),
            "\"{}\" sözcüğünün zamanı hatalı ({last:.3}. saniyeden sonra)",
            w.w
        );
        last = w.e;
    }
    Ok(())
}

pub fn load(path: &Path) -> Result<Vec<Word>> {
    let text = std::fs::read_to_string(path).with_context(|| path.display().to_string())?;
    let words: Vec<Word> =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).with_context(|| path.display().to_string())?;
    validate(&words)?;
    Ok(words)
}

/// Harf zamanlarını sözcüklere toplar.
pub fn group(chars: &[String], start: &[f64], end: &[f64]) -> Result<Vec<Word>> {
    ensure!(chars.len() == start.len() && chars.len() == end.len(), "harf ve zaman sayıları tutmuyor");
    let mut words: Vec<Word> = vec![];
    let mut open = false;
    for ((c, &s), &e) in chars.iter().zip(start).zip(end) {
        if c.trim().is_empty() {
            open = false;
            continue;
        }
        if !open {
            words.push(Word { w: String::new(), s, e });
            open = true;
        }
        let w = words.last_mut().unwrap();
        w.w.push_str(c);
        w.e = e;
    }
    ensure!(!words.is_empty(), "sözcük zamanı bulunamadı");
    validate(&words)?;
    Ok(words)
}

pub fn synthesize(folder: &Path, text: &str, voice: &str, model: &str, speed: f64) -> Result<()> {
    ensure!(!text.trim().is_empty() && (0.7..=1.2).contains(&speed), "metin dolu, hız 0.7-1.2 arasında olmalı");
    ensure!(voice.chars().all(|c| c.is_ascii_alphanumeric()), "geçersiz ses kimliği");
    let body = json!({ "text": text, "model_id": model, "voice_settings": { "speed": speed } });
    let data = api(
        &format!("text-to-speech/{voice}/with-timestamps"),
        Some(("application/json", serde_json::to_vec(&body)?)),
    )?;
    let a = [&data["alignment"], &data["normalized_alignment"]]
        .into_iter()
        .find(|a| a.is_object())
        .context("yanıtta harf zamanı yok")?;
    let words = group(
        &serde_json::from_value::<Vec<String>>(a["characters"].clone())?,
        &serde_json::from_value::<Vec<f64>>(a["character_start_times_seconds"].clone())?,
        &serde_json::from_value::<Vec<f64>>(a["character_end_times_seconds"].clone())?,
    )?;
    let audio = data["audio_base64"].as_str().context("yanıtta ses yok")?;
    store(folder, &base64::engine::general_purpose::STANDARD.decode(audio)?, &words)
}

/// OpenAI uyumlu yerel TTS (`/v1/audio/speech`); zamanlar çevrimdışı hizalanır.
pub fn local(folder: &Path, text: &str, url: &str, voice: &str) -> Result<()> {
    ensure!(!text.trim().is_empty(), "metin boş");
    let mut res = agent()
        .post(format!("{}/v1/audio/speech", url.trim_end_matches('/')))
        .send_json(json!({ "input": text, "voice": voice, "response_format": "mp3" }))
        .with_context(|| format!("{url} yanıt vermedi"))?;
    let audio = res.body_mut().with_config().limit(256 << 20).read_to_vec()?;
    std::fs::create_dir_all(folder)?;
    let tmp = folder.join("voice.partial.mp3");
    std::fs::write(&tmp, &audio)?;
    let words = align(&tmp, text);
    std::fs::remove_file(&tmp)?;
    store(folder, &audio, &words?)
}

fn as_mp3(source: &Path) -> Result<Vec<u8>> {
    if source.extension().is_some_and(|e| e.eq_ignore_ascii_case("mp3")) {
        return std::fs::read(source).with_context(|| source.display().to_string());
    }
    let mut c = audio::ffmpeg();
    c.args(["-v", "error", "-i"]).arg(source).args(["-vn", "-b:a", "192k", "-f", "mp3", "-"]);
    Ok(audio::run(c)?.stdout)
}

/// Hazır kaydı ElevenLabs ile yazıya döker. `text` verilirse yazımlar ondan alınır.
pub fn transcribe(folder: &Path, source: &Path, text: Option<&str>) -> Result<()> {
    let audio = as_mp3(source)?;
    let boundary = "pae-7d1f0c52b94e4a86";
    let mut body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"model_id\"\r\n\r\nscribe_v2\r\n\
         --{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"voice.mp3\"\r\n\
         Content-Type: audio/mpeg\r\n\r\n"
    )
    .into_bytes();
    body.extend(&audio);
    body.extend(format!("\r\n--{boundary}--\r\n").bytes());
    let data = api("speech-to-text", Some((&format!("multipart/form-data; boundary={boundary}"), body)))?;
    let mut words = vec![];
    for w in data["words"].as_array().into_iter().flatten().filter(|w| w["type"] == "word") {
        let time = |k: &str| w[k].as_f64().context("sözcük zamanı eksik");
        words.push(Word { w: w["text"].as_str().unwrap_or_default().into(), s: time("start")?, e: time("end")? });
    }
    ensure!(!words.is_empty(), "kayıtta sözcük bulunamadı");
    if let Some(text) = text {
        let tokens: Vec<&str> = text.split_whitespace().collect();
        ensure!(tokens.len() == words.len(), "metinde {}, kayıtta {} sözcük var", tokens.len(), words.len());
        words.iter_mut().zip(tokens).for_each(|(w, t)| w.w = t.into());
    }
    validate(&words)?;
    store(folder, &audio, &words)
}

/// Kaydı ve metni internete çıkmadan hizalar.
pub fn align_into(folder: &Path, source: &Path, text: &str) -> Result<()> {
    let words = align(source, text)?;
    store(folder, &as_mp3(source)?, &words)
}

fn store(folder: &Path, audio: &[u8], words: &[Word]) -> Result<()> {
    ensure!(!audio.is_empty(), "ses boş");
    std::fs::create_dir_all(folder)?;
    let files = [("voice.mp3", audio.to_vec()), ("words.json", serde_json::to_vec_pretty(words)?)];
    for (name, data) in &files {
        std::fs::write(folder.join(format!("{name}.partial")), data)?;
    }
    for (name, _) in &files {
        std::fs::rename(folder.join(format!("{name}.partial")), folder.join(name))?;
    }
    println!("{} sözcük, son sözcük {:.3}. saniyede bitiyor", words.len(), words.last().map_or(0.0, |w| w.e));
    Ok(())
}

/// Metni sesin enerjisine oturtur: noktalama gerçek duraklara bağlanır, arası hece yüküne göre
/// bölünür. Tahmindir; sözcük başına tipik sapma yaklaşık onda bir saniyedir.
pub fn align(source: &Path, text: &str) -> Result<Vec<Word>> {
    fit(&audio::decode_mono(source, 0.0, None)?, text)
}

const HOP: usize = RATE / 100;

pub fn fit(pcm: &[f32], text: &str) -> Result<Vec<Word>> {
    let tokens: Vec<&str> = text.split_whitespace().filter(|t| t.chars().any(char::is_alphanumeric)).collect();
    ensure!(!tokens.is_empty(), "metin boş");
    let db: Vec<f64> = pcm
        .chunks(HOP)
        .map(|c| 10.0 * (c.iter().map(|&x| (x as f64).powi(2)).sum::<f64>() / c.len() as f64 + 1e-12).log10())
        .collect();
    let mut sorted = db.clone();
    sorted.sort_by(f64::total_cmp);
    let loud = sorted.get(sorted.len() * 9 / 10).copied().unwrap_or(-120.0);
    ensure!(loud > -60.0, "kayıtta konuşma duyulmuyor");
    let voiced: Vec<bool> = db.iter().map(|&d| d > loud - 25.0).collect();
    // Konuşma parçaları: 90 ms'den kısa sessizlikler sözcük içi sayılır.
    let mut runs: Vec<(usize, usize)> = vec![];
    for i in (0..voiced.len()).filter(|&i| voiced[i]) {
        match runs.last_mut() {
            Some(r) if i - r.1 < 9 => r.1 = i + 1,
            _ => runs.push((i, i + 1)),
        }
    }
    runs.retain(|r| r.1 - r.0 >= 3);
    if runs.is_empty() {
        bail!("kayıtta konuşma duyulmuyor");
    }
    // Yük: ünlü sayısı ağırlıklı, uzun sözcük biraz daha uzun.
    let weight = |w: &str| {
        let vowels = w.to_lowercase().chars().filter(|c| "aeıioöuüâîûy".contains(*c)).count().max(1);
        vowels as f64 + 0.22 * w.chars().filter(|c| c.is_alphanumeric()).count() as f64
    };
    let mut cum = vec![0.0];
    for t in &tokens {
        cum.push(cum.last().unwrap() + weight(t));
    }
    let speech: f64 = runs.iter().map(|r| (r.1 - r.0) as f64).sum();
    let scale = speech / cum.last().unwrap();
    // Noktalama sınırlarını duraklarla sıralı eşle (dinamik programlama).
    let marks: Vec<usize> =
        (1..tokens.len()).filter(|&i| tokens[i - 1].ends_with([',', '.', '!', '?', ';', ':', '…', '—'])).collect();
    let mut at = 0.0;
    let gaps: Vec<f64> = runs[..runs.len() - 1]
        .iter()
        .map(|r| {
            at += (r.1 - r.0) as f64;
            at
        })
        .collect();
    const SKIP: f64 = 80.0;
    let (m, n) = (marks.len(), gaps.len());
    let mut cost = vec![vec![0.0; n + 1]; m + 1];
    for i in 1..=m {
        cost[i][0] = i as f64 * SKIP;
        for j in 1..=n {
            // Uzun duraklar noktalamaya daha yakışır.
            let pause = (runs[j].0 - runs[j - 1].1).min(40) as f64;
            let hit = cost[i - 1][j - 1] + (cum[marks[i - 1]] * scale - gaps[j - 1]).abs() + 40.0 - pause;
            cost[i][j] = hit.min(cost[i - 1][j] + SKIP).min(cost[i][j - 1]);
        }
    }
    let mut anchors = vec![(tokens.len(), speech)];
    let (mut i, mut j) = (m, n);
    while i > 0 && j > 0 {
        if cost[i][j] == cost[i][j - 1] {
            j -= 1;
        } else if cost[i][j] == cost[i - 1][j] + SKIP {
            i -= 1;
        } else {
            anchors.push((marks[i - 1], gaps[j - 1]));
            i -= 1;
            j -= 1;
        }
    }
    anchors.push((0, 0.0));
    anchors.reverse();
    // Konuşma süresindeki konumu kayıttaki saniyeye çevir. Sınırda sözcük başı sonraki parçaya düşer.
    let real = |mut x: f64, start: bool| {
        for r in &runs {
            let len = (r.1 - r.0) as f64;
            if x < len - 1e-6 || (!start && x <= len + 1e-6) {
                return (r.0 as f64 + x.max(0.0)) / 100.0;
            }
            x -= len;
        }
        runs.last().unwrap().1 as f64 / 100.0
    };
    let mut words = Vec::with_capacity(tokens.len());
    for pair in anchors.windows(2) {
        let ((a, x), (b, y)) = (pair[0], pair[1]);
        let k = (y - x) / (cum[b] - cum[a]);
        for w in a..b {
            let (s, e) = (x + (cum[w] - cum[a]) * k, x + (cum[w + 1] - cum[a]) * k);
            let round = |t: f64| (t * 1000.0).round() / 1000.0;
            let s = round(real(s, true));
            words.push(Word { w: tokens[w].into(), s, e: round(real(e, false)).max(s) });
        }
    }
    validate(&words)?;
    Ok(words)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_become_words() {
        let c: Vec<String> = "Hi!  A".chars().map(String::from).collect();
        let s = [0.0, 0.1, 0.2, 0.3, 0.4, 0.5];
        let e = [0.1, 0.2, 0.3, 0.4, 0.5, 0.6];
        let w = group(&c, &s, &e).unwrap();
        assert_eq!(w, [Word { w: "Hi!".into(), s: 0.0, e: 0.3 }, Word { w: "A".into(), s: 0.5, e: 0.6 }]);
        assert!(group(&c[1..], &s, &e).is_err());
    }

    #[test]
    fn overlapping_words_are_rejected() {
        let w = |s, e| Word { w: "a".into(), s, e };
        assert!(validate(&[w(0.0, 0.5), w(0.4, 0.9)]).is_err());
    }

    /// İki cümle arasındaki gerçek durak, noktadan sonraki sözcüğün başına oturmalı.
    #[test]
    fn punctuation_lands_on_pauses() {
        let mut pcm = vec![0f32; RATE * 3];
        for (a, b) in [(0.2, 1.0), (1.5, 2.8)] {
            for i in (a * RATE as f64) as usize..(b * RATE as f64) as usize {
                pcm[i] = 0.3 * (i as f32 * 0.03).sin();
            }
        }
        let w = fit(&pcm, "Kar yağdı. Bekçi hemen uyandı.").unwrap();
        assert!((w[0].s - 0.2).abs() < 0.03 && (w[1].e - 1.0).abs() < 0.03, "{w:?}");
        assert!((w[2].s - 1.5).abs() < 0.03 && (w[4].e - 2.8).abs() < 0.03, "{w:?}");
        assert!(fit(&vec![0.0; RATE], "ses yok").is_err());
    }
}
