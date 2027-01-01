//! Игроки глазами хозяина: здоровье, сытость, что несут, и их просьбы.
use crate::herd::Herd;
use crate::kinds::*;
use crate::wild::*;
use crate::*;
use glam::Vec2;
use world::land::PLACES;

/// За сколько секунд на берегу сытость падает с полной до нуля.
pub const DRAIN: f32 = 720.0;
/// Сколько игрок лежит без сил и сколько потом его никто не трогает, с.
const FAINT: f32 = 4.0;
const SHIELD: f32 = 8.0;
/// Столько новичка щадят, с.
const GREEN: f32 = 200.0;
/// Сколько доверия стоит удар: самому зверю и его стае.
const HURT: f32 = 8.0;
const HURT_KIN: f32 = 4.0;
/// Сколько друзей ходит следом, и как далеко от своего гнезда игрок ещё встречает старых, м.
const PALS: usize = 3;
const PORCH: f32 = 12.0;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Person {
    pub f: Folk,
    pub at: Vec2,
    pub vel: Vec2,
    pub hp: f32,
    pub food: f32,
    pub down: f32,
    /// До какого времени его никто не трогает.
    pub shield: f32,
    pub holds: Option<(Dish, u8)>,
    /// Насколько спокойно держится: 1 стоит или идёт тихо.
    pub calm: f32,
    /// С какого времени стоит.
    pub still: f32,
    /// С кем дерётся и до какого времени это помнят друзья.
    pub foe: Option<(u8, f32)>,
    pub call: f32,
    pub hit_at: f32,
    /// Когда впервые вышел на берег.
    since: Option<f32>,
    /// Сколько старых друзей уже привёл.
    olds: usize,
    ate_at: f32,
    pub sign_at: f32,
    roar_at: f32,
    was_on: bool,
    /// На ком едет верхом.
    pub mount: Option<u8>,
}

impl Default for Person {
    fn default() -> Person {
        Person {
            f: Folk::default(), at: PLACES[0], vel: Vec2::ZERO, hp: 100.0, food: 80.0, down: 0.0, shield: 0.0, holds: None, calm: 0.5, still: 0.0, foe: None, call: -1.0,
            hit_at: -9.0, since: None, olds: 0, ate_at: -9.0, sign_at: -9.0, roar_at: -9.0, was_on: false, mount: None,
        }
    }
}

impl Person {
    pub fn here(&self) -> bool {
        self.f.on
    }
    /// Только пришёл и никого не трогал: такого пугают, но не бьют.
    pub fn green(&self, now: f32) -> bool {
        self.hit_at < 0.0 && self.since.is_none_or(|t| now - t < GREEN)
    }
    pub fn vital(&self) -> Vital {
        Vital { hp: self.hp.ceil().clamp(0.0, 100.0) as u8, food: self.food.ceil().clamp(0.0, 100.0) as u8, down: self.down > 0.0, holds: self.holds.map_or(0, |h| h.0 as u8 + 1) }
    }
}

/// Сколько сытости даёт порция этому рту: 0 не по зубам. `mouth`: 3 клюв, 4 пасть, 5 хобот, 6 нет.
pub fn feeds(mouth: u8, sharp: f32, dish: Dish) -> f32 {
    let base = match dish {
        Dish::Berry => 9.0,
        Dish::Fruit => 16.0,
        Dish::Shell => 13.0,
        Dish::Meat => 22.0,
        Dish::Bone => 0.0,
    };
    let fit = match (mouth, dish) {
        (3, Dish::Berry | Dish::Shell) => 1.0,
        (3, Dish::Fruit) => 0.7,
        (4, Dish::Meat) => 0.5 + 0.6 * sharp,
        (4, Dish::Shell) => 0.8,
        (4, _) => 1.0 - 0.5 * sharp,
        (5, Dish::Berry | Dish::Fruit) => 1.0,
        (6, Dish::Berry) => 0.5,
        _ => 0.0,
    };
    base * fit
}

