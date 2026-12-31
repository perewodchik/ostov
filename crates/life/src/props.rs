//! Сетки того, что лежит на берегу из-за зверей: кусты с ягодами, плоды, ракушки, туши, кости и гнёзда.
//! Каждая вещь есть в двух видах, подробном и простом для дали, и по одному зерну всегда выходит одинаковой.
mod bones;
mod clay;
mod green;
mod nest;

pub use bones::{carcass, flesh, morsel, portions, relic};
pub use green::{CLUSTERS, berries, bush, fruit, shell, sprig};
pub use nest::{Bed, bald, home, nest};

use glam::{Quat, Vec3};
use std::f32::consts::{PI, TAU};
use world::{fbm, hash};

/// Из чего сделано: по этому числу шейдер `thing` выбирает, как это выглядит вблизи.
pub mod stuff {
    pub const BONE: f32 = 0.0;
    pub const TOOTH: f32 = 1.0;
    pub const MEAT: f32 = 2.0;
    pub const HIDE: f32 = 3.0;
    /// Прутик или сухой стебель.
    pub const STRAW: f32 = 4.0;
    pub const EGG: f32 = 5.0;
    /// Плод: в прозрачности краски лежит, насколько тут видна мякоть.
    pub const FRUIT: f32 = 6.0;
    pub const SHELL: f32 = 7.0;
    pub const WEED: f32 = 8.0;
    pub const FLUFF: f32 = 9.0;
    pub const FEATHER: f32 = 10.0;
    pub const SCUTE: f32 = 11.0;
    pub const LEAF: f32 = 12.0;
}

/// Сетка вещи.
#[derive(Default, Clone)]
pub struct Shape {
    pub pos: Vec<Vec3>,
    pub normal: Vec<Vec3>,
    /// Вдоль и поперёк.
    pub uv: Vec<[f32; 2]>,
    /// Из чего, см. [`stuff`], и случайное число куска.
    pub what: Vec<[f32; 2]>,
    /// Краска, уже линейная, и насколько место открыто небу.
    pub color: Vec<[f32; 4]>,
    pub index: Vec<u32>,
}

/// Краска как в редакторе картинок, 0..255, а на выходе линейная, как ждёт шейдер.
pub(crate) fn rgb(r: f32, g: f32, b: f32) -> Vec3 {
    Vec3::new(r, g, b).map(|c| (c / 255.0).powf(2.2))
}

/// Ряд случайных чисел по зерну.
pub(crate) struct Dice(u32, i32);

impl Dice {
    pub fn new(seed: u32) -> Dice {
        Dice(seed, 0)
    }
    pub fn f(&mut self) -> f32 {
        self.1 += 1;
        hash(self.1, 7, 3, self.0)
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
    /// От -1 до 1.
    pub fn both(&mut self) -> f32 {
        self.f() * 2.0 - 1.0
    }
    pub fn dir(&mut self) -> Vec3 {
        let (a, y) = (self.f() * TAU, self.both());
        let r = (1.0 - y * y).sqrt();
        Vec3::new(a.cos() * r, y, a.sin() * r)
    }
}

pub(crate) fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(crate) fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

impl Shape {
    pub(crate) fn dot(&mut self, p: Vec3, n: Vec3, uv: [f32; 2], what: [f32; 2], c: Vec3, open: f32) -> u32 {
        self.pos.push(p);
        self.normal.push(n.normalize_or(Vec3::Y));
        self.uv.push(uv);
        self.what.push(what);
        self.color.push([c.x, c.y, c.z, open]);
        self.pos.len() as u32 - 1
    }

    /// Треугольник сам поворачивается лицом туда, куда смотрят его нормали.
    pub(crate) fn tri(&mut self, a: u32, b: u32, c: u32) {
        let p = |i: u32| self.pos[i as usize];
        let n = |i: u32| self.normal[i as usize];
        let g = (p(b) - p(a)).cross(p(c) - p(a));
        if g.length_squared() < 1e-14 {
            return;
        }
        // Godot: лицевая сторона по часовой стрелке
        if g.dot(n(a) + n(b) + n(c)) > 0.0 { self.index.extend([a, c, b]) } else { self.index.extend([a, b, c]) }
    }

    /// Сшивает сетку точек `w` на `h`, начиная с `base`.
    pub(crate) fn weave(&mut self, base: u32, w: u32, h: u32) {
        for j in 0..h - 1 {
            for i in 0..w - 1 {
                let q = base + i + j * w;
                self.tri(q, q + 1, q + w);
                self.tri(q + 1, q + w + 1, q + w);
            }
        }
    }

    pub fn add(&mut self, o: &Shape) {
        let base = self.pos.len() as u32;
        self.pos.extend(&o.pos);
        self.normal.extend(&o.normal);
        self.uv.extend(&o.uv);
        self.what.extend(&o.what);
        self.color.extend(&o.color);
        self.index.extend(o.index.iter().map(|i| i + base));
    }

