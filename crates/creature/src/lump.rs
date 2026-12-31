//! Всё, что лепится на поверхность и не рот и не нога: глаза, уши, рога, шипы, плавники, хоботы.
//! Каждая часть строится для правой стороны, левую даёт отражение.
use crate::design::{Family, Pupil};
use crate::form::{Form, Hard, Part, smax, smin, smooth};
use crate::plan::Piece;
use crate::plume::{HAIR, Hug};
use crate::surprise::Dice;
use rayon::prelude::*;
use glam::{Mat3, Quat, Vec3};
use std::f32::consts::TAU;

/// Место на поверхности с готовыми осями: куда растёт, верх и бок.
#[derive(Clone, Copy, Debug)]
pub struct Seat {
    pub p: Vec3,
    pub n: Vec3,
    pub axis: Vec3,
    pub up: Vec3,
    pub side: Vec3,
    /// Вперёд вдоль поверхности.
    pub fwd: Vec3,
    pub spin: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Eye {
    pub c: Vec3,
    pub r: f32,
    pub look: Vec3,
    pub along: Vec3,
    pub up: Vec3,
    pub pupil: Pupil,
    pub tint: [u8; 3],
    top: f32,
    low: f32,
}

#[derive(Default)]
pub struct Lump {
    pub parts: Vec<Part>,
    cut: Vec<Part>,
    cut_k: f32,
    /// Дно ушной раковины: ось от корня к кончику, полуширина у обоих концов и куда раковина смотрит.
    bowl: Option<(Vec3, Vec3, f32, f32, Vec3)>,
    pub eye: Option<Eye>,
    pub hard: Hard,
    /// Мягкость стыка с телом, м.
    pub k: f32,
    pub thin: bool,
    pub axis: Vec3,
    pub centre: Vec3,
    pub reach: f32,
    /// Во сколько раз мельче нужна сетка. Ноль: хватит обычной.
    pub fine: f32,
    /// Нижняя половина клюва: с какой вершины `hard` она начинается, где её сустав и ось.
    pub jaw: Option<(usize, Vec3, Vec3)>,
    /// Откуда растёт каждая точка `hard`: перо держится целиком за корень. Пусто: деталь держится за себя.
    pub roots: Vec<Vec3>,
    /// Кожа под панцирем и шаг между этими точками.
    pub(crate) under: Vec<Vec3>,
    pub(crate) under_r: f32,
}

/// Приметы кожи на этой части.
#[derive(Clone, Copy, Debug, Default)]
pub struct Mark {
    pub bare: f32,
    pub wet: f32,
    pub thin: f32,
    pub cup: f32,
}

impl Eye {
    /// Просвет век в долях радиуса: минус внутри щели. Ещё глубина и расстояние до центра.
    fn gap(&self, p: Vec3) -> (f32, f32, f32) {
        let q = (p - self.c) / self.r;
        let (a, h, v) = (q.dot(self.look), q.dot(self.along), q.dot(self.up));
        // внутренний угол глаза ниже наружного, верхнее веко круглее нижнего
        let v = v + 0.10 * h;
        let arch = (1.0 - (h / 1.02).powi(2)).max(-0.5);
        let almond = (v - self.top * arch).max(-self.low * arch - v);
        // распахнутый глаз круглый, без уголков
        let round = h.hypot(v) - 0.93;
        let k = smooth(0.70, 1.05, self.top);
        (almond + (round - almond) * k, a, q.length())
    }
}

impl Lump {
    /// `surf`: точка, нормаль и направление к хвосту у места `u`, повёрнутого вокруг тела на угол: для рядов, грив и панцирей.
    pub fn new(piece: &Piece, s: Seat, surf: &Hug, span: (f32, f32)) -> Lump {
        let mut l = Lump { axis: s.axis, ..Default::default() };
        let z = piece.size;
        let t = piece.tune;
        // тонкость 0,5 это облик как на лотке
        let vary = |t: f32, by: f32| by.powf(2.0 * t - 1.0);
        match piece.design().family {
            Family::Eye { pupil, top, low, out, stalk, brow } => l.eye(z, s, pupil, top * vary(t[0], 1.9), low * vary(t[0], 1.5), out, stalk * vary(t[1], 1.8), brow * vary(t[2], 2.2), piece.tint),
            Family::Ear { wide, tip, bowl, tuft, .. } => l.ear(z, s, (wide * vary(t[0], 1.6)).min(1.4), tip, bowl, tuft),
            Family::Horn { curl, thick, flat, prongs } => l.horn(z, s, curl + (t[0] - 0.5) * 4.0, thick * vary(t[1], 1.7), flat, prongs),
            Family::Trunk { curl, taper } => l.trunk(z, s, curl + (t[0] - 0.5) * 3.0, taper, vary(t[1], 1.6)),
            Family::Beak { long, hook, deep, spoon } => l.beak(z, s, long * vary(t[0], 1.5), hook, deep * vary(t[1], 1.4), spoon),
            Family::Row { kind } => l.row(z, kind, piece.u, t, surf, span),
            Family::Fin { long, rays } => l.fin(z, s, long * vary(t[0], 1.6), rays),
            Family::Ruff { hair } => l.ruff(z, hair, piece.u, t, surf, span),
            Family::Shell { bands, spikes } => l.shell(z, bands, spikes, piece.u, t, surf, span),
            Family::Fan { kind } => l.fan(z, kind, s, t),
            Family::Fluke => l.fluke(z, s, t),
            Family::Club => l.club(z, s),
            Family::Sting => l.sting(z, s),
            _ => {}
        }
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for p in &l.parts {
            lo = lo.min(p.centre - p.reach);
            hi = hi.max(p.centre + p.reach);
        }
        if let Some(e) = &l.eye {
            lo = lo.min(e.c - e.r * 1.4);
            hi = hi.max(e.c + e.r * 1.4);
        }
        if lo.x <= hi.x {
            l.centre = (lo + hi) * 0.5;
            l.reach = l.parts.iter().map(|p| p.centre.distance(l.centre) + p.reach).fold(l.eye.map_or(0.0, |e| e.c.distance(l.centre) + e.r * 1.4), f32::max);
        } else {
            l.centre = s.p;
        }
        l
    }

