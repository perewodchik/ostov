//! Тонкое и слоистое, что растёт из кожи: перья, пряди гривы, панцирь, хвостовые веера и перья крыла.
//! Перо и прядь это узкий лист вдоль линии. Он ничего не весит и держится целиком за то место, откуда вырос.
use crate::form::{Hard, Part, smooth};
use crate::lump::{Lump, Seat};
use crate::surprise::Dice;
use glam::{Mat3, Quat, Vec3};
use rayon::prelude::*;
use std::f32::consts::{PI, TAU};

/// Виды твёрдых деталей: щиток панциря, пояс брони, перо и прядь волос.
pub const SHELL: f32 = 2.25;
/// Шип на панцире: красится как обычный, но полый, иначе панцирь весил бы в полтора раза больше.
pub const SPINE: f32 = 2.06;
pub const BAND: f32 = 2.40;
pub const FEATHER: f32 = 3.25;
pub const HAIR: f32 = 3.40;

/// Точка кожи, нормаль и направление к хвосту. Просим место вдоль тела и поворот вокруг него от своего направления.
pub type Hug<'a> = dyn Fn(f32, f32) -> Option<(Vec3, Vec3, Vec3)> + Sync + 'a;

fn curve(path: &[Vec3], t: f32) -> Vec3 {
    let n = path.len() - 1;
    let x = (t * n as f32).min(n as f32 - 1e-4).max(0.0);
    let (i, f) = (x as i32, x.fract());
    let g = |k: i32| path[k.clamp(0, n as i32) as usize];
    spline([g(i - 1), g(i), g(i + 1), g(i + 2)], f)
}

fn spline(p: [Vec3; 4], f: f32) -> Vec3 {
    let [a, b, c, d] = p;
    0.5 * (2.0 * b + (c - a) * f + (2.0 * a - 5.0 * b + 4.0 * c - d) * f * f + (3.0 * b - a - 3.0 * c + d) * f * f * f)
}

impl Hard {
    /// Лист вдоль ломаной `path`. `face`: куда смотрит лицевая сторона, `wide`: полуширина. Перо закруглено, прядь сходит на нет.
    pub fn plume(&mut self, path: &[Vec3], wide: f32, face: Vec3, kind: f32, seed: f32) {
        let steps = if kind == HAIR { 6 } else { 9 };
        let base = self.pos.len() as u32;
        for j in 0..=steps {
            let t = j as f32 / steps as f32;
            let c = curve(path, t);
            let d = (curve(path, (t + 0.05).min(1.0)) - curve(path, (t - 0.05).max(0.0))).normalize_or(Vec3::Y);
            let side = d.cross(face).normalize_or(d.any_orthonormal_vector());
            let up = side.cross(d);
            let w = wide * if kind == HAIR { (0.55 + 0.45 * smooth(0.0, 0.3, t)) * (1.0 - t).powf(0.6) + 0.02 } else {
                // стержень у корня голый, дальше опахало, к концу оно закругляется
                (0.16 + 0.84 * smooth(0.02, 0.30, t)) * (1.0 - ((t - 0.62) / 0.38).max(0.0).powi(2)).max(0.0).sqrt() + 0.01
            };
            for (k, x) in [-1.0f32, 0.0, 1.0].into_iter().enumerate() {
                // чуть желобком: плоский лист на свету мёртвый
                self.pos.push(c + side * w * x - up * w * 0.22 * x * x);
                self.normal.push((up + side * x * 0.42).normalize_or(up));
                self.uv.push([t, k as f32 * 0.5]);
                self.kind.push(kind);
                self.seed.push(seed);
            }
        }
        for j in 0..steps as u32 {
            for i in 0..2 {
                let q = base + j * 3 + i;
                self.index.extend([q, q + 3, q + 1, q + 1, q + 3, q + 4]);
            }
        }
    }
}

impl Lump {
    /// Все новые точки держатся за место `root`.
    fn rooted(&mut self, root: Vec3) {
        self.roots.resize(self.hard.pos.len(), root);
    }

