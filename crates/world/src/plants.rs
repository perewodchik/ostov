//! Растения: пучки травы, папоротник, древовидный папоротник. Каждое это одна сетка,
//! которую движок рисует тысячами копий.
use crate::hash;
use glam::{Quat, Vec3};
use std::f32::consts::TAU;

#[derive(Default)]
pub struct Leafy {
    pub pos: Vec<Vec3>,
    pub normal: Vec<Vec3>,
    /// x: 0 корень, 1 кончик; y: вид ткани: 0 зелень, 0,5 кора, 1 цветок.
    pub uv: Vec<[f32; 2]>,
    pub index: Vec<u32>,
}

impl Leafy {
    /// Лист-лента: выходит под наклоном и клонится под своим весом.
    fn blade(&mut self, root: Vec3, dir: Vec3, side: Vec3, len: f32, wide: f32, droop: f32, steps: usize, kind: f32) {
        let base = self.pos.len() as u32;
        let (mut p, mut d) = (root, dir.normalize());
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let w = wide * (1.0 - t).powf(0.75) * (0.55 + 0.9 * (t * 2.6).min(1.0)) * 0.5;
            let n = side.cross(d).normalize_or(Vec3::Y);
            let n = if n.y < 0.0 { -n } else { n };
            if i < steps {
                for s in [-1.0f32, 1.0] {
                    self.pos.push(p + side * w * s);
                    self.normal.push((n + side * s * 0.35).normalize());
                    self.uv.push([t, kind]);
                }
            } else {
                self.pos.push(p);
                self.normal.push(n);
                self.uv.push([1.0, kind]);
            }
            p += d * len / steps as f32;
            d = (d + Vec3::NEG_Y * droop / steps as f32).normalize();
        }
        for i in 0..steps as u32 {
            let q = base + i * 2;
            if i + 1 < steps as u32 {
                self.index.extend([q, q + 2, q + 1, q + 1, q + 2, q + 3]);
            } else {
                self.index.extend([q, q + 2, q + 1]);
            }
        }
    }

    /// Вайя: стержень и два ряда листочков.
    fn frond(&mut self, root: Vec3, dir: Vec3, len: f32, droop: f32, seed: i32, pairs: usize) {
        let side = dir.cross(Vec3::Y).normalize_or(Vec3::X);
        let (mut p, mut d) = (root, dir.normalize());
        for i in 0..pairs {
            let t = (i as f32 + 0.5) / pairs as f32;
            p += d * len / pairs as f32;
            d = (d + Vec3::NEG_Y * droop / pairs as f32).normalize();
            if t < 0.10 {
                continue;
            }
            let l = len * 0.30 * (t * std::f32::consts::PI * 0.93 + 0.12).sin().max(0.08);
            let up = side.cross(d).normalize_or(Vec3::Y);
            for s in [-1.0f32, 1.0] {
                let j = hash(seed, i as i32, s as i32, 3) - 0.5;
                let out = (side * s + d * (0.42 + 0.35 * t) + up * (0.22 + 0.3 * j)).normalize();
                let width = len / pairs as f32 * 1.05;
                let flat = (d - out * d.dot(out)).normalize();
                self.blade(p, out, flat, l * (0.92 + 0.3 * j), width, 0.55, 2, 0.0);
                // тон темнее к основанию вайи
                let from = self.uv.len() - 5;
                for u in &mut self.uv[from..] {
                    u[0] = 0.25 + 0.6 * t * (0.6 + 0.4 * u[0]) + 0.15 * u[0];
                }
            }
        }
    }
}

pub fn meadow() -> Leafy {
    let mut l = Leafy::default();
    for i in 0..9 {
        let r = |k: i32| hash(i, k, 1, 41);
        let a = r(1) * TAU;
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let root = out * 0.055 * r(2);
        let dir = Vec3::Y + out * (0.15 + 0.55 * r(3));
        let side = Quat::from_rotation_y(r(4) * TAU) * Vec3::X;
        let side = (side - dir * side.dot(dir) / dir.length_squared()).normalize();
        l.blade(root, dir, side, 0.13 + 0.17 * r(5), 0.0075 + 0.004 * r(6), 0.9 + 0.9 * r(7), 3, 0.0);
    }
    l
}