impl Wild {
    pub(crate) fn people(&mut self, dt: f32, folk: &[Folk; PLAYERS]) {
        self.riders(folk);
        for s in 0..PLAYERS {
            let now = self.time;
            // верхом на большом звере и сам кажется большим
            let load = self.folk[s].mount.and_then(|id| self.index(id)).map_or(0.0, |i| self.beasts[i].kilos());
            let p = &mut self.folk[s];
            let f = folk[s];
            let sound = f.at.is_finite() && f.vel.is_finite() && f.yaw.is_finite();
            if sound {
                p.f = Folk { kilos: f.kilos.clamp(2.0, 5000.0) + load, high: f.high.clamp(0.1, 6.0), wide: f.wide.clamp(0.05, 1.5), sharp: f.sharp.clamp(0.0, 1.0), ..f };
                p.at = Vec2::new(f.at.x, f.at.z);
                p.vel = Vec2::new(f.vel.x, f.vel.z).clamp_length_max(20.0);
            }
            if p.f.on && !p.was_on {
                p.shield = now + 3.0;
                p.since.get_or_insert(now);
                p.calm = 0.5;
            }
            p.was_on = p.f.on;
            if !p.f.on {
                p.hp = (p.hp + dt * 1.5).min(100.0);
                p.foe = None;
                continue;
            }
            let speed = p.vel.length();
            let to = 1.0 - ((speed - 1.6) / 1.6).clamp(0.0, 1.0);
            p.calm += (to - p.calm) * (1.0 - (-dt * if to < p.calm { 3.0 } else { 0.55 }).exp());
            if speed > 0.4 {
                p.still = now;
            }
            if p.down > 0.0 {
                p.down -= dt;
                if p.down <= 0.0 {
                    p.hp = 60.0;
                    p.food = p.food.max(30.0);
                    p.shield = now + SHIELD;
                    p.holds = None;
                    self.deeds.push(Deed::Woke { slot: s as u8 });
                }
                continue;
            }
            p.food = (p.food - dt * 100.0 / DRAIN * (1.0 + 0.25 * (speed / 6.0).min(1.0))).max(0.0);
            if p.food > 30.0 && p.foe.is_none_or(|f| f.1 < now) {
                p.hp = (p.hp + dt * 0.9).min(100.0);
            } else if p.food <= 0.0 && p.hp > 25.0 {
                p.hp = (p.hp - dt * 0.7).max(25.0);
            }
        }
    }

    /// Для проверок: натравить этих зверей на игрока, без предупреждения.
    pub fn set_on(&mut self, slot: u8, pack: &[u8]) {
        self.folk[slot as usize].since = Some(-1e4);
        for b in self.beasts.iter_mut().filter(|b| pack.contains(&b.id) && b.down <= 0.0) {
            (b.foe, b.foe_t, b.warn, b.sated, b.fear, b.flee, b.friend, b.hits) = (Some(slot), 12.0, 0.0, 0.0, 0.0, false, None, 0);
        }
    }

    pub(crate) fn wound_player(&mut self, s: usize, harm: f32, by: u8) {
        let now = self.time;
        let p = &mut self.folk[s];
        if now < p.shield || p.down > 0.0 {
            return;
        }
        p.hp -= harm;
        p.foe = Some((by, now + 12.0));
        if p.hp > 0.0 {
            return;
        }
        p.hp = 0.0;
        p.down = FAINT;
        p.foe = None;
        self.deeds.push(Deed::Fell { who: s as u8, by });
        // лежачего не бьют: все расходятся
        for b in self.beasts.iter_mut().filter(|b| b.foe == Some(s as u8)) {
            b.foe = None;
            b.hunt = false;
            b.anger = 0.3;
            b.shy = 12.0;
        }
    }

    /// Доверие к игроку прибавилось или убавилось.
    pub(crate) fn warm(&mut self, i: usize, s: usize, by: f32) {
        let b = &mut self.beasts[i];
        let was = b.trust[s];
        // малыш от матери не уйдёт: другом станет, когда вырастет
        b.trust[s] = (was + by).clamp(0.0, if b.cub { 14.0 } else { 15.0 });
        let now = b.trust[s];
        if now as u8 != was as u8 {
            self.deeds.push(Deed::Trust { beast: b.id, slot: s as u8, now: now as u8, up: now > was });
        }
        if was < 15.0 && now >= 15.0 {
            let (id, herd, kind) = (b.id, b.herd, b.kind);
            self.befriend(i, s);
            self.give(s as u8, Gift::Friend, kind);
            // глядя на него, теплеет и стая
            for j in 0..self.beasts.len() {
                let o = self.beasts[j];
                if o.herd == herd && o.id != id && o.trust[s] < 7.5 {
                    self.warm(j, s, 7.5 - o.trust[s]);
                }
            }
            self.cry(i, cry::GLAD, 0.0);
        }
        if now < 9.0 && self.beasts[i].friend == Some(s as u8) {
            self.beasts[i].friend = None;
            self.beasts[i].task = Task::Free;
        }
    }

