//! Проверка идеи: описание существа -> поле расстояний -> сетка -> веса костей.
//! Чистый Rust, без Godot. Это пробник, а не код игры.
pub use glam;
use glam::Vec3;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Limb {
    pub at: f32,          // место на позвоночнике, 0..1
    pub side: f32,        // отступ вбок от оси, доля радиуса тела
    pub joints: Vec<Vec3>, // смещения суставов от места крепления
    pub radii: Vec<f32>,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Genome {
    pub spine: Vec<(Vec3, f32)>,
    pub limbs: Vec<Limb>, // каждая конечность зеркалится
}

#[derive(Clone, Copy, Debug)]
pub struct Bone {
    pub a: Vec3,
    pub b: Vec3,
    pub ra: f32,
    pub rb: f32,
    pub parent: i32,
    /// 0 = туловище, дальше номер конечности: разные конечности не слипаются
    pub group: u16,
}

#[derive(Default)]
pub struct MeshOut {
    pub pos: Vec<Vec3>,
    pub nrm: Vec<Vec3>,
    pub idx: Vec<u32>,
    pub bones: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
}

fn catmull(p: &[(Vec3, f32)], t: f32) -> (Vec3, f32) {
    let n = p.len() - 1;
    let x = t.clamp(0.0, 1.0) * n as f32;
    let i = (x as usize).min(n - 1);
    let f = x - i as f32;
    let g = |k: i32| p[k.clamp(0, n as i32) as usize];
    let (a, b, c, d) = (g(i as i32 - 1), g(i as i32), g(i as i32 + 1), g(i as i32 + 2));
    let h = |a: f32, b: f32, c: f32, d: f32| {
        0.5 * (2.0 * b + (c - a) * f + (2.0 * a - 5.0 * b + 4.0 * c - d) * f * f
            + (3.0 * b - a - 3.0 * c + d) * f * f * f)
    };
    (
        Vec3::new(h(a.0.x, b.0.x, c.0.x, d.0.x), h(a.0.y, b.0.y, c.0.y, d.0.y), h(a.0.z, b.0.z, c.0.z, d.0.z)),
        h(a.1, b.1, c.1, d.1).max(0.005),
    )
}

pub fn build_bones(g: &Genome) -> Vec<Bone> {
    let seg = (g.spine.len() - 1) * 2;
    let mut out = Vec::new();
    for i in 0..seg {
        let (a, ra) = catmull(&g.spine, i as f32 / seg as f32);
        let (b, rb) = catmull(&g.spine, (i + 1) as f32 / seg as f32);
        out.push(Bone { a, b, ra, rb, parent: i as i32 - 1, group: 0 });
    }
    let mut group = 1;
    for l in &g.limbs {
        let (c, r) = catmull(&g.spine, l.at);
        let host = ((l.at * seg as f32) as usize).min(seg - 1) as i32;
        for s in [1.0f32, -1.0] {
            let m = Vec3::new(s, 1.0, 1.0);
            let root = c + Vec3::X * (s * l.side * r);
            let mut parent = host;
            for j in 0..l.joints.len() - 1 {
                out.push(Bone {
                    a: root + l.joints[j] * m,
                    b: root + l.joints[j + 1] * m,
                    ra: l.radii[j],
                    rb: l.radii[j + 1],
                    parent,
                    group,
                });
                parent = out.len() as i32 - 1;
            }
            group += 1;
        }
    }
    out
}

/// Расстояние до «круглого конуса» (капсула с разными радиусами на концах).
fn round_cone(p: Vec3, b: &Bone) -> f32 {
    let ba = b.b - b.a;
    let l2 = ba.length_squared().max(1e-8);
    let rr = b.ra - b.rb;
    let a2 = (l2 - rr * rr).max(1e-8);
    let il2 = 1.0 / l2;
    let pa = p - b.a;
    let y = pa.dot(ba);
    let z = y - l2;
    let x2 = (pa * l2 - ba * y).length_squared();
    let y2 = y * y * l2;
    let z2 = z * z * l2;
    let k = rr.signum() * rr * rr * x2;
    if z.signum() * a2 * z2 > k {
        return (x2 + z2).sqrt() * il2 - b.rb;
    }
    if y.signum() * a2 * y2 < k {
        return (x2 + y2).sqrt() * il2 - b.ra;
    }
    ((x2 * a2 * il2).sqrt() + y * rr) * il2 - b.ra
}

fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

/// Внутри одной конечности и с туловищем формы сливаются мягко, а две разные
/// конечности между собой нет: иначе бёдра и пальцы склеиваются в перепонку.
pub fn field(p: Vec3, bones: &[Bone]) -> f32 {
    let groups = bones.iter().map(|b| b.group).max().unwrap_or(0) as usize + 1;
    let mut d = [1e9f32; 32];
    for b in bones {
        let g = b.group as usize;
        d[g] = smin(d[g], round_cone(p, b), 0.35 * b.ra.max(b.rb));
    }
    let torso = d[0];
    let mut best = torso;
    for x in &d[1..groups] {
        best = best.min(smin(torso, *x, 0.10));
    }
    best
}

pub fn mesh(bones: &[Bone], voxel: f32) -> MeshOut {
    let mut lo = Vec3::splat(1e9);
    let mut hi = Vec3::splat(-1e9);
    for b in bones {
        lo = lo.min(b.a - b.ra).min(b.b - b.rb);
        hi = hi.max(b.a + b.ra).max(b.b + b.rb);
    }
    let lo = lo - voxel * 3.0;
    let n = ((hi + voxel * 3.0 - lo) / voxel).ceil();
    const B: usize = 8;
    let dim = [n.x as usize / B * B + B + 1, n.y as usize / B * B + B + 1, n.z as usize / B * B + B + 1];
    let (nx, ny) = (dim[0], dim[1]);
    let id = |x: usize, y: usize, z: usize| x + nx * (y + ny * z);
    let at = |x: usize, y: usize, z: usize| lo + Vec3::new(x as f32, y as f32, z as f32) * voxel;

    // Считаем поле только в блоках рядом с поверхностью.
    let blocks: Vec<[usize; 3]> = (0..(dim[2] - 1) / B)
        .flat_map(|z| (0..(dim[1] - 1) / B).flat_map(move |y| (0..(dim[0] - 1) / B).map(move |x| [x * B, y * B, z * B])))
        .collect();
    let half = B as f32 * 0.5;
    let reach = half * 3f32.sqrt() * voxel + 0.06;
    let live: Vec<([usize; 3], Vec<f32>)> = blocks
        .par_iter()
        .filter_map(|&[x, y, z]| {
            let c = at(x, y, z) + Vec3::splat(half * voxel);
            if field(c, bones).abs() > reach {
                return None;
            }
            // кости, которые вообще могут повлиять на блок
            let near: Vec<Bone> =
                bones.iter().filter(|b| b.group == 0 || round_cone(c, b) < reach + 0.15).copied().collect();
            let mut v = Vec::with_capacity((B + 1).pow(3));
            for k in 0..=B {
                for j in 0..=B {
                    for i in 0..=B {
                        v.push(field(at(x + i, y + j, z + k), &near));
                    }
                }
            }
            Some(([x, y, z], v))
        })
        .collect();
    let mut f = vec![f32::NAN; dim[0] * dim[1] * dim[2]];
    for ([x, y, z], v) in &live {
        let mut q = 0;
        for k in 0..=B {
            for j in 0..=B {
                for i in 0..=B {
                    f[id(x + i, y + j, z + k)] = v[q];
                    q += 1;
                }
            }
        }
    }

    // Surface nets: одна вершина на ячейку с переменой знака.
    let mut m = MeshOut::default();
    let mut vid = vec![u32::MAX; f.len()];
    for ([bx, by, bz], _) in &live {
        for z in *bz..bz + B {
            for y in *by..by + B {
                for x in *bx..bx + B {
                    let mut c = [0f32; 8];
                    let mut mask = 0;
                    for (q, v) in c.iter_mut().enumerate() {
                        *v = f[id(x + (q & 1), y + (q >> 1 & 1), z + (q >> 2))];
                        if *v < 0.0 {
                            mask |= 1 << q;
                        }
                    }
                    if mask == 0 || mask == 255 {
                        continue;
                    }
                    let (mut s, mut cnt) = (Vec3::ZERO, 0.0);
                    for a in 0..8usize {
                        for ax in 0..3 {
                            let b = a | 1 << ax;
                            if b != a && (c[a] < 0.0) != (c[b] < 0.0) {
                                let t = c[a] / (c[a] - c[b]);
                                let pa = Vec3::new((a & 1) as f32, (a >> 1 & 1) as f32, (a >> 2) as f32);
                                let mut e = Vec3::ZERO;
                                e[ax] = t;
                                s += pa + e;
                                cnt += 1.0;
                            }
                        }
                    }
                    vid[id(x, y, z)] = m.pos.len() as u32;
                    m.pos.push(at(x, y, z) + s / cnt * voxel);
                }
            }
        }
    }
    for ([bx, by, bz], _) in &live {
        for z in *bz..bz + B {
            for y in *by..by + B {
                for x in *bx..bx + B {
                    let v0 = f[id(x, y, z)];
                    let p = [x, y, z];
                    for ax in 0..3 {
                        let (u, w) = ((ax + 1) % 3, (ax + 2) % 3);
                        if p[u] == 0 || p[w] == 0 {
                            continue;
                        }
                        let mut q = p;
                        q[ax] += 1;
                        let v1 = f[id(q[0], q[1], q[2])];
                        if (v0 < 0.0) == (v1 < 0.0) {
                            continue;
                        }
                        let g = |du: usize, dw: usize| {
                            let mut c = p;
                            c[u] -= du;
                            c[w] -= dw;
                            vid[id(c[0], c[1], c[2])]
                        };
                        let (a, b, c, d) = (g(1, 1), g(0, 1), g(0, 0), g(1, 0));
                        if [a, b, c, d].contains(&u32::MAX) {
                            continue;
                        }
                        // Godot считает лицевой обход по часовой стрелке
                        if v0 < 0.0 {
                            m.idx.extend([a, c, b, a, d, c]);
                        } else {
                            m.idx.extend([a, b, c, a, c, d]);
                        }
                    }
                }
            }
        }
    }

    let e = voxel * 0.5;
    let extra: Vec<(Vec3, [u16; 4], [f32; 4])> = m
        .pos
        .par_iter()
        .map(|&p| {
            let g = Vec3::new(
                field(p + Vec3::X * e, bones) - field(p - Vec3::X * e, bones),
                field(p + Vec3::Y * e, bones) - field(p - Vec3::Y * e, bones),
                field(p + Vec3::Z * e, bones) - field(p - Vec3::Z * e, bones),
            );
            // Веса: близость к кости; чужие конечности отсекаются (правило соседства).
            let mut w: Vec<(f32, usize)> = bones
                .iter()
                .enumerate()
                .map(|(i, b)| (1.0 / (round_cone(p, b).max(0.0) / b.ra.max(b.rb) + 0.05).powi(3), i))
                .collect();
            w.sort_by(|a, b| b.0.total_cmp(&a.0));
            let main = w[0].1;
            let ok = |i: usize| {
                let (a, b) = (&bones[i], &bones[main]);
                a.group == b.group || a.group == 0 || b.group == 0
            };
            let top: Vec<_> = w.into_iter().filter(|x| ok(x.1)).take(4).collect();
            let sum: f32 = top.iter().map(|x| x.0).sum();
            let (mut bi, mut bw) = ([0u16; 4], [0f32; 4]);
            for (q, (v, i)) in top.iter().enumerate() {
                bi[q] = *i as u16;
                bw[q] = v / sum;
            }
            (g.normalize_or_zero(), bi, bw)
        })
        .collect();
    for (n, b, w) in extra {
        m.nrm.push(n);
        m.bones.push(b);
        m.weights.push(w);
    }
    m
}

/// Каждое ребро ровно у двух треугольников = поверхность замкнута.
pub fn open_edges(m: &MeshOut) -> usize {
    let mut e: Vec<(u32, u32)> = m
        .idx
        .chunks(3)
        .flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])])
        .map(|(a, b)| (a.min(b), a.max(b)))
        .collect();
    e.sort_unstable();
    e.chunk_by(|a, b| a == b).filter(|c| c.len() % 2 != 0).count()
}

