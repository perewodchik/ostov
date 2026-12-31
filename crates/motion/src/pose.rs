//! Позы, в которых зверь остаётся: пасётся, лежит, спит, валяется без сил, крадётся, пугает. И короткие жесты.
//!
//! Заготовленных кадров и тут нет. Поза это несколько просьб от 0 до 1, а сколько на неё уйдёт шеи, груди и ног,
//! решает само тело: у кого шея коротка, тот припадает на передние, у кого и ног нет, тот просто опускает голову.
use crate::{RestLimb, Walker, chain};
use creature::form::smooth;
use creature::glam::{Quat, Vec2, Vec3};
use creature::rig::{HEAD, OWN, Rest, SPINE};
use std::f32::consts::{PI, TAU};

/// О чём просят зверя. Всё от 0 до 1, кроме `stoop_y`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ask {
    /// Рот опущен до высоты `stoop_y` над землёй и остаётся там: пасётся, пьёт, ест с куста.
    pub stoop: f32,
    pub stoop_y: f32,
    /// Не усердствует: зад вверх не задирает, а если шеи не хватило, берёт траву там, куда достал.
    pub easy: f32,
    /// Лежит на брюхе.
    pub lie: f32,
    /// Спит: глаза закрыты, дышит глубоко. Ложиться просят отдельно.
    pub sleep: f32,
    /// Без сознания: валится на бок.
    pub limp: f32,
    pub chew: f32,
    /// Крадётся.
    pub crouch: f32,
    /// Пугает: выгнул спину, задрал хвост.
    pub bristle: f32,
}

/// Число, которое приходит к цели без рывка и без перехлёста, с какой бы середины его ни сорвали.
#[derive(Clone, Copy, Debug, Default)]
struct Ease {
    x: f32,
    v: f32,
}

impl Ease {
    /// До цели остаётся двадцатая доля через `4.7 / w` секунд.
    fn go(&mut self, to: f32, w: f32, dt: f32) {
        let (e, fall) = (self.x - to, (-w * dt).exp());
        let c = self.v + w * e;
        self.x = to + (e + c * dt) * fall;
        self.v = (self.v - w * c * dt) * fall;
        if (self.x - to).abs() < 1e-4 && self.v.abs() < 1e-3 {
            (self.x, self.v) = (to, 0.0);
        }
    }
}

/// Что поза и жест добавляют телу в этот миг. Углы в радианах, длины в метрах.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Shape {
    /// Перекат на бок.
    pub roll: f32,
    /// На сколько присело туловище.
    pub low: f32,
    /// Грудь вниз вокруг задних ног.
    pub tip: f32,
    /// Подаётся вперёд.
    pub push: f32,
    /// Шея вверх.
    pub neck: f32,
    /// Спина горбом.
    pub arch: f32,
    /// Морда вниз.
    pub face: f32,
    /// Голова к плечу и вбок.
    pub tilt: f32,
    pub yaw: f32,
    /// Шея сворачивается вбок вся, вместе с головой.
    pub curl: f32,
    /// Хвост вверх, вбок и кольцом вокруг лежачего.
    pub tail: f32,
    pub wag: f32,
    pub wrap: f32,
    /// Подпрыгнул на месте.
    pub hop: f32,
    /// Развернулся в прыжке.
    pub spin: f32,
    pub jaw: f32,
    /// Поднял переднюю ногу.
    pub paw: f32,
    /// Отряхивается: размах волны по телу.
    pub shake: f32,
    /// Раздулся.
    pub puff: f32,
}

impl Shape {
    fn all(&mut self) -> [&mut f32; 19] {
        [&mut self.roll, &mut self.low, &mut self.tip, &mut self.push, &mut self.neck, &mut self.arch, &mut self.face, &mut self.tilt, &mut self.yaw, &mut self.curl, &mut self.tail, &mut self.wag, &mut self.wrap, &mut self.hop, &mut self.spin, &mut self.jaw, &mut self.paw, &mut self.shake, &mut self.puff]
    }

    pub fn plus(mut self, mut o: Shape) -> Shape {
        self.all().into_iter().zip(o.all()).for_each(|(a, b)| *a += *b);
        self
    }

    fn times(mut self, k: f32) -> Shape {
        self.all().into_iter().for_each(|a| *a *= k);
        self
    }
}

