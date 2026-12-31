//! Описание тела и его пределы.
use crate::design::{Family, design};
use crate::plan::{EXTRA, Hide, Mid, Piece};
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

pub const NODES: std::ops::RangeInclusive<usize> = 4..=16;
/// Полуширина и полувысота сечения, м.
pub const RADIUS: std::ops::RangeInclusive<f32> = 0.02..=1.0;
/// Насколько сечение можно сплющить: ширина к высоте и наоборот.
pub const FLAT: f32 = 3.0;
pub const SEGMENT: std::ops::RangeInclusive<f32> = 0.07..=0.45;
pub const LENGTH: std::ops::RangeInclusive<f32> = 0.4..=4.0;
/// Изгиб между соседними отрезками позвоночника.
pub const BEND: f32 = 35.0 * std::f32::consts::PI / 180.0;
/// Наклон отрезка к горизонту: шея и хвост не закручиваются в кольцо.
pub const PITCH: f32 = 125.0 * std::f32::consts::PI / 180.0;
/// Зазор между животом и камнем, на котором стоит тело.
pub const CLEARANCE: f32 = 0.12;
pub const CEILING: f32 = 4.0;
/// Насколько круто может меняться толщина: метров радиуса на метр длины.
pub const SLOPE: f32 = 0.9;
pub const MAX_BYTES: usize = 8192;
const FORMAT: u8 = 4;
/// Частей на звере и пар конечностей среди них.
pub const PIECES: usize = 48;
pub const PAIRS: usize = 6;
const EPS: f32 = 2e-3;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    /// Место позвонка: x = вперёд (Z мира), y = вверх.
    pub at: Vec2,
    pub half_w: f32,
    pub half_h: f32,
    /// Сдвиг сечения вверх (горб) или вниз (провисший живот).
    pub sag: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Genome {
    /// От головы к кончику хвоста.
    pub nodes: Vec<Node>,
    /// Позвонки, у которых стоят плечи и таз.
    pub chest: u8,
    pub hip: u8,
    /// 0 = сухой, 0,5 = мускулистый, 1 = рыхлый.
    pub tone: f32,
    /// То, что налеплено. Основа всегда стоит в списке раньше того, что на ней сидит.
    pub pieces: Vec<Piece>,
    pub hide: Hide,
}

impl Node {
    pub fn radius(&self) -> f32 {
        (self.half_w * self.half_h).sqrt()
    }
}

/// Наклон отрезка: 0 = горизонтально назад, плюс = к хвосту поднимается.
fn pitch(d: Vec2) -> f32 {
    d.y.atan2(-d.x)
}

fn unpitch(a: f32) -> Vec2 {
    Vec2::new(-a.cos(), a.sin())
}

fn round(v: f32) -> f32 {
    (v * 1e4).round() / 1e4
}

impl Genome {
    pub fn length(&self) -> f32 {
        self.nodes.windows(2).map(|w| w[0].at.distance(w[1].at)).sum()
    }

    /// Приводит любое тело к допустимому. `anchor` остаётся на месте.
    pub fn fix(&mut self, anchor: usize) {
        self.fix_shape();
        self.fix_spine(anchor.min(self.nodes.len() - 1));
        self.fix_sizes();
        let low = self.nodes.iter().map(|n| n.at.y + n.sag - n.half_h).fold(f32::MAX, f32::min);
        let high = self.nodes.iter().map(|n| n.at.y + n.sag + n.half_h).fold(f32::MIN, f32::max);
        // без ног зверь лежит на земле, с ногами живот земли не касается
        let lift = if self.stands() { (CLEARANCE - low).max(0.0) - (high - CEILING).max(0.0) } else { 0.01 - low };
        for n in &mut self.nodes {
            n.at = Vec2::new(round(n.at.x), round(n.at.y + lift));
            n.half_w = round(n.half_w);
            n.half_h = round(n.half_h);
            n.sag = round(n.sag);
        }
    }

