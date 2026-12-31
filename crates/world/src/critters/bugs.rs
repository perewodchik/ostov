//! Насекомые: бабочки у цветов, стрекозы над водой, кузнечики из-под ног, ночью светлячки.
use super::*;
use crate::land::Kind as Plant;
use crate::map;
use std::collections::HashMap;

/// Сторона клетки, по которой ищем цветы. Мелкая, чтобы за кадр считать понемногу.
const CELL: f32 = 3.0;

struct Butterfly {
    live: bool,
    at: Vec3,
    v: Vec3,
    yaw: f32,
    flower: Vec3,
    sits: f32,
    jerk: Vec3,
    next: f32,
    phase: f32,
    seed: f32,
    grow: f32,
}

struct Dragonfly {
    live: bool,
    at: Vec3,
    to: Vec3,
    v: Vec3,
    yaw: f32,
    hover: f32,
    grow: f32,
}

struct Hopper {
    at: Vec3,
    v: Vec3,
    age: f32,
}

struct Spark {
    live: bool,
    at: Vec3,
    v: Vec3,
    seed: f32,
    grow: f32,
}

#[derive(Default)]
pub struct Bugs {
    flowers: HashMap<(i32, i32), Vec<Vec3>>,
    near: Vec<Vec3>,
    scan: usize,
    flies: Vec<Butterfly>,
    darts: Vec<Dragonfly>,
    hoppers: Vec<Hopper>,
    sparks: Vec<Spark>,
    age: f32,
    tick: f32,
}

/// Верхушки цветков в клетке. Стебли те же, что рисует plants::flower: бабочка садится точно на цветок.
fn blossoms(c: (i32, i32)) -> Vec<Vec3> {
    let mid = Vec2::new(c.0 as f32 + 0.5, c.1 as f32 + 0.5) * CELL;
    if above(mid) < 0.05 { return vec![] }
    land::plant_in(Plant::Flower, c.0, c.1, CELL).iter().map(|p| {
        let i = (p.seed * 97.0) as i32 % 4;
        let r = |k: i32| crate::hash(i, k, 3, 47);
        let a = r(1) * TAU;
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let top = out * 0.03 + (Vec3::Y + out * 0.28 * r(2)).normalize() * (0.24 + 0.20 * r(3));
        let (sn, cs) = p.turn.sin_cos();
        p.at + Vec3::new(cs * top.x + sn * top.z, top.y + 0.012, -sn * top.x + cs * top.z) * p.size
    }).collect()
}

impl Bugs {
    fn look_for_flowers(&mut self, s: &Scene) {
        let n = 4;
        let mid = (flat(s.eye) / CELL).floor().as_ivec2();
        let side = 2 * n + 1;
        for _ in 0..if self.age < 0.5 { 4 } else { 1 } {
            self.scan = (self.scan + 1) % (side * side) as usize;
            let c = (mid.x + self.scan as i32 % side - n, mid.y + self.scan as i32 / side - n);
            if self.scan == 0 {
                self.near = (-n..=n).flat_map(|j| (-n..=n).map(move |i| (mid.x + i, mid.y + j))).filter_map(|c| self.flowers.get(&c)).flatten().copied().collect();
                if self.flowers.len() > 3000 { self.flowers.clear() }
            }
            self.flowers.entry(c).or_insert_with(|| blossoms(c));
        }
    }

