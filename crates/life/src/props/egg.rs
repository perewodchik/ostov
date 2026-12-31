//! Яйцо, из которого вылупляется зверь. Скорлупа сразу собрана из осколков: пока они на местах, швов нет,
//! потому что на изломе у соседей одни и те же точки и одни и те же нормали. Трещины шейдер рисует по тем же изломам.
//! Высота яйца 1, середина в нуле, тупой конец внизу, вылупляется в сторону +Z.
use super::*;
use std::collections::HashMap;

/// Толщина скорлупы при высоте 1.
pub const THICK: f32 = 0.0125;
/// Отсюда идёт первая трещина.
const HATCH: Vec3 = Vec3::new(0.10, 0.52, 0.85);
const MANY: usize = 38;

/// Осколок: всё, что нужно, чтобы он упал и лёг.
pub struct Shard {
    pub mid: Vec3,
    /// Куда смотрит снаружи.
    pub out: Vec3,
    /// Крайние точки: ими он касается земли.
    pub hull: Vec<Vec3>,
    /// Куда у лежащего смотрит низ: когда лежит чашкой и когда крышкой.
    pub down: [Vec3; 2],
    /// Когда трещины обойдут его кругом, как в [`Egg::shape`] uv.y.
    pub when: f32,
    pub size: f32,
}

/// Сетка: uv = расстояние до излома и когда до него дойдёт трещина (0..1, больше 1 не трескается до самого развала),
/// what = номер осколка и сторона (0 снаружи, 1 изнутри, 2 излом), color = глубина в изломе, случайное число, край, 1.
pub struct Egg {
    pub shape: Shape,
    pub shards: Vec<Shard>,
}

fn lump3(p: Vec3, f: f32, seed: u32) -> Vec3 {
    Vec3::new(lump(p, f, seed), lump(p, f, seed + 31), lump(p, f, seed + 67))
}

/// Форма: точка скорлупы в направлении `d`. Ни одно яйцо не круглое точно, поэтому бока чуть гуляют.
fn form(d: Vec3, seed: u32) -> Vec3 {
    let d = d.normalize();
    let r = 0.372 * (1.0 - 0.150 * d.y - 0.035 * d.y * d.y);
    let k = 1.0 + 0.034 * lump(d, 1.3, seed + 5) + 0.007 * lump(d, 5.0, seed + 9);
    Vec3::new(d.x * r * 1.012, d.y * 0.5, d.z * r * 0.99) * k
}

fn face(d: Vec3, seed: u32) -> Vec3 {
    let a = d.any_orthonormal_vector();
    let b = d.cross(a);
    let g = |t: Vec3| form(d + t * 0.004, seed) - form(d - t * 0.004, seed);
    let n = g(a).cross(g(b)).normalize_or(d);
    if n.dot(d) < 0.0 { -n } else { n }
}

/// Шар из ровных треугольников: каждая грань двадцатигранника поделена на `n`.
fn globe(n: usize, r: &mut Dice) -> (Vec<Vec3>, Vec<[usize; 3]>) {
    let g = (1.0 + 5f32.sqrt()) / 2.0;
    let c: Vec<Vec3> = [[-1.0, g, 0.0], [1.0, g, 0.0], [-1.0, -g, 0.0], [1.0, -g, 0.0], [0.0, -1.0, g], [0.0, 1.0, g], [0.0, -1.0, -g], [0.0, 1.0, -g], [g, 0.0, -1.0], [g, 0.0, 1.0], [-g, 0.0, -1.0], [-g, 0.0, 1.0]]
        .into_iter().map(|v| Vec3::from(v).normalize()).collect();
    let f = [[0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8], [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1]];
    let mut own: HashMap<[i32; 3], usize> = HashMap::new();
    let (mut dots, mut tris) = (vec![], vec![]);
    for t in f {
        let mut id = |i: usize, j: usize| {
            let p = (c[t[0]] * (n - i - j) as f32 + c[t[1]] * i as f32 + c[t[2]] * j as f32).normalize();
            *own.entry((p * 20000.0).round().as_ivec3().to_array()).or_insert_with(|| {
                dots.push(p);
                dots.len() - 1
            })
        };
        for i in 0..n {
            for j in 0..n - i {
                let q = [id(i, j), id(i + 1, j), id(i, j + 1)];
                tris.push(q);
                if i + j + 1 < n {
                    let last = id(i + 1, j + 1);
                    tris.push([q[1], last, q[2]]);
                }
            }
        }
    }
    // чуть сбиваем: излом не должен идти по ровной сетке
    for p in &mut dots {
        *p = (*p + r.dir() * 0.22 / n as f32).normalize();
    }
    (dots, tris)
}