/// Что это тело вообще может: считается один раз на тело.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Build {
    /// Как круто шея стоит в покое, рад.
    rise: f32,
    /// Вокруг этого места грудь опускается: бёдра самых задних ног.
    pivot: Vec3,
    /// Стоит на двух: припадать не на что, кланяется весь.
    two: bool,
    /// Насколько грудь может опуститься, рад, и насколько всё тело может присесть, м.
    tip: f32,
    low: f32,
    h: f32,
    /// На бок валится не всякий: плоский просто оседает набок.
    over: f32,
    /// Передние ноги: ими топают.
    paws: [Option<usize>; 2],
    wrap: f32,
    /// Насколько шея длинна против груди: длинная во сне сворачивается к боку, короткая просто лежит.
    curl: f32,
    kilos: f32,
}

impl Build {
    pub fn of(r: &Rest) -> Build {
        let Some(last) = r.nodes.len().checked_sub(1).filter(|_| r.girth.len() == r.nodes.len()) else { return Build::default() };
        let (a, b) = (r.chest as usize, (r.hip.ceil() as usize).min(last));
        let legs: Vec<(usize, &RestLimb)> = r.limbs.iter().enumerate().filter(|(_, l)| l.stand).collect();
        let long = |from: usize, to: usize| r.nodes[from..=to].windows(2).map(|w| w[0].distance(w[1])).sum::<f32>();
        let up = r.nodes[0] - r.nodes[a];
        let h = (legs.iter().map(|l| l.1.hip.y).sum::<f32>() / legs.len().max(1) as f32).max(0.15);
        let clear = r.nodes[a..=b].iter().zip(&r.girth[a..=b]).map(|(n, g)| n.y - 1.08 * g.y).fold(f32::MAX, f32::min).max(0.0);
        let (aft, fore) = legs.iter().fold((f32::MAX, f32::MIN), |m, l| (m.0.min(l.1.hip.z), m.1.max(l.1.hip.z)));
        let pivot = legs.iter().filter(|l| l.1.hip.z < aft + 0.05).fold((Vec3::ZERO, 0.0f32), |s, l| (s.0 + l.1.hip, s.1 + 1.0));
        let pivot = if legs.is_empty() { r.nodes[b] } else { (pivot.0 / pivot.1).with_x(0.0) };
        let two = fore - aft < 0.12 * h.max(0.3);
        // ниже передние ноги не сложатся
        let drop = legs.iter().filter(|l| l.1.hip.z > aft + 0.05).map(|l| 0.62 * (l.1.hip.y - l.1.ball.y)).fold(f32::MAX, f32::min);
        let wide = r.girth[a..=b].iter().map(|g| g.x / g.y.max(0.01)).sum::<f32>() / (b - a + 1) as f32;
        let mut paws = [None; 2];
        for (i, l) in &legs {
            let p = &mut paws[usize::from(l.side < 0.0)];
            if p.is_none_or(|o: usize| r.limbs[o].hip.z < l.hip.z) { *p = Some(*i) }
        }
        let girth = r.girth[b].x.max(0.03);
        Build {
            rise: up.y.atan2(up.z.max(0.02)),
            pivot,
            two,
            tip: if legs.is_empty() { 0.0 } else if two { 0.76 } else { (drop / (fore - aft).max(0.1)).clamp(0.0, 0.85).asin().min(0.62) },
            low: (0.65 * clear).min(if two { 0.36 } else { 0.42 } * h),
            h,
            over: 1.42 - 0.95 * smooth(1.30, 1.65, wide),
            paws,
            wrap: (long(b, last) / (2.6 * girth)).min(2.0),
            curl: (0.55 * if a > 0 { long(0, a) } else { 0.0 } / r.girth[a].x.max(0.03)).clamp(0.25, 2.1),
            kilos: r.kilos,
        }
    }