pub fn sample() -> Genome {
    let v = Vec3::new;
    let leg = |at, z: f32, h: f32, back: f32| Limb {
        at,
        side: 0.62,
        joints: vec![v(0.0, 0.0, 0.0), v(0.10, -h * 0.38, z), v(0.11, -h * 0.72, z - back), v(0.12, -h * 0.97, z * 0.5), v(0.13, -h, z * 0.5 + 0.14)],
        radii: vec![0.17, 0.10, 0.062, 0.05, 0.035],
    };
    Genome {
        spine: vec![
            (v(0.0, 1.62, 1.42), 0.07),
            (v(0.0, 1.66, 1.18), 0.15),
            (v(0.0, 1.50, 0.92), 0.12),
            (v(0.0, 1.18, 0.55), 0.24),
            (v(0.0, 1.10, 0.10), 0.29),
            (v(0.0, 1.14, -0.40), 0.24),
            (v(0.0, 1.10, -0.85), 0.11),
            (v(0.0, 0.92, -1.35), 0.06),
            (v(0.0, 0.86, -1.90), 0.02),
        ],
        limbs: vec![leg(0.40, 0.06, 1.15, 0.10), leg(0.63, 0.14, 1.12, 0.26)],
    }
}

pub fn to_bytes(g: &Genome) -> Vec<u8> {
    postcard::to_allocvec(g).expect("описание всегда сериализуется")
}

