//! Сетка кожи из поля расстояний (surface nets).
use crate::creature::{Creature, Near, Spotlight};
use glam::Vec3;
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};

const B: usize = 8;
const SIDE: usize = B + 1;

#[derive(Default, Clone)]
pub struct Mesh {
    pub pos: Vec<Vec3>,
    pub normal: Vec<Vec3>,
    /// Затенение складок: 1 = открытое место, 0 = глубокая щель.
    pub open: Vec<f32>,
    /// Место в покое: от него считается рисунок, чтобы он не плыл в позе.
    pub rest: Vec<Vec3>,
    pub skin: Vec<Spotlight>,
    pub index: Vec<u32>,
}

type Block = [i32; 3];

fn at(x: usize, y: usize, z: usize) -> usize {
    x + SIDE * (y + SIDE * z)
}

/// Шаг сетки: точный, когда ручку отпустили, и грубый, пока тянут.
pub fn cell_for(length: f32, draft: bool) -> f32 {
    let fine = (length / 190.0).clamp(0.007, 0.016);
    if draft { (fine * 2.4).min(0.034) } else { fine }
}

impl Mesh {
    /// Зверь целиком. Голова, кисти и стопы строятся мельче остального и заходят на
    /// тело внахлёст: обе сетки лежат на одной поверхности, поэтому шва не видно.
    pub fn build(c: &Creature, cell: f32, draft: bool) -> Mesh {
        let mut ups = c.close_ups();
        if draft {
            // пока тянут, пальцы и веки могут быть погрубее
            ups.iter_mut().for_each(|u| u.2 *= 1.45);
        }
        let mut parts: Vec<Mesh> = std::iter::once((None, cell))
            .chain(ups.iter().map(|u| (Some((u.0, u.1)), cell * u.2)))
            .collect::<Vec<_>>()
            .par_iter()
            .map(|(zone, cell)| Mesh::surface(c, *cell, *zone))
            .collect();
        let mut all = parts.remove(0);
        let gone: Vec<bool> = all.pos.iter().map(|p| ups.iter().any(|u| p.distance(u.0) < u.1 - 2.0 * cell)).collect();
        all.keep(|t| !t.iter().all(|i| gone[*i as usize]));
        for (m, u) in parts.iter_mut().zip(&ups) {
            let far: Vec<bool> = m.pos.iter().map(|p| p.distance(u.0) > u.1).collect();
            m.keep(|t| !t.iter().any(|i| far[*i as usize]));
        }
        for m in parts {
            all.join(m);
        }
        all.finish(c, cell);
        all
    }

    fn keep(&mut self, ok: impl Fn(&[u32]) -> bool) {
        self.index = self.index.chunks(3).filter(|t| ok(t)).flatten().copied().collect();
        let mut used = vec![false; self.pos.len()];
        for i in &self.index {
            used[*i as usize] = true;
        }
        self.retain(&used);
    }

    fn retain(&mut self, keep: &[bool]) {
        let mut to = vec![0; keep.len()];
        let mut n = 0;
        for (i, k) in keep.iter().enumerate() {
            to[i] = n;
            n += u32::from(*k);
        }
        let mut k = keep.iter();
        self.pos.retain(|_| *k.next().unwrap());
        if !self.normal.is_empty() {
            let mut k = keep.iter();
            self.normal.retain(|_| *k.next().unwrap());
        }
        self.index.retain(|i| keep[*i as usize]);
        for i in &mut self.index {
            *i = to[*i as usize];
        }
    }

    fn join(&mut self, o: Mesh) {
        let base = self.pos.len() as u32;
        self.pos.extend(o.pos);
        self.normal.extend(o.normal);
        self.index.extend(o.index.iter().map(|i| i + base));
    }

    /// Затенение, приметы кожи и поза.
    fn finish(&mut self, c: &Creature, cell: f32) {
        let done: Vec<(f32, Spotlight, Vec3, Vec3)> = self
            .pos
            .par_iter()
            .zip(&self.normal)
            .map(|(p, n)| {
                let near = c.near(*p, 0.17, cell);
                let open = [0.012f32, 0.035, 0.08, 0.16].iter().map(|h| (c.field(*p + *n * *h, &near) / h).clamp(0.0, 1.0)).sum::<f32>() / 4.0;
                let mut k = c.describe(*p, *n, &near);
                let (q, m) = c.posed(*p, *n, k.s);
                k.flow = c.posed(*p, k.flow, k.s).1;
                (open, k, q, m)
            })
            .collect();
        self.rest = std::mem::take(&mut self.pos);
        self.normal.clear();
        for (o, k, p, n) in done {
            self.open.push(o);
            self.skin.push(k);
            self.pos.push(p);
            self.normal.push(n);
        }
    }

