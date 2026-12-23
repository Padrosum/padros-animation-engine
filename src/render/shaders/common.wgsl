struct Globals {
    vp: mat4x4f,
    solar: mat4x4f,
    local_sun: mat4x4f,
    basis: mat3x3f,
    eye: vec3f, lens: f32,
    light: vec3f, tm: f32,
    burst: vec3f, flash: f32,
    sec: f32, storm: f32, dawn: f32, wide: f32,
    rim_gain: f32, glint: f32, normal_blend: f32, pad_count: f32,
    focus: f32, blur: f32, weight: f32, mip_offset: f32,
    size: vec2f, out_size: vec2f,
    user: array<vec4f, 2>,
    palette: array<vec4f, 162>,
    pads: array<vec4f, 40>,
}
@group(0) @binding(0) var<uniform> g: Globals;

const AIR = vec3f(.757, .868, 1.);
const GOLD = vec3f(1., .817, .53);
const INK = vec3f(.141, .083, .167);

fn sat(x: f32) -> f32 { return clamp(x, 0., 1.); }
fn sq(x: f32) -> f32 { return x * x; }
fn pmod(x: f32, y: f32) -> f32 { return x - y * floor(x / y); }
fn hash(p: vec2f) -> f32 {
    var q = fract(p.xyx * .1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}
/// uv: sol alt köşe 0,0.
fn ray(uv: vec2f) -> vec3f {
    return normalize(g.basis * vec3f((uv * 2. - 1.) * vec2f(.5625, 1.) * g.lens, -1.));
}

struct Full { @builtin(position) pos: vec4f, @location(0) uv: vec2f }
@vertex fn vs_full(@builtin(vertex_index) i: u32) -> Full {
    let uv = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return Full(vec4f(uv * 2. - 1., 0., 1.), uv);
}
