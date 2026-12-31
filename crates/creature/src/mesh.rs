//! Сетка кожи из поля расстояний (surface nets).
use crate::creature::{Creature, Near, Spotlight};
use crate::form::smooth;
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
    pub skin: Vec<Spotlight>,
    pub index: Vec<u32>,
}

type Block = [i32; 3];

/// Спрашивает, не пора ли бросить: тело уже другое, и эта сетка никому не нужна.
pub type Stop<'a> = &'a (dyn Fn() -> bool + Sync);

pub const NEVER: Stop<'static> = &|| false;

fn at(x: usize, y: usize, z: usize) -> usize {
    x + SIDE * (y + SIDE * z)
}

/// Шаг сетки: точный, когда ручку отпустили, и грубый, пока тянут.
pub fn cell_for(length: f32, draft: bool) -> f32 {
    let fine = (length / 190.0).clamp(0.007, 0.016);
    if draft { (fine * 2.4).min(0.034) } else { fine }
}

/// Как отдельная часть держится за тело вокруг.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cling {
    /// Летит в руке: только она сама с узкой кромкой.
    Air,
    /// Лежит на теле и едет по нему целиком, вместе со всей кожей, которую меняет вокруг себя.
    Laid,
    /// Сидит на своём месте: та же кожа держится и за тело, как у зверя целиком.
    Sewn,
}

/// Насколько край одной сетки утоплен под другую, которая лежит на том же месте, в клетках.
/// Без этого обе спорят за одни и те же точки экрана и рябят.
const SINK: f32 = 0.35;

/// Куски поверхности с прошлого раза: пока несут глаз, лапы пересчитывать незачем.
#[derive(Default)]
pub struct Cache(HashMap<u64, Mesh>);

impl Mesh {
    pub fn build(c: &Creature, cell: f32, draft: bool) -> Mesh {
        Mesh::rebuild(c, cell, draft, &mut Cache::default(), NEVER)
    }

    /// Зверь целиком. Голова, кисти и стопы строятся мельче остального и заходят на
    /// тело внахлёст: обе сетки лежат на одной поверхности, поэтому шва не видно.
    pub fn rebuild(c: &Creature, cell: f32, draft: bool, cache: &mut Cache, stop: Stop) -> Mesh {
        let mut ups = c.close_ups();
        if draft {
            // пока тянут, пальцы и веки могут быть погрубее
            ups.iter_mut().for_each(|u| u.2 = (u.2 * 2.0).min(cell));
        }
        let old = &cache.0;
        let made: Vec<(u64, Mesh)> = std::iter::once((None, cell))
            .chain(ups.iter().map(|u| (Some((u.0, u.1)), u.2)))
            .collect::<Vec<_>>()
            .par_iter()
            .enumerate()
            .map(|(j, (zone, k))| {
                // то, что займёт более мелкая сетка, незачем и считать
                let holes: Vec<(Vec3, f32)> = ups[..if j == 0 { ups.len() } else { j - 1 }].iter().map(|u| (u.0, u.1 - 2.0 * k)).collect();
                let print = c.print(*zone, *k, &holes);
                if stop() {
                    return (print, Mesh::default());
                }
                (print, old.get(&print).cloned().unwrap_or_else(|| Mesh::surface(c, *k, *zone, &holes, None, stop)))
            })
            .collect();
        if stop() {
            return Mesh::default();
        }
        let mut parts: Vec<Mesh> = made.iter().map(|m| m.1.clone()).collect();
        cache.0 = made.into_iter().collect();
        let mut all = parts.remove(0);
        let gone: Vec<bool> = all.pos.iter().map(|p| ups.iter().any(|u| p.distance(u.0) < u.1 - 2.0 * cell)).collect();
        all.keep(|t| !t.iter().all(|i| gone[*i as usize]));
        // крупная сетка заходит под мелкую чуть глубже кожи
        let under = |m: &Mesh, ups: &[(Vec3, f32, f32)], cell: f32| -> Vec<f32> {
            m.pos.iter().map(|p| ups.iter().map(|u| smooth(0.0, 0.8 * cell, u.1 - 2.0 * u.2 - p.distance(u.0))).fold(0.0, f32::max) * SINK * cell).collect()
        };
        let mut sink = under(&all, &ups, cell);
        // места отсортированы от мелкой сетки к крупной: мелкая вырезает себе место в крупной
        parts.par_iter_mut().enumerate().for_each(|(j, m)| {
            let u = &ups[j];
            let out: Vec<u8> = m.pos.iter().map(|p| if p.distance(u.0) > u.1 { 2 } else { u8::from(ups[..j].iter().any(|v| p.distance(v.0) < v.1 - 2.0 * u.2)) }).collect();
            m.keep(|t| !t.iter().any(|i| out[*i as usize] == 2) && !t.iter().all(|i| out[*i as usize] == 1));
        });
        for (j, m) in parts.into_iter().enumerate() {
            sink.extend(under(&m, &ups[..j], ups[j].2));
            all.join(m);
        }
        all.finish(c, cell, stop);
        all.sink(&sink);
        all
    }

