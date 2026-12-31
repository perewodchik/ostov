//! Построенный зверь или несколько его частей: куски для видеокарты и то же самое для мыши.
use crate::pack::{FUR, HARD, MOST, Packer, SKIN, Surface};
use creature::creature::{Creature, Owner};
use creature::fit::{Frames, Hold};
use creature::fur::{POINTS, TRIS, Tuft, grow, grow_like, thick};
use creature::glam::{Affine3A, Vec3};
use creature::plan::Cover;
use creature::rig::{Bind, LIMB, LOOSE, OWN, Rest};
use creature::{Genome, Mesh, mesh::{Cache, Cling, Stop, cell_for}};
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

/// Пучков шерсти на зверя и в одном куске: куски берут пучки вразброс, поэтому любой их набор лежит ровно.
const TUFTS: usize = 150_000;
const LOT: usize = MOST / POINTS;
/// У диких зверей пучков меньше, зато они шире: зверей много, а под мехом у них не голая кожа, а нарисованная шерсть.
const WILD_TUFTS: f32 = 40_000.0;
const WILD_LOT: usize = 3_500;
const WILD_WIDE: f32 = 1.7;
/// Во сколько раз крупнее клетка у средней и у дальней сетки дикого зверя.
const COARSE: [f32; 2] = [3.4, 7.0];
/// И насколько грубее, чем у игрока, их подробная сетка: зверей рядом бывает дюжина.
const WILD_CELL: f32 = 1.4;
/// Треугольников в горсти, которую мышь проверяет целиком.
const HANDFUL: usize = 96;

/// Чья точка: бирка части (0 у туловища) и сторона.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Whose {
    pub tag: u16,
    pub flip: bool,
}

/// Соседние треугольники одним шаром: не задел шар, не заденет и их.
struct Handful {
    from: usize,
    to: usize,
    c: Vec3,
    r: f32,
    bones: Vec<u8>,
}

/// Поверхность для мыши.
#[derive(Default)]
pub struct Net {
    pub pos: Vec<Vec3>,
    pub normal: Vec<Vec3>,
    pub bind: Vec<Bind>,
    pub whose: Vec<Whose>,
    pub index: Vec<u32>,
    lots: Vec<Handful>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Skin,
    Hard,
    Fur,
}

pub struct Layer {
    pub genome: Genome,
    pub frames: Frames,
    pub rest: Rest,
    pub skin: Net,
    pub hard: Net,
    pub draft: bool,
    /// Какие части здесь есть.
    pub tags: Vec<u16>,
    /// Чем их кромка держится за тело.
    pub cling: Cling,
    /// Густота шерсти: отдельным частям нужна такая же.
    pub per: f32,
    pub lo: Vec3,
    pub hi: Vec3,
    pub ready: Mutex<Vec<(Kind, Surface)>>,
    /// Сколько кусков было вначале.
    pub lots: usize,
    /// Дикому зверю: средняя (1) и дальняя (2) сетка на тех же костях.
    pub coarse: Mutex<Vec<(u8, Kind, Surface)>>,
    /// Кости, за которые держится хоть одна точка.
    pub used: Vec<u8>,
}

/// Прореживает сетку: точки одной клетки, которые смотрят в одну сторону, сходятся в одну из них.
/// Точки остаются прежние, поэтому кости и краска вдали те же, что вблизи, а тонкая нога не слипается в плоскость.
fn thin_skin(m: &Mesh, index: &[u32], cell: f32) -> Vec<u32> {
    let key: Vec<[i32; 5]> = m.pos.iter().zip(&m.normal).zip(&m.skin).map(|((p, n), k)| {
        // морде и лапам клетка мельче: по ним зверя и узнают
        let (kind, c) = if k.part > 0.5 { (0, cell * 0.55) } else if k.part < -0.5 { (1, cell * 0.75) } else { (2, cell) };
        let a = n.abs();
        let side = if a.x > a.y.max(a.z) { 0 } else if a.y > a.z { 1 } else { 2 };
        let q = (*p / c).floor();
        [q.x as i32, q.y as i32, q.z as i32, kind, side * 2 + i32::from(n[side as usize] > 0.0)]
    }).collect();
    thin_out(&m.pos, &key, index)
}

