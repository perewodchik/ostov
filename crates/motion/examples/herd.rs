//! Быстрый взгляд на дикие виды без движка: окрас посчитан так же, как в `hide.gdshaderinc`, шерсть и перья на месте,
//! зверя можно поставить на бегу. Секунды вместо минут.
//! cargo run --profile quick -p motion --example herd -- лист.ppm 0,1,c0 side,quarter,front,run,gallop,face [same=2.4] [size=460x360]
//! Без имени листа печатает только таблицу: вес, рост, скорости.
use creature::creature::Spotlight;
use creature::form::smooth;
use creature::glam::{Affine3A, Mat3, Vec3, Vec3A};
use creature::rig::{Bind, Rest};
use creature::{Creature, Genome, Mesh, design::Pupil, fur, mesh::cell_for, plan::*, species, wild, zoo};
use motion::{Drive, Walker};
use rayon::prelude::*;

fn fr(x: f32) -> f32 { x - x.floor() }
fn mix(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }

fn hash13(p: Vec3) -> f32 {
    let mut p = Vec3::new(fr(p.x * 0.1031), fr(p.y * 0.1030), fr(p.z * 0.0973));
    p += p.dot(Vec3::new(p.y, p.z, p.x) + 33.33);
    fr((p.x + p.y) * p.z)
}
fn hash33(p: Vec3) -> Vec3 {
    let mut p = Vec3::new(fr(p.x * 0.1031), fr(p.y * 0.1030), fr(p.z * 0.0973));
    p += p.dot(Vec3::new(p.y, p.x, p.z) + 33.33);
    Vec3::new(fr((p.x + p.y) * p.z), fr((p.x + p.x) * p.y), fr((p.y + p.x) * p.x))
}
fn vnoise(x: Vec3) -> f32 {
    let i = x.floor();
    let f = x - i;
    let f = f * f * (Vec3::splat(3.0) - 2.0 * f);
    let h = |a: f32, b: f32, c: f32| hash13(i + Vec3::new(a, b, c));
    let l = |c: f32| mix(mix(h(0., 0., c), h(1., 0., c), f.x), mix(h(0., 1., c), h(1., 1., c), f.x), f.y);
    mix(l(0.0), l(1.0), f.z)
}
fn fbm(p: Vec3) -> f32 {
    vnoise(p) * 0.5 + vnoise(p * 2.03 + 7.1) * 0.27 + vnoise(p * 4.1 + 3.7) * 0.15 + vnoise(p * 8.3 + 1.3) * 0.08
}
fn cells(p: Vec3, jitter: f32) -> Vec3 {
    let (i, f) = (p.floor(), p - p.floor());
    let (mut a, mut b, mut id) = (9.0f32, 9.0f32, 0.0);
    for x in -1..=1 { for y in -1..=1 { for z in -1..=1 {
        let g = Vec3::new(x as f32, y as f32, z as f32);
        let h = hash33(i + g);
        let d = (g + Vec3::splat(0.5).lerp(h, jitter) - f).length_squared();
        if d < a { b = a; a = d; id = h.x + h.y * 0.37 } else if d < b { b = d }
    } } }
    Vec3::new(b.sqrt() - a.sqrt(), fr(id), a.sqrt())
}
/// Цвет краски в линейном свете, как его видит шейдер.
fn lin(c: [u8; 3]) -> Vec3 {
    Vec3::from_array(c.map(|v| (v as f32 / 255.0).powf(2.2)))
}

