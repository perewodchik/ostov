//! Драка: угроза, удар, раны, кто сдался и кто пропал.
use crate::herd::Mode;
use crate::kinds::*;
use crate::wild::*;
use crate::*;
use glam::Vec2;

/// Рука или пасть доходит до цели через столько секунд после начала.
const REACH_IN: f32 = 0.28;
/// Сколько побитый лежит, прежде чем встать, с.
pub const LIES: f32 = 12.0;

impl Wild {
    pub(crate) fn fight(&mut self, i: usize, dt: f32) {
        let mut b = self.beasts[i];
        let k = b.kin();
        let foe = b.foe.unwrap_or(NOBODY);
        let quit = |w: &mut Wild, mut b: Beast| {
            b.foe = None;
            b.hunt = false;
            b.warn = 0.0;
            b.task = Task::Free;
            b.task_t = 0.0;
            b.shy = b.shy.max(6.0);
            b.stand(Act::Stand, None, NOBODY);
            w.beasts[i] = b;
        };
        let Some(o) = self.body(foe).filter(|_| b.foe_t > 0.0) else { return quit(self, b) };
        if let Some(j) = foe.checked_sub(10).and_then(|id| self.index(id)) {
            // лежачего бьёт только охотник
            if self.beasts[j].down > 0.0 && !b.hunt {
                return quit(self, b);
            }
        }
        let d = o.at.distance(b.at);
        // проучил и хватит: если игрок не отвечает, больше двух раз за драку не бьёт
        if (foe as usize) < PLAYERS && !b.hunt && b.friend.is_none() && b.hits >= 2 && b.blow.is_none() && self.time - self.folk[foe as usize].hit_at > 6.0 {
            b.sated = 24.0;
            b.anger = 0.5;
            return quit(self, b);
        }
        let home = self.herds[b.herd].home;
        let player = (foe as usize) < PLAYERS;
        if !b.hunt && b.friend.is_none() && (d > 20.0 || b.at.distance(home) > 55.0) {
            return quit(self, b);
        }
        // друг дерётся, пока ты рядом: ушёл, и он за тобой
        if b.friend.is_some_and(|s| self.folk[s as usize].at.distance(b.at) > 11.0) {
            return quit(self, b);
        }
        // тяжело ранен: уносит ноги
        let least = if k.brave > 0.8 { 0.14 } else { 0.30 };
        if b.hp < least * b.full_hp() {
            b.fear = 1.0;
            b.scare = o.at;
            b.scarer = foe;
            b.foe = None;
            b.hunt = false;
            self.beasts[i] = b;
            return self.run_away(i, dt);
        }
        b.anger = (b.anger + dt * 0.9).min(1.0);
        if player && b.friend.is_none() && self.folk[foe as usize].green(self.time) {
            b.warn = b.warn.max(0.4);
        }
        if b.warn > 0.0 {
            // пугает: стоит, рычит, делает ложный выпад. Отступил, и мир
            b.warn -= dt;
            let edge = k.guard.max(2.6) + o.reach + 2.2;
            if d > edge + 3.0 {
                b.anger *= 0.5;
                return quit(self, b);
            }
            if d > edge {
                b.warn += dt * 1.3;
                b.foe_t = b.foe_t.min(6.0);
            }
            if d < b.reach() + o.reach + 0.7 {
                b.warn -= dt * 2.0;
            }
            let lunge = (self.time * 0.9 + b.id as f32).sin() > 0.72 && d > b.reach() + o.reach + 1.2;
            if lunge {
                b.go(o.at, b.pace(1) * 0.6, b.reach() + o.reach + 1.0, Act::Threat);
            } else {
                b.stand(Act::Threat, Some(o.at), foe);
            }
            b.want.eye = foe;
            if b.warn <= 0.0 {
                b.foe_t = 9.0;
            }
            self.beasts[i] = b;
            self.cry(i, cry::GROWL, 2.4);
            return;
        }
        let touch = b.reach() + o.reach * 0.8 + 0.12;
        let lead = o.at + o.vel * (d / b.pace(2)).min(0.6);
        // на игрока разом кидаются не больше двух, остальные кружат и ждут своей очереди
        let wait = player && b.friend.is_none() && self.beasts.iter().filter(|p| p.id < b.id && p.foe == Some(foe) && p.friend.is_none() && p.down <= 0.0 && p.at.distance(o.at) < 6.0).count() >= 2;
        if b.blow.is_none() && d < touch + 0.35 && b.swing_in <= 0.0 && !wait {
            let off = wrap(yaw_to(o.at - b.at) - b.yaw);
            if off.abs() < 0.8 {
                b.blows = b.blows.wrapping_add(1);
                b.hits = b.hits.saturating_add(1);
                let bite = k.meat || b.blows % 2 == 0 && b.kind != VALUN;
                b.swing_in = self.rng.range(0.95, 1.5) * (b.kilos() / 60.0).powf(0.10) * if player { 1.25 } else { 1.0 };
                let power = ((k.harm / 26.0).sqrt() * self.rng.range(0.75, 1.05) * b.small()).clamp(0.12, 1.0);
                b.blow = Some((REACH_IN, foe, power));
                self.deeds.push(Deed::Swing { who: b.code(), n: b.blows, bite, aim: [off, o.high * 0.65] });
            }
        }
        // после удара чуть отступает и снова заходит, а не толкается вплотную
        let back = !b.hunt && b.swing_in > 0.55 && b.blow.is_none();
        if wait {
            let turn = self.time * 0.5 + b.id as f32 * 2.1;
            let to = o.at + Vec2::new(turn.sin(), turn.cos()) * (touch + 2.6);
            b.go(to, b.pace(1) * 0.7, 0.5, Act::Fight);
        } else if back {
            let side = if b.id % 2 == 0 { 0.6 } else { -0.6 };
            let to = o.at + Vec2::from_angle(side).rotate((b.at - o.at).normalize_or(-b.dir())) * (touch + 1.1);
            b.go(to, b.pace(1) * 0.75, 0.3, Act::Fight);
            if d > touch + 0.4 {
                b.want.face = Some(o.at);
            }
        } else if d > touch {
            // догоняющий слабеет, когда выдохся
            // первый рывок охотника быстрее, чем он может бежать долго
            let pace = b.pace(2) * if b.hunt && b.wind > 5.0 { 1.06 } else if b.wind > 1.0 { 1.0 } else { 0.8 };
            // за убегающим целит дальше него: иначе сбавлял бы ход, едва догнав
            let past = (o.at - b.at).normalize_or(b.dir()) * o.vel.length() * 0.75;
            b.go(if d > touch + 1.5 { lead } else { o.at } + past, pace, touch * 0.85, Act::Fight);
        } else {
            b.stand(Act::Fight, Some(o.at), foe);
        }
        b.want.eye = foe;
        if player && !b.hunt {
            b.foe_t = b.foe_t.min(14.0);
        }
        self.beasts[i] = b;
    }