/// То же для рогов, когтей и перьев. Каждый сходится только сам с собой, а перо остаётся пером: у него в счёт и место на нём.
fn thin_hard(m: &Net, uv: &[[f32; 2]], own: impl Fn(usize) -> i32, index: &[u32], cell: f32, steps: f32) -> Vec<u32> {
    let key: Vec<[i32; 5]> = (0..m.pos.len()).map(|i| {
        let q = (m.pos[i] / cell).floor();
        let (t, y) = ((uv[i][0] * steps).round() as i32, (uv[i][1] * (steps * 0.5).max(2.0)).round() as i32);
        [q.x as i32, q.y as i32, q.z as i32, t * 64 + y, own(i)]
    }).collect();
    thin_out(&m.pos, &key, index)
}

fn thin_out(pos: &[Vec3], key: &[[i32; 5]], index: &[u32]) -> Vec<u32> {
    let mut mid: HashMap<[i32; 5], (Vec3, f32, u32, f32)> = HashMap::new();
    let mut live = vec![false; pos.len()];
    index.iter().for_each(|i| live[*i as usize] = true);
    for i in (0..key.len()).filter(|i| live[*i]) {
        let e = mid.entry(key[i]).or_insert((Vec3::ZERO, 0.0, 0, f32::MAX));
        (e.0, e.1) = (e.0 + pos[i], e.1 + 1.0);
    }
    for i in (0..key.len()).filter(|i| live[*i]) {
        let e = mid.get_mut(&key[i]).unwrap();
        let far = pos[i].distance_squared(e.0 / e.1);
        if far < e.3 {
            (e.2, e.3) = (i as u32, far);
        }
    }
    let mut seen = HashSet::new();
    index.chunks(3).map(|t| [0, 1, 2].map(|k| mid[&key[t[k] as usize]].2)).filter(|t| {
        let first = (0..3).min_by_key(|k| t[*k]).unwrap();
        t[0] != t[1] && t[1] != t[2] && t[0] != t[2] && seen.insert([t[first], t[(first + 1) % 3], t[(first + 2) % 3]])
    }).flatten().collect()
}

fn whose(c: &Creature, o: Owner) -> Whose {
    if o.part == 0 { Whose::default() } else { Whose { tag: c.tags[o.part as usize - 1], flip: o.flip } }
}

/// Соседние в пространстве треугольники должны стоять рядом и в списке.
fn tidy(pos: &[Vec3], index: &[u32]) -> Vec<u32> {
    let spread = |v: u32| (0..10).fold(0u32, |a, i| a | (v >> i & 1) << (3 * i));
    let mut key: Vec<(u32, u32)> = index
        .par_chunks(3)
        .enumerate()
        .map(|(i, t)| {
            let p = ((pos[t[0] as usize] + 6.0) / 12.0 * 1023.0).clamp(Vec3::ZERO, Vec3::splat(1023.0));
            (spread(p.x as u32) | spread(p.y as u32) << 1 | spread(p.z as u32) << 2, i as u32)
        })
        .collect();
    key.par_sort_unstable();
    key.iter().flat_map(|(_, i)| index[*i as usize * 3..*i as usize * 3 + 3].iter().copied()).collect()
}

