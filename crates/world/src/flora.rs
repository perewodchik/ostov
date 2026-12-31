//! Большая зелень долины: деревья леса, великан на лугу, мангры, кусты, грибы, сочные столбики и подушки.
//! Кора, корни и толстые листья сделаны сеткой, а мелкая листва это веточки: на каждой прямоугольной ленте
//! шейдер `flora.gdshader` вырезает десяток листьев. Так густой полог стоит несколько тысяч треугольников.
use crate::land::{self, Kind, Plant};
use crate::{hash, map, noise};
use glam::{Quat, Vec2, Vec3};
use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

/// Из чего сделано: по этому числу шейдер красит.
pub const BARK: f32 = 0.0;
pub const SPRAY: f32 = 1.0;
pub const LEAF: f32 = 2.0;
pub const GILL: f32 = 3.0;
pub const CAP: f32 = 4.0;
pub const FLESH: f32 = 5.0;
pub const TUFT: f32 = 6.0;
pub const PETAL: f32 = 7.0;
pub const FRUIT: f32 = 8.0;

#[derive(Default)]
pub struct Grown {
    pub pos: Vec<Vec3>,
    pub normal: Vec<Vec3>,
    /// У коры: угол вокруг ствола и метры вдоль. У листвы: поперёк от -1 до 1 и вдоль от 0 до 1.
    pub uv: Vec<[f32; 2]>,
    /// Насколько светло (0 в глубине кроны), насколько гнётся, вид ткани / 15 и своё: мох у коры, число пар листьев / 16 у веточки.
    pub tint: Vec<[f32; 4]>,
    pub index: Vec<u32>,
    /// 0 вблизи, 1 подальше и для тени, 2 совсем вдали.
    pub level: usize,
}

