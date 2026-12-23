//! Yeniden yazılan geometri, orijinal Python motorunun sayılarıyla karşılaştırılır.
//! Referans `tests/reference.py` ile üretildi.

use pae::air::{self, Air};
use pae::camera::{Key, Shot, ShotDesc};
use pae::character::{Expression, Pose, Spec, pose};
use pae::math::*;
use pae::motion::{Walk, walk};
use pae::rng::Rng;
use pae::set::{self, House};
use pae::stage::Stage;
use serde_json::Value;

fn reference() -> Value {
    serde_json::from_str(include_str!("reference.json")).unwrap()
}
fn floats(v: &Value) -> Vec<f64> {
    v.as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect()
}
fn near(name: &str, got: &[f64], want: &[f64], tolerance: f64) {
    assert_eq!(got.len(), want.len(), "{name}: uzunluk");
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        assert!((g - w).abs() <= tolerance * w.abs().max(1.0), "{name}[{i}]: {g} beklenen {w}");
    }
}
/// Sıraya duyarlı ağırlıklı sütun toplamları.
fn signature<const N: usize>(rows: &[[f32; N]]) -> Vec<f64> {
    let mut sum = vec![0.0; N];
    for (i, r) in rows.iter().enumerate() {
        let w = 1.0 + (i as f64 * 0.37).sin();
        r.iter().zip(&mut sum).for_each(|(x, s)| *s += *x as f64 * w);
    }
    sum
}

fn compare(name: &str, f: impl FnOnce(&mut Stage) -> Option<(V3, M3)>) {
    let all = reference();
    let want = &all["mesh"][name];
    assert!(want.is_object(), "{name} referansta yok");
    let mut s = Stage::new(1.37, v(2.0, 2.4, 6.0), "");
    let head = f(&mut s);
    assert_eq!(s.mesh.v.len() as u64, want["vertices"].as_u64().unwrap(), "{name}: köşe sayısı");
    assert_eq!(s.mesh.i.len() as u64, want["indices"].as_u64().unwrap(), "{name}: dizin sayısı");
    let total: u64 = s.mesh.i.iter().map(|&i| i as u64).sum();
    assert_eq!(total, want["index_sum"].as_u64().unwrap(), "{name}: dizinler");
    near(name, &signature(&s.mesh.v), &floats(&want["columns"]), 2e-5);
    if let Some((p, h)) = head {
        // NumPy satır sırasıyla yazar.
        let got: Vec<f64> = p.to_array().into_iter().chain(h.transpose().to_cols_array()).collect();
        near(name, &got, &floats(&want["head"]), 1e-9);
        let soles: Vec<f64> = s.soles.iter().flat_map(|(a, b)| [a.to_array(), b.to_array()]).flatten().collect();
        near(name, &soles, &floats(&want["soles"]), 1e-9);
    }
}

#[test]
fn random_matches_numpy() {
    let all = reference();
    let mut r = Rng::new(42);
    near("random", &[(); 4].map(|_| r.random()), &floats(&all["random"]), 0.0);
    let mut r = Rng::new(42);
    near("random_f32", &[(); 5].map(|_| r.random_f32() as f64), &floats(&all["random_f32"]), 0.0);
}

#[test]
fn sets() {
    let o = v(1.0, 0.0, 2.0);
    compare("terrain", |s| {
        let a: Vec<f64> = linspace(-20.0, 20.0, 21).collect();
        let Ok(()) = set::terrain(&mut s.mesh, &a, &a, |x, z| {
            Ok::<_, std::convert::Infallible>((-z - 3.0).max(0.0) * (0.15 + 0.07 * (x * 0.48 + z * 0.2).sin()))
        });
        None
    });
    let house = |w, tone, shop| House { w, h: 7.0, tone, shop };
    macro_rules! case {
        ($name:literal, $s:ident => $e:expr) => {
            compare($name, |$s| {
                $e;
                None
            })
        };
    }
    case!("pine", s => set::pine(&mut s.mesh, o, 6.0, 3.0));
    case!("bank", s => set::bank(&mut s.mesh, o, v(1.6, 0.64, 1.3)));
    case!("frost", s => set::frost(&mut s.mesh, o, 0.4));
    case!("lantern", s => set::lantern(&mut s.mesh, o));
    case!("house", s => set::house(&mut s.mesh, o, house(9.0, 0.7, false)));
    case!("shop", s => set::house(&mut s.mesh, o, house(8.0, 0.3, true)));
    case!("bell", s => set::bell(&mut s.mesh, o, true));
    case!("tower", s => set::tower(&mut s.mesh, o));
    case!("bridge", s => set::bridge(&mut s.mesh, o));
    case!("slab", s => for i in [0, 7, 128] {
        let r = rot(0.3) * tilt(0.2) * roll(0.1);
        air::slab(&mut s.mesh, i, v(1.0, i as f64, 2.0), v(0.4, 0.1, 0.2), r);
    });
}

