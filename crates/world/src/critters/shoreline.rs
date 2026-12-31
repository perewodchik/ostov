//! У кромки: крабы с норками, лягушки в осоке, стайки мелкой рыбёшки.
use super::*;
use crate::map;
use std::collections::HashMap;

const CELL: f32 = 1.9;
/// Докуда видно крабов: дальше они мельче точки.
const NEAR: f32 = 21.0;
const CRABS: usize = 26;
const SHOAL: usize = 18;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mood {
    Stand,
    Run,
    /// Поднял клешни: здоровается или грозит.
    Wave,
    Feed,
    Flee,
    Hidden,
    Peek,
}

struct Crab {
    cell: (i32, i32),
    home: Vec3,
    up: Vec3,
    at: Vec2,
    yaw: f32,
    mood: Mood,
    left: f32,
    to: Vec2,
    gait: f32,
    go: f32,
    claw: f32,
    /// Насколько вылез из норки.
    out: f32,
    size: f32,
    side: f32,
    /// Ил или песок: от этого цвет кучек.
    mud: f32,
    /// Появляется и пропадает вдали плавно.
    here: f32,
}

struct Frog {
    at: Vec3,
    yaw: f32,
    to: Vec2,
    /// Меньше нуля: нет, ждёт нового места. Больше: сидит. В прыжке от 0 до 1 растёт `leap`.
    left: f32,
    leap: f32,
}

struct Fish {
    at: Vec3,
    v: Vec3,
    off: Vec2,
    yaw: f32,
    fear: f32,
}

struct Shoal {
    live: bool,
    mid: Vec2,
    to: Vec2,
    left: f32,
    spurt: f32,
    all: Vec<Fish>,
}

#[derive(Default)]
pub struct Shoreline {
    /// Где может быть норка: считается один раз на клетку, понемногу за кадр.
    cells: HashMap<(i32, i32), Option<(Vec3, f32)>>,
    crabs: Vec<Crab>,
    frogs: Vec<Frog>,
    shoals: Vec<Shoal>,
    scan: usize,
    age: f32,
}

impl Shoreline {
    /// Норка в клетке: место одно и то же, сколько бы раз сюда ни приходили.
    fn burrow(c: (i32, i32), h: &Hand) -> Option<(Vec3, f32)> {
        let r = |k: i32| crate::hash(c.0, c.1, k, 977);
        let p = (Vec2::new(c.0 as f32, c.1 as f32) + Vec2::new(0.15 + 0.7 * r(1), 0.15 + 0.7 * r(2))) * CELL;
        let up = above(p);
        if !(0.05..0.42).contains(&up) || slope(p) > 0.16 { return None }
        let mud = land::cover(p).mud;
        // на песке живут пятнами, на иле почти везде
        let patch = crate::noise(Vec3::new(p.x * 0.11, 0.0, p.y * 0.11), 31);
        if r(3) > if mud > 0.4 { 0.75 } else { 2.4 * (patch - 0.30) } { return None }
        if land::grass(p) > 0.12 || !h.clear_of_stones(p, 0.35) { return None }
        Some((stand(p), mud))
    }