pub fn sedge() -> Leafy {
    let mut l = Leafy::default();
    for i in 0..15 {
        let r = |k: i32| hash(i, k, 2, 43);
        let a = r(1) * TAU;
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let dir = Vec3::Y + out * (0.08 + 0.35 * r(3));
        let side = out.cross(Vec3::Y).normalize();
        l.blade(out * 0.07 * r(2) - Vec3::Y * 0.05, dir, side, 0.45 + 0.55 * r(5), 0.012, 0.55 + 0.8 * r(7), 5, 0.0);
    }
    l
}

pub fn flower() -> Leafy {
    let mut l = Leafy::default();
    for i in 0..4 {
        let r = |k: i32| hash(i, k, 3, 47);
        let a = r(1) * TAU;
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let dir = (Vec3::Y + out * 0.28 * r(2)).normalize();
        let len = 0.24 + 0.20 * r(3);
        let side = out.cross(Vec3::Y).normalize();
        l.blade(out * 0.03, dir, side, len * 1.05, 0.005, 0.1, 3, 0.0);
        let top = out * 0.03 + dir * len;
        for k in 0..16 {
            let q = |m: i32| hash(i * 31 + k, m, 5, 53);
            let b = k as f32 * 2.4;
            let o = Vec3::new(b.cos(), 0.25 + 0.9 * q(1), b.sin()).normalize();
            let at = top - dir * 0.07 * (k as f32 / 16.0);
            l.blade(at, o, o.cross(Vec3::Y).normalize(), 0.020 + 0.012 * q(2), 0.011, 0.4, 2, 1.0);
        }
    }
    l
}

pub fn fern() -> Leafy {
    let mut l = Leafy::default();
    for i in 0..13 {
        let r = |k: i32| hash(i, k, 4, 59);
        let a = (i as f32 + 0.6 * r(1)) / 13.0 * TAU;
        let dir = Vec3::new(a.cos(), 0.85 + 0.9 * r(2), a.sin());
        l.frond(Vec3::ZERO, dir, 0.62 + 0.30 * r(3), 1.9 + 0.5 * r(4), i, 17);
    }
    l
}

pub fn tree() -> Leafy {
    let mut l = Leafy::default();
    let h = 4.2;
    let (rows, sides) = (14, 9);
    let mid = |t: f32| Vec3::new(0.35 * t * t, h * t, 0.18 * (t * 3.0).sin());
    for j in 0..=rows {
        let t = j as f32 / rows as f32;
        let r = 0.17 - 0.07 * t + 0.10 * (-(t * 9.0)).exp() + 0.045 * smooth_top(t);
        for i in 0..=sides {
            let a = i as f32 / sides as f32 * TAU;
            let o = Vec3::new(a.cos(), 0.0, a.sin());
            l.pos.push(mid(t) + o * r * (0.90 + 0.2 * hash(i as i32 % sides as i32, j as i32, 1, 61)));
            l.normal.push(o);
            l.uv.push([t, 0.5]);
        }
    }
    let w = sides as u32 + 1;
    for j in 0..rows as u32 {
        for i in 0..sides as u32 {
            let q = i + j * w;
            l.index.extend([q, q + 1, q + w, q + 1, q + w + 1, q + w]);
        }
    }
    for i in 0..30 {
        let r = |k: i32| hash(i, k, 6, 67);
        let a = i as f32 * 2.4 + r(1) * 0.4;
        let old = i as f32 / 30.0;
        let dir = Vec3::new(a.cos(), 1.35 - 1.75 * old, a.sin());
        l.frond(mid(1.0) - Vec3::Y * 0.12 * old, dir, 1.7 + 0.5 * r(3), 1.75, i + 50, 21);
    }
    l
}

fn smooth_top(t: f32) -> f32 {
    ((t - 0.85) / 0.15).clamp(0.0, 1.0)
}
