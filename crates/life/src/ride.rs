//! Верхом: большой друг везёт игрока. Дорогу выбирает седок, хозяин только держит зверя под ним,
//! считает, кого тот ударил по его слову, и ссаживает, когда зверь или седок падает без сил.
use crate::wild::*;
use crate::*;
use glam::Vec2;

/// Столько ждёт, пока седок окажется у него на спине, с.
const WAIT: f32 = 3.0;

/// Увезёт ли зверь такого весом в `kilos` седока весом в `rider`.
pub fn carries(kilos: f32, rider: f32) -> bool {
    kilos > 22.0 && kilos >= 0.6 * rider
}

impl Wild {
    pub(crate) fn ride(&mut self, s: usize, id: u8) {
        let me = self.folk[s];
        let Some(i) = self.index(id) else { return };
        let b = self.beasts[i];
        let near = me.f.wide + b.reach() + 5.0;
        if me.mount.is_some() || me.f.flying || b.trust[s] < 15.0 || b.friend.is_some_and(|f| f as usize != s) || b.rider.is_some() || b.cub || b.down > 0.0 || b.at.distance(me.at) > near || !carries(b.kilos(), me.f.kilos) {
            return;
        }
        self.folk[s].mount = Some(id);
        let b = &mut self.beasts[i];
        (b.rider, b.task, b.asked, b.foe, b.flee, b.fear, b.lead, b.detour) = (Some((s as u8, false, WAIT)), Task::Free, None, None, false, 0.0, None, (0.0, 0.0));
        b.speed = 0.0;
        self.cry(i, cry::GLAD, 1.0);
    }

    pub(crate) fn alight(&mut self, s: usize) {
        if let Some(i) = self.folk[s].mount.take().and_then(|id| self.index(id)) {
            let b = &mut self.beasts[i];
            (b.rider, b.act, b.want.act, b.want.pace, b.want.eye) = (None, Act::Stand, Act::Stand, 0.0, NOBODY);
            // стоит там, где слезли, а не бежит дальше
            (b.think_in, b.want.to, b.way, b.mark, b.stuck) = (0.0, b.at, b.yaw, b.at, 0.0);
            b.push = Vec2::ZERO;
        }
    }

    /// Кто ушёл лепить или упал, тот уже не едет.
    pub(crate) fn riders(&mut self, folk: &[Folk; PLAYERS]) {
        for (s, f) in folk.iter().enumerate() {
            let Some(id) = self.folk[s].mount else { continue };
            let lost = self.index(id).is_none_or(|i| self.beasts[i].down > 0.0 || self.beasts[i].rider.is_none());
            if lost || !f.on || self.folk[s].down > 0.0 {
                self.alight(s);
            }
        }
    }

    /// Шаг зверя, на котором едут.
    pub(crate) fn carry(&mut self, i: usize, dt: f32) {
        let mut b = self.beasts[i];
        let Some((s, aboard, wait)) = b.rider else { return };
        let p = self.folk[s as usize];
        // пока седок на экране у себя забирается на спину, зверь ждёт
        let aboard = aboard || p.at.distance(b.at) < 0.8;
        b.rider = Some((s, aboard, wait - dt));
        if aboard {
            b.at = p.at;
            b.yaw = p.f.yaw;
            b.speed = p.vel.dot(b.dir());
            b.push = p.vel - b.dir() * b.speed;
        } else {
            (b.speed, b.push) = (0.0, Vec2::ZERO);
        }
        (b.act, b.eye) = (Act::Ridden, s);
        b.stand(Act::Ridden, None, s);
        self.beasts[i] = b;
        self.blow_step(i, dt);
        if !aboard && wait <= dt {
            self.alight(s as usize);
        }
    }

    /// Бьёт того, кто ближе всех перед мордой, а если никого, то впустую.
    pub(crate) fn bid(&mut self, s: usize) {
        let Some(i) = self.folk[s].mount.and_then(|id| self.index(id)) else { return };
        let b = self.beasts[i];
        if b.blow.is_some() || b.swing_in > 0.0 {
            return;
        }
        let ahead = |at: Vec2| wrap(yaw_to(at - b.at) - b.yaw);
        let foe = self.beasts.iter()
            .filter(|o| o.id != b.id && o.friend != Some(s as u8) && o.trust[s] < 15.0 && o.rider.is_none())
            .map(|o| (o.at.distance(b.at) - o.reach() - b.reach(), ahead(o.at), o.code(), o.kin().high * o.small() * if o.down > 0.0 { 0.4 } else { 1.0 }))
            .filter(|(d, off, ..)| *d < 0.8 && off.abs() < 1.1)
            .min_by(|p, q| (p.0 + p.1.abs()).total_cmp(&(q.0 + q.1.abs())));
        let k = b.kin();
        let power = ((k.harm / 26.0).sqrt() * b.small()).clamp(0.12, 1.0);
        let (off, high) = foe.map_or((0.0, k.high * 0.7), |(_, off, _, high)| (off, high * 0.65));
        let b = &mut self.beasts[i];
        b.blows = b.blows.wrapping_add(1);
        b.swing_in = 0.75 * (b.kilos() / 60.0).powf(0.10);
        b.blow = foe.map(|f| (0.28, f.2, power));
        let (who, n) = (b.code(), b.blows);
        let bite = k.meat || n % 2 == 0 && b.kind != kinds::VALUN;
        self.deeds.push(Deed::Swing { who, n, bite, aim: [off, high] });
        if let Some(j) = foe.and_then(|f| self.index(f.2 - 10)) {
            self.warm(j, s, -8.0);
            self.beasts[j].grudge[s] = 1.0;
        }
    }
}