    fn butterflies(&mut self, dt: f32, s: &Scene, h: &mut Hand) {
        let many = (14.0 * s.share) as usize;
        let day = s.dark < 0.25 && s.rain < 0.15;
        while self.flies.len() < many {
            self.flies.push(Butterfly { live: false, at: Vec3::ZERO, v: Vec3::ZERO, yaw: 0.0, flower: Vec3::ZERO, sits: 0.0, jerk: Vec3::ZERO, next: 0.0, phase: 0.0, seed: h.dice.unit(), grow: 0.0 });
        }
        for f in &mut self.flies {
            if !f.live {
                // чем меньше вокруг цветов, тем меньше бабочек
                if day && self.near.len() > 3 && h.dice.chance(dt * (self.near.len() as f32 / 40.0).min(1.0) * 3.0) {
                    let at = self.near[(h.dice.unit() * self.near.len() as f32) as usize % self.near.len()];
                    if s.off(at) > 1.5 {
                        *f = Butterfly { live: true, at: at + Vec3::Y * h.dice.within(0.3, 0.9), v: Vec3::ZERO, yaw: h.dice.unit() * TAU, flower: at, sits: 0.0, jerk: Vec3::ZERO, next: 0.0, phase: h.dice.unit() * TAU, seed: h.dice.unit(), grow: 0.0 };
                    }
                }
                continue;
            }
            let stay = day && s.off(f.at) < 13.0;
            f.grow = (f.grow + if stay { dt * 1.5 } else { -dt }).clamp(0.0, 1.0);
            if f.grow <= 0.0 && !stay { f.live = false; continue }
            let (d, beast) = s.near(f.at);
            let scared = d < 1.1 + beast.map_or(0.0, |b| b.pace * 0.25 + b.high * 0.4) || s.noise.iter().any(|(p, r)| p.distance(f.at) < *r * 0.25);
            let mut wing;
            if f.sits > 0.0 {
                f.sits -= dt;
                f.at = f.flower;
                f.v = Vec3::ZERO;
                f.phase += dt;
                // сидит, медленно раскрывая и складывая крылья
                wing = 1.12 + 0.36 * (f.phase * 2.1 + f.seed * 9.0).sin();
                if scared || f.sits <= 0.0 || !day { f.sits = 0.0; f.v = Vec3::Y * 1.2; f.next = 0.0; f.flower = Vec3::INFINITY; }
            } else {
                if !f.flower.is_finite() || h.dice.chance(dt * 0.12) {
                    // следующий цветок где-нибудь недалеко
                    let i = (h.dice.unit() * self.near.len().max(1) as f32) as usize;
                    f.flower = match self.near.get(i) { Some(p) if p.distance(f.at) < 7.0 && s.near(*p).0 > 2.2 => *p, _ => f.at + Vec3::new(h.dice.within(-1.5, 1.5), 0.0, h.dice.within(-1.5, 1.5)) };
                }
                f.next -= dt;
                if f.next < 0.0 {
                    f.next = h.dice.within(0.10, 0.32);
                    f.jerk = Vec3::new(h.dice.within(-1.0, 1.0), h.dice.within(-0.9, 1.1), h.dice.within(-1.0, 1.0)) * if scared { 2.6 } else { 1.35 };
                }
                let to = f.flower - f.at;
                let far = flat(to).length();
                let low = ground(flat(f.at)).max(WATER) + 0.22;
                let mut want = Vec3::new(to.x, 0.0, to.z).clamp_length_max(1.15) + f.jerk * (far * 1.3).clamp(0.25, 1.0);
                want.y += if far < 0.5 { to.y * 2.2 - 0.05 } else { (low + 0.35 - f.at.y).clamp(-0.6, 1.4) };
                if scared && let Some(b) = beast {
                    want += (f.at - b.at).normalize_or(Vec3::Y) * 1.6 + Vec3::Y * 1.2;
                    f.flower = Vec3::INFINITY;
                }
                f.v += (want - f.v) * ease(5.0, dt);
                f.at += f.v * dt;
                f.at.y = f.at.y.max(ground(flat(f.at)).max(WATER) + 0.05);
                if f.flower.distance(f.at) < 0.07 && self.near.contains(&f.flower) { f.sits = h.dice.within(2.0, 7.0); }
                f.phase += dt * 58.0;
                wing = 0.45 + 0.95 * f.phase.sin();
                // между взмахами на миг замирает
                if (f.phase * 0.021 + f.seed * 6.0).sin() > 0.86 { wing = 0.35; }
                if flat(f.v).length() > 0.15 { f.yaw += turn(f.yaw, f.v.x.atan2(f.v.z)) * ease(7.0, dt); }
            }
            wing = wing.clamp(-0.6, 1.5);
            let k = f.grow * (0.85 + 0.35 * (f.seed * 7.0).fract());
            let (x, y, z) = axes(f.yaw, if f.sits > 0.0 { 0.15 } else { 0.35 }, 0.0, k.max(0.01));
            h.herds[Kind::Butterfly as usize].put(f.at, x, y, z, [f.seed, 0.0, 0.0, 0.0], [wing, 0.0, 0.0, 0.0]);
        }
    }

