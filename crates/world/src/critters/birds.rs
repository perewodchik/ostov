//! Птицы: стая сидит, ходит, клюёт, взлетает волной и садится в другом месте.
use super::*;
use crate::map;

/// Чем вид отличается от вида.
struct Spec {
    kind: Kind,
    size: f32,
    /// От стоп до середины тела, м, при размере 1.
    leg: f32,
    cruise: f32,
    beat: f32,
    walk: f32,
    /// С какого расстояния боится зверя среднего роста, м.
    shy: f32,
    /// Сколько места нужно каждой на земле.
    room: f32,
    low: f32,
    high: f32,
}

const SPECS: [Spec; 3] = [
    Spec { kind: Kind::Gull, size: 1.0, leg: 0.125, cruise: 8.5, beat: 19.0, walk: 0.42, shy: 7.5, room: 0.62, low: 5.0, high: 14.0 },
    Spec { kind: Kind::Wader, size: 1.0, leg: 0.52, cruise: 7.5, beat: 12.5, walk: 0.30, shy: 11.5, room: 2.5, low: 6.0, high: 11.0 },
    Spec { kind: Kind::Finch, size: 1.0, leg: 0.045, cruise: 7.0, beat: 75.0, walk: 0.35, shy: 6.0, room: 0.28, low: 2.2, high: 6.0 },
];

/// Стаи вокруг игрока: вид и сколько в ней птиц. Две большие, пара одиночек в небе, три бродячих и мелочь.
const FLOCKS: [(usize, usize); 8] = [(0, 10), (0, 7), (0, 4), (0, 3), (1, 1), (1, 1), (1, 1), (2, 16)];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode {
    /// Ещё не нашла себе места.
    Nowhere,
    Aloft,
    Down,
}

struct Flock {
    spec: usize,
    first: usize,
    many: usize,
    mode: Mode,
    /// Вокруг чего кружит и где решила сесть.
    centre: Vec2,
    spot: Option<Vec3>,
    /// На камне: там стоят, а не ходят.
    perch: bool,
    left: f32,
    cry: f32,
    spin: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum State {
    Fly,
    Land,
    Stand,
    Walk,
    Peck,
    Preen,
}

struct Bird {
    at: Vec3,
    v: Vec3,
    yaw: f32,
    pitch: f32,
    roll: f32,
    state: State,
    left: f32,
    /// Через сколько вспорхнёт. Бесконечность: ничего не боится.
    alarm: f32,
    /// Через сколько заходит на посадку.
    wait: f32,
    aim: Vec3,
    /// Откуда страшно: туда не полетит.
    dread: Vec2,
    /// Твёрдый ли там мир: 0 не спросили, 1 ждём, 2 можно.
    sure: u8,
    perch: bool,
    ring: f32,
    lift: f32,
    phase: f32,
    flap: f32,
    rest: f32,
    fold: f32,
    tuck: f32,
    gait: f32,
    go: f32,
    nod: f32,
    glance: f32,
    want_glance: f32,
    size: f32,
    face: f32,
    sit: f32,
}

pub struct Birds {
    all: Vec<Bird>,
    flocks: Vec<Flock>,
    fresh: f32,
    turn: usize,
}

impl Birds {
    pub fn new() -> Self {
        let mut first = 0;
        let mut flocks = vec![];
        let mut all = vec![];
        for (spec, many) in FLOCKS {
            flocks.push(Flock { spec, first, many, mode: Mode::Nowhere, centre: Vec2::ZERO, spot: None, perch: false, left: 0.0, cry: 3.0, spin: 1.0 });
            first += many;
            for _ in 0..many {
                all.push(Bird {
                    at: Vec3::ZERO, v: Vec3::ZERO, yaw: 0.0, pitch: 0.0, roll: 0.0, state: State::Fly, left: 0.0, alarm: f32::INFINITY, wait: 0.0, aim: Vec3::ZERO, dread: Vec2::ZERO, sure: 0, perch: false,
                    ring: 8.0, lift: 8.0, phase: 0.0, flap: 0.0, rest: 0.0, fold: 0.0, tuck: 1.0, gait: 0.0, go: 0.0, nod: 0.0, glance: 0.0, want_glance: 0.0, size: 1.0, face: 0.0, sit: 0.0,
                });
            }
        }
        Self { all, flocks, fresh: 1.5, turn: 0 }
    }

