//! Быстрый взгляд на форму без движка: рисует зверей в PPM за секунды.
//! look ПАПКА [зерно|fluff|hunter|strider,...] [ракурсы: side,front,threeq,head,hand,foot,back] [clay]
use creature::glam::{Mat3, Vec3};
use creature::plan::Piece;
use creature::{Creature, Genome, Mesh, mesh::cell_for, zoo};
use rayon::prelude::*;
use std::time::Instant;

const W: usize = 900;
const H: usize = 640;

struct Tri {
    p: [Vec3; 3],
    n: [Vec3; 3],
    c: [Vec3; 3],
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let dir = &a[1];
    let who = a.get(2).map_or("fluff,hunter,strider", |s| s);
    let views = a.get(3).map_or("threeq", |s| s);
    let clay = a.get(4).is_some();
    for name in who.split(',') {
        let mut g = match name {
            "fluff" => zoo::fluff(),
            "hunter" => zoo::hunter(),
            "strider" => zoo::strider(),
            // d12: часть с лотка на комочке
            s if s.starts_with('d') => {
                let k: u8 = s[1..].parse().unwrap();
                let b = zoo::blob();
                let d = creature::design::design(k).unwrap();
                use creature::design::Group::*;
                let (u, dir) = match d.group {
                    Eyes => (0.6, Vec3::new(0.85, 0.35, 0.3)),
                    Mouths => (0.0, Vec3::Z),
                    Ears | Horns => (1.0, Vec3::new(0.6, 0.8, 0.0)),
                    Legs | Arms | Ends => (1.5, Vec3::new(0.9, -0.4, 0.0)),
                    Plumes => (1.0, Vec3::Y),
                    Spikes => (1.5, Vec3::Y),
                    Fins => (1.5, Vec3::new(0.9, 0.3, 0.0)),
                };
                if d.group == Ends {
                    b.with_piece(Piece { u, dir: dir.normalize(), ..Piece::new(31) }, 1).with_end(0, k)
                } else {
                    let size = b.natural_size(k, 0, u);
                    b.with_piece(Piece { u, dir: dir.normalize(), size, twin: dir.x > 0.0, ..Piece::new(k) }, 1)
                }
            }
            // m8_strider_4_0.9_0.1_0_0: рот 8 на месте u=4, направление, основа
            s if s.starts_with('m') => {
                let v: Vec<&str> = s[1..].split('_').collect();
                let b = match v[1] { "fluff" => zoo::fluff(), "hunter" => zoo::hunter(), "strider" => zoo::strider(), _ => zoo::blob() };
                let f = |i: usize| v[i].parse::<f32>().unwrap();
                let (k, u, dir, on) = (v[0].parse().unwrap(), f(2), Vec3::new(f(3), f(4), f(5)).normalize(), f(6) as u8);
                b.with_piece(Piece { on, u, dir, size: b.natural_size(k, on, u), twin: dir.x > 0.0, ..Piece::new(k) }, 1)
            }
            s => Genome::surprise(s.parse().unwrap()),
        };
        g.fix(5);
        let t = Instant::now();
        let cell = cell_for(g.length(), false);
        let c = Creature::new(&g, cell);
        let m = Mesh::build(&c, cell, false);
        println!("{name}: {} точек, {:.0} мс, {} байт", m.pos.len(), t.elapsed().as_secs_f32() * 1e3, g.to_bytes().len());
        let col = |c: [u8; 3]| Vec3::new(c[0] as f32, c[1] as f32, c[2] as f32) / 255.0;
        let mut tris = vec![];
        let shade = |i: usize| {
            let k = &m.skin[i];
            let mut v = if clay { Vec3::splat(0.62) } else { col(g.hide.back).lerp(col(g.hide.belly), k.belly) };
            if !clay {
                v = v.lerp(col(g.hide.mark), k.bare).lerp(Vec3::new(0.7, 0.2, 0.2), k.flesh);
            }
            v * (0.25 + 0.75 * m.open[i])
        };
        for t in m.index.chunks(3) {
            let t = [t[0] as usize, t[1] as usize, t[2] as usize];
            tris.push(Tri { p: t.map(|i| m.pos[i]), n: t.map(|i| m.normal[i]), c: t.map(shade) });
        }
        for t in c.hard.index.chunks(3) {
            let t = [t[0] as usize, t[1] as usize, t[2] as usize];
            tris.push(Tri { p: t.map(|i| c.hard.pos[i]), n: t.map(|i| c.hard.normal[i]), c: t.map(|i| if c.hard.kind[i] == 1.0 { Vec3::splat(0.95) } else { Vec3::new(0.35, 0.3, 0.3) }) });
        }
        for e in c.eyes() {
            let (c, r, look) = (e.c, e.r, e.look);
            for i in 0..24 {
                for j in 0..24 {
                    let q = |i: i32, j: i32| {
                        let (a, b) = (i as f32 / 24.0 * std::f32::consts::PI, j as f32 / 24.0 * std::f32::consts::TAU);
                        Vec3::new(a.sin() * b.cos(), a.cos(), a.sin() * b.sin())
                    };
                    let col = |n: Vec3| { let d = n.dot(look); if d > 0.93 { Vec3::splat(0.02) } else if d > 0.72 { Vec3::new(0.9, 0.6, 0.1) } else { Vec3::splat(0.12) } };
                    let v = [q(i, j), q(i + 1, j), q(i + 1, j + 1), q(i, j + 1)];
                    for t in [[0, 1, 2], [0, 2, 3]] {
                        let n = t.map(|k| v[k]);
                        tris.push(Tri { p: n.map(|n| c + n * r), n, c: n.map(col) });
                    }
                }
            }
        }
        let (lo, hi) = m.pos.iter().fold((Vec3::splat(9e9), Vec3::splat(-9e9)), |(a, b), p| (a.min(*p), b.max(*p)));
        let mid = (lo + hi) * 0.5;
        let big = (hi - lo).max_element();
        let tall = if hi.y - lo.y > (hi.z - lo.z) * 0.7 { W as f32 / H as f32 } else { 1.0 };
        let spot = |want: &dyn Fn(&creature::Creature, usize) -> Option<(Vec3, f32)>| (0..c.grown.len()).find_map(|i| want(&c, i)).unwrap_or((mid, big));
        use creature::creature::Body;
        let head = (0..c.grown.len()).rev().find_map(|i| if let Body::Jaws(s) = &c.grown[i].body { Some((s.axis(0.4), s.l)) } else { None }).unwrap_or((mid, big));
        let limb = |stand: bool| spot(&|c, i| if let Body::Limb(r) = &c.grown[i].body { (r.limb.stand == stand).then_some((r.end.0, r.end.1 * 3.4)) } else { None });
        for view in views.split(',') {
            let (at, dirv, size) = match view {
                "side" => (mid, Vec3::new(1.0, 0.05, 0.0), big * 1.1 * tall),
                "front" => (mid, Vec3::new(0.15, 0.05, 1.0), big * 1.0 * tall),
                "back" => (mid, Vec3::new(0.7, 0.35, -0.9), big * 1.05 * tall),
                "head" => (head.0, Vec3::new(1.0, 0.12, 0.75), head.1 * 2.3),
                "face" => (head.0, Vec3::new(0.35, 0.05, 1.0), head.1 * 2.0),
                "hand" => (limb(false).0, Vec3::new(0.9, 0.3, 0.7), limb(false).1),
                "foot" => (limb(true).0, Vec3::new(0.9, 0.35, 0.7), limb(true).1),
                _ => (mid, Vec3::new(1.0, 0.18, 0.85), big * 1.02 * tall),
            };
            save(&format!("{dir}/{name}_{view}.ppm"), &tris, at, dirv, size);
        }
    }
}

