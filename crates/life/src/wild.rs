//! Сам мир зверей: шаг времени у хозяина.
use crate::*;

/// Всё живое на берегу. Живёт у хозяина игры или у того, кто играет один.
pub struct Wild {
    beasts: Vec<Seen>,
    at: Vec<(Vec3, f32)>,
    time: f32,
    deeds: Vec<Deed>,
}

impl Wild {
    pub fn new(_seed: u32) -> Wild {
        // заготовка: звери стоят по кругу и бродят; ум появится здесь же
        let mut w = Wild { beasts: vec![], at: vec![], time: 0.0, deeds: vec![] };
        for (k, kind) in KINDS.iter().enumerate() {
            for n in 0..kind.many + kind.cubs {
                let a = k as f32 * 0.78 + n as f32 * 0.2;
                w.at.push((Vec3::new(a.sin(), 0.0, a.cos()) * (12.0 + n as f32 * 1.5), a));
                w.beasts.push(Seen { id: w.beasts.len() as u8, kind: k as u8, cub: n >= kind.many, eye: NOBODY, hp: 100, ..Default::default() });
            }
        }
        w
    }

    /// Шаг, обычно 1/20 с. `hour` 0..24, `rain` 0..1.
    pub fn step(&mut self, dt: f32, folk: &[Folk; PLAYERS], hour: f32, rain: f32) {
        let _ = (folk, hour, rain);
        self.time += dt;
        for (b, (p, yaw)) in self.beasts.iter_mut().zip(&mut self.at) {
            let v = Vec3::new(yaw.sin(), 0.0, yaw.cos()) * kind(b.kind).pace[0];
            *yaw += 0.25 * dt;
            *p += v * dt;
            b.act = Act::Walk;
            b.at = [(p.x * 100.0) as i16, (p.z * 100.0) as i16];
            b.yaw = (*yaw / std::f32::consts::TAU * 256.0).rem_euclid(256.0) as u8;
            b.vel = [(v.x * 10.0) as i8, (v.z * 10.0) as i8];
        }
    }

    pub fn plea(&mut self, slot: u8, p: &Plea) {
        let _ = (slot, p);
    }

    pub fn shot(&self) -> Shot {
        Shot { ms: (self.time * 1000.0) as u32, beasts: self.beasts.clone(), folk: [Vital { hp: 100, food: 100, ..Default::default() }; PLAYERS] }
    }

    /// Еда на берегу и номер списка: он растёт с каждой переменой.
    pub fn foods(&self) -> (u32, &[Food]) {
        (0, &[])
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