    /// Годится ли место этому виду, и на камне ли оно.
    fn suits(spec: usize, p: Vec2, h: &Hand) -> bool {
        let up = above(p);
        let ok = match spec {
            0 => (-0.05..0.8).contains(&up) && slope(p) < 0.16 && land::grass(p) < 0.35,
            1 => (-0.34..-0.10).contains(&up) && slope(p) < 0.22,
            _ => up > 0.35 && slope(p) < 0.2 && (0.12..0.75).contains(&land::grass(p)),
        };
        ok && h.clear_of_stones(p, 0.4) && land::edge(p) > 6.0
    }

    /// Ищет место для стаи понемногу за кадр: от `near` до `far` метров от камеры.
    fn search(spec: usize, s: &Scene, h: &mut Hand, near: f32, far: f32, tries: usize) -> Option<(Vec3, bool)> {
        let shy = SPECS[spec].shy;
        for _ in 0..tries {
            let calm = |p: Vec3| s.beasts.iter().all(|b| b.at.distance(p) > shy * 1.7 + 2.0);
            if spec == 0 && h.dice.chance(0.22) && !h.stones.is_empty() {
                // чайки любят камни у воды
                let (at, r) = h.stones[(h.dice.unit() * h.stones.len() as f32) as usize % h.stones.len()];
                let d = s.off(at);
                if d > near && d < far && r > 0.7 && above(flat(at)) < 0.4 && calm(at) {
                    return Some((at, true));
                }
                continue;
            }
            let p = flat(s.eye) + h.dice.way() * h.dice.within(near, far);
            if Self::suits(spec, p, h) && calm(stand(p)) {
                return Some((stand(p), false));
            }
        }
        None
    }

    /// Место для одной птицы в стае, где ещё никого нет.
    fn seat(&self, f: usize, i: usize, h: &mut Hand) -> Option<Vec3> {
        let k = &self.flocks[f];
        let spec = &SPECS[k.spec];
        let spot = flat(k.spot?);
        let wide = if k.perch { 0.55 } else { spec.room * (0.8 + (k.many as f32).sqrt() * 0.75) };
        for _ in 0..6 {
            let p = spot + h.dice.way() * wide * h.dice.unit().sqrt();
            let free = (k.first..k.first + k.many).all(|j| j == i || matches!(self.all[j].state, State::Fly) || flat(self.all[j].aim).distance(p) > spec.room * if k.perch { 0.5 } else { 0.8 });
            if free && (k.perch || Self::suits(k.spec, p, h)) {
                return Some(stand(p));
            }
        }
        None
    }

    pub fn answer(&mut self, who: usize, y: f32, good: bool) {
        let Some(b) = self.all.get_mut(who) else { return };
        let land = ground(flat(b.aim));
        let raised = y > land + 0.05;
        if b.state == State::Walk {
            // на ходу никуда не залезает
            if !good || raised { b.aim = b.at; }
            return;
        }
        if b.sure != 1 { return }
        if b.state == State::Stand {
            // стая появилась уже на земле, а здесь, оказалось, камень или ствол: этой место поищем с воздуха
            b.sure = 2;
            if !good || raised {
                b.at.y = y.max(land) + 4.0;
                b.state = State::Fly;
                b.left = 0.0;
                b.sure = 0;
            }
            return;
        }
        if good && (!raised || b.perch) && y > WATER - 0.4 {
            b.aim.y = y.max(land);
            b.perch = raised;
            b.sure = 2;
        } else {
            b.sure = 0;
        }
    }