    #[allow(clippy::too_many_arguments)]
    fn eye(&mut self, r: f32, s: Seat, pupil: Pupil, top: f32, low: f32, out: f32, stalk: f32, brow: f32, tint: [u8; 3]) {
        let mut c = s.p + s.axis * r * (out - 1.0);
        let (mut look, mut up) = (s.axis, s.up);
        if stalk > 0.0 {
            // стебель растёт от тела, а сам глаз поворачивается вперёд
            c = s.p + s.axis * r * stalk;
            look = (s.axis * 0.55 + Vec3::Z * 0.8 + Vec3::X * 0.25).normalize();
            up = (s.up - look * s.up.dot(look)).normalize_or(look.any_orthonormal_vector());
            self.parts.push(Part::cone(s.p - s.axis * r * 0.3, c - look * r * 0.45, r * 0.62, r * 0.50, r * 0.8));
        } else if out > 0.8 {
            // выпученный: под глазом бугор
            self.parts.push(Part::ball(c - look * r * 0.30, Mat3::IDENTITY, Vec3::splat(r * 1.05), r * 0.9));
        }
        let along = {
            // к носу: вперёд вдоль поверхности
            let f = Vec3::Z - look * look.z;
            let f = f - up * f.dot(up);
            f.normalize_or(up.cross(look))
        };
        if brow > 0.05 {
            let b = brow.min(1.4);
            let h = c + up * r * 1.02 + look * r * 0.30;
            self.parts.push(Part::cone(h - along * r * 1.1 - up * r * 0.12 - look * r * 0.25, h + along * r * 1.0 - up * r * (0.20 - 0.1 * b) - look * r * 0.10, r * (0.14 + 0.38 * b), r * (0.12 + 0.28 * b), r * 1.3));
        }
        self.k = r * 1.0;
        self.fine = 0.36;
        self.eye = Some(Eye { c, r, look, along, up, pupil, tint, top, low });
    }

