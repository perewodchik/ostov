//! Ум одного зверя. Сверху вниз: опасность, драка, друг, охота, знакомство, свои дела.
use crate::herd::{Mode, sleepy};
use crate::kinds::*;
use crate::wild::*;
use crate::*;
use glam::Vec2;
use world::land;

/// С какого испуга зверь бежит и на каком успокаивается.
const RUN: f32 = 0.55;
const CALM: f32 = 0.22;

impl Wild {
    pub(crate) fn think(&mut self, i: usize, dt: f32) {
        self.sense(i, dt);
        let mut b = self.beasts[i];
        if b.flee || b.fear > RUN && b.foe.is_none() {
            return self.run_away(i, dt);
        }
        if b.foe.is_some() {
            return self.fight(i, dt);
        }
        if b.leaving {
            let away = (b.at - self.herds[b.herd].home).normalize_or(b.dir());
            b.go(b.at + away * 14.0, b.pace(0) * 1.3, 1.0, Act::Walk);
            self.beasts[i] = b;
            return;
        }
        if b.lost > 0.0 {
            return self.stray(i, dt);
        }
        if let Some(s) = b.friend {
            return self.follow(i, s as usize);
        }
        let h = self.herds[b.herd];
        if h.mode == Mode::Hunt && !b.cub && b.hp > 0.35 * b.full_hp() && h.prey.is_some() {
            return self.prowl(i);
        }
        if self.meet(i, dt) {
            return;
        }
        if b.cub && self.cub(i) {
            return;
        }
        self.idle(i);
    }