    /// Перья или грива вдоль хребта: одно место ряда. `h`: длина, `f`: доля вдоль ряда.
    pub(crate) fn along_spine(&mut self, hair: bool, p: Vec3, n: Vec3, back: Vec3, h: f32, dice: &mut Dice) {
        let side = back.cross(n).normalize_or(Vec3::X);
        if hair {
            for k in 0..14 {
                // пряди расходятся на обе стороны и свисают
                let s = if k % 2 == 0 { 1.0 } else { -1.0 } * dice.range(0.05, 1.0);
                let root = p + side * s * h * 0.06 + back * dice.range(-0.5, 0.5) * h * 0.2 - n * h * 0.03;
                let l = h * dice.range(0.75, 1.15);
                let a = (n * 0.75 + side * s * 0.8 + back * 0.35).normalize();
                let b = (n * 0.2 + side * s * 1.1 + back * 0.6 - Vec3::Y * 0.3).normalize();
                let c = (side * s * 0.35 + back * 0.5 - Vec3::Y * 1.1).normalize();
                let q = root + a * l * 0.34;
                let r = q + b * l * 0.33;
                self.hard.plume(&[root, q, r, r + c * l * 0.36], h * 0.042, (n + side * s * 0.8).normalize(), HAIR, dice.range(0.0, 1.0));
                self.rooted(p);
            }
        } else {
            for k in 0..5 {
                let s = (k as f32 - 2.0) * 0.5 + dice.range(-0.08, 0.08);
                let l = h * (1.0 - 0.16 * s.abs()) * dice.range(0.92, 1.06);
                let a = (n + side * s * 0.75 + back * 0.55).normalize();
                let b = (n * 0.55 + side * s * 0.6 + back * 1.0).normalize();
                let root = p - n * h * 0.05 + side * s * h * 0.04;
                self.hard.plume(&[root, root + a * l * 0.5, root + a * l * 0.5 + b * l * 0.5], h * 0.135, (back + side * s * 0.6 - n * 0.2).normalize(), FEATHER, dice.range(0.0, 0.45));
                self.rooted(p);
            }
        }
    }

    /// Кольцо вокруг шеи: львиная грива или воротник из перьев. `wide`: сколько рядов, `thick`: как густо.
    pub(crate) fn ruff(&mut self, z: f32, hair: bool, u: f32, t: [f32; 4], hug: &Hug, span: (f32, f32)) {
        let rows = 4 + (t[0] * 4.0).round() as usize;
        let round = ((if hair { 46.0 } else { 17.0 }) * 1.7f32.powf(2.0 * t[1] - 1.0)) as usize;
        let half = 0.25 + 0.55 * t[0];
        let spots: Vec<(usize, usize)> = (0..rows).flat_map(|i| (0..round).map(move |j| (i, j))).collect();
        let found: Vec<_> = spots.par_iter().map(|(i, j)| {
            let f = *i as f32 / (rows - 1) as f32;
            let a = TAU * (*j as f32 + 0.5 * (i % 2) as f32) / round as f32;
            hug((u + (f - 0.5) * 2.0 * half).clamp(span.0, span.1), a).map(|q| (f, q))
        }).collect();
        let mut dice = Dice::new(77);
        for (f, (p, n, back)) in found.into_iter().flatten() {
            // передние пряди короче и торчат круче: грива обрамляет морду, а не лежит на глазах
            let l = z * (0.62 + 0.38 * f) * dice.range(0.85, 1.12);
            let out = 1.0 - 0.45 * f;
            let wild = Vec3::new(dice.range(-1.0, 1.0), dice.range(-1.0, 1.0), dice.range(-1.0, 1.0)) * if hair { 0.20 } else { 0.06 };
            let a = (n * out + back * 0.75 + wild).normalize();
            let b = (n * 0.35 * out + back * 0.9 - Vec3::Y * if hair { 0.55 } else { 0.10 } + wild).normalize();
            let c = (n * 0.05 + back * 0.7 - Vec3::Y * if hair { 0.95 } else { 0.18 } + wild).normalize();
            let root = p - n * 0.05 * z;
            let q = root + a * l * 0.36;
            let r = q + b * l * 0.34;
            self.hard.plume(&[root, q, r, r + c * l * 0.32], z * if hair { 0.040 } else { 0.16 }, n, if hair { HAIR } else { FEATHER }, dice.range(0.0, if hair { 1.0 } else { 0.45 }));
            self.rooted(p);
        }
    }