    /// Как тело тянется ртом вниз: сперва шея, потом грудь, потом сгибаются все ноги. Меньше нуля тянется вверх.
    /// `easy`: грудь клонится чуть-чуть, а круто только на последней доле пути, когда иначе совсем не достать.
    fn reach(&self, t: f32, easy: f32) -> Shape {
        if t < 0.0 {
            return Shape { neck: -t * (1.35 - self.rise).clamp(0.1, 0.9), face: 0.25 * t, tip: 0.10 * t, ..Shape::default() };
        }
        let some = self.tip.min(if self.two { 0.42 } else { 0.20 });
        let calm = some * smooth(0.25, EASY, t) + (self.tip - some) * smooth(EASY, 1.0, t);
        let tip = self.tip * smooth(0.30, 1.0, t) * (1.0 - easy) + calm * easy;
        // круче отвеса шея не свисает: дальше рот пошёл бы назад и вверх
        // а короткая и толстая сильно и не гнётся: такому помогают грудь и ноги
        let lithe = smooth(0.5, 1.5, self.curl);
        let most = (self.rise + 0.62 + 0.60 * lithe - 0.8 * tip).clamp(0.2, 2.5);
        let low = if self.two { smooth(0.25, 0.9, t) } else { smooth(0.55, 1.0, t) };
        // неусердный и приседает вполсилы: на согнутых ногах не пасутся
        let low = low * (1.0 - easy) + easy * (0.40 * smooth(0.3, EASY, t) + 0.60 * smooth(EASY, 1.0, t));
        Shape { neck: -most * smooth(0.0, 0.75, t), tip, face: (0.62 + 0.38 * lithe) * smooth(0.0, 0.65, t), low: self.low * low, tail: if self.two { -0.45 } else { 0.35 } * tip, ..Shape::default() }
    }

    /// Песня, поклон, прыжок, отряхивание, голова набок, топот: `p` от 0 до 1, `s` секунды с начала.
    fn act(&self, kind: u8, p: f32, s: f32, side: f32) -> Shape {
        let e = |up: f32, down: f32| smooth(0.0, up, p) * smooth(1.0, down, p);
        let z = Shape::default();
        match kind {
            0 => {
                let e = e(0.24, 0.72);
                let sway = (TAU * 0.95 * s).sin();
                Shape { neck: (1.30 - self.rise).clamp(0.15, 0.8) * e, face: -0.60 * e, yaw: 0.16 * sway * e, curl: 0.20 * sway * e, tilt: 0.10 * sway * e, tip: -0.10 * e, jaw: e * (0.85 + 0.12 * (TAU * 5.0 * s).sin()), tail: 0.25 * e, ..z }
            }
            1 => {
                let e = e(0.26, 0.70);
                let wag = 0.45 * (TAU * 2.6 * s).sin() * e;
                if self.two {
                    Shape { tip: 0.55 * e, neck: -0.20 * e, face: 0.35 * e, low: 0.35 * self.low * e, tail: 0.25 * e, wag, ..z }
                } else {
                    let tip = 0.92 * self.tip;
                    Shape { tip: tip * e, neck: (tip + 0.15) * e, face: -0.10 * e, tail: 0.75 * e, wag, ..z }
                }
            }
            2 => {
                // два подскока подряд, каждый с поворотом в свою сторону
                let (n, q) = ((p * 2.0).min(1.999) as i32, (p * 2.0).fract() * f32::from(p < 1.0));
                let x = ((q - 0.28) / 0.50).clamp(0.0, 1.0);
                let light = (120.0 / self.kilos.max(20.0)).powf(0.3).clamp(0.30, 1.25);
                let squat = smooth(0.0, 0.20, q) * smooth(0.36, 0.24, q) + 0.8 * smooth(0.74, 0.84, q) * smooth(1.0, 0.86, q);
                let up = 4.0 * x * (1.0 - x);
                let way = side * if n == 0 { 1.0 } else { -1.0 };
                Shape { hop: 0.30 * self.h * light * up, low: 0.45 * self.low * squat, spin: 0.34 * way * up, neck: 0.18 * up - 0.12 * squat, face: -0.15 * up, tail: 0.45 * up, wag: -0.5 * way * up, tilt: 0.12 * way * up, ..z }
            }
            3 => {
                let e = e(0.18, 0.62);
                Shape { shake: 0.30 * e, low: 0.12 * self.low * e, neck: -0.22 * e, face: 0.18 * e, tail: 0.15 * e, ..z }
            }
            4 => {
                let (a, b) = (smooth(0.0, 0.20, p) * smooth(0.56, 0.42, p), smooth(0.44, 0.62, p) * smooth(1.0, 0.82, p));
                let both = a - b;
                Shape { tilt: 0.46 * side * both, yaw: 0.12 * side * both, neck: 0.10 * (a + b), curl: -0.10 * side * both, ..z }
            }
            _ => {
                let up = smooth(0.05, 0.36, p) * smooth(0.52, 0.44, p);
                let hit = smooth(0.42, 0.52, p) * smooth(1.0, 0.62, p);
                let e = e(0.2, 0.7);
                Shape { paw: 0.34 * self.h * up, tip: -0.07 * up + 0.10 * hit, neck: -0.22 * e - 0.08 * hit, face: 0.18 * e, push: -0.03 * self.h * up + 0.04 * self.h * hit, tail: 0.35 * e, arch: 0.08 * e, ..z }
            }
        }
    }
}

