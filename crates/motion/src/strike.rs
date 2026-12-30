//! Удар: замах, выпад, возврат. Готовых движений нет, как и у походки: рука ведёт кисть по дуге
//! вокруг своего плеча, а дуга строится под длину, место и сторону этой руки.
//!
//! Зверь без рук бодает головой.
use creature::form::smooth;
use creature::glam::{Mat3, Quat, Vec2, Vec3};
use creature::rig::{Rest, RestLimb};

/// Чем бьют.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Way {
    /// Рука снаружи внутрь, сверху вниз.
    #[default]
    Swipe,
    /// Та же рука обратно, наотмашь: для зверя с одной рукой.
    Back,
    /// Все руки сверху в землю.
    Slam,
    /// Головой вперёд.
    Butt,
    /// Головой снизу вверх.
    Toss,
}

/// Кисть относительно плеча: оси руки (y к кисти, z в сторону локтя) и вытянутость, доли длины.
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub q: Quat,
    pub r: f32,
}

impl Default for Pose {
    fn default() -> Pose {
        Pose { q: Quat::IDENTITY, r: 0.8 }
    }
}

/// Поворот от `a` к `b` ровно тем путём, какой задан знаками, без выбора короткого.
fn turn(a: Quat, b: Quat, s: f32) -> Quat {
    let c = a.dot(b).clamp(-1.0, 1.0);
    if c > 0.9995 {
        return (a * (1.0 - s) + b * s).normalize();
    }
    let t = c.acos();
    if t > 3.10 {
        return if s < 0.5 { a } else { b };
    }
    (a * ((1.0 - s) * t).sin() + b * (s * t).sin()).normalize()
}

fn near(q: Quat, to: Quat) -> Quat {
    if q.dot(to) < 0.0 { -q } else { q }
}

impl Pose {
    pub fn new(dir: Vec3, pole: Vec3, r: f32) -> Pose {
        let y = dir.normalize_or(Vec3::NEG_Y);
        let z = (pole - y * pole.dot(y)).normalize_or(y.any_orthonormal_vector());
        Pose { q: Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z)), r }
    }

    fn to(self, b: Pose, s: f32) -> Pose {
        Pose { q: turn(self.q, b.q, s), r: self.r + (b.r - self.r) * s }
    }
}

/// Взмах одной руки.
#[derive(Clone, Copy, Debug)]
struct Swing {
    t: f32,
    /// Замах, выпад, возврат, с.
    long: [f32; 3],
    from: Pose,
    keys: [Pose; 3],
    /// Упёрлась: когда, в каком положении и куда отскочит.
    stop: Option<(f32, Pose, Pose)>,
    /// Знак, с которым рука вернётся в походку короткой дорогой.
    home: f32,
}

/// Что рука делает прямо сейчас.
#[derive(Clone, Copy, Debug, Default)]
pub struct Arm {
    gait: Quat,
    /// Какой её показали кадром раньше.
    pub shown: Pose,
    pub pose: Pose,
    swing: Option<Swing>,
    /// Начнёт чуть позже соседней руки: через сколько, как долго, какими позами.
    next: Option<(f32, [f32; 3], [Pose; 3])>,
    /// Насколько рука во власти удара, а не походки.
    pub much: f32,
    /// Сгиб кисти: назад на замахе, вперёд на выпаде.
    pub flick: f32,
    /// Идёт вперёд и может попасть.
    pub cuts: bool,
}

const RECOIL: f32 = 0.09;

