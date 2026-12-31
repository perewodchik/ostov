//! Ходьба: куда повернуть, чтобы дойти и ни во что не упереться.
use crate::ground::DESK;
use crate::wild::*;
use glam::Vec2;
use std::f32::consts::TAU;
use world::land::PLACES;

const WAYS: usize = 16;

impl Wild {
    /// Выбирает из шестнадцати сторон ту, что ближе к цели и безопасна.
    fn pick_way(&mut self, i: usize) {
        let mut b = self.beasts[i];
        let to = b.want.to - b.at;
        let far = to.length();
        let mut aim = yaw_to(to);
        if b.detour.1 > 0.0 {
            aim = b.detour.0;
        }
        let g = self.g;
        let (girth, wade) = (b.girth(), b.wade() + 0.02);
        let look = (girth + 0.7 + b.speed * 0.45).min(far.max(0.5) + 0.3);
        let mut near: Vec<(Vec2, f32)> = vec![];
        for (k, o) in self.beasts.iter().enumerate() {
            if k != i && o.at.distance_squared(b.at) < 36.0 && b.foe != Some(o.code()) && o.at.distance(b.want.to) > 0.6 {
                near.push((o.at + o.vel() * 0.3, (o.reach() + b.reach()) * 0.72 + 0.1));
            }
        }
        for (s, p) in self.folk.iter().enumerate() {
            if p.here() && p.at.distance_squared(b.at) < 36.0 && b.foe != Some(s as u8) {
                near.push((p.at, p.f.wide + b.reach() + 0.3));
            }
        }
        // земля под ногами уже плохая: тогда смотрим, где лучше
        let bad = !g.firm(b.at, wade);
        let home = g.height(b.at);
        let mut all = [0.0f32; WAYS];
        for (k, out) in all.iter_mut().enumerate() {
            let turn = aim + k as f32 * TAU / WAYS as f32;
            let d = Vec2::new(turn.sin(), turn.cos());
            let mut score = (turn - aim).cos() + 0.22 * (turn - b.yaw).cos() + 0.15 * (turn - b.way).cos();
            for (step, weight) in [(0.45, 3.4), (1.0, 2.0), (2.1, 0.7)] {
                let long = look * step;
                if step > 2.0 && long > far + 0.5 {
                    continue;
                }
                let p = b.at + d * long;
                if !g.firm(p, wade) {
                    score -= if bad { 0.4 * g.deep(p).max(0.0) } else { weight * 1.4 };
                }
                let rise = (g.height(p) - home) / long;
                score -= weight * 0.7 * ((rise.abs() - 0.55) * 2.5).clamp(0.0, 1.0);
                for (c, r) in g.near(p) {
                    let gap = c.distance(p) - r - girth;
                    if gap < 0.35 {
                        score -= weight * (1.0 - gap.max(0.0) / 0.35);
                    }
                }
                for (c, r) in &near {
                    let gap = c.distance(p) - r;
                    if gap < 0.0 && c.distance(b.at) > c.distance(p) {
                        score -= 0.45 * weight * (-gap / r).min(1.0);
                    }
                }
                for c in PLACES {
                    let gap = c.distance(p) - DESK;
                    if gap < 0.0 {
                        score -= 0.5 * weight;
                    }
                }
            }
            *out = score;
        }
        let k = (0..WAYS).max_by(|a, b| all[*a].total_cmp(&all[*b])).unwrap_or(0);
        // между соседними сторонами выбирает плавно: иначе вилял бы с одной на другую
        let (l, m, r) = (all[(k + WAYS - 1) % WAYS], all[k], all[(k + 1) % WAYS]);
        let bow = l - 2.0 * m + r;
        let lean = if bow < -1e-4 { (0.5 * (l - r) / bow).clamp(-0.5, 0.5) } else { 0.0 };
        b.way = wrap(aim + (k as f32 + lean) * TAU / WAYS as f32);
        self.beasts[i] = b;
    }

