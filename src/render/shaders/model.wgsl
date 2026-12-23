struct Model {
    @builtin(position) pos: vec4f,
    @location(0) p: vec3f,
    @location(1) n: vec3f,
    @location(2) q: vec3f,
    @location(3) @interpolate(flat) kind: i32,
    @location(4) @interpolate(flat) seed: f32,
}
@vertex fn vs_model(@location(0) pos: vec3f, @location(1) nrm: vec3f, @location(2) uv: vec3f,
                    @location(3) kind: f32, @location(4) seed: f32) -> Model {
    var p = pos;
    var n = nrm;
    if i32(kind) == 20 { deform(&p, &n); }
    return Model(g.vp * vec4f(p, 1.), p, n, uv, i32(kind), seed);
}

fn shadow(map: texture_depth_2d, u: vec4f, spread: f32, bias: f32) -> f32 {
    let p = vec3f(.5 + .5 * u.x, .5 - .5 * u.y, u.z - bias);
    if any(abs(p.xy - .5) > vec2f(.498)) { return 1.; }
    var c = 0.;
    for (var i = -1; i <= 1; i++) {
        for (var j = -1; j <= 1; j++) {
            c += textureSampleCompareLevel(map, compare, p.xy + vec2f(f32(i), f32(j)) * spread, p.z);
        }
    }
    return mix(c / 9., 1., smoothstep(.425, .497, max(abs(p.x - .5), abs(p.y - .5))));
}

/// Yüzeyin ışıkla ilişkisi; hem boyama hem ölçüm maskesi kullanır.
struct Light { nv: f32, nl: f32, sweep: f32 }
fn light_at(n: vec3f, V: vec3f) -> Light {
    // Yan ışık, kamera dik baksa da yüzün üzerinde geniş kalır.
    let side = g.light - V * dot(g.light, V);
    return Light(sat(dot(n, V)), dot(n, g.light), dot(n, normalize(side + vec3f(0., .001, 0.))));
}

fn setup(i: Model) {
    Q = i.q;
    k = i.kind;
    tone = i.seed;
    let body = k >= 4 && k <= 7;
    slot = select(0, 9 * i32(i.seed), body || k == 17);
    who = select(i32(i.seed), i32(g.palette[slot].x), body);
    mood = i32(g.palette[slot].y);
}

fn character(n: vec3f, l: Light, dist: f32, high: f32, rim: f32, edge_col: vec3f) -> vec3f {
    var col = INK;
    if k == 4 {
        col = face();
        let key = smoothstep(-.49, .32, l.sweep + .05);
        let shade = mix(vec3f(.368, .364, .562), vec3f(.432, .302, .459), g.dawn);
        let warm = mix(vec3f(1.09, 1.016, .93), vec3f(1.19, .996, .76), g.dawn);
        let band = smoothstep(.11, .47, Q.y + .04 * Q.x + .05 * Q.z);
        col *= mix(shade, warm, key) * mix(vec3f(1.), vec3f(.698, .682, .831), band);
        col += vec3f(.079, .081, .123) * sat(-n.y) * col;
        return mix(col, INK, 1. - smoothstep(.042, .104, l.nv + .034 * Q.y));
    }
    if k <= 7 {
        col = clothes() * mix(vec3f(.48, .462, .677), vec3f(1.16, 1.057, .981), smoothstep(-.63, .43, l.sweep));
        let stitch = sin(163. * Q.y) * cos(152. * Q.x + 44. * Q.z);
        col *= 1. + .037 * stitch * (1. - smoothstep(3., 10., dist));
        if k == 5 {
            col *= 1. - .25 * smoothstep(.73, 1.03, Q.y);
            if Q.y > .998 { col = INK; }
        }
        return col;
    }
    switch k {
        case 8: { col = select(select(vec3f(.153, .136, .273), vec3f(.294, .249, .414), tone < 0.), vec3f(.23, .105, .148), tone == 2.); }
        case 9: {
            col = NAVY;
            if Q.y > .041 {
                col = RED;
                if abs(Q.x) < .012 || abs(Q.z - .871) < .037 || abs(Q.z - .963) < .012 { col = CREAM; }
                if abs(Q.x) > .066 { col = GOLD; }
            }
            col += .68 * high;
        }
        case 10: { col = vec3f(.284, .098, .093); }
        case 11: { col = select(vec3f(.328, .383, .498), vec3f(1., .663, .168), tone > 0.); }
        case 12: { col = select(vec3f(1., .542, .034), CREAM, pmod(abs(Q.z), .27) < .048); }
        case 13: { col = vec3f(1., .985, .919); }
        case 14: { col = mix(vec3f(.896, .492, .159), vec3f(1., .798, .38), sat(.51 + l.nl * .51)); }
        case 15: { col = vec3f(.921, .219, .306); }
        case 16: { col = RED + .056 * sin(Q.y * 84.); }
        case 17: { col = pal(4); }
        default: {}
    }
    return col * (.83 + .216 * l.nl) + .21 * high * GOLD + .12 * rim * edge_col;
}