/// Чужие байты не доверенные: разбираем и проверяем пределы.
pub fn from_bytes(b: &[u8]) -> Option<Genome> {
    if b.len() > 8192 {
        return None;
    }
    let g: Genome = postcard::from_bytes(b).ok()?;
    let fin = |v: &Vec3| v.is_finite() && v.length() < 20.0;
    let rad = |r: &f32| r.is_finite() && (0.005..3.0).contains(r);
    let ok = (4..=16).contains(&g.spine.len())
        && g.spine.iter().all(|(p, r)| fin(p) && rad(r))
        && g.limbs.len() <= 4
        && g.limbs.iter().all(|l| {
            (0.0..=1.0).contains(&l.at)
                && l.side.is_finite()
                && l.joints.len() == l.radii.len()
                && (2..=6).contains(&l.joints.len())
                && l.joints.iter().all(fin)
                && l.radii.iter().all(rad)
        });
    ok.then_some(g)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        assert_eq!(from_bytes(&to_bytes(&sample())), Some(sample()));
    }

    #[test]
    fn garbage_never_panics() {
        let good = to_bytes(&sample());
        for i in 0..good.len() {
            for x in [0u8, 1, 127, 255] {
                let mut b = good.clone();
                b[i] = x;
                let _ = from_bytes(&b);
                let _ = from_bytes(&b[..i]);
            }
        }
    }

    #[test]
    fn sample_is_closed() {
        let m = mesh(&build_bones(&sample()), 0.03);
        assert_eq!(open_edges(&m), 0);
        assert!(m.pos.iter().chain(&m.nrm).all(|v| v.is_finite()));
        assert!(m.weights.iter().all(|w| (w.iter().sum::<f32>() - 1.0).abs() < 1e-3));
    }
}