    fn dragonflies(&mut self, dt: f32, s: &Scene, h: &mut Hand) {
        let many = (6.0 * s.share) as usize;
        let day = s.dark < 0.2 && s.rain < 0.15;
        while self.darts.len() < many {
            self.darts.push(Dragonfly { live: false, at: Vec3::ZERO, to: Vec3::ZERO, v: Vec3::ZERO, yaw: 0.0, hover: 0.0, grow: 0.0 });
        }
        // над самой кромкой: река, озеро, мангры, лагуна
        let good = |p: Vec2| (-0.45..0.25).contains(&above(p)) && land::shore(p).abs() < 5.0;
        for f in &mut self.darts {
            if !f.live {
                let p = flat(s.eye) + h.dice.way() * h.dice.within(3.0, 12.0);
                if day && good(p) && map::along(p, &map::RIVER).0.min(p.distance(map::SITES[2].at) - 20.0).min(p.distance(map::SITES[0].at) - 14.0) < 14.0 {
                    let at = Vec3::new(p.x, WATER.max(ground(p)) + h.dice.within(0.5, 1.2), p.y);
                    *f = Dragonfly { live: true, at, to: at, v: Vec3::ZERO, yaw: h.dice.unit() * TAU, hover: 1.0, grow: 0.0 };
                }
                continue;
            }
            let stay = day && s.off(f.at) < 15.0;
            f.grow = (f.grow + if stay { dt * 2.0 } else { -dt * 2.0 }).clamp(0.0, 1.0);
            if f.grow <= 0.0 && !stay { f.live = false; continue }
            f.hover -= dt;
            let scared = s.near(f.at).0 < 1.3;
            if f.hover < 0.0 || scared {
                // висит, потом срывается в сторону и опять висит
                for _ in 0..3 {
                    let p = flat(f.at) + h.dice.way() * h.dice.within(0.6, 3.6);
                    if good(p) && s.near(stand(p)).0 > 1.6 {
                        f.to = Vec3::new(p.x, WATER.max(ground(p)) + h.dice.within(0.35, 1.3), p.y);
                        f.hover = h.dice.within(0.7, 3.0);
                        break;
                    }
                }
            }
            let to = f.to - f.at;
            let want = (to * 4.5).clamp_length_max(5.5);
            f.v += (want - f.v) * ease(9.0, dt);
            f.at += f.v * dt;
            if flat(to).length() > 0.25 { f.yaw += turn(f.yaw, to.x.atan2(to.z)) * ease(14.0, dt); }
            let (x, y, z) = axes(f.yaw, -0.05 * f.v.length().min(5.0), 0.0, f.grow.max(0.01));
            h.herds[Kind::Dragonfly as usize].put(f.at + Vec3::Y * 0.015 * (self.age * 5.0 + f.yaw).sin(), x, y, z, [f.yaw.abs() % 1.0, 0.0, 0.0, 0.0], [0.0; 4]);
        }
    }

    fn grasshoppers(&mut self, dt: f32, s: &Scene, h: &mut Hand) {
        self.tick -= dt;
        if self.tick < 0.0 && s.rain < 0.15 {
            self.tick = 0.22;
            for b in s.beasts {
                if b.pace < 0.6 || s.off(b.at) > 16.0 || self.hoppers.len() >= 11 { continue }
                let p = flat(b.at);
                if b.at.y > ground(p) + 0.7 || !h.dice.chance(0.55 * (b.pace / 3.0).min(1.0)) { continue }
                let from = p + h.dice.way() * h.dice.within(0.5, 1.5);
                if land::cover(from).meadow < 0.3 || land::grass(from) < 0.3 { continue }
                for _ in 0..1 + (h.dice.unit() * 2.4) as usize {
                    let way = (from - p + h.dice.way() * 0.8).normalize_or(Vec2::X) * h.dice.within(1.3, 3.0);
                    let at = stand(from) + Vec3::Y * h.dice.within(0.15, 0.4);
                    self.hoppers.push(Hopper { at, v: Vec3::new(way.x, h.dice.within(2.6, 4.0), way.y), age: 0.0 });
                }
                h.say(Say::Hop, stand(from), 0.5);
            }
        }
        self.hoppers.retain_mut(|b| {
            b.age += dt;
            b.v.y -= 7.5 * dt;
            b.at += b.v * dt;
            let land = ground(flat(b.at)) + 0.06;
            if b.at.y < land && b.age > 0.1 { return false }
            b.at.y = b.at.y.max(land);
            let level = flat(b.v).length();
            let (x, y, z) = axes(b.v.x.atan2(b.v.z), (b.v.y / level.max(0.1)).atan() * 0.8, 0.0, (b.age * 12.0).min(1.0));
            h.herds[Kind::Hopper as usize].put(b.at, x, y, z, [level * 3.7 % 1.0, 0.0, 0.0, 0.0], [b.age, 0.0, 0.0, 0.0]);
            true
        });
    }