    /// Что вокруг: страшно ли, сердито ли, интересно ли.
    fn sense(&mut self, i: usize, dt: f32) {
        let mut b = self.beasts[i];
        let k = b.kin();
        let asleep = b.act == Act::Sleep;
        let home = self.herds[b.herd].home;
        let mut fright = 0.0f32;
        let mut angry: Option<(f32, u8)> = None;
        let mut stare: Option<(f32, u8)> = None;
        let cubs_near = !b.cub && self.beasts.iter().any(|c| c.cub && c.herd == b.herd && c.at.distance(b.at) < 7.0);
        for s in 0..PLAYERS {
            let p = self.folk[s];
            if !p.here() || p.down > 0.0 {
                continue;
            }
            let d = p.at.distance(b.at);
            if d > 34.0 || b.friend == Some(s as u8) || b.lead == Some(s as u8) {
                continue;
            }
            let tr = b.tr(s);
            if tr >= 1.0 {
                continue;
            }
            let size = (p.f.kilos / b.kilos()).max(0.05).sqrt().clamp(0.3, 3.0);
            // кто их не обижал, тот просто сосед: сторонятся вблизи, а не с другого конца луга
            let feared = if b.grudge[s] > 0.2 { size } else { size.min(1.6) };
            let wary = if b.grudge[s] > 0.2 { 1.0 } else { 0.62 };
            let coming = p.vel.dot((b.at - p.at) / d.max(0.1)).max(0.0);
            let treat = p.holds.is_some_and(|(dish, _)| likes(b.kind, dish) > 0.0);
            let nerve = 1.0 - k.brave * b.bold.min(1.1);
            // ближе этого стоять рядом с игроком страшно
            let mut far = 1.9 + wary * (3.0 * feared * nerve + coming * 1.5 * feared.sqrt() * (1.0 - 0.55 * k.brave));
            far *= 1.0 - 0.62 * p.calm;
            far *= (1.0 - 0.85 * tr) * if treat { 0.5 } else { 1.0 } * (1.0 + 1.6 * b.grudge[s]) * (1.0 + 0.25 * p.f.sharp) * if p.f.flying { 1.35 } else { 1.0 };
            if asleep || b.lost > 0.0 {
                far *= 0.55;
            }
            let guard = k.guard * if b.cub { 0.0 } else { 1.0 };
            // своё место бережёт: рядом с собой, у гнезда и возле детёнышей
            // тихому гостю прощают больше: его гонят только от самого гнезда
            let quiet = p.calm > 0.65;
            let nest = p.at.distance(home) < if quiet { guard * 0.65 } else { guard * 1.25 } && b.at.distance(home) < 14.0;
            let close = b.kind != HOHLACH && d < guard * if quiet { 0.75 } else { 1.0 } + p.f.wide;
            let mine = guard > 0.0 && (nest || close) || cubs_near && k.brave > 0.2 && !quiet && d < 3.4
                // ночью Клыкач на охоте, и чужак вполовину меньше ему по зубам
                || b.kind == KLYKACH && !sleepy(b.kind, self.hour) && b.hunger > 0.3 && d < 13.0 && p.f.kilos < 1.1 * b.kilos() && b.shy <= 0.0;
            let stand = k.brave * b.bold / size.powf(0.6) + if cubs_near { 0.35 } else { 0.0 } + if guard > 0.0 { 0.15 } else { 0.0 } - 0.4 * b.beaten;
            if mine && tr < 0.4 && !(treat && p.calm > 0.6) && stand > 0.5 && self.time > p.shield && b.sated <= 0.0
                && self.beasts.iter().filter(|o| o.foe == Some(s as u8) && o.herd == b.herd).count() < 2 {
                if angry.is_none_or(|a| d < a.0) {
                    angry = Some((d, s as u8));
                }
            } else if d < far {
                // страх растёт сразу настолько, насколько близко подошли
                fright = fright.max(0.45 + 1.1 * (1.0 - d / far));
                b.scare = p.at;
                b.scarer = s as u8;
            } else if d < far + 8.0 && (p.calm < 0.6 || d < 9.0) && !asleep {
                stare = Some((d, s as u8));
            }
            // спокойный игрок рядом понемногу становится своим
            if d < 5.0 + b.reach() && p.calm > 0.8 && b.trust[s] < 8.0 && b.fear < 0.3 {
                b.calm_t[s] += dt;
                if b.calm_t[s] > 12.0 {
                    b.calm_t[s] = 0.0;
                    self.beasts[i] = b;
                    self.warm(i, s, 1.0);
                    b = self.beasts[i];
                }
            }
        }
        for o in &self.beasts {
            if o.id == b.id || o.down > 0.0 || !fears(b.kind, b.cub, o.kind) || o.cub {
                continue;
            }
            let d = o.at.distance(b.at);
            let far = match o.act {
                Act::Sleep | Act::Rest => 3.0,
                // крадущегося замечает поздно, а пасущийся ещё позже
                Act::Stalk => if b.act == Act::Graze { 5.0 } else { 6.5 },
                _ if o.hunt && o.speed > 3.0 => 19.0,
                Act::Feast | Act::Down => 5.0,
                // просто идёт мимо: сторонятся, но не сломя голову
                _ => 7.5,
            } * if asleep { 0.6 } else { 1.0 } * if o.friend.is_some() { 0.5 } else { 1.0 };
            if d < far {
                // мать встаёт между хищником и детёнышем
                let stand = o.kind == SHNYR && cubs_near && k.brave * b.bold > 0.22 && b.hp > 0.5 * b.full_hp() && b.kind != SKOK;
                if stand {
                    if angry.is_none_or(|a| d < a.0) {
                        angry = Some((d, o.code()));
                    }
                } else {
                    fright = fright.max(0.5 + 1.0 * (1.0 - d / far));
                    b.scare = o.at;
                    b.scarer = o.code();
                }
            } else if d < far + 9.0 && !asleep && o.act != Act::Stalk {
                stare = stare.or(Some((d, o.code())));
            }
            // Валун ставит хищника на место, если тот подошёл к детёнышу
            if b.kind == VALUN && !b.cub && cubs_near && d < 11.0 {
                angry = Some((d, o.code()));
            }
        }
        if b.kind == VALUN && cubs_near && angry.is_none() {
            if let Some(o) = self.beasts.iter().find(|o| matches!(o.kind, SHNYR | KLYKACH) && !o.cub && o.down <= 0.0 && o.act != Act::Sleep && o.friend.is_none() && o.at.distance(b.at) < 9.0) {
                angry = Some((o.at.distance(b.at), o.code()));
            }
        }
        b.fear = b.fear.max(fright.min(1.2));
        if b.foe.is_none() && !b.flee && b.friend.is_none() {
            if let Some((_, who)) = angry.filter(|_| b.fear < RUN) {
                b.foe = Some(who);
                b.foe_t = 14.0;
                b.hits = 0;
                b.warn = self.rng.range(2.6, 4.2);
                b.hunt = false;
                b.task = Task::Free;
            } else if let Some((d, who)) = stare.filter(|_| b.shy <= 0.0 && !matches!(b.task, Task::Meet(_) | Task::Freeze(_)) && self.herds[b.herd].mode != Mode::Hunt) {
                b.task = Task::Freeze(who);
                b.task_t = self.rng.range(1.4, 3.2);
                b.shy = self.rng.range(9.0, 20.0) + if d > 10.0 { 6.0 } else { 0.0 };
            }
        }
        self.beasts[i] = b;
    }