    fn rise(b: &mut Bird, from: Vec2, dice: &mut Dice, spec: &Spec) {
        let mut away = (flat(b.at) - from).normalize_or(dice.way());
        away = (away + dice.way() * 0.45).normalize_or(away);
        let k = if spec.kind == Kind::Wader { 0.6 } else { 1.0 };
        b.v = Vec3::new(away.x * 3.0 * k, 3.4 * k, away.y * 3.0 * k);
        b.state = State::Fly;
        b.alarm = f32::INFINITY;
        b.sure = 0;
        b.rest = 0.0;
        b.perch = false;
        b.left = 1.2;
        b.phase = PI * 0.5;
    }

    fn aloft(&mut self, f: usize, centre: Vec2, left: f32) {
        let k = &mut self.flocks[f];
        k.mode = Mode::Aloft;
        k.centre = centre;
        k.spot = None;
        k.left = left;
        k.spin = -k.spin;
    }

    fn flock(&mut self, f: usize, dt: f32, s: &Scene, h: &mut Hand) {
        let (spec_i, first, many, mode) = { let k = &self.flocks[f]; (k.spec, k.first, k.many, k.mode) };
        let spec = &SPECS[spec_i];
        let asleep = s.dark > 0.5 || s.rain > 0.35;
        let seats = first..first + many;
        if mode == Mode::Nowhere {
            // первые мгновения на новом месте стая может стоять и на виду, потом только в стороне
            let first_time = self.fresh > 0.0;
            // третья и четвёртая стаи чаек сразу в небе
            let sky = spec_i == 0 && f >= 2 && !asleep;
            if let Some((at, perch)) = Self::search(spec_i, s, h, if first_time { 9.0 } else { 20.0 }, 52.0, if first_time { 10 } else { 2 }) {
                if !(first_time || s.hidden(at, 46.0)) { return }
                let k = &mut self.flocks[f];
                k.centre = flat(at);
                if sky {
                    self.aloft(f, flat(at), h.dice.within(8.0, 30.0));
                    for i in seats {
                        let a = h.dice.unit() * TAU;
                        let b = &mut self.all[i];
                        b.ring = h.dice.within(6.0, 15.0);
                        b.lift = h.dice.within(spec.low, spec.high);
                        let p = flat(at) + Vec2::from_angle(a) * b.ring;
                        b.at = Vec3::new(p.x, ground(p).max(WATER) + b.lift, p.y);
                        b.v = Vec3::new(-a.sin(), 0.0, a.cos()) * spec.cruise;
                        b.yaw = b.v.x.atan2(b.v.z);
                        b.state = State::Fly;
                        b.fold = 0.0;
                        b.tuck = 1.0;
                        b.size = spec.size * h.dice.within(0.9, 1.1);
                    }
                    return;
                }
                k.mode = Mode::Down;
                k.spot = Some(at);
                k.perch = perch;
                k.left = h.dice.within(25.0, 80.0);
                let wind = h.dice.unit() * TAU;
                for i in seats {
                    let seat = self.seat(f, i, h);
                    let b = &mut self.all[i];
                    b.size = spec.size * h.dice.within(0.9, 1.1);
                    b.yaw = wind + h.dice.within(-0.6, 0.6);
                    b.face = b.yaw;
                    b.v = Vec3::ZERO;
                    // не хватило места или ещё не знаем, что там твёрдого: подлетит и сядет сама
                    let p = seat.unwrap_or(at);
                    b.aim = p;
                    b.perch = perch;
                    b.sure = 0;
                    b.wait = 0.0;
                    if perch || seat.is_none() {
                        b.at = p + Vec3::new(h.dice.within(-3.0, 3.0), h.dice.within(3.0, 5.0), h.dice.within(-3.0, 3.0));
                        b.state = State::Fly;
                        b.left = 0.0;
                    } else {
                        b.at = p;
                        b.state = State::Stand;
                        b.left = h.dice.within(0.2, 4.0);
                        b.fold = 1.0;
                        b.tuck = 0.0;
                        b.perch = false;
                        b.sure = 1;
                        h.asks.push(Ask { who: i, at: p });
                    }
                }
            }
            return;
        }
        let middle = self.all[seats.clone()].iter().fold(Vec3::ZERO, |a, b| a + b.at) / many as f32;
        // ушли далеко: стая остаётся позади и найдётся в другом месте
        if s.off(middle) > 78.0 && s.hidden(middle, 95.0) {
            self.flocks[f].mode = Mode::Nowhere;
            return;
        }
        // кто-то идёт, рычит или бьёт: тревога бежит по стае от ближних к дальним
        if mode == Mode::Down {
            let mut scared: Option<Vec3> = None;
            for i in seats.clone() {
                let at = self.all[i].at;
                if let (d, Some(b)) = s.near(at)
                    && d < spec.shy * (0.72 + 0.28 * b.high.min(1.6)) + b.pace * 0.45 - if b.pace < 0.3 { 2.0 } else { 0.0 }
                {
                    scared = Some(b.at);
                }
                if let Some((from, _)) = s.noise.iter().find(|(p, r)| p.distance(at) < *r) {
                    scared = Some(*from);
                }
            }
            if let Some(from) = scared {
                let near = seats.clone().map(|i| self.all[i].at.distance(from)).fold(f32::MAX, f32::min);
                for i in seats.clone() {
                    let b = &mut self.all[i];
                    if b.state != State::Fly { b.alarm = b.alarm.min((b.at.distance(from) - near) / 7.0 + h.dice.unit() * 0.22); }
                    b.dread = flat(from);
                }
                // уходят прочь, и лучше к воде
                let away = (flat(middle) - flat(from)).normalize_or(h.dice.way());
                let to = (0..8).map(|_| flat(middle) + (away + h.dice.way() * 0.8).normalize_or(away) * h.dice.within(14.0, 26.0)).min_by(|a, b| (above(*a).max(0.0)).total_cmp(&above(*b).max(0.0))).unwrap();
                self.aloft(f, to, h.dice.within(7.0, 16.0));
                h.say(match spec_i { 2 => Say::Flutter, _ => Say::Burst }, middle, (many as f32 / 9.0).min(1.0));
                self.flocks[f].cry = 0.15;
                return;
            }
        }
        // голос: летящие зовут чаще
        let k = &mut self.flocks[f];
        k.cry -= dt;
        if k.cry < 0.0 {
            let who = first + (h.dice.unit() * many as f32) as usize % many;
            k.cry = match (spec_i, mode) { (0, Mode::Aloft) => h.dice.within(2.5, 8.0), (0, _) => h.dice.within(9.0, 24.0), (1, _) => 60.0, _ => h.dice.within(1.2, 4.5) };
            if !asleep && (spec_i != 1 || mode == Mode::Aloft) {
                h.say([Say::Gull, Say::Heron, Say::Chirp][spec_i], self.all[who].at, if mode == Mode::Aloft { 1.0 } else { 0.5 });
            }
        }
        k.left -= dt * if asleep && mode == Mode::Aloft { 3.0 } else { 1.0 };
        if k.left > 0.0 { return }
        match mode {
            Mode::Down if !asleep => {
                // насиделись: снимаются сами, без спешки
                let away = middle + Vec3::new(h.dice.within(-1.0, 1.0), 0.0, h.dice.within(-1.0, 1.0));
                for i in seats {
                    self.all[i].alarm = h.dice.within(0.0, 2.5);
                    self.all[i].dread = flat(away);
                }
                let to = flat(s.eye) + h.dice.way() * h.dice.within(12.0, 34.0);
                self.aloft(f, to, if f == 2 || f == 3 { h.dice.within(20.0, 50.0) } else { h.dice.within(8.0, 22.0) });
            }
            Mode::Aloft if k.spot.is_none() => {
                if let Some((at, perch)) = Self::search(spec_i, s, h, 11.0, 48.0, 3) {
                    let k = &mut self.flocks[f];
                    k.spot = Some(at);
                    k.perch = perch;
                    k.mode = Mode::Down;
                    k.left = h.dice.within(25.0, 80.0);
                    let wind = h.dice.unit() * TAU;
                    for i in seats {
                        let b = &mut self.all[i];
                        b.wait = h.dice.within(0.0, 3.0);
                        b.sure = 0;
                        b.face = wind + h.dice.within(-0.7, 0.7);
                    }
                } else if s.off(Vec3::new(k.centre.x, 0.0, k.centre.y)) > 45.0 {
                    k.centre = flat(s.eye) + (k.centre - flat(s.eye)) * 0.6;
                }
            }
            _ => {}
        }
    }