    fn ear(&mut self, len: f32, s: Seat, wide: f32, tip: f32, bowl: f32, tuft: bool) {
        let dir = s.axis;
        // раковина смотрит вперёд и вбок
        let face = (Vec3::Z * 0.85 + Vec3::X * 0.75 - Vec3::Y * 0.1).normalize();
        let face = (face - dir * face.dot(dir)).normalize_or(s.side);
        let turn = Quat::from_axis_angle(dir, s.spin);
        let face = turn * face;
        let wide = len * wide;
        let bend = -Vec3::Z * len * 0.06;
        // тоньше шести миллиметров ухо рассыпается на ступеньки
        let thin = (0.0065 / (wide * 0.5)).clamp(0.22, 0.6);
        let base = s.p;
        self.parts.push(Part::cone(base - dir * 0.04 * len, base + dir * len * 0.42, wide * 0.34, wide * 0.56, 0.0).flat(face, thin));
        self.parts.push(Part::cone(base + dir * len * 0.42, base + dir * len * (1.0 - tip * wide / len * 0.5) + bend, wide * 0.56, (wide * tip).max(0.0062 / thin), wide * 0.18).flat(face, thin));
        if bowl > 0.0 {
            // у широкого уха и раковина широкая, иначе внутри него лежит узкая пилюля
            let bowl = bowl * (1.0 + 0.55 * smooth(0.6, 1.1, wide / len));
            self.bowl = Some((base + dir * len * 0.05, base + dir * len * 0.70, wide * 0.36 * bowl, wide * (0.20 + 0.3 * tip) * bowl, face));
            let b = Part::cone(base + dir * len * 0.16 + face * wide * (0.12 + 0.25 * thin), base + dir * len * 0.70 + face * wide * (0.10 + 0.25 * thin) + bend, wide * 0.36 * bowl, wide * (0.20 + 0.3 * tip) * bowl, 0.0).flat(face, 0.36);
            self.cut.push(b);
            self.cut_k = 0.03 * len;
        }
        if tuft {
            // кисть на кончике, как у рыси, только свисает вместе с ухом
            let root = base + dir * len * 0.93 + bend;
            let across = dir.cross(face);
            let mut dice = Dice::new(61);
            for _ in 0..30 {
                let (x, y) = (dice.range(-1.0, 1.0), dice.range(-1.0, 1.0));
                let o = across * x + face * y * 0.6;
                let l = len * 0.46 * dice.range(0.7, 1.15);
                let a = root + o * len * 0.030 - dir * len * 0.03;
                let b = a + (dir + o * 0.45).normalize() * l * 0.5;
                self.hard.plume(&[a, b, b + (dir - o * 0.10 - Vec3::Y * 0.25).normalize() * l * 0.5], len * 0.026, face, HAIR, dice.range(0.0, 1.0));
            }
            self.roots.resize(self.hard.pos.len(), root);
        }
        (self.k, self.thin, self.fine) = ((0.16 * len).min(wide * 0.5), true, (0.17 * thin * wide).clamp(0.0052, 0.011));
    }

    fn horn(&mut self, len: f32, s: Seat, curl: f32, thick: f32, flat: f32, prongs: u8) {
        let bow = s.axis.cross(s.fwd).normalize_or(s.side);
        let path = |from: Vec3, d: Vec3, len: f32, curl: f32, n: usize| {
            let (mut p, mut d, mut path) = (from - d * len * 0.10, d, vec![]);
            for _ in 0..=n {
                path.push(p);
                p += d * len * 1.10 / n as f32;
                d = Quat::from_axis_angle(bow, curl / n as f32) * d;
                d = (d + Vec3::X * 0.05).normalize();
            }
            path
        };
        let r = 0.095 * len.powf(0.75) * 0.72 * thick;
        let n = if curl.abs() > 2.0 { 11 } else { 7 };
        let mut main = path(s.p, s.axis, len, curl, n);
        // толстый рог на покатом месте вылезал бы нижним срезом: корень уходит вглубь на толщину и сужается
        let deep = (1.5 * r - 0.10 * len).max(0.0);
        main[0] -= s.axis * deep;
        let mut radii: Vec<f32> = (0..=n).map(|i| r * (1.0 - i as f32 / n as f32).powf(0.75) + 0.0012).collect();
        radii[0] *= 0.85;
        self.hard.tube(&main, &radii, s.fwd, flat, 0.0);
        for i in 0..prongs {
            // отростки: каждый следующий выше и короче
            let k = 2 + i as usize * 2 * n / 8;
            let a = main[k.min(n - 1)];
            let d = (s.fwd * 0.9 + s.axis * 0.5 + Vec3::X * 0.25 * (i % 2) as f32).normalize();
            let l = len * (0.42 - 0.09 * i as f32);
            let q = path(a, d, l, -0.8, 4);
            let q0 = radii[k.min(n - 1)] * 0.8;
            self.hard.tube(&q, &(0..=4).map(|j| q0 * (1.0 - j as f32 / 4.0).powf(0.7) + 0.001).collect::<Vec<_>>(), Vec3::X, 0.9, 0.0);
        }
        // валик кожи у корня
        self.parts.push(Part::ball(s.p - s.axis * r * 0.35, Mat3::IDENTITY, Vec3::splat(r * 1.25), r * 1.2));
        (self.k, self.fine) = (r * 1.0, 0.6);
    }