/// Дословно `coat` из игры.
fn coat(h: &Hide, long: f32, p: Vec3, k: &Spotlight) -> Vec3 {
    let (back, belly, accent, mark) = (lin(h.back), lin(h.belly), lin(h.accent), lin(h.mark));
    let (head, limb) = (k.part.clamp(0.0, 1.0), (-k.part).clamp(0.0, 1.0));
    let along = (k.s / long).clamp(0.0, 1.0);
    let (soft, fine, speck) = (fbm(p * 3.2 + 5.0) - 0.5, fbm(p * 14.0) - 0.5, vnoise(p * 52.0) - 0.5);
    let g = k.belly;
    let mut under = smooth(0.32, 0.70, g + soft * 0.46 + fine * 0.20);
    under = (under + speck * 1.5 * under * (1.0 - under) * 2.2).clamp(0.0, 1.0);
    let mut c = (back * (0.62 + 0.25 * soft)).lerp(back, smooth(0.02, 0.30, g + soft * 0.2));
    c = c.lerp(back.lerp(accent, 0.55) * 1.05, smooth(0.20, 0.46, g + soft * 0.3 + speck * 0.10) * 0.42 * (1.0 - smooth(0.0, 0.25, limb)));
    c = c.lerp(belly, under);
    let mut m = 0.0;
    match h.pattern {
        Pattern::Stripes => {
            let warp = (vnoise(p * Vec3::new(2.6, 3.4, 2.6) / (h.scale * 4.0) + 2.0) - 0.5) * 1.5 + soft * 0.7;
            let two = |v: f32| (fr(v + warp) - 0.5).abs() * 2.0;
            let w = mix(two(k.s / h.scale), two(k.distal * 5.5), smooth(0.25, 0.75, limb));
            let thick = mix(0.50, 0.74, smooth(0.0, 0.8, g)) - 0.12 * limb;
            m = smooth(thick - 0.03, thick + 0.11, w + fine * 0.18 + speck * 0.14) * (1.0 - smooth(0.45, 0.85, g));
        }
        Pattern::Spots => {
            let q = cells(p / h.scale * 1.6 + soft * 0.5, 0.85);
            let size = mix(0.26, 0.46, q.y);
            let ring = smooth(size + 0.06, size - 0.02, q.z + fine * 0.14 + speck * 0.10);
            m = ring * (1.0 - 0.55 * smooth(size * 0.62, size * 0.45, q.z)) * (1.0 - smooth(0.5, 0.9, g));
        }
        Pattern::Net => {
            let q = cells(p / h.scale * 1.25 + soft * 0.35, 0.9);
            let line = smooth(0.045, 0.125, q.x + fine * 0.05);
            m = line * (0.60 + 0.4 * q.y) * (1.0 - smooth(0.55, 0.95, g));
            c = belly.lerp(back, 0.25).lerp(c, 0.25 + 0.55 * line);
        }
        Pattern::Plain => {}
    }
    c = c.lerp(mark * (0.9 + 0.5 * soft), m * h.contrast);
    let mane = (1.0 - smooth(0.02, 0.17, g + soft * 0.14)) * smooth(0.40, 0.10, along) * (1.0 - limb) * (1.0 - head);
    let tip = smooth(0.86, 0.93, along + fine * 0.03) * (1.0 - limb) * (1.0 - head);
    let crown = head * smooth(0.52, 0.18, k.distal + soft * 0.25 + fine * 0.10) * (1.0 - under);
    c = c.lerp(accent * (0.80 + 0.7 * fine + 0.3 * soft), (mane * 0.80 + crown * 0.80).clamp(0.0, 1.0) * (1.0 - 0.65 * m));
    c = c.lerp(belly, tip);
    let lane = (g - 0.20 + fine * 0.10 + speck * 0.05).abs();
    let mask = head * smooth(0.10, 0.30, k.distal) * smooth(0.98, 0.70, k.distal) * smooth(0.24, 0.10, lane);
    c = c.lerp(mark.lerp(back, 0.15), mask * 0.75);
    c = c.lerp(mark * 1.3, limb * smooth(0.62, 0.90, k.distal + soft * 0.25) * 0.80);
    let cup = smooth(0.36, 1.02, k.thin + fine * 0.30 + speck * 0.16) * 0.88;
    c = c.lerp(Vec3::new(0.52, 0.27, 0.235).lerp(c, 0.26) * (0.85 + 0.5 * soft), cup);
    let bare = k.bare * (1.0 - k.flesh);
    c = c.lerp(mark.lerp(Vec3::new(0.05, 0.035, 0.04), 0.5), bare * 0.92);
    c = c.lerp(Vec3::new(0.62, 0.16, 0.17), k.flesh);
    c * (0.92 + 0.34 * fine + 0.26 * soft)
}