impl Net {
    fn new(pos: Vec<Vec3>, normal: Vec<Vec3>, bind: Vec<Bind>, whose: Vec<Whose>, index: &[u32]) -> Net {
        let index = tidy(&pos, index);
        let lots = index
            .par_chunks(HANDFUL * 3)
            .enumerate()
            .map(|(i, t)| {
                let (lo, hi) = t.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), k| (a.min(pos[*k as usize]), b.max(pos[*k as usize])));
                let c = (lo + hi) * 0.5;
                let r = t.iter().map(|k| pos[*k as usize].distance(c)).fold(0.0, f32::max);
                let mut bones: Vec<u8> = t.iter().flat_map(|k| { let b = &bind[*k as usize]; (0..4).filter(|i| b.share[*i] > 0.0).map(|i| b.bone[i]) }).collect();
                bones.sort_unstable();
                bones.dedup();
                Handful { from: i * HANDFUL * 3, to: i * HANDFUL * 3 + t.len(), c, r, bones }
            })
            .collect();
        Net { pos, normal, bind, whose, index, lots }
    }

    /// Ближайшее попадание луча. `ok` решает, чьи точки в счёт. Отдаёт путь, номера углов и доли двух последних.
    pub fn strike(&self, bones: &[Affine3A], o: Vec3, d: Vec3, ok: &dyn Fn(Whose) -> bool, both: bool) -> Option<(f32, [usize; 3], f32, f32)> {
        let mut near: Vec<(f32, &Handful)> = self.lots.iter().filter_map(|h| h.entry(bones, o, d, 0.0).map(|t| (t, h))).collect();
        near.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let mut best: Option<(f32, [usize; 3], f32, f32)> = None;
        for (enter, h) in near {
            if best.is_some_and(|b| b.0 < enter) {
                break;
            }
            for t in self.index[h.from..h.to].chunks(3) {
                let i = [t[0] as usize, t[1] as usize, t[2] as usize];
                if !ok(self.whose[i[0]]) {
                    continue;
                }
                let q = i.map(|k| moved(bones, &self.bind[k], self.pos[k]));
                if let Some((far, u, v, face)) = ray_tri(o, d, q[0], q[1], q[2])
                    // изнанка не в счёт: сквозь тело не лепят
                    && (both || face)
                    && best.is_none_or(|b| far < b.0)
                {
                    best = Some((far, i, u, v));
                }
            }
        }
        best
    }

    /// Точка ближе всего к лучу, если промах не больше `loose` радиан.
    pub fn graze(&self, bones: &[Affine3A], o: Vec3, d: Vec3, ok: &dyn Fn(Whose) -> bool, loose: f32) -> Option<(f32, usize)> {
        let mut best: Option<(f32, usize)> = None;
        for h in self.lots.iter().filter(|h| h.entry(bones, o, d, loose).is_some()) {
            for i in self.index[h.from..h.to].iter().map(|i| *i as usize) {
                if !ok(self.whose[i]) {
                    continue;
                }
                let v = moved(bones, &self.bind[i], self.pos[i]) - o;
                let along = v.dot(d);
                let miss = (v - d * along).length() / along.max(0.05);
                if along > 0.0 && miss < best.map_or(loose, |b| b.0) {
                    best = Some((miss, i));
                }
            }
        }
        best
    }
}

impl Handful {
    /// На каком расстоянии луч может войти в горсть, как бы её ни растянули кости.
    fn entry(&self, bones: &[Affine3A], o: Vec3, d: Vec3, loose: f32) -> Option<f32> {
        let mut first = f32::MAX;
        for b in &self.bones {
            let m = &bones[*b as usize];
            let big = m.matrix3.x_axis.length().max(m.matrix3.y_axis.length()).max(m.matrix3.z_axis.length());
            let (c, r) = (m.transform_point3(self.c) - o, self.r * big);
            first = first.min(c.dot(d) - r);
        }
        // точка лежит где-то между местами, куда её тянут кости: проверяем шар вокруг всех сразу
        let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
        for b in &self.bones {
            let m = &bones[*b as usize];
            let big = m.matrix3.x_axis.length().max(m.matrix3.y_axis.length()).max(m.matrix3.z_axis.length());
            let (c, r) = (m.transform_point3(self.c), Vec3::splat(self.r * big));
            (lo, hi) = (lo.min(c - r), hi.max(c + r));
        }
        let (c, r) = ((lo + hi) * 0.5 - o, (hi - lo).length() * 0.5);
        let along = c.dot(d);
        (along + r > 0.0 && (c - d * along).length() < r + loose * (along + r)).then_some(first.max(0.0))
    }
}