    fn fireflies(&mut self, dt: f32, s: &Scene, h: &mut Hand) {
        let many = (44.0 * s.share) as usize;
        let night = s.dark > 0.45 && s.rain < 0.15;
        while self.sparks.len() < many {
            self.sparks.push(Spark { live: false, at: Vec3::ZERO, v: Vec3::ZERO, seed: h.dice.unit(), grow: 0.0 });
        }
        for f in &mut self.sparks {
            if !f.live {
                if !night { continue }
                let p = flat(s.eye) + h.dice.way() * h.dice.within(2.5, 24.0);
                let up = above(p);
                // лагуна и река у самой воды, в лесу повсюду
                let wood = p.distance(map::SITES[4].at) < map::SITES[4].round;
                let damp = map::along(p, &map::RIVER).0 < 15.0 || p.length() < 34.0 || p.distance(map::SITES[2].at) < 42.0;
                if up > -0.3 && (wood || damp && up < 0.9) && (wood || h.dice.chance(0.4 + land::grass(p))) {
                    *f = Spark { live: true, at: Vec3::new(p.x, ground(p).max(WATER) + h.dice.within(0.25, 1.5), p.y), v: Vec3::ZERO, seed: h.dice.unit(), grow: 0.0 };
                }
                continue;
            }
            let stay = night && s.off(f.at) < 27.0;
            f.grow = (f.grow + if stay { dt * 0.7 } else { -dt * 0.7 }).clamp(0.0, 1.0);
            if f.grow <= 0.0 && !stay { f.live = false; continue }
            let a = self.age * (0.35 + 0.3 * f.seed) + f.seed * 40.0;
            let mut want = Vec3::new(a.sin(), 0.45 * (a * 1.7).sin(), (a * 0.83).cos()) * 0.30;
            let low = ground(flat(f.at)).max(WATER);
            want.y += (low + 0.35 - f.at.y).max(0.0) * 2.0 - (f.at.y - low - 1.7).max(0.0);
            // расступаются перед зверем и смыкаются за ним
            for b in s.beasts {
                let from = f.at - (b.at + Vec3::Y * b.high * 0.5);
                let d = from.length();
                let r = 1.5 + b.high * 0.8;
                if d < r { want += from.normalize_or(Vec3::Y) * (r - d) * 1.9; }
            }
            f.v += (want - f.v) * ease(2.6, dt);
            f.at += f.v * dt;
            f.at.y = f.at.y.max(ground(flat(f.at)).max(WATER) + 0.08);
            h.herds[Kind::Firefly as usize].put(f.at, Vec3::X, Vec3::Y, Vec3::Z, [f.seed, f.grow, 0.0, 0.0], [0.0; 4]);
        }
    }

    pub fn step(&mut self, dt: f32, s: &Scene, h: &mut Hand) {
        self.age += dt;
        self.look_for_flowers(s);
        self.butterflies(dt, s, h);
        self.dragonflies(dt, s, h);
        self.grasshoppers(dt, s, h);
        self.fireflies(dt, s, h);
    }

    pub fn census(&self) -> Vec<(Kind, Vec3, bool)> {
        let mut out: Vec<_> = self.flies.iter().filter(|f| f.live).map(|f| (Kind::Butterfly, f.at, f.sits > 0.0)).collect();
        out.extend(self.darts.iter().filter(|f| f.live).map(|f| (Kind::Dragonfly, f.at, false)));
        out.extend(self.sparks.iter().filter(|f| f.live).map(|f| (Kind::Firefly, f.at, false)));
        out.extend(self.hoppers.iter().map(|f| (Kind::Hopper, f.at, false)));
        out
    }
}
