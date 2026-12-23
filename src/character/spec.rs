//! Karakter tanımı ve hazır oyuncular.

use anyhow::{Result, ensure};

macro_rules! names {
    ($(#[$doc:meta])* $ty:ident { $($var:ident = $name:literal),* $(,)? }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[repr(u8)]
        pub enum $ty { $($var),* }
        impl $ty {
            pub const NAMES: &'static [&'static str] = &[$($name),*];
            pub fn parse(s: &str) -> Option<Self> { match s { $($name => Some(Self::$var),)* _ => None } }
            pub fn name(self) -> &'static str { Self::NAMES[self as usize] }
        }
    };
}

names!(
    /// Saç, şapka ve giysi kalıbı. Sıra gölgelendiricideki numaradır.
    Style {
        Skier = "skier", Guest = "guest", Fur = "fur", Gunner = "gunner", Mayor = "mayor",
        Owner = "owner", Waiter = "waiter", Baker = "baker", Driver = "driver", Flat = "flat",
        Bowler = "bowler", Brim = "brim", Scarf = "scarf", Curl = "curl", Knit = "knit",
        Swept = "swept", Plain = "plain",
    }
);
names!(
    Expression {
        Neutral = "neutral", Smile = "smile", Surprised = "surprised", Squint = "squint",
        Determined = "determined", Blink = "blink", Sad = "sad",
    }
);

/// `#rrggbb` rengi, 0..1 sRGB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color(pub [f32; 3]);

impl Color {
    pub const fn hex(x: u32) -> Self {
        Self([(x >> 16 & 255) as f32 / 255.0, (x >> 8 & 255) as f32 / 255.0, (x & 255) as f32 / 255.0])
    }
    pub fn parse(s: &str) -> Option<Self> {
        let h = s.strip_prefix('#')?;
        (h.len() == 6 && h.is_ascii()).then(|| u32::from_str_radix(h, 16).ok().map(Self::hex))?
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    pub name: String,
    pub style: Style,
    pub skin: Color,
    pub body: Color,
    pub clothes: Color,
    pub hair: Color,
    pub hat: Color,
    pub cheek: Color,
    pub eyes: Color,
    pub mouth: Color,
    /// Kafanın genişlik/yükseklik oranı ve ölçümde kabul edilen aralık.
    pub ratio: f64,
    pub band: (f64, f64),
    pub expression: Expression,
}

impl Spec {
    pub fn new(name: &str, style: Style) -> Self {
        Self {
            name: name.into(),
            style,
            skin: Color::hex(0xfff5f0),
            body: Color::hex(0x287d99),
            clothes: Color::hex(0xfff0ca),
            hair: Color::hex(0x301c30),
            hat: Color::hex(0x246776),
            cheek: Color::hex(0xff8d8b),
            eyes: Color::hex(0x251533),
            mouth: Color::hex(0x271425),
            ratio: 1.05,
            band: (1.01, 1.09),
            expression: Expression::Smile,
        }
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(!self.name.trim().is_empty(), "karakterin adı boş olamaz");
        ensure!(
            self.ratio > 0.0 && 0.0 < self.band.0 && self.band.0 < self.band.1,
            "{}: kafa oranı pozitif, ölçüm aralığı küçükten büyüğe olmalı",
            self.name
        );
        Ok(())
    }
    /// Hazır oyuncu: `dew`, `pip`, `ren` ya da bir stil adı.
    pub fn preset(name: &str) -> Option<Self> {
        let hex = Color::hex;
        Some(match name {
            "dew" => Self {
                skin: hex(0xfffaff),
                body: hex(0x207a98),
                clothes: hex(0xff993f),
                ratio: 1.08,
                band: (1.04, 1.12),
                ..Self::new("Dew", Style::Curl)
            },
            "pip" => Self {
                skin: hex(0xffdbad),
                body: hex(0xb94634),
                clothes: hex(0xfff2cf),
                hat: hex(0x34898b),
                ratio: 1.07,
                band: (1.03, 1.11),
                ..Self::new("Pip", Style::Knit)
            },
            "ren" => Self {
                skin: hex(0xffd1a4),
                body: hex(0x344d79),
                clothes: hex(0xffbd4f),
                hair: hex(0x301b2a),
                ratio: 1.06,
                band: (1.02, 1.10),
                ..Self::new("Ren", Style::Swept)
            },
            _ => Self { expression: Expression::Neutral, ..Self::new(name, Style::parse(name)?) },
        })
    }
}
