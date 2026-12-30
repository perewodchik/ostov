//! Инструменты: случай, шум, фильтры, звенящие тела, пузыри и отделка.
use std::f32::consts::{PI, TAU};

pub const RATE: f32 = 44_100.0;
pub type Wave = Vec<f32>;

pub fn len(secs: f32) -> usize {
    (secs * RATE) as usize
}

pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Горб вокруг `mid` шириной `wide`.
pub fn hump(x: f32, mid: f32, wide: f32) -> f32 {
    (-((x - mid) / wide).powi(2)).exp()
}

/// Ломаная через точки (x, y), сглаженная.
pub fn path(points: &[(f32, f32)], x: f32) -> f32 {
    for p in points.windows(2) {
        if x < p[1].0 {
            return p[0].1 + (p[1].1 - p[0].1) * smooth(p[0].0, p[1].0, x);
        }
    }
    points.last().map_or(0.0, |p| p.1)
}

/// Случай, одинаковый на всех компьютерах.
#[derive(Clone)]
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Dice {
        Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03)
    }
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// От 0 до 1.
    pub fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn within(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.unit()
    }
    /// Белый шум: от -1 до 1.
    pub fn hiss(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }
    /// Колокол вокруг нуля с разбросом 1.
    pub fn bell(&mut self) -> f32 {
        (0..6).map(|_| self.hiss()).sum::<f32>() * 0.707
    }
    /// Вокруг `mid` с разбросом в октавах: так в природе разбросаны размеры и высоты.
    pub fn about(&mut self, mid: f32, octaves: f32) -> f32 {
        mid * 2f32.powf(self.bell() * octaves)
    }
}

/// Фильтр, частоту которого можно двигать на ходу без щелчков.
#[derive(Clone, Copy, Default)]
pub struct Sieve {
    a: f32,
    b: f32,
}

pub struct Bands {
    pub low: f32,
    pub mid: f32,
    pub high: f32,
}

impl Sieve {
    pub fn pass(&mut self, x: f32, f: f32, q: f32) -> Bands {
        let g = (PI * f.clamp(5.0, RATE * 0.46) / RATE).tan();
        let k = 1.0 / q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let v3 = x - self.b;
        let v1 = a1 * self.a + g * a1 * v3;
        let v2 = self.b + g * v1;
        self.a = 2.0 * v1 - self.a;
        self.b = 2.0 * v2 - self.b;
        Bands { low: v2, mid: v1 * k, high: x - k * v1 - v2 }
    }
}

/// Розовый шум: в каждой октаве поровну, как в ветре и прибое.
#[derive(Clone, Default)]
pub struct Pink([f32; 7]);

impl Pink {
    pub fn next(&mut self, d: &mut Dice) -> f32 {
        let w = d.hiss();
        let b = &mut self.0;
        for (i, (k, g)) in [(0.99886, 0.0555179), (0.99332, 0.0750759), (0.96900, 0.1538520), (0.86650, 0.3104856), (0.55000, 0.5329522), (-0.7616, -0.0168980)].into_iter().enumerate() {
            b[i] = k * b[i] + w * g;
        }
        let sum = b[..6].iter().sum::<f32>() + b[6] + w * 0.5362;
        b[6] = w * 0.115926;
        sum * 0.22
    }
}

/// Прибавляет значение, а если звук короче, удлиняет его.
fn put(w: &mut Wave, i: usize, x: f32) {
    if i >= w.len() {
        w.resize(i + 1, 0.0);
    }
    w[i] += x;
}

pub fn mix(w: &mut Wave, from: &[f32], at: f32, much: f32) {
    let n = len(at);
    for (i, x) in from.iter().enumerate() {
        put(w, n + i, x * much);
    }
}

/// Полоса шума от `lo` до `hi` герц: быстро нарастает за `rise` и затухает за `fall` секунд.
#[allow(clippy::too_many_arguments)]
pub fn burst(w: &mut Wave, d: &mut Dice, at: f32, lo: f32, hi: f32, rise: f32, fall: f32, amp: f32) {
    swell(w, d, at, rise + fall * 5.0, |t| {
        let up = (t / rise.max(0.0004)).min(1.0);
        (lo, hi, amp * up * up * (3.0 - 2.0 * up) * (-(t - rise).max(0.0) / fall).exp())
    });
}

/// Шум, у которого края полосы и сила меняются как угодно.
pub fn swell(w: &mut Wave, d: &mut Dice, at: f32, secs: f32, f: impl Fn(f32) -> (f32, f32, f32)) {
    let (mut a, mut b, mut c) = (Sieve::default(), Sieve::default(), Sieve::default());
    let from = len(at);
    for i in 0..len(secs) {
        let t = i as f32 / RATE;
        let (lo, hi, amp) = f(t);
        let x = a.pass(d.hiss(), lo, 0.7).high;
        let x = b.pass(x, hi, 0.7).low;
        let x = c.pass(x, hi * 1.15, 0.6).low;
        let edge = ((secs - t) / 0.006).min(1.0);
        put(w, from + i, x * amp * edge);
    }
}

