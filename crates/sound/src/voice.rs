//! Голос зверя. Связки дают ноту, горло её красит: чем длиннее труба от лёгких до губ,
//! тем ниже звучат её призвуки. Поэтому маленький пищит, а большой гудит, и подделать это нельзя.
use crate::kit::*;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mouth {
    /// Рта нет: гудит в нос.
    None,
    /// Обычная морда.
    Muzzle,
    /// Зубастая пасть: рычит.
    Fangs,
    /// Широкий плоский рот: квакает.
    Wide,
    Beak,
    Trunk,
}

/// Чем зверь кричит. Считается из его тела.
#[derive(Clone, Copy, Debug)]
pub struct Throat {
    pub kilos: f32,
    /// Длина рта в метрах.
    pub mouth: f32,
    /// Длина шеи в метрах.
    pub neck: f32,
    pub kind: Mouth,
    /// Свой у каждого тела: чуть разная нота и хрипотца.
    pub seed: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cry {
    /// Бормочет про себя.
    Murmur,
    /// Рад: ему прилепили новую часть.
    Glad,
    /// Рык во всю пасть.
    Roar,
    /// Толкнулся.
    Effort,
    /// Тяжело приземлился.
    Oof,
    /// Больно.
    Pain,
    /// Зовёт: две ноты, вторая выше и тянется. Слышно через весь берег.
    Call,
    /// Огрызнулся на выпаде: коротко и зло.
    Snarl,
    /// Испугался: тонко скулит, голос дрожит.
    Fear,
    /// Угрожает: долго и низко, рот почти закрыт.
    Growl,
}

/// Новые дописывайте в конец. По сети ходят только первые восемь (`wire::CRIES`), остальные каждый слышит по настроению зверя.
pub const CRIES: [Cry; 10] = [Cry::Murmur, Cry::Glad, Cry::Roar, Cry::Effort, Cry::Oof, Cry::Pain, Cry::Call, Cry::Snarl, Cry::Fear, Cry::Growl];

/// Как звучит один крик: линии по времени от 0 до 1.
struct Line<'a> {
    long: f32,
    /// Во сколько раз выше обычной ноты.
    note: &'a [(f32, f32)],
    /// Насколько открыт рот.
    open: &'a [(f32, f32)],
    force: &'a [(f32, f32)],
    rough: f32,
    air: f32,
}

impl Throat {
    /// Обычная нота, герцы.
    pub fn note(&self) -> f32 {
        let d = &mut Dice::new(self.seed);
        let base = 640.0 * self.kilos.clamp(0.5, 20_000.0).powf(-0.36);
        let k = match self.kind {
            Mouth::Beak => 2.5,
            Mouth::Trunk => 1.7,
            Mouth::Wide => 0.72,
            Mouth::Fangs => 0.86,
            _ => 1.0,
        };
        (base * k * d.about(1.0, 0.11)).clamp(42.0, 1500.0)
    }

    /// Длина трубы, метры.
    pub fn tube(&self) -> f32 {
        let own = 0.050 * self.kilos.clamp(0.5, 20_000.0).cbrt();
        let k = match self.kind {
            Mouth::Beak => 0.62,
            Mouth::Trunk => 1.9,
            _ => 1.0,
        };
        ((own * 0.70 + self.mouth * 0.28 + self.neck * 0.10) * k).clamp(0.035, 0.95)
    }