    /// Бежит от страшного, к своим и мимо препятствий. Крик поднимает остальных.
    pub(crate) fn run_away(&mut self, i: usize, _dt: f32) {
        let mut b = self.beasts[i];
        let h = b.herd;
        if !b.flee {
            b.flee = true;
            b.foe = None;
            b.hunt = false;
            b.blow = None;
            b.task = Task::Free;
            b.asked = None;
            self.beasts[i] = b;
            // спугнул тот, кто никого не трогал: отскочит один, а стадо пасётся дальше
            let harmless = (b.scarer as usize) < PLAYERS && b.grudge[b.scarer as usize] <= 0.2;
            if harmless {
                self.herds[h].alarm = self.herds[h].alarm.max(4.0);
            } else if self.herds[h].alarm < 11.0 {
                self.herds[h].alarm = 14.0;
                self.cry(i, cry::FEAR, 3.0);
                self.alarm(i);
                self.move_away(h, b.scare);
            }
            b = self.beasts[i];
        }
        let from = self.body(b.scarer).map_or(b.scare, |o| o.at);
        let d = from.distance(b.at);
        if b.fear < CALM && d > 6.0 {
            // отбежал: оборачивается посмотреть, гонятся ли
            b.flee = false;
            b.task = Task::Freeze(b.scarer);
            b.task_t = self.rng.range(1.8, 3.5);
            b.shy = self.rng.range(8.0, 16.0);
            b.stand(Act::Alert, Some(from), b.scarer);
            self.beasts[i] = b;
            return;
        }
        let mut away = (b.at - from).normalize_or(b.dir());
        // друг спасается к тебе
        let home = b.friend.map_or(self.herds[h].home, |s| self.folk[s as usize].at) - b.at;
        if b.friend.is_some() && home.length() > 3.0 {
            away = (away + home.normalize() * 1.1).normalize_or(away);
        }
        // далеко от дома тянет к дому, если он не за спиной у страшного
        if home.length() > 20.0 && home.dot(away) > 0.0 {
            away = (away + home.normalize() * 0.5).normalize_or(away);
        }
        if land::edge(b.at) < 12.0 {
            away = (away + (land_start() - b.at).normalize_or(away) * 0.8).normalize_or(away);
        }
        // мелочь удирает рывками: прыжок вбок, миг передышки и снова, угадай куда
        let mut dash = 1.0;
        if b.kind == SKOK && d < 13.0 {
            let t = self.time / 0.66 + b.id as f32 * 0.37;
            let odd = (t.floor() as u32 ^ b.id as u32).wrapping_mul(2_654_435_761) >> 30 & 1 == 0;
            away = Vec2::from_angle(if odd { 0.80 } else { -0.80 }).rotate(away);
            dash = if t.fract() < 0.75 { 1.0 } else { 0.68 };
        }
        let to = if b.kind == PLESKUN {
            // в воде он дома
            self.g.shore.iter().filter(|p| (**p - b.at).dot(away) > -2.0).min_by(|p, q| p.distance(b.at).total_cmp(&q.distance(b.at))).map_or(b.at + away * 9.0, |p| *p + self.g.down(*p) * 9.0)
        } else {
            b.at + away * 11.0
        };
        // выдохся или ранен: бежит медленнее
        let tired = if b.wind > 1.5 { 1.0 } else { 0.78 } * (0.70 + 0.30 * (b.hp / b.full_hp()).clamp(0.0, 1.0));
        let pace = b.pace(2) * dash * tired * if d > 14.0 { 0.72 } else { 1.0 } * b.bold.clamp(0.93, 1.05);
        b.go(to, pace, 0.5, Act::Flee);
        b.want.eye = b.scarer;
        self.beasts[i] = b;
    }

    /// Испуг передаётся: своим сильно, чужой мелочи рядом слабее.
    pub(crate) fn alarm(&mut self, i: usize) {
        let a = self.beasts[i];
        for b in self.beasts.iter_mut().filter(|b| b.id != a.id && b.down <= 0.0 && b.friend.is_none()) {
            let d = b.at.distance(a.at);
            let own = b.herd == a.herd;
            if own && d < 18.0 && b.foe.is_none() || !own && d < 11.0 && b.kin().brave < 0.4 && a.scarer != b.code() {
                let much = if own { 0.75 } else { 0.42 } * (1.0 - 0.5 * a.scarer.checked_sub(PLAYERS as u8).map_or(b.trust.get(a.scarer as usize).map_or(0.0, |t| t / 15.0), |_| 0.0));
                if b.fear < much {
                    b.fear = much;
                    b.scare = a.scare;
                    b.scarer = a.scarer;
                    if matches!(b.act, Act::Sleep | Act::Rest) {
                        b.task = Task::Free;
                    }
                }
            }
        }
    }