    pub(crate) fn blow_step(&mut self, i: usize, dt: f32) {
        let Some((t, foe, power)) = self.beasts[i].blow else { return };
        if t > dt {
            self.beasts[i].blow = Some((t - dt, foe, power));
            return;
        }
        self.beasts[i].blow = None;
        let b = self.beasts[i];
        let Some(o) = self.body(foe) else { return };
        let to = o.at - b.at;
        let off = wrap(yaw_to(to) - b.yaw);
        if to.length() > b.reach() + o.reach + 0.75 || off.abs() > 1.2 {
            return;
        }
        // вёрткая мелочь на бегу чаще уходит из-под самой пасти
        if foe >= 10 && self.index(foe - 10).is_some_and(|j| self.beasts[j].kind == SKOK && self.beasts[j].flee && self.beasts[j].speed > 2.0) && self.rng.odds(0.6) {
            return;
        }
        let way = to.normalize_or(b.dir());
        let harm = b.kin().harm * b.small().powi(2) * (b.kilos() / o.kilos).powf(0.28).clamp(0.5, 1.7) * self.rng.range(0.8, 1.2);
        let shove = way * (1.6 + 4.2 * power) * 0.9;
        let at = b.at + way * (to.length() - o.reach * 0.6);
        let high = self.g.height(at) + o.high * 0.6;
        self.deeds.push(Deed::Struck { who: foe, by: b.code(), at: Vec3::new(at.x, high, at.y), push: Vec3::new(shove.x, 0.8 + 1.2 * power, shove.y), power });
        if (foe as usize) < PLAYERS {
            // верхового прикрывает тот, на ком он едет
            let under = self.folk[foe as usize].mount.and_then(|id| self.index(id));
            self.wound_player(foe as usize, harm * if under.is_some() { 0.4 } else { 1.0 }, b.code());
            if let Some(j) = under {
                self.wound(j, harm * 0.6, Vec2::ZERO, b.code(), false);
            }
        } else if let Some(j) = self.index(foe - 10) {
            // вес уже учтён, а здоровье у всех разное
            // под седоком хищник добывает мясо по-настоящему
            let kill = b.hunt || b.rider.is_some() && b.kin().meat;
            self.wound(j, harm, shove, b.code(), kill);
        }
    }