/// До этой доли пути [`Build::reach`] нагибается без усердия.
const EASY: f32 = 0.8;
/// Насколько выше земли рот неусердного: трава это прячет.
const SHORT: f32 = 0.20;

const LONG: [f32; 6] = [1.60, 1.50, 1.20, 1.15, 1.50, 1.00];

/// Всё, что поза помнит между кадрами.
#[derive(Clone, Copy, Debug, Default)]
pub struct Mien {
    stoop: Ease,
    height: Ease,
    easy: Ease,
    down: Ease,
    sleep: Ease,
    /// Едет верхом, см. [`Leg::astride`].
    pub(crate) astride: bool,
    limp: Ease,
    chew: Ease,
    crouch: Ease,
    bristle: Ease,
    /// Насколько тело тянется ко рту вниз, см. [`Build::reach`].
    reach: f32,
    /// На какой бок лёг и куда свернулся.
    side: f32,
    /// Уже шлёпнулся о землю.
    fell: bool,
    /// Дыхание, работа челюстей и рывок, которым рвут траву: его начало и сила.
    pub(crate) lungs: f32,
    jaw: f32,
    tug: (f32, f32, f32),
    /// Жест: какой, сколько прошло, который по счёту.
    act: Option<(u8, f32)>,
    count: u32,
    /// Какой ногой топает: посреди топота ногу не меняет.
    paw: usize,
    /// Один жест перебил другой: новый входит мягче. От 1 до 0.
    cut: f32,
    shown: Shape,
    beat: f32,
    pub(crate) build: Build,
}

impl Mien {
    pub fn adopt(&mut self, r: &Rest) {
        self.build = Build::of(r);
        if self.side == 0.0 { self.side = 1.0 }
    }

    /// `push`: куда его только что толкнули вбок. Отдаёт, с какой силой он сейчас ударился оземь.
    pub(crate) fn step(&mut self, a: &Ask, dt: f32, air: bool, desk: bool, push: f32) -> f32 {
        if desk {
            *self = Mien { build: self.build, side: self.side, lungs: self.lungs + 1.5 * dt, count: self.count, ..Mien::default() };
            return 0.0;
        }
        let on = |v: f32| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
        let (limp, ground) = (on(a.limp), f32::from(!air));
        if limp > 0.5 && self.limp.x < 0.05 {
            // валится туда, куда толкнули, а сам по себе по очереди на разные бока
            self.side = if push.abs() > 0.02 { push.signum() } else if self.count.is_multiple_of(2) { 1.0 } else { -1.0 };
            self.count += 1;
            self.fell = false;
        }
        self.limp.go(limp, if limp > self.limp.x { 7.5 } else { 5.0 }, dt);
        // очнувшись, сперва переворачивается на брюхо и только потом встаёт
        let down = on(a.lie).max(limp).max(if self.limp.x > 0.22 { 1.0 } else { 0.0 }) * ground;
        self.down.go(down, if limp > 0.5 { 9.0 } else { 5.5 }, dt);
        let up = ground * (1.0 - down);
        self.stoop.go(on(a.stoop) * up, 6.5, dt);
        self.crouch.go(on(a.crouch) * up, 8.0, dt);
        self.bristle.go(on(a.bristle) * (1.0 - down), 9.0, dt);
        self.sleep.go(on(a.sleep), 4.0, dt);
        self.chew.go(on(a.chew) * (1.0 - limp), 8.0, dt);
        self.easy.go(on(a.easy), 5.0, dt);
        let y = if a.stoop_y.is_finite() { a.stoop_y.clamp(0.0, 6.0) } else { 0.0 };
        if self.stoop.x < 1e-3 { self.height = Ease { x: y, v: 0.0 } } else { self.height.go(y, 6.5, dt) }

        // спит и лежит медленно, а без сознания еле дышит
        let calm = self.down.x.max(self.sleep.x);
        self.lungs = (self.lungs + dt * (1.5 - 0.45 * calm - 0.30 * self.sleep.x)).rem_euclid(TAU);
        self.jaw = (self.jaw + dt * (1.55 + 0.35 * (self.lungs * 3.0).sin() * self.chew.x)).fract();
        self.tug.0 += dt;
        if self.tug.0 > self.tug.1 {
            // рвёт не в лад: случайность берётся из времени жевания
            let dice = (self.jaw * 91.7 + self.lungs * 37.3).fract();
            self.tug = (0.0, 0.8 + 1.1 * dice, if dice > 0.5 { 1.0 } else { -1.0 } * (0.6 + 0.8 * (dice * 7.0).fract()));
        }

        if self.shown.paw < 0.01 * self.build.h {
            self.paw = (self.count % 2) as usize;
        }
        let mut to = Shape::default();
        if let Some((kind, t)) = &mut self.act {
            *t += dt;
            let long = LONG[(*kind as usize).min(5)];
            if *t >= long {
                self.act = None;
            } else {
                let side = if self.count.is_multiple_of(2) { 1.0 } else { -1.0 };
                to = self.build.act(*kind, *t / long, *t, side);
                // лежачий может только петь и наклонять голову
                let much = 1.0 - self.down.x;
                to = Shape { jaw: to.jaw * (1.0 - limp), tilt: to.tilt, yaw: to.yaw, ..to.times(much) };
            }
        }
        self.beat = (self.beat + dt * TAU * 4.3).rem_euclid(TAU);
        self.cut = (self.cut - 3.0 * dt).max(0.0);
        let soon = 1.0 - (-(34.0 - 27.0 * self.cut) * dt).exp();
        for (now, to) in self.shown.all().into_iter().zip(to.all()) {
            *now += (*to - *now) * soon;
            if (*now - *to).abs() < 1e-5 { *now = *to }
        }

        if !self.fell && !air && self.limp.x > 0.80 && limp > 0.5 {
            self.fell = true;
            return 1.0;
        }
        0.0
    }

