//! `scene.rhai` betikleri. Betik dosyaya, ağa ya da işletim sistemine erişemez.

use crate::camera::{Key, Shot, ShotDesc};
use crate::character::{self, Color, Expression, Foot, Pose, Spec, Style};
use crate::math::*;
use crate::mesh::Shape;
use crate::motion::{self, Walk};
use crate::rng::Rng;
use crate::scene::{Scene, Story};
use crate::set::{self, House};
use crate::stage::Stage;
use anyhow::{Context, Result, anyhow, bail, ensure};
use rhai::{AST, Array, Dynamic, Engine, EvalAltResult, FnPtr, Map, NativeCallContext, Scope};
use std::path::Path;
use std::sync::{Arc, Mutex};

type Fallible<T> = std::result::Result<T, Box<EvalAltResult>>;

/// Betiğin gördüğü sahne tahtası. Kopyaları aynı kareyi paylaşır.
#[derive(Clone)]
struct Canvas {
    stage: Arc<Mutex<Stage>>,
    hero: Option<Spec>,
}

impl Canvas {
    fn with<T>(&self, f: impl FnOnce(&mut Stage) -> T) -> T {
        f(&mut self.stage.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

/// Kafanın yeri ve yönü.
#[derive(Clone, Copy)]
struct Head {
    pos: V3,
    rot: M3,
}

fn fail<T>(msg: impl Into<String>) -> Fallible<T> {
    Err(msg.into().into())
}
fn rh<T>(r: Result<T>) -> Fallible<T> {
    r.map_err(|e| format!("{e:#}").into())
}

fn num(d: &Dynamic) -> Fallible<f64> {
    if let Ok(x) = d.as_float() {
        Ok(x)
    } else if let Ok(x) = d.as_int() {
        Ok(x as f64)
    } else {
        fail(format!("sayı bekleniyordu, {} geldi", d.type_name()))
    }
}
/// `vec(..)` ya da `[x, y, z]`.
fn vec3(d: &Dynamic) -> Fallible<V3> {
    if let Some(p) = d.read_lock::<V3>() {
        return Ok(*p);
    }
    match nums(d)?[..] {
        [x, y, z] => Ok(v(x, y, z)),
        _ => fail("üç sayılık konum bekleniyordu"),
    }
}
/// Konum ya da her eksene aynı sayı.
fn size3(d: &Dynamic) -> Fallible<V3> {
    if d.is_int() || d.is_float() { Ok(V3::splat(num(d)?)) } else { vec3(d) }
}
fn list(d: &Dynamic) -> Fallible<Array> {
    d.clone().try_cast::<Array>().ok_or_else(|| format!("liste bekleniyordu, {} geldi", d.type_name()).into())
}
fn nums(d: &Dynamic) -> Fallible<Vec<f64>> {
    list(d)?.iter().map(num).collect()
}
fn text(d: &Dynamic) -> Fallible<String> {
    d.clone().into_string().map_err(|t| format!("yazı bekleniyordu, {t} geldi").into())
}
fn flag(d: &Dynamic) -> Fallible<bool> {
    d.as_bool().map_err(|t| format!("true/false bekleniyordu, {t} geldi").into())
}
fn spans(d: &Dynamic) -> Fallible<Vec<(f64, f64)>> {
    list(d)?
        .iter()
        .map(|x| match nums(x)?[..] {
            [a, b] => Ok((a, b)),
            _ => fail("[başlangıç, bitiş] bekleniyordu"),
        })
        .collect()
}
fn matrix(d: &Dynamic) -> Fallible<M3> {
    d.clone().try_cast::<M3>().ok_or_else(|| "rot/tilt/roll sonucu bekleniyordu".into())
}
fn mood(d: &Dynamic) -> Fallible<Expression> {
    let s = text(d)?;
    Expression::parse(&s).ok_or_else(|| format!("bilinmeyen ifade \"{s}\" ({})", Expression::NAMES.join(", ")).into())
}
fn spec_of(d: &Dynamic) -> Fallible<Spec> {
    if let Some(s) = d.read_lock::<Spec>() {
        return Ok(s.clone());
    }
    let s = text(d)?;
    Spec::preset(&s).ok_or_else(|| format!("\"{s}\" adlı hazır karakter yok").into())
}

/// Seçenekleri okur; tanınmayan ad yazım hatasıdır, sessizce geçilmez.
fn options(what: &str, map: &Map, mut set: impl FnMut(&str, &Dynamic) -> Fallible<bool>) -> Fallible<()> {
    for (k, d) in map {
        match set(k, d) {
            Ok(true) => {}
            Ok(false) => return fail(format!("{what}: \"{k}\" diye bir seçenek yok")),
            Err(e) => return fail(format!("{what}.{k}: {e}")),
        }
    }
    Ok(())
}
macro_rules! set {
    ($slot:expr, $value:expr) => {{
        $slot = $value;
        Ok(true)
    }};
}

fn change(mut s: Spec, map: &Map) -> Fallible<Spec> {
    let color = |d: &Dynamic| -> Fallible<Color> {
        let t = text(d)?;
        Color::parse(&t).ok_or_else(|| format!("\"{t}\" #rrggbb biçiminde değil").into())
    };
    options("character", map, |k, d| match k {
        "name" => set!(s.name, text(d)?),
        "style" => {
            let t = text(d)?;
            set!(
                s.style,
                Style::parse(&t).ok_or_else(|| format!("bilinmeyen stil \"{t}\" ({})", Style::NAMES.join(", ")))?
            )
        }
        "skin" => set!(s.skin, color(d)?),
        "body" => set!(s.body, color(d)?),
        "clothes" => set!(s.clothes, color(d)?),
        "hair" => set!(s.hair, color(d)?),
        "hat" => set!(s.hat, color(d)?),
        "cheek" => set!(s.cheek, color(d)?),
        "eyes" => set!(s.eyes, color(d)?),
        "mouth" => set!(s.mouth, color(d)?),
        "ratio" => set!(s.ratio, num(d)?),
        "band" => match nums(d)?[..] {
            [a, b] => set!(s.band, (a, b)),
            _ => fail("[alt, üst] bekleniyordu"),
        },
        "expression" => set!(s.expression, mood(d)?),
        _ => Ok(false),
    })?;
    rh(s.validate())?;
    Ok(s)
}

/// `pose` ve `walk` ortak seçenekleri.
fn pose_option(p: &mut Pose, k: &str, d: &Dynamic) -> Fallible<bool> {
    match k {
        "turn" => set!(p.turn, num(d)?),
        "nod" => set!(p.nod, num(d)?),
        "id" => set!(p.id, Some(text(d)?)),
        "expression" => set!(p.expression, Some(mood(d)?)),
        _ => Ok(false),
    }
}

fn who(c: &Canvas, map: &Map) -> Fallible<Spec> {
    match map.get("who") {
        Some(d) => spec_of(d),
        None => c.hero.clone().ok_or_else(|| "\"who\" gerekli".into()),
    }
}

fn do_pose(c: &mut Canvas, t: Dynamic, map: Map) -> Fallible<Head> {
    let (spec, t) = (who(c, &map)?, num(&t)?);
    let (mut p, mut at) = (Pose::default(), V3::ZERO);
    options("pose", &map, |k, d| match k {
        "who" => Ok(true),
        "at" => set!(at, vec3(d)?),
        "yaw" => set!(p.yaw, num(d)?),
        "lean" => set!(p.lean, num(d)?),
        "bank" => set!(p.bank, num(d)?),
        "bob" => set!(p.bob, num(d)?),
        "hands" => {
            let l = list(d)?;
            ensure_len(&l, 2)?;
            for (slot, d) in p.hands.iter_mut().zip(&l) {
                *slot = if d.is_unit() { None } else { Some(vec3(d)?) };
            }
            Ok(true)
        }
        "feet" => {
            let l = list(d)?;
            ensure_len(&l, 2)?;
            let foot = |d: &Dynamic| d.clone().try_cast::<Foot>().ok_or("steps(..) sonucu ya da foot(..) bekleniyordu");
            set!(p.feet, Some([foot(&l[0])?, foot(&l[1])?]))
        }
        _ => pose_option(&mut p, k, d),
    })?;
    let (pos, rot) = c.with(|s| character::pose(s, t, &spec, at, &p));
    Ok(Head { pos, rot })
}
fn ensure_len(l: &Array, n: usize) -> Fallible<()> {
    if l.len() == n { Ok(()) } else { fail(format!("{n} öğe bekleniyordu, {} geldi", l.len())) }
}

fn do_walk(c: &mut Canvas, t: Dynamic, map: Map) -> Fallible<Head> {
    let (spec, t) = (who(c, &map)?, num(&t)?);
    let (mut w, mut p) = (Walk::default(), Pose::default());
    options("walk", &map, |k, d| match k {
        "who" => Ok(true),
        "from" => set!(w.origin, vec3(d)?),
        "yaw" => set!(w.yaw, num(d)?),
        "stride" => set!(w.stride, num(d)?),
        "cadence" => set!(w.cadence, num(d)?),
        "running" => set!(w.running, flag(d)?),
        "wave" => set!(w.wave, num(d)?),
        _ => pose_option(&mut p, k, d),
    })?;
    let (pos, rot) = c.with(|s| motion::walk(s, t, &spec, w, p));
    Ok(Head { pos, rot })
}

fn do_steps(ctx: &NativeCallContext, phase: Dynamic, map: Map) -> Fallible<Array> {
    let (mut at, mut heading, mut contact) = (None, None, 1.0);
    let func = |d: &Dynamic| d.clone().try_cast::<FnPtr>().ok_or("işlev bekleniyordu: |adım, yön| ..");
    options("steps", &map, |k, d| match k {
        "at" => set!(at, Some(func(d)?)),
        "heading" => set!(heading, Some(func(d)?)),
        "contact" => set!(contact, num(d)?),
        _ => Ok(false),
    })?;
    let at = at.ok_or("steps: \"at\" gerekli")?;
    let feet = motion::steps(
        num(&phase)?,
        contact,
        |j, d| vec3(&at.call_within_context(ctx, (j, d))?),
        heading.as_ref().map(|f| |j: i64| num(&f.call_within_context(ctx, (j,))?)),
    )?;
    Ok(feet.into_iter().map(Dynamic::from).collect())
}

fn shape_options(what: &str, k: i64, map: &Map) -> Fallible<Shape> {
    let mut s = Shape::new(material(k)?);
    options(what, map, |k, d| match k {
        "tone" => set!(s.c, num(d)?),
        "rot" => set!(s.r, matrix(d)?),
        "n" => set!(s.n, num(d)?.clamp(3.0, 256.0) as usize),
        "depth" => set!(s.depth, num(d)?),
        _ => Ok(false),
    })?;
    Ok(s)
}
/// Karakter malzemeleri palet yuvası ister; betik onları doğrudan kullanamaz.
fn material(k: i64) -> Fallible<i32> {
    match k {
        8..=16 | 20..=75 => Ok(k as i32),
        _ => fail(format!("malzeme {k} kullanılamaz (8-16 ya da 20-75)")),
    }
}

fn api() -> Engine {
    let mut e = Engine::new();
    // Sonsuz döngüye giren betik motoru kilitlemesin.
    e.set_max_operations(200_000_000).set_max_expr_depths(128, 128);
    e.on_print(|s| println!("betik: {s}"));

    e.register_type_with_name::<V3>("Vec3")
        .register_type_with_name::<M3>("Rotation")
        .register_type_with_name::<Head>("Head")
        .register_type_with_name::<Foot>("Foot")
        .register_type_with_name::<Spec>("Character")
        .register_type_with_name::<Rng>("Rng")
        .register_type_with_name::<Canvas>("Stage");

    e.register_fn("vec", |x: Dynamic, y: Dynamic, z: Dynamic| -> Fallible<V3> { Ok(v(num(&x)?, num(&y)?, num(&z)?)) });
    e.register_get_set("x", |p: &mut V3| p.x, |p: &mut V3, x: f64| p.x = x)
        .register_get_set("y", |p: &mut V3| p.y, |p: &mut V3, x: f64| p.y = x)
        .register_get_set("z", |p: &mut V3| p.z, |p: &mut V3, x: f64| p.z = x);
    e.register_fn("+", |a: V3, b: V3| a + b)
        .register_fn("-", |a: V3, b: V3| a - b)
        .register_fn("-", |a: V3| -a)
        .register_fn("*", |a: V3, b: V3| a * b)
        .register_fn("*", |a: V3, b: f64| a * b)
        .register_fn("*", |a: f64, b: V3| a * b)
        .register_fn("*", |a: V3, b: i64| a * b as f64)
        .register_fn("*", |a: i64, b: V3| a as f64 * b)
        .register_fn("/", |a: V3, b: f64| a / b)
        .register_fn("/", |a: V3, b: i64| a / b as f64)
        .register_fn("*", |a: M3, b: M3| a * b)
        .register_fn("*", |a: M3, b: V3| a * b)
        .register_fn("length", |a: &mut V3| a.length())
        .register_fn("unit", |a: V3| unit(a));
    e.register_fn("rot", |a: Dynamic| -> Fallible<M3> { Ok(rot(num(&a)?)) })
        .register_fn("tilt", |a: Dynamic| -> Fallible<M3> { Ok(tilt(num(&a)?)) })
        .register_fn("roll", |a: Dynamic| -> Fallible<M3> { Ok(roll(num(&a)?)) });
    // Rhai'nin trigonometrisi yalnız ondalık sayı alır; tam sayı da geçsin.
    e.register_fn("sin", |a: i64| (a as f64).sin()).register_fn("cos", |a: i64| (a as f64).cos());

    e.register_fn("ease", |a: Dynamic, b: Dynamic, x: Dynamic| -> Fallible<f64> {
        Ok(ease(num(&a)?, num(&b)?, num(&x)?))
    });
    e.register_fn("sat", |x: Dynamic| -> Fallible<f64> { Ok(sat(num(&x)?)) });
    e.register_fn("lerp", |a: Dynamic, b: Dynamic, t: Dynamic| -> Fallible<Dynamic> {
        let t = num(&t)?;
        Ok(match (vec3(&a), vec3(&b)) {
            (Ok(a), Ok(b)) => Dynamic::from(a.lerp(b, t)),
            _ => lerp(num(&a)?, num(&b)?, t).into(),
        })
    });
    e.register_fn("turn", |t: Dynamic, s: Dynamic, f: Dynamic, a: Dynamic, b: Dynamic| -> Fallible<f64> {
        Ok(motion::turn(num(&t)?, num(&s)?, num(&f)?, num(&a)?, num(&b)?))
    });
    e.register_fn("gesture", |t: Dynamic, a: Dynamic, b: Dynamic| -> Fallible<f64> {
        Ok(motion::gesture(num(&t)?, num(&a)?, num(&b)?))
    });
    e.register_fn("linspace", |a: Dynamic, b: Dynamic, n: i64| -> Fallible<Array> {
        if !(2..=4096).contains(&n) {
            return fail("linspace: nokta sayısı 2-4096 arasında olmalı");
        }
        Ok(linspace(num(&a)?, num(&b)?, n as usize).map(Dynamic::from).collect())
    });
    e.register_fn("rng", |seed: i64| Rng::new(seed as u32));
    e.register_fn("range", |r: &mut Rng, a: Dynamic, b: Dynamic| -> Fallible<f64> { Ok(r.range(num(&a)?, num(&b)?)) });

    e.register_fn("preset", |name: &str| spec_of(&name.into()));
    e.register_fn("character", |map: Map| change(Spec::new("", Style::Plain), &map));
    e.register_fn("change", |s: &mut Spec, map: Map| change(s.clone(), &map));
    e.register_get("name", |s: &mut Spec| s.name.clone());
    e.register_get("pos", |h: &mut Head| h.pos).register_get("rot", |h: &mut Head| h.rot);
    e.register_fn("at", |h: &mut Head, x: Dynamic, y: Dynamic, z: Dynamic| -> Fallible<V3> {
        Ok(h.pos + h.rot * v(num(&x)?, num(&y)?, num(&z)?))
    });
    e.register_fn("foot", |heel: Dynamic, plant: Dynamic| -> Fallible<Foot> {
        let plant = if plant.is_unit() { None } else { Some(num(&plant)? as i64) };
        Ok(Foot { heel: vec3(&heel)?, plant, rot: None })
    });
    e.register_fn("steps", |ctx: NativeCallContext, phase: Dynamic, map: Map| do_steps(&ctx, phase, map));

    // --- Sahne tahtası ---
    e.register_get("eye", |c: &mut Canvas| c.with(|s| s.eye));
    e.register_get("shot", |c: &mut Canvas| c.with(|s| s.shot.clone()));
    e.register_get("hero", |c: &mut Canvas| -> Fallible<Spec> {
        c.hero.clone().ok_or_else(|| "sahnede \"variants\" yok".into())
    });
    e.register_fn("pose", do_pose);
    e.register_fn("walk", do_walk);

    e.register_fn("terrain", |ctx: NativeCallContext, c: &mut Canvas, x: Array, z: Array, f: FnPtr| -> Fallible<()> {
        let list = |a: &Array| a.iter().map(num).collect::<Fallible<Vec<f64>>>();
        let (x, z) = (list(&x)?, list(&z)?);
        if x.len() < 3 || z.len() < 3 {
            return fail("terrain: her eksende en az 3 nokta gerekir");
        }
        // Betik işlevi çalışırken tahta kilitli kalmasın.
        let mut m = crate::mesh::Mesh::default();
        set::terrain(&mut m, &x, &z, |x, z| num(&f.call_within_context::<Dynamic>(&ctx, (x, z))?))?;
        c.with(|s| {
            let base = s.mesh.v.len() as u32;
            s.mesh.v.extend(m.v);
            s.mesh.i.extend(m.i.into_iter().map(|i| i + base));
        });
        Ok(())
    });
    e.register_fn("pine", |c: &mut Canvas, o: Dynamic, h: Dynamic, phase: Dynamic| -> Fallible<()> {
        let (o, h, phase) = (vec3(&o)?, num(&h)?, num(&phase)?);
        c.with(|s| set::pine(&mut s.mesh, o, h, phase));
        Ok(())
    });
    e.register_fn("bank", |c: &mut Canvas, o: Dynamic, size: Dynamic| -> Fallible<()> {
        let (o, size) = (vec3(&o)?, size3(&size)?);
        c.with(|s| set::bank(&mut s.mesh, o, size));
        Ok(())
    });
    e.register_fn("house", |c: &mut Canvas, o: Dynamic, map: Map| -> Fallible<V3> {
        let (o, mut h) = (vec3(&o)?, House::default());
        options("house", &map, |k, d| match k {
            "w" => set!(h.w, num(d)?),
            "h" => set!(h.h, num(d)?),
            "tone" => set!(h.tone, num(d)?),
            "shop" => set!(h.shop, flag(d)?),
            _ => Ok(false),
        })?;
        Ok(c.with(|s| set::house(&mut s.mesh, o, h)))
    });
    e.register_fn("tower", |c: &mut Canvas, o: Dynamic| -> Fallible<()> {
        let o = vec3(&o)?;
        c.with(|s| set::tower(&mut s.mesh, o));
        Ok(())
    });
    e.register_fn("bridge", |c: &mut Canvas, o: Dynamic| -> Fallible<()> {
        let o = vec3(&o)?;
        c.with(|s| set::bridge(&mut s.mesh, o));
        Ok(())
    });
    e.register_fn("lantern", |c: &mut Canvas, o: Dynamic| -> Fallible<()> {
        let o = vec3(&o)?;
        c.with(|s| set::lantern(&mut s.mesh, o));
        Ok(())
    });
    e.register_fn("frost", |c: &mut Canvas, o: Dynamic, length: Dynamic| -> Fallible<()> {
        let (o, length) = (vec3(&o)?, num(&length)?);
        c.with(|s| set::frost(&mut s.mesh, o, length));
        Ok(())
    });
    e.register_fn("bell", |c: &mut Canvas, o: Dynamic, wool: bool| -> Fallible<()> {
        let o = vec3(&o)?;
        c.with(|s| set::bell(&mut s.mesh, o, wool));
        Ok(())
    });

    let ball = |c: &mut Canvas, o: Dynamic, size: Dynamic, k: i64, map: Map| -> Fallible<()> {
        let (o, size, s) = (vec3(&o)?, size3(&size)?, shape_options("ball", k, &map)?);
        c.with(|x| x.mesh.ball(o, size, s.k, s.c, s.r, 25, 14));
        Ok(())
    };
    e.register_fn("ball", ball);
    e.register_fn("ball", move |c: &mut Canvas, o: Dynamic, size: Dynamic, k: i64| ball(c, o, size, k, Map::new()));
    let cube = |c: &mut Canvas, o: Dynamic, size: Dynamic, k: i64, map: Map| -> Fallible<()> {
        let (o, size, s) = (vec3(&o)?, size3(&size)?, shape_options("cube", k, &map)?);
        c.with(|x| x.mesh.cube(o, size, s.k, s.c, s.r));
        Ok(())
    };
    e.register_fn("cube", cube);
    e.register_fn("cube", move |c: &mut Canvas, o: Dynamic, size: Dynamic, k: i64| cube(c, o, size, k, Map::new()));
    e.register_fn("rod", |c: &mut Canvas, a: Dynamic, b: Dynamic, r: Dynamic, k: i64| -> Fallible<()> {
        let (a, b, r, k) = (vec3(&a)?, vec3(&b)?, num(&r)?, material(k)?);
        c.with(|s| s.mesh.rod(a, b, r, k, 0.0, 12));
        Ok(())
    });
    e.register_fn("shape", |c: &mut Canvas, o: Dynamic, r: Dynamic, y: Dynamic, k: i64, map: Map| -> Fallible<()> {
        let (o, r, y, s) = (vec3(&o)?, nums(&r)?, nums(&y)?, shape_options("shape", k, &map)?);
        if r.len() != y.len() || r.len() < 2 {
            return fail("shape: yarıçap ve yükseklik listeleri eşit ve en az iki öğeli olmalı");
        }
        c.with(|x| x.mesh.shape(o, &r, &y, s));
        Ok(())
    });
    e.register_fn("slab", |c: &mut Canvas, i: i64, o: Dynamic, size: Dynamic, r: M3| -> Fallible<()> {
        let (o, size) = (vec3(&o)?, size3(&size)?);
        c.with(|s| crate::air::slab(&mut s.mesh, i.unsigned_abs() as usize, o, size, r));
        Ok(())
    });

    e.register_fn("snow", |c: &mut Canvas, t: Dynamic| -> Fallible<()> {
        let t = num(&t)?;
        c.with(|s| s.air.snow(s.eye, t, 620, 16.0));
        Ok(())
    });
    e.register_fn("snow", |c: &mut Canvas, t: Dynamic, count: i64, span: Dynamic| -> Fallible<()> {
        let (t, span) = (num(&t)?, num(&span)?);
        c.with(|s| s.air.snow(s.eye, t, count.clamp(0, 20_000) as usize, span));
        Ok(())
    });
    e.register_fn("breath", |c: &mut Canvas, h: Head, t: Dynamic| -> Fallible<()> {
        let t = num(&t)?;
        c.with(|s| s.air.breath(h.pos, h.rot, t));
        Ok(())
    });
    e.register_fn("smoke", |c: &mut Canvas, o: Dynamic, t: Dynamic, r: Dynamic| -> Fallible<()> {
        let (o, t, r) = (vec3(&o)?, num(&t)?, num(&r)?);
        c.with(|s| s.air.smoke(o, t, r));
        Ok(())
    });
    e.register_fn("powder", |c: &mut Canvas, o: Dynamic, age: Dynamic, size: Dynamic| -> Fallible<()> {
        let (o, age, size) = (vec3(&o)?, num(&age)?, num(&size)?);
        c.with(|s| s.air.powder(o, age, size));
        Ok(())
    });
    e.register_fn(
        "emit",
        |c: &mut Canvas, o: Dynamic, r: Dynamic, a: Dynamic, kind: i64, seed: Dynamic| -> Fallible<()> {
            let (o, r, a, seed) = (vec3(&o)?, num(&r)?, num(&a)?, num(&seed)?);
            c.with(|s| s.air.emit(o, r, a, kind as f64, seed));
            Ok(())
        },
    );
    e.register_fn("flash", |c: &mut Canvas, o: Dynamic, power: Dynamic| -> Fallible<()> {
        let (o, power) = (vec3(&o)?, num(&power)?);
        c.with(|s| (s.uniforms.burst, s.uniforms.flash) = (o, power));
        Ok(())
    });
    e.register_fn("glint", |c: &mut Canvas, x: Dynamic| -> Fallible<()> {
        let x = num(&x)?;
        c.with(|s| s.uniforms.glint = x);
        Ok(())
    });
    e.register_fn("user", |c: &mut Canvas, i: i64, x: Dynamic| -> Fallible<()> {
        let x = num(&x)?;
        match usize::try_from(i).ok().filter(|&i| i < 8) {
            Some(i) => c.with(|s| s.uniforms.user[i] = x),
            None => return fail("user: sıra 0-7 arasında olmalı"),
        }
        Ok(())
    });
    e
}

struct Script {
    engine: Arc<Engine>,
    ast: Arc<AST>,
    hero: Option<Spec>,
}

impl Script {
    fn call(&self, name: &str, stage: &mut Stage, extra: Option<f64>) -> Result<()> {
        let inner = std::mem::replace(stage, Stage::new(0.0, V3::ZERO, ""));
        let canvas = Canvas { stage: Arc::new(Mutex::new(inner)), hero: self.hero.clone() };
        let mut scope = Scope::new();
        let done = match extra {
            None => self.engine.call_fn::<Dynamic>(&mut scope, &self.ast, name, (canvas.clone(),)),
            Some(t) => self.engine.call_fn::<Dynamic>(&mut scope, &self.ast, name, (canvas.clone(), t)),
        };
        canvas.with(|s| std::mem::swap(stage, s));
        done.map(|_| ()).map_err(|e| anyhow!("{name}: {e}"))
    }
}

impl Story for Script {
    fn world(&self, stage: &mut Stage) -> Result<()> {
        self.call("world", stage, None)
    }
    fn animate(&self, stage: &mut Stage, t: f64) -> Result<()> {
        self.call("animate", stage, Some(t))
    }
}

fn shot(d: &Dynamic) -> Fallible<Shot> {
    let map = d.clone().try_cast::<Map>().ok_or("plan #{ .. } biçiminde olmalı")?;
    let mut s = ShotDesc::default();
    options("shot", &map, |k, d| match k {
        "name" => set!(s.name, text(d)?),
        "start" => set!(s.start, num(d)?),
        "light" => set!(s.light, text(d)?),
        "sd" => set!(s.sd, num(d)?),
        "rim" => set!(s.rim, num(d)?),
        "fast" => set!(s.fast, spans(d)?),
        "rush" => set!(s.rush, spans(d)?),
        "shadow" => {
            let l = list(d)?;
            ensure_len(&l, 2)?;
            set!(s.shadow, (vec3(&l[0])?, num(&l[1])?))
        }
        "keys" => {
            for key in list(d)? {
                let l = list(&key)?;
                if !(4..=5).contains(&l.len()) {
                    return fail("anahtar [zaman, göz, hedef, açı, yatış?] biçiminde olmalı");
                }
                s.keys.push(Key {
                    t: num(&l[0])?,
                    eye: vec3(&l[1])?,
                    aim: vec3(&l[2])?,
                    fov: num(&l[3])?,
                    bank: l.get(4).map_or(Ok(0.0), num)?,
                });
            }
            Ok(true)
        }
        _ => Ok(false),
    })?;
    rh(Shot::new(s))
}

/// Betiği yükler. `variants` varsa her oyuncu için aynı sahneden bir sürüm döner.
pub fn load(path: &Path) -> Result<Vec<(String, Scene)>> {
    let source = std::fs::read_to_string(path).with_context(|| path.display().to_string())?;
    let shader = path.with_extension("wgsl");
    let shader = shader.exists().then(|| std::fs::read_to_string(&shader)).transpose()?;
    parse(&source, shader).with_context(|| path.display().to_string())
}

pub fn parse(source: &str, shader: Option<String>) -> Result<Vec<(String, Scene)>> {
    let engine = Arc::new(api());
    let ast = Arc::new(engine.compile(source).map_err(|e| anyhow!("{e}"))?);
    for (name, args) in [("scene", 0), ("world", 1), ("animate", 2)] {
        ensure!(
            ast.iter_functions().any(|f| f.name == name && f.params.len() == args),
            "betikte {args} parametreli \"{name}\" işlevi olmalı"
        );
    }
    let map: Map = engine.call_fn(&mut Scope::new(), &ast, "scene", ()).map_err(|e| anyhow!("scene: {e}"))?;
    let mut variants: Vec<Spec> = vec![];
    let mut base = Scene {
        length: 0.0,
        shots: vec![],
        cast: vec![],
        cues: vec![],
        audio_start: 0.0,
        music: 1.0,
        signs: vec![],
        shader,
        story: Arc::new(Script { engine: engine.clone(), ast: ast.clone(), hero: None }),
    };
    options("scene", &map, |k, d| match k {
        "length" => set!(base.length, num(d)?),
        "shots" => set!(base.shots, list(d)?.iter().map(shot).collect::<Fallible<_>>()?),
        "cast" => set!(base.cast, list(d)?.iter().map(spec_of).collect::<Fallible<_>>()?),
        "variants" => set!(variants, list(d)?.iter().map(spec_of).collect::<Fallible<_>>()?),
        "audio_start" => set!(base.audio_start, num(d)?),
        "music" => set!(base.music, num(d)?),
        "signs" => set!(base.signs, list(d)?.iter().map(text).collect::<Fallible<_>>()?),
        "cues" => {
            for c in list(d)? {
                let l = list(&c)?;
                ensure_len(&l, 2)?;
                base.cues.push((num(&l[0])?, text(&l[1])?));
            }
            Ok(true)
        }
        _ => Ok(false),
    })
    .map_err(|e| anyhow!("{e}"))?;
    if variants.is_empty() {
        base.validate()?;
        return Ok(vec![(String::new(), base)]);
    }
    let mut out: Vec<(String, Scene)> = vec![];
    for hero in variants {
        let name = hero.name.to_lowercase();
        if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || "-_".contains(c)) {
            bail!("\"{name}\" klasör adı olamaz; harf, rakam, - ve _ kullan");
        }
        ensure!(out.iter().all(|v| v.0 != name), "\"{name}\" iki kez geçiyor");
        let mut s = base.clone();
        s.cast.insert(0, hero.clone());
        s.story = Arc::new(Script { engine: engine.clone(), ast: ast.clone(), hero: Some(hero) });
        s.validate()?;
        out.push((name, s));
    }
    Ok(out)
}
