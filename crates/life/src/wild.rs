//! Сам мир зверей: шаг времени у хозяина.
// ЗАГЛУШКА: настоящий ум пишется отдельно, здесь ровно столько, чтобы проверить сеть и показ.
use crate::*;

pub struct Wild {
    beasts: Vec<Seen>,
    at: Vec<(Vec3, f32, f32)>,
    folk: [Vital; PLAYERS],
    who: [Folk; PLAYERS],
    down: [f32; PLAYERS],
    foods: Vec<Food>,
    rev: u32,
    time: f32,
    next: f32,
    deeds: Vec<Deed>,
}

impl Wild {
    pub fn new(_seed: u32) -> Wild {
        let vital = Vital { hp: 100, food: 60, ..Default::default() };
        let mut w = Wild { beasts: vec![], at: vec![], folk: [vital; 4], who: Default::default(), down: [0.0; 4], foods: vec![], rev: 1, time: 0.0, next: 1.0, deeds: vec![] };
        for (k, kind) in KINDS.iter().enumerate() {
            for n in 0..kind.many + kind.cubs {
                let a = k as f32 * 0.78 + n as f32 * 0.2;
                w.at.push((Vec3::new(a.sin(), 0.0, a.cos()) * (9.0 + n as f32 * 1.5) + Vec3::X * 12.0, a, 0.0));
                w.beasts.push(Seen { id: w.beasts.len() as u8, kind: k as u8, cub: n >= kind.many, eye: NOBODY, hp: 100, ..Default::default() });
            }
        }
        for i in 0..12u8 {
            let p = glam::Vec2::new(4.0 + i as f32 * 1.7, 3.0 + (i % 3) as f32 * 2.0);
            let dish = [Dish::Berry, Dish::Fruit, Dish::Shell, Dish::Meat, Dish::Bone][i as usize % 5];
            w.foods.push(Food { id: i, dish, kind: if i % 5 > 2 { i % 8 } else { NOBODY }, at: Vec3::new(p.x, world::land::height(p), p.y), turn: i as f32, left: 3 });
        }
        w
    }

    pub fn step(&mut self, dt: f32, folk: &[Folk; PLAYERS], _hour: f32, _rain: f32) {
        self.time += dt;
        self.who = *folk;
        for i in 0..PLAYERS {
            if self.down[i] > 0.0 {
                self.down[i] -= dt;
                if self.down[i] <= 0.0 {
                    self.folk[i] = Vital { hp: 50, food: 50, ..Default::default() };
                    self.deeds.push(Deed::Woke { slot: i as u8 });
                }
            }
        }
        self.next -= dt;
        if self.next <= 0.0 {
            self.next = 2.0;
            let i = self.time as usize % self.beasts.len();
            let id = self.beasts[i].id + 10;
            self.deeds.push([Deed::Cry { who: id, what: 6 }, Deed::Swing { who: id, n: 1, bite: true, aim: [0.0, f32::NAN] }, Deed::Sign { who: id, sign: Sign::Bow }][i % 3]);
        }
        for (b, (p, yaw, stun)) in self.beasts.iter_mut().zip(&mut self.at) {
            *stun = (*stun - dt).max(0.0);
            let go = if *stun > 0.0 { 0.0 } else { kind(b.kind).pace[0] };
            let v = Vec3::new(yaw.sin(), 0.0, yaw.cos()) * go;
            *yaw += 0.25 * dt;
            *p += v * dt;
            b.act = if *stun > 0.0 { Act::Alert } else { Act::Walk };
            b.at = [(p.x * 100.0) as i16, (p.z * 100.0) as i16];
            b.yaw = (*yaw / std::f32::consts::TAU * 256.0).rem_euclid(256.0) as u8;
            b.vel = [(v.x * 10.0) as i8, (v.z * 10.0) as i8];
        }
    }

    pub fn plea(&mut self, slot: u8, p: &Plea) {
        let s = slot as usize;
        let me = self.who[s].at;
        match *p {
            Plea::Hit { beast, at, push, power, .. } => {
                if let Some(b) = self.beasts.iter_mut().find(|b| b.id == beast) {
                    b.hp = b.hp.saturating_sub(10);
                    b.anger = 15;
                    self.at[beast as usize].2 = 1.0;
                    self.deeds.push(Deed::Struck { who: beast + 10, by: slot, at, push, power });
                    if b.kind == 5 {
                        self.folk[s].hp = 0;
                        self.folk[s].down = true;
                        self.down[s] = 3.0;
                        self.deeds.push(Deed::Fell { who: slot, by: beast + 10 });
                    }
                }
            }
            Plea::Eat { food } | Plea::Take { food } => {
                if let Some(f) = self.foods.iter_mut().find(|f| f.id == food && f.left > 0 && f.at.distance(me) < 4.0) {
                    f.left -= 1;
                    self.rev += 1;
                    if matches!(p, Plea::Take { .. }) {
                        self.folk[s].holds = f.dish as u8 + 1;
                    } else {
                        self.folk[s].food = (self.folk[s].food + 10).min(100);
                        self.deeds.push(Deed::Ate { who: slot, food, dish: f.dish });
                    }
                }
            }
            Plea::Give { beast } => {
                if self.folk[s].holds > 0
                    && let Some(b) = self.beasts.iter_mut().find(|b| b.id == beast)
                {
                    self.folk[s].holds = 0;
                    b.trust[s] = (b.trust[s] + 5).min(15);
                    self.deeds.push(Deed::Trust { beast, slot, now: b.trust[s], up: true });
                }
            }
            Plea::Drop => self.folk[s].holds = 0,
            Plea::Fed { much, .. } => self.folk[s].food = (self.folk[s].food + (much * 100.0) as u8).min(100),
            Plea::Sign { sign } => self.deeds.push(Deed::Sign { who: slot, sign }),
            Plea::Roar | Plea::Call => {}
        }
    }

    pub fn shot(&self, slot: Option<u8>) -> Shot {
        let near = |b: &&Seen| slot.is_none_or(|s| Vec3::new(b.at[0] as f32 * 0.01, 0.0, b.at[1] as f32 * 0.01).distance(self.who[s as usize].at.with_y(0.0)) < 130.0);
        Shot { ms: (self.time * 1000.0) as u32, beasts: self.beasts.iter().filter(near).take(48).copied().collect(), folk: self.folk }
    }

    /// Еда на берегу и номер списка: он растёт с каждой переменой.
    pub fn foods(&self) -> (u32, &[Food]) {
        (self.rev, &self.foods)
    }

    /// Что случилось с прошлого раза.
    pub fn deeds(&mut self) -> Vec<Deed> {
        std::mem::take(&mut self.deeds)
    }
}

/// Гнёзда видов: у всех игроков одни и те же.
pub fn nests() -> Vec<Nest> {
    vec![]
}