    fn fly(b: &mut Bird, k: &Flock, spec: &Spec, dt: f32, dice: &mut Dice) {
        let here = flat(b.at);
        let floor = |p: Vec2| ground(p).max(WATER);
        let landing = b.state == State::Land;
        let mut want;
        let mut hard = 7.0;
        if landing {
            let to = b.aim + Vec3::Y * spec.leg * b.size - b.at;
            let dh = flat(to).length();
            let dist = to.length();
            let pace = (dist * 0.95 + 0.7).min(spec.cruise);
            // сначала заходит полого, над самым местом опускается
            let sink = to.y + (dh * 0.30).min(6.0);
            let way = Vec3::new(to.x, sink, to.z).normalize_or(Vec3::NEG_Y);
            want = way * pace;
            hard = 13.0;
            if dist < 0.10 {
                b.at = b.aim + Vec3::Y * spec.leg * b.size;
                b.state = State::Stand;
                b.left = dice.within(0.6, 2.5);
                b.v = Vec3::ZERO;
                return;
            }
        } else {
            let from = here - k.centre;
            let r = from.length();
            let a = from.y.atan2(from.x) + k.spin * (0.55 + 2.0 / b.ring.max(3.0));
            let to = k.centre + Vec2::from_angle(a) * b.ring;
            let ahead = here + Vec2::new(b.v.x, b.v.z) * 1.3;
            let mut low = floor(here).max(floor(ahead));
            // дерево на лугу и каменные иглы облетаем поверху или стороной
            if ahead.distance(map::GIANT) < 13.0 { low += 14.0 }
            let y = low + b.lift * (1.0 + 0.25 * (b.phase * 0.05 + b.ring).sin());
            let way = (to - here).normalize_or(Vec2::X);
            let pace = spec.cruise * if r > b.ring * 2.5 { 1.15 } else { 0.92 };
            want = Vec3::new(way.x * pace, (y - b.at.y).clamp(-2.2, 3.2), way.y * pace);
            if spec.kind == Kind::Finch {
                // мелочь летит волнами: взмахнули, сложились и провалились
                want.y += 1.8 * (b.phase * 0.045 + b.ring).sin();
            }
            if b.left > 0.0 {
                // только что оттолкнулась: вверх изо всех сил
                b.left -= dt;
                want.y = want.y.max(3.0);
                hard = 9.0;
            }
        }
        let a = ((want - b.v) * 2.4).clamp_length_max(hard);
        b.v += a * dt;
        b.at += b.v * dt;
        // своих не задевает землёй
        let deep = if landing { ground(flat(b.at)) + spec.leg * b.size * 0.95 } else { floor(flat(b.at)) + spec.leg };
        if b.at.y < deep {
            b.at.y = deep;
            b.v.y = b.v.y.max(0.0);
        }
        let speed = b.v.length().max(0.1);
        let level = Vec2::new(b.v.x, b.v.z).length();
        if level > 0.5 {
            let d = turn(b.yaw, b.v.x.atan2(b.v.z));
            b.yaw += d * ease(if landing { 6.0 } else { 5.0 }, dt);
        }
        // крен из бокового ускорения: в вираже птица ложится на крыло
        let side = Vec3::new(b.yaw.cos(), 0.0, -b.yaw.sin());
        let lean = (-a.dot(side) / 7.0).clamp(-1.05, 1.05) * (level / spec.cruise).min(1.0);
        b.roll += (lean - b.roll) * ease(4.0, dt);
        let flare = if landing { (1.0 - b.aim.distance(b.at) / 4.5).clamp(0.0, 1.0) } else { 0.0 };
        let nose = (b.v.y / speed).clamp(-1.0, 1.0).asin() * 0.55 * (level / 4.0).min(1.0) + flare * 0.75 + if speed < 4.5 && !landing { 0.20 } else { 0.0 };
        b.pitch += (nose - b.pitch) * ease(5.0, dt);
        // машет, когда поднимается, тормозит или разгоняется, иначе парит и лишь изредка подмахивает
        b.rest -= dt;
        let work = b.v.y > 0.7 || speed < spec.cruise * 0.72 || flare > 0.1 || b.left > 0.0;
        if b.rest < -1.0 { b.rest = match spec.kind { Kind::Gull => dice.within(1.5, 6.0), Kind::Wader => dice.within(0.3, 1.4), _ => 0.25 } }
        let beat: f32 = if work || b.rest < 0.0 { 1.0 } else { 0.0 };
        b.flap += (beat - b.flap) * ease(6.0, dt);
        b.phase += dt * spec.beat * (1.0 + 0.35 * flare + if b.left > 0.0 { 0.35 } else { 0.0 }) / b.size;
        if b.phase > 4000.0 * TAU { b.phase -= 4000.0 * TAU }
        let shut = if spec.kind == Kind::Finch && beat == 0.0 { 0.7 } else { 0.0 };
        b.fold += (shut - b.fold) * ease(12.0, dt);
        let legs = if landing && b.aim.distance(b.at) < 5.0 || b.left > 0.9 { 0.12 } else { 1.0 };
        b.tuck += (legs - b.tuck) * ease(4.5, dt);
        b.go *= 1.0 - ease(8.0, dt);
        b.sit = 0.0;
        b.glance *= 1.0 - ease(4.0, dt);
        b.nod += (-b.nod) * ease(4.0, dt);
    }

