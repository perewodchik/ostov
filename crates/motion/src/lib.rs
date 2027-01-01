//! Походка. Заготовленных движений нет: каждая стопа ставится на землю и стоит там,
//! пока тело не пройдёт мимо, а ноги, хребет и хвост подстраиваются под стопы.
//!
//! Всё считается в осях зверя: +Z вперёд, +Y вверх, ноль на земле под серединой тела.
use creature::form::{knee, smooth};
use creature::glam::{Affine3A, Mat3, Quat, Vec2, Vec3};
use creature::rig::{BONES, Bind, Chew, HEAD, LIMB, LOOSE, OWN, OWNS, PER_LIMB, Rest, RestLimb, SPINE};

mod chain;
pub mod pose;
pub mod strike;
use strike::{Arm, Blow, Help, Pose};
pub mod hull;
pub mod weight;
pub mod wing;
pub use pose::Ask;
use pose::{Leg, Mien, Shape, Tuck};
pub use weight::Stance;

pub const GRAVITY: f32 = 9.8;
/// Насколько мягкое тело вминается в землю, м.
const SOFT: f32 = 0.02;
/// Насколько колено подтянутой ноги отходит вбок, рад.
const SPLAY: f32 = 0.34;

/// Куда и как движется тело. Это решает игрок или сеть, походка только слушается.
#[derive(Clone, Copy, Debug, Default)]
pub struct Drive {
    pub pos: Vec3,
    pub yaw: f32,
    pub vel: Vec3,
    pub air: bool,
    /// Куда смотрит голова относительно тела: вбок и вверх.
    pub look: Vec2,
    /// Стоит на столе редактора: поза покоя, как её лепят.
    pub desk: bool,
    /// Замри: его сейчас трогают руками.
    pub calm: bool,
}

#[derive(Clone, Copy, Debug)]
struct Foot {
    /// Где стоит стопа в мире.
    plant: Vec3,
    /// Идёт ли перенос: доля пути, откуда, как долго.
    swing: Option<(f32, Vec3, f32)>,
    /// Подъём пятки сейчас.
    roll: f32,
    lift: f32,
    /// Нога натянута до предела: пора отрывать.
    taut: bool,
    /// Срок опуститься уже прошёл.
    late: bool,
    yaw: f32,
    /// Где было бедро кадром раньше, в осях зверя.
    hip: Vec3,
    /// Где стопа лежит на самом деле, когда её положила поза, в мире, и какая там земля.
    spot: Vec3,
    floor: f32,
    /// Куда смотрит колено, пока ногой ведает поза.
    bent: Vec3,
}

impl Foot {
    /// Ещё нигде не стояла.
    const NEW: Foot = Foot { plant: Vec3::NAN, swing: None, roll: 0.0, lift: 0.0, taut: false, late: false, yaw: 0.0, hip: Vec3::ZERO, spot: Vec3::NAN, floor: f32::NAN, bent: Vec3::NAN };
}

/// Груз на пружине: догоняет место, где должен быть, проскакивает и качается.
/// Живёт в мире, поэтому сам отстаёт на поворотах и подпрыгивает на приземлении.
#[derive(Clone, Copy, Debug, Default)]
struct Bob {
    p: Vec3,
    v: Vec3,
    goal: Vec3,
    fresh: bool,
}

impl Bob {
    /// `rate`: качаний в секунду, `damp`: 1 без перехлёста, `drag`: насколько тормозит воздух.
    /// Отдаёт, на сколько груз сейчас не на месте.
    fn chase(&mut self, goal: Vec3, rate: f32, damp: f32, drag: f32, most: f32, dt: f32) -> Vec3 {
        if !self.fresh || goal.distance(self.goal) > 1.5 {
            *self = Bob { p: goal, v: Vec3::ZERO, goal, fresh: true };
        }
        let gv = if dt > 1e-4 { (goal - self.goal) / dt } else { Vec3::ZERO };
        let w = std::f32::consts::TAU * rate;
        let n = (dt * 240.0).ceil().max(1.0);
        let h = dt / n;
        for k in 1..=n as usize {
            let g = self.goal.lerp(goal, k as f32 / n);
            self.v += ((g - self.p) * w * w + (gv - self.v) * 2.0 * damp * w - self.v * drag) * h;
            self.p += self.v * h;
        }
        self.goal = goal;
        let off = (self.p - goal).clamp_length_max(most);
        if (self.p - goal).length() > most {
            self.p = goal + off;
            self.v = gv + (self.v - gv) * 0.5;
        }
        off
    }
}

/// Путь кулака или лба за этот кадр, в мире: по нему ищут, во что попали.
#[derive(Clone, Copy, Debug)]
pub struct Cut {
    /// Номер конечности, `None` у головы.
    pub limb: Option<usize>,
    pub root: Vec3,
    pub from: Vec3,
    pub to: Vec3,
    pub r: f32,
    /// Рука дошла до земли.
    pub low: bool,
}

pub struct Walker {
    pub rest: Rest,
    arms: Vec<Arm>,
    pub blow: Blow,
    /// Обернулся вокруг себя, рад, и тот же поворот для костей: они повёрнуты уже после всех расчётов.
    spin: f32,
    /// Сколько длился прошлый кадр: следующий будет примерно таким же.
    beat: f32,
    pub spun: Affine3A,
    tail_tip: Vec3,
    help: Help,
    pub cuts: Vec<Cut>,
    /// Где кулаки и лоб были кадром раньше, в мире.
    fists: Vec<Vec3>,
    /// Высота земли под руками, в мире.
    floor: Vec<f32>,
    /// Где конец рта и какая под ним земля, в мире. Нет рта, тогда лоб.
    maw: Vec3,
    under_maw: f32,
    /// Чужой удар качнул тело: вбок и вперёд.
    jolt: Vec2,
    jolt_v: Vec2,
    pub stance: Stance,
    /// На сколько туловище выше, чем слеплено: стоит и шагает зверь на почти прямых ногах, а не в полуприседе, см. [`tall`].
    tall: f32,
    /// То же, но плавно: зверь перекашивается под новой частью, а не прыгает.
    now: Stance,
    feet: Vec<Foot>,
    phase: f32,
    /// Высота земли под каждым позвонком и насколько зверь на ней лежит.
    bed: Vec<f32>,
    /// Она же без сглаживания: ниже неё тело не бывает.
    hard: Vec<f32>,
    /// То же под мордой и под каждой стопой там, где она сейчас.
    muzzle: f32,
    under: Vec<f32>,
    lay: f32,
    /// На сколько туловище сейчас ниже покоя.
    sag: f32,
    /// Сколько извивов прополз лежачий.
    crawl: f32,
    time: f32,
    speed: f32,
    /// Насколько зверь в пути: 0 стоит, 1 идёт.
    go: f32,
    turn: f32,
    yaw: f32,
    look: Vec2,
    calm: f32,
    /// Высота и наклон тела над землёй под ногами.
    rise: f32,
    pitch: f32,
    roll: f32,
    dip: f32,
    sink: f32,
    dip_v: f32,
    air: f32,
    /// Хвост посередине и на кончике, уши и всё, что болтается.
    tail: [Bob; 2],
    loose: Vec<Bob>,
    /// Подаёт голос: сколько уже, сколько всего и насколько открыт рот.
    cry: (f32, f32, f32),
    /// Злость и страх от 0 до 1: какие велели и какие сейчас на лице.
    want: Vec2,
    mood: Vec2,
    /// Рывок вперёд и торможение: тело вытягивается или собирается.
    vel: Vec3,
    surge: f32,
    surge_v: f32,
    /// То же вбок: толкнули, и тело заваливается в сторону, пока ноги догоняют.
    tilt: f32,
    tilt_v: f32,
    /// Крылья и полёт.
    pub flight: wing::Flight,
    /// О какой позе просят и что от неё сейчас видно.
    pub ask: Ask,
    /// Верхом: полуширина чужой спины и сколько от неё до земли, м.
    pub saddle: Option<(f32, f32)>,
    mien: Mien,
    fresh: bool,
    pub bones: Vec<Affine3A>,
}

/// Общая поза нескольких костей.
fn blend(bones: &[Affine3A], b: &Bind) -> Affine3A {
    let mut m = Affine3A::from_cols(creature::glam::Vec3A::ZERO, creature::glam::Vec3A::ZERO, creature::glam::Vec3A::ZERO, creature::glam::Vec3A::ZERO);
    for i in (0..4).filter(|i| b.share[*i] > 0.0) {
        let o = bones[b.bone[i] as usize];
        m.matrix3 += o.matrix3 * b.share[i];
        m.translation += o.translation * b.share[i];
    }
    m
}

/// Поворот без растяжения.
fn upright(m: &Affine3A) -> creature::glam::Mat3A {
    let y = m.matrix3.y_axis.normalize_or(creature::glam::Vec3A::Y);
    let z = (m.matrix3.z_axis - y * m.matrix3.z_axis.dot(y)).normalize_or(creature::glam::Vec3A::Z);
    creature::glam::Mat3A::from_cols(y.cross(z), y, z)
}

fn follow(now: &mut f32, to: f32, rate: f32, dt: f32) {
    *now += (to - *now) * (1.0 - (-rate * dt).exp());
}

fn wrap(a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (a + PI).rem_euclid(TAU) - PI
}

/// Оси кости: вдоль неё и в сторону сгиба.
fn axes(a: Vec3, b: Vec3, hint: Vec3) -> Mat3 {
    let y = (b - a).normalize_or(Vec3::NEG_Y);
    let z = (hint - y * hint.dot(y)).normalize_or(y.any_orthonormal_vector());
    Mat3::from_cols(y.cross(z), y, z)
}

fn carry(a0: Vec3, b0: Vec3, h0: Vec3, a1: Vec3, b1: Vec3, h1: Vec3) -> Affine3A {
    let r = axes(a1, b1, h1) * axes(a0, b0, h0).transpose();
    Affine3A::from_mat3_translation(r, a1 - r * a0)
}

fn about(p0: Vec3, q: Quat, p1: Vec3) -> Affine3A {
    Affine3A::from_rotation_translation(q, p1 - q * p0)
}

/// Рука с лишними суставами под такую позу: кости и где вышло запястье.
fn lay_chain(l: &RestLimb, hinge: Vec3, hip: Vec3, p: &Pose, bent: Vec3) -> ([Affine3A; PER_LIMB - 2], Vec3) {
    let wrist = hip + p.q * Vec3::Y * (p.r * l.long()).min(0.99 * l.long());
    let pin = (wrist - hip).cross(bent).normalize_or(p.q * Vec3::X);
    chain::pose(l, hinge, hip, wrist, pin)
}

fn span(l: &RestLimb) -> f32 {
    l.long() + l.ankle.distance(l.ball)
}

/// Плюсна задней ноги в игре стоит круче, чем слеплена: копытный и бегущий на пальцах держат её почти отвесно,
/// и голень над ней не валится назад. Тот, кто ходит всей ступнёй, остаётся как есть.
fn shank(l: &RestLimb) -> Vec3 {
    let s = l.ankle - l.ball;
    let back = (-s.z).atan2(s.y);
    if !l.hind || back <= 0.0 {
        return s;
    }
    Quat::from_rotation_x(back * (0.55 - 0.45 * smooth(0.40, 0.95, back))) * s
}

/// На сколько поднять туловище, чтобы задние ноги выпрямились, а передние ещё не вытянулись в струну.
fn tall(r: &Rest) -> f32 {
    let (mut want, mut room) = (0.0f32, f32::MAX);
    for l in r.limbs.iter().filter(|l| l.stand) {
        let long = l.hip.distance(l.knee) + l.lower();
        // паучьей ноге положено торчать коленом вбок
        if l.crook().normalize_or(Vec3::Z).z.abs() < 0.6 {
            return 0.0;
        }
        let ankle = l.ball + if l.hind { shank(l) } else { l.ankle - l.ball };
        let side = (l.hip - ankle).with_y(0.0).length();
        let rise = |much: f32| ((long * much).powi(2) - side * side).max(0.0).sqrt() - (l.hip.y - ankle.y);
        if l.hind {
            let back = (ankle.z - l.ball.z).abs().atan2(ankle.y - l.ball.y);
            want = want.max(rise(0.965 - 0.065 * smooth(0.2, 0.7, back)));
        }
        room = room.min(rise(0.982));
    }
    let h = r.limbs.iter().filter(|l| l.stand).map(|l| l.hip.y).fold(0.0, f32::max);
    want.min(room).clamp(0.0, 0.09 * h)
}

impl Walker {
    pub fn new(rest: Rest) -> Walker {
        let mut w = Walker {
            rest: Rest::default(),
            arms: vec![],
            blow: Blow::default(),
            spin: 0.0,
            beat: 1.0 / 60.0,
            spun: Affine3A::IDENTITY,
            tail_tip: Vec3::NAN,
            help: Help::default(),
            cuts: vec![],
            fists: vec![],
            floor: vec![],
            maw: Vec3::NAN,
            under_maw: f32::MIN,
            jolt: Vec2::ZERO,
            jolt_v: Vec2::ZERO,
            stance: Stance::default(),
            tall: 0.0,
            now: Stance::default(),
            feet: vec![],
            phase: 0.0,
            bed: vec![],
            hard: vec![],
            muzzle: f32::NAN,
            under: vec![],
            lay: 0.0,
            sag: 0.0,
            crawl: 0.0,
            time: 0.0,
            speed: 0.0,
            go: 0.0,
            turn: 0.0,
            yaw: 0.0,
            look: Vec2::ZERO,
            calm: 0.0,
            rise: 0.0,
            pitch: 0.0,
            roll: 0.0,
            dip: 0.0,
            sink: 0.0,
            dip_v: 0.0,
            air: 0.0,
            tail: [Bob::default(); 2],
            loose: vec![],
            cry: (0.0, 0.0, 0.0),
            want: Vec2::ZERO,
            mood: Vec2::ZERO,
            vel: Vec3::ZERO,
            surge: 0.0,
            surge_v: 0.0,
            tilt: 0.0,
            tilt_v: 0.0,
            flight: wing::Flight::default(),
            ask: Ask::default(),
            saddle: None,
            mien: Mien::default(),
            fresh: true,
            bones: vec![Affine3A::IDENTITY; BONES],
        };
        w.adopt(rest);
        w
    }