    /// Друг идёт рядом, пасётся, когда ты стоишь, и прибегает на зов.
    fn follow(&mut self, i: usize, s: usize) {
        let mut b = self.beasts[i];
        let p = self.folk[s];
        let nth = self.beasts.iter().filter(|o| o.friend == b.friend && o.id < b.id).count();
        if !p.here() {
            // ты за столом: ждёт поблизости
            if b.at.distance(p.at) > 7.0 {
                b.go(p.at, b.pace(1), 5.0 + nth as f32, Act::Follow);
            } else if b.task_t <= 0.0 {
                b.task_t = self.rng.range(6.0, 14.0);
                b.stand(if self.rng.odds(0.6) { Act::Rest } else { Act::Stand }, None, s as u8);
            }
            self.beasts[i] = b;
            return;
        }
        // за кого друг дерётся, за того и он
        if let Some((foe, t)) = p.foe
            && self.time < t && b.hp > 0.3 * b.full_hp() && b.kind != SKOK
            && foe != b.code() && self.beasts.iter().find(|o| o.code() == foe).is_some_and(|o| o.friend.is_none() && o.down <= 0.0 && o.at.distance(b.at) < 25.0)
        {
            (b.foe, b.foe_t, b.warn, b.hunt) = (Some(foe), 12.0, 0.0, false);
            self.beasts[i] = b;
            return;
        }
        let gap = b.reach() + p.f.wide;
        let d = b.at.distance(p.at);
        let called = self.time < p.call;
        let slow = p.vel.length() < 0.4;
        if self.dig(i, s, called) {
            return;
        }
        let mut b = self.beasts[i];
        let side = [0.55, -0.55, 0.0][nth % 3];
        let back = Vec2::from_angle(-(p.f.yaw + std::f32::consts::PI + side)).perp();
        let spot = p.at + back * (gap + 1.5 + if nth == 2 { 1.2 } else { 0.0 });
        let near = if called { gap + 1.0 } else { gap + 3.8 };
        if slow && d < near + 1.5 {
            // стоим: у каждого своё дело, но недалеко
            if b.task_t <= 0.0 {
                b.task_t = self.rng.range(3.5, 9.0);
                let r = self.rng.f();
                let still = self.time - p.still;
                if r < 0.35 && b.kin().grass && land::grass(b.at) > 0.2 {
                    b.stand(Act::Graze, None, NOBODY);
                } else if still > 14.0 && r < 0.75 {
                    b.stand(Act::Rest, None, s as u8);
                } else if r < 0.85 {
                    b.stand(Act::Stand, Some(p.at), s as u8);
                } else {
                    let to = p.at + self.rng.round(gap + 3.0);
                    b.go(to, b.pace(0), 0.4, Act::Walk);
                }
            } else if b.want.pace == 0.0 && b.want.act == Act::Stand {
                b.want.face = Some(p.at);
            }
        } else {
            let far = b.at.distance(spot);
            let pace = if far > 9.0 || called { b.pace(2) } else if far > 3.5 { b.pace(1).max(p.vel.length() * 1.05) } else { b.pace(0).max(p.vel.length()) }.min(b.pace(2));
            b.go(spot + p.vel * 0.35, pace, 0.9, Act::Follow);
            b.want.eye = s as u8;
            b.task_t = 1.0;
        }
        self.beasts[i] = b;
    }

    /// Охотник в стае: крадётся, заходит сбоку, потом гонит.
    fn prowl(&mut self, i: usize) {
        let mut b = self.beasts[i];
        let h = self.herds[b.herd];
        let Some(p) = h.prey.and_then(|p| self.index(p)).map(|p| self.beasts[p]) else { return self.idle(i) };
        if h.rush {
            (b.foe, b.foe_t, b.warn, b.hunt) = (Some(p.code()), 11.0, 0.0, true);
            self.beasts[i] = b;
            return self.fight(i, 0.1);
        }
        let d = b.at.distance(p.at);
        let nth = self.beasts.iter().filter(|o| o.herd == b.herd && !o.cub && o.id < b.id).count();
        // первый идёт прямо, остальные обходят с боков
        let side = [0.0, 0.9, -0.9, 1.6][nth % 4];
        let from = (h.mid - p.at).normalize_or(-p.dir());
        let ring = (d * 0.55).clamp(5.0, 22.0);
        let to = if d < 7.0 { p.at } else { p.at + Vec2::from_angle(side).rotate(from) * ring };
        if d > 32.0 {
            b.go(to, b.pace(1) * 0.62, 1.0, Act::Walk);
        } else {
            b.go(to, b.pace(0) * if d > 18.0 { 1.35 } else { 1.0 }, 0.8, Act::Stalk);
        }
        b.want.eye = p.code();
        self.beasts[i] = b;
    }

