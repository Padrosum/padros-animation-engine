use anyhow::{Context, Result, bail, ensure};
use clap::{Parser, Subcommand};
use image::imageops;
use pae::render::{Quality, Renderer};
use pae::text::{self, Word};
use pae::{checks, export, review, scene, script, voice};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Padros Animation Engine: hikâyeden 9:16 çizgi film.
#[derive(Parser)]
#[command(name = "pae", version)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Ekran kartını, ffmpeg'i ve ses anahtarını denetler
    Doctor,
    /// Örnekten yeni hikâye klasörü açar
    New {
        dir: PathBuf,
        #[arg(long, default_value = "ilk-kar", value_parser = ["ilk-kar", "kadro"])]
        from: String,
    },
    /// Seçilen saniyelerden kareler çıkarır
    Still {
        dir: PathBuf,
        #[arg(long, required = true, num_args = 1.., value_delimiter = ',')]
        at: Vec<f64>,
    },
    /// Videoyu üretir
    Render {
        dir: PathBuf,
        #[arg(long, value_enum, default_value = "draft")]
        quality: Quality,
        /// Yalnız bu plan
        #[arg(long)]
        shot: Option<String>,
    },
    /// Saniyede bir kareyle kontakt sayfası hazırlar
    Sheet { video: PathBuf },
    /// Kafa, kenar ışığı, ayak ve kamerayı ölçer; kalan varsa 1 ile çıkar
    Check {
        dir: PathBuf,
        #[arg(long)]
        video: Option<PathBuf>,
    },
    /// Metinden ses ve sözcük zamanı üretir
    Voice {
        dir: PathBuf,
        #[arg(long)]
        text: Option<PathBuf>,
        /// Hazır kaydı ElevenLabs'e gönderip sözcük zamanlarını alır
        #[arg(long, conflicts_with = "local")]
        audio: Option<PathBuf>,
        /// OpenAI uyumlu yerel TTS adresi, ör. http://127.0.0.1:8766
        #[arg(long)]
        local: Option<String>,
        #[arg(long)]
        voice: Option<String>,
        #[arg(long, default_value = "eleven_multilingual_v2")]
        model: String,
        #[arg(long, default_value_t = 1.0)]
        speed: f64,
    },
    /// Hazır kaydı metinle çevrimdışı hizalar
    Align {
        dir: PathBuf,
        #[arg(long)]
        audio: PathBuf,
        #[arg(long)]
        text: PathBuf,
    },
    /// ElevenLabs seslerini listeler
    Voices,
}

fn doctor() -> Result<bool> {
    let line = |name: &str, state: &str, detail: String| println!("{name:<20} {state:<6} {detail}");
    let mut ok = true;
    match pae::render::adapter() {
        Ok(name) => line("Ekran kartı", "TAMAM", name),
        Err(e) => {
            ok = false;
            line("Ekran kartı", "HATA", format!("{e:#}"));
        }
    }
    for tool in ["ffmpeg", "ffprobe"] {
        match std::process::Command::new(tool).arg("-version").output() {
            Ok(o) if o.status.success() => {
                let text = String::from_utf8_lossy(&o.stdout);
                line(tool, "TAMAM", text.lines().next().unwrap_or_default().chars().take(60).collect());
            }
            _ => {
                ok = false;
                line(tool, "HATA", "bulunamadı; paket yöneticisinden ffmpeg kur".into());
            }
        }
    }
    let key = voice::key().is_some();
    let detail = if key { "var" } else { "yok (isteğe bağlı; --local ya da align kullanılabilir)" };
    line("ElevenLabs anahtarı", if key { "TAMAM" } else { "UYARI" }, detail.into());
    Ok(ok)
}

const TEMPLATES: &[(&str, &[(&str, &[u8])])] = &[
    (
        "ilk-kar",
        &[
            ("scene.rhai", include_bytes!("../examples/ilk-kar/scene.rhai")),
            ("script.txt", include_bytes!("../examples/ilk-kar/script.txt")),
            ("voice.mp3", include_bytes!("../examples/ilk-kar/voice.mp3")),
            ("words.json", include_bytes!("../examples/ilk-kar/words.json")),
        ],
    ),
    ("kadro", &[("scene.rhai", include_bytes!("../examples/kadro/scene.rhai"))]),
];

fn new(dir: &Path, from: &str) -> Result<()> {
    ensure!(!dir.join("scene.rhai").exists(), "{} içinde zaten scene.rhai var", dir.display());
    std::fs::create_dir_all(dir)?;
    // Kullanıcının sesi varsa örneğinki ona karışmasın.
    let own = ["voice.mp3", "words.json", "script.txt"].iter().any(|f| dir.join(f).exists());
    let files = TEMPLATES.iter().find(|t| t.0 == from).context("örnek yok")?.1;
    for (name, data) in files {
        if *name == "scene.rhai" || !own {
            std::fs::write(dir.join(name), data)?;
        }
    }
    println!("{}", dir.display());
    Ok(())
}