    /// Новое тело посреди шага: стопы остаются, где стояли, если пар столько же.
    pub fn adopt(&mut self, rest: Rest) {
        // ногу узнаём по бирке: в списке её могли переставить, и чужая стопа увела бы её через всё тело
        let was = |tag: u16, side: f32, i: usize, all: &[(u16, f32)], same: bool| {
            if tag == 0 { same.then_some(i) } else { all.iter().position(|o| *o == (tag, side)) }
        };
        let limbs: Vec<(u16, f32)> = self.rest.limbs.iter().map(|o| (o.tag, o.side)).collect();
        let soft: Vec<(u16, f32)> = self.rest.loose.iter().map(|o| (o.tag, o.side)).collect();
        if !self.fresh && self.feet.len() == self.rest.limbs.len() {
            let same = rest.limbs.len() == self.rest.limbs.len();
            let from: Vec<Option<usize>> = rest.limbs.iter().enumerate().map(|(i, l)| was(l.tag, l.side, i, &limbs, same)).collect();
            self.feet = from.iter().zip(&rest.limbs).map(|(k, l)| k.map_or(Foot { hip: l.hip, ..Foot::NEW }, |k| self.feet[k])).collect();
        } else {
            self.fresh = true;
        }
        if self.fists.len() != rest.limbs.len() + 1 {
            // рук стало больше или меньше: начатый удар к новым не подходит
            self.arms = vec![Arm::default(); rest.limbs.len()];
            self.fists = vec![Vec3::NAN; rest.limbs.len() + 1];
            self.blow.on = false;
        }
        let same = rest.loose.len() == self.loose.len();
        self.loose = rest.loose.iter().enumerate().map(|(i, l)| was(l.tag, l.side, i, &soft, same).and_then(|k| self.loose.get(k).copied()).unwrap_or_default()).collect();
        self.stance = Stance::of(&rest);
        self.tall = tall(&rest);
        self.mien.adopt(&rest);
        if self.fresh {
            self.now = self.stance;
        }
        self.rest = rest;
    }

    /// Свои часы: стадо не идёт в ногу и не дышит разом.
    pub fn stagger(&mut self, by: f32) {
        self.phase = by.rem_euclid(1.0);
        self.time = by.rem_euclid(1.0) * 40.0;
        self.crawl = by.rem_euclid(1.0);
    }

    /// Стоит на новом месте: стопы заново встают под тело, а мягкое не тянется с прежнего.
    pub fn wake(&mut self) {
        self.fresh = true;
        (self.bed, self.muzzle) = (vec![], f32::NAN);
        self.tail = [Bob::default(); 2];
        self.loose.iter_mut().for_each(|b| *b = Bob::default());
        (self.surge, self.surge_v, self.tilt, self.tilt_v) = (0.0, 0.0, 0.0, 0.0);
    }

    fn legs(&self) -> impl Iterator<Item = (usize, &RestLimb)> {
        self.rest.limbs.iter().enumerate().filter(|(_, l)| l.stand)
    }

    /// Высота бедра: от неё считается всё, что связано со скоростью.
    pub fn hip_height(&self) -> f32 {
        let (s, n) = self.legs().fold((0.0, 0.0), |a, (_, l)| (a.0 + l.hip.y, a.1 + 1.0));
        (s / f32::max(n, 1.0)).max(0.15)
    }

    /// Место в мире, над которым стопа `i` стоит в покое.
    fn neutral(&self, i: usize, d: &Drive) -> Vec3 {
        let l = &self.rest.limbs[i];
        // на бегу ноги сходятся под тело; в редакторе и стоя одна чуть впереди другой
        let run = smooth(0.8, 2.6, self.froude());
        let pair = self.rest.limbs[..i].iter().filter(|o| o.side == l.side && o.stand).count();
        let step = if (pair % 2 == 0) ^ l.hind { 0.07 } else { -0.07 } * l.side * l.hip.y * (1.0 - smooth(0.1, 0.4, self.speed)) * f32::from(!d.desk);
        let under = if d.desk { 0.0 } else { self.now.under };
        let apart = l.side * self.mien.spread(l) * l.hip.y;
        let p = Vec3::new(l.ball.x * (1.0 - 0.28 * run) + apart, 0.0, l.ball.z + step + under);
        d.pos + Quat::from_rotation_y(d.yaw) * p
    }

    fn froude(&self) -> f32 {
        self.speed * self.speed / (GRAVITY * self.hip_height())
    }

    /// Точки, под которыми походке нужна высота земли: сперва по одной на ногу и руку, потом под каждым позвонком,
    /// под мордой и под стопами там, где они сейчас, и последняя под ртом. Земля твёрдая для всего тела, а не только для лап.
    pub fn probes(&self, d: &Drive) -> Vec<Vec3> {
        // под рукой, которая бьёт, земля нужна там, куда она дотянулась
        let laid = self.mien.legs() > 0.0;
        let hand = |i: usize| self.arms.get(i).filter(|a| !self.rest.limbs[i].stand && (a.busy() || laid && self.rest.limbs[i].arm())).and(self.fists.get(i)).copied().filter(|p| p.is_finite());
        let turn = Quat::from_rotation_y(d.yaw);
        // после шага спина могла изогнуться: землю ищем под настоящим местом позвонка
        let bent = !self.fresh && !d.desk;
        let plain = self.spun.inverse();
        let bed = self.rest.nodes.iter().enumerate().map(|(i, n)| d.pos + turn * if bent && i < SPINE { plain.transform_point3(self.bones[i].transform_point3(*n)) } else { *n });
        let snout = self.rest.snout.0;
        let nose = (!self.rest.nodes.is_empty()).then(|| d.pos + turn * if bent { plain.transform_point3(self.bones[HEAD].transform_point3(snout)) } else { snout });
        let now = (0..self.rest.limbs.len()).map(|i| self.feet.get(i).map(|f| if f.spot.is_finite() { f.spot } else { f.plant }).filter(|p| p.is_finite()).unwrap_or_else(|| self.neutral(i, d)));
        (0..self.rest.limbs.len()).map(|i| hand(i).unwrap_or_else(|| self.goal(i, d))).chain(bed).chain(nose).chain(now).chain(self.round(d)).chain([if self.maw.is_finite() { self.maw } else { d.pos }]).collect()
    }

    /// Где окажутся позвонки, когда зверь ещё немного обернётся. Пока он не крутится, этих точек нет.
    fn round(&self, d: &Drive) -> Vec<Vec3> {
        let Some(to) = self.blow.spin_soon(self.beat).filter(|_| !self.fresh && !d.desk) else { return vec![] };
        // быстрее этого не крутится, см. whirl
        let to = self.spin + (to - self.spin).clamp(-26.0 * self.beat, 26.0 * self.beat);
        let turn = Affine3A::from_quat(Quat::from_rotation_y(d.yaw)) * self.tilted(to) * self.spun.inverse();
        self.rest.nodes.iter().enumerate().take(SPINE).map(|(i, n)| d.pos + turn.transform_point3(self.bones[i].transform_point3(*n)).with_y(0.0)).collect()
    }

    /// Поворот на `spin` в плоскости земли под зверем.
    fn tilted(&self, spin: f32) -> Affine3A {
        let tilt = Quat::from_rotation_x(-self.pitch) * Quat::from_rotation_z(self.roll);
        about(Vec3::Y * self.rise, tilt * Quat::from_rotation_y(spin) * tilt.inverse(), Vec3::Y * self.rise)
    }

    /// Доля цикла, когда стопа на земле, и длительность цикла.
    fn rhythm(&self) -> (f32, f32) {
        let (h, f) = (self.hip_height(), self.froude());
        let duty = 0.66 - 0.30 * smooth(0.25, 3.2, f);
        // дальше этого нога не достаёт
        let crouch = 1.0 - 0.07 * smooth(0.5, 1.6, f);
        let stretch = self.legs().map(|(_, l)| {
            let (long, high) = (0.985 * span(l), l.hip.y * crouch - l.ball.y);
            1.85 * (long * long - high * high).max(0.01 * h * h).sqrt()
        });
        let reach = stretch.fold((0.80 + 0.35 * smooth(0.3, 3.0, f)) * h, f32::min);
        let stride = (2.2 * h * f.max(0.02).powf(0.28)).min(reach / duty).max(0.3 * h);
        (duty, (stride / self.speed.max(0.25 * (GRAVITY * h).sqrt() * 0.5)).clamp(0.16, 2.2))
    }

    /// Куда встанет стопа, если начнёт опускаться сейчас.
    fn goal(&self, i: usize, d: &Drive) -> Vec3 {
        let (duty, cycle) = self.rhythm();
        let left = match self.feet.get(i).and_then(|f| f.swing) {
            Some((t, _, long)) => (1.0 - t) * long,
            None => 0.0,
        };
        let v = d.vel.with_y(0.0);
        let after = left + 0.5 * duty * cycle * smooth(0.02, 0.3, self.speed);
        // на повороте тело идёт по дуге: по прямой нога ставилась бы мимо, накрест перед другой
        let turned = Drive { yaw: d.yaw + self.turn * after * 0.8, pos: d.pos + self.arc(v, after), ..*d };
        self.neutral(i, &turned)
    }

    /// Куда тело уйдёт за `time` секунд, если будет так же поворачивать.
    fn arc(&self, v: Vec3, time: f32) -> Vec3 {
        Quat::from_rotation_y((0.5 * self.turn * time).clamp(-0.8, 0.8)) * v * time
    }

    /// Галоп бывает только у четвероногих. Двуногий на любой скорости бежит, а не скачет.
    fn gallop(&self) -> f32 {
        if self.legs().count().div_ceil(2) == 2 { smooth(2.9, 4.0, self.froude()) } else { 0.0 }
    }

    /// Ставит стопу не дальше, чем нога достанет в миг касания.
    fn within(&self, i: usize, d: &Drive, to: Vec3, left: f32) -> Vec3 {
        // стоя тело само осядет, если нога коротка
        let (Some(f), l, true) = (self.feet.get(i), &self.rest.limbs[i], self.speed > 0.12) else { return to };
        let hip = d.pos + self.arc(d.vel.with_y(0.0), left) + Quat::from_rotation_y(d.yaw + self.turn * left) * f.hip;
        let (long, high) = (span(l) * (0.995 - 0.035 * smooth(0.1, 0.6, self.speed)), hip.y - to.y - l.ball.y);
        let far = (long * long - high * high).max(0.0).sqrt();
        let off = (to - hip).with_y(0.0);
        (hip + off.clamp_length_max(far)).with_y(to.y)
    }

    /// Сдвиг фазы ноги. На шаге ноги идут по одной, на рыси парами накрест, на галопе передние и задние вместе.
    fn offset(&self, i: usize) -> f32 {
        let l = &self.rest.limbs[i];
        // пары считаются от задней к передней
        let rank = self.legs().filter(|(_, o)| o.side == l.side && o.at > l.at + 0.01).count() as f32;
        let f = self.froude();
        let (trot, gallop) = (smooth(0.35, 1.0, f), self.gallop());
        let pairs = self.legs().count().div_ceil(2);
        let along = if pairs < 2 { 0.0 } else { rank * (0.25 + 0.25 * trot) };
        // левая и правая и на галопе опускаются по очереди: разом они прыгали бы, как у кенгуру
        let across = 0.5 - 0.22 * gallop;
        (along + if l.side > 0.0 { 0.0 } else { across }).fract()
    }