    /// Один крик. `take` меняет его немного, чтобы два подряд не совпали.
    pub fn cry(&self, what: Cry, take: u64) -> Wave {
        let mut d = Dice::new(self.seed ^ (take + 1).wrapping_mul(0xA24B_AED4_963E_E407) ^ (what as u64) << 40);
        // большие делают всё медленнее
        let slow = (self.kilos.clamp(1.0, 4000.0) / 60.0).powf(0.13);
        let stray = |d: &mut Dice, x: f32| x * d.about(1.0, 0.07);
        let mut w = vec![];
        let want = match what {
            Cry::Murmur => {
                let up = stray(&mut d, 1.10);
                let long = stray(&mut d, 0.42) * slow;
                self.sing(&mut w, &mut d, 0.0, Line { long, note: &[(0.0, 0.88), (0.4, up), (1.0, 0.82)], open: &[(0.0, 0.05), (0.45, 0.20), (1.0, 0.04)], force: &[(0.0, 0.0), (0.25, 0.8), (0.7, 0.6), (1.0, 0.0)], rough: 0.18, air: 0.35 });
                if take % 2 == 1 {
                    let long = stray(&mut d, 0.26) * slow;
                    self.sing(&mut w, &mut d, 0.50 * slow, Line { long, note: &[(0.0, 1.0), (1.0, 0.78)], open: &[(0.0, 0.05), (0.4, 0.14), (1.0, 0.03)], force: &[(0.0, 0.0), (0.3, 0.6), (1.0, 0.0)], rough: 0.15, air: 0.4 });
                }
                0.070
            }
            Cry::Glad => {
                let n = 2 + (take % 2) as usize;
                let mut at = 0.0;
                for i in 0..n {
                    let last = i + 1 == n;
                    let top = stray(&mut d, 1.32 + 0.22 * i as f32);
                    let long = stray(&mut d, if last { 0.26 } else { 0.13 }) * slow;
                    self.sing(&mut w, &mut d, at, Line { long, note: &[(0.0, top * 0.74), (0.55, top), (1.0, top * if last { 1.10 } else { 0.92 })], open: &[(0.0, 0.10), (0.5, 0.62), (1.0, 0.18)], force: &[(0.0, 0.0), (0.22, 1.0), (0.7, 0.8), (1.0, 0.0)], rough: 0.04, air: 0.14 });
                    at += long + 0.055 * slow;
                }
                0.075
            }
            Cry::Roar => {
                let long = stray(&mut d, 1.15) * slow;
                let top = stray(&mut d, 1.42);
                self.sing(&mut w, &mut d, 0.0, Line { long, note: &[(0.0, 0.80), (0.16, top), (0.55, top * 0.90), (1.0, 0.58)], open: &[(0.0, 0.10), (0.20, 1.0), (0.65, 0.85), (1.0, 0.15)], force: &[(0.0, 0.0), (0.09, 0.85), (0.25, 1.0), (0.65, 0.72), (1.0, 0.0)], rough: 0.85, air: 0.40 });
                // скалы отвечают
                let dry = w.clone();
                for (at, much, f) in [(0.095, 0.12, 1500.0), (0.21, 0.085, 1100.0), (0.38, 0.05, 800.0)] {
                    let mut s = Sieve::default();
                    let dull: Wave = dry.iter().map(|x| s.pass(*x, f, 0.6).low).collect();
                    mix(&mut w, &dull, at, much);
                }
                0.21
            }
            Cry::Effort => {
                let long = stray(&mut d, 0.15) * slow;
                self.sing(&mut w, &mut d, 0.0, Line { long, note: &[(0.0, 1.05), (0.3, 1.30), (1.0, 0.95)], open: &[(0.0, 0.10), (0.4, 0.42), (1.0, 0.2)], force: &[(0.0, 0.0), (0.18, 1.0), (1.0, 0.0)], rough: 0.25, air: 0.75 });
                0.095
            }
            Cry::Oof => {
                let long = stray(&mut d, 0.24) * slow;
                self.sing(&mut w, &mut d, 0.0, Line { long, note: &[(0.0, 1.15), (1.0, 0.62)], open: &[(0.0, 0.45), (1.0, 0.12)], force: &[(0.0, 0.0), (0.07, 1.0), (0.4, 0.55), (1.0, 0.0)], rough: 0.35, air: 1.0 });
                0.075
            }
            Cry::Pain => {
                let long = stray(&mut d, 0.30) * slow;
                let top = stray(&mut d, 2.05);
                self.sing(&mut w, &mut d, 0.0, Line { long, note: &[(0.0, 1.2), (0.13, top), (0.5, top * 0.80), (1.0, 1.0)], open: &[(0.0, 0.2), (0.15, 0.95), (1.0, 0.2)], force: &[(0.0, 0.0), (0.06, 1.0), (0.45, 0.75), (1.0, 0.0)], rough: 0.45, air: 0.30 });
                0.14
            }
            Cry::Call => {
                let top = stray(&mut d, 1.55);
                let long = stray(&mut d, 0.20) * slow;
                self.sing(&mut w, &mut d, 0.0, Line { long, note: &[(0.0, 0.92), (0.5, 1.18), (1.0, 1.02)], open: &[(0.0, 0.08), (0.5, 0.45), (1.0, 0.15)], force: &[(0.0, 0.0), (0.25, 0.8), (0.7, 0.6), (1.0, 0.0)], rough: 0.10, air: 0.20 });
                let at = long + 0.07 * slow;
                let long = stray(&mut d, 0.48) * slow;
                // то вопрос, то ответ: конец идёт вверх или вниз
                let end = if take % 2 == 0 { top * 1.06 } else { top * 0.72 };
                self.sing(&mut w, &mut d, at, Line { long, note: &[(0.0, 1.0), (0.3, top), (0.7, top * 0.96), (1.0, end)], open: &[(0.0, 0.10), (0.3, 0.80), (0.75, 0.65), (1.0, 0.15)], force: &[(0.0, 0.0), (0.15, 1.0), (0.7, 0.8), (1.0, 0.0)], rough: 0.12, air: 0.18 });
                0.13
            }
            Cry::Snarl => {
                let long = stray(&mut d, 0.30) * slow;
                let top = stray(&mut d, 1.30);
                self.sing(&mut w, &mut d, 0.0, Line { long, note: &[(0.0, 0.95), (0.2, top), (1.0, 0.80)], open: &[(0.0, 0.15), (0.25, 0.75), (1.0, 0.20)], force: &[(0.0, 0.0), (0.10, 1.0), (0.5, 0.75), (1.0, 0.0)], rough: 0.80, air: 0.50 });
                0.13
            }
            Cry::Fear => {
                let n = 2 + (take % 2) as usize;
                let mut at = 0.0;
                for i in 0..n {
                    let top = stray(&mut d, 1.95 - 0.16 * i as f32);
                    let long = stray(&mut d, if i + 1 == n { 0.34 } else { 0.17 }) * slow;
                    // дрожит мелко, как от холода
                    let s = d.within(0.09, 0.13);
                    self.sing(&mut w, &mut d, at, Line { long, note: &[(0.0, top * 0.86), (0.18, top), (0.32, top * (1.0 - s)), (0.46, top), (0.60, top * (0.97 - s)), (0.74, top * 0.94), (1.0, top * 0.72)], open: &[(0.0, 0.06), (0.3, 0.30), (1.0, 0.08)], force: &[(0.0, 0.0), (0.15, 1.0), (0.32, 0.70), (0.46, 0.95), (0.60, 0.60), (0.74, 0.70), (1.0, 0.0)], rough: 0.08, air: 0.42 });
                    at += long + 0.06 * slow;
                }
                0.090
            }
            Cry::Growl => {
                let long = stray(&mut d, 1.05) * slow;
                let low = stray(&mut d, 0.70);
                self.sing(&mut w, &mut d, 0.0, Line { long, note: &[(0.0, low * 0.92), (0.35, low * 1.10), (0.75, low), (1.0, low * 0.85)], open: &[(0.0, 0.05), (0.4, 0.20), (0.8, 0.14), (1.0, 0.05)], force: &[(0.0, 0.0), (0.18, 0.75), (0.45, 1.0), (0.80, 0.80), (1.0, 0.0)], rough: 1.0, air: 0.45 });
                0.095
            }
        };
        finish(w, want)
    }