fn props(P: vec3f, n: vec3f, l: Light, sh: f32, a: f32, grit: f32, high: f32, letter: f32) -> vec3f {
    let nl = l.nl;
    var col = INK;
    if k < 40 {
        switch k {
            case 30: { col = vec3f(1., .465, .577); }
            case 31: { col = CREAM; }
            case 32: { col = vec3f(.613, .107, .232); }
            case 34: {
                col = mix(vec3f(.135, .167, .355), vec3f(.902, .492, .239), sat(.39 - Q.y * .36));
                if abs(Q.z) > .91 - .27 * sq(Q.y * .52) { col = RED; }
                col += .15 * smoothstep(.42, .6, fract((P.y + P.z) * .67));
            }
            case 35: { col = NAVY; }
            case 36: { col = select(CREAM, RED, tone == 0.); }
            case 37: { col = mix(NAVY, CREAM, letter); }
            case 38: {
                var tile = vec2f(P.x + P.z, P.y) * vec2f(1.58, 3.98);
                tile.x += .5 * pmod(floor(tile.y), 2.);
                let r = abs(fract(tile) - .5);
                col = mix(vec3f(.667, .139, .161), vec3f(.966, .367, .225), hash(floor(tile)));
                col = mix(col, vec3f(.985, .716, .577), smoothstep(.445, .489, max(r.x, r.y)));
            }
            case 39: {
                col = select(vec3f(.682, .196, .146), vec3f(.197, .136, .214), Q.y > .565);
                if abs(Q.y - .61) < .024 { col = GOLD; }
            }
            default: {}
        }
        col *= mix(vec3f(.353, .319, .562), vec3f(1.31, 1.12, .927), (.085 + .915 * smoothstep(-.12, .68, nl)) * sh);
        return col + .036 * grit + .18 * high * sh;
    }
    let wood = mix(vec3f(.39, .163, .119), vec3f(.817, .48, .253),
        .3 + .36 * tone + .27 * a + .07 * sin(46. * (P.y + P.x * .08 + P.z * .16)));
    // Kendi ışığını taşıyan malzemeler genel ışıklandırmayı atlar.
    var lit = true;
    var gritty = true;
    switch k {
        case 41: { return mix(vec3f(.067, .115, .246), vec3f(.204, .374, .563), Q.x); }
        case 42: { return vec3f(1.12, 1.16, 1.19); }
        case 44: {
            var grain = P.y + .083 * P.z + .02 * sin(P.x * 5.) + .047 * a;
            if abs(n.y) > .71 { grain = P.z + .034 * sin(3. * P.x) + .082 * a; }
            col = wood * (.95 + .061 * sin(61. * grain) + .043 * sin(106. * grain));
        }
        case 45: { col = NAVY; }
        case 46: { col = mix(vec3f(.998, .462, .056), vec3f(1.44, 1.198, .596), sat(.58 + Q.y)); lit = false; }
        case 47: { col = mix(vec3f(.83, .324, .193), vec3f(1., .887, .607), tone) * (.96 + .09 * a + .041 * sin(P.y * 14.)); }
        case 48, 65: {
            col = mix(vec3f(.496, .202, .079), vec3f(1.065, .697, .145), smoothstep(-.69, .55, nl));
            if k == 65 && abs(Q.y + .277) > .061 {
                col = mix(vec3f(.035, .044, .084), vec3f(.29, .34, .409), smoothstep(-.55, .93, nl));
                col += .19 * pow(sat(n.y), 8.) + .16 * pow(1. - l.nv, 3.);
            }
            col += .39 * GOLD * smoothstep(.82, .93, n.y) + .93 * high;
            if k == 65 && abs(abs(Q.y + .277) - .063) < .008 { col = INK; }
            if tone == 1. { col *= .73; }
            if l.nv < .173 { col = INK; }
            lit = false;
            gritty = false;
        }
        case 49: { col = mix(vec3f(.049, .278, .475), vec3f(.11, .779, .86), a) + .15 * grit; }
        case 50, 51: { col = mix(select(vec3f(.435, .132, .113), vec3f(.739, .022, .111), k == 50), CREAM, letter); }
        case 52: { col = select(vec3f(2., .57, .026), vec3f(2.66, 1.97, .691), tone == 1.); lit = false; }
        case 53: { col = vec3f(1., .937, .789) + .069 * sin(P.x * 69. + P.y * 26.) + .048 * grit; }
        case 54: { col = RED * vec3f(.917, .85, 1.) + high * .89; }
        case 57: { col = CREAM; }
        case 58: { col = select(select(vec3f(.71, .225, .262), vec3f(.236, .575, .564), tone == 1.), vec3f(.899, .286, .073), tone == 0.); }
        case 59: { col = vec3f(.053, .565, .619); }
        case 60: { col = mix(vec3f(.176, .547, .872), vec3f(.964, 1., 1.), tone * .193 + .126) + .14 * grit; }
        case 61: { col = mix(vec3f(.71, .247, .081), vec3f(1.6, .79, .069), .31 + .27 * cos(12. * g.sec) + .22 * tone); lit = false; }
        case 68: {
            col = mix(vec3f(.56, .722, .95), vec3f(1.03, 1.028, 1.), smoothstep(-.49, .86, nl)) + .09 * grit;
            if tone == 1. { col *= .91 + .084 * smoothstep(1.52, 3.67, Q.y); }
            lit = false;
        }
        case 69: { col = mix(vec3f(.48, .74, .98), vec3f(1.13, 1.14, 1.12), smoothstep(-.2, .82, nl)) + .2 * grit; lit = false; }
        case 70: { col = mix(vec3f(.122, .16, .29), vec3f(.39, .42, .55), .45 + .32 * sin(P.y * 8. + a * .5) + .28 * a); }
        case 71: { col = mix(vec3f(.32, .54, .79), vec3f(.93, .975, 1.03), smoothstep(.19, .6, Q.y)) + .09 * grit; lit = false; }
        case 72: { col = select(vec3f(1.89, 1.63, .98), vec3f(1.8, .114, .044), tone == 0.); lit = false; }
        case 73: { col = mix(vec3f(.361, .597, .89), vec3f(1.11, 1.22, 1.27), sat(.63 + nl * .44)) + .23 * high; lit = false; }
        case 74: {
            let rings = length(Q.xy);
            col = mix(vec3f(.969, .678, .376) * (.89 + .11 * cos(rings * 107.)), wood, smoothstep(.132, .156, rings));
        }
        case 75: { col = mix(vec3f(.104, .163, .269), vec3f(.124, .482, .49), .59 + .24 * sin(Q.y * 55.)); }
        default: {}
    }
    if lit {
        col *= mix(vec3f(.378, .339, .529), vec3f(1.17, 1.059, .929), (.22 + .78 * smoothstep(-.15, .62, nl)) * sh);
    }
    if gritty { col += .067 * grit; }
    return col;
}