    /// Шаг времени. `ground`: высота земли под точками из [`Walker::probes`].
    pub fn step(&mut self, dt: f32, d: &Drive, ground: &[f32]) {
        let dt = dt.clamp(0.0, 0.1);
        if self.rest.nodes.is_empty() {
            return;
        }
        if self.fresh {
            self.fresh = false;
            self.yaw = d.yaw;
            self.vel = d.vel;
            self.feet = (0..self.rest.limbs.len())
                .map(|i| Foot { plant: self.neutral(i, d).with_y(ground.get(i).copied().unwrap_or(d.pos.y)), yaw: d.yaw, hip: self.rest.limbs[i].hip, ..Foot::NEW })
                .collect();
        }
        for i in 0..self.feet.len() {
            if self.feet[i].plant.is_nan() {
                self.feet[i] = Foot { plant: self.neutral(i, d).with_y(ground.get(i).copied().unwrap_or(d.pos.y)), yaw: d.yaw, hip: self.rest.limbs[i].hip, ..Foot::NEW };
            }
        }
        // последняя точка под мордой, остальное как всегда
        let ground = match ground.split_last() {
            Some((under, rest)) if ground.len() > self.rest.limbs.len() => {
                self.under_maw = *under;
                rest
            }
            _ => ground,
        };
        // кости прошлого кадра нужны такими, какими были до разворота
        if self.spun != Affine3A::IDENTITY {
            let back = self.spun.inverse();
            self.bones.iter_mut().for_each(|b| *b = back * *b);
            self.spun = Affine3A::IDENTITY;
        }
        self.time += dt;
        let flat = d.vel.with_y(0.0).length();
        follow(&mut self.speed, flat, 9.0, dt);
        let turn = if dt > 0.0 { (wrap(d.yaw - self.yaw) / dt).clamp(-6.0, 6.0) } else { 0.0 };
        self.yaw = d.yaw;
        follow(&mut self.turn, turn, 7.0, dt);
        follow(&mut self.calm, f32::from(d.calm), 9.0, dt);
        let gaze = d.look * (1.0 - self.calm);
        follow(&mut self.look.x, gaze.x, 6.0, dt);
        follow(&mut self.look.y, gaze.y, 6.0, dt);

        let landed = self.air > 0.05 && !d.air;
        follow(&mut self.air, f32::from(d.air), if d.air { 14.0 } else { 30.0 }, dt);
        if landed {
            self.dip_v -= 0.35 * (-d.vel.y).clamp(0.0, 9.0).max(1.2) * self.hip_height().min(1.5);
            self.air = 0.0;
        }
        // приземление и толчок гасит пружина. Мелкими шагами: на редких кадрах крупный шаг раскачал бы её,
        // и зверь на миг садился бы до земли от каждой прилепленной детали
        let n = (dt / 0.015).ceil().clamp(1.0, 40.0);
        for _ in 0..n as u32 {
            self.dip_v += (-self.dip * 160.0 - self.dip_v * 17.0) * dt / n;
            self.dip = (self.dip + self.dip_v * dt / n).clamp(-0.32 * self.hip_height(), 0.1);
        }

        // разгон прижимает уши и вытягивает тело, торможение собирает его в комок
        let jolt = if dt > 1e-4 { Quat::from_rotation_y(-d.yaw) * ((d.vel - self.vel) / dt) } else { Vec3::ZERO };
        let push = jolt.z.clamp(-30.0, 30.0);
        // сам на повороте он клонится иначе, поэтому тут только то, что резче любого поворота
        let shove = jolt.x - jolt.x.clamp(-14.0, 14.0);
        self.tilt_v += (shove.clamp(-120.0, 120.0) * 0.55 - self.tilt * 90.0 - self.tilt_v * 9.0) * dt;
        self.tilt = (self.tilt + self.tilt_v * dt).clamp(-0.38, 0.38);
        self.vel = d.vel;
        self.surge_v += (push * 0.9 - self.surge * 110.0 - self.surge_v * 11.0) * dt;
        self.surge = (self.surge + self.surge_v * dt).clamp(-0.30, 0.30);

        // лёжа и нагнувшись он дышит и смотрит по-своему
        let ask = if self.gait_free() { self.ask } else { Ask { stoop: 0.0, ..self.ask } };
        self.mien.astride = self.saddle.is_some();
        let thud = self.mien.step(&ask, dt, d.air, d.desk, self.jolt.x + 0.4 * self.tilt);
        self.dip_v -= 1.1 * thud * self.hip_height().min(1.0);

        self.floor.clear();
        self.floor.extend((0..self.rest.limbs.len()).map(|i| ground.get(i).copied().unwrap_or(d.pos.y)));
        if d.desk {
            self.calm_down();
        }
        // пружина в подшагах: от медленных кадров её не разносит
        for _ in 0..4 {
            self.jolt_v += (-self.jolt * 150.0 - self.jolt_v * 13.0) * dt * 0.25;
            self.jolt += self.jolt_v * dt * 0.25;
        }
        let own = self.blow.tick(dt);
        // на столе поза та, что вылепили; на берегу вес берёт своё
        let to = if d.desk { Stance::default() } else { self.stance };
        for (now, to) in [(&mut self.now.under, to.under), (&mut self.now.tip, to.tip), (&mut self.now.list, to.list), (&mut self.now.fall, to.fall), (&mut self.now.drop, to.drop)] {
            follow(now, to, 3.5, dt);
        }

        let (n, m) = (self.rest.limbs.len(), self.rest.nodes.len());
        let under = ground.get(n..n + m).unwrap_or(&[]);
        let nose = ground.get(n + m).copied().unwrap_or(f32::NAN);
        // вверх сразу, вниз плавно: в землю морда не уходит ни на кадр
        if self.muzzle.is_finite() && nose < self.muzzle { follow(&mut self.muzzle, nose, 24.0, dt) } else { self.muzzle = nose }
        self.under.clear();
        self.under.extend_from_slice(ground.get(n + m + 1..).unwrap_or(&[]));
        for (f, y) in self.feet.iter_mut().zip(&self.under) {
            let y = y - d.pos.y;
            if !f.spot.is_finite() { f.floor = f32::NAN } else if f.floor.is_finite() { follow(&mut f.floor, y, 30.0, dt) } else { f.floor = f.plant.y - d.pos.y }
        }
        self.hard.clear();
        self.hard.extend_from_slice(under);
        if under.len() != self.bed.len() {
            self.bed = under.to_vec();
        }
        // камешек под брюхом сглаживается с соседями: тело не ломается о него углом
        for i in 0..under.len() {
            let near = |k: usize| under[k.min(under.len() - 1)];
            follow(&mut self.bed[i], (near(i.saturating_sub(1)) + 2.0 * under[i] + near(i + 1)) * 0.25, 24.0, dt);
        }
        let lies = if d.air || d.desk || self.bed.is_empty() { 0.0 } else { smooth(0.35, 0.75, self.now.fall).max(self.mien.down()) };
        let was = self.lay;
        follow(&mut self.lay, lies, if d.air { 6.0 } else { 14.0 }, dt);
        if self.mien.down() > 0.01 {
            // упавший без чувств из прыжка оседает не быстрее, чем падают
            self.lay = self.lay.min(was + 4.5 * dt);
        }

        self.wing_beat(dt, d);
        self.feet_step(dt, d, ground, landed);
        self.body(dt, own, d);
        self.dangle(dt, d);
        self.whirl(dt, d);
        self.bite_cut(d);
    }

    fn feet_step(&mut self, dt: f32, d: &Drive, ground: &[f32], landed: bool) {
        let h = self.hip_height();
        let (duty, cycle) = self.rhythm();
        let moving = self.speed > 0.12;
        let was = self.phase;
        if moving && !d.air {
            self.phase = (self.phase + dt / cycle).fract();
        }
        let advanced = (self.phase - was).rem_euclid(1.0);
        let flying = self.feet.iter().filter(|f| f.swing.is_some()).count();
        // стоя переступает по одной, начиная с самой неудобной
        let worst = (0..self.feet.len())
            .filter(|i| self.rest.limbs[*i].stand && self.feet[*i].swing.is_none())
            .map(|i| (i, self.neutral(i, d).with_y(0.0).distance(self.feet[i].plant.with_y(0.0))))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        for i in 0..self.feet.len() {
            let l = self.rest.limbs[i];
            if !l.stand {
                continue;
            }
            if d.desk {
                self.feet[i] = Foot { plant: self.neutral(i, d).with_y(d.pos.y), yaw: d.yaw, hip: l.hip, ..Foot::NEW };
                continue;
            }
            let left = self.feet[i].swing.map_or(0.0, |(t, _, long)| (1.0 - t) * long);
            let to = self.within(i, d, self.goal(i, d).with_y(ground.get(i).copied().unwrap_or(d.pos.y)), left);
            // а это место, до которого нога достаёт прямо сейчас
            let here = self.within(i, d, to, 0.0);
            let off = self.offset(i);
            let mine = (self.phase + off).fract();
            // своя дорожка: насколько сбоку от середины тела нога проносится мимо соседней
            let lane = (Quat::from_rotation_y(-d.yaw) * (self.neutral(i, d) - d.pos)).x * l.side;
            let away = self.neutral(i, d).with_y(0.0).distance(self.feet[i].plant.with_y(0.0));
            let f = &mut self.feet[i];
            if d.air {
                // в воздухе ноги поджаты и готовы встать
                let hang = d.pos + Quat::from_rotation_y(d.yaw) * Vec3::new(l.ball.x * 0.9, 0.24 * h, l.ball.z + if l.hind { -0.10 } else { 0.12 } * h * (1.0 + self.speed * 0.2));
                // в полёте вытянуты назад под хвост и летят вместе с телом
                let fly = self.flight.much;
                let back = d.pos + Quat::from_rotation_y(d.yaw) * Vec3::new(l.ball.x * 0.7, l.hip.y - 0.30 * (l.hip.y - l.ball.y), l.hip.z - 0.85 * (l.hip.y - l.ball.y));
                // за добычей тянутся вниз и чуть вперёд, а схватив, так её и держат
                let long = l.hip.y - l.ball.y;
                let low = d.pos + Quat::from_rotation_y(d.yaw) * Vec3::new(l.ball.x * 0.55, l.hip.y - 0.94 * long, l.hip.z + 0.22 * long);
                let hang = hang.lerp(back, fly).lerp(low, self.flight.grip * fly);
                f.plant += d.vel * dt * fly;
                f.plant = f.plant.lerp(hang, 1.0 - (-16.0 * dt).exp());
                f.swing = None;
                follow(&mut f.roll, 0.55 + 1.05 * fly * (1.0 - self.flight.grip), 10.0, dt);
                f.lift = 0.0;
                f.yaw = d.yaw;
                continue;
            }
            if landed {
                f.plant = to;
                f.swing = None;
                f.yaw = d.yaw;
            }
            let before = (mine - advanced).rem_euclid(1.0);
            // нога отрывается, когда её фаза переходит из опоры в перенос
            let turn = moving && before < duty && mine >= duty && advanced < 0.5;
            let start = match f.swing {
                // так и не дотянулась до земли, а пора уже снова вперёд
                Some(_) => f.late && turn,
                None if moving => turn || f.taut,
                None => away > 0.10 * h && flying == 0 && worst.is_some_and(|w| w.0 == i),
            };
            if start {
                f.swing = Some((0.0, f.plant + Vec3::Y * f.lift, if moving { (1.0 - duty) * cycle } else { 0.26 }));
                f.late = false;
            }
            if let Some((t, from, long)) = f.swing {
                // Нога, которая оторвалась раньше срока, всё равно опускается в свою очередь.
                // Иначе шаг сбивается, и обе ноги отталкиваются вместе
                let left = (1.0 - mine + advanced) * cycle;
                // срок вышел, а нога ещё в пути: ставит её на землю сразу, но не скачком
                f.late |= moving && (mine < advanced || t > 0.5 && mine < 0.5 * duty);
                let air = (1.0 - duty) * cycle;
                let long = if !moving { long } else if f.late { 0.75 * air } else { (left / (1.0 - t).max(0.02)).clamp(0.75 * air, 4.0) };
                let t = if f.late && t > 0.93 { 1.0 } else { t + dt / long.max(0.05) };
                if t >= 1.0 {
                    f.swing = None;
                    f.plant = here;
                    f.lift = 0.0;
                    f.yaw = d.yaw + self.turn * 0.1;
                } else {
                    f.swing = Some((t, from, long));
                    let e = smooth(0.0, 1.0, t) * 0.75 + t * 0.25;
                    f.plant = from.lerp(to, e);
                    // на повороте прямая от следа к следу прошла бы сквозь соседнюю ногу: стопа огибает её снаружи
                    let out = Quat::from_rotation_y(d.yaw) * Vec3::X * l.side;
                    let near = (lane - (f.plant - d.pos).dot(out)).clamp(0.0, 0.5 * h);
                    f.plant += out * near * (std::f32::consts::PI * t).sin();
                    let high = (1.0 - 0.45 * self.mien.stoop().max(self.mien.low())) * (0.10 + 0.13 * smooth(0.3, 3.0, self.speed * self.speed / (GRAVITY * h))) * h;
                    // через камень нога поднимается выше
                    let over = (to.y.max(from.y) - f.plant.y).max(0.0);
                    f.lift = (high + over) * (std::f32::consts::PI * t.powf(0.8)).sin();
                    // и то, что лежит посреди шага, стопа обходит сверху
                    f.lift = f.lift.max(self.under.get(i).map_or(0.0, |y| (y - f.plant.y).min(0.8 * h)));
                    f.yaw += wrap(d.yaw - f.yaw) * (1.0 - (-10.0 * dt).exp());
                }
            }
        }
    }

