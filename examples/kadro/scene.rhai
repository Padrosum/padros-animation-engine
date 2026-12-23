// Aynı plan, aynı yürüyüş, üç oyuncu. "variants" her biri için ayrı çıktı üretir; oyuncu m.hero'dur.

fn scene() {
    let cues = [[3.52, "chime"]];
    for j in 0..10 { cues.push([j / 2.2, "step"]); }
    #{
        length: 4.5,
        variants: [preset("dew"), preset("pip"), preset("ren")],
        cues: cues,
        shots: [#{
            name: "clearing",
            light: "dawn",
            shadow: [[0, 0, 0], 17],
            sd: 0.29,
            keys: [
                [0, [-0.7, 2.4, 6.8], [-3, 1.8, 0], 52],
                [2.3, [2.75, 1.94, 5.55], [0.12, 1.92, 1.8], 56, -2],
                [4.6, [5.98, 2.45, 6.53], [3.36, 2.37, 3.54], 49, 1],
            ],
        }],
    }
}

fn world(m) {
    m.terrain(linspace(-70, 70, 100), linspace(-65, 45, 95),
        |x, z| max(-z - 3.0, 0.0) * (0.15 + 0.07 * sin(x * 0.48 + z * 0.2)));
    let r = rng(7);
    for i in 0..70 {
        let x = r.range(-24, 20);
        let z = r.range(-21, -5);
        m.pine([x, -0.1, z], r.range(4, 13), i);
    }
    let near = [[-6, -1, 6], [-3, -4, 4], [1, -3, 6], [5, -1, 7], [8, 1, 6], [-6, 4, 4]];
    for (p, i) in near {
        m.pine([p[0], 0, p[1]], p[2], i);
        m.bank([p[0], 0.05, p[1]], [1.6, 0.64, 1.3]);
    }
}

fn animate(m, t) {
    let head = m.walk(t, #{
        from: [-3.55, 0, 0], yaw: 1.1, stride: 0.81, cadence: 2.2,
        turn: turn(t, 1.46, 2.71, -0.18, -0.56),
        nod: 0.056 * sin(6 * t),
        wave: gesture(t, 2.8, 4.52),
        expression: if t > 1.36 && t < 1.46 { "blink" } else { "smile" },
    });
    m.snow(t);
    m.breath(head, t);
}