    /// Опускает точки под кожу на столько метров. Шерсть там не растёт: она уже есть на той сетке, что сверху.
    fn sink(&mut self, by: &[f32]) {
        if self.skin.len() != by.len() {
            return;
        }
        for i in (0..by.len()).filter(|i| by[*i] > 0.0) {
            self.pos[i] -= self.normal[i] * by[i];
            self.skin[i].fur = 0.0;
        }
    }

    /// Только отмеченные части, каждая со своей кромкой кожи: их несут по телу, пока само тело ждёт.
    pub fn parts(c: &Creature, cell: f32, who: &(dyn Fn(usize) -> bool + Sync), cling: Cling, stop: Stop) -> Mesh {
        let wide = cling != Cling::Air;
        let glass = c.mirror();
        // левая половина пары это отражённая правая, если тело вокруг них одинаковое
        let copied = |k: usize| c.solids[k].flip && c.grown[c.solids[k].piece].flips.len() == 2 && c.even(k);
        let made: Vec<Mesh> = (0..c.solids.len())
            .into_par_iter()
            .filter(|k| who(c.solids[*k].piece) && !copied(*k))
            .map(|k| {
                let s = &c.solids[k];
                let up = c.close_up(k);
                let must = Some((k as u16, wide));
                let mut m = Mesh::default();
                let mut sink = vec![];
                // вместо грубой основы только то место, до которого достаёт часть
                if up.is_none() || c.beyond(k) {
                    let holes: Vec<(Vec3, f32)> = up.iter().map(|u| (u.0, u.1 - 2.0 * cell)).collect();
                    m = Mesh::surface(c, cell, Some((s.centre, s.reach)), &holes, must, stop);
                    let gone: Vec<bool> = m.pos.iter().map(|p| holes.iter().any(|h| p.distance(h.0) < h.1)).collect();
                    m.keep(|t| !t.iter().all(|i| gone[*i as usize]));
                    sink = m.pos.iter().map(|p| up.map_or(0.0, |u| smooth(0.0, 0.8 * cell, u.1 - 2.0 * u.2 - p.distance(u.0)) * SINK * cell)).collect();
                }
                if let Some(u) = up {
                    let mut near = Mesh::surface(c, u.2, Some((u.0, u.1)), &[], must, stop);
                    let out: Vec<bool> = near.pos.iter().map(|p| p.distance(u.0) > u.1).collect();
                    near.keep(|t| !t.iter().any(|i| out[*i as usize]));
                    sink.resize(m.pos.len() + near.pos.len(), 0.0);
                    m.join(near);
                }
                let mine: Vec<bool> = m.pos.par_iter().map(|p| { let (far, soft) = c.own(k, *p, wide); far < soft + 2.0 * cell }).collect();
                let mut kept = m.keep(|t| t.iter().any(|i| mine[*i as usize])).into_iter();
                sink.retain(|_| kept.next().unwrap());
                m.finish(c, cell, stop);
                if stop() {
                    return Mesh::default();
                }
                let own = crate::creature::Owner { part: s.piece as u8 + 1, flip: s.flip };
                let mine: Vec<bool> = m.skin.iter().map(|k| if wide { c.share(s, &k.bind) > 0.004 } else { k.owner == own }).collect();
                // самая кромка лежит уже на чужой коже: она уходит под неё
                sink.iter_mut().zip(&mine).filter(|(_, m)| !**m).for_each(|(s, _)| *s = SINK * cell);
                m.sink(&sink);
                m.keep(|t| t.iter().any(|i| mine[*i as usize]));
                if cling != Cling::Sewn {
                    // кромка тоже едет с частью, а не держится за соседей
                    m.skin.iter_mut().for_each(|k| k.owner = own);
                }
                if let Some(o) = (0..c.solids.len()).find(|o| c.solids[*o].piece == s.piece && copied(*o)) {
                    debug_assert!(c.solids[o].flip != s.flip);
                    let twin = m.mirrored(c, &glass);
                    m.join(twin);
                }
                m
            })
            .collect();
        let mut all = Mesh::default();
        for m in made {
            all.join(m);
        }
        all
    }