    fn fix_shape(&mut self) {
        let last = self.nodes.len() as u8 - 1;
        self.tone = round(self.tone.clamp(0.0, 1.0));
        self.chest = self.chest.clamp(1, last - 2);
        self.hip = self.hip.clamp(self.chest + 1, last - 1);
        self.fix_pieces();
        for (v, lo, hi) in self.numbers() {
            *v = round(v.clamp(lo, hi));
        }
        // лишние суставы идут по порядку и не слипаются
        for l in self.pieces.iter_mut().filter_map(|p| p.limb.as_mut()) {
            for k in 1..l.extra as usize {
                l.mids[k - 1].at.x = l.mids[k - 1].at.x.min(0.80);
                l.mids[k].at.x = round(l.mids[k].at.x.max(l.mids[k - 1].at.x + 0.12));
            }
        }
    }

    pub fn stands(&self) -> bool {
        self.pieces.iter().any(Piece::is_leg)
    }

    /// Убирает части, которым не на чем сидеть, и лишние сверх предела.
    fn fix_pieces(&mut self) {
        let old = std::mem::take(&mut self.pieces);
        let mut to = vec![None; old.len()];
        let mut pairs = 0;
        for (i, mut p) in old.into_iter().enumerate() {
            let known = design(p.look).is_some_and(|d| !matches!(d.family, Family::End(_)) && matches!(d.family, Family::Limb(_)) == p.limb.is_some());
            let on = match p.on {
                0 => Some(0),
                k => to.get(k as usize - 1).copied().flatten().filter(|n: &u8| self.pieces[*n as usize - 1].hosts()),
            };
            let (Some(on), true) = (on, known && self.pieces.len() < PIECES) else { continue };
            pairs += usize::from(p.limb.is_some());
            if p.limb.is_some() && pairs > PAIRS {
                continue;
            }
            p.on = on;
            p.dir = p.dir.normalize_or(Vec3::Y);
            p.dir = Vec3::new(round(p.dir.x), round(p.dir.y), round(p.dir.z));
            self.pieces.push(p);
            to[i] = Some(self.pieces.len() as u8);
        }
    }

    /// Числа частей и покрова вместе с пределами.
    fn numbers(&mut self) -> Vec<(&mut f32, f32, f32)> {
        let last = self.nodes.len() as f32 - 1.0;
        let mut v: Vec<(&mut f32, f32, f32)> = vec![];
        for p in &mut self.pieces {
            let d = p.design();
            let (lo, hi) = (d.min, d.max);
            v.extend([(&mut p.u, 0.0, if p.on == 0 { last } else { 12.0 }), (&mut p.size, lo, hi), (&mut p.spin, -7.0, 7.0), (&mut p.lean.x, -2.6, 2.6), (&mut p.lean.y, -2.6, 2.6)]);
            v.push((&mut p.out, 0.0, 30.0));
            v.extend([&mut p.dir.x, &mut p.dir.y, &mut p.dir.z].map(|k| (k, -1.0, 1.0)));
            v.extend(p.tune.iter_mut().map(|t| (t, 0.0, 1.0)));
            if let Some(l) = &mut p.limb {
                l.toes = l.toes.clamp(1, 5);
                l.extra = l.extra.min(EXTRA as u8);
                l.mids[l.extra as usize..].fill(Mid::NONE);
                for m in &mut l.mids {
                    v.extend([(&mut m.at.x, 0.08, 0.92), (&mut m.at.y, -0.6, 0.6), (&mut m.at.z, -0.6, 0.6), (&mut m.fat, 0.4, 2.5)]);
                }
                // у ноги с тремя суставами верхний отдел короче
                let least = if l.extra > 0 { 0.15 } else { 0.25 };
                // и стоит он почти на прямой, если новый сустав поставили посреди бедра
                let most = if l.extra > 0 { 0.998 } else { 0.99 };
                v.extend([
                    (&mut l.thick, 0.02, 0.6), (&mut l.thin, 0.012, 0.25), (&mut l.reach.x, -1.2, 1.8), (&mut l.reach.y, -1.8, 1.8), (&mut l.reach.z, -1.8, 1.8),
                    (&mut l.upper, least, 0.75), (&mut l.straight, 0.40, most), (&mut l.bend, -3.3, 3.3), (&mut l.meta, 0.05, 0.5), (&mut l.heel, 0.0, 1.0),
                    (&mut l.foot, 0.03, if l.end.wing() { 1.4 } else { 0.6 }), (&mut l.claw, 0.0, 0.8),
                ]);
            }
        }
        let k = &mut self.hide;
        v.extend([(&mut k.scale, 0.03, 0.8), (&mut k.contrast, 0.0, 1.0), (&mut k.grain, 0.005, 0.12), (&mut k.gloss, 0.0, 1.0), (&mut k.mane, 0.0, 0.4)]);
        v
    }