/// Роговое и перья, по мотивам `hard.gdshader`.
fn horny(h: &Hide, kind: f32, t: f32, v: f32, seed: f32) -> Option<Vec3> {
    let (belly, accent, mark) = (lin(h.belly), lin(h.accent), lin(h.mark));
    Some(match kind {
        k if k < 0.5 => Vec3::new(0.42, 0.36, 0.31).lerp(Vec3::splat(0.045), smooth(0.05, 0.75, t)),
        k if k > 1.2 && k < 1.3 => return None,
        k if k > 1.4 && k < 1.6 => Vec3::new(0.60, 0.20, 0.22),
        k if k < 1.5 => Vec3::new(0.52, 0.36, 0.20).lerp(Vec3::new(0.88, 0.82, 0.68), smooth(0.0, 0.35, t)),
        k if k > 2.1 && k < 2.33 => {
            let q = cells(Vec3::new(t * (seed * 9.0 + 3.5).max(3.0), (v - 0.5) * 4.6, 0.5), 0.35);
            accent.lerp(belly, 0.18).lerp(mark, smooth(0.12, 0.62, q.z) * 0.75) * (0.75 + 0.3 * q.y) * (1.0 - 0.72 * smooth(0.14, 0.02, q.x))
        }
        k if k > 2.33 && k < 2.5 => {
            let belt = fr(t * (seed * 16.0 + 0.5).floor());
            mark.lerp(accent, 0.35).lerp(accent.lerp(belly, 0.45), smooth(0.55, 0.95, belt)) * mix(0.35, 1.0, smooth(0.0, 0.16, belt))
        }
        k if k > 3.33 && k < 3.5 => mark.lerp(accent, 0.25 + 0.5 * seed) * mix(0.45, 1.15, smooth(0.0, 0.6, t)),
        k if k > 3.1 && k < 3.33 => {
            let x = (v - 0.5).abs() * 2.0;
            let mut c = accent.lerp(mark, smooth(0.52, 0.95, t + 0.10 * seed)) * (0.85 + 0.3 * fr(seed * 7.3));
            c = c.lerp(accent.lerp(belly, 0.55), (1.0 - smooth(0.05, 0.30, t)) * 0.7);
            if seed > 0.55 {
                let e = ((t - 0.80) * 6.4).hypot((v - 0.5) * 1.9);
                c = c.lerp(accent.lerp(belly, 0.35), smooth(0.98, 0.88, e));
                c = c.lerp(Vec3::new(0.03, 0.33, 0.36), smooth(0.72, 0.64, e));
                c = c.lerp(Vec3::new(0.012, 0.018, 0.09), smooth(0.42, 0.35, e));
            }
            (c * 0.9).lerp(belly * 0.55, smooth(0.13, 0.05, x) * smooth(1.0, 0.75, t) * 0.7)
        }
        k if k > 3.5 => mark.lerp(accent, 0.30).lerp(accent.lerp(belly, 0.30), smooth(0.0, 0.9, t)) * 0.7,
        k if k > 2.5 => (accent * 1.05 + 0.03).lerp(accent.lerp(Vec3::new(0.95, 0.80, 0.45), 0.45), smooth(0.1, 0.5, t)).lerp(Vec3::new(0.07, 0.05, 0.05), smooth(0.72, 0.98, t)),
        _ => mark.lerp(accent, 0.30).lerp(accent, smooth(0.05, 0.55, t)).lerp(accent.lerp(belly, 0.6), smooth(0.70, 1.0, t)),
    })
}

#[derive(Clone, Copy)]
struct Tri { p: [Vec3; 3], n: [Vec3; 3], c: [Vec3; 3], shine: f32 }

/// Зверь с посчитанным окрасом: его можно поставить в любую позу.
struct Beast { g: Genome, c: Creature, m: Mesh, color: Vec<Vec3>, tufts: Vec<fur::Tuft>, w: Walker, kilos: f32 }