    pub(crate) fn down(&self) -> f32 {
        self.down.x.clamp(0.0, 1.0)
    }

    pub(crate) fn limp(&self) -> f32 {
        self.limp.x.clamp(0.0, 1.0)
    }

    pub(crate) fn stoop(&self) -> f32 {
        self.stoop.x.clamp(0.0, 1.0)
    }

    pub(crate) fn bristle(&self) -> f32 {
        self.bristle.x.clamp(0.0, 1.0)
    }

    /// Насколько крадётся.
    pub(crate) fn low(&self) -> f32 {
        self.crouch.x.clamp(0.0, 1.0)
    }

    /// Ноги сейчас согнуты сильнее, чем бывает на ходу: колено надо беречь от выворота.
    pub(crate) fn stirred(&self) -> bool {
        self.stoop().max(self.low()).max(self.shown.hop.abs()).max(self.shown.paw).max(self.shown.tip.abs()) > 0.01
    }

    /// Не до того, чтобы глядеть по сторонам.
    pub(crate) fn busy(&self) -> f32 {
        (0.85 * self.stoop()).max(self.limp()).max(self.sleep.x.clamp(0.0, 1.0)).max(0.75 * self.down())
    }

    /// Есть ли что считать.
    pub(crate) fn bowed(&self) -> bool {
        self.stoop() > 1e-3
    }

    /// Насколько шея лежит на земле. Просто отдыхает с поднятой головой, а уснёт, и голова опустится.
    pub(crate) fn nape(&self) -> f32 {
        // верхом смотрит вперёд, а не кладёт голову
        if self.astride {
            return 0.0;
        }
        self.sleep.x.clamp(0.0, 1.0).max(self.limp()).max(0.45)
    }

    /// Насколько ноги во власти позы, а не походки.
    pub(crate) fn legs(&self) -> f32 {
        self.down().max(self.limp())
    }

    /// Бок, на который он валится, рад.
    pub(crate) fn heel(&self) -> f32 {
        -self.side * self.build.over * self.limp()
    }

    /// На какой бок он валится: 1 направо, -1 налево.
    pub(crate) fn flank(&self) -> f32 {
        self.side
    }

    /// Насколько передние ноги разъехались в стороны, доли высоты бедра.
    pub(crate) fn spread(&self, l: &RestLimb) -> f32 {
        if self.build.two || l.hip.z < self.build.pivot.z + 0.05 { 0.0 } else { 0.14 * smooth(0.45, 1.0, self.reach) * self.stoop() }
    }