pub fn moved(bones: &[Affine3A], b: &Bind, p: Vec3) -> Vec3 {
    let mut q = Vec3::ZERO;
    for i in 0..4 {
        if b.share[i] > 0.0 {
            q += bones[b.bone[i] as usize].transform_point3(p) * b.share[i];
        }
    }
    q
}

pub fn turned(bones: &[Affine3A], b: &Bind, v: Vec3) -> Vec3 {
    let mut q = Vec3::ZERO;
    for i in 0..4 {
        if b.share[i] > 0.0 {
            q += bones[b.bone[i] as usize].transform_vector3(v) * b.share[i];
        }
    }
    q
}

/// Попал ли луч в треугольник: путь, доли двух последних углов и лицом ли тот к лучу.
fn ray_tri(o: Vec3, d: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Option<(f32, f32, f32, bool)> {
    let (e1, e2) = (b - a, c - a);
    let h = d.cross(e2);
    let k = e1.dot(h);
    if k.abs() < 1e-12 {
        return None;
    }
    let s = o - a;
    let u = s.dot(h) / k;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = d.dot(q) / k;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = e2.dot(q) / k;
    (t > 0.0).then_some((t, u, v, k < 0.0))
}

struct Coat<'a> {
    m: &'a Mesh,
    whose: &'a [Whose],
}

impl Coat<'_> {
    fn paint(&self, i: usize) -> [f32; 4] {
        let k = &self.m.skin[i];
        [self.m.open[i], k.belly, k.distal, k.bare]
    }

    fn more(&self, i: usize) -> [f32; 4] {
        let k = &self.m.skin[i];
        [k.s, k.wet, k.thin, k.flesh]
    }
}

/// Режет сетку на куски, которым хватает двухбайтовых номеров. Точку пишет `put`.
fn cut(format: u64, index: &[u32], points: usize, lo: Vec3, hi: Vec3, put: &dyn Fn(&mut Packer, usize)) -> Vec<Surface> {
    let mut out = vec![];
    let mut at = 0;
    while at < index.len() {
        let mut to = vec![u16::MAX; points];
        let mut p = Packer::new(format, points.min(MOST), lo, hi);
        let mut n = 0;
        while at < index.len() && n + 3 < MOST {
            let t = [0, 1, 2].map(|k| {
                let i = index[at + k] as usize;
                if to[i] == u16::MAX {
                    to[i] = n as u16;
                    n += 1;
                    put(&mut p, i);
                }
                to[i]
            });
            p.tri(t);
            at += 3;
        }
        out.push(p.done());
    }
    out
}

const _: () = assert!(LIMB < LOOSE && LOOSE < OWN);

impl Layer {
    /// Весь зверь. Пусто, если по дороге попросили бросить.
    pub fn whole(g: &Genome, draft: bool, cache: &mut Cache, stop: Stop) -> Option<Layer> {
        let cell = cell_for(g.length(), draft);
        let c = Creature::new(g, cell);
        let m = Mesh::rebuild(&c, cell, draft, cache, stop);
        if stop() {
            return None;
        }
        let furry = g.hide.cover == Cover::Fur;
        let count = if draft { TUFTS / 3 } else { TUFTS };
        let (fur, per) = if furry { (grow(&m, g.hide.grain, count), thick(&m, TUFTS)) } else { (vec![], 0.0) };
        (!stop()).then(|| Layer::pack(g, c, m, fur, per, draft, None, Cling::Sewn, false))
    }

    /// Дикий зверь: точная кожа, редкий широкий мех и две сетки попроще для тех, кто дальше.
    pub fn wild(g: &Genome) -> Layer {
        let cell = cell_for(g.length(), false) * WILD_CELL;
        let c = Creature::new(g, cell);
        let m = Mesh::rebuild(&c, cell, true, &mut Cache::default(), creature::mesh::NEVER);
        let count = WILD_TUFTS * (g.length() / 1.6).clamp(0.4, 1.0);
        let mut fur = if g.hide.cover == Cover::Fur { grow(&m, g.hide.grain, count as usize) } else { vec![] };
        fur.iter_mut().for_each(|t| t.wide *= WILD_WIDE);
        let per = if fur.is_empty() { 0.0 } else { thick(&m, TUFTS) };
        Layer::pack(g, c, m, fur, per, false, None, Cling::Sewn, true)
    }