    fn trunk(&mut self, len: f32, s: Seat, curl: f32, taper: f32, fat: f32) {
        let n = 9;
        let (mut p, mut d) = (s.p - s.axis * len * 0.06, s.axis);
        let r0 = 0.105 * len * fat;
        let bow = d.cross(s.up).normalize_or(s.side);
        for i in 0..n {
            let t = i as f32 / n as f32;
            let q = p + d * len / n as f32;
            let r = |t: f32| r0 * (1.0 - taper * t);
            // кольцевые складки
            let fold = 1.0 + 0.05 * if i % 2 == 0 { 1.0 } else { -1.0 };
            self.parts.push(Part::cone(p, q, r(t) * fold, r(t + 1.0 / n as f32), r0 * 0.25));
            p = q;
            // сперва повисает, к концу загибается вверх
            let turn = -0.42 * (1.0 - t) + 0.62 * curl * t * t;
            d = Quat::from_axis_angle(bow, turn) * d;
        }
        self.cut.push(Part::ball(p + d * r0 * 0.25, Mat3::IDENTITY, Vec3::splat(r0 * (1.0 - taper) * 0.8), 0.0));
        self.cut_k = r0 * 0.2;
        (self.k, self.fine) = (r0 * 0.9, 0.55);
    }

    fn beak(&mut self, len: f32, s: Seat, long: f32, hook: f32, deep: f32, spoon: f32) {
        let (a, u, x) = (s.axis, s.up, s.side);
        let l = len * long;
        let r = len * deep * 0.42;
        let b = s.p - a * r * 0.7;
        if spoon > 0.0 {
            // клюв-ложка: узкий стебель и плоская лопатка на конце, как у колпицы
            let w = r * spoon;
            self.spoon(&[b + u * r * 0.18, b + a * l * 0.34 + u * r * 0.20, b + a * l * 0.62 + u * r * 0.10, b + a * l * 0.82 + u * r * 0.06, b + a * l * 0.95 + u * r * 0.04, b + a * l * 1.02],
                &[(r * 0.72, r * 0.95), (r * 0.46, r * 0.50), (r * 0.48, r * 0.26), (w, r * 0.20), (w * 0.86, r * 0.16), (w * 0.18, r * 0.05)], x);
            self.jaw = Some((self.hard.pos.len(), b - u * r * 0.10, u.cross(a)));
            self.spoon(&[b - u * r * 0.30, b + a * l * 0.34 - u * r * 0.30, b + a * l * 0.62 - u * r * 0.24, b + a * l * 0.82 - u * r * 0.22, b + a * l * 0.94 - u * r * 0.20, b + a * l * 1.0 - u * r * 0.14],
                &[(r * 0.60, r * 0.62), (r * 0.38, r * 0.34), (r * 0.42, r * 0.18), (w * 0.90, r * 0.13), (w * 0.76, r * 0.11), (w * 0.14, r * 0.04)], x);
            self.parts.push(Part::ball(b + a * r * 0.05, Mat3::from_cols(x, u, a), Vec3::new(r * 0.86, r * 1.14, r * 0.9), r));
            (self.k, self.fine) = (r * 1.1, 0.6);
            return;
        }
        self.hard.tube(
            &[b + u * r * 0.18, b + a * l * 0.38 + u * r * 0.26, b + a * l * 0.78 + u * r * 0.02, b + a * l * 1.02 - u * r * hook * 1.1],
            &[r, r * 0.84, r * 0.46, 0.0015],
            x, 0.66, 3.0,
        );
        self.jaw = Some((self.hard.pos.len(), b - u * r * 0.10, u.cross(a)));
        self.hard.tube(&[b - u * r * 0.34, b + a * l * 0.40 - u * r * 0.44, b + a * l * 0.80 - u * r * 0.36], &[r * 0.72, r * 0.52, 0.0015], x, 0.78, 3.0);
        self.parts.push(Part::ball(b + a * r * 0.05, Mat3::from_cols(x, u, a), Vec3::new(r * 0.86, r * 1.14, r * 0.9), r));
        (self.k, self.fine) = (r * 1.1, 0.6);
    }