    /// Зверь ранен. `kill`: охотник не остановится, пока добыча не затихнет.
    pub(crate) fn wound(&mut self, j: usize, harm: f32, push: Vec2, by: u8, kill: bool) {
        let from = self.body(by);
        let mut b = self.beasts[j];
        // друга побьют, но он отлежится
        let kill = kill && b.friend.is_none();
        b.push += push * (60.0 / b.kilos().max(8.0)).powf(0.4).clamp(0.4, 1.6);
        b.push = b.push.clamp_length_max(7.0);
        b.hp -= harm;
        if b.down > 0.0 {
            self.beasts[j] = b;
            if kill || b.friend.is_none() && b.hp < -0.6 * b.full_hp() {
                self.beasts[j].hp = f32::MIN;
                self.beasts[j].down = self.beasts[j].down.min(0.5);
            }
            return;
        }
        if b.hp <= 0.0 {
            b.hp = 0.0;
            b.down = if kill { 2.6 } else { LIES };
            b.downed_by = by;
            (b.foe, b.hunt, b.flee, b.blow, b.asked) = (None, false, false, None, None);
            b.task = Task::Free;
            if kill {
                b.hp = f32::MIN;
                self.tally[0] += 1;
            }
            self.beasts[j] = b;
            self.deeds.push(Deed::Fell { who: b.code(), by });
            self.cry(j, cry::PAIN, 0.0);
            let whose = by.checked_sub(10).map_or(Some(by), |id| self.index(id).and_then(|i| self.beasts[i].rider).map(|r| r.0));
            if let Some(s) = whose.filter(|s| (*s as usize) < PLAYERS) {
                self.give(s, Gift::Beaten, b.kind);
            }
            return;
        }
        self.beasts[j] = b;
        self.cry(j, cry::PAIN, 0.8);
        let Some(o) = from else { return };
        // бить в ответ или бежать: нрав, вес и свои рядом
        let kin = b.kin();
        let pals = self.beasts.iter().filter(|p| p.herd == b.herd && p.id != b.id && !p.cub && p.down <= 0.0 && p.at.distance(b.at) < 12.0).count() as f32;
        let size = (o.kilos / b.kilos()).powf(0.35);
        let will = kin.brave * b.bold / size + 0.10 * pals.min(3.0) * kin.brave + if b.hp > 0.6 * b.full_hp() { 0.08 } else if kin.meat { -0.04 } else { -0.15 } - 0.5 * b.beaten;
        if b.friend.is_some() || will > 0.42 && !b.cub {
            if b.foe != Some(by) {
                self.beasts[j].foe = Some(by);
                self.beasts[j].hunt = false;
                self.beasts[j].warn = 0.0;
            }
            self.beasts[j].foe_t = 13.0;
            self.beasts[j].sated = 0.0;
            self.beasts[j].anger = 1.0;
            self.beasts[j].flee = false;
            if kin.herd > 0.3 {
                self.rally(j, by);
            }
        } else {
            let b = &mut self.beasts[j];
            b.fear = 1.2;
            b.scare = o.at;
            b.scarer = by;
            b.foe = None;
            b.hunt = false;
            self.herds[b.herd].alarm = self.herds[b.herd].alarm.max(6.0);
            self.alarm(j);
        }
    }

    /// Зовёт своих на помощь: смелые бегут драться, остальные пугаются.
    fn rally(&mut self, j: usize, by: u8) {
        let a = self.beasts[j];
        self.cry(j, cry::SNARL, 2.0);
        let from = self.body(by).map_or(a.at, |o| o.at);
        for b in self.beasts.iter_mut().filter(|b| b.herd == a.herd && b.id != a.id && b.down <= 0.0 && b.foe.is_none() && b.friend.is_none() && b.at.distance(a.at) < 18.0) {
            if !b.cub && b.kin().brave * b.bold > 0.38 && b.hp > 0.4 * b.full_hp() {
                (b.foe, b.foe_t, b.warn, b.hunt) = (Some(by), 11.0, 0.0, false);
                b.flee = false;
            } else {
                b.fear = b.fear.max(0.8);
                b.scare = from;
                b.scarer = by;
            }
        }
    }

    /// Лежал и дождался своего: побитый встаёт, добыча становится тушей.
    pub(crate) fn rise_or_die(&mut self, i: usize) {
        if self.beasts[i].hp <= -1e6 {
            let (at, by) = (self.beasts[i].at, self.beasts[i].downed_by);
            self.carcass(i);
            // охотник и его стая сходятся к туше
            if let Some(h) = by.checked_sub(10).and_then(|id| self.index(id)).map(|j| self.beasts[j].herd) {
                let food = self.stock.list.iter().rfind(|f| f.dish == Dish::Meat && Vec2::new(f.at.x, f.at.z).distance(at) < 0.5).map(|f| f.id);
                for b in self.beasts.iter_mut().filter(|b| b.herd == h && b.friend.is_none()) {
                    b.hunger = b.hunger.max(0.5);
                    if let Some(id) = food {
                        b.task = Task::Eat(id);
                        b.task_t = 60.0;
                    }
                }
                let s = &mut self.herds[h];
                (s.mode, s.prey, s.rush, s.left, s.hunt_in) = (Mode::Rest, None, false, 45.0, 110.0);
                s.spot = at;
            }
            return;
        }
        let who = self.beasts[i].downed_by;
        let at = self.body(who).map(|o| o.at);
        let b = &mut self.beasts[i];
        b.hp = 0.35 * b.full_hp();
        b.down = 0.0;
        b.beaten = 1.0;
        b.fear = 1.1;
        b.scare = at.unwrap_or(b.at + b.dir());
        b.scarer = who;
        if (who as usize) < PLAYERS {
            b.grudge[who as usize] = 1.0;
        }
        b.think_in = 0.0;
    }
}
