//! Поводы ходить вместе: друг откапывает подарки, а потерявшегося детёныша можно отвести к своим.
use crate::folk::feeds;
use crate::herd::{Mode, sleepy};
use crate::kinds::*;
use crate::wild::*;
use crate::*;
use glam::Vec2;
use world::land;

/// Сколько лежит выкопанное, с.
const KEEP: f32 = 300.0;
/// Сколько детёныш ждёт помощи, прежде чем сам побредёт домой, с.
const WAITS: f32 = 240.0;

impl Wild {
    /// Для проверок и съёмки: пусть сейчас потеряется детёныш, друг найдёт подарок, а этот зверь станет тушей.
    pub fn urge(&mut self, stray: bool, dig: bool, kill: Option<u8>) {
        if stray {
            self.stray_in = 0.0;
        }
        if dig {
            self.beasts.iter_mut().for_each(|b| b.dig_in = 0.0);
        }
        if let Some(i) = kill.and_then(|id| self.index(id)) {
            self.wound(i, 1e6, Vec2::ZERO, NOBODY, true);
        }
    }

    /// Друг рядом с тобой то и дело что-нибудь находит. Правда, если сейчас этим и занят.
    pub(crate) fn dig(&mut self, i: usize, s: usize, called: bool) -> bool {
        let mut b = self.beasts[i];
        let p = self.folk[s];
        let d = b.at.distance(p.at);
        let gap = b.reach() * 0.95 + 0.1;
        if let Task::Dig(at, dish, done) = b.task {
            if called || d > 15.0 || b.task_t <= 0.0 || p.vel.length() > 4.5 {
                b.task = Task::Free;
                b.dig_in = 25.0;
                self.beasts[i] = b;
                return false;
            }
            if b.at.distance(at) > gap + 0.25 {
                b.go(at, b.pace(1) * 0.6, gap, Act::Follow);
            } else if done == 0.0 {
                b.stand(Act::Feast, Some(at), NOBODY);
                b.task = Task::Dig(at, dish, self.time + 2.6);
            } else if self.time < done {
                b.stand(Act::Feast, Some(at), NOBODY);
            } else {
                b.task = Task::Free;
                b.task_t = 5.0;
                b.dig_in = self.rng.range(80.0, 150.0);
                b.stand(Act::Stand, Some(p.at), s as u8);
                self.beasts[i] = b;
                let kind = if dish == Dish::Bone { self.unknown(s) } else { NOBODY };
                let turn = self.rng.f() * 6.283;
                self.lay(dish, kind, at, turn, if dish == Dish::Meat { 2 } else { 1 }, KEEP);
                self.deeds.push(Deed::Dug { beast: b.id, slot: s as u8, dish });
                self.beasts[i].cry_in = 0.0;
                self.cry(i, cry::GLAD, 3.0);
                return true;
            }
            self.beasts[i] = b;
            return true;
        }
        if b.dig_in > 0.0 || called || p.vel.length() > 0.6 || d > 9.0 || self.time - p.still < 1.5 {
            return false;
        }
        let g = self.g;
        for _ in 0..12 {
            let at = p.at + Vec2::from_angle(self.rng.f() * 6.283) * self.rng.range(2.4, 6.0);
            if !g.firm(at, 0.0) || g.deep(at) > -0.05 || !g.free(at, 0.5) || self.stock.list.iter().any(|f| Vec2::new(f.at.x, f.at.z).distance(at) < 1.2) {
                continue;
            }
            b.task = Task::Dig(at, self.treat(b.kind, s), 0.0);
            b.task_t = 14.0;
            self.beasts[i] = b;
            return true;
        }
        false
    }

    /// Каждый ищет своё, но берёт то, что тебе по зубам. Изредка находит кость зверя, которого ты ещё не изучил.
    fn treat(&mut self, k: u8, s: usize) -> Dish {
        let f = self.folk[s].f;
        if self.rng.odds(if matches!(k, SKOK | SHNYR) { 0.35 } else { 0.15 }) && self.unknown(s) != NOBODY {
            return Dish::Bone;
        }
        let own = match k {
            SKOK | TONKONOG | PLESKUN => Dish::Shell,
            SHNYR | KLYKACH => Dish::Meat,
            _ => Dish::Fruit,
        };
        [own, Dish::Fruit, Dish::Shell, Dish::Meat].into_iter().find(|d| feeds(f.mouth, f.sharp, *d) > 0.0).unwrap_or(own)
    }

    /// Вид, чьей кости игрок ещё не изучал.
    fn unknown(&self, s: usize) -> u8 {
        let n = (self.time * 0.1) as usize;
        (0..KINDS.len()).map(|k| relic(k + n)).find(|k| !self.gifts.contains(&(s as u8, Gift::Bone, *k))).unwrap_or(NOBODY)
    }

