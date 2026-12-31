//! Стаи: чем заняты сообща, куда перешли, кто родился и кто пришёл со стороны.
use crate::ground::ground;
use crate::kinds::*;
use crate::wild::*;
use crate::*;
use glam::Vec2;
use world::land;

/// Общее занятие стаи. Каждый в ней всё равно живёт по-своему, см. `mind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    Graze,
    Drink,
    Rest,
    Sleep,
    /// Переходит на новое место.
    Travel,
    /// Хищники обходят свои тропы.
    Patrol,
    Hunt,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Herd {
    pub kind: u8,
    pub home: Vec2,
    pub spot: Vec2,
    pub mode: Mode,
    pub left: f32,
    pub prey: Option<u8>,
    /// Охота: сколько уже длится и началась ли погоня.
    pub chase: f32,
    pub rush: bool,
    pub hunt_in: f32,
    /// Недавно всполошились: спать рано.
    pub alarm: f32,
    pub leader: Option<u8>,
    pub mid: Vec2,
    /// Как далеко разбрелись, м.
    pub born_in: f32,
    pub come_in: f32,
    tick: f32,
}

impl Herd {
    pub fn new(kind: u8, home: Vec2, left: f32) -> Herd {
        let mode = match kind { PLESKUN | SHNYR => Mode::Rest, KLYKACH => Mode::Sleep, _ => Mode::Graze };
        Herd { kind, home, spot: home, mode, left, prey: None, chase: 0.0, rush: false, hunt_in: 50.0, alarm: 0.0, leader: None, mid: home, born_in: 80.0, come_in: 40.0, tick: 0.0 }
    }
}

/// Пора ли виду спать.
pub(crate) fn sleepy(k: u8, hour: f32) -> bool {
    if kind(k).night { (8.5..17.0).contains(&hour) } else { !(5.6..21.3).contains(&hour) }
}

impl Wild {
    pub(crate) fn herds_step(&mut self, dt: f32) {
        for h in 0..self.herds.len() {
            let s = &mut self.herds[h];
            s.left -= dt;
            s.hunt_in -= dt;
            s.alarm = (s.alarm - dt).max(0.0);
            s.tick -= dt;
            if s.tick <= 0.0 {
                let gone = 0.5;
                s.tick = gone;
                self.herd_tick(h, gone);
            }
        }
    }