    /// Насколько поза поднимает ногу `i` над её местом.
    pub(crate) fn lift(&self, i: usize) -> f32 {
        let paw = self.build.paws[self.paw].or(self.build.paws[0]).or(self.build.paws[1]);
        1.18 * self.shown.hop + if paw == Some(i) { self.shown.paw } else { 0.0 }
    }

    /// На сколько открыт рот.
    pub(crate) fn mouth(&self) -> f32 {
        let work = 0.5 - 0.5 * (self.jaw * TAU).cos();
        (0.42 * self.chew.x * work * work).max(self.shown.jaw).max(0.30 * self.limp()).max(0.0)
    }

    /// Насколько он сейчас в песне: от 0 до 1.
    pub(crate) fn singing(&self) -> f32 {
        if self.act.is_some_and(|a| a.0 == 0) { smooth(0.1, 0.8, self.shown.jaw) } else { 0.0 }
    }

    /// Крен позвонка `u`, когда зверь отряхивается.
    pub(crate) fn shiver(&self, u: f32) -> f32 {
        self.shown.shake * (self.beat - 0.5 * u).sin()
    }

    /// Вся поза, кроме того, как рот нашёл землю.
    pub(crate) fn still(&self) -> Shape {
        let b = &self.build;
        let (down, limp) = (self.down(), self.limp());
        let mut s = self.shown;
        s.roll += self.heel();
        // на брюхе сворачивается: шея в одну сторону, хвост навстречу
        let own = down * (1.0 - limp);
        // верхом сидит ровно, хвост свисает назад
        let own = own * if self.astride { 0.12 } else { 1.0 };
        s.curl += self.side * own * (0.22 + (b.curl - 0.22) * smooth(0.0, 1.0, self.sleep.x));
        s.wrap -= self.side * own * b.wrap;
        if self.astride {
            s = s.plus(Shape { neck: 0.30, face: -0.12, ..Shape::default() }.times(down));
        }
        let c = self.crouch.x;
        s = s.plus(Shape { low: 0.78 * b.low, neck: -(b.rise - 0.02).clamp(-0.1, 1.5) * 0.92, tip: if b.two { 0.16 } else { 0.05 }, push: 0.05 * b.h, tail: -0.10, ..Shape::default() }.times(c));
        let shiver = 0.012 * (self.beat * 3.0).sin();
        s = s.plus(Shape { low: -0.05 * b.h, neck: -0.62 * b.rise.clamp(0.0, 1.4) + shiver, arch: 0.40, face: 0.22 + shiver, push: 0.07 * b.h, tail: 0.95, puff: 0.07, ..Shape::default() }.times(self.bristle.x));
        // жуёт: челюсть тянет за собой голову, а траву рвёт рывком вбок и вверх
        let k = (self.tug.0 / 0.34).min(1.0);
        let tug = (PI * k).sin().powi(2) * self.tug.2 * self.chew.x * self.stoop();
        s.face += self.chew.x * 0.035 * (self.jaw * TAU).sin() - 0.16 * tug.abs();
        s.yaw += 0.20 * tug;
        s.neck += 0.055 * tug.abs();
        s.tilt += 0.10 * tug + 0.03 * self.chew.x * (self.jaw * PI).sin();
        s
    }

    /// Вместе с тем, как тело тянется ртом к земле.
    pub(crate) fn whole(&self) -> Shape {
        self.still().plus(self.bow(self.reach * self.stoop()))
    }

    pub(crate) fn bow(&self, t: f32) -> Shape {
        if t.abs() < 1e-5 { Shape::default() } else { self.build.reach(t, self.easy.x.clamp(0.0, 1.0)) }
    }

    /// Ищет, насколько нагнуться, чтобы рот пришёл на высоту `goal`. `mouth`: где он при таком наклоне.
    pub(crate) fn seek(&mut self, goal: f32, dt: f32, mouth: &dyn Fn(f32) -> f32) {
        let find = |goal: f32| {
            let (mut lo, mut hi) = if mouth(0.0) < goal { (-1.0f32, 0.0f32) } else { (0.0, 1.0) };
            if mouth(hi) > goal {
                lo = hi;
            }
            for _ in 0..9 {
                let t = (lo + hi) * 0.5;
                if mouth(t) > goal { lo = t } else { hi = t }
            }
            (lo + hi) * 0.5
        };
        let mut to = find(goal);
        let easy = self.easy.x.clamp(0.0, 1.0);
        if to > EASY && easy > 0.0 {
            to += (find(goal + SHORT).max(EASY) - to) * easy;
        }
        // пока только начал нагибаться, искать можно сразу
        let rate = if self.stoop() < 0.05 { 60.0 } else { 11.0 };
        self.reach += (to - self.reach) * (1.0 - (-rate * dt).exp());
    }

