@group(1) @binding(0) var field: texture_2d<f32>;
@group(1) @binding(1) var letters: texture_2d<f32>;
@group(1) @binding(2) var signs: texture_2d<f32>;
@group(1) @binding(3) var sun_map: texture_depth_2d;
@group(1) @binding(4) var actor_map: texture_depth_2d;
@group(1) @binding(5) var wrap: sampler;
@group(1) @binding(6) var edge: sampler;
@group(1) @binding(7) var compare: sampler_comparison;

fn noise(p: vec2f) -> f32 { return textureSampleLevel(field, wrap, p, 0.).x; }

fn sky(d: vec3f) -> vec3f {
    let h = d.y;
    var col = mix(vec3f(.937, .962, 1.), vec3f(.183, .618, .995), smoothstep(-.05, .435, h));
    col = mix(col, vec3f(.029, .283, .826), smoothstep(.31, .98, h));
    let p = d.xz / max(h, .025);
    let a = noise(p * .107 + g.tm * .0019) * .69 + noise(p * .23) * .23 + noise(p * .48) * .08;
    col = mix(col, mix(vec3f(.796, .883, 1.), vec3f(1.09, 1.074, 1.02), smoothstep(.607, .712, a)),
        smoothstep(.605, .632, a) * smoothstep(.045, .16, h) * .86);
    let l = length(d - g.light);
    col = mix(col, mix(vec3f(1.09, .575, .328), vec3f(.375, .32, .697), smoothstep(.08, .58, h)), g.dawn * .81);
    col = mix(col, vec3f(.049, .098, .254) + .185 * a, g.storm);
    return col + (1. - g.storm) * GOLD
        * (.18 * exp(-l * 2.7) + .96 * exp(-l * 10.) + 1.4 * (1. - smoothstep(.059, .061, l)));
}
@fragment fn fs_sky(i: Full) -> @location(0) vec4f { return vec4f(sky(ray(i.uv)), 360.); }

// ---- parçacıklar ----
struct Spray {
    @builtin(position) pos: vec4f,
    @location(0) st: vec2f,
    @location(1) @interpolate(flat) attrs: vec4f,
    @location(2) @interpolate(flat) world: vec3f,
}
@vertex fn vs_spray(@builtin(vertex_index) i: u32, @location(0) center: vec3f, @location(1) s: vec4f) -> Spray {
    let st = vec2f(f32(i % 2u), f32(i / 2u)) * 2. - 1.;
    return Spray(g.vp * vec4f(center + g.basis * vec3f(st * s.x, 0.), 1.), st, s, center);
}
@fragment fn fs_spray(i: Spray) -> @location(0) vec4f {
    let st = i.st;
    let r = dot(st, st);
    if r > 1. { discard; }
    let kind = i.attrs.z;
    var a = i.attrs.y;
    var c = vec3f(1.18, 1.21, 1.23);
    if kind == 1. {
        let p = st * .137 + i.attrs.ww + vec2f(.02, .11) * g.tm;
        let f = noise(p) * .65 + noise(p * 2.7) * .23 + noise(p * 5.7) * .12;
        let rim = r + .84 * (f - .47);
        let n = g.basis * vec3f(st, sqrt(max(0., 1. - r)));
        let lit = dot(n, g.light) * .47 + .139
            + .074 * (i.world.y + .28 * i.world.z) / max(.6, i.attrs.x) - .81 * (f - .5);
        c = mix(vec3f(.287, .325, .639), vec3f(1.276, 1.19, 1.08), sat(lit + .073));
        c += vec3f(.993, .824, .652) * smoothstep(.19, .89, rim) * sat(.77 + dot(n, g.light));
        a *= 1. - smoothstep(.006, 1., rim);
    } else if kind >= 2. {
        a *= sq(1. - r);
        if kind > 2.5 { c = mix(vec3f(.481, .554, .718), vec3f(.963, .935, .957), sat(.42 + st.y + .2 * st.x)); }
    } else {
        a *= 1. - smoothstep(.45, 1., r);
    }
    c *= mix(vec3f(1.), vec3f(.49, .647, .99), g.storm);
    if kind > 2.5 { c += vec3f(.246, .102, .018) * g.dawn * sat(.62 + st.y - st.x); }
    c += g.flash * vec3f(2.23, 1.24, .39) * exp(-length(i.world - g.burst) * .21);
    return vec4f(c, a);
}