    /// `own`: сколько времени прошло для удара, он умеет застывать.
    fn body(&mut self, dt: f32, own: f32, d: &Drive) {
        use std::f32::consts::TAU;
        let (h, fr) = (self.hip_height(), self.froude());
        let home = Quat::from_rotation_y(-d.yaw);
        let local = |p: Vec3| home * (p - d.pos);
        let r = self.rest.clone();
        let mien = self.mien;
        let go_was = self.go;
        let (walk, run, gallop) = (go_was * (1.0 - smooth(0.6, 1.5, fr)), smooth(0.5, 1.6, fr), self.gallop());
        follow(&mut self.go, smooth(0.05, 0.6, self.speed), 5.0, dt);
        let go = self.go;

        // земля под ногами: общий подъём и наклон
        let (mut fore, mut aft, mut left, mut right, mut mean) = ((0.0, 0.0, 0.0f32), (0.0, 0.0, 0.0f32), (0.0, 0.0f32), (0.0, 0.0f32), (0.0, 0.0f32));
        let mid_z = (r.nodes[r.chest as usize].z + r.nodes[r.hip as usize].z) * 0.5;
        for (i, l) in r.limbs.iter().enumerate().filter(|(_, l)| l.stand) {
            // лапа, которой бьют, в воздухе: её высота склоном не считается
            let up = self.blow.on && !self.blow.way.bites() && strike::fights(&r, i);
            let y = if let Some(f) = self.floor.get(i).filter(|f| up && f.is_finite()) { f - d.pos.y } else { local(self.feet[i].plant).y };
            let g = if l.ball.z > mid_z { &mut fore } else { &mut aft };
            *g = (g.0 + y, g.1 + l.ball.z, g.2 + 1.0);
            let s = if l.side > 0.0 { &mut right } else { &mut left };
            *s = (s.0 + y, s.1 + 1.0);
            mean = (mean.0 + y, mean.1 + 1.0);
        }
        let (mut pitch, mut roll) = (0.0, 0.0);
        if fore.2 > 0.0 && aft.2 > 0.0 {
            pitch = ((fore.0 / fore.2 - aft.0 / aft.2) / (fore.1 / fore.2 - aft.1 / aft.2).max(0.1)).atan().clamp(-0.45, 0.45);
        }
        if left.1 > 0.0 && right.1 > 0.0 {
            roll = (right.0 / right.1 - left.0 / left.1).clamp(-0.3, 0.3) * 0.5;
        }
        if d.air {
            (pitch, roll) = ((d.vel.y * 0.05).clamp(-0.3, 0.3), 0.0);
            // пикирует мордой вниз, набирает высоту мордой вверх
            // тело вытягивается вдоль полёта, как бы круто оно ни стояло на земле
            let (a, b) = (r.nodes[r.chest as usize], r.nodes[r.hip as usize]);
            let slope = (a.y - b.y).atan2((a.z - b.z).max(0.05));
            pitch += ((d.vel.y * 0.055).clamp(-0.75, 0.25) - 0.8 * slope - pitch) * self.flight.much;
        }
        // лёг: наклон вбок у него тот же, что у земли, а не половина
        let laid = mien.down();
        roll *= 1.0 + laid;
        // лежачий повторяет землю: сколько нужно поднять каждый позвонок и насколько наклонить каждый кусок хребта
        let lay = if self.bed.len() == r.nodes.len() { self.lay } else { 0.0 };
        let (mut rest_on, mut fold) = (vec![], vec![]);
        if lay > 1e-3 {
            let (a, b) = (r.chest as usize, r.hip as usize);
            rest_on = (0..r.nodes.len()).map(|i| self.bed[i] - d.pos.y + r.girth[i].y - 0.015).collect::<Vec<f32>>();
            let slope = ((rest_on[a] - r.girth[a].y) - (rest_on[b] - r.girth[b].y)) / (r.nodes[a].z - r.nodes[b].z).max(0.1);
            // шея держится сама, но в гору не зарывается
            for i in 0..a {
                let own = rest_on[a] + r.nodes[i].y - r.nodes[a].y + slope * (r.nodes[i].z - r.nodes[a].z);
                rest_on[i] = own.max(rest_on[i]);
            }
            pitch += (slope.atan().clamp(-0.6, 0.6) - pitch) * lay;
            fold = r.nodes.windows(2).enumerate().map(|(i, w)| {
                let dz = (w[0].z - w[1].z).max(0.02);
                ((rest_on[i] - rest_on[i + 1]) / dz).atan() - ((w[0].y - w[1].y) / dz).atan()
            }).collect();
            // кто лёг сам, тот кладёт на землю и шею, а на боку лежит не брюхом, а рёбрами, бедром и плечом
            if laid > 1e-3 {
                let heel = mien.heel();
                let on = (0..r.nodes.len()).map(|i| {
                    let g = r.girth[i];
                    let legs = r.limbs.iter().filter(|l| l.host.is_none() && (l.at - i as f32).abs() < 0.8).map(|l| {
                        let v = l.hip - r.nodes[i];
                        (v.x.abs() * heel.sin().abs() - v.y * heel.cos() + 0.42 * l.thick * heel.sin().abs()) * heel.sin().abs()
                    });
                    self.bed[i] - d.pos.y + legs.fold(pose::stout(g, heel), f32::max) - 0.015
                }).collect::<Vec<f32>>();
                for (i, w) in r.nodes.windows(2).enumerate() {
                    let (back, up, long) = (w[0].z - w[1].z, (w[1].y - w[0].y) * heel.cos(), w[0].distance(w[1]).max(0.01));
                    let back = back + (back.hypot(w[1].y - w[0].y) - back) * heel.sin().powi(2);
                    let own = up.atan2(back) - ((on[i + 1] - on[i]) / long).clamp(-0.8, 0.8).asin();
                    fold[i] += (own - fold[i]) * laid * if i < a { mien.nape() } else { 1.0 };
                }
                for i in 0..on.len() {
                    rest_on[i] += (on[i] - rest_on[i]) * laid;
                }
            }
        }
        let ground = if d.air { 0.0 } else { mean.0 / mean.1.max(1.0) };
        follow(&mut self.rise, ground, 12.0, dt);
        follow(&mut self.pitch, pitch, 8.0, dt);
        follow(&mut self.roll, roll, 8.0, dt);

        let breath = mien.lungs.sin() * (1.0 + 0.9 * laid * (1.0 - 1.3 * mien.limp()));
        let beat = self.phase * TAU;
        // на шаге тело чуть приподнимается над опорной ногой, на бегу пружинит, на галопе качается
        let bob = -0.018 * h * walk * (2.0 * beat).cos() + 0.040 * h * run * (1.0 - gallop) * (2.0 * beat + 0.6).sin() + 0.055 * h * gallop * (beat + 0.4).sin();
        let crouch = -0.035 * h * run - 0.03 * h * gallop + if d.desk || d.air { 0.0 } else { self.tall * (1.0 - 0.6 * run) * (1.0 - mien.legs().max(mien.stoop())) * (1.0 - self.now.fall) * (1.0 - smooth(0.0, 0.2, self.help.drop)) };
        let rock = gallop * 0.085 * (beat + 1.9).sin();
        // в полёте на повороте ложится на крыло
        let fly = self.flight.much;
        let lean = (self.turn * self.speed * (0.022 + 0.045 * fly)).clamp(-0.22 - 0.55 * fly, 0.22 + 0.55 * fly);
        let sway = 0.012 * h * walk * beat.sin();
        let on_feet = if d.air { 0.3 } else { 1.0 };
        let mut lift = self.rise + self.dip + bob * (1.0 - 0.7 * self.now.fall) + crouch + 0.004 * breath * (1.0 - go) - self.now.drop * on_feet;
        // крылья вниз, тело вверх
        lift -= 0.07 * h * self.flight.effort * fly * (self.flight.beat + 0.4).sin();
        // тяжёлая сторона покачивается: зверь всё время ловит равновесие
        let teeter = self.now.fall * 0.03 * (self.time * 2.3).sin();
        let (tip, list) = ((self.now.tip + teeter) * on_feet * (1.0 - lay), self.now.list * on_feet);

        // удару помогает всё тело; пружинка между позами не даёт спине дёргаться, когда удары идут подряд
        let mut want = self.blow.help();
        for (now, to) in self.help.all().into_iter().zip(want.all()) {
            follow(now, *to, 42.0, dt);
        }
        let help = self.help;
        // кто кусает, смотрит в цель, а не по сторонам
        let look = (self.look * (1.0 - mien.busy())).lerp(Vec2::new((1.3 * self.blow.aim.x).clamp(-1.0, 1.0), 0.0), help.hunt);
        let raise = std::cell::Cell::new(0.0f32);
        let jolt = self.jolt;
        let set = std::cell::Cell::new(mien.whole());
        let limp = mien.limp();
        lift -= help.drop * h * if d.air { 0.0 } else { 1.0 - 0.5 * run };
        let shove = (Quat::from_rotation_y(self.blow.aim.x) * Vec3::Z * help.push * (1.0 - 0.6 * go) + Vec3::new(jolt.x, 0.0, jolt.y) * 0.30) * h;

        let nodes = &r.nodes;
        let last = nodes.len() as f32 - 1.0;
        let mid = (r.chest + r.hip) * 0.5;
        let flex = 0.16 * gallop * (beat + 0.7).sin();
        let wag = 0.055 * walk * beat.sin() + 0.03 * run * (1.0 - gallop) * beat.sin();
        let bend = (self.turn * 0.11).clamp(-0.4, 0.4);
        if lay > 1e-3 {
            let (i, f) = (mid as usize, mid.fract());
            let on = |v: &dyn Fn(usize) -> f32| v(i) * (1.0 - f) + v((i + 1).min(nodes.len() - 1)) * f;
            let down = on(&|k| rest_on[k]) - on(&|k| nodes[k].y) + 0.004 * breath * (1.0 - go) + 0.3 * self.dip.min(0.0);
            lift += (down - lift) * lay;
            self.sag = self.now.drop + self.sink + (-down - self.now.drop - self.sink) * lay;
        } else {
            self.sag = self.now.drop + self.sink;
        }
        let tilt = self.pitch;
        // сколько ещё наклонить хребет у позвонка `u`, чтобы он лёг
        let drape = |u: f32| -> f32 {
            if fold.is_empty() {
                return 0.0;
            }
            let k = (u - 0.5).clamp(0.0, fold.len() as f32 - 1.0);
            let i = k as usize;
            let own = fold[i] + (fold[(i + 1).min(fold.len() - 1)] - fold[i]) * k.fract();
            (own - tilt) * lay
        };
        // на столе хвост ходит чуть-чуть, под рукой замирает
        let hush = if d.desk { 0.40 } else { 1.0 } * (1.0 - self.calm);
        // кто лежит, тот ползёт извиваясь: волна бежит от головы к хвосту и цепляется за землю
        self.crawl = (self.crawl + self.speed * dt / (0.75 * (nodes[0].z - nodes[nodes.len() - 1].z).abs().max(0.4))).fract();
        let (slide, snake) = (self.crawl * TAU, self.now.fall * go * if d.air { 0.0 } else { 1.0 });
        // углы хребта у позвонка `u`: вбок и вверх
        let angles = |u: f32, whip: [Vec2; 2]| -> (f32, f32) {
            let set = set.get();
            let wave = snake * 0.42 * smooth(-1.0, 3.0, u) * (slide - u / last * TAU * 1.15).sin();
            if u <= mid {
                let t = ((mid - u) / mid).clamp(0.0, 1.0);
                let neck = smooth(r.chest, r.chest * 0.12, u);
                let core = smooth(mid, r.chest, u);
                (bend * t + wag * core + (look.x + set.curl) * neck + help.twist * (0.7 * core * (1.0 - neck) - 0.3 * neck) + wave, flex * core + (help.bow + 0.35 * raise.get()) * core * (1.0 - neck) + (help.neck + raise.get() + set.neck - 0.5 * jolt.y) * neck - set.arch * core + look.y * 0.6 * neck - 0.05 * gallop * neck + 0.028 * walk * neck * (2.0 * beat + 0.8).sin())
            } else {
                let core = smooth(mid, r.hip, u);
                let t = ((u - r.hip) / (last - r.hip)).clamp(0.0, 1.0);
                let quiet = (0.45 * 1.6 * (t * 3.6).sin() * t.sqrt() * (1.0 - 0.6 * go) + 0.10 * t * (self.time * 0.8 - t * 2.2).sin() * (1.0 - go)) * (1.0 - laid);
                let swing = (0.24 * walk + 0.30 * run) * t * (beat - t * 3.0).sin();
                // хвост опаздывает за поворотом и подхватывает качку
                let late = (self.turn * 0.20 * t).clamp(-0.7, 0.7);
                let up = -flex * core + t * (0.10 * run + 0.17 * run * (1.0 - gallop) * (2.0 * beat - 0.8 - t * 2.4).sin() + 0.24 * gallop * (beat - 1.2 - t * 2.2).sin()) + 0.015 * breath * t * (1.0 - go);
                // пружина хвоста: у корня гнётся середина груза, к концу догоняет кончик
                let own = whip[0].lerp(whip[1] * 1.5, t) * smooth(0.0, 0.35, t) * (1.0 - limp);
                let hold = smooth(0.0, 0.55, t);
                (-wag * core - bend * core + quiet * hush + swing + late + own.x + wave + set.wrap * t + set.wag * hold, (up + own.y) * (1.0 - lay) - set.tail * hold * (1.0 - 0.8 * lay) + set.arch * core * (1.0 - t) + 0.45 * limp * t)
            }
        };

        // в полёте и шея вытянута вперёд
        let stretch = {
            let (a, b, c) = (nodes[0], nodes[r.chest as usize], nodes[r.hip as usize]);
            let up = |a: Vec3, b: Vec3| (a.y - b.y).atan2((a.z - b.z).max(0.02));
            if r.chest < 1.0 { 0.0 } else { fly * 0.7 * (up(a, b) - up(b, c)).clamp(0.0, 1.4) }
        };
        // бедро должно доставать до каждой опорной стопы: если нет, тело оседает
        let base = |lift: f32| -> (Vec3, Quat) {
            let m = nodes[mid as usize].lerp(nodes[(mid as usize + 1).min(nodes.len() - 1)], mid.fract());
            let set = set.get();
            // грудь опускается вокруг задних ног, а не вокруг середины: круп остаётся на месте
            let (arm, tip2) = (mien.pivot() - m, (set.tip - help.rear * (1.0 - self.now.fall) * (1.0 - 1.2 * pitch.abs()).max(0.3)) * (1.0 - lay));
            let turn = Quat::from_rotation_x(tip2);
            let down = (arm - turn * arm).with_x(0.0) + Vec3::new(0.0, -set.low * (1.0 - lay) + set.hop, set.push * (1.0 - lay));
            (m + Vec3::new(sway, lift, 0.0) + shove + down, Quat::from_rotation_y(0.3 * help.twist + set.spin) * turn * Quat::from_rotation_x(-self.pitch - (rock + 0.55 * self.surge) * (1.0 - lay) + 0.7 * jolt.y + tip) * Quat::from_rotation_z(-lean + self.roll - list - self.tilt - 0.9 * jolt.x + set.roll))
        };
        let spine = |lift: f32, whip: [Vec2; 2], rear: Vec2| -> Vec<Affine3A> {
            let (p0, q0) = base(lift);
            let m0 = nodes[mid as usize].lerp(nodes[(mid as usize + 1).min(nodes.len() - 1)], mid.fract());
            let turn = |u: f32| {
                let (y, p) = angles(u, whip);
                // вверх и вниз по-настоящему: у того, кто на боку, это уже не вдоль спины
                let up = drape(u) + rear.x * smooth(r.chest + 0.8, r.chest * 0.4, u) + rear.y * smooth(r.hip - 0.3, r.hip + 1.2, u);
                let heel = mien.heel();
                let p = p - stretch * smooth(r.chest, r.chest * 0.3, u) + up * heel.cos();
                q0 * Quat::from_rotation_y(y + up * heel.sin()) * Quat::from_rotation_x(-p) * Quat::from_rotation_z(mien.shiver(u))
            };
            let mut out = vec![Affine3A::IDENTITY; nodes.len()];
            let up = mid.ceil() as usize;
            let (mut p, mut was, mut from) = (p0, m0, mid);
            for i in up..nodes.len() {
                p += turn((from + i as f32) * 0.5) * (nodes[i] - was);
                out[i] = about(nodes[i], turn(i as f32), p);
                (was, from) = (nodes[i], i as f32);
            }
            (p, was, from) = (p0, m0, mid);
            for i in (0..up).rev() {
                p += turn((from + i as f32) * 0.5) * (nodes[i] - was);
                out[i] = about(nodes[i], turn(i as f32), p);
                (was, from) = (nodes[i], i as f32);
            }
            out
        };
        let hold = |s: &[Affine3A], at: f32, p: Vec3| -> Vec3 {
            let i = (at as usize).min(s.len() - 2);
            let f = at - i as f32;
            s[i].transform_point3(p).lerp(s[i + 1].transform_point3(p), f)
        };
        let still = [Vec2::ZERO; 2];
        let mut back = spine(lift, still, Vec2::ZERO);
        if !d.air {
            let mut drop = 0.0f32;
            for (i, l) in r.limbs.iter().enumerate().filter(|(i, l)| l.stand && self.feet[*i].swing.is_none() && !self.arms[*i].busy()) {
                let hip = hold(&back, l.at, l.hip);
                let ball = local(self.feet[i].plant) + Vec3::Y * l.ball.y;
                let long = span(l) * 0.985;
                let side = (hip - ball).with_y(0.0).length();
                let most = (long * long - side * side).max(0.0).sqrt();
                drop = drop.max((hip.y - ball.y) - most);
            }
            // оседает быстро, но не рывком; что не достать и так, нога отпустит сама
            let to = drop.min(0.22 * h);
            let rate = if to > self.sink { 30.0 } else { 9.0 };
            follow(&mut self.sink, to * (1.0 - lay), rate, dt);
        } else {
            follow(&mut self.sink, 0.0, 9.0, dt);
        }
        if self.sink > 1e-4 {
            lift -= self.sink;
            back = spine(lift, still, Vec2::ZERO);
        }

        // череп держится за первый позвонок, но сам остаётся ровнее шеи
        let skull = |back: &[Affine3A], up: f32| -> Affine3A {
            let level = Quat::from_rotation_z(-lean * 0.4) * Quat::from_rotation_y(angles(0.0, still).0 + set.get().yaw) * Quat::from_rotation_x(-look.y - help.nod - 0.6 * raise.get() - 1.1 * jolt.y - 0.45 * self.pitch + 0.02 * breath * (1.0 - go) - up + set.get().face) * Quat::from_rotation_z(set.get().tilt + 1.3 * mien.shiver(-1.5));
            // без сил голова лежит так, как легла шея
            let level = level.slerp(Quat::from_mat3a(&back[0].matrix3), limp);
            about(nodes[0], level, back[0].transform_point3(nodes[0]))
        };
        let head = |back: &[Affine3A]| skull(back, 0.0);
        // рот ищет землю или ветку: сколько ещё нагнуться, решает то, где он при этом окажется
        if mien.bowed() && !d.air {
            let (p, bind, thick, trunk) = self.lips();
            let floor = if self.under_maw > f32::MIN { self.under_maw - d.pos.y } else { self.rise };
            let goal = floor + mien.height() + 0.7 * thick + 1.02 * trunk;
            let full = set.get();
            let own = mien.still();
            self.mien.seek(goal, dt, &|t| {
                set.set(Shape { jaw: 0.0, ..own.plus(mien.bow(t)) });
                let s = spine(lift, still, Vec2::ZERO);
                Walker::seat(&bind, p, &s, &head(&s)).y
            });
            set.set(full);
            set.set(self.mien.whole());
            back = spine(lift, still, Vec2::ZERO);
        }
        // голова, которая бьёт, в землю не входит: шея поднимается ровно настолько, насколько надо
        if self.blow.on && self.blow.way.bites() {
            let chest = nodes[r.chest as usize];
            let (tip, thick) = r.maw.filter(|m| m.chew != Chew::Trunk).map_or(r.snout, |m| (m.tip, m.r));
            let floor = self.under_maw - d.pos.y + 0.8 * thick;
            let from = head(&back).transform_point3(tip).y;
            // рот, который кусает, приходит ровно на высоту цели; хобот наводится сам, см. dangle
            let aim = Some(self.blow.aim.y).filter(|y| y.is_finite() && matches!(self.blow.way, strike::Way::Peck | strike::Way::Snap)).map(|y| from + (y - from) * help.lash);
            let goal = aim.unwrap_or(from).max(floor);
            for _ in 0..7 {
                let at = head(&back).transform_point3(tip);
                let off = goal - at.y;
                if off.abs() < 0.004 { break }
                let ahead = at.z - back[r.chest as usize].transform_point3(chest).z;
                // шея торчком выше уже не достанет, только запрокинется назад
                if off > 0.0 && at.y > floor && ahead < 0.55 * tip.distance(chest) { break }
                let lever = ahead.max(0.35 * tip.distance(chest)).max(0.1);
                raise.set((raise.get() + (off / lever).clamp(-0.4, 0.4)).clamp(-1.1, 1.5));
                back = spine(lift, still, Vec2::ZERO);
            }
        }

        // хвост: где он был бы сам, и где его держит пружина
        let mut shape = still;
        let world = Quat::from_rotation_y(d.yaw);
        let ends = [((r.hip + last) * 0.5).round() as usize, nodes.len() - 1];
        if last > r.hip + 1.5 {
            let root = back[r.hip as usize].transform_point3(nodes[r.hip as usize]);
            let mut whip = still;
            for (k, n) in ends.into_iter().enumerate() {
                let at = back[n].transform_point3(nodes[n]);
                let long = at.distance(root).max(0.05);
                let rate = [1.7, 1.05][k] / long.max(0.35).sqrt();
                let off = home * self.tail[k].chase(d.pos + world * at, rate, 0.24, 0.5, 0.55 * long, dt) * (1.0 - self.calm);
                // хвост ложится на землю, а не уходит в неё
                let low = (self.rise + 0.10 - at.y).min(0.0);
                whip[k] = Vec2::new(-off.x, -off.y.max(low)) / long;
            }
            shape = whip;
            back = spine(lift, whip, Vec2::ZERO);
        }

        // земля твёрдая для всего тела: сперва отгибаются шея с головой и хвост, а чего не хватило, на то поднимается туловище
        let mut nod = 0.0;
        if !d.desk && self.bed.len() == nodes.len() && self.hard.len() == nodes.len() {
            let floor = |k: usize| self.bed[k].max(self.hard[k] - SOFT) - d.pos.y;
            let low = |back: &[Affine3A], k: usize| -> f32 {
                let m = &back[k].matrix3;
                let g = r.girth[k];
                floor(k) - (back[k].transform_point3(nodes[k]).y - ((g.x * m.x_axis.y).powi(2) + (g.y * m.y_axis.y).powi(2)).sqrt()) - SOFT
            };
            let muzzle = if self.muzzle.is_finite() { self.muzzle - d.pos.y } else { f32::MIN };
            let snout = |back: &[Affine3A], up: f32| muzzle - (skull(back, up).transform_point3(r.snout.0).y - r.snout.1) - SOFT;
            let (a, b) = (r.chest as usize, (r.hip.ceil() as usize).min(nodes.len() - 1));
            let most = |v: &mut dyn Iterator<Item = f32>| v.fold(0.0f32, f32::max);
            let core = most(&mut (a..=b).map(|k| low(&back, k)));
            if core > 0.0 {
                lift += core;
                back = spine(lift, shape, Vec2::ZERO);
            }
            // во сколько раз надо отогнуть: делением пополам, поэтому без рывков и ровно до земли
            let least = |deep: &dyn Fn(f32) -> f32| -> f32 {
                let (from, to) = (deep(0.0), deep(1.0));
                if from <= 0.0 { return 0.0; }
                // место у самой груди шеей не поднять: из-за волоска в земле голову торчком не задираем, остаток поднимет туловище
                let goal = (to + 0.15 * (from - to)).max(0.0);
                let much = (from / 0.015).min(1.0);
                let (mut lo, mut hi) = (0.0f32, 1.0f32);
                for _ in 0..8 {
                    let t = (lo + hi) * 0.5;
                    if deep(t) > goal { lo = t } else { hi = t }
                }
                hi * much
            };
            let head = |t: f32| { let s = spine(lift, shape, Vec2::X * t * 1.2); most(&mut (0..a).map(|k| low(&s, k)).chain([snout(&s, t * 0.9)])) };
            let tail = |t: f32| { let s = spine(lift, shape, Vec2::NEG_Y * t * 1.1); most(&mut (b + 1..nodes.len()).map(|k| low(&s, k))) };
            let (x, y) = (least(&head), least(&tail));
            if x > 0.0 || y > 0.0 {
                nod = x * 0.9;
                let rear = Vec2::new(x * 1.2, y * -1.1);
                back = spine(lift, shape, rear);
                let left = most(&mut (0..nodes.len()).map(|k| low(&back, k)).chain([snout(&back, nod)]));
                if left > 0.0 {
                    lift += left;
                    back = spine(lift, shape, rear);
                }
            }
        }
        let skull = skull(&back, nod);

        for i in 0..SPINE {
            self.bones[i] = back.get(i).copied().unwrap_or(Affine3A::IDENTITY);
            // грудь дышит: раздаётся вширь вокруг своего позвонка
            if let Some(n) = nodes.get(i).filter(|_| i > 0) {
                let chest = (-((i as f32 - r.chest - 0.4) / 1.3).powi(2)).exp();
                let s = 1.0 + self.mien.puffed() * chest + 0.022 * chest * breath * (1.0 - 0.6 * self.calm);
                // удар о землю плющит, толчок вытягивает: объём при этом прежний
                let core = smooth(0.4, r.chest, i as f32) * smooth(last, r.hip, i as f32);
                let tall = 1.0 + core * (1.15 * self.dip / h).clamp(-0.20, 0.10);
                let long = 1.0 + core * (0.45 * self.surge).clamp(-0.09, 0.10);
                let side = 1.0 / (tall * long).sqrt();
                let form = Vec3::new(s * side, s * tall, 1.0 + (long - 1.0) * 0.6);
                self.bones[i] = self.bones[i] * Affine3A::from_translation(*n) * Affine3A::from_scale(form) * Affine3A::from_translation(-*n);
            }
        }
        self.bones[HEAD] = skull;

        self.cuts.clear();

        for (i, l) in r.limbs.iter().enumerate() {
            // рука на голове или на другой руке едет вместе с ними, а не с хребтом
            let host = l.host.map(|b| self.host(&b));
            let hip = host.map_or_else(|| hold(&back, l.at, l.hip), |m| m.transform_point3(l.hip));
            let k = (l.at.round() as usize).min(back.len() - 1);
            let trunk = Quat::from_mat3a(&upright(&host.unwrap_or(back[k])));
            let base = LIMB + i * PER_LIMB;
            self.feet[i].hip = hip;
            let posed = self.mien.legs();
            let (l1, l2) = (l.hip.distance(l.knee), l.lower());
            let crook = l.crook().normalize_or(if l.hind { Vec3::Z } else { Vec3::NEG_Z });
            // ось, вокруг которой нога сгибается: бедро качается поперёк неё и не выворачивается наизнанку
            let hinge = (l.ankle - l.hip).cross(crook).normalize_or(Vec3::X);
            if l.wing() {
                let floor = if d.desk || self.hard.is_empty() { f32::MIN } else { self.hard[k.min(self.hard.len() - 1)] - d.pos.y };
                self.wing(i, l, trunk, hip, floor, d);
                continue;
            }
            if !l.stand {
                // руки качаются навстречу ногам, на бегу поджаты
                let s = (beat + if l.side > 0.0 { 0.0 } else { TAU * 0.5 }).sin();
                let calm = (self.time * 1.1 + l.side).sin() * 0.02 * (1.0 - go);
                let arm = l1 + l2;
                let still = l.side * 0.05 * (1.0 - go);
                let to = Vec3::new(0.0, 0.06 * run + 0.05 * s.abs() * run + still + calm, (0.16 * walk + 0.24 * run) * s - 0.10 * run) * arm;
                let guard = (-l.side * help.guard).max(0.0);
                let to = to + Vec3::new(0.10 * l.side, 0.10, -0.34) * arm * guard;
                let wrist = trunk * (l.ankle - l.hip + to);
                let palm = trunk * Quat::from_rotation_x(0.10 * s * go + calm * 2.0);
                let (wrist, palm, bent) = if posed > 1e-3 || self.feet[i].bent.is_finite() { self.rest_arm(i, l, hinge, hip, (wrist, palm, trunk * crook), trunk, d, dt) } else { (wrist, palm, trunk * crook) };
                let gait = Pose::new(wrist, bent, (wrist.length() / arm).min(0.99));
                self.hand((dt, own), i, l, d, hip, hinge, gait, palm);
                continue;
            }
            let f = self.feet[i];
            let facing = Quat::from_rotation_y(set.get().spin) * Quat::from_rotation_y(wrap(f.yaw - d.yaw)).slerp(trunk, limp);
            let mut ball = Quat::from_rotation_y(set.get().spin) * local(f.plant) + Vec3::Y * (l.ball.y + f.lift + self.mien.lift(i));
            let shank = if d.desk { l.ankle - l.ball } else { shank(l) };
            let m = shank.length();
            // пятка поднимается, когда тело уходит вперёд, и складывается в переносе
            let long = l1 + l2 + m;
            let ahead = ((hip - ball).z - (l.hip - l.ball).z) / long;
            let want = match f.swing {
                Some((t, _, _)) => (0.35 + 0.65 * run) * (std::f32::consts::PI * t.powf(0.75)).sin() * 1.05,
                None => (ahead * 1.15).clamp(-0.22, 0.75),
            };
            if !d.air {
                follow(&mut self.feet[i].roll, want, 26.0, dt);
            }
            let heel = self.feet[i].roll;
            let mut dir = facing * Quat::from_rotation_x(heel) * (shank / m);
            let most = (l1 + l2) * 0.992;
            // лежачему ноги кладёт поза
            let mut laid = 0.0;
            if posed > 1e-3 {
                let t = match self.saddle {
                    Some((wide, drop)) => Leg::of(l, hinge).astride(l, hip, wide, drop),
                    None => self.tuck(i, l, hinge, hip, crook, trunk, d),
                };
                laid = t.much * posed;
                dir = dir.lerp(t.dir, laid).normalize_or(dir);
                ball = ball.lerp(t.ankle - t.dir * m, laid);
                // по пути ни стопа, ни пятка землю не режут
                let floor = self.saddle.map_or_else(|| self.foot_floor(i, d), |s| -s.1) + 0.02 * laid.min(0.5) * 2.0;
                ball.y = ball.y.max(floor + l.ball.y.min(0.3 * l.thick) * (1.0 - laid));
                let up = (floor + 0.02 - ball.y) / m.max(0.01);
                if dir.y < up { dir = (dir.with_y(0.0).normalize_or(Vec3::NEG_Z) * (1.0 - up * up).max(0.0).sqrt()).with_y(up) }
            }
            // нога коротка: пятка поднимается ровно настолько, чтобы достать, и без ступенек
            if (ball + dir * m).distance(hip) > most {
                let to = (hip - ball).normalize_or(Vec3::Y);
                let (mut lo, mut hi, from) = (0.0f32, 1.0f32, dir);
                for _ in 0..9 {
                    let t = (lo + hi) * 0.5;
                    dir = from.lerp(to, t).normalize_or(to);
                    if (ball + dir * m).distance(hip) > most { lo = t } else { hi = t }
                }
                dir = from.lerp(to, hi).normalize_or(to);
            }
            let mut ankle = ball + dir * m;
            // запас на один кадр пути вперёд
            let soon = hip + home * d.vel.with_y(0.0) * dt * 1.5;
            self.feet[i].taut = posed < 0.2 && soon.distance(ball) > (most + m) * 0.995 && (hip - ball).z > 0.0;
            if ankle.distance(hip) > most {
                // дальше нога не тянется: стопа отрывается сейчас, а не едет следом
                if self.feet[i].swing.is_none() && !d.air && posed < 0.2 && self.speed > 0.35 && ankle.distance(hip) > most + 0.002 * h {
                    let f = &mut self.feet[i];
                    let gone = d.pos + Quat::from_rotation_y(d.yaw) * (hip + (ball - hip).normalize() * (most + m) - Vec3::Y * l.ball.y);
                    f.plant = gone.with_y(gone.y.max(f.plant.y));
                    // не достал вперёд: дотянется через миг, тело едет навстречу. Новый шаг тут пропустил бы всю опору
                    (f.swing, f.late) = (Some((if ball.z > hip.z { 0.9 } else { 0.0 }, f.plant, 0.2)), ball.z > hip.z);
                }
                ankle = hip + (ankle - hip).normalize() * most;
            }
            let lean = facing.slerp(trunk, 0.35);
            let (bent, pin) = (lean * crook, lean * hinge);
            // куда смотрит колено, решает ось сустава: у приземистого зверя стопа заходит вперёд бедра,
            // и колено, которое просто смотрит вперёд, перекинулось бы на другую сторону
            let way = pin.cross((ankle - hip).normalize_or(Vec3::NEG_Y));
            let bent = if way.length() > 0.3 { way } else { bent };
            // чем сильнее нога подтянута, тем дальше колено отходит вбок: бедро обходит живот, а не режет его
            let tuck = l.hip.distance(l.ankle) / (l1 + l2) - ankle.distance(hip) / (l1 + l2);
            let splay = Quat::from_axis_angle((ankle - hip).normalize_or(Vec3::NEG_Y), -SPLAY * l.side * smooth(0.0, 0.35, tuck) * go * (3.0 * crook.z).clamp(-1.0, 1.0));
            let (mut bent, mut pin) = (splay * bent, splay * pin);
            if laid > 1e-3 || self.mien.stirred() || self.lay > 0.01 || self.feet[i].bent.is_finite() {
                if self.saddle.is_some() {
                    // колено наружу и вперёд: бедро обнимает чужую спину, а не режет её
                    let way = (ankle - hip).normalize_or(Vec3::NEG_Y);
                    let flat = |v: Vec3| (v - way * v.dot(way)).normalize_or(way.any_orthonormal_vector());
                    let (from, to) = (flat(bent), flat(Vec3::new(0.75 * l.side, 0.45, 0.65)));
                    let q = Quat::from_axis_angle(way, way.dot(from.cross(to)).atan2(from.dot(to)) * laid);
                    (bent, pin) = (q * bent, q * pin);
                }
                let floor = self.saddle.map_or_else(|| self.foot_floor(i, d), |s| -s.1);
                (bent, pin) = self.clear_knee(i, l, hip, ankle, (bent, pin), floor, laid, dt);
            }
            if l.extra > 0 {
                let (mut b, end) = chain::pose(l, hinge, hip, ankle, pin);
                if end.distance(hip) > ankle.distance(hip) + 1e-3 {
                    // теснее нога не складывается: плюсна отклоняется от бедра, а стопа стоит, где стояла
                    let (least, from) = (end.distance(hip), (ankle - ball) / m);
                    let away = (from - (hip - ball).normalize_or(Vec3::Y) * 2.0).normalize_or(from);
                    let (mut lo, mut hi) = (0.0f32, 1.0f32);
                    for _ in 0..12 {
                        let t = (lo + hi) * 0.5;
                        if (ball + from.lerp(away, t).normalize_or(away) * m).distance(hip) < least { lo = t } else { hi = t }
                    }
                    ankle = ball + from.lerp(away, hi).normalize_or(away) * m;
                    (b, _) = chain::pose(l, hinge, hip, ankle, pin);
                }
                self.bones[base..base + 2].copy_from_slice(&b[..2]);
                self.bones[base + 4..base + PER_LIMB].copy_from_slice(&b[2..]);
            } else {
                let kn = knee(hip, ankle, l1, l2, bent);
                self.bones[base] = carry(l.hip, l.knee, hinge, hip, kn, pin);
                self.bones[base + 1] = carry(l.knee, l.ankle, hinge, kn, ankle, pin);
            }
            self.bones[base + 2] = carry(l.ankle, l.ball, hinge, ankle, ball, facing * hinge);
            // пальцы лежат на земле, а в воздухе свисают
            let droop = if d.air || f.swing.is_some() { (heel * 0.9).clamp(0.0, 0.9) } else { 0.0 };
            let at = ankle + (ball - ankle).normalize_or(Vec3::NEG_Y) * m;
            self.bones[base + 3] = about(l.ball, facing * Quat::from_rotation_x(droop * (1.0 - posed)), at);
            self.feet[i].spot = if posed > 1e-3 { d.pos + world * at } else { Vec3::NAN };
            if !d.desk && strike::fights(&r, i) {
                self.paw((dt, own), i, l, d, hip, hinge, (ankle, bent));
            }
        }
    }