fn rnd(seed: i32, i: i32, k: i32) -> f32 {
    hash(i, k, seed, 977)
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn around(a: f32) -> Vec3 {
    Vec3::new(a.cos(), 0.0, a.sin())
}

/// Какая на дереве листва: длина и ширина веточки, сколько на ней пар листьев, сколько веточек в пучке.
#[derive(Clone, Copy)]
struct Foliage {
    long: f32,
    wide: f32,
    pairs: f32,
    many: usize,
    droop: f32,
}

/// Ствол: по нему и рисуется кора, и ставится твёрдое.
#[derive(Clone, Copy)]
pub(crate) struct Stem {
    high: f32,
    foot: f32,
    neck: f32,
    lean: f32,
    wave: f32,
    /// Досковидные корни: сколько, докуда достают, какой высоты и толщины.
    fins: usize,
    reach: f32,
    rise: f32,
    thick: f32,
    seed: i32,
}

impl Stem {
    pub(crate) fn mid(&self, k: f32) -> Vec3 {
        let s = self.seed as f32;
        // у самой земли ствол стоит прямо, изгибы начинаются выше
        let w = self.wave * smooth(0.0, 0.25, k);
        Vec3::new(self.lean * k * k + w * ((k * 5.3 + s).sin() - s.sin()), self.high * k, w * ((k * 4.1 + s * 1.7).cos() - (s * 1.7).cos()))
    }

    pub(crate) fn thick(&self, k: f32) -> f32 {
        self.foot + (self.neck - self.foot) * k.powf(0.8) + 0.35 * self.foot * (-(k * self.high * 1.5)).exp()
    }

    fn fin(&self, i: usize) -> (f32, f32, f32) {
        let r = |k| rnd(self.seed, i as i32, k);
        ((i as f32 + 0.55 * r(1)) / self.fins as f32 * TAU, self.reach * (0.65 + 0.6 * r(2)), self.rise * (0.6 + 0.7 * r(3)))
    }

    /// Твёрдые куски в осях дерева: ствол до высоты `top` и доски корней.
    pub(crate) fn solid(&self, top: f32) -> Vec<(Vec3, Vec3, f32)> {
        let n = 4;
        let end = (top / self.high).min(1.0);
        let at = |i: usize| end * i as f32 / n as f32;
        let mut out: Vec<_> = (0..n).map(|i| (self.mid(at(i)) - Vec3::Y * if i == 0 { 0.4 } else { 0.0 }, self.mid(at(i + 1)), self.thick((at(i) + at(i + 1)) * 0.5))).collect();
        for i in 0..self.fins {
            let (a, long, high) = self.fin(i);
            let o = around(a + 0.12);
            // толще нарисованного: тонкую доску тело могло бы оседлать и застрять
            out.push((o * self.foot * 0.4 + Vec3::Y * high * 0.60, o * (self.foot + long * 0.58) + Vec3::Y * 0.16, self.thick + 0.10));
        }
        out
    }

    /// Докуда у земли занято твёрдым.
    fn girth(&self) -> f32 {
        self.foot * 1.2 + if self.fins > 0 { self.reach * 0.75 } else { 0.0 }
    }
}

/// Великан с досками корней, стройный с этажами веток, корявый с тремя стволами наверху.
const KAPOK: Stem = Stem { high: 20.0, foot: 0.60, neck: 0.24, lean: 0.8, wave: 0.35, fins: 6, reach: 1.75, rise: 3.0, thick: 0.09, seed: 3 };
const SLIM: Stem = Stem { high: 17.5, foot: 0.30, neck: 0.10, lean: 1.2, wave: 0.30, fins: 4, reach: 0.60, rise: 0.9, thick: 0.06, seed: 5 };
const GNARL: Stem = Stem { high: 9.0, foot: 0.52, neck: 0.36, lean: 1.4, wave: 0.55, fins: 5, reach: 0.95, rise: 1.0, thick: 0.11, seed: 8 };
/// Мангр стоит на дугах, поэтому ствол начинается над водой.
const MANGROVE: Stem = Stem { high: 4.4, foot: 0.17, neck: 0.09, lean: 0.7, wave: 0.22, fins: 0, reach: 0.0, rise: 0.0, thick: 0.0, seed: 4 };

impl Grown {
    fn new(level: usize) -> Self {
        Self { level, ..Default::default() }
    }

    fn pick<T: Copy>(&self, by: [T; 3]) -> T {
        by[self.level.min(2)]
    }

    /// Полотно из `rows` на `cols` клеток. Лицом смотрит туда, где столбцы идут против солнца, если глядеть вдоль строк.
    fn sheet(&mut self, rows: usize, cols: usize, ring: bool, f: impl Fn(usize, usize) -> (Vec3, [f32; 2], [f32; 4])) {
        let base = self.pos.len();
        let w = cols + 1;
        for j in 0..=rows {
            for i in 0..=cols {
                let (p, uv, c) = f(j, i);
                self.pos.push(p);
                self.uv.push(uv);
                self.tint.push(c);
            }
        }
        for j in 0..=rows {
            for i in 0..=cols {
                let at = |j: usize, i: usize| self.pos[base + i + j * w];
                let (a, b) = if ring { ((i + cols - 1) % cols, (i + 1) % cols) } else { (i.saturating_sub(1), (i + 1).min(cols)) };
                let du = at(j, b) - at(j, a);
                let dv = at((j + 1).min(rows), i) - at(j.saturating_sub(1), i);
                let n = dv.cross(du).normalize_or(Vec3::Y);
                self.normal.push(n);
            }
        }
        for j in 0..rows as u32 {
            for i in 0..cols as u32 {
                let q = base as u32 + i + j * w as u32;
                self.index.extend([q, q + 1, q + w as u32, q + 1, q + w as u32 + 1, q + w as u32]);
            }
        }
    }

    /// Труба вдоль ломаной: ствол, ветка, корень, лиана. `flex`: насколько гнётся в начале и в конце.
    fn tube(&mut self, path: &[(Vec3, f32)], sides: usize, moss: f32, flex: (f32, f32), kind: f32) {
        let n = path.len() - 1;
        let mut side = Vec3::X;
        let mut long = 0.0;
        let mut rings = vec![];
        for i in 0..=n {
            let d = (path[(i + 1).min(n)].0 - path[i.saturating_sub(1)].0).normalize_or(Vec3::Y);
            side = (side - d * side.dot(d)).normalize_or(d.any_orthonormal_vector());
            if i > 0 {
                long += path[i].0.distance(path[i - 1].0);
            }
            rings.push((side, side.cross(d), long));
        }
        self.sheet(n, sides, true, |j, i| {
            let a = i as f32 / sides as f32 * TAU;
            let (s, f, v) = rings[j];
            let (p, r) = path[j];
            let k = j as f32 / n as f32;
            let lump = 0.95 + 0.10 * hash((i % sides) as i32, j as i32, sides as i32, 611);
            (p + (s * a.cos() + f * a.sin()) * r * lump, [a, v], [1.0, flex.0 + (flex.1 - flex.0) * k, kind / 15.0, moss])
        });
    }

    /// Доска корня: у ствола высокая, дальше ныряет в землю. `ground`: высота земли в осях дерева.
    fn fin(&mut self, foot: f32, (a, long, high): (f32, f32, f32), thick: f32, wave: f32, seed: i32, ground: &dyn Fn(Vec2) -> f32) {
        let n = self.pick([if wave > 0.0 { 18 } else { 9 }, if wave > 0.0 { 10 } else { 5 }, 3]);
        let bend = (rnd(seed, 1, 7) - 0.5) * if wave > 0.0 { 1.5 } else { 0.7 };
        let line = |u: f32| {
            let snake = if wave > 0.0 { 0.10 * (u * 9.0 + seed as f32).sin() * u } else { 0.0 };
            around(a + bend * u * u * 0.6 + 0.12 * u + snake) * (foot * 0.35 + (foot * 0.65 + long) * u)
        };
        self.sheet(n, 6, false, |j, i| {
            let u = j as f32 / n as f32;
            let (p, q) = (line(u), line(u + 0.02));
            let d = (q - p).normalize();
            let across = Vec3::Y.cross(d);
            let g = ground(Vec2::new(p.x, p.z));
            let humps = wave * (1.0 - u) * u.min(0.2) * 5.0 * (0.5 + 0.5 * (u * 15.0 + seed as f32 * 2.0).sin());
            let h = high * (1.0 - u).powf(2.0) + humps + thick * 1.5 * (1.0 - u) - 0.10 * smooth(0.75, 1.0, u);
            let x = [-1.9f32, -1.0, -0.62, 0.0, 0.62, 1.0, 1.9][i];
            let y = [-0.30f32, 0.12, 0.72, 1.0, 0.72, 0.12, -0.30][i];
            let w = thick * (1.0 - 0.45 * u) * (1.0 + 0.35 * (u * 11.0 + seed as f32).sin() * wave.min(1.0));
            let y = if y < 0.0 { y - 0.1 } else { y * h.max(0.02) };
            (p + across * x * w + Vec3::Y * (y + g), [x * 0.8 + a, foot + long * u], [0.55 + 0.45 * u, 0.0, BARK, 0.75])
        });
    }

    /// Кора ствола. `rows` колец, у ствола лёгкие желоба.
    fn stem(&mut self, s: &Stem, rows: usize, sides: usize, moss: f32) {
        self.sheet(rows, sides, true, |j, i| {
            let k = j as f32 / rows as f32;
            // у земли колец больше: там ствол шире всего меняется
            let k = k.powf(1.35);
            let a = i as f32 / sides as f32 * TAU;
            let flute = 1.0 + 0.07 * (a * 3.0 + k * 9.0 + s.seed as f32).sin() + 0.05 * (a * 5.0 - k * 5.0).sin();
            let down = if j == 0 { 0.35 } else { 0.0 };
            (s.mid(k) - Vec3::Y * down + around(a) * s.thick(k) * flute, [a, k * s.high], [0.6 + 0.4 * smooth(0.0, 0.2, k), 0.12 * k * k, BARK, moss * (1.0 - 0.6 * k)])
        });
        for i in 0..s.fins {
            self.fin(s.foot, s.fin(i), s.thick, 0.0, s.seed * 31 + i as i32, &|_| 0.0);
        }
    }

    /// Веточка с листьями: лента, на которой шейдер вырежет листья. `out` это нормаль для света, у всей кроны она смотрит наружу.
    #[allow(clippy::too_many_arguments)]
    fn spray(&mut self, root: Vec3, dir: Vec3, side: Vec3, out: Vec3, f: &Foliage, scale: f32, tone: f32, flex: f32) {
        let n = self.pick([2, 1, 1]);
        let base = self.pos.len() as u32;
        let (mut p, mut d) = (root, dir.normalize());
        let side = (side - d * side.dot(d)).normalize_or(d.any_orthonormal_vector());
        // на крупной дальней ленте листьев больше, поэтому сам лист почти не растёт
        let pairs = (f.pairs * self.pick([1.0, 1.35, 2.0])).round().min(15.0);
        let tone = tone * self.pick([1.0, 0.94, 0.86]);
        for j in 0..=n {
            let v = j as f32 / n as f32;
            for s in [-1.0f32, 1.0] {
                self.pos.push(p + side * s * f.wide * 0.5 * scale);
                self.normal.push((out + side * s * 0.25).normalize_or(Vec3::Y));
                self.uv.push([s, v]);
                self.tint.push([(tone + 0.12 * v).min(1.0), flex, SPRAY / 15.0, pairs / 16.0]);
            }
            p += d * f.long * scale / n as f32;
            d = (d + Vec3::NEG_Y * f.droop / n as f32).normalize();
        }
        for j in 0..n as u32 {
            let q = base + j * 2;
            self.index.extend([q, q + 2, q + 1, q + 1, q + 2, q + 3]);
        }
    }

    /// Пучок веточек: приплюснутый шар, снизу и внутри темнее.
    fn clump(&mut self, c: Vec3, r: f32, flat: f32, f: &Foliage, seed: i32, flex: f32) {
        let n = self.pick([f.many, (f.many * 5).div_ceil(11), (f.many / 6).max(3)]);
        let scale = self.pick([1.0, 1.42, 2.15]);
        for i in 0..n as i32 {
            let q = |k| rnd(seed, i, k);
            let y = 1.0 - 1.62 * (i as f32 + 0.2 + 0.6 * q(1)) / n as f32;
            let a = i as f32 * 2.3999 + seed as f32 + 0.8 * q(2);
            let o = around(a) * (1.0 - y * y).max(0.0).sqrt() + Vec3::Y * y;
            let deep = self.pick([0.30 + 0.62 * q(3).sqrt(), 0.25 + 0.55 * q(3).sqrt(), 0.35]);
            let root = c + o * Vec3::new(r, r * flat, r) * deep;
            let go = o * Vec3::new(1.0, 0.55, 1.0) + (Vec3::new(q(4), q(5), q(6)) - 0.5) * 0.9;
            let side = Quat::from_axis_angle(go.normalize_or(Vec3::X), (q(7) - 0.5) * 1.5) * go.cross(Vec3::Y);
            let tone = (0.16 + 0.55 * smooth(-0.6, 1.0, y) + 0.28 * deep * (0.5 + 0.5 * q(8))).clamp(0.0, 0.9);
            self.spray(root, go, side, (o + Vec3::Y * 0.45).normalize(), f, scale * (0.8 + 0.45 * q(9)), tone, flex);
        }
    }

    /// Ветка: дуга от `a` в сторону `dir`, концом тянется к свету. Отдаёт точки, по ним садятся пучки.
    fn bough(&mut self, a: Vec3, dir: Vec3, long: f32, thick: f32, up: f32, seed: i32, moss: f32, flex: f32) -> Vec<(Vec3, f32)> {
        let n = 5;
        let (mut p, mut d) = (a, dir.normalize());
        let mut path = vec![];
        for i in 0..=n {
            let k = i as f32 / n as f32;
            path.push((p, thick * (1.0 - 0.80 * k)));
            let jolt = Vec3::new(rnd(seed, i, 1), rnd(seed, i, 2), rnd(seed, i, 3)) - 0.5;
            d = (d + Vec3::Y * up / n as f32 + jolt * 0.55).normalize();
            p += d * long / n as f32;
        }
        let sides = if thick > 0.12 { self.pick([8, 5, 3]) } else { self.pick([5, 3, 0]) };
        if sides > 0 {
            let thin: Vec<_> = if self.level == 0 { path.clone() } else { vec![path[0], path[2], path[5]] };
            self.tube(&thin, sides, moss, (flex * 0.3, flex), BARK);
        }
        path
    }

    /// Лиана: висит верёвкой, на ней редкие листья.
    fn vine(&mut self, from: Vec3, to: Vec3, sag: f32, thick: f32, seed: i32, leafy: bool) {
        if self.level > 1 {
            return;
        }
        let n = self.pick([8, 4, 1]);
        let at = |k: f32| from.lerp(to, k) - Vec3::Y * sag * 4.0 * k * (1.0 - k) + Vec3::new((k * 6.0 + seed as f32).sin() + 0.4 * (k * 15.0).sin(), 0.0, (k * 5.0 + seed as f32).cos() + 0.4 * (k * 13.0).cos()) * 0.24 * (k * 5.0).min(1.0);
        let path: Vec<_> = (0..=n).map(|i| (at(i as f32 / n as f32), thick)).collect();
        self.tube(&path, self.pick([4, 3, 3]), 0.35, (0.35, 0.9), BARK);
        if leafy {
            let f = Foliage { long: 0.42, wide: 0.34, pairs: 3.0, many: 1, droop: 0.9 };
            for i in 0..self.pick([9, 4, 0]) {
                let q = |k| rnd(seed + 500, i, k);
                let o = around(q(1) * TAU) + Vec3::NEG_Y * 0.5;
                self.spray(at(0.1 + 0.85 * q(2)), o, o.cross(Vec3::Y), (o + Vec3::Y).normalize(), &f, self.pick([0.9, 1.4, 1.0]), 0.35 + 0.3 * q(3), 0.7);
            }
        }
    }

    /// Плотный лист: черешок и пластина с прожилками, сложенная лодочкой.
    fn leaf(&mut self, root: Vec3, dir: Vec3, stalk: f32, long: f32, wide: f32, seed: i32) {
        let d = dir.normalize();
        let tip = root + d * stalk;
        if self.level < 2 {
            self.tube(&[(root, 0.016), (root.lerp(tip, 0.55) + Vec3::Y * 0.03, 0.012), (tip, 0.008)], 3, 0.0, (0.0, 0.35), FLESH);
        }
        let o = Vec3::new(d.x, 0.0, d.z).normalize_or(Vec3::X);
        let mut go = (o + Vec3::Y * (0.25 - 0.5 * rnd(seed, 1, 1))).normalize();
        let n = self.pick([6, 3, 2]);
        let side = Quat::from_axis_angle(o, (rnd(seed, 2, 1) - 0.5) * 0.7) * Vec3::Y.cross(o);
        let mut spine = vec![tip - go * long * 0.16];
        for _ in 0..n {
            spine.push(*spine.last().unwrap() + go * long / n as f32);
            go = (go - Vec3::Y * 1.15 / n as f32).normalize();
        }
        self.sheet(n, 2, false, |j, i| {
            let v = j as f32 / n as f32;
            // сердечко: шире всего у черешка, к кончику острое
            let w = wide * 0.5 * (smooth(-0.12, 0.22, v) * (1.0 - v.powf(2.2))).max(0.0).powf(0.75);
            let x = i as f32 - 1.0;
            let wavy = 0.035 * long * (v * 13.0 + seed as f32).sin() * x.abs();
            (spine[j] + side * x * w + Vec3::Y * (x.abs() * w * 0.30 + wavy), [x, v], [0.45 + 0.5 * rnd(seed, 3, 1), 0.35 + 0.5 * v, LEAF / 15.0, rnd(seed, 4, 1)])
        });
    }

    /// Шляпка с ножкой: сверху кожица, снизу пластинки.
    fn toadstool(&mut self, foot: Vec3, high: f32, wide: f32, lean: Vec3, seed: i32) {
        let sides = self.pick([14, 7, 5]);
        let top = foot + Vec3::Y * high + lean * high;
        let stem = high * 0.085 + 0.006;
        if self.level < 2 {
            self.tube(&[(foot - Vec3::Y * 0.04, stem * 1.6), (foot.lerp(top, 0.45) - lean * high * 0.12, stem), (top, stem * 0.9)], self.pick([7, 4, 3]), 0.0, (0.0, 0.1), TUFT);
        }
        let bell = 0.35 + 0.45 * rnd(seed, 1, 1);
        let r = wide * 0.5;
        let up = (Vec3::Y + lean * 0.8).normalize();
        let turn = Quat::from_rotation_arc(Vec3::Y, up);
        // от края под шляпкой вверх к макушке
        let rows = self.pick([6, 3, 2]);
        let tone = rnd(seed, 2, 1);
        self.sheet(rows, sides, true, |j, i| {
            let k = j as f32 / rows as f32;
            let a = i as f32 / sides as f32 * TAU;
            let edge = 1.0 + 0.06 * (a * 3.0 + seed as f32).sin();
            let b = k * PI * 0.5;
            (top + turn * (around(a) * b.cos() * r * edge + Vec3::Y * (b.sin() * r * bell * 1.25 - r * bell * 0.35)), [a, k], [tone, 0.12, CAP / 15.0, k])
        });
        self.sheet(1, sides, true, |j, i| {
            let k = 1.0 - j as f32;
            let a = i as f32 / sides as f32 * TAU;
            let edge = 1.0 + 0.06 * (a * 3.0 + seed as f32).sin();
            (top + turn * (around(a) * (stem * 0.8 * (1.0 - j as f32) + r * edge * j as f32) + Vec3::Y * (k * r * 0.04 - r * bell * 0.35 * j as f32)), [a, 1.0 - k], [tone, 0.12, GILL / 15.0, 1.0 - k])
        });
    }

    /// Сочный столбик с рёбрами и круглой макушкой.
    fn column(&mut self, foot: Vec3, dir: Vec3, high: f32, wide: f32, seed: i32) {
        let ribs = 8;
        let sides = self.pick([ribs * 2, ribs, 5]);
        let rows = self.pick([9, 5, 3]);
        let d = dir.normalize();
        let s = Vec3::X.cross(d).normalize_or(Vec3::Z);
        let f = d.cross(s);
        let ribbed = self.level == 0;
        self.sheet(rows, sides, true, |j, i| {
            let k = j as f32 / rows as f32;
            let a = i as f32 / sides as f32 * TAU;
            let dome = (1.0 - ((k - 0.78) / 0.22).max(0.0).powi(2)).max(0.0).sqrt();
            let r = wide * 0.5 * dome * (0.82 + 0.18 * smooth(0.0, 0.3, k) + 0.05 * (k * 11.0 + seed as f32).sin()) * if ribbed { 1.0 - 0.16 * (i % 2) as f32 } else { 0.94 };
            let bend = Vec3::Y * 0.22 * k * k * high;
            (foot + d * high * k + bend + (s * a.sin() + f * a.cos()) * r, [a, k * high], [0.35 + 0.6 * k, 0.05 * k, FLESH / 15.0, 1.0])
        });
        // рыжий цветок на макушке, не на каждой
        if self.level == 0 && rnd(seed, 5, 1) < 0.45 {
            let top = foot + d * high + Vec3::Y * 0.215 * high;
            for i in 0..8 {
                let o = around(i as f32 * 0.785) + Vec3::Y * 0.7;
                self.petal(top, o, 0.055, 0.03);
            }
        }
    }

    fn petal(&mut self, root: Vec3, o: Vec3, long: f32, wide: f32) {
        let side = o.cross(Vec3::Y).normalize_or(Vec3::X);
        self.sheet(2, 1, false, |j, i| {
            let v = j as f32 * 0.5;
            let w = wide * [0.3, 1.0, 0.15][j];
            (root + o.normalize() * long * v - side * w * (i as f32 - 0.5), [i as f32 * 2.0 - 1.0, v], [0.5 + 0.5 * v, 0.1, PETAL / 15.0, 0.0])
        });
    }
}

/// Крона на ветках от `low` до верхушки ствола.
struct Crown {
    low: f32,
    boughs: usize,
    long: (f32, f32),
    slope: (f32, f32),
    up: f32,
    clump: f32,
    flat: f32,
    twigs: usize,
}

impl Grown {
    fn crown(&mut self, s: &Stem, c: &Crown, f: &Foliage, moss: f32) -> Vec<Vec3> {
        let mut tips = vec![];
        for i in 0..c.boughs as i32 {
            let q = |k| rnd(s.seed + 60, i, k);
            let h = i as f32 / (c.boughs - 1).max(1) as f32;
            let k = c.low + (0.97 - c.low) * h;
            let a = i as f32 * 2.3999 + 0.9 * q(1);
            let long = (c.long.0 + (c.long.1 - c.long.0) * h) * (0.8 + 0.4 * q(2));
            let dir = around(a) + Vec3::Y * (c.slope.0 + (c.slope.1 - c.slope.0) * h);
            let seed = s.seed * 100 + i;
            let path = self.bough(s.mid(k), dir, long, s.thick(k) * 0.55, c.up, seed, moss, 0.35);
            for t in 0..c.twigs as i32 {
                let q = |k| rnd(seed + 7000, t, k);
                let from = path[2 + (t as usize * 3 / c.twigs.max(1)).min(2)].0;
                let turn = if t % 2 == 0 { 1.0 } else { -1.0 } * (0.6 + 0.6 * q(1));
                let d = Quat::from_rotation_y(turn) * dir + Vec3::Y * 0.25;
                let sub = self.bough(from, d, long * (0.35 + 0.25 * q(2)), s.thick(k) * 0.24, c.up, seed * 9 + t, moss * 0.5, 0.45);
                let e = sub[5].0;
                self.clump(e, c.clump * (0.75 + 0.5 * q(3)), c.flat, f, seed * 13 + t, 0.55);
                tips.push(e);
            }
            self.clump(path[5].0, c.clump * (0.85 + 0.4 * q(4)), c.flat, f, seed * 17, 0.6);
            tips.push(path[4].0);
        }
        self.clump(s.mid(1.0) + Vec3::Y * c.clump * 0.4, c.clump, c.flat, f, s.seed * 19, 0.6);
        tips
    }
}

fn kapok(level: usize) -> Grown {
    let mut g = Grown::new(level);
    let s = &KAPOK;
    g.stem(s, g.pick([22, 9, 3]), g.pick([20, 9, 5]), 0.9);
    let f = Foliage { long: 1.25, wide: 0.95, pairs: 5.0, many: 30, droop: 0.9 };
    let tips = g.crown(s, &Crown { low: 0.60, boughs: 9, long: (6.2, 4.2), slope: (0.25, 1.1), up: 0.7, clump: 2.0, flat: 0.62, twigs: 3 }, &f, 0.7);
    for i in 0..7 {
        let q = |k| rnd(71, i, k);
        let from = tips[(q(1) * tips.len() as f32) as usize % tips.len()];
        g.vine(from, Vec3::new(from.x + q(2) - 0.5, 2.4 + 7.0 * q(3), from.z + q(4) - 0.5), 0.0, 0.022, i, i % 2 == 0);
    }
    // плеть, обвившая ствол
    let wind = |k: f32| s.mid(k * 0.55) + around(k * 9.0) * (s.thick(k * 0.55) * 1.08);
    if level < 2 {
        let n = g.pick([26, 13, 1]);
        let path: Vec<_> = (1..=n).map(|i| (wind(i as f32 / n as f32), 0.05 * (1.2 - i as f32 / n as f32))).collect();
        g.tube(&path, g.pick([5, 3, 3]), 0.6, (0.0, 0.0), BARK);
        ivy(&mut g, 40, 0.55, |k| (wind(k), around(k * 9.0)));
    }
    g
}

/// Листья плюща вдоль линии.
fn ivy(g: &mut Grown, many: i32, size: f32, at: impl Fn(f32) -> (Vec3, Vec3)) {
    let f = Foliage { long: 0.62, wide: 0.55, pairs: 3.0, many: 1, droop: 1.3 };
    for i in 0..many / g.pick([1, 2, 8]) {
        let q = |k| rnd(913, i, k);
        let (p, o) = at(0.12 + 0.88 * q(1));
        let d = o * 0.7 + Vec3::Y * (q(2) - 0.6) + (Vec3::new(q(3), 0.0, q(4)) - 0.5) * 1.2;
        g.spray(p, d, d.cross(o), (o + Vec3::Y * 0.4).normalize(), &f, size * g.pick([1.1, 1.6, 2.4]) * (0.7 + 0.6 * q(5)), 0.25 + 0.4 * q(6), 0.05);
    }
}

fn slim(level: usize) -> Grown {
    let mut g = Grown::new(level);
    let s = &SLIM;
    g.stem(s, g.pick([18, 7, 3]), g.pick([12, 6, 4]), 0.6);
    let f = Foliage { long: 1.05, wide: 0.92, pairs: 3.0, many: 26, droop: 1.1 };
    let tips = g.crown(s, &Crown { low: 0.38, boughs: 13, long: (3.6, 1.7), slope: (0.10, 0.8), up: 0.45, clump: 1.45, flat: 0.55, twigs: 1 }, &f, 0.4);
    for i in 0..3 {
        let from = tips[(i * 5 + 1) as usize % tips.len()];
        g.vine(from, Vec3::new(from.x, 2.5 + 2.0 * i as f32, from.z), 0.0, 0.022, 40 + i, i == 1);
    }
    g
}

fn gnarl(level: usize) -> Grown {
    let mut g = Grown::new(level);
    let s = &GNARL;
    g.stem(s, g.pick([18, 7, 3]), g.pick([16, 8, 5]), 1.0);
    let f = Foliage { long: 1.0, wide: 0.80, pairs: 6.0, many: 28, droop: 1.0 };
    // с девяти метров расходится на три ствола
    let mut tips = vec![];
    for k in 0..3 {
        let a = k as f32 * 2.1 + 0.4;
        let path = g.bough(s.mid(0.80 + 0.06 * k as f32), around(a) * 0.75 + Vec3::Y, 7.0 + k as f32, 0.30, 0.3, 810 + k, 0.8, 0.15);
        for i in 0..6 {
            let q = |m| rnd(830 + k, i, m);
            let from = path[1 + i as usize * 4 / 5].0;
            let o = around(a + i as f32 * 2.4) + Vec3::Y * (0.15 + 0.5 * q(1));
            let sub = g.bough(from, o, 2.4 + 1.6 * q(2), 0.10, 0.5, 850 + k * 10 + i, 0.6, 0.4);
            g.clump(sub[5].0, 1.7 * (0.8 + 0.4 * q(3)), 0.65, &f, 870 + k * 10 + i, 0.55);
            tips.push(sub[4].0);
        }
        g.clump(path[5].0, 1.9, 0.7, &f, 900 + k, 0.55);
    }
    for i in 0..3 {
        let o = around(i as f32 * 2.2 + 1.0) + Vec3::Y * 0.35;
        let sub = g.bough(s.mid(0.52 + 0.1 * i as f32), o, 3.6, 0.13, 0.4, 890 + i, 0.8, 0.3);
        g.clump(sub[5].0, 1.5, 0.6, &f, 895 + i, 0.5);
        tips.push(sub[4].0);
    }
    // воздушные корни спускаются до земли, лианы не до конца
    for i in 0..9 {
        let from = tips[i as usize * 2 % tips.len()];
        let (from, low) = if i % 3 == 0 { (s.mid(0.72).lerp(from, 0.35), -0.1) } else { (from, 2.6 + 3.0 * rnd(77, i, 1)) };
        g.vine(from, Vec3::new(from.x * 0.97, low, from.z * 0.97), 0.0, 0.022, 60 + i, i % 3 == 1);
    }
    if level < 2 {
        ivy(&mut g, 46, 0.6, |k| (s.mid(k * 0.8) + around(k * 47.0) * s.thick(k * 0.8), around(k * 47.0)));
    }
    g
}

/// Дуги мангровых корней: откуда на стволе и куда в ил.
fn stilts() -> impl Iterator<Item = (Vec3, Vec3, f32)> {
    (0..13).map(|i| {
        let q = |k| rnd(301, i, k);
        let a = i as f32 * 2.3999 + 0.5 * q(1);
        let out = 0.75 + 1.25 * q(2);
        (MANGROVE.mid(0.05 + 0.30 * q(3)), around(a) * out - Vec3::Y * 0.75, 0.045 + 0.025 * q(4))
    })
}

fn stilt(a: Vec3, b: Vec3, k: f32) -> Vec3 {
    // сначала вбок, потом круто вниз
    let flat = a.lerp(b, k.powf(0.72));
    Vec3::new(flat.x, a.y + (b.y - a.y) * k.powf(2.1) + 0.10 * (k * PI).sin(), flat.z)
}

fn mangrove(level: usize) -> Grown {
    let mut g = Grown::new(level);
    let s = &MANGROVE;
    let path: Vec<_> = (0..=g.pick([9, 4, 2])).map(|i| i as f32 / g.pick([9.0, 4.0, 2.0])).map(|k| (s.mid(0.04 + 0.96 * k), s.thick(k))).collect();
    g.tube(&path, g.pick([9, 5, 3]), 0.35, (0.0, 0.1), BARK);
    for (i, (a, b, r)) in stilts().enumerate() {
        if level == 2 && i % 3 > 0 {
            continue;
        }
        let n = g.pick([8, 4, 2]);
        let path: Vec<_> = (0..=n).map(|j| j as f32 / n as f32).map(|k| (stilt(a, b, k), r * (1.0 - 0.35 * k) * g.pick([1.0, 1.0, 1.5]))).collect();
        g.tube(&path, g.pick([6, 4, 3]), 0.15, (0.0, 0.0), BARK);
    }
    let f = Foliage { long: 0.58, wide: 0.46, pairs: 5.0, many: 32, droop: 0.4 };
    g.crown(s, &Crown { low: 0.42, boughs: 9, long: (2.5, 1.2), slope: (0.35, 1.0), up: 0.7, clump: 0.95, flat: 0.60, twigs: 2 }, &f, 0.2);
    g
}

/// Колышки, которыми дышат корни мангров.
fn pencils(level: usize) -> Grown {
    let mut g = Grown::new(level);
    for i in 0..g.pick([11, 6, 4]) {
        let q = |k| rnd(311, i, k);
        let p = around(q(1) * TAU) * 0.42 * q(2).sqrt();
        let h = 0.10 + 0.24 * q(3);
        let r = 0.011 * g.pick([1.0, 1.5, 2.0]);
        g.tube(&[(p - Vec3::Y * 0.25, r * 1.2), (p + Vec3::Y * h * 0.6 + (Vec3::new(q(4), 0.0, q(5)) - 0.5) * 0.03, r), (p + Vec3::Y * h, r * 0.25)], g.pick([5, 3, 3]), 0.0, (0.0, 0.0), BARK);
    }
    g
}

/// Кустик с крупными листьями.
fn shrub(level: usize) -> Grown {
    let mut g = Grown::new(level);
    for i in 0..g.pick([15, 11, 8]) {
        let q = |k| rnd(321, i, k);
        let old = i as f32 / 15.0;
        let o = around(i as f32 * 2.3999 + 0.6 * q(1)) + Vec3::Y * (2.3 - 1.7 * old + 0.4 * q(2));
        g.leaf(around(i as f32 * 2.4) * 0.05, o, 0.95 - 0.35 * old + 0.2 * q(3), 0.62 + 0.30 * q(4), (0.50 + 0.18 * q(5)) * g.pick([1.0, 1.1, 1.2]), i);
    }
    g
}

/// Поваленный ствол: лежит вдоль x, на нём мох, папоротники и грибы полочками.
const LOG: (f32, f32) = (3.9, 0.44);

fn log(level: usize) -> Grown {
    let mut g = Grown::new(level);
    let (half, r) = LOG;
    let y = r * 0.55;
    let n = g.pick([12, 6, 3]);
    let path: Vec<_> = (0..=n).map(|i| i as f32 / n as f32).map(|k| (Vec3::new(-half + 2.0 * half * k, y + 0.05 * (k * 8.0).sin(), 0.10 * (k * 5.0).sin()), r * (1.12 - 0.35 * k) * if k == 0.0 || k == 1.0 { 0.86 } else { 1.0 })).collect();
    g.tube(&path, g.pick([14, 8, 5]), 1.0, (0.0, 0.0), BARK);
    // торцы: гнилая сердцевина
    for (e, d) in [(path[0], -1.0f32), (path[n], 1.0)] {
        g.tube(&[(e.0, e.1 * 0.97), (e.0 + Vec3::X * d * 0.07, e.1 * 0.66), (e.0 + Vec3::X * d * 0.08, 0.01)], g.pick([12, 7, 4]), 0.1, (0.0, 0.0), BARK);
    }
    // обломок сука и вывернутый корень
    g.bough(Vec3::new(1.6, y + 0.2, 0.1), Vec3::new(0.5, 1.0, 0.5), 1.1, 0.13, 0.0, 333, 0.8, 0.0);
    for i in 0..6 {
        let a = i as f32 * 1.05;
        g.bough(Vec3::new(-half, y, 0.0), Vec3::new(-0.45, a.sin(), a.cos()), 0.9 + 0.5 * rnd(334, i, 1), 0.10, 0.0, 340 + i, 0.3, 0.0);
    }
    for i in 0..g.pick([9, 5, 0]) {
        let q = |k| rnd(335, i, k);
        let s = if i % 2 == 0 { 1.0 } else { -1.0 };
        g.toadstool(Vec3::new(-2.8 + 5.6 * q(1), y + 0.12 + 0.2 * q(2), s * r * 0.85), 0.05, 0.16 + 0.16 * q(3), Vec3::new(0.0, 0.0, s * 0.9), 350 + i);
    }
    let f = Foliage { long: 0.50, wide: 0.30, pairs: 9.0, many: 1, droop: 1.4 };
    for i in 0..g.pick([34, 14, 6]) {
        let q = |k| rnd(336, i, k);
        let o = around(q(1) * TAU) + Vec3::Y * 0.9;
        let c = Vec3::new(-3.4 + 6.8 * (0.15 * q(2) + ((i % 4) as f32 * 0.27)), y + r * 0.92, 0.2 * (q(3) - 0.5));
        g.spray(c, o, o.cross(Vec3::Y), Vec3::Y, &f, g.pick([1.0, 1.4, 2.0]), 0.6, 0.3);
    }
    g
}

fn caps(level: usize) -> Grown {
    let mut g = Grown::new(level);
    for i in 0..g.pick([9, 7, 4]) {
        let q = |k| rnd(361, i, k);
        let p = around(i as f32 * 2.3999) * 0.30 * (i as f32 / 9.0).sqrt();
        let h = 0.10 + 0.24 * q(1) * (1.0 - i as f32 / 12.0);
        g.toadstool(p, h, 0.07 + h * 0.55, p.normalize_or(Vec3::X) * (0.10 + 0.25 * q(2)), 370 + i);
    }
    g
}

/// Большой гриб по грудь зверю, рядом молодой.
fn parasol(level: usize) -> Grown {
    let mut g = Grown::new(level);
    g.toadstool(Vec3::ZERO, 0.56, 0.52, Vec3::new(0.06, 0.0, 0.03), 381);
    g.toadstool(Vec3::new(0.24, 0.0, 0.14), 0.27, 0.20, Vec3::new(0.12, 0.0, 0.05), 382);
    g.toadstool(Vec3::new(-0.17, 0.0, 0.20), 0.14, 0.10, Vec3::new(-0.1, 0.0, 0.1), 383);
    g
}

fn succulent(level: usize) -> Grown {
    let mut g = Grown::new(level);
    for i in 0..g.pick([9, 9, 6]) {
        let q = |k| rnd(391, i, k);
        let o = around(i as f32 * 2.3999 + q(1));
        let far = (i as f32 / 9.0).sqrt();
        g.column(o * 0.34 * far - Vec3::Y * 0.06, Vec3::Y + o * (0.55 * far), (1.15 - 0.70 * far) * (0.75 + 0.5 * q(2)), 0.17 + 0.07 * q(3), 395 + i);
    }
    // у подножия колючая розетка
    for i in 0..g.pick([14, 7, 0]) {
        let q = |k| rnd(392, i, k);
        let o = around(i as f32 * 2.3999) + Vec3::Y * (0.25 + 0.9 * q(1));
        let p = around(1.0) * 0.52;
        let long = 0.34 + 0.16 * q(2);
        let side = Vec3::Y.cross(o).normalize();
        g.sheet(3, 2, false, |j, k| {
            let v = j as f32 / 3.0;
            let x = k as f32 - 1.0;
            (p + o.normalize() * long * v + side * x * 0.045 * (1.0 - v * v) + Vec3::Y * (x.abs() * 0.022 * (1.0 - v)), [x, v], [0.35 + 0.6 * v, 0.05, FLESH / 15.0, 0.0])
        });
    }
    g
}

/// Жёсткая подушка плоскогорья: слипшиеся кочки, прижатые ветром.
fn cushion(level: usize) -> Grown {
    let mut g = Grown::new(level);
    let (rows, sides) = (g.pick([7, 4, 3]), g.pick([20, 10, 6]));
    for m in 0..g.pick([4, 3, 2]) {
        let q = |k| rnd(401, m, k);
        let c = around(m as f32 * 2.0) * if m == 0 { 0.0 } else { 0.36 };
        let r = 0.36 - 0.05 * m as f32;
        g.sheet(rows, sides, true, |j, i| {
            let k = j as f32 / rows as f32;
            let a = i as f32 / sides as f32 * TAU;
            let b = -0.25 + k * (PI * 0.5 + 0.25);
            let o = around(a) * b.cos() + Vec3::Y * b.sin() * 0.62;
            let lump = 0.9 + 0.22 * noise(o * 3.1 + 7.0 * m as f32, 402);
            (c + o * r * lump, [a, k], [0.25 + 0.7 * k, 0.0, TUFT / 15.0, 1.0 - 0.4 * q(1)])
        });
    }
    g
}

/// Сухой кустик: голые спутанные ветки и горстка мелких листьев.
fn twigs(level: usize) -> Grown {
    let mut g = Grown::new(level);
    let f = Foliage { long: 0.17, wide: 0.12, pairs: 5.0, many: 1, droop: 0.2 };
    for i in 0..g.pick([11, 8, 5]) {
        let q = |k| rnd(411, i, k);
        let o = around(i as f32 * 2.3999 + q(1)) * (0.5 + 0.8 * q(2)) + Vec3::Y * 0.9;
        let n = 4;
        let (mut p, mut d) = (Vec3::NEG_Y * 0.03, o.normalize());
        let mut path = vec![];
        for j in 0..=n {
            path.push((p, g.pick([0.011, 0.014, 0.018]) * (1.0 - 0.75 * j as f32 / n as f32)));
            d = (d + (Vec3::new(rnd(412, i * 9 + j, 1), rnd(412, i * 9 + j, 2), rnd(412, i * 9 + j, 3)) - 0.5) * 1.0).normalize();
            p += d * 0.15;
        }
        g.tube(&path, 3, 0.0, (0.0, 0.2), BARK);
        for j in 2..=n as usize {
            for t in 0..g.pick([4, 2, 1]) {
                let e = around(t as f32 * 2.1 + j as f32) + Vec3::Y * 0.6;
                g.spray(path[j].0, e, e.cross(Vec3::Y), (e + Vec3::Y).normalize(), &f, g.pick([1.0, 1.5, 2.3]), 0.5 + 0.4 * q(5), 0.25);
            }
        }
    }
    g
}

/// Плодовый куст: несколько стеблей и круглая листва. Плоды отдельно, см. `fruit_spots`.
fn berry(level: usize) -> Grown {
    let mut g = Grown::new(level);
    let f = Foliage { long: 0.36, wide: 0.27, pairs: 5.0, many: 34, droop: 0.7 };
    for (i, (from, to, r)) in berry_tufts().enumerate() {
        let i = i as i32;
        g.tube(&[(from, 0.032), (from.lerp(to, 0.5) + Vec3::new(0.03, 0.05, -0.02), 0.022), (to, 0.010)], g.pick([5, 3, 3]), 0.2, (0.0, 0.3), BARK);
        g.clump(to, r, 0.85, &f, 430 + i, 0.4);
    }
    g
}

fn berry_tufts() -> impl Iterator<Item = (Vec3, Vec3, f32)> {
    (0..7).map(|i| {
        let q = |k| rnd(421, i, k);
        let o = around(i as f32 * 2.3999 + 0.5 * q(1));
        let far = if i == 0 { 0.0 } else { 0.42 + 0.12 * q(2) };
        (o * 0.06 - Vec3::Y * 0.05, o * far + Vec3::Y * if i == 0 { 1.12 } else { 0.62 + 0.38 * q(3) }, 0.40 + 0.08 * q(4))
    })
}

/// Где на кусте висят плоды, в его осях. Первые висят ниже: до них дотянется и мелкий.
pub const FRUITS: usize = 12;

pub fn fruit_spots() -> Vec<Vec3> {
    let tufts: Vec<_> = berry_tufts().collect();
    let mut out: Vec<Vec3> = (0..FRUITS as i32)
        .map(|i| {
            let q = |k| rnd(441, i, k);
            let (_, c, r) = tufts[1 + i as usize % 6];
            let o = Vec3::new(c.x, 0.0, c.z).normalize_or(Vec3::X);
            let o = Quat::from_rotation_y((q(1) - 0.5) * 1.9 + (i / 6) as f32) * o;
            c + o * r * 1.10 + Vec3::Y * (r * (0.7 * q(2) - 0.55))
        })
        .collect();
    out.sort_by(|a, b| a.y.total_cmp(&b.y));
    out
}

/// Плод: 0 рыжий с куста, 1 кокос.
pub fn fruit(sort: i64) -> Grown {
    let mut g = Grown::new(0);
    let (rows, sides) = (7, 10);
    let (r, long) = if sort == 0 { (0.068, 1.12) } else { (0.095, 1.22) };
    g.sheet(rows, sides, true, |j, i| {
        let k = j as f32 / rows as f32;
        let a = i as f32 / sides as f32 * TAU;
        let b = (k - 0.5) * PI;
        // к хвостику сужается, снизу круглый
        let wide = if sort == 0 { 1.0 - 0.22 * k * k } else { 1.0 + 0.05 * (a * 3.0).cos() };
        (around(a) * b.cos() * r * wide + Vec3::Y * b.sin() * r * long, [a, k], [1.0, 0.0, FRUIT / 15.0, sort as f32])
    });
    if sort == 0 {
        for i in 0..4 {
            let o = around(i as f32 * 1.57) + Vec3::Y * 0.35;
            let at = g.tint.len();
            g.petal(Vec3::Y * r * 1.05, o, 0.05, 0.022);
            g.tint[at..].iter_mut().for_each(|t| t[2] = LEAF / 15.0);
        }
    }
    g
}

/// Сетка растения. Обычную зелень рисует `plants`.
pub fn mesh(kind: Kind, level: usize) -> Option<Grown> {
    Some(match kind {
        Kind::Kapok => kapok(level),
        Kind::Slim => slim(level),
        Kind::Gnarl => gnarl(level),
        Kind::Mangrove => mangrove(level),
        Kind::Pencil => pencils(level),
        Kind::Shrub => shrub(level),
        Kind::Log => log(level),
        Kind::Caps => caps(level),
        Kind::Parasol => parasol(level),
        Kind::Succulent => succulent(level),
        Kind::Cushion => cushion(level),
        Kind::Twigs => twigs(level),
        Kind::Berry => berry(level),
        _ => return None,
    })
}

// ---- великан на лугу ----

const GIANT_FORK: f32 = 8.6;

/// Витой ствол великана: семь сросшихся жгутов закручены вокруг середины.
fn giant_round(a: f32, h: f32) -> f32 {
    let r = 1.18 + 0.75 * (-h * 0.9).exp() + 0.42 * smooth(5.5, GIANT_FORK + 1.0, h) - 0.10 * smooth(1.0, 5.0, h);
    let turn = a - h * 0.26 + 0.25 * (h * 0.7).sin();
    let rope = (turn * 3.5).sin().abs();
    r * (0.80 + 0.24 * rope.powf(0.6) + 0.05 * (turn * 2.0 + 1.0).sin())
}

fn giant_mid(h: f32) -> Vec3 {
    Vec3::new(0.35 * (h * 0.33).sin(), h, 0.45 * (h * 0.27 + 0.4).sin() - 0.175)
}

fn giant_ground(p: Vec2) -> f32 {
    land::height(map::GIANT + p) - land::height(map::GIANT)
}

fn giant_root(i: i32) -> (f32, f32, f32) {
    let q = |k| rnd(501, i, k);
    ((i as f32 + 0.6 * q(1)) / 11.0 * TAU, 3.6 + 5.0 * q(2), 1.0 + 0.9 * q(3))
}

/// Дерево-великан: отдельная сетка, начало в `map::GIANT` на земле. Корни лежат по настоящему склону.
pub fn giant(level: usize) -> Grown {
    let mut g = Grown::new(level);
    let (rows, sides) = (g.pick([34, 14, 6]), g.pick([70, 28, 9]));
    g.sheet(rows, sides, true, |j, i| {
        let h = -0.8 + (GIANT_FORK + 2.0) * (j as f32 / rows as f32);
        let a = i as f32 / sides as f32 * TAU;
        // под развилкой ствол закругляется: дальше идут ветви
        let close = (1.0 - ((h - GIANT_FORK + 0.6) / 1.9).max(0.0).powi(2)).max(0.0).sqrt();
        (giant_mid(h) + around(a) * giant_round(a, h.max(0.0)) * close, [a, h], [0.55 + 0.45 * smooth(0.0, 3.0, h), 0.0, BARK, 0.45])
    });
    for i in 0..11 {
        g.fin(1.5, giant_root(i), 0.24, 0.42, 510 + i, &giant_ground);
    }
    let f = Foliage { long: 1.05, wide: 0.72, pairs: 8.0, many: 62, droop: 0.5 };
    for i in 0..8 {
        let q = |k| rnd(521, i, k);
        let a = i as f32 / 8.0 * TAU + 0.5 * q(1);
        let long = 14.5 + 3.5 * q(2);
        // ветвь сперва взмывает, потом ложится: крона плоская, как зонт
        let n = 9;
        let top = 10.2 + 2.0 * q(3);
        let path: Vec<_> = (0..=n)
            .map(|j| {
                let k = j as f32 / n as f32;
                let wob = |m| (rnd(530 + i, j, m) - 0.5) * (k * 6.0).min(1.0);
                let turn = a + 0.35 * wob(1) + 0.5 * (q(4) - 0.5) * k;
                let p = giant_mid(GIANT_FORK - 0.7) + around(turn) * (0.7 + long * k.powf(1.12)) + Vec3::Y * (top * (1.0 - (1.0 - k).powf(2.7)) + 0.9 * wob(2));
                (p, 0.60 * (1.0 - k).powf(0.9) + 0.06)
            })
            .collect();
        let thin: Vec<_> = if level == 0 { path.clone() } else { path.iter().step_by(3).copied().collect() };
        g.tube(&thin, g.pick([11, 6, 4]), 0.45, (0.0, 0.25), BARK);
        for t in 0..8 {
            let q = |k| rnd(540 + i, t, k);
            let from = path[3 + t as usize * 6 / 7];
            let side = if t % 2 == 0 { 1.0 } else { -1.0 } * (0.5 + 0.7 * q(1));
            let o = around(a + side) + Vec3::Y * (0.40 + 0.35 * q(2));
            let sub = g.bough(from.0, o, 3.0 + 2.6 * q(3), from.1 * 0.45, 0.1, 560 + i * 10 + t, 0.3, 0.35);
            for (m, k) in [(5usize, 1.0f32), (3, 0.8)] {
                let c = sub[m].0;
                // верх кроны почти ровный
                let c = Vec3::new(c.x, c.y + (21.6 - 0.006 * (c.x * c.x + c.z * c.z) - c.y) * 0.5, c.z);
                g.clump(c, 2.5 * k * (0.8 + 0.4 * q(4)), 0.36, &f, 700 + i * 40 + t * 2 + m as i32, 0.5);
            }
        }
        for t in 0..2 {
            let from = path[(4 + 2 * t) as usize].0;
            g.vine(from, Vec3::new(from.x + 0.4, 5.0 + 6.0 * rnd(551, i, t), from.z), 0.0, 0.05, 580 + i * 2 + t, t == 0);
        }
    }
    // середина зонта держится на своих ветках
    for i in 0..7 {
        let o = around(i as f32 * 2.3999);
        let sub = g.bough(giant_mid(GIANT_FORK + 0.3), o * (0.25 + 0.05 * i as f32) + Vec3::Y, 11.5, 0.26, 0.0, 670 + i, 0.3, 0.3);
        g.clump(Vec3::new(sub[5].0.x, 21.3, sub[5].0.z), 2.7, 0.36, &f, 690 + i, 0.5);
        g.clump(sub[4].0, 1.8, 0.40, &f, 680 + i, 0.5);
    }
    g
}

/// Твёрдое у великана, в мировых осях: первые пять кусков это ствол, дальше корни. По корням ходят, как по земле.
pub fn giant_solid() -> Vec<(Vec3, Vec3, f32)> {
    let o = Vec3::new(map::GIANT.x, land::height(map::GIANT), map::GIANT.y);
    let mut out = vec![];
    for i in 0..5 {
        let h = i as f32 * 1.1 - 0.5;
        let r = (0..14).map(|k| giant_round(k as f32 * 0.449, (h + 0.55).max(0.0))).sum::<f32>() / 14.0;
        out.push((o + giant_mid(h), o + giant_mid(h + 1.1), r));
    }
    for i in 0..11 {
        let (a, long, high) = giant_root(i);
        let at = |u: f32, y: f32| {
            let p = around(a + 0.12 * u) * (0.52 + (0.98 + long) * u);
            o + p + Vec3::Y * (giant_ground(Vec2::new(p.x, p.z)) + y)
        };
        for w in [0.12f32, 0.34, 0.60, 0.86].windows(2) {
            let crest = |u: f32| at(u, high * (1.0 - u).powi(2) + 0.30 * (1.0 - u) - 0.12);
            out.push((crest(w[0]), crest(w[1]), 0.22));
        }
    }
    out
}

// ---- где что стоит ----

/// Всё крупное расставлено по всей долине один раз: у всех одинаково, и проходы между стволами остаются.
pub struct Woods {
    pub all: Vec<(Kind, Plant)>,
}

/// Между стволами остаётся проход для зверя шириной 1,5 м.
pub const PASS: f32 = 1.75;

/// Сколько места у земли занимает дерево вида при размере 1.
pub fn girth(kind: Kind) -> f32 {
    match kind {
        Kind::Kapok => KAPOK.girth(),
        Kind::Slim => SLIM.girth(),
        Kind::Gnarl => GNARL.girth(),
        Kind::Log => LOG.0,
        Kind::Mangrove => 0.55,
        _ => 0.3,
    }
}

pub fn woods() -> &'static Woods {
    static W: OnceLock<Woods> = OnceLock::new();
    W.get_or_init(|| {
        let mut all: Vec<(Kind, Plant)> = vec![];
        let free = |all: &[(Kind, Plant)], p: Vec2, r: f32, pass: f32| all.iter().all(|(k, q)| Vec2::new(q.at.x, q.at.z).distance(p) > r + girth(*k) * q.size + pass);
        // точки перебираются по сетке в перемешанном порядке, поэтому рядов не видно
        let cells = |mid: Vec2, wide: f32, step: f32, salt: i32| {
            let n = (wide / step) as i32;
            let mut v: Vec<_> = (-n..=n).flat_map(|j| (-n..=n).map(move |i| (i, j))).map(|(i, j)| (hash(i, j, 9, salt as u32), i, j)).collect();
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            v.into_iter().map(move |(_, i, j)| (mid + Vec2::new(i as f32 + hash(i, j, 1, salt as u32) - 0.5, j as f32 + hash(i, j, 2, salt as u32) - 0.5) * step, i * 1000 + j))
        };
        let stand = |p: Vec2, seed: i32, size: f32| Plant { at: Vec3::new(p.x, land::height(p), p.y), turn: hash(seed, 3, 1, 88) * TAU, size, seed: hash(seed, 4, 1, 88) };
        let forest = &map::SITES[4];
        // поваленные стволы кладём первыми, деревья встанут вокруг
        for (p, id) in cells(forest.at, forest.round, 9.0, 41) {
            if all.len() >= 9 { break }
            let s = 0.85 + 0.35 * hash(id, 5, 1, 88);
            // ложится поперёк склона, чтобы не висеть одним концом
            let lie = |k: i32| {
                let d = Vec2::from_angle(-(k as f32) * 0.3927) * LOG.0 * s;
                let (a, m, b) = (land::height(p - d), land::height(p), land::height(p + d));
                (a - m).abs().max((b - m).abs())
            };
            let k = (0..8).min_by(|a, b| lie(*a).total_cmp(&lie(*b))).unwrap();
            if land::cover(p).forest > 0.8 && land::trail(p) > 5.5 && lie(k) < 0.22 && free(&all, p, LOG.0, 14.0) && land::shade(p) < 0.02 {
                let mut q = stand(p, id, s);
                q.turn = k as f32 * 0.3927;
                q.at.y -= 0.05 + lie(k) * 0.35;
                all.push((Kind::Log, q));
            }
        }
        // сначала самые большие и редкие, остальные заполняют место между ними
        for (tall, (p, id)) in cells(forest.at, forest.round * 1.2, 4.0, 47).map(|c| (true, c)).chain(cells(forest.at, forest.round * 1.35, 2.6, 42).map(|c| (false, c))) {
            let c = land::cover(p);
            // светлые окна в пологе
            let glade = noise(Vec3::new(p.x * 0.075, 5.0, p.y * 0.075), 43);
            let r = |k| hash(id, k, 2, 88);
            if c.forest < 0.25 + 0.5 * r(1) || glade > 0.80 || land::steep(p) > 0.20 || land::shade(p) > 0.05 {
                continue;
            }
            let edge = smooth(0.4, 0.95, c.forest);
            let kind = if tall { Kind::Kapok } else if r(2) < 0.66 { Kind::Slim } else { Kind::Gnarl };
            if tall && (edge < 0.3 || r(4) > 0.55) {
                continue;
            }
            let size = (0.62 + 0.30 * edge) * (0.92 + 0.30 * r(3));
            let foot = girth(kind) * size;
            if land::trail(p) < foot + 1.6 || !free(&all, p, foot, PASS + if tall { 4.2 } else { 0.25 }) {
                continue;
            }
            let mut q = stand(p, id, size);
            // на склоне подошва стоит по нижнему краю
            q.at.y = (0..6).map(|k| land::height(p + Vec2::from_angle(k as f32 * 1.047) * foot * 0.6)).fold(q.at.y, f32::min).max(q.at.y - 0.35);
            all.push((kind, q));
        }
        let swamp = &map::SITES[2];
        for (p, id) in cells(swamp.at, swamp.round * 1.25, 2.2, 44) {
            let (h, c) = (land::height(p) - land::WATER, land::cover(p));
            let r = |k| hash(id, k, 3, 88);
            let grove = noise(Vec3::new(p.x * 0.09, 3.0, p.y * 0.09), 45);
            if c.mud < 0.45 || !(-0.62..0.22).contains(&h) || grove < 0.34 || land::trail(p) < 2.6 || land::shade(p) > 0.05 || land::inland(p) < -26.0 {
                continue;
            }
            let size = 0.72 + 0.62 * r(1);
            if free(&all, p, 0.55 * size, 1.5 + 1.6 * r(2)) {
                all.push((Kind::Mangrove, stand(p, id, size)));
            }
        }
        // плодовые кусты: семейками на опушках, у реки и на лугу
        let mut many = 0;
        for (p, id) in cells(map::MIDDLE, map::REACH, 7.5, 46) {
            if many >= 168 { break }
            let c = land::cover(p);
            let river = land::shore(p);
            let rim = smooth(0.05, 0.3, c.forest) * smooth(0.75, 0.4, c.forest);
            let bank = smooth(3.0, 5.0, river) * smooth(16.0, 9.0, river) * smooth(8.0, 20.0, p.x);
            let chance = (rim * 0.9).max(bank * 0.40).max(c.meadow * 0.16).max(if p.length() < 46.0 { 0.30 } else { 0.05 });
            if land::edge(p) < 8.0 || c.rock > 0.3 || hash(id, 1, 4, 88) > chance {
                continue;
            }
            for k in 0..2 + (hash(id, 2, 4, 88) * 3.0) as i32 {
                let r = |m| hash(id, m, 10 + k, 88);
                let q = p + Vec2::new(r(1) - 0.5, r(2) - 0.5) * 5.5;
                let c = land::cover(q);
                if c.mud + c.clay + c.dune + c.rock + c.mineral > 0.5 || land::shore(q) < 2.4 || land::trail(q) < 1.7 || land::steep(q) > 0.14 || land::shade(q) > 0.05 || crate::landmarks::taken(q) || crate::landmarks::wet(q) || q.distance(map::GIANT) < 9.0 || land::PLACES.iter().any(|c| c.distance(q) < 7.0) {
                    continue;
                }
                if free(&all, q, 0.3, 0.9) {
                    all.push((Kind::Berry, stand(q, id * 7 + k, 0.86 + 0.42 * r(3))));
                    many += 1;
                }
            }
        }
        Woods { all }
    })
}