    /// Отражение: та же часть с другой стороны, на своих костях. `glass`: какая кость какой отвечает.
    fn mirrored(&self, c: &Creature, glass: &[u8]) -> Mesh {
        let f = |p: &Vec3| crate::creature::flip(*p, true);
        let skin = self.skin.iter().map(|k| {
            let mut k = *k;
            k.flow = f(&k.flow);
            k.owner.flip ^= k.owner.part > 0 && c.grown[k.owner.part as usize - 1].flips.len() == 2;
            k.bind.bone = k.bind.bone.map(|b| glass[b as usize]);
            k
        });
        Mesh { pos: self.pos.iter().map(f).collect(), normal: self.normal.iter().map(f).collect(), open: self.open.clone(), skin: skin.collect(), index: self.index.chunks(3).flat_map(|t| [t[0], t[2], t[1]]).collect() }
    }

    /// Оставляет только эти треугольники. Отдаёт, какие точки остались.
    fn keep(&mut self, ok: impl Fn(&[u32]) -> bool) -> Vec<bool> {
        self.index = self.index.chunks(3).filter(|t| ok(t)).flatten().copied().collect();
        let mut used = vec![false; self.pos.len()];
        for i in &self.index {
            used[*i as usize] = true;
        }
        self.retain(&used);
        used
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
        if !self.skin.is_empty() {
            let (mut a, mut b) = (keep.iter(), keep.iter());
            self.open.retain(|_| *a.next().unwrap());
            self.skin.retain(|_| *b.next().unwrap());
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
        self.open.extend(o.open);
        self.skin.extend(o.skin);
        self.index.extend(o.index.iter().map(|i| i + base));
    }

    /// Затенение и приметы кожи.
    #[doc(hidden)]
    pub fn finish(&mut self, c: &Creature, cell: f32, stop: Stop) {
        // соседей ищем один раз на кубик, а не для каждой точки
        const CUBE: f32 = 0.05;
        let mut cubes: HashMap<glam::IVec3, Vec<u32>> = HashMap::new();
        for (i, p) in self.pos.iter().enumerate() {
            cubes.entry((*p / CUBE).floor().as_ivec3()).or_default().push(i as u32);
        }
        let cubes: Vec<_> = cubes.into_iter().collect();
        let mut done = vec![(0.0, Spotlight::default()); self.pos.len()];
        let found: Vec<Vec<(u32, f32, Spotlight)>> = cubes
            .par_iter()
            .map(|(k, ids)| {
                if stop() {
                    return vec![];
                }
                let mid = (k.as_vec3() + 0.5) * CUBE;
                let near = c.near(mid, 0.17 + CUBE * 0.87, cell);
                let close = c.near(mid, 0.05 + CUBE * 0.87, cell);
                ids.iter()
                    .map(|i| {
                        let (p, n) = (self.pos[*i as usize], self.normal[*i as usize]);
                        let open = [0.012f32, 0.035, 0.08, 0.16].iter().map(|h| (c.field(p + n * *h, if *h < 0.05 { &close } else { &near }) / h).clamp(0.0, 1.0)).sum::<f32>() / 4.0;
                        (*i, open, c.describe(p, n, &close))
                    })
                    .collect()
            })
            .collect();
        for (i, o, s) in found.into_iter().flatten() {
            done[i as usize] = (o, s);
        }
        (self.open, self.skin) = done.into_iter().unzip();
    }

    /// Замкнутая поверхность всего тела или той его части, что внутри шара `zone`.
    pub fn surface(f: &Creature, cell: f32, zone: Option<(Vec3, f32)>, holes: &[(Vec3, f32)], must: Option<(u16, bool)>, stop: Stop) -> Mesh {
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
        let around = |b: &Block| f.near(centre(b), half * 1.733, cell);
        // когда нужна одна часть, места, где её нет, пропускаем
        let idle = |b: &Block, n: &Near| {
            stop() || must.is_some_and(|(k, wide)| !n.has(k) || {
                let (far, soft) = f.own(k as usize, centre(b), wide);
                // у сплющенных частей расстояние завышено
                far > half * 1.733 * 1.9 + soft + 2.0 * cell
            })
        };
        // блок целиком за краем своего места или целиком под чужой мелкой сеткой
        let spare = |b: &Block| {
            let c = centre(b);
            let r = half * 1.733;
            zone.is_some_and(|z| c.distance(z.0) > z.1 + r + cell * 2.0) || holes.iter().any(|h| c.distance(h.0) + r + cell * 3.0 < h.1)
        };
        let sample = |b: &Block, near: Near| -> Option<(Block, Vec<f32>, Near)> {
            const H: usize = B / 2;
            // восьмушки, где поверхности быть не может, целиком внутри или снаружи
            let calm: [f32; 8] = std::array::from_fn(|q| {
                let d = f.wary(point(*b, H / 2 + H * (q & 1), H / 2 + H * (q >> 1 & 1), H / 2 + H * (q >> 2)), &near);
                if d.abs() > half * 0.5 * 1.733 * 2.6 + cell * 2.0 { d } else { 0.0 }
            });
            let mut v = Vec::with_capacity(SIDE * SIDE * SIDE);
            for z in 0..SIDE {
                for y in 0..SIDE {
                    for x in 0..SIDE {
                        let side = |k: usize| [k.min(B - 1) / H, k.saturating_sub(1) / H];
                        let (sx, sy, sz) = (side(x), side(y), side(z));
                        let q = [sx[0] + 2 * (sy[0] + 2 * sz[0]), sx[1] + 2 * (sy[1] + 2 * sz[1])];
                        let mixed = x == H || y == H || z == H;
                        let known = if mixed {
                            let mut k = calm[q[0]];
                            for a in 0..8 {
                                if calm[sx[a & 1] + 2 * (sy[a >> 1 & 1] + 2 * sz[a >> 2])] == 0.0 {
                                    k = 0.0;
                                }
                            }
                            k
                        } else {
                            calm[q[0]]
                        };
                        v.push(if known != 0.0 { known } else { f.field(point(*b, x, y, z), &near) });
                    }
                }
            }
            let inside = v.iter().filter(|d| **d < 0.0).count();
            (inside > 0 && inside < v.len()).then_some((*b, v, near))
        };
        let all: Vec<Block> =
            (0..n.z).flat_map(|z| (0..n.y).flat_map(move |y| (0..n.x).map(move |x| [x, y, z]))).collect();
        // Дешёвый отсев: блок, чей центр далеко внутри или снаружи, поверхности почти наверняка не содержит.
        let mut live: Vec<(Block, Vec<f32>, Near)> = all
            .par_iter()
            .filter(|b| !spare(b))
            .filter_map(|b| {
                let near = around(b);
                if idle(b, &near) {
                    return None;
                }
                (f.wary(centre(b), &near).abs() < half * 1.733 * 2.2 + cell * 4.0).then(|| sample(b, near)).flatten()
            })
            .collect();
        // «Почти» проверяем: если поверхность уходит через грань в пропущенный блок, берём и его.
        let mut seen: HashSet<Block> = live.iter().map(|(b, ..)| *b).collect();
        let mut fresh = 0;
        while fresh < live.len() {
            let mut next = vec![];
            for (b, v, _) in &live[fresh..] {
                for ax in 0..3 {
                    for (side, step) in [(0, -1), (B, 1)] {
                        let mut k = *b;
                        k[ax] += step;
                        if seen.contains(&k) || zone.is_some() && (k[ax] < 0 || k[ax] >= n[ax]) || spare(&k) {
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
            live.extend(next.par_iter().filter_map(|b| Some(around(b)).filter(|n| !idle(b, n)).and_then(|n| sample(b, n))).collect::<Vec<_>>());
        }

        if stop() {
            return Mesh::default();
        }
        let mut m = Mesh::default();
        let mut own: HashMap<Block, Vec<u32>> = HashMap::with_capacity(live.len());
        // у каждой точки: её блок и наклон поля в её ячейке
        let mut hint: Vec<(u32, Vec3)> = vec![];
        for (i, (b, v, _)) in live.iter().enumerate() {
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
                        let g = |ax: usize| (0..8).map(|a| if a >> ax & 1 == 1 { c[a] } else { -c[a] }).sum::<f32>() / (4.0 * cell);
                        hint.push((i as u32, Vec3::new(g(0), g(1), g(2))));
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
            .flat_map_iter(|(b, v, _)| {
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
        m.drop_crumbs(&mut hint);
        // Подтягиваем точки к настоящей поверхности и берём нормаль оттуда же.
        let e = cell * 0.42;
        let done: Vec<(Vec3, Vec3)> = m
            .pos
            .par_iter()
            .zip(&hint)
            .map(|(&p, (b, g))| {
                let near = &live[*b as usize].2;
                let step = f.field(p, near) / g.length_squared().max(0.25);
                let p = p - (*g * step).clamp_length_max(cell * 0.45);
                // четыре пробы по углам тетраэдра вместо шести по осям
                let n: Vec3 = [Vec3::new(1.0, 1.0, 1.0), Vec3::new(1.0, -1.0, -1.0), Vec3::new(-1.0, 1.0, -1.0), Vec3::new(-1.0, -1.0, 1.0)].iter().map(|v| *v * f.field(p + *v * e, near)).sum();
                (p, n.normalize_or(Vec3::Y))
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
    fn drop_crumbs(&mut self, hint: &mut Vec<(u32, Vec3)>) {
        let island = self.islands();
        let mut size = vec![0u32; island.len()];
        for i in &island {
            size[*i as usize] += 1;
        }
        let keep: Vec<bool> = island.iter().map(|i| size[*i as usize] > 48).collect();
        if keep.iter().all(|k| *k) {
            return;
        }
        let mut k = keep.iter();
        hint.retain(|_| *k.next().unwrap());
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

    /// Масса, кг, центр тяжести и докуда вперёд достаёт морда. Мясо чуть легче воды, рог и коготь вдвое тяжелее.
    pub fn weigh(&self, c: &Creature) -> (f32, Vec3, f32) {
        let (a, b) = (moment(&self.pos, &self.index), moment(&c.hard.pos, &c.hard.solid()));
        let (m, k) = (a.0 * 1000.0, b.0.max(0.0) * 1900.0);
        let front = c.torso.section_at(0.0).0;
        // рога и усы не в счёт: голова упирается лбом и мордой
        let nose = self.pos.iter().filter(|p| p.x.abs() < 0.10 && (p.y - front.y).abs() < 0.30).map(|p| p.z).fold(front.z, f32::max);
        (m + k, (a.1 * 1000.0 + if b.0 > 0.0 { b.1 * 1900.0 } else { Vec3::ZERO }) / (m + k).max(1e-3), nose.min(front.z + 0.7))
    }

    /// Объём в кубометрах.
    pub fn volume(&self) -> f32 {
        let v = |i: u32| self.pos[i as usize];
        -self.index.chunks(3).map(|t| v(t[0]).dot(v(t[1]).cross(v(t[2]))) as f64 / 6.0).sum::<f64>() as f32
    }
}

/// Объём замкнутой сетки и объём, умноженный на его середину.
fn moment(pos: &[Vec3], index: &[u32]) -> (f32, Vec3) {
    let (mut all, mut sum) = (0.0f64, glam::DVec3::ZERO);
    for t in index.chunks_exact(3) {
        let [a, b, c] = [pos[t[0] as usize], pos[t[1] as usize], pos[t[2] as usize]];
        let v = -f64::from(a.dot(b.cross(c))) / 6.0;
        all += v;
        sum += ((a + b + c) / 4.0).as_dvec3() * v;
    }
    (all as f32, sum.as_vec3())
}