    fn crabs(&mut self, dt: f32, s: &Scene, h: &mut Hand) {
        let mid = (flat(s.eye) / CELL).floor().as_ivec2();
        let n = (NEAR / CELL).ceil() as i32;
        let all = ((2 * n + 1) * (2 * n + 1)) as usize;
        let first = self.age < 0.5;
        for _ in 0..if first { all / 20 } else { 8 } {
            self.scan = (self.scan + 1) % all;
            let (i, j) = (self.scan as i32 % (2 * n + 1) - n, self.scan as i32 / (2 * n + 1) - n);
            let c = (mid.x + i, mid.y + j);
            let p = Vec2::new(c.0 as f32 + 0.5, c.1 as f32 + 0.5) * CELL;
            if flat(s.eye).distance(p) > NEAR { continue }
            if !self.cells.contains_key(&c) {
                if self.cells.len() > 6000 { self.cells.clear() }
                let b = Self::burrow(c, h);
                self.cells.insert(c, b);
            }
            let Some((home, mud)) = self.cells[&c] else { continue };
            if self.crabs.len() >= (CRABS as f32 * s.share) as usize || self.crabs.iter().any(|b| b.cell == c) { continue }
            let e = 0.12;
            let f = |x: f32, z: f32| ground(flat(home) + Vec2::new(x, z));
            let up = Vec3::new(f(-e, 0.0) - f(e, 0.0), 2.0 * e, f(0.0, -e) - f(0.0, e)).normalize();
            let scared = s.near(home).0 < 6.0;
            self.crabs.push(Crab {
                cell: c, home, up, at: flat(home) + if scared { Vec2::ZERO } else { h.dice.way() * h.dice.within(0.3, 1.4) }, yaw: h.dice.unit() * TAU, mood: if scared { Mood::Hidden } else { Mood::Stand },
                left: h.dice.within(0.3, 4.0), to: Vec2::ZERO, gait: 0.0, go: 0.0, claw: 0.0, out: if scared { 0.0 } else { 1.0 }, size: h.dice.within(0.75, 1.25), side: if h.dice.chance(0.5) { 1.0 } else { -1.0 }, mud, here: 0.0,
            });
        }
        let eye = flat(s.eye);
        self.crabs.retain(|c| c.here > 0.0 || eye.distance(flat(c.home)) < NEAR);
        for c in &mut self.crabs {
            let keep = eye.distance(flat(c.home)) < NEAR + 1.0;
            c.here = (c.here + if keep { dt * 1.6 } else { -dt * 1.6 }).clamp(0.0, 1.0);
            let place = stand(c.at);
            let (d, beast) = s.near(place);
            let shy = 4.4 + beast.map_or(0.0, |b| 0.35 * b.pace + 0.8 * b.high.min(1.6) - 0.6);
            let loud = s.noise.iter().any(|(p, r)| p.distance(place) < *r * 0.6);
            let pecked = h.feet.iter().any(|p| p.distance_squared(place) < 0.62);
            let scared = d < shy || loud || pecked;
            c.left -= dt;
            let mut pace = 0.0;
            let mut claw = 0.0;
            match c.mood {
                Mood::Hidden => {
                    if d < shy + 1.5 || loud || pecked || s.rain > 0.5 { c.left = c.left.max(h.dice.within(1.5, 5.0)); }
                    if c.left < 0.0 { c.mood = Mood::Peek; c.left = h.dice.within(1.4, 3.6); c.yaw = h.dice.unit() * TAU; }
                }
                Mood::Peek => {
                    if d < shy + 1.0 || loud { c.mood = Mood::Hidden; c.left = h.dice.within(3.0, 8.0); }
                    else if c.left < 0.0 { c.mood = Mood::Stand; c.left = 0.4; }
                }
                Mood::Flee => {
                    pace = 2.3;
                    c.to = flat(c.home);
                    if c.at.distance(c.to) < 0.05 {
                        c.at = c.to;
                        c.mood = Mood::Hidden;
                        c.left = h.dice.within(5.0, 12.0);
                    }
                }
                _ if scared => {
                    c.mood = Mood::Flee;
                    if d < 9.0 { h.say(Say::Scuttle, place, 1.0); }
                }
                Mood::Run => {
                    pace = 0.75;
                    if c.at.distance(c.to) < 0.03 || c.left < 0.0 { c.mood = Mood::Stand; c.left = h.dice.within(0.4, 2.5); }
                }
                Mood::Wave => {
                    claw = 0.55 + 0.45 * (c.left * 6.5).sin();
                    if c.left < 0.0 { c.mood = Mood::Stand; c.left = h.dice.within(0.5, 2.0); }
                }
                Mood::Feed => {
                    claw = -0.25 + 0.25 * (c.left * 11.0).sin();
                    if c.left < 0.0 { c.mood = Mood::Stand; c.left = h.dice.within(0.2, 1.0); }
                }
                Mood::Stand => {
                    if d < shy + 2.5 { claw = 0.9; }
                    if c.left < 0.0 {
                        let r = h.dice.unit();
                        if r < 0.45 {
                            // короткая перебежка вбок, не дальше двух метров от дома
                            let side = Vec2::new(c.yaw.cos(), -c.yaw.sin()) * if h.dice.chance(0.5) { 1.0 } else { -1.0 };
                            let mut to = c.at + side * h.dice.within(0.25, 1.1);
                            if to.distance(flat(c.home)) > 2.0 { to = flat(c.home) + h.dice.way() * h.dice.within(0.3, 1.2); }
                            if (0.02..0.55).contains(&above(to)) && h.clear_of_stones(to, 0.15) { c.to = to; c.mood = Mood::Run; }
                            c.left = 2.5;
                        } else if r < 0.68 { c.mood = Mood::Wave; c.left = h.dice.within(0.8, 2.4); }
                        else { c.mood = Mood::Feed; c.left = h.dice.within(1.0, 3.5); }
                    }
                }
            }
            let mut went = 0.0;
            if pace > 0.0 {
                let way = c.to - c.at;
                let far = way.length();
                if far > 1e-3 {
                    // боком: бок смотрит туда, куда бежит, и поворачивается он как ближе
                    let a = way.x.atan2(way.y) - PI * 0.5;
                    let (one, two) = (turn(c.yaw, a), turn(c.yaw, a + PI));
                    let t = if one.abs() < two.abs() { one } else { two };
                    c.yaw += t.clamp(-9.0 * dt, 9.0 * dt);
                    went = (pace * dt).min(far) * if t.abs() < 0.8 { 1.0 } else { 0.35 };
                    c.at += way / far * went;
                }
            }
            c.gait += went / 0.042;
            c.go += ((went > 0.0) as u8 as f32 - c.go) * ease(14.0, dt);
            c.claw += (claw - c.claw) * ease(9.0, dt);
            let out = match c.mood { Mood::Hidden => 0.0, Mood::Peek => 0.45, _ => 1.0 };
            c.out += (out - c.out) * ease(if out < c.out { 11.0 } else { 3.0 }, dt);
            let grow = c.here * c.here * (3.0 - 2.0 * c.here);
            // кучка с дыркой лежит по склону
            let (hx, hz) = (c.up.cross(Vec3::Z).normalize(), c.up);
            let hy = hx.cross(hz);
            let k = grow * c.size;
            h.herd(Kind::Burrow).put(c.home + c.up * 0.004, hx * k, hz * k, hy * k, [c.mud, 0.0, 0.0, 0.0], [c.size, 0.0, 0.0, 0.0]);
            if c.out > 0.03 {
                let (mut x, _, mut z) = axes(c.yaw, 0.0, 0.0, 1.0);
                x = (x - c.up * x.dot(c.up)).normalize();
                z = (z - c.up * z.dot(c.up) - x * z.dot(x)).normalize();
                // лезет из норки мордой вверх
                let tip = (1.0 - c.out) * 0.9;
                let (y2, z2) = (c.up * tip.cos() - z * tip.sin(), z * tip.cos() + c.up * tip.sin());
                let at = stand(c.at) - c.up * (1.0 - c.out) * 0.075 * c.size;
                h.herd(Kind::Crab).put(at, x * k, y2 * k, z2 * k, [c.gait.rem_euclid(TAU), c.go, c.claw, c.side], [c.size * 7.3 % 1.0, c.mud, 0.0, 0.0]);
            }
        }
    }