/// Кусты, на которых зреют плоды: по одному на семейку, остальные ещё молодые. Номер куста это место в этом списке,
/// он один у еды (crates/life), у картинки и у всех игроков.
pub fn orchard() -> &'static [Plant] {
    static O: OnceLock<Vec<Plant>> = OnceLock::new();
    O.get_or_init(|| {
        let mut out: Vec<Plant> = vec![];
        // сперва несколько у начала игры, потом по всей долине
        for (near, many) in [(true, 9), (false, 46)] {
            for p in woods().of(Kind::Berry) {
                let at = Vec2::new(p.at.x, p.at.z);
                if out.len() < many && (!near || at.length() < 46.0) && out.iter().all(|q| q.at.distance(p.at) > if near { 6.5 } else { 11.0 }) {
                    out.push(*p);
                }
            }
        }
        out
    })
}

impl Woods {
    pub fn of(&self, kind: Kind) -> impl Iterator<Item = &Plant> {
        self.all.iter().filter(move |(k, _)| *k == kind).map(|(_, p)| p)
    }
}

/// Метров до ближайшего крупного растения вида из `kinds`, от середины.
pub fn near(p: Vec2, kinds: &[Kind]) -> f32 {
    woods().all.iter().filter(|(k, _)| kinds.contains(k)).map(|(_, q)| Vec2::new(q.at.x, q.at.z).distance(p)).fold(f32::MAX, f32::min)
}