impl Beast {
    fn new(g: &Genome) -> Beast {
        let cell = cell_for(g.length(), false);
        let c = Creature::new(g, cell);
        let m = Mesh::build(&c, cell, false);
        let (kilos, heart, nose) = m.weigh(&c);
        let w = Walker::new(Rest { kilos, heart, nose, ..Rest::new(g, &c) });
        let color: Vec<Vec3> = m.pos.par_iter().zip(&m.skin).map(|(p, k)| coat(&g.hide, g.length(), *p, k)).collect();
        let tufts = if g.hide.cover == Cover::Fur { fur::grow(&m, g.hide.grain, 60_000) } else { vec![] };
        Beast { g: g.clone(), c, m, color, tufts, w, kilos }
    }

    /// Стоя или на бегу: `how` это доля от 1 шаг, 2 бег, 3 рывок, `phase`: сколько секунд бежал.
    fn bones(&mut self, how: usize, secs: f32) -> Vec<Affine3A> {
        let v = self.w.speeds();
        let v = [0.0, v.0, v.1, v.2][how];
        let mut w = Walker::new(self.w.rest.clone());
        let mut d = Drive::default();
        for _ in 0..(secs * 60.0) as usize {
            d.vel = Vec3::Z * (d.vel.z + 14.0 / 60.0).min(v);
            d.pos += d.vel / 60.0;
            let ground = vec![0.0; w.probes(&d).len()];
            w.step(1.0 / 60.0, &d, &ground);
        }
        w.bones.clone()
    }

    fn tris(&self, bones: &[Affine3A]) -> Vec<Tri> {
        let put = |b: &Bind, p: Vec3, n: Vec3| {
            let (mut q, mut r) = (Vec3A::ZERO, Vec3A::ZERO);
            for i in 0..4 {
                if b.share[i] > 0.0 {
                    let m = &bones[b.bone[i] as usize];
                    q += m.transform_point3a(p.into()) * b.share[i];
                    r += m.transform_vector3a(n.into()) * b.share[i];
                }
            }
            (Vec3::from(q), Vec3::from(r).normalize_or(n))
        };
        let h = &self.g.hide;
        let fur = h.cover == Cover::Fur;
        let skin: Vec<(Vec3, Vec3)> = self.m.pos.iter().zip(&self.m.normal).zip(&self.m.skin).map(|((p, n), k)| put(&k.bind, *p, *n)).collect();
        let mut out = vec![];
        for t in self.m.index.chunks(3) {
            let t = [t[0] as usize, t[1] as usize, t[2] as usize];
            out.push(Tri { p: t.map(|i| skin[i].0), n: t.map(|i| skin[i].1), c: t.map(|i| self.color[i] * (0.35 + 0.65 * self.m.open[i]) * if fur { mix(0.62, 1.0, self.m.skin[i].bare) } else { 1.0 }), shine: if fur { 0.02 } else { 0.10 + 0.5 * h.gloss } });
        }
        for t in &self.tufts {
            let k = &self.m.skin[t.at as usize];
            let q = t.points().map(|(p, n, f)| (put(&k.bind, p, n), f));
            let c = self.color[t.at as usize] * (0.5 + 0.5 * self.m.open[t.at as usize]);
            for i in fur::TRIS.chunks(3) {
                let i = [i[0] as usize, i[1] as usize, i[2] as usize];
                out.push(Tri { p: i.map(|j| q[j].0.0), n: i.map(|j| q[j].0.1), c: i.map(|j| c * mix(0.62, 1.12, q[j].1)), shine: 0.0 });
            }
        }
        let hd = &self.c.hard;
        for t in hd.index.chunks(3) {
            let t = [t[0] as usize, t[1] as usize, t[2] as usize];
            let col = t.map(|i| horny(h, hd.kind[i], hd.uv[i][0], hd.uv[i][1], hd.seed[i]));
            if col.iter().any(Option::is_none) { continue }
            let q = t.map(|i| put(&self.c.hard_bind[i], hd.pos[i], hd.normal[i]));
            out.push(Tri { p: q.map(|a| a.0), n: q.map(|a| a.1), c: col.map(Option::unwrap), shine: if hd.kind[t[0]] > 3.1 { 0.02 } else { 0.35 } });
        }
        for e in self.c.eyes() {
            let (z, y) = (e.look, e.up);
            let x = y.cross(z);
            let iris = lin(e.tint);
            let col = |d: Vec3| {
                let (q, rad) = ((d.dot(x), d.dot(y)), d.dot(x).hypot(d.dot(y)));
                if d.dot(z) < 0.0 { return Vec3::splat(0.02) }
                let hole = match e.pupil { Pupil::Round => rad / 0.43, Pupil::Slit => (q.0 / 0.105).hypot(q.1 / 0.56), Pupil::Bar => (q.0 / 0.50).hypot(q.1 / 0.17) };
                if hole < 1.0 { Vec3::splat(0.004) } else if rad < 0.74 { iris * (1.25 - 0.8 * smooth(0.5, 0.74, rad)) } else { Vec3::new(0.10, 0.07, 0.06) }
            };
            const N: usize = 40;
            let q = |i: usize, j: usize| {
                let (a, b) = (i as f32 / N as f32 * std::f32::consts::PI, j as f32 / N as f32 * std::f32::consts::TAU);
                z * a.cos() + (x * b.cos() + y * b.sin()) * a.sin()
            };
            for i in 0..N / 2 + 4 { for j in 0..N {
                let v = [q(i, j), q(i + 1, j), q(i + 1, j + 1), q(i, j + 1)];
                for t in [[0, 1, 2], [0, 2, 3]] {
                    let n = t.map(|k| v[k]);
                    let r = n.map(|n| put(&e.bind, e.c + n * e.r, n));
                    out.push(Tri { p: r.map(|a| a.0), n: r.map(|a| a.1), c: n.map(col), shine: 1.0 });
                }
            } }
        }
        out
    }