    /// Нога, которой дерутся: пока не бьёт, шагает как шла, а ударив, возвращается в свой шаг.
    fn paw(&mut self, time: (f32, f32), i: usize, l: &RestLimb, d: &Drive, hip: Vec3, hinge: Vec3, (ankle, bent): (Vec3, Vec3)) {
        let base = LIMB + i * PER_LIMB;
        let arm = l.long();
        let gait = Pose::new(ankle - hip, bent, (ankle.distance(hip) / arm).min(0.99));
        if !self.arms[i].waits() {
            self.arms[i].step(time.1, gait);
            self.arms[i].shown = gait;
            self.fists[i] = Vec3::NAN;
            return;
        }
        let own: [Affine3A; PER_LIMB] = self.bones[base..base + PER_LIMB].try_into().unwrap();
        self.hand(time, i, l, d, hip, hinge, gait, Quat::from_mat3a(&own[2].matrix3));
        let much = self.arms[i].much;
        if much <= 0.0 {
            self.bones[base..base + PER_LIMB].copy_from_slice(&own);
            return;
        }
        // пальцы отрываются от земли вслед за лапой
        let grip = self.bones[base + 2];
        let (from, to, ball) = (Quat::from_mat3a(&own[3].matrix3), Quat::from_mat3a(&grip.matrix3), grip.transform_point3(l.ball));
        // но в землю при этом не смотрят
        let floor = self.floor[i] - d.pos.y - 0.02;
        let mut t = much;
        while t < 1.0 && (ball + from.slerp(to, t) * (l.toe - l.ball)).y < floor { t = (t + 0.1).min(1.0) }
        self.bones[base + 3] = about(l.ball, from.slerp(to, t), ball);
    }

