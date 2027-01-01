//! Удар: замах, выпад, возврат. Готовых движений нет, как и у походки: рука ведёт кисть по дуге
//! вокруг своего плеча, а дуга строится под длину, место и сторону этой руки.
//!
//! У кого рук нет, тот бьёт тем, что есть: передними лапами, крыльями, ногой в прыжке или хвостом с разворота.
//! Головой удар не бывает никогда: рот и шея заняты только в укусе, он отдельно.
use creature::form::smooth;
use creature::glam::{Mat3, Quat, Vec2, Vec3};
use creature::rig::{Chew, Rest, RestLimb};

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
    /// Хвостом, обернувшись кругом.
    Tail,
    /// Крылом сзади вперёд, или обоими сразу.
    Wing,
    /// Клюнул.
    Peck,
    /// Цапнул пастью.
    Snap,
    /// Хлестнул хоботом.
    Whip,
    /// Рта нет: только фыркнул.
    Huff,
}

impl Way {
    /// Рот, а не рука и не лоб.
    pub fn bites(self) -> bool {
        matches!(self, Way::Peck | Way::Snap | Way::Whip | Way::Huff)
    }
}

/// Чем зверь бьёт, когда не кусает.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    #[default]
    Arm,
    /// Передние лапы: на третий удар встаёт на дыбы и бьёт обеими.
    Paw,
    Wing,
    /// Ногой, подпрыгнув: так дерутся страус и казуар.
    Kick,
    Tail,
}

/// Чем бьёт этот зверь.
pub fn tool(rest: &Rest) -> Tool {
    let stand = rest.limbs.iter().filter(|l| l.stand).count();
    if rest.limbs.iter().any(|l| l.arm()) {
        Tool::Arm
    } else if stand >= 4 {
        Tool::Paw
    } else if rest.limbs.iter().any(|l| l.wing() && span(l) > 0.25) {
        Tool::Wing
    } else if stand >= 2 {
        Tool::Kick
    } else {
        Tool::Tail
    }
}

/// Бьёт ли этот зверь этой конечностью.
pub fn fights(rest: &Rest, i: usize) -> bool {
    let l = &rest.limbs[i];
    match tool(rest) {
        Tool::Arm => l.arm(),
        Tool::Wing => l.wing(),
        // самая передняя с каждой стороны
        Tool::Paw | Tool::Kick => l.stand && !rest.limbs.iter().enumerate().any(|(k, o)| o.stand && o.side == l.side && (o.hip.z, i) > (l.hip.z, k)),
        Tool::Tail => false,
    }
}

fn span(l: &RestLimb) -> f32 {
    long(l) + l.ankle.distance(l.ball) + l.ball.distance(l.toe)
}

fn height(rest: &Rest) -> f32 {
    let legs = rest.limbs.iter().filter(|l| l.stand);
    (legs.clone().map(|l| l.hip.y).sum::<f32>() / legs.count().max(1) as f32).max(0.15)
}

/// Докуда достаёт хвост от середины зверя и насколько он толст на конце. У бесхвостого это круп.
pub fn tail(rest: &Rest) -> (f32, f32) {
    let last = rest.nodes.len().saturating_sub(1);
    let g = rest.girth.get(last).map_or(0.05, |g| g.x.max(g.y));
    (rest.nodes.get(last).map_or(0.3, |n| n.with_y(0.0).length()), g.max(0.07))
}