    fn sing(&self, out: &mut Wave, d: &mut Dice, at: f32, l: Line) {
        // вдвое чаще обычного: резкие смыкания связок иначе дают лишний свист
        const FINE: f32 = RATE * 2.0;
        let own = Dice::new(self.seed ^ 77).unit();
        let base = self.note();
        let tube = self.tube();
        let (mut rough, mut air) = (l.rough, l.air);
        let mut soft = 0.0; // 0 связки хлопают резко, 1 почти чистый тон
        let mut pulse = 0.0; // квакает отдельными толчками
        let mut trill = 0.0;
        match self.kind {
            Mouth::Fangs => rough = (rough * 1.25 + 0.06).min(1.0),
            Mouth::Beak => {
                soft = 0.55;
                trill = 0.045;
                air *= 0.7;
            }
            Mouth::Wide => pulse = 0.75,
            Mouth::Trunk => {
                rough *= 0.55;
                air *= 0.6;
            }
            Mouth::None => air *= 0.6,
            Mouth::Muzzle => {}
        }
        rough *= 0.8 + 0.4 * own;
        let open_most = if self.kind == Mouth::None { 0.06 } else { 1.0 };
        let n = (l.long * FINE) as usize;
        let mut fine = Vec::with_capacity(n);
        let mut p = 0.0f32; // место внутри одного толчка связок
        let (mut beat, mut wobble, mut last) = (0u32, 0.0f32, 0.0f32);
        let mut drift = 0.0f32;
        let mut pipe = Pipe::new(tube, FINE, if self.kind == Mouth::Trunk { 1.0 } else { 0.0 });
        let mut lip = 0.0f32;
        let mut hush = Sieve::default();
        let mut growl_p = 0.0f32;
        let growl = d.within(24.0, 34.0) * (60.0 / self.kilos.clamp(6.0, 900.0)).powf(0.10);
        let trill_hz = d.within(19.0, 27.0);
        let beat_hz = d.within(17.0, 24.0) * (60.0 / self.kilos.clamp(6.0, 900.0)).powf(0.12);
        let mut most = 0.0f32;
        for i in 0..n {
            let t = i as f32 / FINE;
            let k = t / l.long;
            let force = path(l.force, k);
            let open = path(l.open, k) * open_most;
            drift += (d.hiss() - drift * 0.4) * 0.0009;
            let sway = 1.0 + drift * 0.35 + trill * open * (t * trill_hz * TAU).sin();
            let f = base * path(l.note, k) * sway * (1.0 + wobble);
            p += f / FINE;
            if p >= 1.0 {
                p -= 1.0;
                beat += 1;
                // каждый толчок чуть не такой, как прошлый; у хрипа через один слабее
                wobble = d.bell() * (0.004 + 0.035 * rough);
                last = 1.0 - rough * (0.42 * (beat % 2) as f32 + 0.30 * d.unit());
            }
            if beat == 0 {
                last = 1.0;
            }
            // поток воздуха: открылись плавно, сомкнулись резко
            let shut = 0.62 - 0.12 * force;
            let flap = if p < shut {
                let x = p / shut;
                (PI * x).sin() * (0.35 + 0.65 * x) - 3.0 * hump(x, 1.0, 0.095 + 0.25 * soft)
            } else {
                -3.0 * (-(p - shut) / (0.050 + 0.10 * soft)).exp() * (1.0 - soft)
            };
            let tone = flap * (1.0 - soft) + soft * ((p * TAU).sin() + 0.35 * (p * 2.0 * TAU).sin() + 0.12 * (p * 3.0 * TAU).sin());
            growl_p += growl * (1.0 + 0.25 * drift) / FINE;
            let shake = 1.0 - rough * 0.55 * (0.5 + 0.5 * (growl_p * TAU).sin()).powi(2);
            let knock = 1.0 - pulse * (1.0 - (0.5 + 0.5 * (t * beat_hz * TAU).sin()).powi(3));
            let breath = hush.pass(d.hiss(), 1400.0, 0.5);
            let gate = 0.45 + 0.55 * if p < shut { (PI * p / shut).sin() } else { 0.0 };
            let noise = (breath.mid + 0.25 * breath.high) * air * (0.30 + 0.5 * rough) * gate;
            let mut x = (tone * last * shake + noise) * force * knock;
            x = pipe.pass(x, open);
            // губы излучают верх лучше низа
            let bright = x - 0.86 * lip;
            lip = x;
            let x = x * 0.10 + bright;
            most = most.max(x.abs());
            fine.push(x);
        }
        // вниз до обычной частоты: сначала убрать всё, что выше
        let (mut a, mut b, mut c) = (Bell::default(), Bell::default(), Sieve::default());
        let mut w = Vec::with_capacity(n / 2);
        for (i, x) in fine.iter().enumerate() {
            let y = b.low(a.low(*x, 13_500.0, FINE), 13_500.0, FINE);
            if i % 2 == 0 {
                let k = i as f32 / n as f32;
                let open = path(l.open, k) * open_most;
                w.push(c.pass(y, 900.0 + 9000.0 * open.powf(1.3), 0.6).low);
            }
        }
        let k = 1.0 / most.max(1e-6);
        // голос сидит в груди: чуть низа от тела
        let mut chest = Sieve::default();
        let deep = 340.0 / (4.0 * tube) * 0.45;
        for x in &mut w {
            *x = (*x + 0.4 * chest.pass(*x, deep, 1.2).mid) * k;
        }
        mix(out, &w, at, 1.0);
    }
}