    fn befriend(&mut self, i: usize, s: usize) {
        let many = self.beasts.iter().filter(|b| b.friend == Some(s as u8)).count();
        if many < PALS && self.beasts[i].friend.is_none() && !self.beasts[i].cub {
            let b = &mut self.beasts[i];
            b.friend = Some(s as u8);
            b.task = Task::Free;
            (b.foe, b.fear, b.flee) = (None, 0.0, false);
        }
    }

    pub(crate) fn give(&mut self, slot: u8, gift: Gift, kind: u8) {
        if !self.gifts.contains(&(slot, gift, kind)) {
            self.gifts.push((slot, gift, kind));
            self.deeds.push(Deed::Gift { slot, gift, kind });
        }
    }

    /// Игрок ушёл из игры: его место займёт другой, со своим здоровьем и без чужих друзей.
    pub fn left(&mut self, slot: u8) {
        let s = slot as usize;
        if s < PLAYERS {
            self.alight(s);
            self.folk[s] = Person::default();
            self.gifts.retain(|g| g.0 != slot);
            for b in &mut self.beasts {
                (b.trust[s], b.grudge[s]) = (0.0, 0.0);
                if b.friend == Some(slot) {
                    b.friend = None;
                    b.task = Task::Free;
                }
                if b.lead == Some(slot) {
                    b.lead = None;
                }
                if b.foe == Some(slot) {
                    b.foe = None;
                }
            }
        }
    }