    /// На сколько раздулась грудь.
    pub(crate) fn puffed(&self) -> f32 {
        0.07 * self.bristle.x
    }

    pub(crate) fn height(&self) -> f32 {
        self.height.x.max(0.0)
    }

    pub(crate) fn pivot(&self) -> Vec3 {
        self.build.pivot
    }
}

/// Куда поза ставит щиколотку и как лежит плюсна.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tuck {
    pub ankle: Vec3,
    /// От подушечки к щиколотке.
    pub dir: Vec3,
    /// Насколько нога слушается позы.
    pub much: f32,
}

/// Размеры ноги, нужные позе.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Leg {
    pub l1: f32,
    pub l2: f32,
    /// Теснее не складывается.
    pub tight: f32,
    pub m: f32,
}

impl Leg {
    pub fn of(l: &RestLimb, hinge: Vec3) -> Leg {
        let (l1, l2) = (l.hip.distance(l.knee), l.lower());
        let tight = if l.extra > 0 { chain::tight(l, hinge) } else { (l1 - l2).abs() };
        Leg { l1, l2, tight: tight + 0.03 * (l1 + l2), m: l.ankle.distance(l.ball) }
    }

    /// Нога подобрана под лежачее тело. `floor`: земля под ней, `wide`: полуширина туловища у бедра.
    pub fn fold(&self, l: &RestLimb, hip: Vec3, floor: f32, wide: f32, crook: Vec3) -> Tuck {
        let long = self.l1 + self.l2;
        let thick = l.thick;
        let own = floor + (0.32 * thick).max(0.02);
        let pad = floor + l.ball.y.clamp(0.0, 0.5 * thick + 0.02);
        let high = hip.y - own;
        let x = l.side * (0.92 * wide + 0.30 * thick).max(hip.x.abs());
        let side = (x - hip.x).abs().min(0.6 * long);
        // паучья нога и так расставлена: стопа остаётся, где стояла, а тело опускается между коленей
        let sprawl = smooth(0.45, 0.95, (l.ball.x.abs() - l.hip.x.abs()) / (l.hip.y - l.ball.y).max(0.05));
        let least = |d: f32| (d * d - high * high - side * side).max(0.0).sqrt();
        let near = least((0.24 * long).max(self.tight));
        let z = if crook.z >= 0.0 {
            // колено вперёд и у самой земли, пятка чуть позади бедра: коленом вверх длинная нога торчала бы над спиной
            -near
        } else {
            // локоть лежит на земле позади плеча, предплечье вытянуто вперёд
            let back = (self.l1 * self.l1 - (high - 0.05 * thick).powi(2)).max(0.0).sqrt();
            (0.96 * self.l2 - back).max(near)
        };
        let far = least(0.96 * long);
        let ankle = Vec3::new(hip.x + (x - hip.x).clamp(-side, side), own.max(hip.y - 0.95 * long), hip.z + z.clamp(-far, far));
        let up = ((ankle.y - pad) / self.m.max(0.01)).clamp(-0.4, 0.7);
        Tuck { ankle, dir: Vec3::new(0.0, up, -(1.0 - up * up).sqrt()), much: 1.0 - sprawl }
    }

    /// Верхом: бедро поверх чужой спины, голень свисает по боку. `wide`: полуширина того, на ком сидит, `drop`: сколько от него до земли.
    pub fn astride(&self, l: &RestLimb, hip: Vec3, wide: f32, drop: f32) -> Tuck {
        let long = self.l1 + self.l2;
        let out = (wide + 0.55 * l.thick + 0.02).max(hip.x.abs()) - hip.x.abs();
        let z = 0.16 * long;
        // короткой ноге до бока не достать: она лежит на спине в сторону
        let side = out.min(0.80 * long);
        let down = ((0.88 * long).powi(2) - side * side - z * z).max(0.0).sqrt();
        let over = smooth(0.0, 0.15 * long, out - side);
        let y = (hip.y - down).max(self.m + 0.06 - drop);
        let y = y + ((0.4 * l.thick).max(y) - y) * over;
        let dir = Vec3::new(0.0, 0.88, -0.48).lerp(Vec3::new(0.0, 0.15, -0.99), over).normalize();
        Tuck { ankle: Vec3::new(hip.x + l.side * side, y, hip.z + z), dir, much: 1.0 }
    }