    fn row(&self, name: &str) -> String {
        let (v, s) = (self.w.speeds(), &self.w.stance);
        let r = &self.w.rest;
        // у панцирника спина это верх панциря
        let shell = self.c.hard.pos.iter().zip(&self.c.hard.kind).filter(|(_, k)| (2.1..2.5).contains(*k)).map(|(p, _)| p.y).fold(0.0, f32::max);
        let back = (r.chest as usize..=r.hip as usize).map(|i| r.nodes[i].y + r.girth[i].y).fold(shell, f32::max);
        let (lo, hi) = self.m.pos.iter().filter(|p| p.x.abs() < 0.05).fold((9.0f32, -9.0f32), |a, p| (a.0.min(p.z), a.1.max(p.z)));
        let body = (r.nose - r.nodes[r.hip as usize].z + r.girth[r.hip as usize].y) * 0.5;
        format!("{name:4} {:6.1} кг  спина {back:4.2}  бедро {:4.2}  шаг {:4.2} бег {:4.2} рывок {:4.2}  от носа до крупа пополам {body:4.2} длина {:4.2}  сила {:4.2} под {:5.2} завал {:4.2} клон {:5.2}  байт {} верен {}", self.kilos, self.w.hip_height(), v.0, v.1, v.2, hi - lo, s.power, s.under, s.fall, s.tip, self.g.to_bytes().len(), self.g.valid())
    }
}