    /// Оборачивает готового зверя вокруг себя, в плоскости земли под ним, и смотрит, что задел хвост.
    fn whirl(&mut self, dt: f32, d: &Drive) {
        match self.blow.spin() {
            Some(to) => self.spin += (to - self.spin).clamp(-26.0 * dt, 26.0 * dt),
            None => {
                self.spin = wrap(self.spin);
                self.spin -= self.spin.clamp(-14.0 * dt, 14.0 * dt);
            }
        }
        self.beat = dt.max(1e-3);
        let was = std::mem::replace(&mut self.tail_tip, Vec3::NAN);
        self.spun = Affine3A::IDENTITY;
        if self.spin.abs() > 1e-4 {
            self.spun = self.tilted(self.spin);
            // хвост и голова проносятся над чужой землёй: приподнимаемся ровно настолько, чтобы её не задеть
            let skip = self.rest.limbs.len();
            let deep = self.rest.nodes.iter().zip(self.under.get(skip..).unwrap_or(&[])).enumerate().take(SPINE).map(|(i, (n, y))| {
                let (m, g) = (self.spun * self.bones[i], self.rest.girth[i]);
                y - d.pos.y - (m.transform_point3(*n).y - ((g.x * m.matrix3.x_axis.y).powi(2) + (g.y * m.matrix3.y_axis.y).powi(2)).sqrt()) - SOFT
            }).fold(0.0f32, f32::max);
            self.spun = Affine3A::from_translation(Vec3::Y * deep.min(0.7f32.max(self.hip_height()))) * self.spun;
            let spun = self.spun;
            self.bones.iter_mut().for_each(|b| *b = spun * *b);
        }
        let last = self.rest.nodes.len().min(SPINE) - 1;
        if self.blow.on && self.blow.way == strike::Way::Tail {
            let home = Quat::from_rotation_y(d.yaw);
            let tip = self.bones[last].transform_point3(self.rest.nodes[last]);
            let root = self.bones[(self.rest.hip as usize).min(last)].transform_point3(self.rest.nodes[(self.rest.hip as usize).min(last)]);
            self.tail_tip = d.pos + home * tip;
            if was.is_finite() && self.blow.tail_cuts(tip.x.atan2(tip.z)) {
                self.cuts.push(Cut { limb: None, root: d.pos + home * root, from: was, to: self.tail_tip, r: 1.5 * strike::tail(&self.rest).1, low: false });
            }
        }
    }