@fragment fn fs_model(i: Model, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    // Türevler ve mip seçimi dallanmadan önce alınmalı.
    let P = i.p;
    let dx = dpdx(P);
    let dy = -dpdy(P);
    let qx = dpdx(i.q);
    let qy = dpdy(i.q);
    setup(i);
    if k == 3 && front { discard; }
    if k == 54 && tone == 2. && abs(Q.x) < .75 && abs(Q.z) < .33 && Q.y > .19 { discard; }

    let facet = normalize(cross(dx, dy));
    var n = normalize(i.n);
    if k == 20 { n = normalize(mix(facet, i.n, g.normal_blend)); }
    if k == 21 || k == 25 { n = facet; }
    let V = normalize(g.eye - P);
    let dist = length(g.eye - P);
    var l = light_at(n, V);
    let high = pow(sat(dot(normalize(V + g.light), n)), 46.);
    let edge_col = mix(mix(vec3f(.82, .949, 1.22), vec3f(1.38, 1.05, .62), g.dawn), vec3f(.39, .792, 1.52), g.storm);
    let rim = (1. - smoothstep(.08, .38, l.nv)) * smoothstep(-.46, .63, l.nl + .17 * n.y);
    let kicker = smoothstep(.04, .55, -l.sweep + .26 * n.y);
    let line = kicker * (1. - smoothstep(.31 + .078 * g.storm, .47 + .036 * g.storm, l.nv));

    var col = INK;
    var snow_shade = 0.;
    if k >= 4 && k < 20 {
        col = character(n, l, dist, high, rim, edge_col);
    } else if k >= 20 {
        let st = (P.xz + .48 * P.yy) * .027;
        let sx = (dx.xz + .48 * dx.yy) * .027;
        let sy = (dy.xz + .48 * dy.yy) * .027;
        let a = textureSampleGrad(field, wrap, st, sx, sy).r;
        let grit = textureSampleGrad(field, wrap, st * 4.8, sx * 4.8, sy * 4.8).b - .5;
        var sh = 1.;
        if k != 21 && k != 43 {
            sh = shadow(sun_map, g.solar * vec4f(P, 1.), .00041, .00063);
            if k == 20 || k == 40 || k == 41 || k == 44 || k == 24 {
                sh = min(sh, shadow(actor_map, g.local_sun * vec4f(P, 1.), .00156, .00086));
            }
        }
        if k == 20 || k == 24 || k == 40 || k == 43 {
            let cool = mix(vec3f(.378, .349, .748), vec3f(.231, .309, .824), g.dawn);
            let lit = smoothstep(.035, .476 - .224 * g.dawn, l.nl);
            snow_shade = 1. - lit * sh;
            col = mix(cool, mix(vec3f(1.106, 1.011, .888), vec3f(1.21, .913, .69), g.dawn), mix(.044, lit, sh));
            col += .085 * pow(1. - l.nv, 3.) * edge_col + .064 * (a - .5) + .058 * grit;
            if k == 24 { col *= (.85 + .15 * smoothstep(-.14, .55, n.y)) * (.96 + .05 * tone); }
            if k == 20 {
                col += .102 * (a - .5) + .091 * grit;
                let fk = vec2f(.029, .086) * .41;
                let drift = textureSampleGrad(field, wrap, vec2f(P.x + .58 * P.z, P.z) * fk,
                    vec2f(dx.x + .58 * dx.z, dx.z) * fk, vec2f(dy.x + .58 * dy.z, dy.z) * fk).r;
                col -= vec3f(.118, .078, .024) * smoothstep(.48, .84, drift);
                // Kar kristallerinin parıltısı.
                let d = P.xz * 18.;
                let f = fract(d) - .5;
                let gleam = hash(floor(d));
                let glow = pow(max(0., sin(gleam * 436. + g.sec * 3.1 + V.x * 9. + V.z * 4.)), 6.);
                let star = exp(-19. * dot(f, f)) + exp(-min(abs(f.x), abs(f.y)) * 27. - length(f) * 3.);
                if gleam > .88 { col += star * (glow + .08) * .87 * (1. - smoothstep(3., 16., dist)); }
            }
            if k == 40 { col = mix(col, vec3f(.292, .559, .794), .47 + .35 * Q.x); }
            if k == 43 {
                n = normalize(mix(facet, n, .28));
                l.nl = dot(n, g.light);
                col = mix(vec3f(.297, .357, .666), vec3f(1.17, 1.079, .921), smoothstep(-.11, .54, l.nl + .07 * n.y));
                col += .04 * grit + .035 * tone + .14 * edge_col * pow(1. - l.nv, 3.);
            }
        } else if k == 21 || k == 25 {
            let rock = mix(vec3f(.157, .234, .401), vec3f(.465, .54, .67), sat(l.nl + .24));
            let ice = mix(vec3f(.406, .622, .902), vec3f(1.08, 1.04, 1.02), smoothstep(-.21, .66, l.nl));
            col = mix(rock, ice, smoothstep(.42, .54, n.y + .49 * (a - .5) + grit * .38));
            if k == 25 { col = rock * (.65 + .35 * sh); }
        } else if k == 22 {
            col = vec3f(.316, .196, .235) * (.66 + .39 * l.nl);
        } else if k == 23 {
            col = mix(vec3f(.033, .131, .246), vec3f(.085, .462, .421), sat(l.nl + .16) * sh);
        } else {
            var letter = 0.;
            if k == 37 {
                letter = textureSampleGrad(letters, edge, vec2f(Q.z + .5, .5 - Q.y), vec2f(qx.z, -qx.y), vec2f(qy.z, -qy.y)).r;
            } else if k == 50 || k == 51 {
                let uv = vec2f(Q.x + .5, (.5 - Q.y + f32(k - 50)) * .5);
                letter = textureSampleGrad(signs, edge, uv, vec2f(qx.x, -.5 * qx.y), vec2f(qy.x, -.5 * qy.y)).r;
            }
            col = props(P, n, l, sh, a, grit, high, letter);
        }
        paint(&col, k, P, n, l.nl, a, grit);
    }

    // Hava, sıcaklık ve gece.
    var fog = 1. - exp(-mix(.0068, .00153, g.wide) * max(0., dist - 6.));
    if k == 21 { fog = .42 + .36 * smoothstep(90., 275., dist); }
    if k > 20 && k != 24 && k != 43 {
        col *= mix(vec3f(1.), mix(vec3f(.76, .727, .911), vec3f(1.16, .914, .724), smoothstep(-.17, .48, l.nl)), g.dawn);
        col += .046 * (textureSampleGrad(field, wrap, (P.xy + P.zy * .62) * .084,
            (dx.xy + dx.zy * .62) * .084, (dy.xy + dy.zy * .62) * .084).r - .5);
    }
    if k < 20 && k != 3 {
        col *= mix(vec3f(1.), vec3f(1.076, .959, .879), g.dawn);
        col += vec3f(.035, .058, .094) * sat(n.y) * col;
    }
    col *= mix(vec3f(1.), select(vec3f(.249, .363, .647), vec3f(.66, .745, .972), k < 20), g.storm);
    if k == 46 { col += vec3f(1.91, .824, .103) * (.73 + .34 * g.dawn + .41 * g.storm); }
    if k == 72 { col += vec3f(2.42, .77, .1) * select(.53, 1., tone == 1.); }
    if k == 34 {
        col += vec3f(1.14, .55, .084) * (.75 + .19 * g.dawn);
        col += vec3f(.974, .451, .119) * (.16 + .27 * g.dawn + .57 * g.storm) * (.54 + .29 * sin(P.y * 2. + P.x));
    }
    if k == 52 { col += vec3f(1.57, .82, .162); }
    let burst = g.burst - P;
    let spill = g.flash * exp(-length(burst) * .174) * (.79 + .61 * sat(dot(n, burst / max(length(burst), 1e-5))));
    col += vec3f(2.61, 1.22, .243) * spill * select(select(select(1., .66, k < 20), .41, k == 4), .045, k == 3);
    if k >= 4 && k <= 16 {
        let strip = mix(mix(vec3f(1.39, 1.159, .758), vec3f(1.73, 1.051, .419), g.dawn), vec3f(.574, 1.23, 1.84), g.storm);
        let strength = select(select(.87, .63, k == 8), .91 * smoothstep(.081, .16, l.nv), k == 4);
        col = mix(col, strip, g.rim_gain * line * strength);
    }
    var haze = mix(mix(AIR, vec3f(1., .745, .671), g.dawn * .69), vec3f(.157, .261, .489), g.storm);
    haze = mix(haze, mix(vec3f(.614, .645, 1.), vec3f(.214, .245, .521), g.storm), snow_shade * .91);
    col = mix(col, haze, mix(fog, 1. - exp(-.014 * dist), g.storm));
    if k == 20 || k == 24 { col += snow_shade * vec3f(-.044, -.026, .065) * g.dawn; }

    // Ayak tabanlarının temas gölgesi.
    if (k == 20 || k == 31 || k == 44 || k == 68) && n.y > .56 && dist < 140. {
        var occ = 0.;
        for (var j = 0; j < i32(g.pad_count); j++) {
            let a = g.pads[2 * j].xyz;
            let d = g.pads[2 * j + 1].xyz - a;
            var e = P - a;
            if dot(e, e) > 5. { continue; }
            e -= d * sat(dot(e, d) / max(.001, dot(d, d)));
            let r = dot(e, e) + 2. * sq(e.y);
            occ = max(occ, .47 * exp(-r * 71.) + .32 * exp(-r * 10.));
        }
        col *= 1. - vec3f(.98, .891, .61) * occ;
    }
    return vec4f(col, dist);
}

/// Ölçüm maskesi: r oyuncu numarası, g kenar ışığı, b yanağın içi. Parlaklık son kareden okunur.
@fragment fn fs_trace(i: Model, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    setup(i);
    if k == 3 && front { discard; }
    if k != 4 { return vec4f(0.); }
    let l = light_at(normalize(i.n), normalize(g.eye - i.p));
    let cheek = Q.y < -.12 && Q.y > -.86 && l.sweep < -.49 && length(face()) > .6 * length(pal(1));
    return vec4f(g.palette[slot].z / 255., f32(cheek && l.nv > .18 && l.nv < .31), f32(cheek && l.nv > .51 && l.nv < .72), 1.);
}