    /// Шаг ходьбы: поворот и скорость меняются плавно, тяжёлые медленнее.
    pub(crate) fn walk(&mut self, i: usize, dt: f32) {
        {
            let b = &mut self.beasts[i];
            b.steer_in -= dt;
            b.detour.1 -= dt;
        }
        let far = self.beasts[i].at.distance(self.beasts[i].want.to);
        let moving = self.beasts[i].want.pace > 0.0 && far > self.beasts[i].want.near;
        if moving && self.beasts[i].steer_in <= 0.0 {
            self.beasts[i].steer_in = if self.beasts[i].speed > 2.0 { 0.10 } else { 0.22 };
            self.pick_way(i);
        }
        let mut b = self.beasts[i];
        let heavy = (60.0 / b.kilos().max(4.0)).powf(0.18);
        let run = b.pace(2);
        let (mut top, mut to) = (0.0, b.yaw);
        if moving {
            to = b.way;
            let left = far - b.want.near;
            top = b.want.pace * ((left + 0.15) / (0.35 + b.want.pace * 0.45)).clamp(0.22, 1.0);
        } else if let Some(p) = b.want.face {
            to = yaw_to(p - b.at);
        }
        let off = wrap(to - b.yaw);
        top *= (1.15 - off.abs() * 0.55).clamp(0.12, 1.0);
        let most = if moving { (4.6 - 2.2 * (b.speed / run).min(1.0)) * heavy } else { 2.6 * heavy };
        // стоя мелочь не доворачивает: иначе топчется
        let off = if !moving && off.abs() < 0.18 && b.spin.abs() < 0.05 { 0.0 } else { off };
        b.spin += ((off * 5.0).clamp(-most, most) - b.spin) * (1.0 - (-9.0 * dt).exp());
        b.yaw = wrap(b.yaw + b.spin * dt);
        let rate = if top > b.speed { 6.0 * heavy } else { 9.0 };
        b.speed += (top - b.speed).clamp(-rate * dt, rate * dt);
        if !moving && b.speed < 0.05 {
            b.speed = 0.0;
        }
        b.push *= (-4.0 * dt).exp();
        let to = b.at + (b.dir() * b.speed + b.push) * dt;
        let was = b.at;
        b.at = self.settle_at(&b, to);
        let went = b.at.distance(was) / dt.max(1e-4);
        if b.speed > went + 0.3 {
            // упёрся: скорость теряется
            b.speed = went + 0.3;
        }
        // хочет идти, а топчется на месте: обходит стороной, а если и это не помогло, бросает затею
        if moving {
            b.stuck += dt;
            if b.stuck > 1.6 {
                if b.at.distance(b.mark) < 0.35 + 0.25 * b.want.pace.min(1.5) {
                    if b.detour.1 > -3.0 && b.detour.0 != 0.0 {
                        b.task = Task::Free;
                        b.task_t = 0.0;
                        b.think_in = 0.0;
                        b.want.to = b.at;
                    }
                    let side = if self.rng.odds(0.5) { 1.0 } else { -1.0 };
                    b.detour = (wrap(yaw_to(b.want.to - b.at) + side * self.rng.range(1.0, 2.4)), 1.1);
                }
                b.mark = b.at;
                b.stuck = 0.0;
            }
        } else {
            b.stuck = 0.0;
            b.mark = b.at;
        }
        // что видно: занятие, а пока до него идёт, шаг
        b.act = match b.want.act {
            Act::Graze | Act::Drink | Act::Sleep | Act::Rest | Act::Feast | Act::Stand | Act::Alert | Act::Threat if moving || b.speed > 0.25 => Act::Walk,
            Act::Follow | Act::Curious if !moving && b.speed < 0.2 => Act::Stand,
            Act::Walk if !moving && b.speed < 0.2 => Act::Stand,
            a => a,
        };
        b.eye = b.want.eye;
        self.beasts[i] = b;
    }

    /// Куда на самом деле встанет: вон из камня, не в глубину и не за край.
    pub(crate) fn settle_at(&self, b: &Beast, to: Vec2) -> Vec2 {
        let (g, girth) = (self.g, b.girth());
        let out = |mut p: Vec2| {
            for _ in 0..3 {
                let mut free = true;
                for (c, r) in g.near(p) {
                    let d = p - c;
                    if d.length() < r + girth {
                        p = c + d.normalize_or(Vec2::X) * (r + girth + 0.002);
                        free = false;
                    }
                }
                if free {
                    break;
                }
            }
            p
        };
        let wade = b.wade() + 0.04;
        let worse = |p: Vec2| {
            let (was, now) = (g.deep(b.at), g.deep(p));
            now > wade && now > was || world::land::edge(p) < 1.0 && world::land::edge(p) < world::land::edge(b.at)
        };
        let step = to - b.at;
        for s in [step, Vec2::new(step.x, 0.0), Vec2::new(0.0, step.y)] {
            let p = out(b.at + s);
            if !worse(p) {
                return p;
            }
        }
        out(b.at)
    }

    /// Звери не стоят друг в друге: расходятся по весу. Игрок тоже твёрдый.
    pub(crate) fn apart(&mut self) {
        let n = self.beasts.len();
        for i in 0..n {
            for j in i + 1..n {
                let (a, b) = (&self.beasts[i], &self.beasts[j]);
                let d = a.at - b.at;
                if d.x.abs() > 3.0 || d.y.abs() > 3.0 {
                    continue;
                }
                let room = (a.reach() + b.reach()) * 0.62;
                let far = d.length();
                if far >= room || a.down > 0.0 && b.down > 0.0 || a.rider.is_some_and(|r| r.1) && b.rider.is_some_and(|r| r.1) {
                    continue;
                }
                let way = if far > 0.01 { d / far } else { Vec2::from_angle(i as f32) };
                let deep = (room - far) * 0.35;
                let share = b.kilos() / (a.kilos() + b.kilos());
                let (pa, pb) = (a.at + way * deep * share, b.at - way * deep * (1.0 - share));
                // того, на ком едут, двигает только седок
                if a.rider.is_none() {
                    self.beasts[i].at = self.settle_at(&self.beasts[i], pa);
                }
                if self.beasts[j].rider.is_none() {
                    self.beasts[j].at = self.settle_at(&self.beasts[j], pb);
                }
            }
            for s in 0..self.folk.len() {
                let p = &self.folk[s];
                let b = &self.beasts[i];
                if !p.here() || p.f.flying || p.mount == Some(b.id) {
                    continue;
                }
                let d = b.at - p.at;
                let room = p.f.wide + b.girth() + 0.05;
                let far = d.length();
                if far < room {
                    let share = p.f.kilos / (p.f.kilos + b.kilos()).max(1.0);
                    let to = b.at + d.normalize_or(Vec2::X) * (room - far) * 0.4 * share;
                    self.beasts[i].at = self.settle_at(&self.beasts[i], to);
                }
            }
        }
    }
}

use crate::Act;