    /// Земля под стопой, которую положила поза, в осях зверя.
    fn foot_floor(&self, i: usize, d: &Drive) -> f32 {
        let f = &self.feet[i];
        if f.floor.is_finite() { f.floor } else { f.plant.y - d.pos.y }
    }

    /// Куда поза кладёт ногу или руку `i`.
    #[allow(clippy::too_many_arguments)]
    fn tuck(&mut self, i: usize, l: &RestLimb, hinge: Vec3, hip: Vec3, crook: Vec3, trunk: Quat, d: &Drive) -> Tuck {
        let leg = Leg::of(l, hinge);
        let floor = self.foot_floor(i, d);
        let k = (l.at.round() as usize).min(self.rest.girth.len() - 1);
        let mid = (self.rest.nodes[self.rest.chest as usize].z + self.rest.nodes[self.rest.hip as usize].z) * 0.5;
        let limp = self.mien.limp();
        let a = leg.fold(l, hip, floor, self.rest.girth[k].x, crook);
        if limp < 1e-3 {
            return a;
        }
        let heel = self.mien.heel().sin().abs();
        let b = leg.flop(l, hip, floor, trunk, heel, self.mien.flank() == l.side, (4.0 * (l.hip.z - mid) / self.hip_height()).clamp(-1.0, 1.0));
        Tuck { ankle: a.ankle.lerp(b.ankle, limp), dir: a.dir.lerp(b.dir, limp).normalize_or(b.dir), much: a.much + (b.much - a.much) * limp }
    }

    /// Колено лежачего не режет ни бок, ни землю и не перекидывается на другую сторону за один кадр.
    #[allow(clippy::too_many_arguments)]
    fn clear_knee(&mut self, i: usize, l: &RestLimb, hip: Vec3, ankle: Vec3, (bent, pin): (Vec3, Vec3), floor: f32, laid: f32, dt: f32) -> (Vec3, Vec3) {
        let way = (ankle - hip).normalize_or(Vec3::NEG_Y);
        let flat = |v: Vec3| (v - way * v.dot(way)).normalize_or(way.any_orthonormal_vector());
        let (l1, l2) = (l.hip.distance(l.knee), l.lower());
        let from = flat(bent);
        let (mut to, much) = (from, (3.0 * laid).min(1.0));
        for _ in 0..6 {
            let kn = knee(hip, ankle, l1, l2, to);
            let far = (kn - hip.lerp(ankle, 0.5)).length().max(0.05 * l1);
            let (off, n) = self.skin(kn);
            let out = (0.45 * l.thick - off).clamp(0.0, 0.4 * l1);
            // из земли выходит вбок и вверх: только вверх оно застряло бы ровно под ногой
            let up = (floor + 0.30 * l.thick - kn.y).clamp(0.0, 0.4 * l1);
            to = flat(to + (n * out + Vec3::new(0.6 * l.side, 1.0, 0.0) * up) * (much / far));
        }
        // угол колена вокруг ноги, считая от самого верха. Ниже какого-то оно уже под землёй, и путь туда закрыт:
        // если надо на другую сторону, колено проходит верхом
        let up = flat(Vec3::Y);
        let side = way.cross(up);
        let angle = |v: Vec3| v.dot(side).atan2(v.dot(up));
        let mid = knee(hip, ankle, l1, l2, up);
        let far = (mid - hip).reject_from_normalized(way);
        // земля под коленом на склоне не та, что под стопой
        let floor = floor + self.lay * (self.pitch.tan() * (mid.z - ankle.z) + self.roll.tan() * (mid.x - ankle.x));
        let room = (floor + 0.25 * l.thick * much - (mid.y - far.y)) / far.y.max(1e-4);
        let most = if room <= -1.0 { std::f32::consts::PI } else { room.min(1.0).acos() };
        let mut now = angle(to).clamp(-most, most);
        let (was, mut done) = (self.feet[i].bent, true);
        if was.is_finite() {
            let old = angle(flat(was));
            let old = old + (old.clamp(-most, most) - old).clamp(-0.35, 0.35);
            let gap = if most > 3.0 { wrap(now - old) } else { now - old };
            let step = 11.0 * dt;
            done = gap.abs() <= step;
            now = old + gap.clamp(-step, step);
        }
        let to = up * now.cos() + side * now.sin();
        let busy = laid > 1e-3 || self.mien.stirred() || self.lay > 0.01;
        self.feet[i].bent = if busy || !done { to } else { Vec3::NAN };
        let q = Quat::from_axis_angle(way, way.dot(from.cross(to)).atan2(from.dot(to)));
        (q * bent, q * pin)
    }

    /// Рука лежачего: вытянута вперёд по земле, а без сознания валяется.
    #[allow(clippy::too_many_arguments)]
    fn rest_arm(&mut self, i: usize, l: &RestLimb, hinge: Vec3, hip: Vec3, (wrist, palm, bent): (Vec3, Quat, Vec3), trunk: Quat, d: &Drive, dt: f32) -> (Vec3, Quat, Vec3) {
        let floor = self.floor[i] - d.pos.y;
        self.feet[i].floor = floor;
        let t = self.tuck(i, l, hinge, hip, l.crook().normalize_or(Vec3::NEG_Z), trunk, d);
        // короткой руке до земли не достать: она остаётся прижатой к груди
        let long = l.long();
        let near = 1.0 - smooth(0.70, 1.0, (hip.y - floor) / long);
        let much = self.mien.legs() * near.max(self.mien.limp()) * t.much;
        let flat = (t.dir * -1.0).with_y(-0.10).normalize_or(Vec3::Z);
        let grip = Quat::from_rotation_arc((trunk * (l.toe - l.ankle)).normalize_or(Vec3::Z), flat) * trunk;
        let wrist = wrist.lerp(t.ankle - hip, much);
        let (bent, _) = self.clear_knee(i, l, hip, hip + wrist, (bent, trunk * hinge), floor, much, dt);
        (wrist, palm.slerp(grip, much), bent)
    }

    /// Рука: там, где её держит походка, или на пути удара.
    #[allow(clippy::too_many_arguments)]
    fn hand(&mut self, (dt, own): (f32, f32), i: usize, l: &RestLimb, d: &Drive, hip: Vec3, hinge: Vec3, gait: Pose, palm: Quat) {
        let base = LIMB + i * PER_LIMB;
        let (l1, l2) = (l.hip.distance(l.knee), l.lower());
        let arm = l1 + l2;
        // плечо и предплечье под такую позу
        let lay = |p: &Pose, bent: Vec3| -> (Affine3A, Affine3A, Vec3) {
            if l.extra > 0 {
                let (b, wrist) = lay_chain(l, hinge, hip, p, bent);
                return (b[0], b[1], wrist);
            }
            let wrist = hip + p.q * Vec3::Y * (p.r * arm).clamp((l1 - l2).abs() + 0.02 * arm, 0.99 * arm);
            let elbow = knee(hip, wrist, l1, l2, bent);
            let pin = (wrist - hip).cross(bent).normalize_or(p.q * Vec3::X);
            (carry(l.hip, l.knee, hinge, hip, elbow, pin), carry(l.knee, l.ankle, hinge, elbow, wrist, pin), wrist)
        };
        let mut pose = self.arms[i].step(own, gait);
        let (much, flick, cuts) = (self.arms[i].much, self.arms[i].flick, self.arms[i].cuts);
        let mut bent = pose.q * Vec3::Z;
        let (mut upper, mut fore, mut wrist) = lay(&pose, bent);
        let mut grip = palm;
        let mut low = false;
        // ниже всего у кисти: костяшки, когти или запястье
        let foot = l.ball.distance(l.toe);
        let floor = self.floor[i] - d.pos.y;
        let lowest = |wrist: Vec3, grip: Quat| [(l.ball, 0.30 * foot), (l.toe, 0.10 * foot), (l.ankle, 0.30 * l.thick)].iter().map(|(p, r)| (wrist + grip * (*p - l.ankle)).y - r).fold(f32::MAX, f32::min);
        if much > 0.0 || !d.desk && lowest(wrist, palm) < floor {
            // кисть держится за предплечье так же, как в покое, и сгибается вслед за махом
            let (_, still, _) = lay(&gait, gait.q * Vec3::Z);
            let own = Quat::from_mat3a(&still.matrix3).inverse() * palm;
            let own = own.slerp(Quat::IDENTITY, 0.7 * much);
            let home = Quat::from_rotation_y(d.yaw);
            // кто и в покое прижимает руку к телу, того дальше не отталкиваем
            let ease = self.skin(hip + gait.q * Vec3::Y * gait.r * arm + palm * (l.ball - l.ankle)).0.max(-0.3 * arm);
            for _ in 0..3 {
                let whip = Quat::from_axis_angle(pose.q * Vec3::X, -flick);
                grip = whip * Quat::from_mat3a(&fore.matrix3) * own;
                // земля: ни костяшки, ни когти в неё не входят
                let deep = floor - lowest(wrist, grip);
                low |= deep > -0.05;
                let mut to = wrist + Vec3::Y * deep.max(0.0);
                // своё тело: кисть и локоть обходят его снаружи
                for (at, room, elbow) in [(to + grip * (l.ball - l.ankle), (0.45 * foot).min(ease), false), (upper.transform_point3(l.knee), 0.42 * l.thick, true), ((upper.transform_point3(l.knee) + to) * 0.5, 0.36 * l.thick, true)] {
                    let (off, n) = self.skin(at);
                    let push = (room - off).clamp(0.0, 0.25 * arm) * much;
                    if push > 0.0 {
                        if elbow { bent = (bent + n * push / l1 * 1.6).normalize_or(bent) } else { to += n * push }
                    }
                }
                let v = to - hip;
                pose = Pose { q: Pose::new(v, bent, 1.0).q, r: v.length() / arm };
                bent = pose.q * Vec3::Z;
                (upper, fore, wrist) = lay(&pose, bent);
            }
            // быстрее руки не бывают: если телу пришлось резко отвести руку, она доедет за пару кадров
            let (was, fast) = (self.arms[i].shown, dt.max(1.0 / 120.0));
            let jump = was.q.angle_between(pose.q);
            if jump > 36.0 * fast || (was.r - pose.r).abs() > 9.0 * fast {
                pose.q = was.q.slerp(pose.q, (36.0 * fast / jump.max(1e-4)).min(1.0));
                pose.r = was.r + (pose.r - was.r).clamp(-9.0 * fast, 9.0 * fast);
                (upper, fore, wrist) = lay(&pose, pose.q * Vec3::Z);
                grip = Quat::from_axis_angle(pose.q * Vec3::X, -flick) * Quat::from_mat3a(&fore.matrix3) * own;
            }
            let fist = d.pos + home * (wrist + grip * (l.ball - l.ankle));
            let was = self.fists[i];
            if cuts && was.is_finite() {
                self.cuts.push(Cut { limb: Some(i), root: d.pos + home * hip, from: was, to: fist, r: (0.8 * l.ball.distance(l.toe)).max(0.08), low });
            }
            self.fists[i] = fist;
        } else {
            self.fists[i] = d.pos + Quat::from_rotation_y(d.yaw) * (wrist + grip * (l.ball - l.ankle));
        }
        self.arms[i].shown = pose;
        self.bones[base] = upper;
        self.bones[base + 1] = fore;
        self.bones[base + 2] = about(l.ankle, grip, wrist);
        self.bones[base + 3] = self.bones[base + 2];
        if l.extra > 0 {
            let (b, _) = lay_chain(l, hinge, hip, &pose, pose.q * Vec3::Z);
            self.bones[base + 4..base + PER_LIMB].copy_from_slice(&b[2..]);
        }
    }

    /// Далеко ли точка от кожи туловища, шеи и хвоста, как они стоят сейчас, и куда из него ближе всего выйти.
    /// Внутри расстояние отрицательное. Всё в осях зверя.
    pub fn skin(&self, p: Vec3) -> (f32, Vec3) {
        let (nodes, girth) = (&self.rest.nodes, &self.rest.girth);
        let mut best = (f32::MAX, Vec3::Y);
        for i in 0..nodes.len().saturating_sub(1).min(SPINE - 1) {
            let (a, b) = (self.bones[i].transform_point3(nodes[i]), self.bones[i + 1].transform_point3(nodes[i + 1]));
            let v = b - a;
            let t = ((p - a).dot(v) / v.length_squared().max(1e-8)).clamp(0.0, 1.0);
            let off = p - a - v * t;
            let g = girth[i].lerp(girth[i + 1], t).max(Vec2::splat(0.005));
            let m = &self.bones[i].matrix3;
            let n = off.normalize_or(Vec3::Y);
            let (x, y) = (n.dot(m.x_axis.into()), n.dot(m.y_axis.into()));
            let r = 1.0 / ((x / g.x).powi(2) + (y / g.y).powi(2) + (1.0 - x * x - y * y).max(0.0) / (g.x * g.y)).sqrt();
            let far = off.length() - r;
            if far < best.0 {
                best = (far, n);
            }
        }
        best
    }