    fn walk(&mut self, i: usize, f: usize, dt: f32, s: &Scene, h: &mut Hand) {
        let k = &self.flocks[f];
        let spec = &SPECS[k.spec];
        let asleep = s.dark > 0.5 || s.rain > 0.35;
        let next = if self.all[i].state == State::Stand && self.all[i].left < dt && !self.all[i].perch && !asleep {
            // шаг в сторону, но не друг на друга и не дальше своих
            let from = flat(self.all[i].at);
            let home = flat(k.spot.unwrap_or(self.all[i].at));
            let reach = if k.spec == 1 { 2.4 } else { 1.1 };
            let to = from + (h.dice.way() + (home - from) * 0.10).normalize_or(Vec2::X) * h.dice.within(0.2, reach);
            let free = (k.first..k.first + k.many).all(|j| j == i || flat(self.all[j].at).distance(to) > spec.room * 0.6);
            (free && Self::suits(k.spec, to, h)).then_some(to)
        } else {
            None
        };
        let b = &mut self.all[i];
        b.left -= dt;
        b.pitch += ((match k.spec { 0 => 0.16, 1 => 0.0, _ => 0.45 }) - b.pitch) * ease(6.0, dt);
        b.roll *= 1.0 - ease(8.0, dt);
        b.flap *= 1.0 - ease(5.0, dt);
        b.fold += (1.0 - b.fold) * ease(5.5, dt);
        b.tuck += -b.tuck * ease(8.0, dt);
        let mut nod = 0.0;
        let mut go = 0.0;
        match b.state {
            State::Walk => {
                let d = flat(b.aim) - flat(b.at);
                let far = d.length();
                if far < 0.03 || b.left < -6.0 {
                    // дошла: чаще всего за тем и шла, чтобы клюнуть
                    b.state = if h.dice.chance(0.65) { State::Peck } else { State::Stand };
                    b.left = if b.state == State::Peck { if k.spec == 1 { h.dice.within(1.2, 3.4) } else { h.dice.within(0.35, 0.7) } } else { h.dice.within(0.6, 3.0) };
                    b.face = b.yaw;
                } else {
                    let off = turn(b.yaw, d.x.atan2(d.y));
                    b.yaw += off.clamp(-5.0 * dt, 5.0 * dt);
                    if off.abs() < 0.7 {
                        go = 1.0;
                        let step = d / far * (spec.walk * dt).min(far);
                        b.at.x += step.x;
                        b.at.z += step.y;
                        b.gait += spec.walk * dt / (spec.leg * 0.26);
                    }
                }
            }
            State::Peck => {
                // бродячая сначала замирает, шея взведена, и только потом бьёт
                let strike = if k.spec == 1 { if b.left < 0.42 { 1.0 } else { -0.22 } } else { 1.0 };
                if k.spec == 1 && b.left < 0.42 && b.left + dt >= 0.42 {
                    let at = b.at + Vec3::new(b.yaw.sin() * 0.5, -b.at.y + WATER, b.yaw.cos() * 0.5);
                    h.say(Say::Stab, at, 0.3);
                }
                nod = strike;
                if b.left < 0.0 {
                    b.state = if k.spec != 1 && h.dice.chance(0.45) { State::Peck } else { State::Stand };
                    b.left = if b.state == State::Peck { 0.45 } else { h.dice.within(0.5, 4.0) };
                    if b.state == State::Peck && b.nod > 0.5 { nod = 0.0; b.nod *= 0.4; }
                }
            }
            State::Preen => {
                b.want_glance = 2.2;
                nod = 0.25 + 0.15 * (b.left * 14.0).sin();
                if b.left < 0.0 { b.state = State::Stand; b.left = h.dice.within(1.0, 4.0); b.want_glance = 0.0; }
            }
            _ => {
                if b.left < 0.0 {
                    b.left = h.dice.within(0.8, 3.5);
                    if let Some(to) = next {
                        b.state = State::Walk;
                        b.aim = stand(to);
                        h.asks.push(Ask { who: i, at: b.aim });
                    } else if !asleep && h.dice.chance(0.18) {
                        b.state = State::Preen;
                        b.left = h.dice.within(1.2, 2.6);
                    } else if !asleep && k.spec != 1 && !b.perch && h.dice.chance(0.3) {
                        b.state = State::Peck;
                        b.left = 0.45;
                    }
                }
                b.yaw += turn(b.yaw, b.face).clamp(-0.8 * dt, 0.8 * dt);
                if h.dice.chance(dt * 0.7) { b.want_glance = h.dice.within(-1.0, 1.0); }
            }
        }
        if asleep { b.want_glance = 2.6; }
        // во сне и в дождь ложатся на брюхо
        b.sit += ((asleep && k.spec != 1) as u8 as f32 - b.sit) * ease(1.5, dt);
        if b.state == State::Walk { b.want_glance = 0.0; }
        b.glance += (b.want_glance - b.glance) * ease(9.0, dt);
        b.nod += (nod - b.nod) * ease(if nod > 0.6 { 22.0 } else { 9.0 }, dt);
        b.go += (go - b.go) * ease(9.0, dt);
        if !b.perch { b.at.y = ground(flat(b.at)); } else { b.at.y = b.aim.y; }
        b.at.y += spec.leg * b.size * (1.0 - 0.62 * b.sit);
        b.v = Vec3::ZERO;
    }