    /// Нога, которую никто не держит: лежит на земле там, куда упала. `heel`: насколько тело на боку, от 0 до 1, `under`: нога на той стороне, которой он лёг.
    pub fn flop(&self, l: &RestLimb, hip: Vec3, floor: f32, trunk: Quat, heel: f32, under: bool, fore: f32) -> Tuck {
        let long = self.l1 + self.l2;
        let r = (0.30 * l.thick).max(0.02);
        let v = trunk * (l.ankle - l.hip);
        let len = (0.93 * v.length()).clamp(self.tight.min(0.9 * long), 0.95 * long);
        // чуть врозь: ноги, сложенные ровно в стопку, выглядят как у игрушки
        let ahead = trunk * Vec3::Z * long * (0.22 * fore + 0.10 * l.side);
        // нога, на которую он валится, выходит из-под тела вдоль него, а верхняя вбок
        let slump = if under { Vec3::Z * if fore > 0.3 { 1.0 } else { -1.0 } } else { Vec3::new(l.side, 0.0, 0.5 * fore) } * 0.8 * len * (1.0 - heel);
        let flat = (v + ahead + slump).with_y(0.0).normalize_or(Vec3::X * l.side);
        let y = (floor + r - hip.y).clamp(-0.80 * len, 0.80 * len);
        let ankle = hip + flat * (len * len - y * y).sqrt() + Vec3::Y * y;
        let s = (trunk * (l.ankle - l.ball)).with_y(0.0) - flat * 0.6 * self.m;
        let up = ((ankle.y - floor - r) / self.m.max(0.01)).clamp(-0.3, 0.8);
        Tuck { ankle, dir: s.normalize_or(-flat) * (1.0 - up * up).sqrt() + Vec3::Y * up, much: 1.0 }
    }
}

/// Насколько далеко от середины до земли у сечения, лежащего на боку под углом `roll`.
pub(crate) fn stout(g: Vec2, roll: f32) -> f32 {
    ((g.x * roll.sin()).powi(2) + (g.y * roll.cos()).powi(2)).sqrt()
}

impl Walker {
    /// Что сделать: 0 песня, 1 поклон, 2 прыжок от радости, 3 отряхнуться, 4 голову набок, 5 топнуть. Дальше всё само.
    pub fn gesture(&mut self, kind: u8) {
        if kind < 6 && !self.rest.nodes.is_empty() {
            self.mien.cut = if self.mien.act.is_some() { 1.0 } else { self.mien.cut };
            self.mien.act = Some((kind, 0.0));
            self.mien.count += 1;
        }
    }

    pub fn gesturing(&self) -> bool {
        self.mien.act.is_some()
    }

    /// Насколько закрыты глаза: спит или без сознания.
    pub fn drowse(&self) -> f32 {
        self.mien.sleep.x.max(self.mien.limp.x).clamp(0.0, 1.0)
    }

    /// Где рот или, если его нет, морда: место в покое, за что оно держится и полутолщина. Хобот меряем от корня.
    pub(crate) fn lips(&self) -> (Vec3, Option<creature::rig::Bind>, f32, f32) {
        use creature::rig::Chew;
        let r = &self.rest;
        let bind = |bone: usize| (bone >= OWN).then(|| r.owns.get(bone - OWN).copied()).flatten().filter(|b| (0..4).all(|k| b.share[k] == 0.0 || b.bone[k] as usize <= SPINE));
        match r.maw {
            Some(m) if m.chew == Chew::Trunk => (m.root, None, m.r, m.root.distance(m.tip)),
            Some(m) => (m.tip, bind(m.bone), m.r, 0.0),
            None => (r.snout.0, None, r.snout.1, 0.0),
        }
    }

    /// Где эта точка сейчас при таком хребте и черепе.
    pub(crate) fn seat(b: &Option<creature::rig::Bind>, p: Vec3, back: &[creature::glam::Affine3A], skull: &creature::glam::Affine3A) -> Vec3 {
        let Some(b) = b else { return skull.transform_point3(p) };
        (0..4).filter(|k| b.share[*k] > 0.0).map(|k| {
            let n = b.bone[k] as usize;
            if n == HEAD { skull } else { back.get(n).unwrap_or(skull) }.transform_point3(p) * b.share[k]
        }).sum()
    }
}