    fn frogs(&mut self, dt: f32, s: &Scene, h: &mut Hand) {
        let many = if s.share > 0.5 { 3 } else { 1 };
        while self.frogs.len() < many {
            self.frogs.push(Frog { at: Vec3::ZERO, yaw: 0.0, to: Vec2::ZERO, left: -1.0, leap: -1.0 });
        }
        let first = self.age < 0.5;
        for i in 0..self.frogs.len() {
            if self.frogs[i].left <= 0.0 && self.frogs[i].leap < 0.0 {
                self.frogs[i].left += dt;
                if self.frogs[i].left < 0.0 && !first { continue }
                for _ in 0..if first { 12 } else { 2 } {
                    let p = flat(s.eye) + h.dice.way() * h.dice.within(4.0, 17.0);
                    if !(0.02..0.20).contains(&above(p)) || slope(p) > 0.35 { continue }
                    // лягушкам нужна пресная вода: река, озеро, мангры
                    if map::along(p, &map::RIVER).0 > 17.0 && p.distance(map::SITES[2].at) > 38.0 { continue }
                    let Some(w) = (0..8).map(|k| p + Vec2::from_angle(TAU * k as f32 / 8.0) * 0.95).find(|q| above(*q) < -0.10) else { continue };
                    let at = stand(p);
                    if !(first || s.hidden(at, 14.0)) || s.near(at).0 < 6.0 || !h.clear_of_stones(p, 0.2) || self.frogs.iter().any(|f| f.at.distance(at) < 1.0) { continue }
                    let d = w - p;
                    self.frogs[i] = Frog { at, yaw: d.x.atan2(d.y) + h.dice.within(-0.9, 0.9), to: w, left: 1.0, leap: -1.0 };
                    break;
                }
                if self.frogs[i].left < 1.0 { self.frogs[i].left = -0.2; }
                continue;
            }
            let f = &mut self.frogs[i];
            let mut at = f.at;
            let mut nose = 0.0;
            if f.leap >= 0.0 {
                f.leap += dt / 0.46;
                let k = f.leap.min(1.0);
                let p = flat(f.at).lerp(f.to, k);
                at = Vec3::new(p.x, f.at.y + (WATER - 0.05 - f.at.y) * k + 1.35 * k * (1.0 - k), p.y);
                nose = 0.75 - 1.6 * k;
                let d = f.to - flat(f.at);
                f.yaw += turn(f.yaw, d.x.atan2(d.y)) * ease(16.0, dt);
                if f.leap >= 1.0 {
                    h.say(Say::Plop, Vec3::new(f.to.x, WATER, f.to.y), 0.6);
                    f.leap = -1.0;
                    f.left = -h.dice.within(9.0, 25.0);
                    continue;
                }
            } else {
                let (d, b) = s.near(at);
                if d < 2.6 + b.map_or(0.0, |b| b.pace * 0.3) || s.noise.iter().any(|(p, r)| p.distance(at) < *r * 0.4) { f.leap = 0.0; }
                if s.off(at) > 24.0 { f.left = -0.5; continue }
            }
            let grow = 1.0 - ((s.off(at) - 18.0) / 5.0).clamp(0.0, 1.0);
            let (x, y, z) = axes(f.yaw, nose, 0.0, grow.max(0.01));
            let stretch = if f.leap >= 0.0 { (f.leap * 5.0).min(1.0) } else { 0.0 };
            h.herd(Kind::Frog).put(at, x, y, z, [i as f32 * 0.37, stretch, 0.0, 0.0], [0.0; 4]);
        }
    }

