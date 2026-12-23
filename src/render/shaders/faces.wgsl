// Yüzler ve giysiler tamamen yerel koordinattan (Q) boyanır; doku dosyası yoktur.
var<private> Q: vec3f;
var<private> k: i32;
var<private> who: i32;
var<private> slot: i32;
var<private> mood: i32;
var<private> tone: f32;

const RED = vec3f(.954, .117, .174);
const NAVY = vec3f(.126, .157, .292);
const CREAM = vec3f(1., .94, .76);
const WHITE = vec3f(1.);

fn pal(i: i32) -> vec3f { return g.palette[slot + i].rgb; }
/// Noktanın doğru parçasına uzaklığı.
fn bar(p: vec2f, a: vec2f, b: vec2f) -> f32 {
    let d = b - a;
    return length(p - a - d * sat(dot(p - a, d) / dot(d, d)));
}

/// Kalın çizgili klasik yüz (gunner ... brim).
fn classic_face(p: vec2f, base: vec3f) -> vec3f {
    var c = base;
    let q = vec2f(abs(p.x), p.y);
    let mayor = who == 4;
    let scared = mood == 2;
    let squint = mood == 3;
    let side = sign(p.x);
    let e = q - vec2f(.136, -.057);
    let brow = select(.077, .104, scared);
    let slant = select(-.015, .025, who == 5 || mayor || who == 3);
    if bar(q, vec2f(.082, brow - slant), vec2f(.207, brow + slant - .016 * side)) < .016 { c = INK; }
    if squint {
        if abs(abs(e.y) - (.038 - .47 * e.x)) < .018 && abs(e.x) < .074 { c = INK; }
    } else if mood == 5 {
        if abs(e.y + .02 - 2. * sq(e.x)) < .015 && abs(e.x) < .07 { c = INK; }
    } else if scared || who == 6 {
        let r = length(e);
        if r < .092 { c = INK; }
        if r < .071 { c = WHITE; }
        if length(e + vec2f(.025 * side, -.013)) < .028 { c = INK; }
    } else {
        let y = e.y + .019 * side * e.x;
        if (length(e * vec2f(1., .64)) < .039 && y < .014) || bar(e, vec2f(-.067, .006), vec2f(.067, .016)) < .014 { c = INK; }
    }
    if squint {
        let r = length((p + vec2f(0., .268)) * vec2f(.72, 1.));
        if r < .073 { c = INK; }
        if r < .055 && abs(p.y + .268) > .009 && pmod(q.x + .026, .059) > .012 { c = vec3f(.99); }
    } else if scared || who == 5 {
        let talk = select(0., .026 * cos(g.sec * 32.), mayor);
        let d = (p + vec2f(0., .273)) * vec2f(select(1.04, .67, mayor), 1.);
        let r = select(.08, .04, who == 5) + talk;
        if length(d) < r { c = INK; }
        if length(d) < r * .86 && length(d - vec2f(0., -.039)) < r * .57 { c = vec3f(.88, .24, .31); }
    } else {
        let h = p.y + select(.222, .267, mayor || who == 10) - .179 * p.x;
        if who == 3 || who == 8 || who == 9 {
            if q.x < .067 && abs(h + 2.7 * sq(q.x)) < .015 { c = INK; }
        } else {
            if q.x < .107 && h < .014 && h > 3.8 * sq(p.x) - .049 { c = INK; }
            if q.x < .068 && h < -.003 && h > 3.8 * sq(p.x) - .029 { c = WHITE; }
        }
    }
    if mayor || who == 5 || who == 10 {
        let d = q - vec2f(.076, -.169);
        let must = length(vec2f(d.x * .61, d.y + .25 * d.x + .018 * sin(q.x * 20.)));
        if must < select(.036, .043, mayor) {
            c = INK + vec3f(.112, .051, .035) * smoothstep(.72, .88, fract(q.x * 28.));
        }
    }
    if (mayor || who == 8) && scared && p.x > .241 {
        // Ter damlası.
        let d = p - vec2f(.302, .019 + .046 * sin(g.sec * 8.));
        let r = length(d * vec2f(1., .58)) + .24 * d.y;
        if r < .047 { c = INK; }
        if r < .036 { c = vec3f(.34, .79, 1.); }
        if length(d - vec2f(-.008, -.019)) < .012 { c = WHITE; }
    }
    return c;
}