struct Story {
    variants: Vec<(String, scene::Scene)>,
    words: Vec<Word>,
    voice: Option<PathBuf>,
    out: PathBuf,
}

fn open(dir: &Path) -> Result<Story> {
    let variants = script::load(&dir.join("scene.rhai"))?;
    let words = dir.join("words.json");
    let words = if words.exists() { voice::load(&words)? } else { vec![] };
    let gaps = text::missing(&words.iter().map(|w| w.w.as_str()).collect::<String>());
    if !gaps.is_empty() {
        eprintln!("uyarı: yazı tipinde olmayan harfler: {}", gaps.iter().collect::<String>());
    }
    let voice = Some(dir.join("voice.mp3")).filter(|p| p.exists());
    Ok(Story { variants, words, voice, out: dir.join("out") })
}

fn still(dir: &Path, at: &[f64]) -> Result<()> {
    let story = open(dir)?;
    let many = story.variants.len();
    let mut rows = vec![];
    for (name, scene) in story.variants {
        let dest = story.out.join(&name);
        std::fs::create_dir_all(&dest)?;
        let mut r = Renderer::new(scene, Quality::Draft, &story.words)?;
        let mut row = vec![];
        for &t in at {
            ensure!((0.0..=r.scene.length).contains(&t), "{t}. saniye 0-{} dışında", r.scene.length);
            let f = pae::math::frame_at(t, scene::FPS).min(r.scene.frames().end - 1);
            let im = r.draw(f, true)?;
            review::save(&dest.join(format!("frame-{f:05}.png")), &im)?;
            let small = imageops::resize(&im, 360, 640, imageops::FilterType::Triangle);
            row.push((format!("{name} {t}s").trim().to_string(), small));
        }
        rows.push(row);
    }
    // Sürümler yan yana, zamanlar alt alta.
    let items: Vec<_> = (0..at.len()).flat_map(|i| rows.iter().map(move |r| r[i].clone())).collect();
    review::grid(&items, &story.out.join("grid.jpg"), if many > 1 { many } else { 5 })
}

fn run(cmd: Cmd) -> Result<bool> {
    match cmd {
        Cmd::Doctor => return doctor(),
        Cmd::New { dir, from } => new(&dir, &from)?,
        Cmd::Still { dir, at } => still(&dir, &at)?,
        Cmd::Render { dir, quality, shot } => {
            let story = open(&dir)?;
            for (name, scene) in story.variants {
                let frames = match &shot {
                    Some(s) => scene.shot_frames(s)?,
                    None => scene.frames(),
                };
                let mut r = Renderer::new(scene, quality, &story.words)?;
                println!("{}", r.adapter());
                let dest = story.out.join(&name).join(format!("{}.mp4", quality.name()));
                export::render(&mut r, story.voice.as_deref(), frames, &dest)?;
            }
        }
        Cmd::Sheet { video } => {
            review::sheet(&video)?;
        }
        Cmd::Check { dir, video } => {
            let story = open(&dir)?;
            let many = story.variants.len() > 1;
            let mut results = vec![];
            for (name, scene) in story.variants {
                let video = match &video {
                    // Bir sürümün yolu verilir, ötekiler kardeş klasörden bulunur.
                    Some(v) if many => {
                        let root = v.parent().and_then(Path::parent).context("video yolu eksik")?;
                        Some(root.join(&name).join(v.file_name().context("video yolu eksik")?))
                    }
                    other => other.clone(),
                };
                if many {
                    println!("— {name}");
                }
                let mut r = Renderer::new(scene, Quality::Draft, &story.words)?;
                let report = checks::check(&mut r, &story.out.join(&name), video.as_deref())?;
                results.push((name, report));
            }
            return checks::summarize(&results, &story.out);
        }
        Cmd::Voice { dir, text, audio, local, voice: id, model, speed } => {
            let text = text
                .map(|t| std::fs::read_to_string(&t).with_context(|| t.display().to_string()))
                .transpose()?
                .map(|t| t.trim_start_matches('\u{feff}').to_string());
            match (audio, text, local) {
                (Some(a), t, _) => voice::transcribe(&dir, &a, t.as_deref())?,
                (None, Some(t), Some(url)) => voice::local(&dir, &t, &url, id.as_deref().unwrap_or("ema"))?,
                (None, Some(t), None) => {
                    voice::synthesize(&dir, &t, id.as_deref().unwrap_or("TX3LPaxmHKxFdv7VOQHJ"), &model, speed)?
                }
                _ => bail!("--text ya da --audio gerekli"),
            }
        }
        Cmd::Align { dir, audio: source, text } => {
            let t = std::fs::read_to_string(&text).with_context(|| text.display().to_string())?;
            voice::align_into(&dir, &source, &t)?;
        }
        Cmd::Voices => voice::voices()?.iter().for_each(|(id, name)| println!("{id}  {name}")),
    }
    Ok(true)
}

fn main() -> ExitCode {
    match run(Cli::parse().cmd) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("pae: {e:#}");
            ExitCode::FAILURE
        }
    }
}