    /// Время от времени чей-нибудь детёныш теряется недалеко от игрока.
    pub(crate) fn strays(&mut self, dt: f32) {
        self.stray_in -= dt;
        if self.stray_in > 0.0 {
            return;
        }
        self.stray_in = 15.0;
        if self.beasts.iter().any(|b| b.lost > 0.0) {
            return;
        }
        let on: Vec<usize> = (0..PLAYERS).filter(|s| self.folk[*s].here() && self.folk[*s].down <= 0.0 && !self.folk[*s].f.flying).collect();
        if on.is_empty() {
            return;
        }
        let me = self.folk[on[self.rng.below(on.len())]].at;
        // берём того, кого сейчас никто не видит
        let all: Vec<usize> = (0..self.beasts.len())
            .filter(|i| {
                let b = &self.beasts[*i];
                let h = &self.herds[b.herd];
                b.cub && b.down <= 0.0 && b.age < GROW * 0.7 && b.kind != PLESKUN && !sleepy(b.kind, self.hour) && h.mode != Mode::Hunt && h.home.distance(me) < 95.0 && self.nearest_folk(b.at) > 32.0
            })
            .collect();
        if all.is_empty() {
            return;
        }
        let i = all[self.rng.below(all.len())];
        let (herd, age, own) = (self.beasts[i].herd, self.beasts[i].age, self.beasts[i].own);
        let home = self.herds[herd].home;
        for _ in 0..60 {
            let at = me + Vec2::from_angle(self.rng.f() * 6.283) * self.rng.range(24.0, 40.0);
            let safe = self.beasts.iter().all(|o| o.at.distance(at) > if matches!(o.kind, SHNYR | KLYKACH) && !o.cub { 28.0 } else { 2.0 });
            if !safe || self.nearest_folk(at) < 22.0 || !(26.0..80.0).contains(&home.distance(at)) || !self.g.firm(at, 0.0) || !self.g.free(at, 0.9) || land::edge(at) < 6.0 || self.g.steep(at, 1.0) > 0.45 {
                continue;
            }
            self.remove(i);
            if let Some(j) = self.join(herd, at, true).and_then(|id| self.index(id)) {
                let b = &mut self.beasts[j];
                (b.age, b.own, b.lost, b.shy) = (age, own, WAITS, 0.0);
            }
            self.stray_in = self.rng.range(200.0, 320.0);
            return;
        }
    }

    /// Потерявшийся: зовёт, пока не подойдут спокойно или не споют, а потом семенит следом до своих.
    pub(crate) fn stray(&mut self, i: usize, dt: f32) {
        let mut b = self.beasts[i];
        b.lost -= dt;
        let (id, nest) = (b.id, b.herd as u8);
        let say = |w: &mut Wild, slot: u8, how: Stray| w.deeds.push(Deed::Stray { beast: id, slot, nest, how });
        if let Some(s) = b.lead {
            let p = self.folk[s as usize];
            let d = p.at.distance(b.at);
            if !p.here() || p.down > 0.0 || d > 24.0 {
                b.lead = None;
                b.lost = b.lost.max(90.0);
                say(self, s, Stray::Left);
                self.beasts[i] = b;
                return;
            }
            let kin = self.beasts.iter().filter(|o| o.herd == b.herd && !o.cub && o.friend.is_none() && o.down <= 0.0).map(|o| (o.at.distance(b.at), o.id)).min_by(|x, y| x.0.total_cmp(&y.0));
            if self.herds[b.herd].home.distance(b.at) < 7.0 || kin.is_some_and(|k| k.0 < 8.0) {
                (b.lost, b.lead, b.mother, b.task) = (0.0, None, kin.map(|k| k.1), Task::Free);
                self.beasts[i] = b;
                say(self, s, Stray::Home);
                self.beasts[i].cry_in = 0.0;
                self.cry(i, cry::GLAD, 2.0);
                self.thanks(i, s as usize, kin.map(|k| k.1));
                return;
            }
            let gap = b.reach() + p.f.wide + 0.7;
            if d > gap + 0.5 {
                b.go(p.at, if d > 5.0 { b.pace(2) } else if d > 2.8 { b.pace(1) } else { b.pace(0) * 1.5 }, gap, Act::Follow);
            } else {
                b.stand(Act::Stand, Some(p.at), s);
            }
            b.want.eye = s;
            // пока ведут, время не идёт
            b.lost = b.lost.max(60.0);
            self.beasts[i] = b;
            return;
        }
        if b.lost <= 0.0 {
            b.lost = 0.0;
            self.beasts[i] = b;
            return;
        }
        let near = (0..PLAYERS).filter(|s| self.folk[*s].here() && self.folk[*s].down <= 0.0).map(|s| (self.folk[s].at.distance(b.at), s)).min_by(|x, y| x.0.total_cmp(&y.0));
        b.stand(Act::Lost, near.filter(|n| n.0 < 14.0).map(|n| self.folk[n.1].at), near.filter(|n| n.0 < 14.0).map_or(NOBODY, |n| n.1 as u8));
        if let Some((d, s)) = near {
            let p = self.folk[s];
            if b.fear < 0.3 && b.grudge[s] < 0.4 && (d < 3.2 + p.f.wide && p.calm > 0.4 || d < 9.0 && self.time - p.sign_at < 1.5) {
                b.lead = Some(s as u8);
                say(self, s as u8, Stray::Led);
                self.beasts[i] = b;
                self.beasts[i].cry_in = 0.0;
                self.cry(i, cry::GLAD, 3.0);
                return;
            }
        }
        self.beasts[i] = b;
        self.cry(i, cry::CALL, 4.5);
    }

    /// Вся стая видела, кто привёл малыша.
    fn thanks(&mut self, i: usize, s: usize, mother: Option<u8>) {
        let herd = self.beasts[i].herd;
        for j in 0..self.beasts.len() {
            let o = self.beasts[j];
            if o.herd != herd || o.down > 0.0 || o.friend.is_some() {
                continue;
            }
            self.beasts[j].grudge[s] = 0.0;
            self.warm(j, s, if Some(o.id) == mother { 9.0 } else { 5.0 });
            if Some(o.id) == mother {
                self.deeds.push(Deed::Sign { who: o.code(), sign: Sign::Bow });
                let b = &mut self.beasts[j];
                if b.friend.is_none() {
                    (b.task, b.task_t, b.shy, b.sign_in, b.fear) = (Task::Meet(s as u8), 30.0, 0.0, 6.0, 0.0);
                }
            }
        }
    }
}

fn relic(i: usize) -> u8 {
    crate::ground::relic_kind(i)
}