impl Arm {
    /// Продолжает взмах. `gait`: где рука была бы сама.
    pub fn step(&mut self, dt: f32, gait: Pose) -> Pose {
        let gait = Pose { q: near(gait.q, self.gait), r: gait.r };
        self.gait = gait.q;
        if let Some((wait, long, keys)) = &mut self.next {
            *wait -= dt;
            if *wait <= 0.0 {
                let (long, keys) = (*long, *keys);
                self.begin(long, keys);
            }
        }
        (self.much, self.flick, self.cuts) = (0.0, 0.0, false);
        self.pose = gait;
        let Some(s) = &mut self.swing else { return gait };
        s.t += dt;
        let [wind, cut, back] = s.long;
        let (from, since) = match s.stop {
            Some((at, held, off)) => {
                let k = ((s.t - at) / RECOIL).clamp(0.0, 1.0);
                if k < 1.0 {
                    self.much = 1.0;
                    self.flick = 0.35 * (1.0 - k) - 0.15 * k;
                    self.pose = held.to(off, (k * std::f32::consts::FRAC_PI_2).sin());
                    return self.pose;
                }
                (off, at + RECOIL)
            }
            None if s.t < wind => {
                let k = smooth(0.0, 1.0, s.t / wind);
                self.much = k;
                self.flick = -0.55 * k;
                self.pose = s.from.to(s.keys[0], k);
                return self.pose;
            }
            None if s.t < wind + cut => {
                // рука хлещет: разгоняется быстро, а гаснет плавно
                let x = (s.t - wind) / cut;
                let e = smooth(0.0, 1.0, x.powf(0.85));
                self.much = 1.0;
                self.flick = -0.55 + 1.0 * smooth(0.25, 0.75, x);
                self.cuts = x < 0.97;
                self.pose = if e < 0.5 { s.keys[0].to(s.keys[1], e * 2.0) } else { s.keys[1].to(s.keys[2], e * 2.0 - 1.0) };
                return self.pose;
            }
            None => (s.keys[2], wind + cut),
        };
        if s.home == 0.0 {
            s.home = if from.q.dot(gait.q) < 0.0 { -1.0 } else { 1.0 };
        }
        let x = (s.t - since) / back;
        let k = smooth(0.0, 1.0, x.clamp(0.0, 1.0));
        self.much = 1.0 - k;
        self.flick = 0.45 * (1.0 - smooth(0.0, 0.6, x)) * f32::from(s.stop.is_none()) - 0.15 * (1.0 - k) * f32::from(s.stop.is_some());
        self.pose = from.to(Pose { q: gait.q * s.home, r: gait.r }, k);
        if x >= 1.0 {
            self.swing = None;
            self.pose = gait;
        }
        self.pose
    }

    pub fn busy(&self) -> bool {
        self.swing.is_some()
    }

    fn start(&mut self, wait: f32, long: [f32; 3], keys: [Pose; 3]) {
        if wait > 0.0 { self.next = Some((wait, long, keys)) } else { self.begin(long, keys) }
    }

    fn begin(&mut self, long: [f32; 3], keys: [Pose; 3]) {
        self.next = None;
        let from = self.pose;
        let a = Pose { q: near(keys[0].q, from.q), ..keys[0] };
        let b = Pose { q: near(keys[1].q, a.q), ..keys[1] };
        let c = Pose { q: near(keys[2].q, b.q), ..keys[2] };
        self.swing = Some(Swing { t: 0.0, long, from, keys: [a, b, c], stop: None, home: 0.0 });
    }

    /// Рука упёрлась и отскакивает. `early`: на сколько секунд раньше нынешнего мига это случилось.
    pub fn bounce(&mut self, early: f32) {
        let pose = self.pose;
        if let Some(s) = self.swing.as_mut().filter(|s| s.stop.is_none() && s.t > s.long[0]) {
            let x = ((s.t - early - s.long[0]) / s.long[1]).clamp(0.0, 1.0);
            let e = smooth(0.0, 1.0, x.powf(0.85));
            let held = if e < 0.5 { s.keys[0].to(s.keys[1], e * 2.0) } else { s.keys[1].to(s.keys[2], e * 2.0 - 1.0) };
            let held = if early > 0.0 { held } else { pose };
            let off = held.to(Pose { q: near(s.keys[0].q, held.q), r: s.keys[0].r }, 0.16);
            s.stop = Some((s.t, held, Pose { r: held.r * 0.90, ..off }));
        }
    }
}

/// Плавная кривая через точки (миг, величина), дальше последней стоит на ней.
fn curve(t: f32, p: &[(f32, f32)]) -> f32 {
    let mut out = p[0].1;
    for w in p.windows(2) {
        out += (w[1].1 - w[0].1) * smooth(w[0].0, w[1].0, t);
    }
    out
}

/// Как удару помогает тело.
#[derive(Clone, Copy, Debug, Default)]
pub struct Help {
    /// Грудь поворачивается вслед за рукой, рад.
    pub twist: f32,
    /// Грудь вверх на замахе и вниз на выпаде, рад.
    pub bow: f32,
    /// Тело подаётся вперёд, доли высоты бедра.
    pub push: f32,
    /// Шея и череп: вверх плюс.
    pub neck: f32,
    pub nod: f32,
}

/// Весь удар: какой по счёту, куда и сколько прошло.
#[derive(Clone, Copy, Debug, Default)]
pub struct Blow {
    pub way: Way,
    side: f32,
    t: f32,
    long: [f32; 3],
    pub aim: Vec2,
    pub on: bool,
    /// Голова упёрлась.
    stopped: bool,
    /// Длинной шеей машут меньше: голова и так летит быстро.
    neck: f32,
    /// Рука застывает на миг, когда попала: от этого удар чувствуется.
    pub hold: f32,
}