    fn fix_spine(&mut self, anchor: usize) {
        let segs = self.nodes.len() - 1;
        let d: Vec<Vec2> = self.nodes.windows(2).map(|w| w[1].at - w[0].at).collect();
        if self.spine_ok(&d) {
            return;
        }
        let mut len: Vec<f32> = d.iter().map(|v| v.length().clamp(*SEGMENT.start(), *SEGMENT.end())).collect();
        // Отрезки, упёршиеся в свой предел, не растянуть, поэтому остаток добирают соседи.
        for _ in 0..12 {
            let total: f32 = len.iter().sum();
            let k = total.clamp(*LENGTH.start() + EPS, *LENGTH.end() - EPS) / total;
            for l in &mut len {
                *l = (*l * k).clamp(*SEGMENT.start(), *SEGMENT.end());
            }
        }
        let mut a: Vec<f32> = d.iter().map(|v| pitch(*v).clamp(-PITCH, PITCH)).collect();
        // Сначала лишний изгиб мягко расходится по соседям, потом остаток срезается от опоры.
        for _ in 0..40 {
            for i in 1..segs {
                let over = a[i] - a[i - 1];
                let fix = (over.abs() - BEND).max(0.0) * over.signum() * 0.5;
                a[i] -= fix;
                a[i - 1] += fix;
            }
        }
        let mid = anchor.min(segs - 1);
        for i in mid + 1..segs {
            a[i] = a[i].clamp(a[i - 1] - BEND, a[i - 1] + BEND);
        }
        for i in (0..mid).rev() {
            a[i] = a[i].clamp(a[i + 1] - BEND, a[i + 1] + BEND);
        }
        for i in anchor..segs {
            self.nodes[i + 1].at = self.nodes[i].at + unpitch(a[i]) * len[i];
        }
        for i in (0..anchor).rev() {
            self.nodes[i].at = self.nodes[i + 1].at - unpitch(a[i]) * len[i];
        }
    }

    fn spine_ok(&self, seg: &[Vec2]) -> bool {
        let near = |v: f32, r: &std::ops::RangeInclusive<f32>| v >= r.start() - EPS && v <= r.end() + EPS;
        near(self.length(), &LENGTH)
            && seg.iter().all(|d| near(d.length(), &SEGMENT) && pitch(*d).abs() < PITCH + 0.02)
            && seg.windows(2).all(|w| (pitch(w[1]) - pitch(w[0])).abs() < BEND + 0.02)
    }

    fn fix_sizes(&mut self) {
        for n in &mut self.nodes {
            n.half_w = n.half_w.clamp(*RADIUS.start(), *RADIUS.end());
            n.half_h = n.half_h.clamp(*RADIUS.start(), *RADIUS.end());
        }
        for n in &mut self.nodes {
            n.half_w = n.half_w.min(n.half_h * FLAT);
            n.half_h = n.half_h.min(n.half_w * FLAT);
        }
        // Слишком крутой перепад толщины срезается сверху: выходит плавный скат.
        let gap: Vec<f32> = self.nodes.windows(2).map(|w| w[0].at.distance(w[1].at) * SLOPE).collect();
        for i in 1..self.nodes.len() {
            let p = self.nodes[i - 1];
            let n = &mut self.nodes[i];
            n.half_w = n.half_w.min(p.half_w + gap[i - 1]);
            n.half_h = n.half_h.min(p.half_h + gap[i - 1]);
        }
        for i in (0..gap.len()).rev() {
            let p = self.nodes[i + 1];
            let n = &mut self.nodes[i];
            n.half_w = n.half_w.min(p.half_w + gap[i]);
            n.half_h = n.half_h.min(p.half_h + gap[i]);
        }
        for n in &mut self.nodes {
            n.sag = n.sag.clamp(-0.8 * n.half_h, 0.8 * n.half_h);
        }
    }