    pub fn step(&mut self, dt: f32, s: &Scene, h: &mut Hand) {
        self.fresh -= dt;
        for f in 0..self.flocks.len() {
            // на простой картинке половины стай нет
            if f as f32 >= (self.flocks.len() as f32 * (0.45 + 0.55 * s.share)).ceil() { continue }
            self.flock(f, dt, s, h);
        }
        self.turn = self.turn.wrapping_add(1);
        for f in 0..self.flocks.len() {
            let k = &self.flocks[f];
            if k.mode == Mode::Nowhere { continue }
            let (spec_i, first, many, down) = (k.spec, k.first, k.many, k.mode == Mode::Down);
            let spec = &SPECS[spec_i];
            for i in first..first + many {
                let b = &mut self.all[i];
                if b.alarm.is_finite() {
                    b.alarm -= dt;
                    if b.alarm <= 0.0 {
                        let from = b.dread;
                        Self::rise(b, from, h.dice, spec);
                        b.ring = h.dice.within(5.0, 13.0) * if spec_i == 2 { 0.7 } else { 1.0 };
                        b.lift = h.dice.within(spec.low, spec.high);
                    }
                }
                if b.state == State::Fly && down && b.left <= 0.0 && b.alarm.is_infinite() {
                    b.wait -= dt;
                    if b.wait <= 0.0 && b.sure == 0 {
                        if let Some(p) = self.seat(f, i, h) {
                            let perch = self.flocks[f].perch;
                            let b = &mut self.all[i];
                            b.aim = p;
                            b.perch = perch;
                            b.sure = 1;
                            h.asks.push(Ask { who: i, at: p });
                        } else {
                            self.all[i].wait = 0.3;
                        }
                    } else if b.sure == 2 {
                        b.state = State::Land;
                    }
                }
                let b = &mut self.all[i];
                match b.state {
                    State::Fly | State::Land => Self::fly(b, &self.flocks[f], spec, dt, h.dice),
                    _ => self.walk(i, f, dt, s, h),
                }
                self.draw(i, spec, h);
            }
        }
    }