    /// Роговая трубка, у которой ширина и толщина меняются порознь.
    fn spoon(&mut self, path: &[Vec3], size: &[(f32, f32)], side: Vec3) {
        let from = self.hard.pos.len();
        self.hard.tube(path, &vec![1.0; path.len()], side, 1.0, 3.0);
        let n = path.len() - 1;
        for i in from..self.hard.pos.len() {
            // точка лежала на единичной окружности вокруг оси: растягиваем её по своим полуосям
            let x = (self.hard.uv[i][0] * n as f32).min(n as f32 - 1e-4);
            let (k, f) = (x as usize, smooth(0.0, 1.0, x.fract()));
            let (w, h) = (size[k].0 + (size[k + 1].0 - size[k].0) * f, size[k].1 + (size[k + 1].1 - size[k].1) * f);
            let o = self.hard.normal[i];
            let on = side * o.dot(side);
            let up = o - on;
            self.hard.pos[i] += on * (w - 1.0) + up * (h - 1.0);
            self.hard.normal[i] = (on / w.max(1e-4) + up / h.max(1e-4)).normalize_or(o);
        }
    }

    fn row(&mut self, high: f32, kind: u8, u: f32, t: [f32; 4], surf: &Hug, span: (f32, f32)) {
        // t0 длина ряда, t1 частота
        let half = (span.1 - span.0) * (0.06 + 0.88 * t[0] * t[0] + 0.02) * 0.5;
        let half = if t[0] < 0.02 { 0.0 } else { half };
        let (a, b) = ((u - half).max(span.0), (u + half).min(span.1));
        let (mut path, mut step) = (vec![], 0.0);
        // расстояние вдоль поверхности, чтобы шипы стояли ровно
        let mut last: Option<Vec3> = None;
        let found: Vec<_> = (0..=48).into_par_iter().map(|i| surf(a + (b - a) * i as f32 / 48.0, 0.0)).collect();
        for q in found.into_iter().flatten() {
            {
                step += last.map_or(0.0, |l: Vec3| l.distance(q.0));
                last = Some(q.0);
                path.push((step, q));
            }
        }
        if path.is_empty() {
            return;
        }
        let gap = high * [0.62, 0.80, 0.75, 0.30, 0.20][kind as usize] * 1.8f32.powf(1.0 - 2.0 * t[1]);
        let n = if half == 0.0 { 1 } else { ((step / gap) as usize).clamp(1, 40) + 1 };
        let mut dice = Dice::new(19);
        for i in 0..n {
            let f = if n == 1 { 0.5 } else { i as f32 / (n - 1) as f32 };
            let k = path.partition_point(|q| q.0 < f * step).min(path.len() - 1);
            let (p, n0, back) = path[k].1;
            let env = if n == 1 { 1.0 } else { (0.30 + 0.70 * (f * std::f32::consts::PI).sin().max(0.0).powf(0.7)) * if i % 2 == 0 { 1.0 } else { 0.82 } };
            let h = high * env;
            match kind {
                0 => {
                    let w = h * 0.22 + 0.003;
                    self.hard.tube(&[p - n0 * w * 1.5, p + n0 * h * 0.45 + back * h * 0.18, p + n0 * h * 0.82 + back * h * 0.50, p + n0 * h + back * h * 0.85], &[w, w * 0.72, w * 0.36, 0.001], back.cross(n0), 0.42, 2.0);
                }
                1 => {
                    let w = h * 0.46;
                    self.hard.tube(&[p - n0 * h * 0.24, p + n0 * h * 0.34 + back * h * 0.06, p + n0 * h * 0.72 + back * h * 0.16, p + n0 * h * 1.05 + back * h * 0.26], &[w * 0.62, w, w * 0.62, 0.002], back.cross(n0), 0.13, 2.0);
                }
                3 | 4 => self.along_spine(kind == 4, p, n0, back, h, &mut dice),
                _ => {
                    let axes = Mat3::from_cols(back.cross(n0), n0, back);
                    self.parts.push(Part::ball(p - n0 * h * 0.18, axes, Vec3::new(h * 0.42, h * 0.50, h * 0.46), h * 0.12));
                }
            }
        }
        (self.k, self.fine) = (high * 0.14, if kind == 2 { 0.6 } else { 0.0 });
    }