    /// Проходит ли тело по пределам. Чужие описания проверяются так же, как свои.
    pub fn valid(&self) -> bool {
        let n = self.nodes.len();
        if !NODES.contains(&n) || !(0.0..=1.0).contains(&self.tone) || self.pieces.len() > PIECES {
            return false;
        }
        let finite = |n: &Node| n.at.is_finite() && n.half_w.is_finite() && n.half_h.is_finite() && n.sag.is_finite();
        if !self.nodes.iter().all(finite) {
            return false;
        }
        let near = |v: f32, lo: f32, hi: f32| v >= lo - EPS && v <= hi + EPS;
        if !self.clone().numbers().into_iter().all(|(v, lo, hi)| near(*v, lo, hi)) {
            return false;
        }
        let sound = |(i, p): (usize, &Piece)| {
            design(p.look).is_some_and(|d| !matches!(d.family, Family::End(_)) && matches!(d.family, Family::Limb(_)) == p.limb.is_some())
                && (p.on == 0 || (p.on as usize) <= i && self.pieces[p.on as usize - 1].hosts())
                && (p.dir.length() - 1.0).abs() < 0.01
        };
        if !self.pieces.iter().enumerate().all(sound) || self.pieces.iter().filter(|p| p.limb.is_some()).count() > PAIRS {
            return false;
        }
        let seg: Vec<Vec2> = self.nodes.windows(2).map(|w| w[1].at - w[0].at).collect();
        self.chest >= 1
            && self.chest < self.hip
            && (self.hip as usize) < n - 1
            && self.spine_ok(&seg)
            && self.nodes.iter().all(|n| {
                near(n.half_w, *RADIUS.start(), *RADIUS.end())
                    && near(n.half_h, *RADIUS.start(), *RADIUS.end())
                    && n.sag.abs() <= n.half_h
                    && n.at.x.abs() < 8.0
                    && near(n.at.y, -2.0, CEILING + 2.0)
            })
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        postcard::to_allocvec(&(FORMAT, self)).expect("описание всегда сериализуется")
    }

    /// Чужие байты не доверенные: разбор, проверка на конечность, потом пределы.
    pub fn from_bytes(b: &[u8]) -> Option<Genome> {
        if b.len() > MAX_BYTES {
            return None;
        }
        let (mut g, rest): (Genome, _) = match b.first()? {
            3 => postcard::take_from_bytes::<crate::old::Genome3>(&b[1..]).ok().map(|(g, r)| (g.into(), r))?,
            &FORMAT => postcard::take_from_bytes(&b[1..]).ok()?,
            _ => return None,
        };
        if !rest.is_empty() || !NODES.contains(&g.nodes.len()) || !g.tone.is_finite() || g.pieces.len() > PIECES || !g.numbers().into_iter().all(|(v, _, _)| v.is_finite()) {
            return None;
        }
        let sane = |v: f32| v.is_finite() && v.abs() < 100.0;
        if !g.nodes.iter().all(|n| [n.at.x, n.at.y, n.half_w, n.half_h, n.sag].into_iter().all(sane)) {
            return None;
        }
        if !g.valid() {
            g.fix(g.nodes.len() / 2);
        }
        g.valid().then_some(g)
    }

    /// С кого начинается лепка.
    pub fn starter() -> Genome {
        crate::zoo::fluff()
    }
}