    fn fry(&mut self, dt: f32, s: &Scene, h: &mut Hand) {
        let many = if s.share > 0.7 { 3 } else if s.share > 0.4 { 2 } else { 1 };
        while self.shoals.len() < many {
            self.shoals.push(Shoal { live: false, mid: Vec2::ZERO, to: Vec2::ZERO, left: 0.0, spurt: 0.0, all: vec![] });
        }
        let first = self.age < 0.5;
        let deep = |p: Vec2| -above(p);
        for i in 0..self.shoals.len() {
            if !self.shoals[i].live {
                for _ in 0..if first { 14 } else { 2 } {
                    let p = flat(s.eye) + h.dice.way() * h.dice.within(3.0, 16.0);
                    if !(0.22..0.95).contains(&deep(p)) || self.shoals.iter().any(|q| q.live && q.mid.distance(p) < 3.5) { continue }
                    if s.near(stand(p)).0 < 3.0 || !h.clear_of_stones(p, 0.5) { continue }
                    if !(0..6).all(|k| deep(p + Vec2::from_angle(k as f32) * 0.6) > 0.16) { continue }
                    let all = (0..SHOAL).map(|_| {
                        let off = h.dice.way() * 0.62 * h.dice.unit().sqrt();
                        Fish { at: Vec3::new(p.x + off.x, WATER - 0.12, p.y + off.y), v: Vec3::ZERO, off, yaw: 0.0, fear: 0.0 }
                    }).collect();
                    self.shoals[i] = Shoal { live: true, mid: p, to: p, left: 0.0, spurt: 0.0, all };
                    break;
                }
                continue;
            }
            let q = &mut self.shoals[i];
            if flat(s.eye).distance(q.mid) > 21.0 { q.live = false; continue }
            q.left -= dt;
            if q.left < 0.0 {
                q.left = h.dice.within(1.2, 5.0);
                let to = q.mid + h.dice.way() * h.dice.within(0.4, 2.2);
                if (0.2..1.1).contains(&deep(to)) && h.clear_of_stones(to, 0.4) { q.to = to; }
            }
            // стайка плывёт рывками, а не едет
            q.spurt = (q.spurt - dt * 0.7).max(0.0);
            if h.dice.chance(dt * 1.1) { q.spurt = 1.0; }
            let step = (q.to - q.mid).clamp_length_max(dt * (0.10 + 0.55 * q.spurt));
            q.mid += step;
            let head = (q.to - q.mid).normalize_or(Vec2::from_angle(i as f32));
            let mut fled = false;
            for (n, f) in q.all.iter_mut().enumerate() {
                let here = flat(f.at);
                let mut want = (q.mid + f.off - here) * 1.6 + head * (0.06 + 0.3 * q.spurt);
                for b in s.beasts {
                    let from = here - flat(b.at);
                    let d = from.length();
                    let reach = 1.5 + 0.25 * b.pace;
                    if d < reach && b.at.y < WATER + 0.3 {
                        want = from.normalize_or(Vec2::X) * 3.2 + h.dice.way() * 1.2;
                        if f.fear < 0.2 { fled = true; }
                        f.fear = 1.0;
                    }
                }
                f.fear = (f.fear - dt * 0.8).max(0.0);
                let sway = Vec2::from_angle(n as f32 * 2.4 + self.age * 0.6) * 0.05;
                let v = Vec2::new(f.v.x, f.v.z);
                let v = v + (want.clamp_length_max(0.45 + 2.6 * f.fear) + sway - v) * ease(if f.fear > 0.3 { 12.0 } else { 3.0 }, dt);
                let mut to = here + v * dt;
                // на мель не выскакивает
                if deep(to) < 0.10 { to = here; f.v *= 0.2; } else { f.v = Vec3::new(v.x, 0.0, v.y); }
                let d = deep(to);
                let y = WATER - (0.07 + 0.02 * (n % 5) as f32 + 0.10 * f.fear).min(d * 0.7);
                f.at = Vec3::new(to.x, f.at.y + (y - f.at.y) * ease(4.0, dt), to.y);
                if v.length() > 0.03 { f.yaw += turn(f.yaw, v.x.atan2(v.y)) * ease(9.0, dt); }
                let grow = 1.0 - ((s.off(f.at) - 14.0) / 5.0).clamp(0.0, 1.0);
                let (x, y, z) = axes(f.yaw, 0.0, 0.0, grow.max(0.01) * (0.8 + 0.09 * (n % 5) as f32));
                h.herds[Kind::Fry as usize].put(f.at, x, y, z, [n as f32 * 0.713 % 1.0, v.length().min(2.0), 0.0, 0.0], [0.0; 4]);
            }
            if fled { h.say(Say::Flick, Vec3::new(q.mid.x, WATER, q.mid.y), 0.5); }
        }
    }

    pub fn step(&mut self, dt: f32, s: &Scene, h: &mut Hand) {
        self.age += dt;
        self.crabs(dt, s, h);
        self.frogs(dt, s, h);
        self.fry(dt, s, h);
    }

    pub fn census(&self) -> Vec<(Kind, Vec3, bool)> {
        let mut out: Vec<_> = self.crabs.iter().map(|c| (Kind::Crab, stand(c.at), c.out > 0.2)).collect();
        out.extend(self.crabs.iter().map(|c| (Kind::Burrow, c.home, true)));
        out.extend(self.frogs.iter().filter(|f| f.left > 0.0).map(|f| (Kind::Frog, f.at, f.leap < 0.0)));
        out.extend(self.shoals.iter().filter(|q| q.live).flat_map(|q| q.all.iter().map(|f| (Kind::Fry, f.at, false))));
        out
    }
}
