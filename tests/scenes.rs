//! Örnek sahneler, betik hataları ve ayak ölçümü. Ekran kartı gerektirmez.

use pae::camera::{Key, Shot, ShotDesc};
use pae::character::{Pose, Spec, pose};
use pae::checks::contacts;
use pae::math::*;
use pae::motion::{Walk, walk};
use pae::scene::{Scene, Story};
use pae::script;
use pae::stage::Stage;
use std::path::Path;
use std::sync::Arc;

fn example(name: &str) -> Vec<(String, Scene)> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples").join(name).join("scene.rhai");
    script::load(&path).unwrap()
}

#[test]
fn examples_build_and_feet_hold() {
    for name in ["ilk-kar", "kadro"] {
        for (_, s) in example(name) {
            s.story.world(&mut Stage::new(0.0, V3::ZERO, "")).unwrap();
            for (i, shot) in s.shots.iter().enumerate() {
                let rows = contacts(&s, i, s.shot_frames(&shot.desc.name).unwrap()).unwrap();
                assert!(rows.iter().any(|r| r.held), "{name}: basan ayak yok");
                assert!(rows.iter().all(|r| r.slip_px < 2.0), "{name}: ayak kayıyor");
            }
        }
    }
    assert_eq!(example("kadro").len(), 3);
}

/// Betik bütün hazır parçaları çağırabilmeli.
#[test]
fn script_reaches_every_builder() {
    let source = r##"
        fn scene() { #{ length: 1, cast: ["pip"], shots: [#{ name: "a", keys: [[0, [0, 2, 8], [0, 2, 0], 50], [1, [1, 2, 8], [0, 2, 0], 50, 1]], fast: [[0.2, 0.4]] }] } }
        fn world(m) {
            m.tower([0, 12, -9]); m.bridge(vec(0, 1, -20)); m.bell([1, 1, 1], true); m.frost([0, 3, 0], 0.4);
            let top = m.house([5, 0, -9], #{ shop: true });
            m.shape(top, [0.2, 0.1], [0, 1], 44, #{ n: 12 }); m.rod([0, 0, 0], [0, 1, 0], 0.1, 44);
            m.slab(3, [0, 1, 0], 0.4, rot(1) * tilt(0.2) * roll(0.1));
        }
        fn animate(m, t) {
            let feet = steps(t * 2, #{ at: |j, d| vec(0.17 * d, 0.2 * j, 0.65 * j), heading: |j| 0 });
            let h = m.pose(t, #{ who: "pip", at: [0, 0.4 * t, 1.3 * t], feet: feet, hands: [(), [1, 2, 0]], id: "x" });
            m.smoke(h.at(0, 1, 0), t, 1); m.powder(h.pos, 0.3, 1); m.emit(m.eye, 0.1, 0.5, 0, 0.3); m.snow(t, 50, 10);
            m.flash([0, 1, 0], 0.4); m.user(7, 2); m.glint(0.1); m.breath(h, t);
            m.ball(lerp(vec(0, 0, 0), h.pos, 0.5), 0.2, 24);
        }
    "##;
    let all = script::parse(source, None).unwrap();
    let s = &all[0].1;
    s.story.world(&mut Stage::new(0.0, V3::ZERO, "")).unwrap();
    let view = s.shots[0].view(0.5);
    let stage = s.stage(0.5, &s.shots[0], &view).unwrap();
    assert_eq!(stage.contacts[0].actor, "x");
    assert_eq!(stage.uniforms.user[7], 2.0);
    assert!(stage.air.rows.len() > 100);
}

#[test]
fn mistakes_are_named() {
    let body = "fn world(m) {} fn animate(m, t) {}";
    let shot = r#"#{ name: "a", keys: [[0, [0, 2, 8], [0, 2, 0], 50], [1, [0, 2, 8], [0, 2, 0], 50]] }"#;
    for (scene, expect) in [
        ("#{ lenght: 3 }".to_string(), "lenght"),
        (format!("#{{ length: 1, shots: [{shot}], cues: [[0, \"boom\"]] }}"), "boom"),
        (format!("#{{ length: 1, shots: [{shot}, {shot}] }}"), "artan"),
        ("#{ length: 1, shots: [#{ name: \"a\", light: \"mars\" }] }".into(), "mars"),
        ("#{ length: 1, cast: [\"nobody\"] }".into(), "nobody"),
    ] {
        let e = script::parse(&format!("fn scene() {{ {scene} }} {body}"), None).err().expect(expect);
        assert!(format!("{e:#}").contains(expect), "{e:#}");
    }
    assert!(script::parse("fn scene() { #{} }", None).is_err());
}

struct Actor<F>(F);
impl<F: Fn(&mut Stage, f64) + Send + Sync> Story for Actor<F> {
    fn world(&self, _: &mut Stage) -> anyhow::Result<()> {
        Ok(())
    }
    fn animate(&self, s: &mut Stage, t: f64) -> anyhow::Result<()> {
        (self.0)(s, t);
        Ok(())
    }
}

/// Ölçüm, kayan ayağı gerçekten yakalamalı.
#[test]
fn slip_is_detected() {
    let slip = |f: fn(&mut Stage, f64)| {
        let key = |t: f64| Key { t, eye: v(t, 1.5, 6.0), aim: v(t, 1.5, 0.0), fov: 55.0, bank: 0.0 };
        let shot = Shot::new(ShotDesc { name: "a".into(), keys: vec![key(0.0), key(1.0)], ..Default::default() });
        let scene = Scene {
            length: 1.0,
            shots: vec![shot.unwrap()],
            cast: vec![],
            cues: vec![],
            audio_start: 0.0,
            music: 1.0,
            signs: vec![],
            shader: None,
            story: Arc::new(Actor(f)),
        };
        contacts(&scene, 0, scene.frames()).unwrap().iter().map(|r| r.slip_px).fold(0.0, f64::max)
    };
    assert!(
        slip(|s, t| {
            walk(s, t, &Spec::preset("dew").unwrap(), Walk { yaw: 1.4, ..Default::default() }, Pose::default());
        }) < 2.0
    );
    assert!(
        slip(|s, t| {
            walk(
                s,
                t,
                &Spec::preset("ren").unwrap(),
                Walk { yaw: 1.4, running: true, ..Default::default() },
                Pose::default(),
            );
        }) < 2.0
    );
    assert!(
        slip(|s, t| {
            pose(s, t, &Spec::preset("dew").unwrap(), v(t, 0.0, 0.0), &Pose::default());
        }) > 2.0
    );
}

/// Düz kamera, sahne merkezden uzakta kurulsa da "sarsıntılı" ölçülmemeli.
#[test]
fn distant_camera_is_not_noisy() {
    let key =
        |t: f64, z: f64| Key { t, eye: v(914.3 + 0.1 * t, 2.0, z), aim: v(914.0, 2.2, -1.5), fov: 50.0, bank: 0.0 };
    let shot =
        Shot::new(ShotDesc { name: "a".into(), keys: vec![key(-3.0, 9.0), key(5.0, 7.9)], ..Default::default() });
    let m = shot.unwrap().metrics(&(0..60).map(|i| i as f64 / 30.0).collect::<Vec<_>>());
    assert!(m.jerk < 1e-3 && m.isolated_jerk_pct < 5.0, "{m:?}");
}