/// Длина руки от плеча до запястья.
pub fn long(l: &RestLimb) -> f32 {
    l.hip.distance(l.knee) + l.knee.distance(l.ankle)
}

fn neck_long(rest: &Rest) -> f32 {
    let c = (rest.chest as usize).min(rest.nodes.len().saturating_sub(1));
    rest.nodes[..=c].windows(2).map(|w| w[0].distance(w[1])).sum()
}

/// Какая рука бьёт в удар номер `n`.
fn choose(rest: &Rest, n: u8) -> (Way, f32) {
    let has = |side: f32| rest.limbs.iter().any(|l| !l.stand && l.side == side);
    match (has(1.0), has(-1.0)) {
        (false, false) => (if n % 3 == 2 { Way::Toss } else { Way::Butt }, if n % 2 == 0 { 1.0 } else { -1.0 }),
        (true, true) => match n % 3 {
            0 => (Way::Swipe, -1.0),
            1 => (Way::Swipe, 1.0),
            _ => (Way::Slam, 0.0),
        },
        (right, _) => ([Way::Swipe, Way::Back, Way::Slam][n as usize % 3], if right { 1.0 } else { -1.0 }),
    }
}

/// Три положения руки: замах, середина, конец. Углы от направления удара: вбок наружу и вверх.
/// `skin`: далеко ли точка от своего тела.
fn keys(way: Way, l: &RestLimb, hip: Vec3, aim: Vec2, low: f32, skin: &dyn Fn(Vec3) -> f32) -> [Pose; 3] {
    let s = l.side;
    // через своё тело рука не бьёт: дальше этого на чужую сторону её доворачивает само тело
    let aim = Vec2::new((aim.x * s).max(-0.30) * s, aim.y);
    let to = |az: f32, el: f32| Quat::from_rotation_y(aim.x + s * az) * Quat::from_rotation_x(-el) * Vec3::Z;
    // локоть держится там, куда его ведёт сама рука, и немного уходит наружу
    let rest = (l.ankle - l.hip).normalize_or(Vec3::NEG_Y);
    let crook = l.knee - l.hip.lerp(l.ankle, l.hip.distance(l.knee) / long(l));
    let crook = crook.normalize_or(Vec3::NEG_Z);
    // рука на спине или на боку упёрлась бы в туловище: такую позу отводим наружу или вверх, насколько надо
    let (arm, foot) = (long(l), l.ball.distance(l.toe));
    let free = |az: f32, el: f32, r: f32| -> bool {
        let d = to(az, el);
        (3..=5).all(|k| skin(hip + d * arm * r * k as f32 / 5.0) > 0.30 * l.thick) && skin(hip + d * (arm * r + l.ankle.distance(l.ball))) > 0.55 * foot
    };
    let aside = |az: f32, el: f32, r: f32| -> (f32, f32) {
        let mut best = (az, el, f32::MAX);
        for i in 0..14 {
            for j in 0..10 {
                let (a, e) = (i as f32 * 0.12, j as f32 * 0.12);
                let cost = a + 1.3 * e;
                if cost < best.2 && free(az + a, el + e, r) {
                    best = (az + a, el + e, cost);
                }
            }
        }
        (best.0, best.1)
    };
    let key = |az: f32, el: f32, r: f32, out: Vec3| {
        let (az, el) = aside(az, el, r);
        let d = to(az, el);
        let own = Quat::from_rotation_arc(rest, d) * crook;
        let out = Quat::from_rotation_y(aim.x) * Vec3::new(out.x * s, out.y, out.z);
        Pose::new(d, own * 0.45 + out, r)
    };
    // ниже земли рука не уйдёт: `low` это угол, под которым вытянутая рука её касается
    let e = aim.y;
    let deep = |el: f32| (el + e).max(low);
    match way {
        Way::Back => {
            let out = Vec3::new(0.8, 0.15, -0.35);
            [key(-0.95, 0.35 + e * 0.4, 0.52, out), key(0.35, 0.05 + e, 0.97, out), key(1.35, deep(-0.10), 0.86, out)]
        }
        Way::Slam => {
            let out = Vec3::new(0.85, -0.10, 0.10);
            [key(0.38, 1.18, 0.74, out), key(0.02, 0.38 + e * 0.5, 0.97, out), key(-0.10, deep(-0.95), 0.93, out)]
        }
        _ => {
            let out = Vec3::new(0.85, -0.25, -0.30);
            [key(1.30, 0.72 + e * 0.3, 0.60, out), key(0.12, 0.08 + e, 0.98, out), key(-0.72, deep(-0.55), 0.80, out)]
        }
    }
}