    /// Замкнутая поверхность всего тела или той его части, что внутри шара `zone`.
    pub fn surface(f: &Creature, cell: f32, zone: Option<(Vec3, f32)>) -> Mesh {
        let (mut lo, mut hi) = f.bounds();
        if let Some((c, r)) = zone {
            lo = lo.max(c - r - cell * 2.0);
            hi = hi.min(c + r + cell * 2.0);
        }
        let origin = lo - cell * 1.37;
        let n = ((hi - origin) / (cell * B as f32)).ceil().as_ivec3() + 1;
        let point = |b: Block, x: usize, y: usize, z: usize| {
            origin
                + Vec3::new((b[0] * B as i32) as f32 + x as f32, (b[1] * B as i32) as f32 + y as f32, (b[2] * B as i32) as f32 + z as f32)
                    * cell
        };
        let half = cell * B as f32 * 0.5;
        let centre = |b: &Block| point(*b, 0, 0, 0) + Vec3::splat(half);
        let sample = |b: &Block, near: &Near| -> Option<(Block, Vec<f32>)> {
            let mut v = Vec::with_capacity(SIDE * SIDE * SIDE);
            for z in 0..SIDE {
                for y in 0..SIDE {
                    for x in 0..SIDE {
                        v.push(f.field(point(*b, x, y, z), near));
                    }
                }
            }
            let inside = v.iter().filter(|d| **d < 0.0).count();
            (inside > 0 && inside < v.len()).then_some((*b, v))
        };
        let around = |b: &Block| f.near(centre(b), half * 1.733, cell);
        let all: Vec<Block> =
            (0..n.z).flat_map(|z| (0..n.y).flat_map(move |y| (0..n.x).map(move |x| [x, y, z]))).collect();
        // Дешёвый отсев: блок, чей центр далеко внутри или снаружи, поверхности почти наверняка не содержит.
        let mut live: Vec<(Block, Vec<f32>)> = all
            .par_iter()
            .filter_map(|b| {
                let near = around(b);
                (f.field(centre(b), &near).abs() < half * 1.733 * 2.2 + cell * 4.0).then(|| sample(b, &near)).flatten()
            })
            .collect();
        // «Почти» проверяем: если поверхность уходит через грань в пропущенный блок, берём и его.
        let mut seen: HashSet<Block> = live.iter().map(|(b, _)| *b).collect();
        let mut fresh = 0;
        while fresh < live.len() {
            let mut next = vec![];
            for (b, v) in &live[fresh..] {
                for ax in 0..3 {
                    for (side, step) in [(0, -1), (B, 1)] {
                        let mut k = *b;
                        k[ax] += step;
                        if seen.contains(&k) || zone.is_some() && (k[ax] < 0 || k[ax] >= n[ax]) {
                            continue;
                        }
                        let face = |i: usize, j: usize| {
                            let mut c = [0; 3];
                            c[ax] = side;
                            c[(ax + 1) % 3] = i;
                            c[(ax + 2) % 3] = j;
                            v[at(c[0], c[1], c[2])] < 0.0
                        };
                        let first = face(0, 0);
                        if (0..SIDE * SIDE).any(|q| face(q % SIDE, q / SIDE) != first) {
                            seen.insert(k);
                            next.push(k);
                        }
                    }
                }
            }
            fresh = live.len();
            live.extend(next.par_iter().filter_map(|b| sample(b, &around(b))).collect::<Vec<_>>());
        }

        let mut m = Mesh::default();
        let mut own: HashMap<Block, Vec<u32>> = HashMap::with_capacity(live.len());
        for (b, v) in &live {
            let mut ids = vec![u32::MAX; B * B * B];
            for z in 0..B {
                for y in 0..B {
                    for x in 0..B {
                        let c: [f32; 8] = std::array::from_fn(|q| v[at(x + (q & 1), y + (q >> 1 & 1), z + (q >> 2))]);
                        let mask = c.iter().filter(|d| **d < 0.0).count();
                        if mask == 0 || mask == 8 {
                            continue;
                        }
                        let (mut sum, mut cnt) = (Vec3::ZERO, 0.0);
                        for a in 0..8usize {
                            for ax in 0..3 {
                                let e = a | 1 << ax;
                                if e != a && (c[a] < 0.0) != (c[e] < 0.0) {
                                    let mut q = Vec3::new((a & 1) as f32, (a >> 1 & 1) as f32, (a >> 2) as f32);
                                    q[ax] += c[a] / (c[a] - c[e]);
                                    sum += q;
                                    cnt += 1.0;
                                }
                            }
                        }
                        ids[x + B * (y + B * z)] = m.pos.len() as u32;
                        m.pos.push(point(*b, x, y, z) + sum / cnt * cell);
                    }
                }
            }
            own.insert(*b, ids);
        }
        let vertex = |b: &Block, c: [i32; 3]| -> Option<u32> {
            let s = B as i32;
            let k = [b[0] + c[0].div_euclid(s), b[1] + c[1].div_euclid(s), b[2] + c[2].div_euclid(s)];
            let l = [c[0].rem_euclid(s) as usize, c[1].rem_euclid(s) as usize, c[2].rem_euclid(s) as usize];
            let id = own.get(&k)?[l[0] + B * (l[1] + B * l[2])];
            (id != u32::MAX).then_some(id)
        };
        m.index = live
            .par_iter()
            .flat_map_iter(|(b, v)| {
                let mut out = vec![];
                for z in 0..B {
                    for y in 0..B {
                        for x in 0..B {
                            let v0 = v[at(x, y, z)];
                            for ax in 0..3 {
                                let mut q = [x, y, z];
                                q[ax] += 1;
                                let v1 = v[at(q[0], q[1], q[2])];
                                if (v0 < 0.0) == (v1 < 0.0) {
                                    continue;
                                }
                                let (u, w) = ((ax + 1) % 3, (ax + 2) % 3);
                                let g = |du: i32, dw: i32| {
                                    let mut c = [x as i32, y as i32, z as i32];
                                    c[u] -= du;
                                    c[w] -= dw;
                                    vertex(b, c)
                                };
                                if let (Some(a), Some(b), Some(c), Some(d)) = (g(1, 1), g(0, 1), g(0, 0), g(1, 0)) {
                                    // Godot считает лицевым обход по часовой стрелке.
                                    out.extend(if v0 < 0.0 { [a, c, b, a, d, c] } else { [a, b, c, a, c, d] });
                                }
                            }
                        }
                    }
                }
                out
            })
            .collect();
        m.drop_crumbs();
        // Подтягиваем точки к настоящей поверхности и берём нормаль оттуда же.
        let e = cell * 0.6;
        let done: Vec<(Vec3, Vec3)> = m
            .pos
            .par_iter()
            .map(|&p| {
                let near = f.near(p, cell * 2.0, cell);
                let grad = |p: Vec3| {
                    let d = |v: Vec3| f.field(p + v * e, &near) - f.field(p - v * e, &near);
                    Vec3::new(d(Vec3::X), d(Vec3::Y), d(Vec3::Z)) / (2.0 * e)
                };
                let g = grad(p);
                let step = f.field(p, &near) / g.length_squared().max(0.25);
                let p = p - (g * step).clamp_length_max(cell * 0.45);
                (p, grad(p).normalize_or(Vec3::Y))
            })
            .collect();
        m.pos.clear();
        for (p, n) in done {
            m.pos.push(p);
            m.normal.push(n);
        }
        m
    }

