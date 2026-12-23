// İlk Kar: bekçi bütün gece fener altında bekler, sabahın ilk karı tam kafasına düşer.
// Zamanlar words.json ile aynı saattir: "düştü," 4.06, "kafasına!" 4.99, "Meğer" 5.52.

const DROP = 5.10;   // karın kafaya değdiği an
const POST = [0.95, 1.95, 0.35];

fn keeper() {
    character(#{
        name: "Bekçi", style: "knit",
        skin: "#ffd9b0", body: "#2f5d62", clothes: "#f3c969", hat: "#c8553d",
        ratio: 1.07, band: [1.03, 1.11], expression: "neutral",
    })
}

fn scene() {
    #{
        length: 7.6,
        cast: [keeper()],
        cues: [[0.0, "wind"], [2.05, "click"], [3.3, "chime"], [global::DROP, "thump"], [6.45, "chime"]],
        shots: [
            #{
                name: "gece", start: 0, light: "night", shadow: [[0, 0, 0], 16], sd: 0.4,
                keys: [
                    [-2.2, [-4.0, 2.8, 9.1], [0.35, 1.9, 0], 48],
                    [5.2, [-0.05, 2.15, 6.25], [0.25, 2.0, 0], 45],
                ],
            },
            #{
                name: "sabah", start: 3.1, light: "dawn", shadow: [[0, 0, 0], 16], sd: 0.35,
                keys: [
                    [3.0, [1.5, 1.5, 6.6], [0.1, 2.75, 0], 50],
                    [4.6, [0.9, 2.0, 5.9], [0.05, 2.75, 0], 47, 1.5],
                    [6.2, [0.45, 2.75, 4.7], [0.05, 2.75, 0], 45],
                    [7.8, [0.2, 2.9, 4.3], [0.05, 2.75, 0], 45],
                ],
            },
        ],
    }
}

fn world(m) {
    m.terrain(linspace(-60, 60, 90), linspace(-60, 40, 80),
        |x, z| max(-z - 5.0, 0.0) * (0.13 + 0.05 * sin(x * 0.4 + z * 0.23)));
    let r = rng(11);
    for i in 0..46 {
        m.pine([r.range(-22, 22), 0.6, r.range(-24, -9)], r.range(5, 12), i);
    }
    m.house([-5.2, 0, -7.5], #{ w: 7, h: 5.4, tone: 0.65 });
    // Fener direği
    let p = global::POST;
    m.rod([p[0], -0.2, p[2]], [p[0], 2.95, p[2]], 0.055, 44);
    m.rod([p[0], 2.9, p[2]], [p[0] - 0.02, 2.9, p[2] + 0.5], 0.04, 44);
    m.lantern([p[0], 2.42, p[2] + 0.5]);
    m.bank([p[0], 0, p[2]], [0.62, 0.26, 0.55]);
    m.bank([-2.6, 0, -1.6], [1.7, 0.6, 1.2]);
    m.bank([3.1, 0, -2.2], [1.9, 0.75, 1.3]);
}

fn animate(m, t) {
    let drop = global::DROP;
    let night = m.shot == "gece";
    let hit = gesture(t, drop, drop + 0.5);
    let look = ease(3.4, 4.1, t) * (1.0 - ease(drop - 0.05, drop + 0.15, t));
    let face = if night { if (t > 1.3 && t < 1.42) || t > 2.5 { "blink" } else { "sad" } }
        else if t < 4.0 { "neutral" }
        else if t < drop { "surprised" }
        else if t < drop + 0.55 { "blink" }
        else if t < 6.0 { "surprised" }
        else { "smile" };
    let head = m.pose(t, #{
        who: keeper(),
        at: [0, 0, 0],
        yaw: if night { -0.12 } else { 0.08 },   // yalnız kesmede döner, ayak kaymaz
        turn: if night { turn(t, 0.6, 1.5, 0.45, -0.35) + turn(t, 2.2, 2.7, 0, 0.35) } else { 0.12 },
        nod: 0.05 * sin(t * 1.7) + 0.3 * ease(2.3, 3.0, t) * (1.0 - ease(3.1, 3.4, t)) - 0.3 * look + 0.34 * hit,
        bob: -0.12 * hit,
        expression: face,
    });

    // Kar topağı düşer, sonra şapkanın üstünde kalır.
    let cap = head.at(0, 0.52, 0);
    if t > 4.0 && t < drop {
        let left = drop - t;
        m.ball(cap + vec(0, 4.2 * left * (0.4 + left), 0), 0.34, 24);
    } else if t >= drop {
        let settle = 1.0 + 0.25 * gesture(t, drop, drop + 0.35);
        m.ball(cap, vec(0.5 * settle, 0.25 / settle, 0.47 * settle), 24, #{ rot: head.rot });
        m.ball(head.at(-0.27, 0.45, 0.12), [0.2, 0.15, 0.24], 24, #{ rot: head.rot });
        m.ball(head.at(0.29, 0.44, 0.08), [0.19, 0.16, 0.25], 24, #{ rot: head.rot });
        m.powder(cap, (t - drop) * 1.5, 1.25);
    }
    if !night { m.snow(t); }
    m.breath(head, t);
}