/// Есть ли чем махнуть с разворота: хвост длиной хотя бы в полноги.
fn tailed(rest: &Rest) -> bool {
    let hip = (rest.hip as usize).min(rest.nodes.len().saturating_sub(1));
    rest.nodes.get(hip).zip(rest.nodes.last()).is_some_and(|(a, b)| a.distance(*b) > 0.5 * height(rest))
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

    /// Бьёт или вот-вот начнёт.
    pub fn waits(&self) -> bool {
        self.busy() || self.next.is_some()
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
    /// Приседает в удар, доли высоты бедра.
    pub drop: f32,
    /// Свободная рука отходит назад, чтобы не мешать. Знак: какая бьёт.
    pub guard: f32,
    /// Голова смотрит не по сторонам, а в цель: от 0 до 1.
    pub hunt: f32,
    /// Хобот во власти удара, от 0 до 1.
    pub whip: f32,
    /// Где рот на пути от замаха к цели, от 0 до 1.
    pub lash: f32,
    /// Встаёт на дыбы вокруг задних ног, рад.
    pub rear: f32,
}

impl Help {
    pub fn all(&mut self) -> [&mut f32; 11] {
        [&mut self.twist, &mut self.bow, &mut self.push, &mut self.neck, &mut self.nod, &mut self.drop, &mut self.guard, &mut self.hunt, &mut self.whip, &mut self.lash, &mut self.rear]
    }
}

/// Весь удар: какой по счёту, куда и сколько прошло.
#[derive(Clone, Copy, Debug, Default)]
pub struct Blow {
    pub way: Way,
    pub tool: Tool,
    /// Какой стороной: у удара обеими руками ноль.
    pub side: f32,
    t: f32,
    long: [f32; 3],
    pub aim: Vec2,
    pub on: bool,
    /// Когда голова упёрлась, с, и как в этот миг стояло тело.
    stopped: Option<(f32, Help)>,
    /// На сколько шея наклоняется, чтобы лоб пришёл в цель, рад.
    reach: f32,
    /// Шеи не хватило: кланяется и приседает всем телом, от 0 до 1.
    dig: f32,
    /// Длинной шеей машут меньше: голова и так летит быстро.
    neck: f32,
    /// Рука застывает на миг, когда попала: от этого удар чувствуется.
    pub hold: f32,
}

/// Длина руки от плеча до запястья.
pub fn long(l: &RestLimb) -> f32 {
    l.long()
}

/// Шея гнётся не вся сразу, а плавно от груди к голове: чтобы голова прошла нужный угол, конец гнётся сильнее.
const BEND: f32 = 1.65;

fn neck_long(rest: &Rest) -> f32 {
    let c = (rest.chest as usize).min(rest.nodes.len().saturating_sub(1));
    rest.nodes[..=c].windows(2).map(|w| w[0].distance(w[1])).sum()
}

/// Чем зверь достаёт, когда кусает: у хобота это место, куда он дотянется, распрямившись.
fn bite_tip(rest: &Rest) -> Vec3 {
    match rest.maw {
        Some(m) if m.chew == Chew::Trunk => m.root + Vec3::Z * 0.9 * m.root.distance(m.tip),
        Some(m) => m.tip,
        None => rest.snout.0,
    }
}

/// Чтобы конец морды `tip` пришёл на высоту `y`: на сколько наклонить шею и как далеко он тогда будет от груди вперёд.
fn stoop(rest: &Rest, tip: Vec3, y: f32) -> (f32, f32) {
    let chest = rest.nodes[(rest.chest as usize).min(rest.nodes.len() - 1)];
    let v = tip - chest;
    let now = v.y.atan2(v.z.max(0.01));
    let by = (((y - chest.y) / v.length().max(0.1)).clamp(-0.95, 0.95).asin() - now).clamp(-0.95, 0.65);
    (by, chest.z + v.length() * (now + by).cos())
}

/// На сколько конец морды не дотягивается вниз до высоты `y`, м.
fn y_low(rest: &Rest, tip: Vec3, y: f32) -> f32 {
    if y.is_nan() || rest.nodes.is_empty() { return 0.0 }
    let c = rest.nodes[(rest.chest as usize).min(rest.nodes.len() - 1)];
    let v = tip - c;
    (c.y + v.length() * (v.y.atan2(v.z.max(0.01)) + stoop(rest, tip, y).0).sin() - y).max(0.0)
}

/// На сколько рукам не хватает длины вверх или вниз до высоты `y`, м.
fn short(l: &RestLimb, y: f32) -> f32 {
    if y.is_nan() { 0.0 } else { ((y - l.hip.y).abs() - 0.85 * (long(l) + l.ankle.distance(l.toe))).max(0.0) }
}

/// Докуда вперёд от середины тела достаёт удар, если цель на высоте `y` (NAN: всё равно).
pub fn reach(rest: &Rest, y: f32) -> f32 {
    let tool = tool(rest);
    if tool == Tool::Tail {
        let (far, r) = tail(rest);
        return 0.92 * far + r;
    }
    // прыгая с лапой вперёд, зверь подаётся и всем телом
    let push = match tool { Tool::Kick => 0.45, Tool::Paw => 0.08, Tool::Wing => 0.15, _ => 0.0 } * height(rest);
    (0..rest.limbs.len()).filter(|i| fights(rest, *i)).map(|i| {
        let l = &rest.limbs[i];
        let all = if tool == Tool::Wing { 0.85 * span(l) } else { long(l) + l.ankle.distance(l.toe) };
        let off = if y.is_nan() { 0.0 } else { ((y - l.hip.y) / all).clamp(-0.85, 0.85) };
        // чего не хватает по высоте, то наполовину доберёт присевшее тело
        l.hip.z + all * (1.0 - off * off).sqrt() - 0.5 * short(l, y) + push
    }).fold(0.2, f32::max)
}

/// То же для укуса.
pub fn bite_reach(rest: &Rest, y: f32) -> f32 {
    let tip = bite_tip(rest);
    // на выпаде вперёд уходит и всё тело, тем дальше, чем длиннее ноги
    let legs = rest.limbs.iter().filter(|l| l.stand);
    let push = 0.28 * (legs.clone().map(|l| l.hip.y).sum::<f32>() / legs.count().max(1) as f32).max(0.15);
    if y.is_nan() || rest.nodes.is_empty() { tip.z + push } else { stoop(rest, tip, y).1 + push - 0.5 * y_low(rest, tip, y) }
}

/// Чем бьёт удар номер `n`: связка из трёх, третий самый тяжёлый.
fn choose(rest: &Rest, n: u8) -> (Way, f32) {
    let side = if n % 3 == 0 { -1.0 } else { 1.0 };
    match tool(rest) {
        Tool::Arm | Tool::Paw => {
            let has = |side: f32| (0..rest.limbs.len()).any(|i| fights(rest, i) && rest.limbs[i].side == side);
            match (has(1.0), has(-1.0)) {
                (true, true) => if n % 3 == 2 { (Way::Slam, 0.0) } else { (Way::Swipe, side) },
                (right, _) => ([Way::Swipe, Way::Back, Way::Slam][n as usize % 3], if right { 1.0 } else { -1.0 }),
            }
        }
        Tool::Wing => (Way::Wing, if n % 3 == 2 { 0.0 } else { side }),
        Tool::Kick if n % 3 == 2 && tailed(rest) => (Way::Tail, if n % 2 == 0 { 1.0 } else { -1.0 }),
        // без хвоста третий удар обеими ногами разом
        Tool::Kick => if n % 3 == 2 { (Way::Slam, 0.0) } else { (Way::Swipe, side) },
        Tool::Tail => (Way::Tail, if n % 2 == 0 { 1.0 } else { -1.0 }),
    }
}

/// Три положения руки: замах, середина, конец. Углы от направления удара: вбок наружу и вверх.
/// `skin`: далеко ли точка от своего тела.
fn keys(way: Way, tool: Tool, l: &RestLimb, hip: Vec3, aim: Vec2, low: f32, skin: &dyn Fn(Vec3) -> f32) -> [Pose; 3] {
    let s = l.side;
    // через своё тело рука не бьёт: дальше этого на чужую сторону её доворачивает само тело
    let aim = Vec2::new((aim.x * s).max(-0.30) * s, aim.y);
    let to = |az: f32, el: f32| Quat::from_rotation_y(aim.x + s * az) * Quat::from_rotation_x(-el) * Vec3::Z;
    // локоть держится там, куда его ведёт сама рука, и немного уходит наружу
    let rest = (l.ankle - l.hip).normalize_or(Vec3::NEG_Y);
    let crook = l.crook().normalize_or(Vec3::NEG_Z);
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
    // под таким углом вытянутая рука приходит на высоту цели; без цели бьёт чуть выше плеча
    let e = if aim.y.is_nan() { 0.10 } else { ((aim.y - hip.y) / (arm + l.ankle.distance(l.ball))).clamp(-0.85, 0.75).asin() };
    let deep = |el: f32| (el + e).max(low);
    match (tool, way) {
        // нога поджимается к брюху и выстреливает вперёд
        (Tool::Kick, _) => {
            let out = Vec3::new(0.15, 0.25, 0.60);
            let e = e.min(0.20);
            return [key(0.10, -0.95, 0.60, out), key(0.05, e - 0.12, 0.90, out), key(-0.05, e.max(low), 0.98, out)];
        }
        // на дыбах передние лапы поджаты, потом обрушиваются
        (Tool::Paw, Way::Slam) => {
            let out = Vec3::new(0.30, 0.0, 0.25);
            return [key(0.10, 0.10, 0.66, out), key(0.08, (-0.25 + e * 0.4).max(low), 0.96, out), key(0.05, (-1.05 + e * 0.3).max(low), 0.97, out)];
        }
        (Tool::Paw, Way::Swipe) => {
            let out = Vec3::new(0.45, 0.0, 0.10);
            let e = e.min(0.45);
            return [key(0.85, 0.30 + e * 0.3, 0.70, out), key(0.25, e, 0.97, out), key(-0.50, (e - 0.55).max(low), 0.84, out)];
        }
        _ => {}
    }
    match way {
        Way::Back => {
            let out = Vec3::new(0.8, 0.15, -0.35);
            [key(-0.95, 0.30 + e * 0.5, 0.52, out), key(0.12, e, 0.97, out), key(1.30, deep(-0.10), 0.86, out)]
        }
        Way::Slam => {
            let out = Vec3::new(0.85, -0.10, 0.10);
            [key(0.38, 1.18, 0.74, out), key(0.14, 0.38 + e * 0.5, 0.97, out), key(0.12, (-1.15 + e * 0.3).max(low), 0.97, out)]
        }
        _ => {
            let out = Vec3::new(0.85, -0.25, -0.30);
            [key(1.50, 0.82 + e * 0.3, 0.70, out), key(0.40, e + 0.06, 0.98, out), key(-0.62, deep(-0.50), 0.82, out)]
        }
    }
}

impl Blow {
    /// Начинает удар и раздаёт взмахи рукам. `floor`: высота земли под руками, `hips`: где сейчас плечи,
    /// `skin`: далеко ли точка от своего тела. Всё в осях зверя.
    pub fn start(rest: &Rest, arms: &mut [Arm], n: u8, aim: Vec2, floor: f32, hips: &[Vec3], skin: &dyn Fn(Vec3) -> f32) -> Blow {
        let ((way, side), tool) = (choose(rest, n), tool(rest));
        let mine = |i: usize| matches!(way, Way::Swipe | Way::Back | Way::Slam) && fights(rest, i) && (side == 0.0 || rest.limbs[i].side == side);
        let most = (0..rest.limbs.len()).filter(|i| mine(*i)).map(|i| long(&rest.limbs[i])).fold(0.0, f32::max);
        // длинная рука разгоняется дольше
        let k = if most > 0.0 { (most / 0.55).sqrt().clamp(0.80, 1.7) } else { ((rest.kilos.max(20.0) / 150.0).powf(0.12) * (0.75 + 0.25 * if way == Way::Tail { tail(rest).0 } else { 1.0 })).clamp(0.80, 1.5) };
        let tall = height(rest);
        let neck = (0.42 / neck_long(rest).max(0.05)).clamp(0.35, 1.0);
        // короткую руку до низкого опускает тело: приседает и кланяется
        let low = (0..rest.limbs.len()).filter(|i| mine(*i) && aim.y < rest.limbs[*i].hip.y).map(|i| short(&rest.limbs[i], aim.y)).fold(f32::MAX, f32::min);
        let dig = if low < f32::MAX { (low / tall.max(0.2)).min(1.0) } else { 0.0 };
        let k = k * (1.0 + 0.45 * dig * neck_long(rest));
        let times = match way {
            Way::Slam if tool == Tool::Paw => [0.28, 0.23, 0.30].map(|t| t * (tall / 0.85).sqrt().clamp(0.9, 1.4)),
            Way::Tail => [0.13, 0.40, 0.14],
            Way::Wing => [0.18, 0.18, 0.30],
            _ if tool == Tool::Kick => [0.17, 0.15, 0.30],
            // высокому приседать дальше
            Way::Slam => [0.21, 0.20, 0.32].map(|t| t * (tall / 0.85).sqrt().clamp(1.0, 1.5)),
            _ => [0.16, 0.20, 0.30],
        }
        .map(|t| t * k);
        let mut rank = 0;
        for (i, l) in rest.limbs.iter().enumerate().filter(|(i, _)| mine(*i)) {
            let reach = long(l) + l.ankle.distance(l.toe);
            let low = -((l.hip.y - floor) / reach.max(0.05)).clamp(-0.2, 1.0).asin();
            arms[i].start(0.045 * k * (rank / if way == Way::Slam { 2 } else { 1 }) as f32, times, keys(way, tool, l, hips[i], aim, low.max(-1.25), skin));
            rank += 1;
        }
        Blow { way, tool, side, t: 0.0, long: times, aim, on: true, stopped: None, neck, reach: 0.0, dig, hold: 0.0 }
    }

    /// Начинает укус. Руки при этом делают то, что делали. `floor`: высота земли под ногами в осях зверя.
    pub fn bite(rest: &Rest, n: u8, aim: Vec2, floor: f32) -> Blow {
        let way = rest.maw.map_or(Way::Huff, |m| match m.chew {
            Chew::Beak => Way::Peck,
            Chew::Jaws => Way::Snap,
            Chew::Trunk => Way::Whip,
        });
        let tip = bite_tip(rest);
        // целиться чуть ниже земли можно: на ней рот остановит походка. NAN остаётся собой
        let aim = if aim.y.is_nan() { aim } else { Vec2::new(aim.x, aim.y.max(floor - 0.15)) };
        let legs = rest.limbs.iter().filter(|l| l.stand);
        let tall = legs.clone().map(|l| l.hip.y).sum::<f32>() / legs.count().max(1) as f32;
        let neck = (0.42 / neck_long(rest).max(0.05)).clamp(0.35, 1.0);
        let reach = if aim.y.is_nan() { -0.10 } else { stoop(rest, tip, aim.y).0 };
        let dig = (y_low(rest, tip, aim.y) / tall.max(0.2)).min(1.0);
        // тяжёлая голова на длинной шее разгоняется дольше, и чем дальше ей вниз или вверх, тем больше нужно времени
        let far = if aim.y.is_nan() { 0.0 } else { 0.50 * ((aim.y - tip.y).abs() - 0.15).clamp(0.0, 1.5) };
        let k = ((rest.kilos.max(20.0) / 150.0).powf(0.12) * (0.82 + 0.36 * neck_long(rest))).clamp(0.85, 1.8) * (1.0 + (0.70 * reach.abs() + 0.35 * dig) * neck_long(rest) + far);
        let times = match way {
            Way::Peck => [0.13, 0.13, 0.22],
            Way::Whip => [0.20, 0.17, 0.32],
            Way::Huff => [0.10, 0.10, 0.22],
            _ => [0.17, 0.15, 0.27],
        }
        .map(|t| t * k);
        Blow { way, tool: Tool::default(), side: if n % 2 == 0 { 1.0 } else { -1.0 }, t: 0.0, long: times, aim, on: true, stopped: None, neck, reach, dig, hold: 0.0 }
    }

    /// Куда смотрит хобот на пути от замаха (вверх) к цели. `root`: откуда он растёт, `long`: длина, `floor`: земля.
    pub fn lash(&self, root: Vec3, long: f32, floor: f32, k: f32) -> Vec3 {
        let turn = Quat::from_rotation_y(self.aim.x);
        let at = |y: f32| turn * Vec3::new(0.0, y, (1.0 - y * y).sqrt());
        let up = if self.aim.y.is_nan() { -0.12 } else { (self.aim.y - root.y) / long };
        let y = 0.88 + (up.clamp(-0.95, 0.85) - 0.88) * k;
        at(y.max((floor - root.y) / long).clamp(-0.98, 0.98))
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
        self.on && self.stopped.is_none() && self.way.bites() && self.way != Way::Huff && (0.05..1.15).contains(&x)
    }

    /// Насколько зверь обернулся вокруг себя, рад: к концу удара ровно полный круг.
    pub fn spin(&self) -> Option<f32> {
        if !self.on || self.way != Way::Tail { return None }
        let [a, b, _] = self.long;
        Some(self.side * curve(self.t, &[(0.0, 0.0), (a, -0.35), (a + b, std::f32::consts::TAU)]))
    }

    /// Тот же поворот через `dt` секунд: земля нужна там, где зверь окажется.
    pub fn spin_soon(&self, dt: f32) -> Option<f32> {
        Blow { t: self.t + dt, ..*self }.spin()
    }

    /// Хвост, направленный под углом `at` от носа, сейчас проходит через цель: мимо неё он никого не задевает.
    pub fn tail_cuts(&self, at: f32) -> bool {
        self.on && self.way == Way::Tail && self.t > self.long[0] && {
            let off = (at - self.aim.x).rem_euclid(std::f32::consts::TAU);
            off.min(std::f32::consts::TAU - off) < 0.95
        }
    }

    /// Крыло стороны `side`: насколько оно во власти удара, на какой угол ушло вперёд, на сколько поднято, и может ли попасть.
    pub fn flap(&self, side: f32) -> (f32, f32, f32, bool) {
        if !self.on || self.way != Way::Wing || self.side != 0.0 && self.side != side { return (0.0, 0.0, 0.0, false) }
        let [a, b, c] = self.long;
        let much = curve(self.t, &[(0.0, 0.0), (0.9 * a, 1.0), (a + b, 1.0), (a + b + c, 0.0)]);
        let to = 1.30 - self.aim.x * side;
        let way = curve(self.t, &[(0.0, 0.0), (a, -0.45), (a + b, to), (a + b + c, 0.3)]);
        let up = curve(self.t, &[(0.0, 0.0), (a, 0.60), (a + b, -0.12), (a + b + c, 0.0)]);
        (much, way, up, (a..a + 1.05 * b).contains(&self.t))
    }

    /// Рот на укусе: 1 распахнут, −1 сомкнут до отказа, 0 как обычно.
    pub fn jaw(&self) -> f32 {
        if !self.on || !matches!(self.way, Way::Peck | Way::Snap) {
            return 0.0;
        }
        let [a, b, c] = self.long;
        let free = |t: f32| curve(t, &[(0.0, 0.0), (0.9 * a, 1.0), (a + 0.45 * b, 1.0), (a + 0.85 * b, -1.0), (a + b + 0.35 * c, -1.0), (a + b + c, 0.0)]);
        // достал: челюсти смыкаются тут же
        self.stopped.map_or_else(|| free(self.t), |(at, _)| curve(self.t - at, &[(0.0, free(at)), (0.05, -1.0), (0.05 + 0.4 * c, -1.0), (0.05 + 0.8 * c, 0.0)]))
    }

    pub fn stop_head(&mut self, held: Help) {
        self.stopped.get_or_insert((self.t, held));
    }

    pub fn help(&self) -> Help {
        if !self.on {
            return Help::default();
        }
        let [a, b, c] = self.long;
        if let Some((at, h)) = self.stopped {
            // голова упёрлась: дальше не лезет, а отскакивает и возвращается
            let k = curve(self.t - at, &[(0.0, 0.72), (0.13, -0.12), (0.13 + 0.7 * c, 0.0)]);
            let mut h = h;
            h.all().into_iter().for_each(|x| *x *= k);
            (h.hunt, h.whip, h.lash) = (h.hunt.max(0.0), h.whip.max(0.0), h.lash.max(0.0));
            return h;
        }
        let go = |wind: f32, hit: f32| curve(self.t, &[(0.0, 0.0), (a, wind), (a + b * 0.62, hit), (a + b, hit * 0.92), (a + b + c, 0.0)]);
        let s = self.side;
        // с длинной шеей наклон груди уносит голову далеко, поэтому кланяется такой зверь меньше
        let n = self.neck;
        let low = 0.45 + 0.55 * n;
        let reach = self.reach;
        match self.way {
            // подпрыгивает и откидывается назад: голова уходит из-под удара, вперёд летит нога
            Way::Swipe if self.tool == Tool::Kick => Help { twist: s * go(0.10, -0.16), push: go(-0.12, 0.50), drop: go(0.10, -0.14), rear: go(0.06, 0.34), neck: n * go(0.10, 0.22), ..Default::default() },
            // другая передняя лапа держит, грудь чуть вверх, шея назад
            Way::Swipe | Way::Back if self.tool == Tool::Paw => Help { twist: s * go(0.16, -0.24), push: go(-0.08, 0.42), drop: 0.3 * go(0.0, self.dig), rear: go(0.14, 0.06), neck: n * go(0.25, 0.20), ..Default::default() },
            Way::Slam if self.tool == Tool::Kick => Help { push: go(-0.14, 0.55), drop: go(0.14, -0.26), rear: go(0.08, 0.42), neck: n * go(0.10, 0.24), ..Default::default() },
            Way::Slam if self.tool == Tool::Paw => Help { push: go(-0.06, 0.44), drop: go(-0.06, 0.05), rear: go(0.62, -0.03), neck: n * go(0.10, 0.16), ..Default::default() },
            Way::Swipe => Help { twist: s * go(0.46, -0.56), bow: low * go(0.10, -0.20) - go(0.0, 0.35 * self.dig), push: go(-0.09, 0.20), guard: s * go(0.35, 1.0), drop: go(0.02, 0.07 + 0.6 * self.dig), ..Default::default() },
            Way::Back => Help { twist: s * go(-0.40, 0.50), bow: low * go(0.04, -0.08) - go(0.0, 0.35 * self.dig), push: go(-0.05, 0.14), guard: s * go(0.5, 0.7), drop: go(0.0, 0.6 * self.dig), ..Default::default() },
            Way::Slam => Help { bow: low * go(0.32, -0.78), drop: go(-0.04, 0.37), push: go(-0.08, 0.20), neck: n * go(0.16, -0.16), ..Default::default() },
            // оборачиваясь, приседает и чуть подпрыгивает, голова прижата
            Way::Tail => Help { drop: go(0.07, -0.10), push: go(-0.04, 0.10), neck: n * go(0.10, 0.10), ..Default::default() },
            Way::Wing => Help { twist: s * go(0.34, -0.40), bow: low * go(0.12, -0.16), push: go(-0.10, 0.18), neck: n * go(0.20, 0.10), drop: go(-0.02, 0.05), rear: go(0.10, 0.0), ..Default::default() },
            // шея собирается назад и вверх, потом выбрасывает рот в цель; голова смотрит туда же, куда летит
            Way::Peck | Way::Snap => {
                let wide = if self.way == Way::Snap { 1.0 } else { 0.6 };
                Help {
                    bow: go(0.08 * low, -0.10 * low - 0.45 * self.dig), push: go(-0.16, 0.34), neck: go(0.42 * n, BEND * reach), nod: go(0.32 * wide, reach - 0.10 * wide),
                    drop: go(0.02, 0.05 + 0.40 * self.dig), hunt: go(0.7, 1.0), lash: go(0.0, 1.0), ..Default::default()
                }
            }
            Way::Whip => {
                let on = curve(self.t, &[(0.0, 0.0), (0.8 * a, 1.0), (a + b, 1.0), (a + b + c, 0.0)]);
                let lash = curve(self.t, &[(a, 0.0), (a + b * 0.75, 1.0)]);
                Help { twist: s * go(0.10, -0.12), bow: go(0.08 * low, -0.10 * low - 0.45 * self.dig), push: go(-0.10, 0.24), neck: go(0.25 * n, 0.7 * BEND * reach), nod: go(0.25, 0.5 * reach), drop: go(0.0, 0.40 * self.dig), hunt: go(0.6, 1.0), whip: on, lash, ..Default::default() }
            }
            Way::Huff => Help { neck: go(0.10 * n, -0.10 * n), nod: go(0.16, -0.14), ..Default::default() },
        }
    }
}