#[test]
fn characters() {
    for name in "skier guest fur gunner mayor owner waiter baker driver flat bowler brim dew pip ren".split(' ') {
        let spec = Spec::preset(name).unwrap();
        compare(&format!("pose:{name}"), |s| {
            let p = Pose { yaw: 0.6, turn: -0.5, nod: 0.2, lean: 0.05, bank: 0.03, ..Default::default() };
            Some(pose(s, 1.37, &spec, v(0.3, 0.0, -0.4), &p))
        });
        let w = Walk { origin: v(-3.0, 0.0, 0.0), yaw: 1.1, stride: 0.81, cadence: 2.2, wave: 0.4, running: false };
        compare(&format!("walk:{name}"), |s| Some(walk(s, 1.37, &spec, w, Pose { turn: -0.3, ..Default::default() })));
    }
    compare("run:dew", |s| {
        let w = Walk { origin: v(-3.0, 0.0, 0.0), yaw: 1.1, running: true, ..Default::default() };
        let p = Pose { expression: Some(Expression::Sad), ..Default::default() };
        Some(walk(s, 1.37, &Spec::preset("dew").unwrap(), w, p))
    });
}

#[test]
fn particles() {
    let all = reference();
    let case = |name: &str, f: &dyn Fn(&mut Air)| {
        let mut a = Air::default();
        f(&mut a);
        let want = &all["air"][name];
        assert_eq!(a.rows.len() as u64, want["rows"].as_u64().unwrap(), "{name}");
        near(name, &signature(&a.rows), &floats(&want["columns"]), 2e-5);
    };
    let o = v(1.0, 2.0, 3.0);
    case("snow", &|a| a.snow(v(2.0, 2.4, 6.0), 1.37, 620, 16.0));
    case("powder", &|a| a.powder(o, 0.4, 1.28));
    case("smoke", &|a| a.smoke(o, 1.37, 1.2));
    case("breath", &|a| a.breath(o, rot(0.4), 1.37));
}

#[test]
fn camera() {
    let all = reference();
    let key = |t, e: [f64; 3], a: [f64; 3], fov, bank| Key { t, eye: e.into(), aim: a.into(), fov, bank };
    let shot = Shot::new(ShotDesc {
        name: "x".into(),
        keys: vec![
            key(0.0, [-0.7, 2.4, 6.8], [-3.0, 1.8, 0.0], 52.0, 0.0),
            key(2.3, [2.75, 1.94, 5.55], [0.12, 1.92, 1.8], 56.0, -2.0),
            key(4.6, [5.98, 2.45, 6.53], [3.36, 2.37, 3.54], 49.0, 1.0),
        ],
        sd: 0.29,
        ..Default::default()
    })
    .unwrap();
    for c in all["camera"].as_array().unwrap() {
        let view = shot.view(c["t"].as_f64().unwrap());
        near("eye", &view.eye.to_array(), &floats(&c["eye"]), 1e-7);
        near("basis", &view.basis.transpose().to_cols_array(), &floats(&c["basis"]), 1e-7);
        near("focus", &[view.focus, view.lens], &[c["focus"].as_f64().unwrap(), c["lens"].as_f64().unwrap()], 1e-7);
        // Derinlik satırı bilerek farklı (ters derinlik); x, y ve w aynı kalmalı.
        let m = view.vp.transpose();
        let rows: Vec<f64> = [m.x_axis, m.y_axis, m.w_axis].iter().flat_map(|r| r.to_array()).collect();
        near("vp", &rows, &floats(&c["vp"]), 1e-7);
    }
    let times: Vec<f64> = (0..135).map(|i| i as f64 / 30.0).collect();
    let m = shot.metrics(&times);
    let want = |k: &str| all["metrics"][k].as_f64().unwrap();
    near("distance", &[m.distance], &[want("distance_H")], 1e-6);
    near("speed", &[m.speed, m.acceleration], &[want("speed"), want("acceleration")], 1e-5);
    near("jerk", &[m.jerk], &[want("jerk")], 1e-3);
    near("rotation", &[m.rotation_step_degrees], &[want("rotation_step_degrees")], 1e-6);
    near("isolated", &[m.isolated_rotation_deg], &[want("isolated_rotation_deg")], 1e-6);
}
