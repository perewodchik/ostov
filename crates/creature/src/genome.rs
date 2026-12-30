//! Описание тела и его пределы.
use glam::Vec2;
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
const FORMAT: u8 = 1;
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
        let lift = (CLEARANCE - low).max(0.0) - (high - CEILING).max(0.0);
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
        if !NODES.contains(&n) || !(0.0..=1.0).contains(&self.tone) {
            return false;
        }
        let finite = |n: &Node| n.at.is_finite() && n.half_w.is_finite() && n.half_h.is_finite() && n.sag.is_finite();
        if !self.nodes.iter().all(finite) {
            return false;
        }
        let near = |v: f32, lo: f32, hi: f32| v >= lo - EPS && v <= hi + EPS;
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
        let ((format, mut g), rest): ((u8, Genome), _) = postcard::take_from_bytes(b).ok()?;
        if format != FORMAT || !rest.is_empty() || !NODES.contains(&g.nodes.len()) || !g.tone.is_finite() {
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

    /// Комок глины, с которого начинается лепка.
    pub fn starter() -> Genome {
        let n = |z: f32, y: f32, w: f32, h: f32, sag: f32| Node { at: Vec2::new(z, y), half_w: w, half_h: h, sag };
        let mut g = Genome {
            nodes: vec![
                n(1.49, 1.40, 0.062, 0.058, -0.005),
                n(1.30, 1.48, 0.088, 0.092, 0.0),
                n(1.09, 1.52, 0.108, 0.128, 0.0),
                n(0.88, 1.42, 0.098, 0.142, 0.0),
                n(0.69, 1.27, 0.135, 0.200, 0.0),
                n(0.44, 1.12, 0.205, 0.290, 0.015),
                n(0.12, 1.08, 0.235, 0.280, -0.035),
                n(-0.22, 1.10, 0.210, 0.222, 0.0),
                n(-0.54, 1.11, 0.195, 0.230, 0.0),
                n(-0.80, 1.05, 0.130, 0.158, 0.0),
                n(-1.10, 0.94, 0.084, 0.095, 0.0),
                n(-1.42, 0.86, 0.054, 0.060, 0.0),
                n(-1.74, 0.85, 0.030, 0.033, 0.0),
            ],
            chest: 5,
            hip: 8,
            tone: 0.30,
        };
        g.fix(6);
        g
    }
}