impl Blow {
    /// Начинает удар и раздаёт взмахи рукам. `floor`: высота земли под руками, `hips`: где сейчас плечи,
    /// `skin`: далеко ли точка от своего тела. Всё в осях зверя.
    pub fn start(rest: &Rest, arms: &mut [Arm], n: u8, aim: Vec2, floor: f32, hips: &[Vec3], skin: &dyn Fn(Vec3) -> f32) -> Blow {
        let (way, side) = choose(rest, n);
        let mine = |l: &RestLimb| !l.stand && (side == 0.0 || l.side == side || way == Way::Slam);
        let most = rest.limbs.iter().filter(|l| mine(l)).map(long).fold(0.0, f32::max);
        // длинная рука разгоняется дольше
        let k = if most > 0.0 { (most / 0.55).sqrt().clamp(0.80, 1.7) } else { (rest.kilos.max(20.0) / 150.0).powf(0.12).clamp(0.85, 1.5) };
        let times = match way {
            Way::Slam => [0.21, 0.19, 0.32],
            Way::Butt | Way::Toss => [0.17, 0.15, 0.30],
            _ => [0.14, 0.20, 0.28],
        }
        .map(|t| t * k);
        let mut rank = 0;
        for (i, l) in rest.limbs.iter().enumerate().filter(|(_, l)| mine(l)) {
            let reach = long(l) + l.ankle.distance(l.toe);
            let low = -((l.hip.y - floor) / reach.max(0.05)).clamp(-0.2, 1.0).asin();
            arms[i].start(0.045 * k * (rank / if way == Way::Slam { 2 } else { 1 }) as f32, times, keys(way, l, hips[i], aim, low.max(-1.25), skin));
            rank += 1;
        }
        Blow { way, side, t: 0.0, long: times, aim, on: true, stopped: false, neck: (0.42 / neck_long(rest).max(0.05)).clamp(0.35, 1.0), hold: 0.0 }
    }

    /// Через сколько секунд от начала можно бить снова.
    pub fn next(&self) -> f32 {
        self.long[0] + self.long[1] * 1.05 + self.long[2] * 0.12
    }

    /// Миг, когда рука идёт быстрее всего.
    pub fn peak(&self) -> f32 {
        self.long[0] + self.long[1] * 0.45
    }

    /// Съедает застывший миг и отдаёт, сколько времени прошло для удара.
    pub fn tick(&mut self, dt: f32) -> f32 {
        let held = self.hold.min(dt);
        self.hold -= held;
        let dt = dt - held;
        if self.on {
            self.t += dt;
            self.on = self.t < self.long.iter().sum::<f32>() + 0.25;
        }
        dt
    }

    /// Голова летит вперёд и может попасть.
    pub fn head_cuts(&self) -> bool {
        let x = (self.t - self.long[0]) / self.long[1].max(1e-3);
        self.on && !self.stopped && matches!(self.way, Way::Butt | Way::Toss) && (0.05..1.15).contains(&x)
    }

    pub fn stop_head(&mut self) {
        self.stopped = true;
    }

    pub fn help(&self) -> Help {
        if !self.on {
            return Help::default();
        }
        let [a, b, c] = self.long;
        let go = |wind: f32, hit: f32| curve(self.t, &[(0.0, 0.0), (a, wind), (a + b * 0.62, hit), (a + b, hit * 0.92), (a + b + c, 0.0)]);
        let s = self.side;
        match self.way {
            Way::Swipe => Help { twist: s * go(0.32, -0.36), bow: go(0.05, -0.12), push: go(-0.05, 0.12), ..Default::default() },
            Way::Back => Help { twist: s * go(-0.26, 0.32), bow: go(0.03, -0.05), push: go(-0.03, 0.08), ..Default::default() },
            Way::Slam => Help { bow: go(0.24, -0.30), push: go(-0.06, 0.13), neck: go(0.10, -0.10), ..Default::default() },
            Way::Butt => Help { twist: s * go(0.10, -0.08), bow: go(0.10, -0.14), push: go(-0.10, 0.20), neck: self.neck * go(0.50, -0.42), nod: go(0.20, -0.55) },
            Way::Toss => Help { twist: -s * go(0.05, -0.05), bow: go(-0.12, 0.14), push: go(-0.06, 0.16), neck: self.neck * go(-0.50, 0.44), nod: go(-0.50, 0.50) },
        }
    }
}