    /// Рёбра, у которых не два треугольника. Ноль значит, что поверхность без дыр.
    pub fn open_edges(&self) -> usize {
        let mut e: Vec<(u32, u32)> = self
            .index
            .chunks(3)
            .flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])])
            .map(|(a, b)| (a.min(b), a.max(b)))
            .collect();
        e.sort_unstable();
        e.chunk_by(|a, b| a == b).filter(|c| c.len() % 2 != 0).count()
    }

    /// Для каждой точки номер куска, которому она принадлежит.
    fn islands(&self) -> Vec<u32> {
        fn root(up: &mut [u32], mut i: u32) -> u32 {
            while up[i as usize] != i {
                up[i as usize] = up[up[i as usize] as usize];
                i = up[i as usize];
            }
            i
        }
        let mut up: Vec<u32> = (0..self.pos.len() as u32).collect();
        for t in self.index.chunks(3) {
            for k in [t[1], t[2]] {
                let (a, b) = (root(&mut up, t[0]), root(&mut up, k));
                up[a as usize] = b;
            }
        }
        (0..up.len() as u32).map(|i| root(&mut up, i)).collect()
    }

    /// В тесной складке иногда остаётся капля в одну-две ячейки. Настоящий оторванный
    /// кусок больше, его эта уборка не прячет: на нём упадёт проверка.
    fn drop_crumbs(&mut self) {
        let island = self.islands();
        let mut size = vec![0u32; island.len()];
        for i in &island {
            size[*i as usize] += 1;
        }
        let keep: Vec<bool> = island.iter().map(|i| size[*i as usize] > 48).collect();
        if keep.iter().all(|k| *k) {
            return;
        }
        self.retain(&keep);
    }

    /// Сколько отдельных кусков в сетке. У живого тела ровно один.
    pub fn pieces(&self) -> usize {
        self.islands().iter().enumerate().filter(|(i, r)| *i as u32 == **r).count()
    }

    /// Коробки кусков, от большого к малому: чтобы понять, что отвалилось.
    pub fn piece_boxes(&self) -> Vec<(usize, Vec3, Vec3)> {
        let mut all = std::collections::BTreeMap::new();
        for (p, r) in self.pos.iter().zip(self.islands()) {
            let e = all.entry(r).or_insert((0, Vec3::MAX, Vec3::MIN));
            *e = (e.0 + 1, e.1.min(*p), e.2.max(*p));
        }
        let mut v: Vec<_> = all.into_values().collect();
        v.sort_by_key(|b| std::cmp::Reverse(b.0));
        v
    }

    /// Объём в кубометрах.
    pub fn volume(&self) -> f32 {
        let v = |i: u32| self.pos[i as usize];
        -self.index.chunks(3).map(|t| v(t[0]).dot(v(t[1]).cross(v(t[2]))) as f64 / 6.0).sum::<f64>() as f32
    }
}
