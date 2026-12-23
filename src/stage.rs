//! Tek bir anın içeriği: geometri, parçacıklar, ayak temasları ve gölgelendirici değerleri.

use crate::air::Air;
use crate::character::{Expression, Spec};
use crate::math::*;
use crate::mesh::Mesh;
use anyhow::{Result, ensure};

/// Yere basan ayak: aynı `plant` sürdükçe yerinden oynamamalı.
#[derive(Clone, Debug)]
pub struct Contact {
    pub actor: String,
    pub side: i32,
    pub plant: i64,
    pub heel: V3,
    pub toe: V3,
}

/// Sahnenin gölgelendiriciye geçirdiği değerler.
#[derive(Clone, Copy, Debug)]
pub struct Uniforms {
    pub clock: f64,
    pub normal_blend: f64,
    pub glint: f64,
    pub flash: f64,
    pub burst: V3,
    /// Sahneye özel WGSL için serbest alan (`g.user`).
    pub user: [f64; 8],
}

/// Karede en çok bu kadar farklı karakter malzemesi olabilir.
pub const MAX_MATERIALS: usize = 18;
/// Temas gölgesi alan ayak sayısı üst sınırı.
pub const MAX_SOLES: usize = 20;

#[derive(Clone, Debug)]
pub struct Stage {
    pub mesh: Mesh,
    pub air: Air,
    pub soles: Vec<(V3, V3)>,
    pub contacts: Vec<Contact>,
    pub materials: Vec<(Spec, Expression)>,
    pub uniforms: Uniforms,
    pub eye: V3,
    pub shot: String,
}

impl Stage {
    pub fn new(t: f64, eye: V3, shot: &str) -> Self {
        Self {
            mesh: Mesh::default(),
            air: Air::default(),
            soles: vec![],
            contacts: vec![],
            materials: vec![],
            uniforms: Uniforms {
                clock: t,
                normal_blend: 0.61,
                glint: -10.0,
                flash: 0.0,
                burst: V3::ZERO,
                user: [0.0; 8],
            },
            eye,
            shot: shot.into(),
        }
    }
    /// Karakter + ifade çiftinin palet yuvası.
    pub fn material(&mut self, spec: &Spec, expression: Option<Expression>) -> f64 {
        let e = expression.unwrap_or(spec.expression);
        let at = self.materials.iter().position(|m| m.1 == e && m.0 == *spec).unwrap_or_else(|| {
            self.materials.push((spec.clone(), e));
            self.materials.len() - 1
        });
        at as f64
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(self.materials.len() <= MAX_MATERIALS, "bir karede en çok {MAX_MATERIALS} farklı malzeme olabilir");
        ensure!(
            self.mesh.v.iter().all(|v| v.iter().all(|x| x.is_finite())),
            "geometride sonsuz ya da tanımsız sayı var"
        );
        Ok(())
    }
}