/// Kendi paletini kullanan yüz (curl, knit, swept, plain).
fn bean_face(p: vec2f, base: vec3f) -> vec3f {
    var c = base;
    let side = sign(p.x);
    let q = vec2f(abs(p.x), p.y);
    let eye = pal(7);
    let lips = pal(8);
    let e = q - vec2f(.148, -.014);
    let worried = mood == 2 || mood == 6;
    let slope = select(select(.19, .43, mood == 4), -.38, worried);
    if bar(e, vec2f(-.076, .125 - .076 * slope), vec2f(.074, .125 + .074 * slope)) < .015 { c = eye; }
    if mood == 5 || mood == 3 {
        if abs(select(e.y, abs(e.y), mood == 3) - .018 + .46 * e.x) < .014 && abs(e.x) < .07 { c = eye; }
    } else {
        let d = length(e * vec2f(1., .91));
        if worried || who == 14 || who == 15 {
            if d < .094 { c = eye; }
            if d < .071 { c = WHITE; }
        }
        let pupil = e + vec2f(.011 * side, .008);
        if length(pupil * vec2f(1., .78)) < .047 { c = eye; }
        if length(pupil - vec2f(-.009 * side, .024)) < .014 { c = WHITE; }
        if mood == 4 || (!worried && who != 16) {
            let y = e.y - .018 - slope * e.x;
            if y > 0. && d < .103 { c = pal(1); }
            if abs(y) < .014 && abs(e.x) < .093 { c = eye; }
        }
    }
    if who == 14 {
        let r = length((p + vec2f(0., .079)) * vec2f(.8, 1.));
        if r < .032 { c = lips; }
        if r < .021 { c = vec3f(.93, .52, .27); }
        let freckle = vec2f(pmod(q.x - .007, .038) - .019, q.y + .108 + .011 * cos(85. * q.x));
        if length(freckle) < .009 && abs(q.x - .268) < .054 { c = vec3f(.71, .248, .126); }
    }
    if who == 15 && bar(p, vec2f(.005, -.044), vec2f(-.013, -.106)) < .009 { c = lips; }
    if mood == 2 || mood == 3 {
        if length((p + vec2f(0., .199)) * vec2f(1., .84)) < .061 { c = lips; }
    } else if mood == 1 || mood == 5 {
        let y = p.y + .17 - .065 * p.x;
        if who == 14 {
            if abs(y + .044 - 4. * q.x * q.x) < .013 && q.x < .108 { c = lips; }
        } else {
            if q.x < .143 && y < .014 && y > 4.65 * q.x * q.x - .084 { c = lips; }
            if y < -.009 && y > 4.65 * q.x * q.x - .059 { c = WHITE; }
        }
    } else if q.x < .087 && abs(p.y + .195 + select(0., 3., mood == 6) * q.x * q.x) < .012 {
        c = lips;
    }
    return c;
}