/// Горло: труба из колечек по четыре миллиметра. Волна бежит по ней туда и обратно и отражается
/// там, где труба меняет ширину. Призвуки получаются сами, как у настоящего горла.
struct Pipe {
    /// Волны к губам и обратно к связкам.
    out: Vec<f32>,
    back: Vec<f32>,
    /// Отражение на границах колечек.
    bend: Vec<f32>,
    wide: Vec<f32>,
    /// Раструб, как у хобота.
    flare: f32,
    tick: u32,
    dull: f32,
    lips: f32,
}

impl Pipe {
    fn new(long: f32, rate: f32, flare: f32) -> Pipe {
        let n = ((long * rate / 340.0) as usize).max(8);
        Pipe { out: vec![0.0; n], back: vec![0.0; n], bend: vec![0.0; n], wide: vec![1.0; n], flare, tick: 0, dull: 0.0, lips: 0.0 }
    }

    fn shape(&mut self, open: f32) {
        let n = self.wide.len();
        for (i, a) in self.wide.iter_mut().enumerate() {
            let k = i as f32 / (n - 1) as f32;
            // над связками узко, глотка пошире, а рот и губы раскрываются вместе с пастью
            let throat = 0.35 + 0.65 * smooth(0.0, 0.18, k) - 0.30 * hump(k, 0.52, 0.16);
            let mouth = 0.55 + 2.6 * open;
            let lips = 0.10 + 3.2 * open;
            let jaws = throat + (mouth - throat) * smooth(0.45, 0.80, k);
            let own = jaws + (lips - jaws) * smooth(0.86, 1.0, k);
            let horn = 0.35 + 0.5 * k + (1.5 + 3.0 * open) * k.powi(6);
            *a = own + (horn - own) * self.flare;
        }
        for i in 1..n {
            self.bend[i] = (self.wide[i - 1] - self.wide[i]) / (self.wide[i - 1] + self.wide[i]);
        }
    }

