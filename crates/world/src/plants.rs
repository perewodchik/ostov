//! Растения: пучки травы, папоротник, древовидный папоротник. Каждое это одна сетка,
//! которую движок рисует тысячами копий.
use crate::hash;
use glam::{Quat, Vec3};
use std::f32::consts::TAU;

/// Засохший стебель среди зелёных.
const DRY: f32 = 0.05;

#[derive(Default)]
pub struct Leafy {
    pub pos: Vec<Vec3>,
    pub normal: Vec<Vec3>,
    /// x: 0 корень, 1 кончик; y: вид ткани: 0 зелень, 0,05 засохший стебель, 0,5 кора, 1 цветок.
    /// К виду листа прибавлено от 0 до 0,04: место поперёк него, по нему рисуется жилка.
    pub uv: Vec<[f32; 2]>,
    pub index: Vec<u32>,
    /// Для дали и теней: листьев меньше, но они шире, так что пятно остаётся тем же.
    pub rough: bool,
}

impl Leafy {
    /// Лист-лента: выходит под наклоном и клонится под своим весом.
    fn blade(&mut self, root: Vec3, dir: Vec3, side: Vec3, len: f32, wide: f32, droop: f32, steps: usize, kind: f32) {
        let steps = if self.rough { steps.div_ceil(3) } else { steps };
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
                    self.uv.push([t, kind + 0.02 + 0.02 * s]);
                }
            } else {
                self.pos.push(p);
                self.normal.push(n);
                self.uv.push([1.0, kind + 0.02]);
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
        let pairs = if self.rough { (pairs * 2).div_ceil(3) } else { pairs };
        if self.rough {
            // вдали листочки сливаются, но стержень держит их вместе: без него видны отдельные треугольники
            let from = self.uv.len();
            self.blade(root, dir, side, len * 0.95, len * 0.055, droop, 7, 0.0);
            self.uv[from..].iter_mut().for_each(|u| u[0] = 0.35 + 0.35 * u[0]);
        }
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
                let width = len / pairs as f32 * if self.rough { 1.75 } else { 1.05 };
                let flat = (d - out * d.dot(out)).normalize();
                let from = self.uv.len();
                self.blade(p, out, flat, l * (0.92 + 0.3 * j), width, 0.55, 2, 0.0);
                // тон темнее к основанию вайи
                for u in &mut self.uv[from..] {
                    u[0] = 0.25 + 0.6 * t * (0.6 + 0.4 * u[0]) + 0.15 * u[0];
                }
            }
        }
    }
}

pub fn meadow(rough: bool) -> Leafy {
    let mut l = Leafy { rough, ..Default::default() };
    for i in 0..if rough { 5 } else { 9 } {
        let r = |k: i32| hash(i, k, 1, 41);
        let a = r(1) * TAU;
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let root = out * 0.055 * r(2);
        let dir = Vec3::Y + out * (0.15 + 0.55 * r(3));
        let side = Quat::from_rotation_y(r(4) * TAU) * Vec3::X;
        let side = (side - dir * side.dot(dir) / dir.length_squared()).normalize();
        l.blade(root, dir, side, 0.12 + 0.24 * r(5) * r(8).sqrt(), (0.0065 + 0.0050 * r(6)) * if rough { 1.8 } else { 1.0 }, 0.7 + 1.5 * r(7), 3, if i % 5 == 4 { DRY } else { 0.0 });
    }
    l
}

pub fn sedge(rough: bool) -> Leafy {
    let mut l = Leafy { rough, ..Default::default() };
    for i in 0..if rough { 8 } else { 15 } {
        let r = |k: i32| hash(i, k, 2, 43);
        let a = r(1) * TAU;
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let dir = Vec3::Y + out * (0.08 + 0.35 * r(3));
        let side = out.cross(Vec3::Y).normalize();
        l.blade(out * 0.07 * r(2) - Vec3::Y * 0.05, dir, side, 0.35 + 0.65 * r(5), (0.007 + 0.006 * r(6)) * if rough { 1.9 } else { 1.0 }, 0.35 + 1.3 * r(7) * r(7), 5, if i % 5 == 4 { DRY } else { 0.0 });
    }
    l
}