    fn herd_tick(&mut self, h: usize, dt: f32) {
        let mut s = self.herds[h];
        let k = kind(s.kind);
        let (mut n, mut grown, mut mid, mut thirst, mut hunger) = (0, 0, Vec2::ZERO, 0.0, 0.0);
        let mut lead: Option<(f32, u8)> = None;
        for b in self.beasts.iter().filter(|b| b.herd == h && b.friend.is_none() && !b.leaving) {
            n += 1;
            mid += b.at;
            thirst += b.thirst;
            hunger += b.hunger;
            if !b.cub {
                grown += 1;
                if b.down <= 0.0 && lead.is_none_or(|l| b.age > l.0) {
                    lead = Some((b.age, b.id));
                }
            }
        }
        if n > 0 {
            s.mid = mid / n as f32;
            thirst /= n as f32;
            hunger /= n as f32;
        }
        s.leader = lead.map(|l| l.1);

        // пополнение: детёныши у гнезда, а если взрослых мало, приходят чужаки издалека
        let room = self.beasts.len() < BEASTS - 6;
        if grown < k.many as usize && room {
            s.come_in -= dt;
            if s.come_in <= 0.0 {
                s.come_in = if grown == 0 { 25.0 } else { 70.0 };
                if let Some(at) = self.hidden(s.home, k) {
                    self.join(h, at, false);
                    self.tally[2] += 1;
                }
            }
        }
        if n < (k.many + k.cubs) as usize && grown >= 2.min(k.many as usize) && k.cubs + k.eggs > 0 && room && !sleepy(s.kind, self.hour) {
            s.born_in -= dt;
            if s.born_in <= 0.0 {
                s.born_in = self.rng.range(90.0, 170.0);
                let at = self.clear_near(s.home, k.reach * 1.6, k.wade * 0.3, 0.2);
                if let Some(id) = self.join(h, at, true) {
                    let mother = self.beasts.iter().filter(|b| b.herd == h && !b.cub && b.friend.is_none()).min_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at))).map(|b| b.id);
                    if let Some(i) = self.index(id) {
                        self.beasts[i].mother = mother;
                    }
                    self.deeds.push(Deed::Born { beast: id });
                    self.tally[1] += 1;
                }
            }
        }
        // лишние взрослые уходят искать своё место
        if grown > k.many as usize + 1 {
            let old = self.beasts.iter_mut().filter(|b| b.herd == h && !b.cub && b.friend.is_none() && !b.leaving && b.trust.iter().all(|t| *t < 6.0)).max_by(|a, b| a.age.total_cmp(&b.age));
            if let Some(b) = old {
                b.leaving = true;
            }
        }

        if sleepy(s.kind, self.hour) && s.alarm <= 0.0 && s.mode != Mode::Hunt {
            if s.mode != Mode::Sleep {
                s.mode = Mode::Sleep;
                s.spot = s.home;
            }
            s.left = 5.0;
        } else if s.mode == Mode::Hunt {
            self.hunt_tick(h, &mut s, dt);
        } else if s.left <= 0.0 || s.mode == Mode::Sleep {
            self.next_mode(&mut s, thirst, hunger, h);
        }
        self.herds[h] = s;
    }

    fn next_mode(&mut self, s: &mut Herd, thirst: f32, hunger: f32, h: usize) {
        let k = kind(s.kind);
        let noon = (11.5..15.0).contains(&self.hour);
        if k.meat && s.kind != PLESKUN {
            if hunger > 0.42 && s.hunt_in <= 0.0 {
                if let Some(p) = self.pick_prey(h, s) {
                    (s.mode, s.prey, s.chase, s.rush, s.left) = (Mode::Hunt, Some(p), 0.0, false, 130.0);
                    return;
                }
            }
            if thirst > 0.6 && s.mode != Mode::Drink {
                return self.to_water(s);
            }
            if s.mode == Mode::Patrol && self.rng.odds(0.65) {
                (s.mode, s.left) = (Mode::Rest, self.rng.range(35.0, 75.0));
                s.spot = s.mid;
                return;
            }
            (s.mode, s.left) = (Mode::Patrol, self.rng.range(30.0, 60.0));
            s.spot = self.patrol_spot(s);
            return;
        }
        if thirst > if s.mode == Mode::Drink { 0.7 } else { 0.55 } && s.kind != PLESKUN && s.kind != TONKONOG {
            return self.to_water(s);
        }
        let lazy = if s.kind == PLESKUN { 0.55 } else if noon { 0.42 } else { 0.16 };
        if s.mode != Mode::Rest && self.rng.odds(lazy) {
            (s.mode, s.left) = (Mode::Rest, self.rng.range(25.0, 50.0));
            if s.kind == PLESKUN {
                // греются у самой кромки
                s.spot = self.spot_for(s, 1.0);
            } else {
                s.spot = s.mid;
            }
            return;
        }
        let travel = s.mode == Mode::Graze && self.rng.odds(0.55);
        let next = self.spot_for(s, if travel { 1.0 } else { 0.6 });
        (s.mode, s.left) = if next.distance(s.mid) > 12.0 { (Mode::Travel, 25.0 + next.distance(s.mid)) } else { (Mode::Graze, self.rng.range(35.0, 80.0)) };
        s.spot = next;
    }

    /// Спугнули: стая переходит подальше от этого места, а не возвращается на него снова и снова.
    pub(crate) fn move_away(&mut self, h: usize, from: Vec2) {
        let mut s = self.herds[h];
        if s.mode == Mode::Hunt || sleepy(s.kind, self.hour) {
            return;
        }
        let far = (0..4).map(|_| self.spot_for(&s, 1.0)).max_by(|a, b| a.distance(from).total_cmp(&b.distance(from)));
        s.spot = far.unwrap_or(s.home);
        s.mode = if kind(s.kind).grass { Mode::Graze } else { Mode::Rest };
        s.left = self.rng.range(30.0, 55.0);
        self.herds[h] = s;
    }

    fn to_water(&mut self, s: &mut Herd) {
        let g = self.g;
        let bad: Vec<Vec2> = self.beasts.iter().filter(|b| fears(s.kind, false, b.kind)).map(|b| b.at).collect();
        let cost = |p: &Vec2| p.distance(s.mid) + bad.iter().map(|q| (28.0 - q.distance(*p)).max(0.0)).sum::<f32>();
        let best = g.shore.iter().min_by(|a, b| cost(a).total_cmp(&cost(b)));
        if let Some(p) = best {
            // не всегда к самому ближнему: места меняются
            let near: Vec<Vec2> = g.shore.iter().filter(|q| q.distance(*p) < 9.0).copied().collect();
            s.spot = near[self.rng.below(near.len())];
            (s.mode, s.left) = (Mode::Drink, 30.0 + s.spot.distance(s.mid) / 1.2);
        }
    }

    /// Новое место кормёжки в своих владениях.
    pub(crate) fn spot_for(&mut self, s: &Herd, far: f32) -> Vec2 {
        let g = self.g;
        let k = kind(s.kind);
        let water = matches!(s.kind, TONKONOG | PLESKUN);
        let mut best = (f32::MIN, s.home);
        for _ in 0..14 {
            let p = if water && !g.shore.is_empty() {
                g.shore.iter().map(|p| (p.distance(s.home) + self.rng.f() * k.range * 1.4 * far, p)).min_by(|a, b| a.0.total_cmp(&b.0)).map_or(s.home, |p| *p.1)
            } else {
                s.home + self.rng.round(k.range * far.max(0.4))
            };
            if !g.firm(p, k.wade * 0.6) || !g.free(p, 0.6) || land::edge(p) < 5.0 || p.distance(s.home) > k.range * 1.5 {
                continue;
            }
            let green = if water { 0.5 } else { land::grass(p) };
            let crowd = self.herds.iter().filter(|o| o.home != s.home && o.spot.distance(p) < 9.0).count() as f32;
            let folk = if self.nearest_folk(p) < 6.0 { 0.5 } else { 0.0 };
            let desk = land::PLACES.iter().any(|c| c.distance(p) < 5.5);
            let score = green - 0.35 * crowd - folk - if desk { 1.0 } else { 0.0 } + self.rng.f() * 0.5 - (g.steep(p, 1.5) - 0.3).max(0.0) * 2.0;
            if score > best.0 {
                best = (score, p);
            }
        }
        best.1
    }

    /// Хищник идёт дальше по тропе, иногда мимо начала игры.
    fn patrol_spot(&mut self, s: &Herd) -> Vec2 {
        let g = ground();
        let k = kind(s.kind);
        for _ in 0..20 {
            let p = if !g.trail.is_empty() && self.rng.odds(0.7) { g.trail[self.rng.below(g.trail.len())] } else { s.home + self.rng.round(k.range) };
            let p = p + self.rng.round(4.0);
            let lap = p.distance(s.mid);
            if g.firm(p, k.wade * 0.5) && g.free(p, k.reach) && (8.0..70.0).contains(&lap) && p.distance(s.home) < k.range * 2.4 && land::PLACES.iter().all(|c| c.distance(p) > 9.0) {
                return p;
            }
        }
        s.home
    }

    /// Место, где никто из игроков не увидит, как зверь появился.
    fn hidden(&mut self, home: Vec2, k: &Kind) -> Option<Vec2> {
        let mut best: Option<(f32, Vec2)> = None;
        for _ in 0..24 {
            let p = home + Vec2::from_angle(self.rng.f() * 6.283) * self.rng.range(12.0, 100.0);
            if !self.g.firm(p, k.wade * 0.5) || !self.g.free(p, k.reach.min(2.5)) || land::edge(p) < 3.0 {
                continue;
            }
            let far = self.nearest_folk(p).min(75.0);
            if best.is_none_or(|b| far > b.0) {
                best = Some((far, p));
            }
        }
        // на крошечном берегу спрятаться негде: хотя бы подальше
        best.filter(|b| b.0 > 38.0).map(|b| b.1)
    }

    pub(crate) fn pick_prey(&mut self, h: usize, s: &Herd) -> Option<u8> {
        let far = if s.kind == KLYKACH { 130.0 } else { 100.0 };
        let mut best: Option<(f32, u8)> = None;
        for b in self.beasts.iter().filter(|b| b.herd != h && b.down <= 0.0 && b.friend.is_none() && b.lost <= 0.0 && hunts(s.kind, b.kind, b.cub)) {
            let d = b.at.distance(s.mid);
            // последних из стаи не трогают: иначе вид пропал бы
            let left = self.beasts.iter().filter(|o| o.kind == b.kind).count();
            if d > far || left < 4 || b.at.distance(s.home) > far * 1.2 {
                continue;
            }
            let score = d * (0.6 + 0.4 * b.hp / b.full_hp()) + self.rng.f() * 45.0;
            if best.is_none_or(|b| score < b.0) {
                best = Some((score, b.id));
            }
        }
        best.map(|b| b.1)
    }

    /// Охота стаи: подкрасться, рвануть, а выдохлись или добыча ушла, бросить.
    fn hunt_tick(&mut self, h: usize, s: &mut Herd, dt: f32) {
        let done = |s: &mut Herd, wait: f32| {
            (s.mode, s.prey, s.left, s.rush, s.hunt_in) = (Mode::Rest, None, 12.0, false, wait);
            s.spot = s.mid;
        };
        let Some(p) = s.prey.and_then(|p| self.index(p)).map(|i| self.beasts[i]) else {
            // добыли: дальше каждый идёт к туше сам, см. mind
            return done(s, 90.0);
        };
        s.spot = p.at;
                let near = self.beasts.iter().filter(|b| b.herd == h && b.down <= 0.0 && !b.cub && b.friend.is_none()).map(|b| b.at.distance(p.at)).fold(f32::MAX, f32::min);
        if near == f32::MAX || !s.rush && s.left <= 0.0 || near > 150.0 {
            return done(s, 40.0);
        }
        if !s.rush {
            let quick = if s.kind == KLYKACH { 8.5 } else { 7.0 };
            // добыча заметила или уже близко: прятаться поздно
            if near < quick || near < 15.0 && p.flee {
                s.rush = true;
                s.chase = 0.0;
                if let Some(i) = self.beasts.iter().position(|b| b.herd == h && b.friend.is_none()) {
                    self.cry(i, cry::SNARL, 2.0);
                }
                self.tally[4] += 1;
            }
        } else {
            s.chase += dt;
            if p.down <= 0.0 && (s.chase > 9.5 || near > 24.0) {
                for b in self.beasts.iter_mut().filter(|b| b.herd == h) {
                    if b.hunt {
                        b.foe = None;
                        b.hunt = false;
                    }
                }
                done(s, 45.0);
            }
        }
    }

    /// Ушедшие далеко чужаки пропадают, когда их никто не видит.
    pub(crate) fn partings(&mut self) {
        if let Some(i) = self.beasts.iter().position(|b| b.leaving && b.age > 1.0) {
            let b = self.beasts[i];
            if self.nearest_folk(b.at) > 60.0 && (b.at.distance(self.herds[b.herd].home) > 45.0 || land::edge(b.at) < 6.0) {
                self.remove(i);
                self.tally[3] += 1;
            }
        }
    }
}