    fn pass(&mut self, x: f32, open: f32) -> f32 {
        if self.tick % 64 == 0 {
            self.shape(open);
        }
        self.tick += 1;
        let n = self.out.len();
        // стенки мягкие: верх гаснет быстрее
        const KEEP: f32 = 0.9985;
        self.dull += (self.back[0] - self.dull) * 0.62;
        let first = x + self.dull * 0.72;
        // у губ часть волны уходит наружу, и чем шире рот, тем больше
        let end = self.out[n - 1];
        self.lips += (end - self.lips) * (0.55 - 0.25 * open);
        let last = -self.lips * (0.90 - 0.22 * open);
        let mut prev = self.out[0];
        self.out[0] = first;
        for i in 1..n {
            let (r, l, k) = (prev, self.back[i], self.bend[i]);
            let w = k * (r + l);
            prev = self.out[i];
            self.out[i] = (r - w) * KEEP;
            self.back[i - 1] = (l + w) * KEEP;
        }
        self.back[n - 1] = last;
        end + last
    }
}

/// Срезает верх перед тем, как выбросить каждый второй отсчёт.
#[derive(Clone, Copy, Default)]
struct Bell {
    y1: f32,
    y2: f32,
    x1: f32,
    x2: f32,
}

impl Bell {
    fn low(&mut self, x: f32, f: f32, rate: f32) -> f32 {
        let w = (PI * f / rate).tan();
        let k = 1.0 / (1.0 + w * std::f32::consts::SQRT_2 + w * w);
        let y = w * w * k * (x + 2.0 * self.x1 + self.x2) - 2.0 * (w * w - 1.0) * k * self.y1 - (1.0 - w * std::f32::consts::SQRT_2 + w * w) * k * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}