    /// Любопытство: замер, подошёл, показал жест, ждёт ответа. Правда, если этим и занят.
    fn meet(&mut self, i: usize, _dt: f32) -> bool {
        let mut b = self.beasts[i];
        let k = b.kin();
        if let Task::Freeze(who) = b.task {
            let there = self.body(who).map(|o| o.at);
            if b.task_t > 0.0 && there.is_some() {
                b.stand(Act::Alert, there, who);
                self.beasts[i] = b;
                return true;
            }
            b.task = Task::Free;
            b.task_t = 0.0;
        }
        if let Task::Meet(s) = b.task {
            let p = self.folk[s as usize];
            let d = p.at.distance(b.at);
            if !p.here() || p.down > 0.0 || b.task_t <= 0.0 || d > 27.0 || p.vel.length() > 4.0 {
                b.task = Task::Free;
                b.task_t = 0.0;
                b.shy = self.rng.range(14.0, 30.0);
                self.beasts[i] = b;
                return false;
            }
            let treat = p.holds.is_some_and(|(dish, _)| likes(b.kind, dish) > 0.0);
            let gap = b.reach() + p.f.wide + if treat { 0.35 } else { 0.8 + 2.0 * (1.0 - b.tr(s as usize)) };
            b.want.face = Some(p.at);
            if d > gap + 0.5 {
                // подходит с остановками, будто не решается
                let shy = ((self.time * 0.6 + b.id as f32).sin() * 0.5 + 0.8).clamp(0.35, 1.0);
                b.go(p.at, b.pace(0) * if treat { 1.3 } else { shy }, gap, Act::Curious);
            } else if d < gap - 0.7 {
                let to = b.at + (b.at - p.at).normalize_or(b.dir()) * 1.2;
                b.go(to, b.pace(0) * 0.7, 0.3, Act::Curious);
            } else {
                b.stand(Act::Curious, Some(p.at), s);
                if b.sign_in <= 0.0 && b.asked.is_none() && b.fear < 0.3 && !b.cub {
                    let sign = [Sign::Song, Sign::Bow, Sign::Hop][self.rng.below(3)];
                    b.asked = Some((sign, s, 5.0));
                    b.sign_in = self.rng.range(7.0, 9.5);
                    self.deeds.push(Deed::Sign { who: b.code(), sign });
                }
            }
            b.want.eye = s;
            self.beasts[i] = b;
            return true;
        }
        // не пора ли познакомиться
        if b.fear > 0.25 || self.herds[b.herd].alarm > 6.0 || b.act == Act::Sleep {
            return false;
        }
        for s in 0..PLAYERS {
            let p = self.folk[s];
            let d = p.at.distance(b.at);
            if !p.here() || p.down > 0.0 || p.calm < 0.5 || d > 22.0 || b.grudge[s] > 0.35 {
                continue;
            }
            let treat = p.holds.is_some_and(|(dish, _)| likes(b.kind, dish) > 0.0);
            let crowd = self.beasts.iter().filter(|o| o.task == Task::Meet(s as u8)).count();
            if crowd >= if treat { 4 } else { 3 } || b.shy > if treat { 9.0 } else { 0.0 } {
                continue;
            }
            let wish = k.curious * (0.20 + 0.30 * b.tr(s)) + if treat { 0.35 } else { 0.0 };
            if self.rng.odds(wish) {
                b.task = Task::Meet(s as u8);
                b.task_t = self.rng.range(20.0, 34.0);
                b.sign_in = self.rng.range(1.5, 3.5);
                self.beasts[i] = b;
                return true;
            }
        }
        false
    }