    pub(crate) fn turned(mut self, q: Quat, by: Vec3, size: f32) -> Shape {
        self.pos.iter_mut().for_each(|p| *p = q * (*p * size) + by);
        self.normal.iter_mut().for_each(|n| *n = q * *n);
        self
    }

    /// Двигает каждую точку, а нормали пересчитывает по треугольникам там, где форма изменилась заметно.
    pub(crate) fn bend(&mut self, f: impl Fn(Vec3) -> Vec3) {
        self.pos.iter_mut().for_each(|p| *p = f(*p));
    }

    /// Нормали заново: там, где поверхность вытянута или смята.
    pub(crate) fn smooth_from(&mut self, from: usize, first: usize) {
        let mut n = vec![Vec3::ZERO; self.pos.len() - from];
        for t in self.index[first..].chunks(3) {
            let p = |k: usize| self.pos[t[k] as usize];
            let g = (p(2) - p(0)).cross(p(1) - p(0));
            for k in t {
                n[*k as usize - from] += g;
            }
        }
        for (k, g) in n.into_iter().enumerate() {
            let was = self.normal[from + k];
            // на шве точки двойные: слегка тянем к прежней, чтобы он не был виден
            self.normal[from + k] = (g.normalize_or(was) + was * 0.25).normalize_or(was);
        }
    }

    /// Трубка вдоль пути: веточка, ребро, стебель. `end`: закрыть ли концы.
    pub(crate) fn tube(&mut self, path: &[Vec3], thick: impl Fn(f32) -> f32, sides: usize, stuff: f32, seed: f32, tone: impl Fn(f32, f32) -> Vec3, end: bool) {
        let base = self.pos.len() as u32;
        let last = path.len() - 1;
        let mut side = Vec3::ZERO;
        for (j, p) in path.iter().enumerate() {
            let t = j as f32 / last as f32;
            let d = (path[(j + 1).min(last)] - path[j.saturating_sub(1)]).normalize_or(Vec3::Y);
            side = if j == 0 { d.any_orthonormal_vector() } else { (side - d * side.dot(d)).normalize_or(d.any_orthonormal_vector()) };
            let up = d.cross(side);
            for i in 0..=sides {
                let a = i as f32 / sides as f32;
                let o = side * (a * TAU).cos() + up * (a * TAU).sin();
                self.dot(*p + o * thick(t), o, [t, a], [stuff, seed], tone(t, a), 1.0);
            }
        }
        let w = sides as u32 + 1;
        self.weave(base, w, path.len() as u32);
        if end {
            for (j, s) in [(0usize, -1.0f32), (last, 1.0)] {
                let d = (path[last.min(j + 1)] - path[j.saturating_sub(1).min(last - 1)]).normalize_or(Vec3::Y) * s;
                let t = j as f32 / last as f32;
                let tip = self.dot(path[j] + d * thick(t) * 0.45, d, [t, 0.5], [stuff, seed], tone(t, 0.5), 1.0);
                let ring = base + j as u32 * w;
                for i in 0..sides as u32 {
                    self.tri(ring + i, ring + i + 1, tip);
                }
            }
        }
    }

    /// Шар, вытянутый по трём осям.
    pub(crate) fn ball(&mut self, at: Vec3, turn: Quat, r: Vec3, sides: usize, rows: usize, stuff: f32, seed: f32, tone: impl Fn(Vec3) -> Vec3) {
        let base = self.pos.len() as u32;
        for j in 0..=rows {
            for i in 0..=sides {
                let (a, b) = (i as f32 / sides as f32, j as f32 / rows as f32);
                let d = Vec3::new((a * TAU).cos() * (b * PI).sin(), (b * PI).cos(), (a * TAU).sin() * (b * PI).sin());
                self.dot(at + turn * (d * r), turn * (d / r), [b, a], [stuff, seed], tone(d), 1.0);
            }
        }
        self.weave(base, sides as u32 + 1, rows as u32 + 1);
    }

    /// Лента: травинка, водоросль, прядь. Клонится на `droop` за свою длину.
    pub(crate) fn blade(&mut self, root: Vec3, dir: Vec3, side: Vec3, len: f32, wide: f32, droop: Vec3, steps: usize, stuff: f32, seed: f32, c: Vec3) {
        let base = self.pos.len() as u32;
        let (mut p, mut d) = (root, dir.normalize_or(Vec3::Y));
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let w = wide * 0.5 * (0.6 + 1.6 * t).min(1.0) * (1.0 - t.powi(3)).max(0.04);
            let n = side.cross(d).normalize_or(Vec3::Y);
            let n = if n.y < 0.0 { -n } else { n };
            for s in [-1.0f32, 1.0] {
                self.dot(p + side * w * s, n + side * s * 0.3, [t, 0.5 + 0.5 * s], [stuff, seed], c, 1.0);
            }
            p += d * len / steps as f32;
            d = (d + droop / steps as f32).normalize_or(d);
        }
        self.weave(base, 2, steps as u32 + 1);
    }
}