/// Середины осколков: у выхода мельче, внизу крупнее.
fn sites(r: &mut Dice) -> Vec<Vec3> {
    let hatch = HATCH.normalize();
    let mut k = 1.0;
    loop {
        let mut all: Vec<Vec3> = vec![];
        for _ in 0..1500 {
            let d = r.dir();
            let gap = |d: Vec3| k * (0.24 + 0.46 * smooth(0.25, 2.3, d.angle_between(hatch)));
            if all.iter().all(|o| o.angle_between(d) > (gap(d) + gap(*o)) * 0.5) {
                all.push(d);
            }
        }
        if all.len() >= MANY {
            all.truncate(MANY + 6);
            return all;
        }
        k *= 0.95;
    }
}

/// Устойчивое положение: низ, при котором середина тяжести ниже всего. `from` это с чего начать.
fn rest(points: &[Vec3], mid: Vec3, from: Vec3) -> Vec3 {
    let low = |u: Vec3| points.iter().map(|p| *p - mid).max_by(|a, b| a.dot(u).total_cmp(&b.dot(u))).unwrap();
    let (mut u, mut best) = (from.normalize(), from.normalize());
    let mut step = 0.12;
    for _ in 0..260 {
        let g = low(u);
        let t = g - u * g.dot(u);
        u = (u - t.normalize_or_zero() * step).normalize();
        if low(u).dot(u) < low(best).dot(best) {
            best = u;
        }
        step *= 0.975;
    }
    best
}

/// Отдаёт соседям крошки, которые шум оторвал от своего осколка.
fn whole(of: &mut [usize], tris: &[[usize; 3]], many: usize) {
    let mut by = vec![vec![]; of.len()];
    for t in tris {
        for k in 0..3 {
            by[t[k]].push(t[(k + 1) % 3]);
            by[t[(k + 1) % 3]].push(t[k]);
        }
    }
    for _ in 0..4 {
        let mut seen = vec![false; of.len()];
        let mut best: Vec<Vec<usize>> = vec![vec![]; many];
        let mut lost = vec![];
        for i in 0..of.len() {
            if seen[i] {
                continue;
            }
            seen[i] = true;
            let mut all = vec![i];
            let mut k = 0;
            while k < all.len() {
                for j in &by[all[k]] {
                    if !seen[*j] && of[*j] == of[i] {
                        seen[*j] = true;
                        all.push(*j);
                    }
                }
                k += 1;
            }
            let was = &mut best[of[i]];
            if all.len() > was.len() {
                std::mem::swap(was, &mut all);
            }
            lost.extend(all);
        }
        if lost.is_empty() {
            return;
        }
        for i in lost {
            if let Some(j) = by[i].iter().find(|j| of[**j] != of[i]) {
                of[i] = of[*j];
            }
        }
    }
}

