//! PCG64 (XSL-RR) ve SeedSequence. NumPy'nin `default_rng(tohum)` dizisini birebir verir;
//! böylece aynı tohum her makinede aynı kar tanesini, aynı ağacı üretir.

const MULT: u128 = 0x2360_ED05_1FC6_5DA4_4385_DF64_9FCC_F645;

#[derive(Clone, Debug)]
pub struct Rng {
    state: u128,
    inc: u128,
    half: Option<u32>,
}

impl Rng {
    pub fn new(seed: u32) -> Self {
        let mut hash = 0x43b0_d7e5u32;
        let mut hashmix = |mut x: u32| {
            x ^= hash;
            hash = hash.wrapping_mul(0x931e_8875);
            x = x.wrapping_mul(hash);
            x ^ (x >> 16)
        };
        let mut pool = [hashmix(seed), hashmix(0), hashmix(0), hashmix(0)];
        for src in 0..4 {
            for dst in 0..4 {
                if src != dst {
                    let y = hashmix(pool[src]);
                    let r = 0xca01_f9ddu32.wrapping_mul(pool[dst]).wrapping_sub(0x4973_f715u32.wrapping_mul(y));
                    pool[dst] = r ^ (r >> 16);
                }
            }
        }
        let mut hash = 0x8b51_f9ddu32;
        let words: [u64; 8] = std::array::from_fn(|i| {
            let mut x = pool[i % 4] ^ hash;
            hash = hash.wrapping_mul(0x58f3_8ded);
            x = x.wrapping_mul(hash);
            (x ^ (x >> 16)) as u64
        });
        let long = |i: usize| (words[2 * i] | (words[2 * i + 1] << 32)) as u128;
        let inc = (((long(2) << 64) | long(3)) << 1) | 1;
        let mut rng = Self { state: 0, inc, half: None };
        rng.step();
        rng.state = rng.state.wrapping_add((long(0) << 64) | long(1));
        rng.step();
        rng
    }
    fn step(&mut self) {
        self.state = self.state.wrapping_mul(MULT).wrapping_add(self.inc);
    }
    pub fn next_u64(&mut self) -> u64 {
        self.step();
        let s = self.state;
        ((s >> 64) as u64 ^ s as u64).rotate_right((s >> 122) as u32)
    }
    pub fn random(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn random_f32(&mut self) -> f32 {
        let x = self.half.take().unwrap_or_else(|| {
            let x = self.next_u64();
            self.half = Some((x >> 32) as u32);
            x as u32
        });
        (x >> 8) as f32 / 16_777_216.0
    }
    pub fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.random()
    }
    /// Box-Muller ile standart normal sayı.
    pub fn normal(&mut self) -> f64 {
        let r = (-2.0 * (1.0 - self.random()).ln()).sqrt();
        r * (2.0 * std::f64::consts::PI * self.random()).cos()
    }
}