    /// Просьба игрока. Невозможную хозяин просто не замечает.
    pub fn plea(&mut self, slot: u8, p: &Plea) {
        let s = slot as usize;
        if s >= PLAYERS || !self.folk[s].here() || self.folk[s].down > 0.0 {
            return;
        }
        let now = self.time;
        let me = self.folk[s];
        let arm = 1.6 + me.f.wide + me.f.high * 0.9;
        match *p {
            Plea::Hit { beast, at, push, power, bite } => {
                let Some(i) = self.index(beast) else { return };
                let b = self.beasts[i];
                if !(at.is_finite() && push.is_finite() && power.is_finite()) || now - me.hit_at < 0.12 || b.at.distance(me.at) > arm + b.reach() + 2.2 {
                    return;
                }
                self.folk[s].hit_at = now;
                let power = power.clamp(0.0, 1.0);
                let push = push.clamp_length_max(12.0);
                self.deeds.push(Deed::Struck { who: b.code(), by: slot, at, push, power });
                let sharp = if bite { 1.0 + 0.8 * me.f.sharp } else { 1.0 + 0.2 * me.f.sharp };
                let harm = (5.0 + 31.0 * power) * sharp * (me.f.kilos / b.kilos()).powf(0.25).clamp(0.45, 1.8);
                if b.friend != Some(slot) {
                    self.folk[s].foe = Some((b.code(), now + 12.0));
                }
                self.beasts[i].grudge[s] = 1.0;
                self.warm(i, s, -HURT);
                for j in 0..self.beasts.len() {
                    if j != i && self.beasts[j].herd == b.herd && self.beasts[j].at.distance(b.at) < 20.0 && self.beasts[j].friend.is_none() {
                        self.warm(j, s, -HURT_KIN);
                        self.beasts[j].grudge[s] = self.beasts[j].grudge[s].max(0.5);
                    }
                }
                // мелочь от острого укуса уже не встаёт, крупного надо добивать нарочно
                let kill = bite && me.f.sharp > 0.35 && (b.kilos() < 15.0 || b.down > 0.0) || b.down > 0.0 && b.kilos() < 15.0;
                self.wound(i, harm, Vec2::new(push.x, push.z) * 0.8, slot, kill);
            }
            Plea::Eat { food } => {
                let Some(f) = self.food_near(s, food, arm) else { return };
                if f.dish == Dish::Bone {
                    self.folk[s].ate_at = now;
                    self.deeds.push(Deed::Ate { who: slot, food, dish: f.dish });
                    if f.kind != NOBODY {
                        self.give(slot, Gift::Bone, f.kind);
                    }
                    self.bitten(food);
                    return;
                }
                let much = feeds(me.f.mouth, me.f.sharp, f.dish);
                if much > 0.0 {
                    self.eat(s, much);
                    self.deeds.push(Deed::Ate { who: slot, food, dish: f.dish });
                    self.bitten(food);
                }
            }
            Plea::Take { food } => {
                let Some(f) = self.food_near(s, food, arm).filter(|f| f.dish != Dish::Bone && me.holds.is_none()) else { return };
                self.folk[s].ate_at = now;
                self.folk[s].holds = Some((f.dish, f.kind));
                self.bitten(food);
            }
            Plea::Give { beast } => {
                let (Some((dish, _)), Some(i)) = (me.holds, self.index(beast)) else { return };
                let b = self.beasts[i];
                let love = likes(b.kind, dish);
                if b.at.distance(me.at) > arm + b.reach() + 1.2 || b.down > 0.0 || b.foe.is_some() || b.flee || love <= 0.0 {
                    return;
                }
                self.folk[s].holds = None;
                self.deeds.push(Deed::Ate { who: b.code(), food: NOBODY, dish });
                let b = &mut self.beasts[i];
                b.hunger = (b.hunger - 0.25).max(0.0);
                b.hp = (b.hp + 0.2 * b.full_hp()).min(b.full_hp());
                b.grudge[s] *= 0.4;
                b.fear *= 0.4;
                b.shy = 0.0;
                if b.friend.is_none() {
                    b.task = Task::Meet(slot);
                    b.task_t = 26.0;
                    b.sign_in = b.sign_in.clamp(2.0, 5.0);
                }
                self.warm(i, s, 4.0 + love);
            }
            Plea::Drop => self.folk[s].holds = None,
            Plea::Ride { beast } => self.ride(s, beast),
            Plea::Off => self.alight(s),
            Plea::Bid => self.bid(s),
            Plea::Fed { what, much } => {
                if now - me.ate_at < 0.5 || !much.is_finite() {
                    return;
                }
                let held = me.holds.filter(|(d, _)| match what { 0 => matches!(d, Dish::Berry | Dish::Fruit), 1 => *d == Dish::Meat, 3 => *d == Dish::Shell, _ => false });
                if let Some((dish, _)) = held {
                    let food = feeds(me.f.mouth, me.f.sharp, dish);
                    if food > 0.0 {
                        self.folk[s].holds = None;
                        self.eat(s, food);
                    }
                } else {
                    self.eat(s, much.clamp(0.0, 0.35) * 100.0);
                }
            }
            Plea::Sign { sign } => self.answer(s, sign),
            Plea::Roar => self.roar(s),
            Plea::Old { kind, own } => self.old_friend(s, kind, own),
            Plea::Call => {
                self.folk[s].call = now + 9.0;
                // кто дружен, но жил дома, теперь пойдёт следом
                let mut near: Vec<(f32, usize)> = self.beasts.iter().enumerate().filter(|(_, b)| b.trust[s] >= 15.0 && b.friend.is_none() && b.at.distance(me.at) < 40.0).map(|(i, b)| (b.at.distance(me.at), i)).collect();
                near.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
                for (_, i) in near {
                    self.befriend(i, s);
                }
            }
        }
    }

    /// Тот самый друг из прошлой игры ждёт у гнезда игрока: доверяет сразу, подарка за него второй раз не дают.
    fn old_friend(&mut self, s: usize, kind: u8, own: [u8; 2]) {
        let me = self.folk[s];
        let many = self.beasts.iter().filter(|b| b.friend == Some(s as u8)).count();
        if me.olds >= PALS || many >= PALS || kind as usize >= KINDS.len() || me.at.distance(PLACES[s]) > PORCH {
            return;
        }
        let near = |h: &Herd| h.home.distance(PLACES[s]);
        let Some(h) = (0..self.herds.len()).filter(|h| self.herds[*h].kind == kind).min_by(|a, b| near(&self.herds[*a]).total_cmp(&near(&self.herds[*b]))) else { return };
        let k = crate::kinds::kind(kind);
        let at = self.clear_near(PLACES[s], 5.0 + k.reach, k.wade * 0.3, k.reach + 0.6);
        let Some(i) = self.join(h, at, false).and_then(|id| self.index(id)) else { return };
        self.folk[s].olds += 1;
        let b = &mut self.beasts[i];
        b.own = own;
        (b.trust[s], b.friend, b.shy, b.hunger, b.yaw) = (15.0, Some(s as u8), 0.0, 0.2, yaw_to(me.at - at));
        self.cry(i, cry::GLAD, 1.0);
    }