/// Звон: одна нота твёрдого тела, `fall` секунд до затухания в 2,7 раза. `slide`: во сколько раз уходит высота.
pub fn ring(w: &mut Wave, at: f32, f: f32, fall: f32, amp: f32, slide: f32, phase: f32) {
    let from = len(at);
    let mut p = phase;
    for i in 0..len(fall * 7.5) {
        let t = i as f32 / RATE;
        let e = (-t / fall).exp();
        p += TAU * f * (1.0 + (slide - 1.0) * (1.0 - e)) / RATE;
        let rise = (t / (0.35 / f).min(0.0015)).min(1.0);
        put(w, from + i, p.sin() * e * amp * rise);
    }
}

/// Пузырь воздуха в воде радиусом `r` метров: высота по Миннарту, всплывая, он повышает тон.
pub fn bubble(w: &mut Wave, at: f32, r: f32, amp: f32, rise: f32) {
    let f0 = 3.0 / r;
    let damp = 0.13 / r + 0.0072 * r.powf(-1.5);
    let from = len(at);
    let mut p = 0.0;
    for i in 0..len((6.5 / damp).min(0.4)) {
        let t = i as f32 / RATE;
        p += TAU * f0 * (1.0 + rise * damp * t) / RATE;
        put(w, from + i, p.sin() * (-damp * t).exp() * amp * (t * f0 * 1.5).min(1.0));
    }
}

/// Насколько громко это уху: самые громкие 60 мс, низ и самый верх весят меньше.
pub fn loud(w: &[f32]) -> f32 {
    let n = len(0.06).min(w.len().max(1));
    let (mut a, mut b) = (Sieve::default(), Sieve::default());
    let mut sum = 0.0f64;
    let mut best = 0.0f64;
    let heard: Vec<f32> = w.iter().map(|x| {
        let bands = a.pass(*x, 180.0, 0.6);
        let y = bands.high + bands.mid * 0.35;
        b.pass(y, 9000.0, 0.7).low
    }).collect();
    for i in 0..heard.len() {
        sum += (heard[i] * heard[i]) as f64;
        if i >= n {
            sum -= (heard[i - n] * heard[i - n]) as f64;
        }
        best = best.max(sum);
    }
    (best / n as f64).sqrt() as f32
}

pub fn peak(w: &[f32]) -> f32 {
    w.iter().fold(0.0, |a, x| a.max(x.abs()))
}

/// Мягко прижимает всё, что выше `top`: без хруста.
pub fn tame(w: &mut [f32], top: f32) {
    let knee = top * 0.6;
    for x in w {
        let a = x.abs();
        if a > knee {
            *x = x.signum() * (knee + (top - knee) * ((a - knee) / (top - knee)).tanh());
        }
    }
}

/// Отделка: без постоянного сдвига, без щелчка в начале и в конце, нужной громкости.
pub fn finish(mut w: Wave, want: f32) -> Wave {
    let level = |w: &mut Wave| {
        let mut s = Sieve::default();
        for x in w.iter_mut() {
            *x = s.pass(*x, 32.0, 0.7).high;
        }
    };
    level(&mut w);
    let k = want / loud(&w).max(1e-6);
    for x in w.iter_mut() {
        *x *= k;
    }
    // голос острый только с одной стороны: прижатый, он уходит от середины, и его надо вернуть
    tame(&mut w, 0.85);
    level(&mut w);
    let top = peak(&w);
    if top > 0.89 {
        for x in w.iter_mut() {
            *x *= 0.89 / top;
        }
    }
    let top = peak(&w);
    while w.last().is_some_and(|x| x.abs() < top * 0.0006) {
        w.pop();
    }
    let n = w.len();
    let (a, b) = (len(0.0008), len(0.012).min(n / 4));
    for i in 0..a.min(n) {
        w[i] *= i as f32 / a as f32;
    }
    for i in 0..b {
        w[n - 1 - i] *= smooth(0.0, 1.0, i as f32 / b as f32);
    }
    w
}

/// Кладёт звук на кольцо: что не поместилось до конца, продолжается с начала.
pub fn wrap(ring: &mut Wave, from: &[f32], at: f32, much: f32) {
    let n = ring.len();
    let a = len(at);
    for (i, x) in from.iter().enumerate() {
        ring[(a + i) % n] += x * much;
    }
}

/// Делает из ровного шума кольцо: хвост длиной `over` перетекает в начало.
pub fn close(mut w: Wave, over: f32) -> Wave {
    let k = len(over);
    let n = w.len() - k;
    for i in 0..k {
        let t = i as f32 / k as f32 * PI * 0.5;
        w[i] = w[i] * t.sin() + w[n + i] * t.cos();
    }
    w.truncate(n);
    w
}