/// Kayakçı (gözlüklü), misafir ve kürklü.
fn winter_face(p: vec2f, base: vec3f) -> vec3f {
    var c = base;
    let q = vec2f(abs(p.x), p.y);
    let side = select(1., -1., p.x < 0.);
    let e = sign(p.x);
    let skier = who == 0;
    let scared = mood == 2;
    if skier {
        let o = q - vec2f(.141, -.04);
        let d = length(o * vec2f(.89, 1.));
        if d < .139 { c = INK; }
        if d < .12 { c = vec3f(.996, .603, .122) + .227 * o.y; }
        if d < .103 { c = INK; }
        if d < .091 {
            c = mix(vec3f(.259, .795, .961), vec3f(.117, .392, .682), sat(.42 + o.y * 5.));
            c += .23 * smoothstep(-.05, .05, -o.y);
            let sh = o.x * side - .44 * o.y + .016 * sin(4. * g.tm);
            if abs(sh + .043) < .019 || abs(sh + .001) < .007 { c += vec3f(.396, .416, .33); }
        }
        if abs(p.x) < .035 && abs(p.y - .008) < .024 { c = INK; }
        if d < .106 { c += .55 * exp(-sq((o.x * side - .46 * o.y - g.glint) / .039)); }
    }
    let d = q - vec2f(.14, -.053);
    let brow = select(.073, .111, skier) + select(0., .034, scared);
    if bar(q, vec2f(.076, brow - .018), vec2f(.208, brow + .018 * e)) < .016 { c = INK; }
    if scared {
        let r = length(d);
        if r < .09 { c = INK; }
        if r < .066 { c = WHITE; }
        if length(d + vec2f(.017, .002)) < .027 { c = INK; }
        if length((p + vec2f(.015, .254)) * vec2f(1., .88)) < .096 { c = INK; }
        if length((p + vec2f(.015, .275)) * vec2f(1., 1.4)) < .059 { c = vec3f(.94, .31, .397); }
    } else {
        let y = d.y - .015 * d.x;
        if (length(d * vec2f(1., .6)) < .038 && y < .014) || bar(d, vec2f(-.065, .006), vec2f(.068, .015)) < .014 { c = INK; }
        if skier {
            let smile = p.y + .232 - .18 * p.x;
            if abs(p.x) < .133 && smile < .019 && smile > 2.8 * p.x * p.x - .066 { c = INK; }
            if length(p - vec2f(-.13, -.253)) < .026 { c = INK; }
            if abs(p.x) < .102 && smile < -.002 && smile > 2.8 * p.x * p.x - .042 { c = WHITE; }
            if length(p - vec2f(.126, -.202)) < .023 { c = INK; }
        } else {
            if abs(p.y + .243 - .89 * sq(p.x)) < .014 && abs(p.x) < .077 { c = INK; }
            if who == 2 && length((q - vec2f(.079, -.162)) * vec2f(.65, 1.)) < .043 { c = vec3f(.289, .173, .147); }
        }
    }
    if q.x > .255 && q.x < .335 && abs(q.y + .138 + .77 * pmod(q.x, .032)) < .012 { c *= .82; }
    return c;
}

fn face() -> vec3f {
    let p = Q.xy * vec2f(.51, .47);
    var c = mix(pal(1), vec3f(.788, .786, .922), smoothstep(.27, .31, p.y + .043 * p.x));
    c = mix(c, pal(6), .46 * exp(-sq((abs(p.x) - .285) * 11.) - sq((p.y + .132) * 19.)));
    if who == 0 {
        // Gözlük kayışı bütün başı dolanır.
        let y = abs(p.y + .044);
        if y < .077 { c = INK; }
        if y < .048 { c = vec3f(.196, .242, .337); }
        if y < .012 { c = vec3f(.996, .642, .156); }
    }
    if Q.z <= .05 { return c; }
    if who >= 13 { return bean_face(p, c); }
    if who >= 3 { return classic_face(p, c); }
    return winter_face(p, c);
}