fn shoot(tris: &[Tri], w: usize, h: usize, from: Vec3, fit: Option<(Vec3, f32)>) -> Vec<Vec3> {
    let f = from.normalize();
    let r = Vec3::Y.cross(f).normalize();
    let view = Mat3::from_cols(r, f.cross(r), f).transpose();
    let (mut lo, mut hi) = (Vec3::splat(9e9), Vec3::splat(-9e9));
    for t in tris { for p in t.p { let q = view * p; lo = lo.min(q); hi = hi.max(q) } }
    let (at, wide) = fit.map_or(((lo + hi) * 0.5, ((hi.x - lo.x) * 1.06).max((hi.y - lo.y) * 1.08 * w as f32 / h as f32)), |(a, s)| { let mut q = view * a; if a == Vec3::ZERO { q = (lo + hi) * 0.5; q.y = 0.42 * s * h as f32 / w as f32 } (q, s) });
    let k = w as f32 / wide;
    let key = Vec3::new(0.55, 0.75, 0.40).normalize();
    let bands = 16;
    let tall = h.div_ceil(bands);
    let rows: Vec<Vec<Vec3>> = (0..bands).into_par_iter().map(|b| {
        let (y0b, y1b) = (b * tall, ((b + 1) * tall).min(h));
        let mut z = vec![f32::MIN; w * (y1b.saturating_sub(y0b))];
        let mut img: Vec<Vec3> = (y0b..y1b).flat_map(|y| { let v = y as f32 / h as f32; (0..w).map(move |_| Vec3::new(0.42, 0.52, 0.56).lerp(Vec3::new(0.30, 0.36, 0.22), smooth(0.70, 0.90, v))) }).collect();
        for t in tris {
            let s = t.p.map(|p| { let q = view * p - at; Vec3::new(q.x * k + w as f32 / 2.0, h as f32 / 2.0 - q.y * k, q.z) });
            let (a0, a1) = (s[0].y.min(s[1].y).min(s[2].y), s[0].y.max(s[1].y).max(s[2].y));
            if a1 < y0b as f32 || a0 > y1b as f32 { continue }
            let area = (s[1].x - s[0].x) * (s[2].y - s[0].y) - (s[2].x - s[0].x) * (s[1].y - s[0].y);
            if area.abs() < 1e-9 { continue }
            let (x0, x1) = (s[0].x.min(s[1].x).min(s[2].x).max(0.0) as usize, s[0].x.max(s[1].x).max(s[2].x).clamp(0.0, w as f32 - 1.0) as usize);
            for y in (a0.max(y0b as f32) as usize)..=(a1.min(y1b as f32 - 1.0).max(0.0) as usize) {
                if y < y0b { continue }
                for x in x0..=x1 {
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    let w1 = ((px - s[0].x) * (s[2].y - s[0].y) - (s[2].x - s[0].x) * (py - s[0].y)) / area;
                    let w2 = ((s[1].x - s[0].x) * (py - s[0].y) - (px - s[0].x) * (s[1].y - s[0].y)) / area;
                    let w0 = 1.0 - w1 - w2;
                    if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 { continue }
                    let d = s[0].z * w0 + s[1].z * w1 + s[2].z * w2;
                    let i = (y - y0b) * w + x;
                    if d <= z[i] { continue }
                    z[i] = d;
                    let mut n = (t.n[0] * w0 + t.n[1] * w1 + t.n[2] * w2).normalize_or_zero();
                    if n.dot(f) < 0.0 && t.shine < 0.03 { n = -n }
                    let c = t.c[0] * w0 + t.c[1] * w1 + t.c[2] * w2;
                    let spec = n.dot((key + f).normalize()).max(0.0).powf(40.0) * t.shine * 0.5;
                    img[i] = c * (Vec3::new(1.55, 1.42, 1.20) * n.dot(key).max(0.0) + Vec3::new(0.42, 0.50, 0.62) * (0.65 + 0.35 * n.y)) + spec;
                }
            }
        }
        img
    }).collect();
    rows.concat()
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let opt = |k: &str| a.iter().find_map(|s| s.strip_prefix(k).map(String::from));
    let free: Vec<&String> = a.iter().filter(|s| !s.contains('=')).collect();
    let who = free.get(1).map_or("0,1,2,3,4,5,6,7,c0,c1,c2,c3,c4,c5,c6,c7".to_string(), |s| s.to_string());
    let views = free.get(2).map_or("quarter".to_string(), |s| s.to_string());
    let size = opt("size=").unwrap_or("460x360".into());
    let (w, h) = size.split_once('x').map(|(a, b)| (a.parse::<usize>().unwrap(), b.parse::<usize>().unwrap())).unwrap();
    let same: Option<f32> = opt("same=").map(|s| s.parse().unwrap());
    let mut panels: Vec<Vec<Vec<Vec3>>> = vec![];
    for name in who.split(',') {
        let g = match name.split_at(1) {
            ("c", i) => species::cub(i.parse().unwrap()).clone(),
            ("w", i) => wild::more()[i.parse::<usize>().unwrap()].clone(),
            ("z", i) => zoo::all()[i.parse::<usize>().unwrap()].clone(),
            ("f", _) => wild::dressed()[0].clone(),
            _ => species::species(name.parse().unwrap()).clone(),
        };
        let mut b = Beast::new(&g);
        println!("{}", b.row(name));
        if free.is_empty() { continue }
        let mut row = vec![];
        for v in views.split(',') {
            let (how, secs) = match v.trim_end_matches(char::is_numeric) { "walk" => (1, 2.0), "run" => (2, 2.0), "gallop" => (3, 2.0), _ => (0, 0.5) };
            let secs = secs + v.trim_start_matches(char::is_alphabetic).parse::<f32>().unwrap_or(0.0) * 0.05;
            let bones = b.bones(how, secs);
            let t = b.tris(&bones);
            let eye = b.c.eyes().first().map(|e| bones[e.bind.bone[0] as usize].transform_point3(Vec3::new(0.0, e.c.y, e.c.z))).unwrap_or_default();
            let near = b.w.rest.girth[0].y * 9.0;
            let (from, fit) = match v {
                "side" => (Vec3::new(1.0, 0.04, 0.0), None),
                "front" => (Vec3::new(0.25, 0.06, 1.0), None),
                "back" => (Vec3::new(0.7, 0.3, -0.9), None),
                "top" => (Vec3::new(0.2, 1.0, 0.1), None),
                "face" => (Vec3::new(0.75, 0.10, 0.85), Some((eye, near))),
                // стопа, макушка и всё прочее вблизи: смотрим сверху
                "crown" => (Vec3::new(0.35, 1.0, 0.75), Some((eye, near * 1.3))),
                "foot" => (Vec3::new(0.6, 1.2, 0.8), Some((Vec3::new(b.w.rest.nodes[0].x + 0.12, 0.05, b.w.rest.nodes[b.w.rest.chest as usize].z), near * 0.7))),
                "nose" => (Vec3::new(0.15, 0.05, 1.0), Some((eye, near))),
                "quarter" => (Vec3::new(0.9, 0.14, 0.75), None),
                _ => (Vec3::new(1.0, 0.08, 0.15), None),
            };
            let img = shoot(&t, w * 2, h * 2, from, fit.or(same.map(|s| (Vec3::ZERO, s))));
            // четыре точки в одну: края ровные
            row.push((0..w * h).map(|i| { let (x, y) = (i % w * 2, i / w * 2); (img[y * w * 2 + x] + img[y * w * 2 + x + 1] + img[(y + 1) * w * 2 + x] + img[(y + 1) * w * 2 + x + 1]) * 0.25 }).collect::<Vec<_>>());
        }
        panels.push(row);
    }
    let Some(path) = free.first() else { return };
    let cols = opt("cols=").map_or(panels[0].len(), |s| s.parse().unwrap());
    let all: Vec<Vec<Vec3>> = panels.into_iter().flatten().collect();
    let rows = all.len().div_ceil(cols);
    let mut out = format!("P6 {} {} 255\n", cols * w, rows * h).into_bytes();
    for y in 0..rows * h { for x in 0..cols * w {
        let c = all.get(y / h * cols + x / w).map_or(Vec3::ZERO, |p| p[(y % h) * w + x % w]);
        let c = c * 0.95;
        // ACES
        let c = (c * (c * 2.51 + 0.03) / (c * (c * 2.43 + 0.59) + 0.14)).clamp(Vec3::ZERO, Vec3::ONE);
        out.extend(c.to_array().map(|v| (v.powf(1.0 / 2.2) * 255.0) as u8));
    } }
    std::fs::write(path.as_str(), out).unwrap();
}