/// Яйцо по зерну. `rough`: простое для дали, осколки те же самые.
pub fn egg(seed: u32, rough: bool) -> Egg {
    let mut r = Dice::new(seed * 131 + 977);
    let sites = sites(&mut r);
    let (mut dirs, tris) = globe(if rough { 5 } else { 11 }, &mut r);
    // чей это кусок: ближайшая середина, а границы сбиты шумом, поэтому излом зубчатый
    let shift = |d: Vec3| d + lump3(d, 3.1, seed + 101) * 0.20 + lump3(d, 9.0, seed + 211) * 0.10;
    let own = |d: Vec3| {
        let q = shift(d);
        (0..sites.len()).max_by(|a, b| sites[*a].dot(q).total_cmp(&sites[*b].dot(q))).unwrap()
    };
    let mut of: Vec<usize> = dirs.iter().map(|d| own(*d)).collect();
    whole(&mut of, &tris, sites.len());
    let base = dirs.len();
    let mut cut: HashMap<(usize, usize), usize> = HashMap::new();
    let mut parts: Vec<Vec<[usize; 3]>> = vec![vec![]; sites.len()];
    // отрезки излома: концы и два соседа
    let mut seams: Vec<[usize; 4]> = vec![];
    for t in &tris {
        let who = t.map(|i| of[i]);
        if who[0] == who[1] && who[1] == who[2] {
            parts[who[0]].push(*t);
            continue;
        }
        let mut cross = |a: usize, b: usize| {
            let (a, b) = (a.min(b), a.max(b));
            *cut.entry((a, b)).or_insert_with(|| {
                let f = |i: usize| sites[of[a]].dot(shift(dirs[i])) - sites[of[b]].dot(shift(dirs[i]));
                let (x, y) = (f(a), f(b));
                let k = (x / (x - y)).clamp(0.2, 0.8);
                dirs.push(dirs[a].lerp(dirs[b], k).normalize());
                of.push(usize::MAX);
                dirs.len() - 1
            })
        };
        if let Some(k) = (0..3).find(|k| who[(k + 1) % 3] == who[(k + 2) % 3]) {
            let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
            let (p, q) = (cross(a, b), cross(a, c));
            parts[who[k]].push([a, p, q]);
            let other = &mut parts[who[(k + 1) % 3]];
            if dirs[p].distance(dirs[c]) < dirs[q].distance(dirs[b]) { other.extend([[p, b, c], [p, c, q]]) } else { other.extend([[p, b, q], [q, b, c]]) }
            seams.push([p, q, who[k], who[(k + 1) % 3]]);
        } else {
            let e = [cross(t[0], t[1]), cross(t[1], t[2]), cross(t[2], t[0])];
            dirs.push(((dirs[e[0]] + dirs[e[1]] + dirs[e[2]]) / 3.0).normalize());
            of.push(usize::MAX);
            let m = dirs.len() - 1;
            for k in 0..3 {
                let before = e[(k + 2) % 3];
                parts[who[k]].extend([[t[k], e[k], m], [t[k], m, before]]);
                seams.push([e[k], m, who[k], who[(k + 1) % 3]]);
            }
        }
    }
    let pos: Vec<Vec3> = dirs.iter().map(|d| form(*d, seed)).collect();
    let normal: Vec<Vec3> = dirs.iter().map(|d| face(*d, seed)).collect();
    // изнутри излом идёт чуть иначе, чем снаружи: край скошен то туда, то сюда
    let inner: Vec<Vec3> = (0..dirs.len()).map(|i| {
        let d = dirs[i];
        let off = if i < base { Vec3::ZERO } else { let v = r.dir(); (v - d * v.dot(d)) * THICK * 0.75 };
        form(d + off * 2.0, seed) - normal[i] * THICK * (1.0 + 0.5 * lump(d, 6.0, seed + 7))
    }).collect();

    // трещина бежит по изломам от точки выхода: где идёт легко, а где упирается
    let mut time = vec![f32::MAX; dirs.len()];
    let mut near: HashMap<usize, Vec<(usize, f32)>> = HashMap::new();
    for s in &seams {
        let c = (dirs[s[0]] + dirs[s[1]]) * 0.5;
        let w = pos[s[0]].distance(pos[s[1]]) * (0.55 + 1.5 * hash((s[2].min(s[3])) as i32, s[2].max(s[3]) as i32, 3, seed)) * (1.0 + 0.6 * lump(c, 2.0, seed + 41));
        near.entry(s[0]).or_default().push((s[1], w));
        near.entry(s[1]).or_default().push((s[0], w));
    }
    let start = (base..dirs.len()).min_by(|a, b| dirs[*a].distance(HATCH.normalize()).total_cmp(&dirs[*b].distance(HATCH.normalize()))).unwrap();
    time[start] = 0.0;
    let mut wave = std::collections::BTreeSet::from([(0u32, start)]);
    while let Some((_, i)) = wave.pop_first() {
        for (j, w) in &near[&i] {
            let t = time[i] + w;
            if t < time[*j] - 1e-6 {
                time[*j] = t;
                wave.insert(((t * 1e6) as u32, *j));
            }
        }
    }
    let mut sorted: Vec<f32> = time[base..].iter().copied().filter(|t| *t < f32::MAX).collect();
    sorted.sort_by(f32::total_cmp);
    // целиком до развала трескается не всё: низ держится. Счёт идёт по длине трещин, поэтому у всех яиц они растут одинаково
    let when = |i: usize| (sorted.partition_point(|t| *t < time[i]) as f32 / sorted.len() as f32 / 0.72).powf(0.5);

    let mut s = Shape::default();
    let mut shards = vec![];
    for (k, part) in parts.iter().enumerate() {
        if part.is_empty() {
            continue;
        }
        let no = shards.len() as f32;
        let mine: Vec<&[usize; 4]> = seams.iter().filter(|e| e[2] == k || e[3] == k).collect();
        let edge = |i: usize| -> (f32, f32) {
            if i >= base {
                return (0.0, when(i));
            }
            let p = pos[i];
            mine.iter().map(|e| {
                let (a, b) = (pos[e[0]], pos[e[1]]);
                let t = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-9)).clamp(0.0, 1.0);
                (p.distance(a.lerp(b, t)), lerp(when(e[0]), when(e[1]), t))
            }).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((1.0, 9.0))
        };
        let mut to: HashMap<usize, [u32; 2]> = HashMap::new();
        for t in part {
            let q = t.map(|i| *to.entry(i).or_insert_with(|| {
                let e = edge(i);
                let c = |side: f32| Vec3::new(side, hash(k as i32, 5, 5, seed), 0.0);
                [s.dot(pos[i], normal[i], [e.0, e.1], [no, 0.0], c(0.0), 1.0), s.dot(inner[i], -normal[i], [e.0, e.1], [no, 1.0], c(1.0), 1.0)]
            }));
            let first = s.index.len();
            s.tri(q[0][0], q[1][0], q[2][0]);
            // изнутри те же треугольники задом наперёд
            for i in (first..s.index.len()).rev() {
                let v = s.index[i];
                s.index.push(q.iter().find(|p| p[0] == v).unwrap()[1]);
            }
        }
        // излом: у каждого отрезка своя грань, поэтому он колотый, а не гладкий
        let mid = part.iter().flatten().map(|i| pos[*i]).sum::<Vec3>() / (part.len() * 3) as f32;
        for e in &mine {
            let (a, b) = (e[0], e[1]);
            let c = (pos[a] + pos[b]) * 0.5;
            let n = (pos[b] - pos[a]).cross(normal[a]).normalize_or(c - mid);
            // наружу от осколка: сосед с другой стороны
            let there = sites[if e[2] == k { e[3] } else { e[2] }] - sites[k];
            let n = if n.dot(there) < 0.0 { -n } else { n };
            let tone = |x: f32, i: usize| Vec3::new(x, hash(i as i32, 8, 8, seed), 1.0);
            let q = [(pos[a], 0.0, a), (pos[b], 0.0, b), (inner[a], 1.0, a), (inner[b], 1.0, b)].map(|(p, x, i)| s.dot(p, n, [0.0, when(i)], [no, 2.0], tone(x, i), 1.0));
            s.tri(q[0], q[1], q[2]);
            s.tri(q[1], q[3], q[2]);
        }
        let all: Vec<Vec3> = part.iter().flatten().flat_map(|i| [pos[*i], inner[*i]]).collect();
        let out = part.iter().flatten().map(|i| normal[*i]).sum::<Vec3>().normalize();
        let heart = all.iter().sum::<Vec3>() / all.len() as f32;
        let mut hull: Vec<Vec3> = vec![];
        for i in 0..42 {
            // точки по кругу и на выпуклой стороне
            let u = Vec3::new((i as f32 * 2.399).cos() * (1.0 - (i as f32 / 20.5 - 1.0).powi(2)).max(0.0).sqrt(), i as f32 / 20.5 - 1.0, (i as f32 * 2.399).sin() * (1.0 - (i as f32 / 20.5 - 1.0).powi(2)).max(0.0).sqrt());
            let p = *all.iter().max_by(|a, b| a.dot(u).total_cmp(&b.dot(u))).unwrap();
            if !hull.contains(&p) {
                hull.push(p);
            }
        }
        let size = hull.iter().map(|p| p.distance(heart)).fold(0.0, f32::max);
        let ages: Vec<f32> = mine.iter().map(|e| when(e[0])).collect();
        shards.push(Shard { mid: heart, out, down: [rest(&all, heart, out), rest(&all, heart, -out)], when: ages.iter().copied().fold(0.0, f32::max), size, hull });
    }
    Egg { shape: s, shards }
}