    fn fin(&mut self, len: f32, s: Seat, long: f32, rays: u8) {
        let back = -s.fwd;
        let flat = s.axis.cross(back).normalize();
        let l = len * long;
        let thin = (len * 0.018).max(0.0058);
        for i in 0..rays {
            let t = i as f32 / (rays - 1).max(1) as f32;
            let d = (s.axis * (1.0 - 0.55 * t) + back * (0.25 + 1.05 * t)).normalize();
            let r = l * (1.0 - 0.52 * t);
            let root = s.p + back * len * 0.20 * t - s.axis * len * 0.05;
            self.parts.push(Part::cone(root, root + d * r, thin * 1.9, thin * 0.8, thin * 2.0));
            if i > 0 {
                // перепонка между соседними лучами
                let t0 = (i - 1) as f32 / (rays - 1).max(1) as f32;
                let d0 = (s.axis * (1.0 - 0.55 * t0) + back * (0.25 + 1.05 * t0)).normalize();
                let r0 = s.p + back * len * 0.20 * t0 - s.axis * len * 0.05;
                let m = |k: f32| (root + d * r * k).lerp(r0 + d0 * l * (1.0 - 0.52 * t0) * k, 0.5);
                let w = |k: f32| (root + d * r * k).distance(r0 + d0 * l * (1.0 - 0.52 * t0) * k) * 0.56 + thin;
                self.parts.push(Part::cone(m(0.0), m(0.88), w(0.0), w(0.88), thin * 2.0).flat(flat, thin / w(0.5)));
            }
        }
        (self.k, self.thin, self.fine) = (len * 0.10, true, (0.75 * thin).clamp(0.0052, 0.011));
    }

    fn club(&mut self, z: f32, s: Seat) {
        let c = s.p + s.axis * z * 0.35;
        self.parts.push(Part::ball(c, Mat3::from_cols(s.side, s.up, s.axis), Vec3::new(z * 0.62, z * 0.50, z * 0.70), z * 0.4));
        for i in 0..7 {
            let a = i as f32 / 7.0 * TAU;
            let d = (s.side * a.cos() + s.up * a.sin() + s.axis * 0.25).normalize();
            let q = c + (d * Vec3::splat(0.50)) * z;
            let h = z * 0.42;
            self.hard.tube(&[q - d * h * 0.3, q + d * h * 0.4, q + d * h], &[h * 0.26, h * 0.18, 0.001], s.axis, 0.9, 0.0);
        }
        (self.k, self.fine) = (z * 0.5, 0.7);
    }

    fn sting(&mut self, z: f32, s: Seat) {
        let c = s.p + s.axis * z * 0.30;
        self.parts.push(Part::ball(c, Mat3::from_cols(s.side, s.up, s.axis), Vec3::new(z * 0.32, z * 0.34, z * 0.48), z * 0.25));
        let (a, u) = (s.axis, s.up);
        self.hard.tube(&[c + a * z * 0.30, c + a * z * 0.62 + u * z * 0.10, c + a * z * 0.80 + u * z * 0.36, c + a * z * 0.72 + u * z * 0.70], &[z * 0.15, z * 0.11, z * 0.06, 0.001], s.side, 0.9, 0.0);
        (self.k, self.fine) = (z * 0.3, 0.6);
    }

    /// Ось части из её конусов: номер и доля.
    pub fn axis_at(&self, u: f32) -> (Vec3, Vec3) {
        let k = (u.max(0.0) as usize).min(self.parts.len().saturating_sub(1));
        match self.parts.get(k).map(|q| q.form) {
            Some(Form::Cone { a, b, .. }) => (a.lerp(b, (u - k as f32).clamp(0.0, 1.0)), (b - a).normalize_or(self.axis)),
            Some(Form::Ball { c, .. }) => (c, self.axis),
            None => (self.centre, self.axis),
        }
    }

    /// Клюв: основание и самый кончик. Клюв весь из рога, поэтому кончик ищем среди его точек.
    pub fn bill(&self) -> (Vec3, Vec3) {
        let o = self.root();
        (o, self.hard.pos.iter().copied().fold(o, |a, p| if p.distance_squared(o) > a.distance_squared(o) { p } else { a }))
    }

    /// Корень и кончик: между ними часть гнётся.
    pub fn root(&self) -> Vec3 {
        self.axis_at(0.0).0
    }

    pub fn tip(&self) -> Vec3 {
        self.axis_at(self.parts.len() as f32 - 1e-3).0
    }