/// До какой высоты твёрдое, м.
const REACH: f32 = 4.4;

/// Твёрдые куски одного растения в его осях при размере `size`.
pub fn solid(kind: Kind, size: f32) -> Vec<(Vec3, Vec3, f32)> {
    let top = REACH / size;
    match kind {
        Kind::Kapok => KAPOK.solid(top),
        Kind::Slim => SLIM.solid(top),
        Kind::Gnarl => GNARL.solid(top),
        Kind::Log => vec![(Vec3::new(-LOG.0 + 0.4, LOG.1 * 0.55, 0.0), Vec3::new(0.0, LOG.1 * 0.55 + 0.03, 0.08), LOG.1 * 1.04), (Vec3::new(0.0, LOG.1 * 0.55 + 0.03, 0.08), Vec3::new(LOG.0 - 0.35, LOG.1 * 0.55, 0.0), LOG.1 * 0.85)],
        Kind::Mangrove => {
            let mut v = MANGROVE.solid(top);
            v[0].0 = MANGROVE.mid(0.04);
            if size > 1.05 {
                // у толстых клубок корней твёрдый целиком: между отдельными дугами зверь застревал бы, как в клетке
                v.push((Vec3::NEG_Y * 0.4, MANGROVE.mid(0.16), 0.52));
            } else {
                // тонкие дуги не держат, только сам ствол
                v[0].0 = Vec3::NEG_Y * 0.3;
            }
            v
        }
        _ => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BIG: [Kind; 5] = [Kind::Kapok, Kind::Slim, Kind::Gnarl, Kind::Log, Kind::Mangrove];

    /// Лицевая сторона по часовой стрелке, числа конечные, дальние сетки дешевле ближних.
    #[test]
    fn meshes_face_outward_and_get_cheaper() {
        let mut all: Vec<(String, [Grown; 3])> = land::KINDS.iter().filter(|k| mesh(**k, 0).is_some()).map(|k| (format!("{k:?}"), [0, 1, 2].map(|l| mesh(*k, l).unwrap()))).collect();
        all.push(("Великан".into(), [0, 1, 2].map(giant)));
        for (name, m) in &all {
            println!("{name}: {:?}", m.each_ref().map(|g| g.index.len() / 3));
            assert!(m[0].index.len() > m[1].index.len() && m[1].index.len() > m[2].index.len(), "{name}");
            for g in m {
                assert!(g.pos.iter().chain(&g.normal).all(|v| v.is_finite()), "{name}");
                assert!(g.pos.len() == g.uv.len() && g.pos.len() == g.tint.len() && g.pos.len() == g.normal.len());
                let (mut good, mut bad) = (0, 0);
                for t in g.index.chunks(3) {
                    let v = |i: usize| g.pos[t[i] as usize];
                    let n = (v(2) - v(0)).cross(v(1) - v(0));
                    if g.tint[t[0] as usize][2] * 15.0 != SPRAY && n.length() > 1e-7 {
                        if n.dot(g.normal[t[0] as usize]) > 0.0 { good += 1 } else { bad += 1 }
                    }
                }
                assert!(bad * 12 <= good, "{name} вывернут: {bad} против {good}");
            }
        }
    }

    #[test]
    fn a_beast_walks_between_trunks() {
        let w = &woods().all;
        for (i, (k, p)) in w.iter().enumerate() {
            if *k == Kind::Berry { continue }
            for (l, q) in &w[..i] {
                if *l == Kind::Berry { continue }
                let gap = Vec2::new(p.at.x - q.at.x, p.at.z - q.at.z).length() - girth(*k) * p.size - girth(*l) * q.size;
                assert!(gap >= 1.5, "{k:?} и {l:?}: {gap}");
            }
            assert!(land::trail(Vec2::new(p.at.x, p.at.z)) > 1.5, "{k:?} на тропе");
        }
        let count = |k| w.iter().filter(|q| q.0 == k).count();
        let n: Vec<_> = BIG.iter().map(|k| (*k, count(*k))).collect();
        println!("{n:?} кустов {}", count(Kind::Berry));
        assert!(BIG.iter().all(|k| count(*k) >= 6) && (100..=200).contains(&count(Kind::Berry)));
        println!("с плодами {}", orchard().len());
        assert!((36..=46).contains(&orchard().len()) && orchard().iter().filter(|p| p.at.length() < 47.0).count() >= 5);
    }

    /// Твёрдый ствол не расходится с корой.
    #[test]
    fn stems_are_solid_where_drawn() {
        for (kind, s) in [(Kind::Kapok, &KAPOK), (Kind::Slim, &SLIM), (Kind::Gnarl, &GNARL)] {
            let mut g = Grown::new(0);
            g.stem(&Stem { fins: 0, ..*s }, 22, 20, 0.0);
            let hard = solid(kind, 1.0);
            for v in g.pos.iter().filter(|v| v.y > 0.8 && v.y < REACH - 0.1) {
                let off = hard[..4].iter().map(|(a, b, r)| {
                    let t = ((*v - *a).dot(*b - *a) / (*b - *a).length_squared()).clamp(0.0, 1.0);
                    v.distance(a.lerp(*b, t)) - r
                }).fold(f32::MAX, f32::min);
                assert!(off.abs() < 0.17, "{kind:?}: кора в {off} от твёрдого");
            }
        }
    }

    #[test]
    fn fruit_hangs_on_the_bush() {
        assert_eq!(fruit_spots().len(), FRUITS);
        assert!(fruit_spots().iter().all(|p| p.y > 0.25 && p.y < 1.6 && p.length() < 1.9));
    }
}