    /// Панцирь: купол повторяет спину под собой. `bands`: из поясов, как у броненосца, иначе из щитков.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn shell(&mut self, high: f32, bands: bool, spikes: bool, u: f32, t: [f32; 4], hug: &Hug, span: (f32, f32)) {
        const A: usize = 14;
        const B: usize = 12;
        let half = (span.1 - span.0) * (0.10 + 0.34 * t[0]);
        let (u0, u1) = ((u - half).max(span.0), (u + half).min(span.1));
        let wrap = 1.05 + 1.0 * t[1];
        let base: Vec<_> = (0..(A + 1) * (B + 1)).into_par_iter().map(|k| {
            let (i, j) = (k / (B + 1), k % (B + 1));
            hug(u0 + (u1 - u0) * i as f32 / A as f32, wrap * (j as f32 / B as f32 * 2.0 - 1.0))
        }).collect();
        let Some(base) = base.into_iter().collect::<Option<Vec<_>>>() else { return };
        let (na, nb) = (if bands { 72 } else { 44 }, 36);
        let get = |i: i32, j: i32| base[i.clamp(0, A as i32) as usize * (B + 1) + j.clamp(0, B as i32) as usize];
        let smoothed = |a: f32, b: f32, pick: &dyn Fn((Vec3, Vec3, Vec3)) -> Vec3| {
            let (x, y) = ((a * A as f32).min(A as f32 - 1e-4), (b * B as f32).min(B as f32 - 1e-4));
            let (i, j) = (x as i32, y as i32);
            spline([-1, 0, 1, 2].map(|di| spline([-1, 0, 1, 2].map(|dj| pick(get(i + di, j + dj))), y.fract())), x.fract())
        };
        let belts = (3.0 + 7.0 * t[0]).round();
        for i in 0..=na {
            for j in 0..=nb {
                let (a, b) = (i as f32 / na as f32, j as f32 / nb as f32);
                // край загнут под себя и уходит в кожу
                let rim = i == 0 || j == 0 || i == na || j == nb;
                let (x, y) = (2.0 * a - 1.0, 2.0 * b - 1.0);
                // углы скруглены: сетка квадратная, а панцирь овальный
                let (x, y) = (x * (1.0 - 0.22 * y * y), y * (1.0 - 0.22 * x * x));
                let (a2, b2) = (x * 0.5 + 0.5, y * 0.5 + 0.5);
                let (p, n) = (smoothed(a2, b2, &|q| q.0), smoothed(a2, b2, &|q| q.1).normalize_or(Vec3::Y));
                let dome = ((1.0 - x.powi(4)) * (1.0 - y.powi(4))).max(0.0).sqrt();
                let mut up = high * if bands { 0.40 + 0.25 * dome } else { 0.30 + 0.70 * dome };
                if bands { up += high * 0.30 * (a2 * belts).fract().powi(2) }
                if rim { up = -0.5 * high }
                self.hard.pos.push(p + n * up);
                self.hard.uv.push([a2, b2]);
                self.hard.kind.push(if bands { BAND } else { SHELL });
                self.hard.seed.push(if bands { belts / 16.0 } else { ((u1 - u0) / 12.0).clamp(0.0, 1.0) });
                self.roots.push(p);
            }
        }
        let w = nb as u32 + 1;
        let from = self.hard.index.len();
        for i in 0..na as u32 {
            for j in 0..nb as u32 {
                let q = i * w + j;
                self.hard.index.extend([q, q + w, q + 1, q + 1, q + w, q + w + 1]);
            }
        }
        let mut normal = vec![Vec3::ZERO; self.hard.pos.len()];
        for t in self.hard.index[from..].chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|k| self.hard.pos[k as usize]);
            let f = (b - a).cross(c - a);
            for k in t { normal[*k as usize] += f; }
        }
        // нормаль всегда наружу, а обход треугольников, как у остальных деталей, обратный
        let inside = normal[na / 2 * (nb + 1) + nb / 2].dot(get(A as i32 / 2, B as i32 / 2).1) < 0.0;
        if !inside { self.hard.index[from..].chunks_mut(3).for_each(|t| t.swap(1, 2)) }
        self.hard.normal = normal.into_iter().map(|n| (if inside { -n } else { n }).normalize_or(Vec3::Y)).collect();
        if spikes {
            // шипы рядами: по хребту самые высокие, к краям мельче и ложатся наружу
            for (row, y) in [0.0f32, 0.42, -0.42, 0.76, -0.76].into_iter().enumerate() {
                let n = [5, 4, 4, 3, 3][row];
                for i in 0..n {
                    let x = (i as f32 - (n - 1) as f32 * 0.5) * [0.36, 0.40, 0.40, 0.46, 0.46][row];
                    let (a2, b2) = (x * 0.5 + 0.5, y * 0.5 + 0.5);
                    let (p, n0, back) = (smoothed(a2, b2, &|q| q.0), smoothed(a2, b2, &|q| q.1).normalize_or(Vec3::Y), smoothed(a2, b2, &|q| q.2).normalize_or(Vec3::NEG_Z));
                    let dome = ((1.0 - x.powi(4)) * (1.0 - y.powi(4))).max(0.0).sqrt();
                    let p = p + n0 * high * (0.30 + 0.70 * dome);
                    let h = high * 3.2 * (1.0 - 0.35 * y.abs()) * (1.0 - 0.30 * x.abs());
                    let w = h * 0.24;
                    self.hard.tube(&[p - n0 * w * 0.7, p + n0 * h * 0.40 + back * h * 0.06, p + n0 * h * 0.78 + back * h * 0.18, p + n0 * h + back * h * 0.32], &[w, w * 0.66, w * 0.30, 0.001], back.cross(n0), 0.92, SPINE);
                    self.roots.resize(self.hard.pos.len(), p);
                }
            }
        }
        // под панцирем шерсть не растёт: она торчала бы сквозь него
        self.under = base.iter().map(|q| q.0).collect();
        self.under_r = 0.75 * (0..A).map(|i| get(i as i32, B as i32 / 2).0.distance(get(i as i32 + 1, B as i32 / 2).0)).fold(0.0, f32::max)
            .max((0..B).map(|j| get(A as i32 / 2, j as i32).0.distance(get(A as i32 / 2, j as i32 + 1).0)).fold(0.0, f32::max));
    }

    /// Пучок из одного места: 0 веер, 1 длинные ленты, 2 кисточка, 3 хохолок, 4 корона.
    pub(crate) fn fan(&mut self, z: f32, kind: u8, s: Seat, t: [f32; 4]) {
        let mut dice = Dice::new(41 + kind as u64);
        let (a, up, side) = (s.axis, s.up, s.side);
        let open = 2.2f32.powf(2.0 * t[0] - 1.0);
        let more = 1.7f32.powf(2.0 * t[1] - 1.0);
        match kind {
            0 => {
                // два слоя: длинные перья с глазками и короткие поверх корней
                for (layer, n, long) in [(0, 13.0, 1.0f32), (1, 9.0, 0.52)] {
                    let n = (n * more).round().max(3.0) as usize;
                    for i in 0..n {
                        let f = i as f32 / (n - 1) as f32 * 2.0 - 1.0;
                        let turn = f * (0.85 * open).min(1.5);
                        let d = (a * turn.cos() + side * turn.sin() + up * (0.62 + 0.10 * layer as f32)).normalize();
                        let l = z * long * (1.0 - 0.16 * f * f) * dice.range(0.96, 1.03);
                        let root = s.p - a * z * 0.03 + side * f * z * 0.05;
                        let end = root + d * l;
                        self.hard.plume(&[root, root + d * l * 0.5 + up * l * 0.05, end - Vec3::Y * l * 0.04], z * 0.085 * long.sqrt(), up + a * -0.1 + side * 0.02 * i as f32, FEATHER, 0.5 + 0.5 * (1.0 - layer as f32) * dice.range(0.9, 1.0) - 0.45 * layer as f32);
                    }
                }
            }
            1 => {
                let n = (3.0 * more).round().clamp(2.0, 5.0) as usize;
                for i in 0..n {
                    let f = i as f32 / (n - 1) as f32 * 2.0 - 1.0;
                    let turn = f * 0.30 * open;
                    let d = (a * turn.cos() + side * turn.sin() + up * 0.25).normalize();
                    let l = z * (1.0 - 0.15 * f.abs());
                    let root = s.p - a * z * 0.02;
                    let q = root + d * l * 0.40;
                    let r = q + (d - Vec3::Y * 0.55).normalize() * l * 0.35;
                    self.hard.plume(&[root, q, r, r + (d + Vec3::Y * 0.35 + side * f * 0.4).normalize() * l * 0.28], z * 0.042, up, FEATHER, dice.range(0.0, 0.45));
                }
            }
            2 => {
                let n = (46.0 * more) as usize;
                for _ in 0..n {
                    let (w, k) = (dice.range(0.0, TAU), dice.range(0.1, 1.0f32).sqrt());
                    let o = side * w.cos() + up * w.sin();
                    let l = z * dice.range(0.75, 1.1);
                    let root = s.p + o * k * z * 0.05 - a * z * 0.04;
                    let q = root + (a + o * k * 0.75 * open).normalize() * l * 0.38;
                    let r = q + (a + o * k * 0.20 * open - Vec3::Y * 0.25).normalize() * l * 0.32;
                    self.hard.plume(&[root, q, r, r + (a - o * k * 0.35 - Vec3::Y * 0.5).normalize() * l * 0.32], z * 0.050, o, HAIR, dice.range(0.0, 1.0));
                }
            }
            4 => {
                // корона: голые стебли веером поперёк головы, на каждом круглое перо с глазком
                let n = ((8.0 * more).round().max(3.0) as usize) | 1;
                for i in 0..n {
                    let f = i as f32 / (n - 1) as f32 * 2.0 - 1.0;
                    let turn = f * (0.92 * open).min(1.5);
                    let d = (a * turn.cos() + side * turn.sin()).normalize();
                    let l = z * (1.0 - 0.14 * f * f) * if i % 2 == 0 { 1.0 } else { 0.82 };
                    let root = s.p - a * z * 0.05 + side * f * z * 0.045;
                    let top = root + d * l * 0.74 - s.fwd * l * 0.05;
                    self.hard.plume(&[root, root + d * l * 0.38, top + d * l * 0.03], z * 0.016, s.fwd, FEATHER, 0.2);
                    // перо лицом вперёд и чуть назад кончиком
                    let low = top - d * l * 0.05;
                    self.hard.plume(&[low, low + d * l * 0.15, low + d * l * 0.29 - s.fwd * l * 0.03], z * 0.105, s.fwd, FEATHER, 0.98);
                }
            }
            _ => {
                let back = -s.fwd;
                let n = (7.0 * more).round().max(3.0) as usize;
                for i in 0..n {
                    let f = i as f32 / (n - 1) as f32;
                    let turn = -0.25 * open + f * 1.15 * open.min(1.4);
                    let lean = side * 0.16 * if i % 2 == 0 { 1.0 } else { -1.0 };
                    let d = (a * turn.cos() + back * turn.sin() + lean).normalize();
                    let l = z * (1.0 - 0.35 * f) * dice.range(0.94, 1.04);
                    let root = s.p - a * z * 0.05 + back * f * z * 0.16;
                    self.hard.plume(&[root, root + d * l * 0.5, root + d * l * 0.92 + back * l * 0.22], z * 0.085, side, FEATHER, dice.range(0.0, 0.45));
                }
            }
        }
        self.rooted(s.p);
        // мясистый корешок, из которого всё растёт: за него часть и болтается
        // большому хвосту толстый корешок не нужен: он весил бы килограммы
        let r = (z * 0.055).min(0.030);
        self.parts.push(Part::cone(s.p - a * r, s.p + a * r * 1.8, r, r * 0.65, 0.0));
        (self.k, self.fine) = (r, 0.6);
    }

    /// Китовый хвост: две широкие лопасти лежат плашмя.
    pub(crate) fn fluke(&mut self, z: f32, s: Seat, t: [f32; 4]) {
        let l = z * 1.6f32.powf(2.0 * t[0] - 1.0);
        let thin = (z * 0.045).max(0.0065);
        for x in [-1.0f32, 1.0] {
            let side = s.side * x;
            let at = |out: f32, back: f32| s.p + side * out * l + s.axis * back * z;
            let line = [(at(0.0, -0.06), 0.17), (at(0.24, 0.16), 0.20), (at(0.50, 0.36), 0.14), (at(0.74, 0.60), 0.045)];
            for w in line.windows(2) {
                let flat = thin / (z * w[0].1);
                self.parts.push(Part::cone(w[0].0, w[1].0, z * w[0].1, z * w[1].1, z * 0.10).flat(s.up, flat.clamp(0.18, 1.0)));
            }
        }
        self.parts.push(Part::ball(s.p + s.axis * z * 0.02, Mat3::from_cols(s.side, s.up, s.axis), Vec3::new(z * 0.13, z * 0.10, z * 0.20), z * 0.10));
        (self.k, self.fine) = (z * 0.12, (0.8 * thin).clamp(0.0055, 0.011));
    }

    /// Насколько точка кожи укрыта панцирем: 0 открыта, 1 под ним.
    pub fn covered(&self, p: Vec3) -> f32 {
        if self.under.is_empty() { return 0.0 }
        let d = self.under.iter().map(|q| q.distance_squared(p)).fold(f32::MAX, f32::min).sqrt();
        smooth(1.25 * self.under_r, 0.8 * self.under_r, d)
    }
}