    /// То же для всего зверя: туловище, морда, руки и ноги. По нему считается чужой удар.
    pub fn touch(&self, p: Vec3) -> (f32, Vec3) {
        if self.rest.nodes.is_empty() {
            return (f32::MAX, Vec3::Y);
        }
        let mut best = self.skin(p);
        let mut stick = |a: Vec3, b: Vec3, r: f32| {
            let v = b - a;
            let off = p - a - v * ((p - a).dot(v) / v.length_squared().max(1e-8)).clamp(0.0, 1.0);
            let far = off.length() - r;
            if far < best.0 {
                best = (far, off.normalize_or(Vec3::Y));
            }
        };
        let (tip, r) = self.rest.snout;
        stick(self.bones[HEAD].transform_point3(self.rest.nodes[0]), self.bones[HEAD].transform_point3(tip), 1.15 * r);
        for (i, l) in self.rest.limbs.iter().enumerate() {
            let b = |k: usize, p: Vec3| self.bones[LIMB + i * PER_LIMB + k].transform_point3(p);
            stick(b(0, l.hip), b(0, l.knee), 0.70 * l.thick);
            let mut from = l.knee;
            for (k, m) in l.middle().iter().enumerate() {
                stick(b(4 + k, from), b(4 + k, *m), 0.50 * l.thick);
                from = *m;
            }
            stick(b(1, from), b(1, l.ankle), 0.40 * l.thick);
            stick(b(2, l.ankle), b(2, l.ball), 0.35 * l.thick);
        }
        best
    }

    /// Бьёт. `n`: который по счёту удар, от него зависит, чем. `aim`: куда, вбок от своего носа, рад,
    /// и на какой высоте над своими стопами цель, м; NAN, если цели нет.
    /// Отдаёт, через сколько секунд можно бить снова.
    pub fn strike(&mut self, n: u8, aim: Vec2) -> f32 {
        if self.rest.nodes.is_empty() || self.arms.len() != self.rest.limbs.len() {
            return 0.3;
        }
        let mut arms = std::mem::take(&mut self.arms);
        let hips: Vec<Vec3> = self.feet.iter().map(|f| f.hip).chain(self.rest.limbs.iter().skip(self.feet.len()).map(|l| l.hip)).collect();
        self.blow = Blow::start(&self.rest, &mut arms, n, Vec2::new(aim.x.clamp(-1.3, 1.3), aim.y), self.rise, &hips, &|p| self.skin(p).0);
        self.arms = arms;
        self.blow.next()
    }

    /// Кусает или клюёт: чем, решает рот. `n` и `aim` те же, что у удара.
    pub fn bite(&mut self, n: u8, aim: Vec2) -> f32 {
        if self.rest.nodes.is_empty() {
            return 0.3;
        }
        self.blow = Blow::bite(&self.rest, n, Vec2::new(aim.x.clamp(-1.3, 1.3), aim.y), self.rise);
        self.blow.next()
    }

    /// Где сейчас конец рта, и пока он летит в цель, что задел по пути.
    fn bite_cut(&mut self, d: &Drive) {
        let world = |p: Vec3| d.pos + Quat::from_rotation_y(d.yaw) * p;
        let (tip, root, r) = match self.rest.maw {
            Some(m) => (self.bones[m.bone].transform_point3(m.tip), self.bones[m.bone].transform_point3(m.root), m.r),
            None => (self.bones[HEAD].transform_point3(self.rest.snout.0), self.bones[HEAD].transform_point3(self.rest.nodes[0]), self.rest.snout.1),
        };
        let was = std::mem::replace(&mut self.maw, world(tip));
        if self.blow.head_cuts() && self.blow.way.bites() && was.is_finite() {
            let low = self.maw.y - r < self.under_maw + 0.05;
            self.cuts.push(Cut { limb: None, root: world(root), from: was, to: self.maw, r: (1.3 * r).max(0.09), low });
        }
    }

    /// Насколько тяжёлый удар, от 0 до 1.
    pub fn punch(&self) -> f32 {
        let arms = (0..self.rest.limbs.len()).filter(|i| strike::fights(&self.rest, *i) && !self.rest.limbs[*i].wing()).map(|i| &self.rest.limbs[i]);
        // мышцы сужаются к запястью, поэтому рука легче бревна той же толщины
        let mass = arms.map(|l| 1100.0 * l.thick * l.thick * strike::long(l)).fold(0.0, f32::max);
        // клюв лёгкий, пасть с челюстями тяжёлая
        let part = match self.blow.way {
            strike::Way::Peck => 0.025,
            strike::Way::Whip => 0.035,
            strike::Way::Tail => 0.09,
            strike::Way::Wing => 0.06,
            _ => 0.05,
        };
        let mass = if mass > 0.0 && matches!(self.blow.way, strike::Way::Swipe | strike::Way::Back | strike::Way::Slam) { mass } else { part * self.rest.kilos };
        let slam = if self.blow.way == strike::Way::Slam { 1.35 } else { 1.0 };
        (0.42 * (mass / 2.0).max(0.01).powf(0.33) * slam).clamp(0.12, 1.0)
    }

    /// Рука (или голова) упёрлась, `early` секунд назад. `hold`: на сколько всё застывает.
    pub fn bounce(&mut self, limb: Option<usize>, early: f32, hold: f32) {
        match limb {
            Some(i) => {
                if let Some(a) = self.arms.get_mut(i) {
                    a.bounce(early);
                }
            }
            None if self.blow.way.bites() => self.blow.stop_head(self.help),
            None => {}
        }
        self.blow.hold = self.blow.hold.max(hold);
    }

    /// Получил удар. `way`: куда толкнуло, в осях зверя; `power` от 0 до 1.
    pub fn jolt(&mut self, way: Vec3, power: f32) {
        let w = Vec2::new(way.x, way.z).normalize_or_zero() * power.clamp(0.0, 1.0) * 5.5;
        self.jolt_v = (self.jolt_v + w).clamp_length_max(7.0);
        self.dip_v -= 0.6 * power * self.hip_height().min(1.2);
    }

    fn calm_down(&mut self) {
        if self.blow.on {
            self.blow = Blow::default();
            self.arms.iter_mut().for_each(|a| *a = Arm::default());
        }
        (self.jolt, self.jolt_v) = (Vec2::ZERO, Vec2::ZERO);
    }

    /// Где сейчас то, за что держатся. Кости мелочи считаются после ног, поэтому берём то, на чём сидит она сама.
    fn host(&self, b: &Bind) -> Affine3A {
        let mut m = Affine3A { matrix3: creature::glam::Mat3A::ZERO, translation: creature::glam::Vec3A::ZERO };
        for i in (0..4).filter(|i| b.share[*i] > 0.0) {
            let mut k = b.bone[i] as usize;
            if (LOOSE..OWN).contains(&k) {
                k = self.rest.loose.get(k - LOOSE).map_or(HEAD, |l| l.own);
            }
            let o = if k >= OWN { self.rest.owns.get(k - OWN).map_or(self.bones[HEAD], |b| self.host(b)) } else { self.bones[k] };
            m.matrix3 += o.matrix3 * b.share[i];
            m.translation += o.translation * b.share[i];
        }
        m
    }

    /// Уши, плавники и хоботы: каждый поворачивается у корня вслед за своим грузом.
    fn dangle(&mut self, dt: f32, d: &Drive) {
        let turn = Quat::from_rotation_y(d.yaw);
        let mut next = 0;
        let (at, long, much) = &mut self.cry;
        *at += dt;
        // открывается быстро, закрывается вместе с концом звука и чуть дрожит, пока зверь кричит
        let say = if *at < *long { *much * smooth(0.0, 0.09, *at) * smooth(*long, 0.55 * *long, *at) * (1.0 + 0.06 * (*at * 41.0).sin()) } else { 0.0 };
        self.mood += (self.want - self.mood) * (1.0 - (-7.0 * dt).exp());
        let Vec2 { x: anger, y: fear } = self.mood;
        // скалится: пасть приоткрыта и дрожит. Со страху рот приоткрыт чуть-чуть
        let snarl = (0.30 * anger * (1.0 + 0.05 * (self.time * 23.0).sin() + 0.04 * (self.time * 37.0).sin())).max(0.16 * fear);
        for n in 0..self.rest.owns.len().min(OWNS) {
            // основа стоит в списке раньше того, что на ней сидит, поэтому её кость уже готова
            let host = blend(&self.bones, &self.rest.owns[n]);
            self.bones[OWN + n] = host;
            let k = next;
            let Some(l) = self.rest.loose.get(k).copied().filter(|l| l.own == OWN + n && k < self.loose.len()) else { continue };
            next += 1;
            if let Some(j) = l.jaw {
                let bite = if self.rest.maw.is_some_and(|m| m.bone == OWN + n) { self.blow.jaw() } else { 0.0 };
                let open = if bite < 0.0 { j.shut * bite } else { j.wide * bite.max(say).max(self.mien.mouth()).max(if self.blow.jaw() == 0.0 { snarl } else { 0.0 }) };
                let q = Quat::from_axis_angle(j.axis, open - j.ajar);
                self.bones[LOOSE + k] = host * Affine3A::from_translation(l.root) * Affine3A::from_quat(q) * Affine3A::from_translation(-l.root);
                continue;
            }
            let (root, tip) = (host.transform_point3(l.root), host.transform_point3(l.tip));
            let long = root.distance(tip).max(0.01);
            // воздух на бегу прижимает назад, но не до конца
            let off = turn.inverse() * self.loose[k].chase(d.pos + turn * tip, l.rate, 0.26, 1.1 * l.rate, 0.75 * long * (1.25 * l.slim).min(1.0), dt) * (1.0 - self.calm);
            let q = Quat::from_rotation_arc((tip - root).normalize_or(Vec3::Y), (tip + off - root).normalize_or(Vec3::Y));
            let q = if self.help.whip > 1e-3 && self.rest.maw.is_some_and(|m| m.bone == LOOSE + k) {
                // хлещет: ведёт его удар, а не свой вес
                let to = self.blow.lash(root, long, self.under_maw - d.pos.y + 0.05 * long, self.help.lash.clamp(0.0, 1.0));
                q.slerp(Quat::from_rotation_arc((tip - root).normalize_or(Vec3::Y), to), self.help.whip.min(1.0))
            } else { q };
            let anger = anger.max(self.mien.bristle());
            let q = if self.mien.bowed() && self.rest.maw.is_some_and(|m| m.chew == Chew::Trunk && m.bone == LOOSE + k) {
                // хобот сам тянется к траве
                q.slerp(Quat::from_rotation_arc((tip - root).normalize_or(Vec3::Y), Vec3::new(0.0, -1.0, 0.25).normalize()), self.mien.stoop())
            } else { q };
            let q = if l.mood > 0 && anger.max(fear) > 1e-3 {
                // злой и испуганный прижимает уши к затылку, хохолок со злости встаёт, а со страху ложится
                let dir = (l.tip - l.root).normalize_or(Vec3::Y);
                let (to, much) = if l.mood == 2 && anger > fear {
                    (Vec3::new(0.0, 1.0, 0.35), 0.5 * anger)
                } else {
                    (Vec3::new(0.55 * dir.x, 0.25 * dir.y, -1.0), 0.66 * anger.max(fear))
                };
                let fold = Quat::IDENTITY.slerp(Quat::from_rotation_arc(host.transform_vector3(dir).normalize_or(Vec3::Y), host.transform_vector3(to).normalize_or(Vec3::NEG_Z)), much);
                q * fold
            } else { q };
            self.bones[LOOSE + k] = Affine3A::from_translation(root) * Affine3A::from_quat(q) * Affine3A::from_translation(-root) * host;
        }
    }

    /// Подаёт голос: рот открыт, пока звучит. `much` от 0 до 1.
    pub fn say(&mut self, much: f32, secs: f32) {
        self.cry = (0.0, secs.clamp(0.1, 4.0), much.clamp(0.0, 1.0));
    }

    /// Злость и страх от 0 до 1: рот, уши и хохолок приходят к ним сами.
    pub fn feel(&mut self, anger: f32, fear: f32) {
        self.want = Vec2::new(anger.clamp(0.0, 1.0), fear.clamp(0.0, 1.0));
    }

    /// Какие злость и страх сейчас на лице.
    pub fn mood(&self) -> Vec2 {
        self.mood
    }

    /// Нагибаться можно стоя и на тихом шаге: на бегу голова поднимается сама.
    fn gait_free(&self) -> bool {
        let (walk, jog, _) = self.speeds();
        self.speed < 0.6 * walk + 0.4 * jog
    }

    /// Живая отдача: на зверя что-то прилепили, и он присел.
    pub fn poke(&mut self, how: f32) {
        self.dip_v -= how * self.hip_height().min(1.2);
    }

    /// Для тени: подушечка на уровне подошвы, сколько до земли и куда смотрит.
    pub fn step_mark(&self, i: usize) -> (Vec3, f32, f32) {
        let Some(f) = self.feet.get(i) else { return (Vec3::ZERO, 0.0, 0.0) };
        let l = &self.rest.limbs[i];
        (self.sole(i).0 - Vec3::Y * l.ball.y, f.lift + self.mien.lift(i), f.yaw - self.yaw)
    }

    /// Где сейчас подушечка стопы `i` и стоит ли она: для проверок и следов.
    pub fn sole(&self, i: usize) -> (Vec3, bool) {
        (self.bones[LIMB + i * PER_LIMB + 3].transform_point3(self.rest.limbs[i].ball), self.feet.get(i).is_none_or(|f| f.swing.is_none()))
    }
}
