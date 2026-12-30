//! Скелет для движения: какие кости есть и за какие из них держится каждая точка кожи.
use crate::form::smooth;
use crate::plan::End;
use crate::{Creature, Genome};
use glam::Vec3;

/// Позвонки, череп и по четыре кости на каждую из восьми конечностей. Номера постоянные.
pub const SPINE: usize = 16;
pub const HEAD: usize = SPINE;
pub const LIMB: usize = SPINE + 1;
pub const PER_LIMB: usize = 4;
pub const BONES: usize = LIMB + 8 * PER_LIMB;

/// До четырёх костей и их доли.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bind {
    pub bone: [u8; 4],
    pub share: [f32; 4],
}

impl Bind {
    pub fn one(b: usize) -> Bind {
        Bind { bone: [b as u8, 0, 0, 0], share: [1.0, 0.0, 0.0, 0.0] }
    }

    fn of(mut all: Vec<(usize, f32)>) -> Bind {
        all.sort_by(|a, b| b.1.total_cmp(&a.1));
        all.truncate(4);
        let sum: f32 = all.iter().map(|a| a.1).sum::<f32>().max(1e-6);
        let mut b = Bind::default();
        for (i, (n, w)) in all.into_iter().enumerate() {
            b.bone[i] = n as u8;
            b.share[i] = w / sum;
        }
        b
    }
}

/// Конечность в покое.
#[derive(Clone, Copy, Debug)]
pub struct RestLimb {
    pub at: f32,
    pub end: End,
    pub hind: bool,
    pub side: f32,
    pub hip: Vec3,
    pub knee: Vec3,
    pub ankle: Vec3,
    pub ball: Vec3,
    pub toe: Vec3,
}

/// Зверь в покое глазами походки.
#[derive(Clone, Debug, Default)]
pub struct Rest {
    pub nodes: Vec<Vec3>,
    pub chest: f32,
    pub hip: f32,
    /// Сначала правая, потом левая у каждой пары.
    pub limbs: Vec<RestLimb>,
    /// Наибольшая полуширина и низ туловища: по ним строится столкновение.
    pub half_w: f32,
    pub half_h: f32,
    pub kilos: f32,
}

impl Rest {
    pub fn new(g: &Genome, c: &Creature) -> Rest {
        let limbs = c
            .rigs
            .iter()
            .map(|r| RestLimb {
                at: r.limb.at,
                end: r.limb.end,
                hind: r.limb.hind,
                side: r.side,
                hip: r.hip,
                knee: r.knee,
                ankle: r.ankle,
                ball: r.ball,
                toe: r.ball + (r.ball - r.ankle).with_y(0.0).normalize_or(Vec3::Z) * r.limb.foot,
            })
            .collect();
        let core = &g.nodes[g.chest as usize..=g.hip as usize];
        Rest {
            nodes: g.nodes.iter().map(|n| Vec3::new(0.0, n.at.y + n.sag, n.at.x)).collect(),
            chest: g.chest as f32,
            hip: g.hip as f32,
            limbs,
            half_w: core.iter().map(|n| n.half_w).fold(0.0, f32::max),
            half_h: core.iter().map(|n| n.half_h).fold(0.0, f32::max),
            kilos: 0.0,
        }
    }
}

impl Creature {
    /// `s`: место вдоль хребта, `head`: доля черепа, `limbs`: доля каждой конечности
    /// и место на ней. Всё это уже посчитано, когда описывалась точка кожи.
    pub(crate) fn hold(&self, p: Vec3, s: f32, head: f32, limbs: &[(usize, f32)]) -> Bind {
        let u = self.torso.node_at(s);
        let i = u as usize;
        let f = smooth(0.0, 1.0, u - i as f32);
        let mut all = vec![(i, 1.0 - f), (i + 1, f)];
        let mut mix = |bones: &[(usize, f32)], w: f32| {
            all.iter_mut().for_each(|a| a.1 *= 1.0 - w);
            all.extend(bones.iter().map(|b| (b.0, b.1 * w)));
        };
        if head > 0.0 {
            mix(&[(HEAD, 1.0)], head);
        }
        for (r, w) in limbs {
            let base = LIMB + r * PER_LIMB;
            let (k, t) = self.rigs[*r].bone_at(p);
            // у сустава кожа делится между соседними костями
            const SOFT: f32 = 0.16;
            let mut bones = vec![(base + k, 1.0)];
            if t < SOFT && k > 0 {
                let a = 0.5 + 0.5 * t / SOFT;
                bones = vec![(base + k, a), (base + k - 1, 1.0 - a)];
            } else if t > 1.0 - SOFT && k < 3 {
                let a = 0.5 + 0.5 * (1.0 - t) / SOFT;
                bones = vec![(base + k, a), (base + k + 1, 1.0 - a)];
            }
            mix(&bones, *w);
        }
        Bind::of(all)
    }
}