/// Высокая трава луга: жёсткие стебли по грудь зверю, наверху метёлка.
pub fn tall(rough: bool) -> Leafy {
    let mut l = Leafy { rough, ..Default::default() };
    for i in 0..if rough { 6 } else { 11 } {
        let r = |k: i32| hash(i, k, 6, 45);
        let a = r(1) * TAU;
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let dir = Vec3::Y + out * (0.06 + 0.26 * r(3));
        let side = out.cross(Vec3::Y).normalize();
        let len = 0.55 + 0.55 * r(5);
        let wide = (0.0065 + 0.004 * r(6)) * if rough { 2.3 } else { 1.0 };
        let kind = if i % 3 == 1 { DRY } else { 0.0 };
        l.blade(out * 0.09 * r(2) - Vec3::Y * 0.04, dir, side, len, wide, 0.25 + 0.7 * r(7) * r(7), 5, kind);
        if i % 3 != 1 {
            continue;
        }
        // метёлка: короткие ости в разные стороны, клонятся вбок
        let d = dir.normalize();
        let top = d * len * 0.93 + out * 0.03;
        for k in 0..if rough { 3 } else { 9 } {
            let q = |m: i32| hash(i * 17 + k, m, 6, 46);
            let b = k as f32 * 2.4;
            let o = (d * 0.9 + Vec3::new(b.cos(), 0.0, b.sin()) * (0.35 + 0.4 * q(1)) + out * 0.4).normalize();
            l.blade(top - d * 0.02 * k as f32, o, o.cross(Vec3::Y).normalize_or(Vec3::X), 0.07 + 0.05 * q(2), if rough { 0.024 } else { 0.009 }, 0.9, 2, DRY);
        }
    }
    l
}

pub fn flower(rough: bool) -> Leafy {
    let mut l = Leafy { rough, ..Default::default() };
    for i in 0..4 {
        let r = |k: i32| hash(i, k, 3, 47);
        let a = r(1) * TAU;
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let dir = (Vec3::Y + out * 0.28 * r(2)).normalize();
        let len = 0.24 + 0.20 * r(3);
        let side = out.cross(Vec3::Y).normalize();
        l.blade(out * 0.03, dir, side, len * 1.05, 0.005, 0.1, 3, 0.0);
        let top = out * 0.03 + dir * len;
        for k in 0..if rough { 6 } else { 16 } {
            let q = |m: i32| hash(i * 31 + k, m, 5, 53);
            let b = k as f32 * 2.4;
            let o = Vec3::new(b.cos(), 0.25 + 0.9 * q(1), b.sin()).normalize();
            let at = top - dir * 0.07 * (k as f32 / if rough { 6.0 } else { 16.0 });
            l.blade(at, o, o.cross(Vec3::Y).normalize(), 0.020 + 0.012 * q(2), if rough { 0.024 } else { 0.011 }, 0.4, 2, 1.0);
        }
    }
    l
}

pub fn fern(rough: bool) -> Leafy {
    let mut l = Leafy { rough, ..Default::default() };
    for i in 0..13 {
        let r = |k: i32| hash(i, k, 4, 59);
        let a = (i as f32 + 0.6 * r(1)) / 13.0 * TAU;
        let dir = Vec3::new(a.cos(), 0.85 + 0.9 * r(2), a.sin());
        l.frond(Vec3::ZERO, dir, 0.62 + 0.30 * r(3), 1.9 + 0.5 * r(4), i, 17);
    }
    l
}

/// Как растёт ствол: высота, радиусы, изгиб.
pub(crate) struct Trunk {
    high: f32,
    foot: f32,
    neck: f32,
    lean: f32,
    rows: usize,
}

pub(crate) const PALM: Trunk = Trunk { high: 6.2, foot: 0.15, neck: 0.085, lean: 1.5, rows: 44 };
pub(crate) const FERN: Trunk = Trunk { high: 2.7, foot: 0.15, neck: 0.12, lean: 0.25, rows: 22 };

impl Trunk {
    /// Середина ствола на доле высоты `k`.
    pub(crate) fn mid(&self, k: f32) -> Vec3 {
        Vec3::new(self.lean * k * k * (1.6 - 0.6 * k), self.high * k, 0.10 * self.high * 0.4 * (k * 3.0).sin() * 0.3)
    }

    /// Толщина там же, вместе с расходящимися корнями.
    pub(crate) fn thick(&self, k: f32) -> f32 {
        self.foot + (self.neck - self.foot) * k.powf(0.7) + 0.75 * self.foot * (-(k * self.high * 3.2)).exp()
    }

    pub(crate) fn high(&self) -> f32 {
        self.high
    }
}

