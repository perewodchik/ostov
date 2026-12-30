//! Шерсть: пучки волос, посаженные по коже. Каждый пучок это узкая лента из трёх звеньев.
use crate::mesh::Mesh;
use crate::surprise::Dice;
use glam::Vec3;
use rayon::prelude::*;

/// Один пучок: четыре точки вдоль, остальное получается из них.
#[derive(Clone, Copy)]
pub struct Tuft {
    pub line: [Vec3; 4],
    pub side: Vec3,
    pub wide: f32,
    pub soft: Vec3,
    /// Корень в покое: по нему берётся цвет.
    pub root: Vec3,
    /// Номер точки кожи под корнем.
    pub at: u32,
    pub seed: f32,
}

/// Точек и треугольников у пучка.
pub const POINTS: usize = 7;
pub const TRIS: [u16; 15] = [0, 2, 1, 1, 2, 3, 2, 4, 3, 3, 4, 5, 4, 6, 5];

impl Tuft {
    /// Место, нормаль и доля от корня к кончику.
    pub fn points(&self) -> [(Vec3, Vec3, f32); POINTS] {
        let (p, s, w) = (&self.line, self.side, self.wide);
        let n = [(self.soft - s * 0.45).normalize(), (self.soft + s * 0.45).normalize()];
        [
            (p[0] - s * w, n[0], 0.0), (p[0] + s * w, n[1], 0.0),
            (p[1] - s * w * 0.9, n[0], 0.34), (p[1] + s * w * 0.9, n[1], 0.34),
            (p[2] - s * w * 0.6, n[0], 0.70), (p[2] + s * w * 0.6, n[1], 0.70),
            (p[3], self.soft, 1.0),
        ]
    }
}

fn blob(p: Vec3, seed: f32) -> Vec3 {
    // плавный шум направления: из него выходят пряди
    let f = |a: Vec3| (p.dot(a) + seed).sin() + 0.5 * (p.dot(a.yzx()) * 2.3 + seed * 1.7).sin();
    Vec3::new(f(Vec3::new(31.0, 17.0, 23.0)), f(Vec3::new(19.0, 37.0, 13.0)), f(Vec3::new(11.0, 29.0, 41.0)))
}

use glam::Vec3Swizzles;

/// `length`: длина шерсти на боку, м. `count`: сколько пучков на всего зверя.
pub fn grow(m: &Mesh, length: f32, count: usize) -> Vec<Tuft> {
    sow(m, length, |total| count as f32 / total)
}

/// Та же густота, что вышла бы у зверя целиком: для частей, которые растут отдельно от него.
pub fn grow_like(m: &Mesh, length: f32, per: f32) -> Vec<Tuft> {
    sow(m, length, |_| per)
}

/// Сколько пучков приходится на единицу кожи, если всего их `count`.
pub fn thick(m: &Mesh, count: usize) -> f32 {
    count as f32 / weigh(m).iter().map(|t| t.0).sum::<f32>().max(1e-6)
}

fn weigh(m: &Mesh) -> Vec<(f32, [usize; 3])> {
    m.index
        .par_chunks(3)
        .map(|t| {
            let t = [t[0] as usize, t[1] as usize, t[2] as usize];
            let area = (m.pos[t[1]] - m.pos[t[0]]).cross(m.pos[t[2]] - m.pos[t[0]]).length() * 0.5;
            let l = (m.skin[t[0]].fur + m.skin[t[1]].fur + m.skin[t[2]].fur) / 3.0;
            // где шерсть короче, пучки мельче и чаще
            (if l < 0.03 { 0.0 } else { area / (0.25 + l).powf(1.1) }, t)
        })
        .collect()
}

fn sow(m: &Mesh, length: f32, per: impl Fn(f32) -> f32) -> Vec<Tuft> {
    let tri = weigh(m);
    let total: f32 = tri.iter().map(|t| t.0).sum();
    if total <= 0.0 {
        return vec![];
    }
    let per = per(total);
    let tufts: Vec<Vec<Tuft>> = tri
        .par_iter()
        .enumerate()
        .map(|(i, (w, t))| {
            let mut d = Dice::new(i as u64 * 7919 + 13);
            let want = w * per;
            let n = want as usize + usize::from(d.range(0.0, 1.0) < want.fract());
            let mut out = Vec::with_capacity(n);
            for _ in 0..n {
                let (mut a, mut b) = (d.range(0.0, 1.0), d.range(0.0, 1.0));
                if a + b > 1.0 {
                    (a, b) = (1.0 - a, 1.0 - b);
                }
                let mix = |v: &[Vec3]| v[t[0]] * (1.0 - a - b) + v[t[1]] * a + v[t[2]] * b;
                let (p, nrm, rest) = (mix(&m.pos), mix(&m.normal).normalize_or(Vec3::Y), mix(&m.pos));
                let k = [1.0 - a - b, a, b];
                let fur: f32 = (0..3).map(|j| m.skin[t[j]].fur * k[j]).sum();
                let flow = (0..3).fold(Vec3::ZERO, |s, j| s + m.skin[t[j]].flow * k[j]).normalize_or(Vec3::NEG_Y);
                let seed = d.range(0.0, 1.0);
                let len = length * fur * d.range(0.72, 1.18);
                let wild = blob(rest * 1.6, 0.0) * 0.16 + blob(rest * 6.0, 2.0) * 0.10 + Vec3::new(d.range(-1.0, 1.0), d.range(-1.0, 1.0), d.range(-1.0, 1.0)) * 0.13;
                // у корня волос приподнят, к кончику ложится и чуть свисает
                let lift = 0.42 + 0.25 * seed;
                let d0 = (flow + nrm * lift + wild).normalize();
                let d1 = (flow + nrm * lift * 0.42 + wild * 1.3 + Vec3::NEG_Y * 0.16).normalize();
                let d2 = (flow + nrm * lift * 0.12 + wild * 1.7 + Vec3::NEG_Y * 0.34).normalize();
                let side = d0.cross(nrm).normalize_or(Vec3::X);
                let side = (side + nrm * d.range(-0.5, 0.5)).normalize();
                let wide = (len * 0.075).clamp(0.0011, 0.0046);
                let p0 = p - nrm * 0.002;
                let p1 = p0 + d0 * len * 0.34;
                let p2 = p1 + d1 * len * 0.36;
                let p3 = p2 + d2 * len * 0.30;
                let soft = (nrm + d0 * 0.25).normalize();
                let at = t[if k[0] > k[1].max(k[2]) { 0 } else if k[1] > k[2] { 1 } else { 2 }] as u32;
                out.push(Tuft { line: [p0, p1, p2, p3], side, wide, soft, root: rest, at, seed });
            }
            out
        })
        .collect();
    tufts.concat()
}
