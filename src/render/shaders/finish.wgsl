@group(1) @binding(0) var source: texture_2d<f32>;
@group(1) @binding(1) var lin: sampler;

fn src(uv: vec2f, lod: f32) -> vec4f { return textureSampleLevel(source, lin, vec2f(uv.x, 1. - uv.y), lod); }

const SPIN = mat2x2f(-.73737, .67549, -.67549, -.73737);

@fragment fn fs_finish(i: Full) -> @location(0) vec4f {
    let uv = i.uv;
    let texel = 1. / g.size;
    let center = src(uv, 0.);
    var c = center.rgb;
    // Alan derinliği: odak uzaklığından sapma kadar disk bulanıklığı.
    let R = g.blur * min(.02, .0063 * abs(1. - g.focus / max(.02, center.a)));
    let bokeh = vec2f(1.777778, 1.) * R;
    var r = vec2f(.761, .649);
    if R > .00056 {
        var sum = 1.;
        for (var j = 0; j < 16; j++) {
            r = SPIN * r;
            let o = r * sqrt((f32(j) + .5) / 16.) * bokeh;
            let val = src(uv + o, max(0., log2(R / texel.y * .41 + .01)));
            let w = mix(.055, 1., smoothstep(.85, .98, val.a / center.a)) * (1. + dot(val.rgb, val.rgb) * .8);
            c += val.rgb * w;
            sum += w;
        }
        c /= sum;
    }
    // Kısa menzilli örtme; uzak siluetlerin çevresinde koyu hale bırakmaz.
    let depth = center.a;
    if depth < 68. {
        var occ = 0.;
        for (var j = 0; j < 12; j++) {
            r = SPIN * r;
            let off = r * texel * exp2(g.mip_offset) * (3. + f32(j) * 1.47);
            let dz = depth - src(uv + off, 0.).a;
            let radius = depth * g.lens * length(off) * 2.;
            occ += smoothstep(.31, 1.84, dz / radius) * (1. - smoothstep(.105, .61, dz));
        }
        c *= 1. - vec3f(.34, .306, .225) * occ / 12.;
    }
    var bloom = vec3f(0.);
    for (var j = 2; j <= 7; j++) {
        let glow = src(uv, f32(j) + g.mip_offset).rgb;
        bloom += max(vec3f(0.), glow - .877) * .057;
        bloom += vec3f(1., .46, .103) * max(0., glow.r - 1.25) * .169;
    }
    c += bloom * vec3f(1., .945, .862);
    let d = ray(uv);
    let l = length(d - g.light);
    c += GOLD * (.122 * exp(-l * 5.) + .093 * exp(-abs(d.y - g.light.y) * 98. - l * 4.));
    if g.dawn > .5 && center.a > 3. {
        var shafts = 0.;
        let ls = transpose(g.basis) * g.light;
        let shift = normalize(ls.xy) * vec2f(.195, .109);
        for (var j = 1; j <= 12; j++) {
            let mask = src(uv + shift * (f32(j) / 12.), 3. + g.mip_offset);
            shafts += smoothstep(.81, 1.045, mask.r) * smoothstep(14., 55., mask.a);
        }
        c += vec3f(1., .71, .387) * shafts * .009 * smoothstep(3., 19., center.a) * smoothstep(-.52, .62, -ls.z);
    }
    c += g.flash * GOLD * .047;
    c += g.dawn * vec3f(1., .456, .117) * .115 * exp(-abs(d.y - .05) * 4.);
    // Ton eğrisi, köşe karartma, film greni.
    c = (c - .43) * 1.063 + .429;
    c += vec3f(.014, .019, .042) * (1. - smoothstep(.11, .42, c.r));
    c = min(c, vec3f(.891)) + .126 * (1. - exp(-max(c - .891, vec3f(0.)) * 7.98));
    let m = (uv - .5) * vec2f(1.24, 1.);
    c *= 1. - .33 * pow(dot(m, m), 1.52);
    c += (hash(vec2f(i.pos.x, g.size.y - i.pos.y) + fract(g.tm) * 111.) - .5) * .014;
    return vec4f(c, 1.) * g.weight;
}

/// Alan ortalamasıyla küçültme.
@fragment fn fs_resolve(i: Full) -> @location(0) vec4f {
    let k = g.size / g.out_size;
    let lo = floor(i.pos.xy) * k;
    let hi = lo + k;
    var sum = vec3f(0.);
    for (var y = i32(floor(lo.y)); f32(y) < hi.y - 1e-3; y++) {
        for (var x = i32(floor(lo.x)); f32(x) < hi.x - 1e-3; x++) {
            let w = min(hi, vec2f(f32(x), f32(y)) + 1.) - max(lo, vec2f(f32(x), f32(y)));
            sum += clamp(textureLoad(source, vec2i(x, y), 0).rgb, vec3f(0.), vec3f(1.)) * w.x * w.y;
        }
    }
    return vec4f(sum / (k.x * k.y), 1.);
}