fn classic_clothes() -> vec3f {
    let coal = vec3f(.123, .125, .246);
    let blue = vec3f(.194, .62, .919);
    let milk = vec3f(1., .964, .886);
    let red = vec3f(.959, .109, .145);
    var c = vec3f(.641, .244, .735);
    switch who {
        case 3: { c = vec3f(.047, .543, .538); }
        case 4: { c = blue; }
        case 5: { c = coal; }
        case 6, 7: { c = milk; }
        case 8: { c = red; }
        case 9: { c = vec3f(.974, .57, .058); }
        case 10: { c = vec3f(.05, .655, .568); }
        default: {}
    }
    if k == 5 {
        if who == 4 {
            c = mix(blue, milk, smoothstep(.04, .08, sin(39. * Q.x + 3. * Q.z)));
            if Q.y < .084 || abs(Q.y - .89 + .46 * abs(Q.x)) < .029 { c = coal; }
        } else {
            if Q.y < .129 { c = coal; }
            if who == 5 || who == 6 {
                if Q.y > .38 + 2.01 * abs(Q.x) && Q.z > 0. { c = select(milk, coal, who == 6); }
                if abs(Q.x) < .032 && Q.y > .45 { c = red; }
            }
            if who == 3 && abs(Q.x) > .188 { c = vec3f(.18, .216, .349); }
            if who == 3 && abs(abs(Q.x) - .21) < .008 && fract(Q.y * 13.) > .28 { c = GOLD; }
            if Q.y > .83 && who >= 9 { c = milk; }
            if who == 7 && abs(Q.x) < .175 && abs(Q.y - .35) < .136 { c = vec3f(.774, .834, .948); }
        }
        if who >= 9 { c *= 1. + .065 * sin(44. * Q.x) * sin(44. * Q.y) + .046 * cos(22. * Q.y); }
        if abs(Q.y - .108) < .006 && fract(Q.x * 24.) > .29 { c = milk; }
        if Q.z > 0. {
            if abs(Q.x) < .015 { c = coal; }
            if length(vec2f(Q.x - .049, pmod(Q.y + .014, .211) - .105)) < .032 { c = GOLD; }
            if abs(abs(Q.x) - .212) < .083 && abs(Q.y - .392) < .015 { c = INK; }
        }
    } else if k == 6 {
        switch who {
            case 3: {
                c = vec3f(.411, .147, .084) + .048 * sin(atan2(Q.x, Q.z) * 18.);
                if Q.z > .42 { c = vec3f(.324, .114, .068); }
                if abs(Q.y - .29) < .012 { c = GOLD; }
            }
            case 4: { c = mix(blue, milk, step(0., sin(38. * Q.x + 3. * Q.y))); }
            case 7: { c = milk + .031 * sin(81. * Q.x); }
            case 9: { c = vec3f(.758, .342, .101); }
            case 10: { c = select(coal, vec3f(.88, .514, .119), Q.y < .269); }
            case 11: { if Q.y < .34 { c = coal; } }
            case 12: { c = red + .06 * sin(Q.y * 86.); }
            default: {}
        }
    } else if k == 7 {
        c = milk;
        switch who {
            case 3: { c = vec3f(.976, .698, .373); }
            case 4: { if length(Q) < .84 && abs(Q.y - .21) < .018 { c = blue; } }
            case 9: { c = vec3f(.353, .135, .081); }
            case 10: { c = coal; }
            case 11: { c = vec3f(.418, .163, .505); }
            default: {}
        }
    }
    return c;
}

fn bean_clothes() -> vec3f {
    var base = pal(2);
    let trim = pal(3);
    if k == 6 {
        if who == 14 { return pal(5) * (.7 + .3 * smoothstep(.03, .07, abs(sin(atan2(Q.x, Q.z) * 9.)))); }
        return pal(4) + vec3f(.24, .16, .13) * smoothstep(.15, .43, Q.y) * smoothstep(.13, .5, Q.z);
    }
    if k == 7 {
        var c = pal(5) + .16 * smoothstep(.05, .4, Q.x);
        let tag = abs(Q.x + .161);
        if tag < .06 && Q.z > .27 { c = select(vec3f(1., .94, .76), INK, tag > .045); }
        if abs(Q.y - .288) < .005 { c += .25; }
        return c;
    }
    if who == 13 {
        if Q.z > 0. {
            let d = Q.xy - vec2f(0., .701);
            if length(d) < .145 { base = vec3f(1., .92, .74); }
            if length(d) < .124 && abs(d.y + .031) > .012 && abs(d.y + .081) > .008 { base = trim; }
        }
        if Q.y < .122 { base *= .54; }
        if Q.y > .87 && abs(Q.x) > .21 { base = vec3f(1., .89, .69); }
    } else if who == 14 {
        base = mix(base, trim, step(0., sin(29. * Q.y)));
    } else if who == 15 {
        if abs(Q.x + .68 * (Q.y - .88)) < .061 { base = vec3f(.98, .874, .691); }
        let sash = abs(Q.x - .52 * (Q.y - .55));
        if sash < .102 { base = select(INK, trim, sash < .079); }
        if Q.y < .175 { base = vec3f(.708, .255, .128); }
        if Q.y < .15 && abs(Q.x) < .084 && Q.z > 0. { base = trim; }
    }
    if who == 16 && (Q.y < .122 || Q.y > .9) { base = trim; }
    return base;
}