impl Leafy {
    /// Ствол в кольцах от опавших листьев. Отдаёт верхушку.
    fn trunk(&mut self, t: &Trunk, seed: i32) -> Vec3 {
        let sides = if self.rough { 5 } else { 10 };
        let rows = if self.rough { t.rows / 5 } else { t.rows };
        let mid = |k: f32| t.mid(k);
        let base = self.pos.len() as u32;
        for j in 0..=rows {
            let k = j as f32 / rows as f32;
            // низ расходится корнями, под кроной ствол снова толще
            let flare = 0.75 * t.foot * (-(k * t.high * 3.2)).exp();
            let ring = 1.0 + 0.045 * if j % 2 == 0 { 1.0 } else { -1.0 };
            let r = (t.foot + (t.neck - t.foot) * k.powf(0.7)) * ring + flare + 0.35 * t.neck * smooth_top(k);
            for i in 0..=sides {
                let a = i as f32 / sides as f32 * TAU;
                let o = Vec3::new(a.cos(), 0.0, a.sin());
                let lump = 0.94 + 0.12 * hash(i as i32 % sides as i32, j as i32, seed, 61) + 0.5 * flare / t.foot * (a * 5.0).sin().max(0.0);
                self.pos.push(mid(k) - Vec3::Y * 0.12 * (1.0 - k) + o * r * lump);
                self.normal.push(o);
                self.uv.push([k, 0.5]);
            }
        }
        let w = sides as u32 + 1;
        for j in 0..rows as u32 {
            for i in 0..sides as u32 {
                let q = base + i + j * w;
                self.index.extend([q, q + 1, q + w, q + 1, q + w + 1, q + w]);
            }
        }
        mid(1.0)
    }

    /// Пальмовый лист: жёсткий черешок и длинные узкие листочки, сложенные лодочкой и свисающие.
    /// `age`: 0 молодой и торчит вверх, 1 сухой и висит.
    fn palm_leaf(&mut self, root: Vec3, dir: Vec3, len: f32, age: f32, seed: i32) {
        let kind = if age > 0.86 { 0.18 } else { 0.0 };
        let side = dir.cross(Vec3::Y).normalize_or(Vec3::X);
        // лист чуть скручен, поэтому крона не выглядит зонтиком
        let side = Quat::from_axis_angle(dir.normalize(), (hash(seed, 1, 1, 71) - 0.5) * 0.9) * side;
        let droop = 1.25 + 0.9 * age + 0.5 * hash(seed, 2, 1, 71);
        let from = self.uv.len();
        self.blade(root, dir, side, len, 0.05, droop, 7, kind);
        for u in &mut self.uv[from..] {
            u[0] = 0.55 + 0.35 * u[0];
        }
        let pairs = if self.rough { 17 } else { 30 };
        let wide = if self.rough { 0.13 } else { 0.052 };
        let (mut p, mut d) = (root, dir.normalize());
        for i in 0..pairs {
            let t = (i as f32 + 0.5) / pairs as f32;
            p += d * len / pairs as f32;
            d = (d + Vec3::NEG_Y * droop / pairs as f32).normalize();
            if t < 0.16 {
                continue;
            }
            let l = len * 0.27 * ((t - 0.10) * 3.3).min(1.0).powf(0.6) * (1.0 - 0.72 * ((t - 0.45) / 0.55).max(0.0).powi(2));
            let up = side.cross(d).normalize_or(Vec3::Y);
            let up = if up.y < 0.0 { -up } else { up };
            for s in [-1.0f32, 1.0] {
                let j = hash(seed, i, s as i32, 73) - 0.5;
                // ветер обтрепал часть листочков
                if hash(seed, i, s as i32, 79) < 0.05 + 0.25 * age {
                    continue;
                }
                let out = (side * s * (1.0 - 0.45 * t) + d * (0.45 + 0.7 * t) + up * (0.42 - 0.55 * age + 0.35 * j)).normalize();
                let flat = (d - out * d.dot(out)).normalize_or(up);
                let flat = Quat::from_axis_angle(out, s * (0.55 + 0.5 * j)) * flat;
                let from = self.uv.len();
                self.blade(p, out, flat, l * (0.88 + 0.35 * j), wide, 0.75 + 0.9 * age + 0.6 * j, 3, kind);
                for u in &mut self.uv[from..] {
                    // старые листья темнее, у молодых кончики светлые
                    u[0] = (0.30 + 0.34 * (1.0 - age)) * (0.75 + 0.35 * t) + 0.28 * u[0] + 0.10 * j;
                }
            }
        }
    }

    fn ball(&mut self, c: Vec3, r: f32) {
        let base = self.pos.len() as u32;
        for j in 0..=4 {
            for i in 0..=6 {
                let (a, b) = (i as f32 / 6.0 * TAU, j as f32 / 4.0 * std::f32::consts::PI);
                let n = Vec3::new(a.cos() * b.sin(), b.cos(), a.sin() * b.sin());
                self.pos.push(c + n * r * Vec3::new(1.0, 1.2, 1.0));
                self.normal.push(n);
                self.uv.push([0.9, 0.5]);
            }
        }
        for j in 0..4 {
            for i in 0..6 {
                let q = base + i + j * 7;
                self.index.extend([q, q + 1, q + 7, q + 1, q + 8, q + 7]);
            }
        }
    }
}