    fn draw(&self, i: usize, spec: &Spec, h: &mut Hand) {
        let b = &self.all[i];
        let bend = if spec.kind == Kind::Gull { 0.45 } else if spec.kind == Kind::Wader { 0.35 } else { 0.7 } * b.nod.max(0.0);
        let (x, y, z) = axes(b.yaw, b.pitch - bend, b.roll, b.size);
        let (sin, cos) = b.phase.sin_cos();
        // парит с приподнятым локтем и опущенной кистью, на взмахе кисть запаздывает
        let amp = if spec.kind == Kind::Wader { 0.62 } else { 0.72 };
        let arm = (0.17 + 0.08 * b.roll.abs()) * (1.0 - b.flap) + b.flap * (0.12 + amp * sin);
        let hand = -0.26 * (1.0 - b.flap) + b.flap * (-0.12 + 0.62 * (sin * 0.35 - cos * 0.94));
        // на подъёме крыло чуть поджато
        let fold = b.fold.max(b.flap * 0.20 * cos.max(0.0));
        let neck = match spec.kind {
            Kind::Wader => b.nod * if b.nod > 0.0 { 1.75 } else { 1.0 },
            _ => b.nod * 1.15,
        };
        h.herd(spec.kind).put(b.at, x, y, z, [b.gait.rem_euclid(TAU), b.go, neck, b.glance], [arm, hand, fold, b.tuck]);
    }

    pub fn census(&self) -> Vec<(Kind, Vec3, bool)> {
        let mut out = vec![];
        for k in self.flocks.iter().filter(|k| k.mode != Mode::Nowhere) {
            let spec = &SPECS[k.spec];
            for b in &self.all[k.first..k.first + k.many] {
                let down = !matches!(b.state, State::Fly | State::Land);
                // место стоп, а не середины тела
                out.push((spec.kind, b.at - Vec3::Y * if down { spec.leg * b.size * (1.0 - 0.62 * b.sit) } else { 0.0 }, down));
            }
        }
        out
    }
}
