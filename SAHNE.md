# Sahne yazmak

`scene.rhai` üç işlev tanımlar. Rhai, JavaScript'e benzeyen küçük bir betik dilidir. Tam örnekler: [ilk-kar](examples/ilk-kar/scene.rhai), [kadro](examples/kadro/scene.rhai).

```rust
fn scene() {
    #{
        length: 4.5,
        cast: ["pip"],
        cues: [[1.0, "step"], [3.1, "chime"]],
        shots: [#{
            name: "yol", start: 0, light: "dawn", shadow: [[0, 0, 0], 18],
            keys: [
                // zaman, göz, hedef, dikey açı, yatış (isteğe bağlı)
                [0,   [-1, 2, 7],  [-3, 1.8, 0],    55],
                [4.5, [6, 2.4, 7], [3.7, 2, 2.6],   53, -2],
            ],
        }],
    }
}

fn world(m) {                       // bir kez çalışır
    let a = linspace(-40, 40, 65);
    m.terrain(a, a, |x, z| 0);
    for i in 0..7 { m.pine([i * 3 - 10, 0, -4], 6, i); }
}

fn animate(m, t) {                  // her kare için, t saniye
    let head = m.walk(t, #{ who: "pip", from: [-3, 0, 0], yaw: 1.2, stride: 0.7, wave: gesture(t, 2.5, 4) });
    m.breath(head, t);
    m.snow(t);
}
```

**Ölçüler.** Bir birim yaklaşık bir kafa genişliği. +Y yukarı; `yaw: 0` iken karakter +Z'ye bakar. Nesne açıları radyan, kamera açısı ve yatışı derece, zaman saniye. Konum yerine `[x, y, z]` ya da `vec(x, y, z)` yazılır; hesap için `vec` gerekir.

**`animate` yalnız `t`'ye bağlı olmalı.** Kareler paralel ve sırasız hesaplanır. Rastgelelik için sabit tohumlu `rng(7)` kullan.

**Sabitler.** Üst düzeydeki `const DROP = 5.1;` işlevlerin içinde `global::DROP` diye okunur.

## `scene()` alanları

`length`, `shots` zorunlu. `cast` ölçülecek oyuncular; `variants` aynı sahneyi her oyuncuyla ayrı üretir (oyuncu `m.hero`). `audio_start` kayıttaki başlangıç saniyesi, `music` 0-1+, `signs` en çok üç tabela yazısı (malzeme 37, 50, 51).

`cues` sesleri: `step chime pass ski wind click thump crack rumble`.

Plan: `name`, `start`, `keys`, `light` (`dawn noon dusk night alpine`), `shadow: [merkez, yarı genişlik]`, `sd` (yumuşatma, sn), `fast` / `rush` (fazladan hareket bulanıklığı, `[[baş, son]]`), `rim` (0 kenar ışığını kapatır). Hareketin kesmede durmaması için anahtarları planın en az `4 × sd` dışına taşır.

## Oyuncular

Hazırlar: `dew pip ren skier guest fur gunner mayor owner waiter baker driver flat bowler brim`.

```rust
let jo = character(#{ name: "Jo", style: "knit", skin: "#ffe1c1", body: "#327971", clothes: "#ffe487",
                      hat: "#ea632d", ratio: 1.07, band: [1.03, 1.11], expression: "smile" });
let moss = preset("dew").change(#{ name: "Moss", body: "#36715a" });
```

Renkler: `skin body clothes hair hat cheek eyes mouth`. Kendi renklerini kullanan stiller `plain curl knit swept`; ötekilerin giysisi sabittir. İfadeler: `neutral smile surprised squint determined blink sad`.

| Çağrı | Seçenekler |
|---|---|
| `m.walk(t, #{..})` | `who from yaw stride cadence running wave turn nod id expression` |
| `m.pose(t, #{..})` | `who at yaw turn nod lean bank bob hands feet id expression` |

İkisi de kafayı döndürür: `head.pos`, `head.rot`, `head.at(x, y, z)`. Aynı karakter iki kez varsa farklı `id` ver. `hands: [(), [1, 2, 0]]` sol eli serbest bırakır. Özel adım yolu: `feet: steps(t * 2, #{ at: |j, d| vec(0.17 * d, 0.2 * j, 0.65 * j), heading: |j| 0 })`.

## Dünya ve efektler

| | |
|---|---|
| Mekân | `terrain(xler, zler, \|x, z\| y)` `pine(yer, boy, evre)` `bank(yer, boyut)` `house(yer, #{w, h, tone, shop})` → baca ağzı, `tower(yer)` `bridge(yer)` `lantern(yer)` `bell(yer, atkılı)` `frost(yer, boy)` |
| Şekil | `ball(yer, boyut, malzeme, #{rot, tone})` `cube(..)` `rod(a, b, kalınlık, malzeme)` `shape(yer, yarıçaplar, yükseklikler, malzeme, #{rot, tone, n, depth})` `slab(sıra, yer, boyut, dönüş)` |
| Hava | `snow(t)` `snow(t, adet, alan)` `breath(kafa, t)` `smoke(yer, t, boy)` `powder(yer, yaş 0-1, boy)` `emit(yer, yarıçap, saydamlık, tür 0-3, tohum)` |
| Işık | `flash(yer, güç)` `glint(x)` `user(0-7, değer)` |
| Okuma | `m.eye` `m.shot` `m.hero` |
| Hesap | `rot tilt roll ease lerp sat turn gesture linspace rng(tohum).range(a, b) unit length` |

Sık kullanılan malzemeler: 8 kol/bacak, 20 arazi, 22 kabuk, 23 iğne, 24 kar, 25 kaya, 31 krem, 32 kırmızı, 35 lacivert, 38 tuğla, 44 ahşap, 46 sıcak ışık, 48 pirinç, 49 su, 73 buz.

## WGSL kancaları

`scene.wgsl` varsa iki işlevi de tanımlamalı. `deform` araziyi büker, `paint` 20 ve üstü malzemeleri boyar. `g.user[0].x` ... `g.user[1].w` değerleri `m.user(i, x)` ile gelir; `noise`, `sat`, `sq`, `hash` hazırdır.

```wgsl
fn deform(p: ptr<function, vec3f>, n: ptr<function, vec3f>) { (*p).y += .3 * sin((*p).x * 2.); }
fn paint(col: ptr<function, vec3f>, k: i32, p: vec3f, n: vec3f, nl: f32, a: f32, grit: f32) {
    if k == 20 { *col *= vec3f(1., .8, .8); }
}
```

## Rust'tan kullanmak

Betik yerine `pae::scene::Story` özelliğini uygulayıp `Scene` kurabilirsin; `render::Renderer`, `export::render` ve `checks::check` CLI ile aynı işi yapar.