    /// Детёныш держится матери, а рядом с ней играет.
    fn cub(&mut self, i: usize) -> bool {
        let mut b = self.beasts[i];
        let Some(m) = b.mother.and_then(|m| self.index(m)).map(|m| self.beasts[m]) else {
            // мать пропала: прибивается к любому взрослому своей стаи
            let next = self.beasts.iter().filter(|o| o.herd == b.herd && !o.cub && o.friend.is_none()).min_by(|p, q| p.at.distance(b.at).total_cmp(&q.at.distance(b.at))).map(|o| o.id);
            self.beasts[i].mother = next;
            return false;
        };
        let d = m.at.distance(b.at);
        let close = m.reach() + b.reach();
        if d > close + 5.0 {
            b.go(m.at, if d > close + 9.0 { b.pace(1) } else { b.pace(0) * 1.7 }, close + 0.8, Act::Walk);
            b.task = Task::Free;
            self.beasts[i] = b;
            return true;
        }
        if matches!(m.act, Act::Sleep | Act::Rest) && self.herds[b.herd].mode == Mode::Sleep {
            // спит под боком
            if d > close + 0.35 {
                b.go(m.at, b.pace(0), close + 0.25, Act::Walk);
            } else {
                b.stand(Act::Sleep, None, NOBODY);
            }
            self.beasts[i] = b;
            return true;
        }
        if let Task::Romp(to) = b.task {
            if b.task_t > 0.0 {
                if b.at.distance(to) < 0.6 {
                    // дразнит другого детёныша или носится вокруг матери
                    let mate = self.beasts.iter().find(|o| o.cub && o.id != b.id && o.herd == b.herd && o.at.distance(b.at) < 7.0).map(|o| o.at + o.vel() * 0.5);
                    let to = mate.filter(|_| self.rng.odds(0.6)).unwrap_or(m.at) + Vec2::from_angle(self.rng.f() * 6.283) * self.rng.range(1.0, 2.0) * (close * 0.8 + 0.6);
                    b.task = Task::Romp(to);
                }
                let Task::Romp(to) = b.task else { return true };
                b.go(to, b.pace(1) * 0.85, 0.35, Act::Play);
                self.beasts[i] = b;
                return true;
            }
            b.task = Task::Free;
            b.task_t = self.rng.range(4.0, 12.0);
        }
        if b.task_t <= 0.0 && self.rng.odds(0.16) && self.herds[b.herd].mode != Mode::Sleep {
            b.task = Task::Romp(b.at);
            b.task_t = self.rng.range(5.0, 11.0);
            self.beasts[i] = b;
            if self.rng.odds(0.4) {
                self.cry(i, cry::GLAD, 6.0);
            }
            return true;
        }
        false
    }