/// Древовидный папоротник: невысокий, с юбкой сухих листьев под кроной.
pub fn tree_fern(rough: bool) -> Leafy {
    let mut l = Leafy { rough, ..Default::default() };
    let top = l.trunk(&FERN, 1);
    for i in 0..26 {
        let r = |k: i32| hash(i, k, 6, 67);
        let a = i as f32 * 2.4 + r(1) * 0.7;
        let old = i as f32 / 26.0;
        let dir = Vec3::new(a.cos(), 1.35 - 1.75 * old + 0.3 * (r(2) - 0.5), a.sin());
        l.frond(top - Vec3::Y * 0.12 * old, dir, (1.5 + 0.7 * r(3)) * (1.0 - 0.25 * old), 1.55 + 0.6 * r(4), i + 50, 21);
    }
    for i in 0..9 {
        let a = i as f32 * 2.4 + 0.8 * hash(i, 1, 8, 67);
        let at = l.uv.len();
        l.frond(top - Vec3::Y * 0.22, Vec3::new(a.cos(), -0.75, a.sin()), 1.0 + 0.5 * hash(i, 2, 8, 67), 2.2, i + 90, 13);
        l.uv[at..].iter_mut().for_each(|u| u[1] = 0.18);
    }
    l
}

/// Кокосовая пальма: высокая, гнутая, с редкой растрёпанной кроной.
pub fn tree(rough: bool) -> Leafy {
    let mut l = Leafy { rough, ..Default::default() };
    let top = l.trunk(&PALM, 2);
    for i in 0..23 {
        let r = |k: i32| hash(i, k, 7, 83);
        let age = i as f32 / 22.0;
        let a = i as f32 * 2.4 + r(1) * 0.8;
        let dir = Vec3::new(a.cos(), 1.7 - 2.6 * age + 0.5 * (r(2) - 0.5), a.sin()).normalize();
        l.palm_leaf(top + Vec3::Y * 0.10 * (1.0 - age), dir, (2.1 + 0.7 * r(3)) * (1.0 - 0.2 * age), age, i + 300);
    }
    for i in 0..if rough { 0 } else { 6 } {
        let a = i as f32 * 1.1 + hash(i, 1, 9, 83);
        l.ball(top + Vec3::new(a.cos() * 0.17, -0.16 - 0.10 * hash(i, 2, 9, 83), a.sin() * 0.17), 0.085 + 0.025 * hash(i, 3, 9, 83));
    }
    l
}

/// Пальма или древовидный папоротник совсем вдали: ствол и листья цельными полосами, согнутыми пополам.
pub fn far_palm(fern: bool) -> Leafy {
    let mut l = Leafy::default();
    let t = if fern { &FERN } else { &PALM };
    for k in 0..3 {
        // ствол из трёх полос, видных с любой стороны
        let a = k as f32 * TAU / 3.0;
        let o = Vec3::new(a.cos(), 0.0, a.sin());
        let base = l.pos.len() as u32;
        for j in 0..=2 {
            let h = j as f32 / 2.0;
            for s in [-1.0f32, 1.0] {
                l.pos.push(t.mid(h) + o * s * t.thick(h) * 1.1);
                l.normal.push(o.cross(Vec3::Y) * s);
                l.uv.push([h, 0.5]);
            }
        }
        for j in 0..2 {
            let q = base + j * 2;
            l.index.extend([q, q + 2, q + 1, q + 1, q + 2, q + 3]);
        }
    }
    let top = t.mid(1.0);
    for i in 0..if fern { 20 } else { 18 } {
        let r = |k: i32| hash(i, k, 7, 85);
        let age = i as f32 / 19.0;
        let a = i as f32 * 2.4 + r(1) * 0.8;
        let mut d = Vec3::new(a.cos(), if fern { 1.2 - 1.6 * age } else { 1.6 - 2.4 * age }, a.sin()).normalize();
        let side = d.cross(Vec3::Y).normalize_or(Vec3::X);
        let (long, wide) = if fern { (1.75, 0.34) } else { (2.3, 0.36) };
        let mut p = top;
        let base = l.pos.len() as u32;
        for j in 0..=3 {
            let v = j as f32 / 3.0;
            let w = wide * [0.35, 1.0, 0.85, 0.05][j];
            for s in [-1.0f32, 0.0, 1.0] {
                l.pos.push(p + side * s * w - Vec3::Y * s.abs() * w * 0.75);
                l.normal.push((Vec3::Y + side * s * 0.6).normalize());
                l.uv.push([(0.42 - 0.22 * age) + 0.35 * v * s.abs(), 0.02]);
            }
            p += d * long / 3.0;
            d = (d - Vec3::Y * 0.55).normalize();
        }
        for j in 0..3 {
            let q = base + j * 3;
            for m in [q, q + 1] {
                l.index.extend([m, m + 3, m + 1, m + 1, m + 3, m + 4]);
            }
        }
    }
    l
}

fn smooth_top(t: f32) -> f32 {
    ((t - 0.93) / 0.07).clamp(0.0, 1.0)
}