    /// 0 у корня, 1 у кончика.
    pub fn share(&self, p: Vec3) -> f32 {
        let (a, b) = (self.root(), self.tip());
        // у широкого и низкого гребня корень и кончик почти в одной точке: доля всё равно набирается плавно
        let long = a.distance(b);
        ((p - a).dot(b - a) / (long * long.max(0.6 * self.reach)).max(1e-6)).clamp(0.0, 1.0)
    }

    pub fn along(&self, p: Vec3) -> f32 {
        let mut best = (f32::MAX, 0.0);
        for (k, q) in self.parts.iter().enumerate() {
            let t = match q.form {
                Form::Cone { a, b, .. } => ((p - a).dot(b - a) / a.distance_squared(b).max(1e-8)).clamp(0.0, 0.99),
                Form::Ball { .. } => 0.0,
            };
            let d = q.dist(p);
            if d < best.0 {
                best = (d, k as f32 + t);
            }
        }
        best.1
    }

    /// Накладывает часть на уже готовое поле `d` тела под ней.
    pub fn over(&self, body: f32, p: Vec3) -> f32 {
        let mut d = body;
        if !self.parts.is_empty() {
            let mut own = self.parts.iter().fold(1e9, |d, q| smin(d, q.dist(p), q.k));
            for c in &self.cut {
                own = smax(own, -c.dist(p), self.cut_k);
            }
            d = smin(d, own, self.k);
        }
        if let Some(e) = &self.eye
            && (p - e.c).length() < e.r * 2.6
        {
            d = smin(d, ((p - e.c).length() / e.r - 1.17) * e.r, 0.38 * e.r);
        }
        d
    }

    /// Прорезает веки. Отдельно и после всех: соседний глаз не должен затянуть щель.
    pub fn slit(&self, mut d: f32, p: Vec3) -> f32 {
        if let Some(e) = &self.eye
            && (p - e.c).length() < e.r * 2.6
        {
            let (gap, out, r) = e.gap(p);
            let hole = (gap * 0.8).max(0.15 - out).max(r - 1.9);
            // веко заходит под поверхность глаза: лежи они вровень, край века рвался бы о глаз зубцами
            d = smax(d, -(hole.min(r - 0.88)) * e.r, 0.09 * e.r);
        }
        d
    }

    /// Насколько точка принадлежит части: 0 тело, 1 она сама.
    pub fn mine(&self, body: f32, p: Vec3) -> f32 {
        // у глаза свои и веки, и бровь, и бугор под ним
        let lids = self.eye.as_ref().map_or(0.0, |e| smooth(1.75, 1.30, (p - e.c).length() / e.r));
        if self.parts.is_empty() || lids >= 1.0 {
            return lids;
        }
        let own = self.parts.iter().fold(1e9, |d, q| smin(d, q.dist(p), q.k));
        // второе ухо далеко, хоть и ближе к точке, чем череп: оно не в счёт
        lids.max(smooth(0.4 * self.k, -0.3 * self.k, own - body) * smooth(1.0 * self.k + 0.004, 0.4 * self.k + 0.002, own))
    }

    pub fn mark(&self, p: Vec3) -> Mark {
        let mut m = Mark::default();
        if let Some(e) = &self.eye {
            let (gap, out, r) = e.gap(p);
            let lid = smooth(0.34, 0.02, gap.abs().max(0.6 * (r - 1.25).max(0.0))) * smooth(-0.1, 0.2, out) * smooth(1.6, 1.3, r);
            (m.bare, m.wet) = (lid, lid * 0.8);
        }
        if self.thin {
            m.cup = self.cut.iter().map(|c| smooth(self.cut_k.clamp(0.006, 0.02) * 1.7, -0.004, c.dist(p))).fold(0.0, f32::max);
            // кожа тоньше и розовее в глубине, к краю раковины сходит на нет: ровная заливка похожа на заплатку
            let deep = self.bowl.map_or(1.0, |(a, b, ra, rb, face)| {
                let d = b - a;
                let t = (p - a).dot(d) / d.length_squared().max(1e-8);
                let k = t.clamp(0.0, 1.0);
                let off = p - a - d * k;
                let out = (off - face * off.dot(face)).length() / (ra + (rb - ra) * k).max(1e-4);
                smooth(1.05, 0.25, out)
            });
            m.thin = 0.25 + 0.75 * m.cup * deep;
        }
        m
    }
}