    /// Только части с этими бирками.
    pub fn some(g: &Genome, tags: &[u16], per: f32, cling: Cling, stop: Stop) -> Option<Layer> {
        let cell = cell_for(g.length(), false);
        let c = Creature::new(g, cell);
        let m = Mesh::parts(&c, cell, &|i| tags.contains(&g.pieces[i].tag.0), cling, stop);
        let furry = g.hide.cover == Cover::Fur && per > 0.0 && !m.pos.is_empty();
        let fur = if furry { grow_like(&m, g.hide.grain, per) } else { vec![] };
        (!stop()).then(|| {
            let mut l = Layer::pack(g, c, m, fur, per, false, Some(tags), cling, false);
            l.tags.retain(|t| tags.contains(t));
            l
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn pack(g: &Genome, mut c: Creature, mut m: Mesh, fur: Vec<Tuft>, per: f32, draft: bool, only: Option<&[u16]>, cling: Cling, wild: bool) -> Layer {
        let parts = only.is_some();
        // рамки всегда с одной и той же грубой формы: у одинаковых тел они совпадут точно
        let plain = Creature::new(g, SHAPE);
        let own = Rest::new(g, &plain);
        let (kilos, heart, nose) = if parts { (0.0, Vec3::ZERO, own.nose) } else { m.weigh(&c) };
        let rest = Rest { kilos, heart, nose, ..own };
        let mut ready = vec![];
        if cling != Cling::Sewn {
            // часть строится отдельно и ни за что вокруг не держится: только за свои кости
            for (k, p) in m.skin.iter_mut().zip(&m.pos) {
                k.bind = c.lone(k.owner, *p).unwrap_or(k.bind);
            }
        }
        if parts {
            // ряд шипов гнётся вместе со спиной, а пока его несут, едет целиком
            c.hard_bind = c.hard_bind.iter().zip(&c.hard_owner).map(|(b, o)| if (b.bone[0] as usize) < LIMB { c.solids.iter().find(|s| s.piece + 1 == o.part as usize && s.flip == o.flip).map_or(*b, |s| s.own) } else { *b }).collect();
        }
        let mut hard = std::mem::take(&mut c.hard);
        let (mut hard_bind, mut hard_owner) = (std::mem::take(&mut c.hard_bind), std::mem::take(&mut c.hard_owner));
        let tags: Vec<u16> = c.tags.clone();
        if let Some(only) = only {
            // чужие рога и когти остаются на теле
            hard.index = hard.index.chunks(3).filter(|t| only.contains(&whose(&c, hard_owner[t[0] as usize]).tag)).flatten().copied().collect();
        }
        let (lo, hi) = m.pos.iter().chain(&hard.pos).chain(fur.iter().map(|t| &t.line[3])).fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
        let (lo, hi) = if lo.x > hi.x { (Vec3::ZERO, Vec3::ONE) } else { (lo - 0.01, hi + 0.01) };
        let who: Vec<Whose> = m.skin.iter().map(|k| whose(&c, k.owner)).collect();
        let skin = Net::new(m.pos.clone(), m.normal.clone(), m.skin.iter().map(|k| k.bind).collect(), who, &m.index);
        let coat = Coat { m: &m, whose: &skin.whose };
        let put = |p: &mut Packer, i: usize| {
            let (at, n) = (m.pos[i], m.normal[i]);
            p.point(at, n, &skin.bind[i]);
            p.color(coat.paint(i));
            p.float(&[at.x, at.y, at.z, m.skin[i].part]);
            // бирка нужна только в мастерской, а дикому зверю на её месте длина меха
            p.half(&[n.x, n.y, n.z, if wild { m.skin[i].fur * g.hide.grain } else { coat.whose[i].tag as f32 }]);
            p.half(&coat.more(i));
        };
        ready.extend(cut(SKIN, &skin.index, m.pos.len(), lo, hi, &put).into_iter().map(|s| (Kind::Skin, s)));
        let mut coarse = vec![];
        if wild {
            let cell = cell_for(g.length(), false);
            for (k, big) in COARSE.iter().enumerate() {
                let index = thin_skin(&m, &skin.index, cell * big);
                coarse.extend(cut(SKIN, &index, m.pos.len(), lo, hi, &put).into_iter().map(|s| (k as u8 + 1, Kind::Skin, s)));
            }
        }

        let who: Vec<Whose> = hard_owner.drain(..).map(|o| whose(&c, o)).collect();
        let index = std::mem::take(&mut hard.index);
        let hard_net = Net::new(std::mem::take(&mut hard.pos), std::mem::take(&mut hard.normal), std::mem::take(&mut hard_bind), who, &index);
        let put = |p: &mut Packer, i: usize| {
            p.point(hard_net.pos[i], hard_net.normal[i], &hard_net.bind[i]);
            p.color([hard.kind[i] * 0.25, hard.seed[i], 0.0, 1.0]);
            p.float(&hard.uv[i]);
            p.float(&[hard_net.whose[i].tag as f32, 0.0]);
        };
        ready.extend(cut(HARD, &hard_net.index, hard_net.pos.len(), lo, hi, &put).into_iter().map(|s| (Kind::Hard, s)));
        if wild {
            let own = |i: usize| hard.seed[i].to_bits() as i32 ^ (hard.kind[i] * 64.0) as i32 ^ (i32::from(hard_net.whose[i].tag) << 8) ^ i32::from(hard_net.whose[i].flip) << 7;
            for (k, cell, steps) in [(1, 0.012, 6.0), (2, 0.030, 5.0)] {
                let index = thin_hard(&hard_net, &hard.uv, own, &hard_net.index, cell, steps);
                coarse.extend(cut(HARD, &index, hard_net.pos.len(), lo, hi, &put).into_iter().map(|s| (k, Kind::Hard, s)));
            }
            coarse.reverse();
        }

        let lot = if wild { WILD_LOT } else { LOT };
        let lots = fur.len().div_ceil(lot);
        ready.extend((0..lots).into_par_iter().map(|l| {
            let mut p = Packer::new(FUR, lot * POINTS, lo, hi);
            for (k, t) in fur.iter().skip(l).step_by(lots).enumerate() {
                let i = t.at as usize;
                let (paint, more, bind) = (coat.paint(i), coat.more(i), &skin.bind[i]);
                for (q, n, u) in t.points() {
                    p.point(q, n, bind);
                    p.color(paint);
                    p.half(&[t.root.x, t.root.y, t.root.z, m.skin[i].part]);
                    p.half(&[coat.whose[i].tag as f32, u, t.seed, 0.0]);
                    p.half(&more);
                }
                for v in TRIS.chunks(3) {
                    p.tri([v[0], v[1], v[2]].map(|v| (k * POINTS) as u16 + v));
                }
            }
            (Kind::Fur, p.done())
        }).collect::<Vec<_>>());
        ready.reverse();
        let mut used: Vec<u8> = [&skin, &hard_net].iter().flat_map(|n| &n.lots).flat_map(|l| l.bones.iter().copied()).collect();
        used.sort_unstable();
        used.dedup();
        Layer { genome: g.clone(), frames: plain.frames(), rest, skin, hard: hard_net, draft, tags, cling, per, lo, hi, lots: ready.len(), ready: Mutex::new(ready), coarse: Mutex::new(coarse), used }
    }
}

/// Шаг грубой формы, по которой считаются рамки, ручки и места.
pub const SHAPE: f32 = 0.02;

/// Кости слоя в нынешней позе.
pub fn posed(hold: &[Hold], bones: &[Affine3A]) -> Vec<Affine3A> {
    hold.iter().map(|h| h.pose(bones)).collect()
}