/// Солома, в которую яйцо вдавилось: валик вокруг места касания, высота яйца 1, земля в нуле.
pub fn cradle(seed: u32, rough: bool) -> Shape {
    let mut s = Shape::default();
    let mut r = Dice::new(seed * 17 + 55);
    let tones = [rgb(196.0, 170.0, 116.0), rgb(172.0, 142.0, 92.0), rgb(214.0, 192.0, 142.0), rgb(140.0, 114.0, 74.0)];
    for i in 0..if rough { 70 } else { 460 } {
        let a = r.f() * TAU;
        let k = r.f();
        // снизу лежат внахлёст, сверху прислонились к скорлупе
        let from = lerp(0.215, 0.46, k.powf(0.8));
        let high = 0.052 * (1.0 - ((from - 0.30) / 0.17).powi(2)).max(0.0) * r.range(0.2, 1.0);
        let o = Vec3::new(a.cos(), 0.0, a.sin());
        let along = o.cross(Vec3::Y) * if r.f() < 0.5 { 1.0 } else { -1.0 };
        let len = r.range(0.12, 0.34);
        let lean = r.both();
        let dir = along + o * lean * 1.1 + Vec3::Y * r.range(-0.05, 0.22);
        let at = o * from + Vec3::Y * (high + 0.004) - along * len * 0.5;
        let c = tones[i % 4] * r.range(0.45, 1.05);
        s.blade(at, dir, o + Vec3::Y * 0.25, len, r.range(0.005, 0.011) * if rough { 2.8 } else { 1.0 }, -Vec3::Y * 0.25 - o * r.range(0.3, 1.0) * len * 3.0, if rough { 2 } else { 5 }, stuff::STRAW, r.f(), c);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_is_whole_until_it_breaks() {
        for seed in 0..4 {
            for rough in [false, true] {
                let e = egg(seed, rough);
                super::super::tests::sound("яйцо", &e.shape, 0.42, 0.53, if rough { 4800 } else { 14000 });
                assert!((30..=45).contains(&e.shards.len()), "осколков {}", e.shards.len());
                // каждое ребро снаружи ровно у двух треугольников: дыр и швов нет
                let key = |i: u32| (e.shape.pos[i as usize] * 1e6).round().as_ivec3().to_array();
                for side in 0..2 {
                    let mut edges: HashMap<([i32; 3], [i32; 3]), i32> = HashMap::new();
                    for t in e.shape.index.chunks(3).filter(|t| e.shape.what[t[0] as usize][1] == side as f32) {
                        for k in 0..3 {
                            let (a, b) = (key(t[k]), key(t[(k + 1) % 3]));
                            *edges.entry((a.min(b), a.max(b))).or_default() += if a < b { 1 } else { -1 };
                        }
                    }
                    let open = edges.values().filter(|n| **n != 0).count();
                    assert!(open == 0, "сторона {side}: рёбер без пары {open} из {}", edges.len());
                }
                // нормаль на шве у соседей одна
                let mut n: HashMap<[i32; 3], Vec3> = HashMap::new();
                for i in 0..e.shape.pos.len() as u32 {
                    if e.shape.what[i as usize][1] == 0.0 {
                        let v = e.shape.normal[i as usize];
                        assert!(n.entry(key(i)).or_insert(v).distance(v) < 1e-5);
                    }
                }
            }
        }
    }

    #[test]
    fn shards_are_whole_and_lie_still() {
        for seed in 0..4 {
            let e = egg(seed, false);
            for (k, s) in e.shards.iter().enumerate() {
                // кусок один, без оторванных крошек
                let mut to: HashMap<u32, u32> = HashMap::new();
                fn root(to: &HashMap<u32, u32>, mut i: u32) -> u32 {
                    while let Some(j) = to.get(&i).filter(|j| **j != i) { i = *j; }
                    i
                }
                for t in e.shape.index.chunks(3).filter(|t| e.shape.what[t[0] as usize] == [k as f32, 0.0]) {
                    for i in t { to.entry(*i).or_insert(*i); }
                    for i in &t[1..] {
                        let (a, b) = (root(&to, t[0]), root(&to, *i));
                        to.insert(a, b);
                    }
                }
                let all: Vec<u32> = to.keys().copied().collect();
                assert!(all.iter().all(|i| root(&to, *i) == root(&to, all[0])), "зерно {seed}: осколок {k} распался");
                for d in s.down {
                    assert!(d.is_normalized());
                }
                assert!(s.down[0].dot(s.out) > 0.5 && s.down[1].dot(s.out) < -0.3, "осколок {k} лёг боком: {} {}", s.down[0].dot(s.out), s.down[1].dot(s.out));
                assert!(s.size > 0.02 && s.size < 0.40, "осколок {k}: {}", s.size);
            }
            let top = e.shards.iter().map(|s| s.when).fold(0.0, f32::max);
            assert!(top > 1.0 && e.shards.iter().any(|s| s.when < 0.65), "трещины не обходят осколок до развала");
            // к трети дела уже видно, где клюнул
            let early = e.shape.uv.iter().filter(|u| u[0] == 0.0 && u[1] < 0.35).count() as f32 / e.shape.uv.iter().filter(|u| u[0] == 0.0).count() as f32;
            assert!((0.04..0.20).contains(&early), "зерно {seed}: к трети треснуло {early}");
        }
    }

    #[test]
    fn cradle_holds() {
        super::super::tests::sound("солома под яйцом", &cradle(1, false), 0.75, 0.2, 4700);
        super::super::tests::sound("солома под яйцом", &cradle(1, true), 0.75, 0.2, 300);
    }
}