    fn food_near(&self, s: usize, id: u8, arm: f32) -> Option<Food> {
        let p = &self.folk[s];
        self.stock.list.iter().find(|f| f.id == id && f.left > 0).copied().filter(|f| self.time - p.ate_at > 0.35 && Vec2::new(f.at.x, f.at.z).distance(p.at) < arm + 1.4)
    }

    fn eat(&mut self, s: usize, much: f32) {
        let p = &mut self.folk[s];
        p.ate_at = self.time;
        p.food = (p.food + much).min(100.0);
        p.hp = (p.hp + much * 0.35).min(100.0);
    }

    /// Жест игрока: ответ на чужой или первый шаг к знакомству.
    fn answer(&mut self, s: usize, sign: Sign) {
        let now = self.time;
        if now - self.folk[s].sign_at < 0.6 {
            return;
        }
        let quiet = now - self.folk[s].sign_at > 5.0;
        self.folk[s].sign_at = now;
        let at = self.folk[s].at;
        self.deeds.push(Deed::Sign { who: s as u8, sign });
        let mut asked: Option<(f32, usize, Sign)> = None;
        let mut idle: Option<(f32, usize)> = None;
        for (i, b) in self.beasts.iter().enumerate() {
            let d = b.at.distance(at);
            if d > 10.0 || b.down > 0.0 || b.foe.is_some() || b.flee {
                continue;
            }
            if let Some((want, slot, _)) = b.asked.filter(|a| a.1 as usize == s) {
                let _ = slot;
                if asked.is_none_or(|a| d < a.0) {
                    asked = Some((d, i, want));
                }
            } else if idle.is_none_or(|a| d < a.0) && b.fear < 0.3 && b.trust[s] < 15.0 && b.act != Act::Sleep && b.grudge[s] < 0.4 {
                idle = Some((d, i));
            }
        }
        if let Some((_, i, want)) = asked {
            let b = &mut self.beasts[i];
            b.asked = None;
            b.task_t = b.task_t.max(16.0);
            if want == sign {
                b.sign_in = b.sign_in.min(3.2);
                self.warm(i, s, 3.0);
                self.cry(i, cry::GLAD, 1.5);
            } else {
                self.warm(i, s, -1.0);
            }
        } else if let Some((_, i)) = idle.filter(|_| quiet) {
            let b = &mut self.beasts[i];
            if b.friend.is_none() && self.folk[s].calm > 0.5 && b.kin().curious > 0.25 {
                b.task = Task::Meet(s as u8);
                b.task_t = b.task_t.max(20.0);
                b.sign_in = b.sign_in.clamp(1.6, 3.5);
                b.shy = 0.0;
                self.warm(i, s, 1.0);
            }
        }
    }

    fn roar(&mut self, s: usize) {
        if self.time - self.folk[s].roar_at < 1.2 {
            return;
        }
        self.folk[s].roar_at = self.time;
        let me = self.folk[s];
        for i in 0..self.beasts.len() {
            let b = self.beasts[i];
            let d = b.at.distance(me.at);
            if d > 16.0 || b.down > 0.0 || b.friend == Some(s as u8) {
                continue;
            }
            let size = (me.f.kilos / b.kilos()).sqrt().clamp(0.3, 2.5);
            let near = 1.0 - d / 22.0;
            let scare = near * size * (1.25 - b.kin().brave) * (1.0 - 0.6 * b.tr(s));
            if d < 9.0 && b.trust[s] > 0.0 {
                self.warm(i, s, -3.0);
            }
            let b = &mut self.beasts[i];
            if scare > 0.42 {
                b.fear = b.fear.max(0.45 + scare).min(1.3);
                (b.scare, b.scarer, b.foe, b.hunt) = (me.at, s as u8, None, false);
                b.think_in = 0.0;
            } else if b.kin().brave > 0.55 && d < 8.0 && self.time > me.shield && b.foe.is_none() {
                (b.foe, b.foe_t, b.warn, b.hunt) = (Some(s as u8), 10.0, 2.2, false);
            } else {
                b.task = Task::Freeze(s as u8);
                b.task_t = 2.0;
            }
        }
    }
}