/// Перья крыла: рулевые вдоль всей руки и два слоя коротких поверх. Отдаёт лист и корень каждой точки.
/// `spar`: место вдоль руки от тела до кончика пальца, `long`: длина руки, `wrist`: где на ней кисть.
pub(crate) fn wing_feathers(spar: &dyn Fn(f32) -> Vec3, start: f32, wrist: f32, long: f32, side: Vec3) -> (Hard, Vec<Vec3>) {
    let (mut h, mut roots) = (Hard::default(), vec![]);
    let mut dice = Dice::new(5);
    let tip = (spar(1.0) - spar(wrist)).normalize_or(side);
    for (layer, n, k, width) in [(0, 26usize, 1.0f32, 0.052f32), (1, 26, 0.56, 0.044), (2, 22, 0.30, 0.036)] {
        for i in 0..n {
            let f = i as f32 / (n - 1) as f32;
            let at = start + (1.0 - start) * f * if layer == 0 { 1.0 } else { 0.95 };
            let root = spar(at);
            // к кончику перья длиннее и смотрят наружу: получаются пальцы, как у орла
            let hand = smooth(wrist - 0.12, 1.0, at);
            let d = (-Vec3::Z * (1.0 - 0.80 * hand) + tip * (0.12 + 1.05 * hand) + side * 0.10).normalize();
            let l = long * k * (0.42 + 0.10 * (PI * hand).sin() + 0.05 * hand) * dice.range(0.97, 1.03);
            let up = Vec3::Y * (0.004 + 0.006 * layer as f32 + 0.0012 * (i % 4) as f32);
            let a = root - d * 0.02 * long + up;
            let bow = Vec3::Y * l * if layer == 0 { 0.05 } else { 0.03 };
            h.plume(&[a, a + d * l * 0.5 + bow, a + (d - Vec3::Z * 0.10).normalize() * l], long * width * (1.0 - 0.18 * hand), Vec3::Y + tip * 0.10, FEATHER, [0.05, 0.25, 0.42][layer] + dice.range(0.0, 0.06));
            roots.resize(h.pos.len(), root);
        }
    }
    (h, roots)
}

/// Поворот направления вокруг тела: «вбок, вверх, вперёд» в осях основы.
pub(crate) fn around(dir: Vec3, a: f32) -> Vec3 {
    Quat::from_rotation_z(-a) * dir
}