fn save(path: &str, tris: &[Tri], at: Vec3, from: Vec3, size: f32) {
    let f = from.normalize();
    let r = Vec3::Y.cross(f).normalize();
    let view = Mat3::from_cols(r, f.cross(r), f).transpose();
    let k = W as f32 / size;
    let mut z = vec![f32::MIN; W * H];
    let mut img = vec![Vec3::splat(0.80); W * H];
    let key = Vec3::new(0.35, 0.75, 0.75).normalize();
    for t in tris {
        let s = t.p.map(|p| { let q = view * (p - at); Vec3::new(q.x * k + W as f32 / 2.0, H as f32 / 2.0 - q.y * k, q.z) });
        let area = (s[1].x - s[0].x) * (s[2].y - s[0].y) - (s[2].x - s[0].x) * (s[1].y - s[0].y);
        if area.abs() < 1e-9 { continue; }
        let (x0, x1) = (s.iter().map(|p| p.x).fold(f32::MAX, f32::min).max(0.0) as usize, s.iter().map(|p| p.x).fold(0.0, f32::max).min(W as f32 - 1.0) as usize);
        let (y0, y1) = (s.iter().map(|p| p.y).fold(f32::MAX, f32::min).max(0.0) as usize, s.iter().map(|p| p.y).fold(0.0, f32::max).min(H as f32 - 1.0) as usize);
        for y in y0..=y1.min(H - 1) {
            for x in x0..=x1.min(W - 1) {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let w1 = ((px - s[0].x) * (s[2].y - s[0].y) - (s[2].x - s[0].x) * (py - s[0].y)) / area;
                let w2 = ((s[1].x - s[0].x) * (py - s[0].y) - (px - s[0].x) * (s[1].y - s[0].y)) / area;
                let w0 = 1.0 - w1 - w2;
                if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 { continue; }
                let d = s[0].z * w0 + s[1].z * w1 + s[2].z * w2;
                if d <= z[y * W + x] { continue; }
                z[y * W + x] = d;
                let n = (t.n[0] * w0 + t.n[1] * w1 + t.n[2] * w2).normalize_or_zero();
                let c = t.c[0] * w0 + t.c[1] * w1 + t.c[2] * w2;
                let spec = (view * n).z.max(0.0).powi(30) * 0.05;
                img[y * W + x] = c * (n.dot(key).max(0.0) * 0.95 + 0.25 + 0.15 * n.y) + spec;
            }
        }
    }
    let bytes: Vec<u8> = img.par_iter().flat_map_iter(|c| c.to_array().map(|v| (v.clamp(0.0, 1.0).powf(0.6) * 255.0) as u8)).collect();
    let mut out = format!("P6 {W} {H} 255\n").into_bytes();
    out.extend(bytes);
    std::fs::write(path, out).unwrap();
}