    /// Обычная жизнь: то, чем занята стая, но каждый по-своему.
    fn idle(&mut self, i: usize) {
        let mut b = self.beasts[i];
        let k = b.kin();
        let h = self.herds[b.herd];
        let near_home = 1.0 + k.reach * 1.2;
        // голодный хищник идёт к туше, травоядный к ягодам, если они рядом
        if !matches!(b.task, Task::Eat(_)) && b.hunger > if k.meat { 0.12 } else { 0.35 } && h.mode != Mode::Sleep && (b.task_t <= 0.0 || k.meat) {
            let far = if k.meat && b.kind != PLESKUN { 45.0 } else { 8.0 };
            let food = self.stock.list.iter().filter(|f| f.left > 0 && f.dish != Dish::Bone && likes(b.kind, f.dish) > 0.0).map(|f| (Vec2::new(f.at.x, f.at.z).distance(b.at), f.id)).filter(|f| f.0 < far).min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, id)) = food.filter(|f| self.beasts.iter().filter(|o| o.task == Task::Eat(f.1)).count() < 4)
                && (k.meat || self.rng.odds(0.03))
            {
                b.task = Task::Eat(id);
                b.task_t = 40.0;
            }
        }
        if let Task::Eat(id) = b.task {
            if let Some(f) = self.stock.list.iter().find(|f| f.id == id && f.left > 0 && f.dish != Dish::Bone).copied().filter(|_| b.task_t > 0.0) {
                let at = Vec2::new(f.at.x, f.at.z);
                let gap = b.reach() * 0.95 + if f.dish == Dish::Meat { 0.45 } else if f.dish == Dish::Berry { 0.5 } else { 0.05 };
                if b.at.distance(at) > gap + 0.25 {
                    b.go(at, b.pace(0) * 1.5, gap, Act::Walk);
                } else {
                    let act = if f.dish == Dish::Meat { Act::Feast } else { Act::Graze };
                    b.stand(act, Some(at), NOBODY);
                    if b.act == act && b.swing_in <= 0.0 {
                        b.swing_in = if f.dish == Dish::Meat { 6.0 } else { 2.5 };
                        b.hunger = (b.hunger - if f.dish == Dish::Meat { 0.2 } else { 0.12 }).max(0.0);
                        self.deeds.push(Deed::Ate { who: b.code(), food: id, dish: f.dish });
                        self.bitten(id);
                        if b.hunger < 0.05 {
                            b.task = Task::Free;
                        }
                    }
                }
                self.beasts[i] = b;
                return;
            }
            b.task = Task::Free;
            b.task_t = 0.0;
        }
        let nth = b.id as f32 * 2.4;
        match h.mode {
            Mode::Sleep => {
                // один сторожит, остальные спят вокруг гнезда
                let watch = k.herd > 0.3 && Some(b.id) == h.leader && (self.time / 40.0) as i32 % 2 == 0;
                let spot = h.home + Vec2::from_angle(nth) * (near_home + if k.many > 3 { 0.5 * (b.id % 3) as f32 } else { 0.0 });
                if b.at.distance(spot) > 1.2 && !matches!(b.task, Task::Nap(p, _) if p.distance(b.at) < 1.0) {
                    b.go(spot, b.pace(0), 0.5, Act::Walk);
                    if b.at.distance(spot) < 2.6 && b.stuck > 1.0 {
                        b.task = Task::Nap(b.at, true);
                    }
                } else {
                    b.stand(if watch { Act::Rest } else { Act::Sleep }, None, NOBODY);
                    if b.kind == TONKONOG && b.id % 2 == 0 {
                        b.want.act = Act::Rest;
                    }
                }
            }
            Mode::Rest => {
                let spot = h.spot + Vec2::from_angle(nth) * (1.0 + k.reach * 2.2 * (1.0 + (b.id % 3) as f32 * 0.6));
                match b.task {
                    Task::Nap(at, deep) if b.task_t > 0.0 && b.at.distance(at) < 1.5 => b.stand(if deep { Act::Sleep } else { Act::Rest }, None, NOBODY),
                    Task::Look(yaw) if b.task_t > 0.0 => {
                        let to = b.at + Vec2::new(yaw.sin(), yaw.cos()) * 5.0;
                        b.stand(Act::Stand, Some(to), NOBODY);
                    }
                    _ if b.at.distance(spot) > 5.0 => b.go(spot, b.pace(0), 1.0, Act::Walk),
                    _ => {
                        let r = self.rng.f();
                        b.task_t = self.rng.range(9.0, 26.0);
                        b.task = if r < 0.62 { Task::Nap(b.at, r < 0.14) } else { Task::Look(b.yaw + self.rng.range(-1.2, 1.2)) };
                        if r > 0.62 {
                            b.task_t *= 0.35;
                        }
                    }
                }
            }
            Mode::Drink => {
                let spot = h.spot + self.g.down(h.spot).perp() * ((b.id % 5) as f32 - 2.0) * (k.reach * 1.5 + 0.3);
                match b.task {
                    Task::Drink(at) if b.thirst > 0.02 && b.task_t > 0.0 => {
                        let down = self.g.down(at);
                        // встаёт так, чтобы морда была над водой
                        let stand = at - down * (k.reach * 1.05);
                        if b.at.distance(stand) > 0.7 && b.act != Act::Drink {
                            b.go(stand, b.pace(0), 0.35, Act::Walk);
                        } else {
                            b.stand(Act::Drink, Some(b.at + down * 4.0), NOBODY);
                            if b.act == Act::Drink {
                                b.thirst = (b.thirst - 0.045).max(0.0);
                            }
                        }
                    }
                    _ if b.thirst > 0.12 && b.at.distance(spot) < 8.0 => {
                        // свой кусочек кромки
                        let g = self.g;
                        let edge = (0..24).map(|n| spot + g.down(spot) * (n as f32 * 0.35 - 3.5)).find(|p| (0.02..0.22).contains(&g.deep(*p))).unwrap_or(spot);
                        b.task = Task::Drink(edge);
                        b.task_t = 26.0;
                    }
                    _ if b.at.distance(spot) > 7.0 => b.go(spot, if b.at.distance(spot) > 16.0 { b.pace(1) * 0.65 } else { b.pace(0) * 1.25 }, 4.0, Act::Walk),
                    _ => self.browse(&mut b, h.spot - self.g.down(h.spot) * 5.0, 5.0),
                }
            }
            Mode::Travel | Mode::Patrol => {
                // вожак впереди, остальные цепочкой за ним
                let lead = h.leader.and_then(|l| self.index(l)).map(|l| self.beasts[l]);
                let first = h.leader == Some(b.id);
                let to = match lead.filter(|_| !first) {
                    Some(l) => {
                        let nth = self.beasts.iter().filter(|o| o.herd == b.herd && o.id < b.id && Some(o.id) != h.leader).count() as f32;
                        l.at - l.dir() * (nth * 0.8 + 1.4) * (k.reach * 1.3 + 0.5) + l.dir().perp() * ((nth % 2.0) * 2.0 - 1.0) * k.reach
                    }
                    None => h.spot,
                };
                let d = b.at.distance(to);
                if first && d < 3.0 {
                    let s = &mut self.herds[b.herd];
                    s.left = s.left.min(0.0);
                    if h.mode == Mode::Travel {
                        s.mode = Mode::Graze;
                        s.left = 45.0;
                    }
                    b.stand(Act::Stand, None, NOBODY);
                } else {
                    // вожак ждёт отставших
                    let lag = first && self.beasts.iter().any(|o| o.herd == b.herd && o.friend.is_none() && !o.leaving && o.at.distance(b.at) > 14.0 + 4.0 * k.reach && o.at.distance(b.at) < 60.0);
                    // далеко идут рысцой, близко шагом
                    let quick = if h.spot.distance(b.at) > 14.0 { b.pace(1) * 0.6 / b.pace(0) } else { 1.25 };
                    if lag && (self.time * 0.2 + nth) % 2.0 < 1.0 {
                        b.stand(Act::Stand, None, NOBODY);
                    } else {
                        b.go(to, if d > 7.0 && !first { b.pace(1) * 0.8 } else { b.pace(0) * quick }, 0.8, Act::Walk);
                    }
                }
                b.task = Task::Free;
            }
            Mode::Graze | Mode::Hunt => {
                let room = 2.5 + (k.many as f32).sqrt() * (1.5 + k.reach * 1.3);
                self.browse(&mut b, h.spot, room);
                if self.rng.odds(0.004) {
                    self.beasts[i] = b;
                    let what = if self.rng.odds(0.6) { cry::MURMUR } else { cry::CALL };
                    self.cry(i, what, 12.0);
                    return;
                }
            }
        }
        // хищник траву не щиплет: стоит и нюхает
        if (k.meat && b.kind != PLESKUN || sleepy(b.kind, self.hour)) && b.want.act == Act::Graze && !matches!(b.task, Task::Eat(_)) {
            b.want.act = Act::Stand;
        }
        self.beasts[i] = b;
    }

    /// Щиплет траву: пятачок, несколько шагов, другой пятачок, иногда поднимает голову.
    fn browse(&mut self, b: &mut Beast, spot: Vec2, room: f32) {
        let k = b.kin();
        let g = self.g;
        if b.at.distance(spot) > room * 2.4 + 3.0 {
            b.task = Task::Free;
            let far = b.at.distance(spot);
            b.go(spot, if far > 16.0 { b.pace(1) * 0.7 } else { b.pace(0) * 1.3 }, room, Act::Walk);
            return;
        }
        match b.task {
            Task::Patch(at) if b.task_t > 0.0 => {
                if b.at.distance(at) > 0.55 && b.act != Act::Graze {
                    b.go(at, b.pace(0) * 0.85, 0.4, Act::Graze);
                } else {
                    b.stand(Act::Graze, None, NOBODY);
                    b.hunger = (b.hunger - 0.004).max(0.0);
                    if g.deep(b.at) > 0.0 {
                        b.thirst = (b.thirst - 0.006).max(0.0);
                    }
                }
            }
            Task::Look(yaw) if b.task_t > 0.0 => {
                let to = b.at + Vec2::new(yaw.sin(), yaw.cos()) * 5.0;
                b.stand(Act::Stand, Some(to), NOBODY);
            }
            Task::Free if b.task_t > 1.0 && b.task_t < 6.0 => b.stand(Act::Stand, None, NOBODY),
            _ => {
                if matches!(b.task, Task::Patch(_)) && self.rng.odds(0.42) {
                    b.task = Task::Look(b.yaw + self.rng.range(-1.3, 1.3));
                    b.task_t = self.rng.range(1.2, 3.4);
                    return;
                }
                let wet = matches!(b.kind, TONKONOG | PLESKUN);
                let mut best = (f32::MIN, b.at);
                for _ in 0..7 {
                    // чаще всего вперёд и недалеко
                    let turn = b.yaw + self.rng.range(-1.1, 1.1);
                    let step = self.rng.range(0.7, 1.5) * (0.9 + k.reach * 1.1);
                    let p = if self.rng.odds(0.84) { b.at + Vec2::new(turn.sin(), turn.cos()) * step } else { spot + self.rng.round(room) };
                    if !g.firm(p, b.wade() * 0.7) || !g.free(p, b.girth() + 0.15) || self.beasts.iter().any(|o| o.id != b.id && o.at.distance(p) < b.reach() + o.reach() + 0.4) {
                        continue;
                    }
                    let good = if wet { let d = g.deep(p); if (0.08..b.wade() * 0.7).contains(&d) { 1.0 } else { 0.0 } } else { land::grass(p) };
                    let score = good + 0.3 * self.rng.f() - 0.10 * (p.distance(spot) - room).max(0.0) - if land::PLACES.iter().any(|c| c.distance(p) < 4.0) { 1.0 } else { 0.0 };
                    if score > best.0 {
                        best = (score, p);
                    }
                }
                if best.0 < 0.12 {
                    // травы рядом нет: переходит в другой конец поляны
                    b.task = Task::Patch(spot + self.rng.round(room * 0.7));
                    b.task_t = self.rng.range(6.0, 10.0);
                } else {
                    b.task = Task::Patch(best.1);
                    b.task_t = self.rng.range(8.0, 19.0) + b.at.distance(best.1) / b.pace(0);
                    b.go(best.1, b.pace(0) * 0.85, 0.4, Act::Graze);
                    if b.act == Act::Graze {
                        b.act = Act::Walk;
                    }
                }
            }
        }
    }
}