pub(crate) fn lump(p: Vec3, f: f32, seed: u32) -> f32 {
    fbm(p * f, seed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sound(name: &str, s: &Shape, wide: f32, high: f32, most: usize) {
        let n = s.pos.len();
        assert!(n > 0 && s.normal.len() == n && s.uv.len() == n && s.what.len() == n && s.color.len() == n, "{name}: ряды разной длины");
        assert!(s.pos.iter().chain(&s.normal).all(|v| v.is_finite()) && s.color.iter().flatten().chain(s.uv.iter().flatten()).all(|v| v.is_finite()), "{name}: не числа");
        assert!(s.index.len() % 3 == 0 && s.index.iter().all(|i| (*i as usize) < n), "{name}: треугольники мимо");
        let tris = s.index.len() / 3;
        assert!(tris > 0 && tris <= most, "{name}: треугольников {tris}, можно {most}");
        let (lo, hi) = s.pos.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
        assert!(lo.x.abs().max(hi.x).max(lo.z.abs()).max(hi.z) <= wide && hi.y <= high && lo.y > -high - 0.6, "{name}: размер от {lo} до {hi}");
        let faces = s.index.chunks(3).filter(|t| {
            let p = |k: usize| s.pos[t[k] as usize];
            let g = (p(2) - p(0)).cross(p(1) - p(0));
            g.dot(s.normal[t[0] as usize] + s.normal[t[1] as usize] + s.normal[t[2] as usize]) > 0.0
        });
        assert!(faces.count() as f32 > tris as f32 * 0.97, "{name}: часть смотрит внутрь");
    }

    fn same(a: &Shape, b: &Shape) -> bool {
        a.pos == b.pos && a.index == b.index && a.color == b.color
    }

    #[test]
    fn bushes_are_leafy_and_light() {
        for seed in 0..3 {
            for (rough, most) in [(false, 6000), (true, 600)] {
                let mut s = bush(seed, rough);
                sound("куст", &s, 0.85, 1.25, most);
                for k in 0..CLUSTERS {
                    let b = berries(seed, k, rough);
                    sound("гроздь", &b, 0.85, 1.25, most / 6);
                    s.add(&b);
                }
                sound("куст с ягодами", &s, 0.85, 1.25, most);
                let wide = s.pos.iter().fold(0f32, |m, p| m.max(p.x.abs()).max(p.z.abs()));
                let high = s.pos.iter().fold(0f32, |m, p| m.max(p.y));
                assert!(wide > 0.45 && high > 0.7, "куст мелкий: {wide} {high}");
            }
            assert!(same(&bush(seed, false), &bush(seed, false)));
        }
        assert!(!same(&bush(0, false), &bush(1, false)));
    }

    #[test]
    fn small_things_hold() {
        for v in 0..2 {
            sound("плод", &fruit(v, false), 0.2, 0.32, 4000);
            sound("плод", &fruit(v, true), 0.2, 0.32, 400);
            sound("ракушка", &shell(v, false), 0.16, 0.16, 4000);
            sound("ракушка", &shell(v, true), 0.16, 0.16, 400);
            sound("гроздь в зубах", &sprig(), 0.3, 0.3, 700);
            sound("кусок мяса", &morsel(v == 0), 0.4, 0.5, 900);
            assert!(same(&fruit(v, false), &fruit(v, false)) && same(&shell(v, false), &shell(v, false)));
        }
    }

    #[test]
    fn bones_hold() {
        for k in 0..8u8 {
            sound("находка", &relic(k, false), 0.75, 0.75, 11000);
            sound("находка", &relic(k, true), 0.75, 0.75, 1400);
            let kin = crate::kind(k);
            let far = kin.reach * 1.9 + 1.0;
            sound("туша", &carcass(k, false), far, 1.2, 13500);
            sound("туша", &carcass(k, true), far, 1.2, 2200);
            assert!(portions(k) >= 2);
            for i in 0..portions(k) {
                sound("мясо", &flesh(k, i, false), far, 1.2, 500);
            }
            assert!(same(&relic(k, false), &relic(k, false)));
        }
    }

    #[test]
    fn nests_lie_on_the_ground() {
        for n in crate::nests() {
            for rough in [false, true] {
                let b = nest(&n, rough);
                sound("гнездо", &b.things, n.r * 2.4 + 0.45, 1.6, if rough { 2300 } else { 15500 });
                assert!(b.soil.pos.iter().chain(&b.soil.normal).all(|v| v.is_finite()));
                assert!(b.soil.index.len() / 3 < if rough { 500 } else { 2600 });
                // край подстилки уходит под землю, иначе он висел бы полкой
                for p in &b.soil.pos {
                    let q = *p + n.at;
                    let off = q.y - world::land::height(glam::Vec2::new(q.x, q.z));
                    assert!(off < 0.6 && off > -0.4, "вид {}: мимо земли на {off}", n.kind);
                }
            }
        }
        for slot in 0..4 {
            sound("своё гнездо", &home(slot, false).things, 1.9, 1.2, 15500);
            sound("своё гнездо", &home(slot, true).things, 1.9, 1.2, 2300);
        }
    }
}