fn winter_clothes() -> vec3f {
    let skier = who == 0;
    var c = INK;
    if k == 5 {
        c = select(select(vec3f(.44, .239, .687), vec3f(.063, .689, .63), who == 1), RED, skier);
        let y = Q.y - .44 * abs(Q.x);
        if skier {
            if y > .517 { c = NAVY; }
            if abs(y - .546) < .051 || abs(y - .409) < .014 { c = CREAM; }
        } else if Q.y > .58 + .8 * abs(Q.x) { c = CREAM; }
        if Q.z > 0. && abs(Q.x) < .014 { c = INK; }
        if Q.y < .199 { c = NAVY; }
        if Q.y < .056 { c = RED; }
        if Q.z > 0. && abs(Q.x) < .092 && abs(Q.y - .13) < .056 { c = GOLD; }
        if Q.z > 0. && abs(Q.x) < .053 && abs(Q.y - .13) < .032 { c = INK; }
        if Q.y > .859 { c = vec3f(1., .58, .075); }
        if Q.z > 0. && length(vec2f(Q.x - .17, Q.y - .72)) < .057 { c = GOLD; }
        if skier && abs(Q.x) < .224 && Q.y > .282 && Q.y < .815 {
            // Yarış numarası: 77.
            var b = vec2f(abs(Q.x), Q.y - .552);
            c = select(CREAM, RED, max(b.x / .217, abs(b.y) / .256) > .946);
            if abs(b.y) > .201 && abs(b.y) < .22 { c = RED; }
            b.x = pmod(Q.x + .17, .17) - .085;
            if bar(b, vec2f(-.047, .096), vec2f(.048, .096)) < .024 || bar(b, vec2f(.048, .096), vec2f(-.028, -.107)) < .024 { c = NAVY; }
        }
    } else if k == 6 {
        c = select(NAVY, RED, skier);
        if length(Q) > .82 { c = CREAM; }
        if Q.y > .4 && Q.y < .439 { c = CREAM; }
    } else {
        c = NAVY;
        if abs(Q.y - .257) < .038 { c = CREAM; }
        if abs(Q.y - .257) < .012 { c = RED; }
        if Q.z > .43 && abs(Q.x) < .079 {
            c = select(RED, CREAM, abs(Q.x) < .017 || abs(Q.y - .251) < .013);
        }
        if who == 2 { c = vec3f(.391, .191, .136) + .04 * sin(44. * Q.x + 18. * Q.z); }
        if skier && abs(Q.y - .219) < .009 && fract(atan2(Q.x, Q.z) * 10.) > .31 { c = GOLD; }
    }
    return c;
}

fn clothes() -> vec3f {
    // Taranmış saç: misafir, patron, garson, sürücü.
    if k == 6 && (who == 1 || who == 5 || who == 6 || who == 8) {
        let left = who == 1 || who == 5;
        let c = select(vec3f(.23, .127, .144), vec3f(.963, .466, .102), who == 1);
        let strand = Q.y + .44 * sq(Q.x + select(.24, -.24, left));
        let shine = 1. - smoothstep(.004, .012, min(abs(strand - .416), abs(strand - .452)));
        return c + vec3f(.236, .15, .074) * shine * smoothstep(.21, .335, Q.z);
    }
    if who >= 13 { return bean_clothes(); }
    if who >= 3 { return classic_clothes(); }
    return winter_clothes();
}
