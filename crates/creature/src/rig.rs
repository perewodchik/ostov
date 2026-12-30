//! Скелет: какие кости есть и за какие из них держится каждая точка кожи.
use crate::creature::Body;
use crate::form::smooth;
use crate::limbs::Rig;
use crate::{Creature, Genome};
use glam::{Vec2, Vec3};

/// Позвонки, голова и по четыре кости на конечность. Номера постоянные.
pub const SPINE: usize = 16;
pub const HEAD: usize = SPINE;
pub const LIMB: usize = SPINE + 1;
pub const PER_LIMB: usize = 4;
/// Конечностей вместе с отражениями.
pub const LIMBS: usize = 12;
/// Уши, плавники и хоботы болтаются каждый на своей кости. Кому не хватило, держатся жёстко.
pub const LOOSE: usize = LIMB + LIMBS * PER_LIMB;
pub const LOOSES: usize = 12;
/// У каждой несгибаемой части с каждой стороны своя кость: деталь можно двигать, не трогая сетку.
pub const OWN: usize = LOOSE + LOOSES;
pub const OWNS: usize = 2 * crate::genome::PIECES;
pub const BONES: usize = OWN + OWNS;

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

    pub fn head() -> Bind {
        Bind::one(HEAD)
    }

    pub fn spine(u: f32) -> Bind {
        let i = (u.max(0.0) as usize).min(SPINE - 2);
        let f = smooth(0.0, 1.0, u - i as f32);
        Bind { bone: [i as u8, i as u8 + 1, 0, 0], share: [1.0 - f, f, 0.0, 0.0] }
    }

    /// Самые весомые кости вперёд, ничтожные прочь.
    fn sorted(self) -> Bind {
        self.mix(self, 0.0)
    }

    pub fn limb(n: usize, k: usize) -> Bind {
        Bind::one(LIMB + n.min(LIMBS - 1) * PER_LIMB + k)
    }

    /// Доля `w` переходит к `o`. Остаются четыре самые весомые кости.
    pub fn mix(self, o: Bind, w: f32) -> Bind {
        if w >= 0.999 {
            return o;
        }
        let mut all: [(u8, f32); 8] = [(0, 0.0); 8];
        let mut n = 0;
        for (b, k) in [(self, 1.0 - w), (o, w)] {
            for i in 0..4 {
                let share = b.share[i] * k;
                if share > 1e-4 {
                    if let Some(a) = all[..n].iter_mut().find(|a| a.0 == b.bone[i]) {
                        a.1 += share;
                    } else {
                        all[n] = (b.bone[i], share);
                        n += 1;
                    }
                }
            }
        }
        all[..n].sort_by(|a, b| b.1.total_cmp(&a.1));
        let sum: f32 = all[..n.min(4)].iter().map(|a| a.1).sum::<f32>().max(1e-6);
        let mut r = Bind::default();
        for i in 0..n.min(4) {
            (r.bone[i], r.share[i]) = (all[i].0, all[i].1 / sum);
        }
        r
    }
}

impl Rig {
    /// Кости вокруг точки: у сустава кожа делится между теми, что рядом.
    pub fn hold(&self, n: usize, p: Vec3) -> Bind {
        const SOFT: f32 = 0.16;
        let last = if self.limb.stand { 3 } else { 2 };
        let at = self.bones_from(p);
        let k = self.bone_at(p).0;
        // у толстой ноги складка под коленом уходит от сустава дальше, чем у тонкой
        let far = |t: f32| (0.5 - 0.5 * t / SOFT).max(0.0);
        // от ближней кости доля передаётся дальше по цепочке, с каждым суставом меньше. Брать только одну соседку нельзя:
        // посреди короткой голени колено и щиколотка тянули бы одинаково, и кожа рвалась бы между ними
        let mut share = [0.0f32; 4];
        share[k] = 1.0;
        let odds = |i: usize, j: usize| {
            let t = if j < i { at[i].1 } else { 1.0 - at[i].1 };
            let s = far(t).max(self.lend(p, i, j));
            s / (1.0 - s)
        };
        (0..k).rev().for_each(|j| share[j] = share[j + 1] * odds(j + 1, j));
        (k + 1..=last).for_each(|j| share[j] = share[j - 1] * odds(j - 1, j));
        let sum: f32 = share.iter().sum();
        let first = Bind::limb(n, 0).bone[0];
        Bind { bone: [0, 1, 2, 3].map(|i| first + i), share: share.map(|s| s / sum) }.sorted()
    }
}

/// Конечность в покое.
#[derive(Clone, Copy, Debug)]
pub struct RestLimb {
    pub at: f32,
    pub stand: bool,
    pub hind: bool,
    /// Какая по счёту часть: у зеркальных одна и та же.
    pub piece: usize,
    /// Бирка части: по ней ногу узнают, когда в списке всё переставили.
    pub tag: u16,
    /// За что держится корень, если конечность сидит не на туловище.
    pub host: Option<Bind>,
    pub side: f32,
    pub hip: Vec3,
    pub knee: Vec3,
    pub ankle: Vec3,
    pub ball: Vec3,
    pub toe: Vec3,
    /// Толщина мышц у тела: из неё сила ноги.
    pub thick: f32,
    pub end: crate::plan::End,
}

/// Мягкая часть в покое: корень, кончик и за что держится.
#[derive(Clone, Copy, Debug)]
pub struct RestLoose {
    pub root: Vec3,
    pub tip: Vec3,
    /// Номер своей кости части.
    pub own: usize,
    pub tag: u16,
    pub side: f32,
    /// Насколько часть длинная от корня до кончика против всего своего размаха: у широкого гребня меньше единицы.
    pub slim: f32,
    /// Собственных качаний в секунду: маленькое ухо дрожит часто, хобот качается лениво.
    pub rate: f32,
}

/// Зверь в покое глазами походки.
#[derive(Clone, Debug, Default)]
pub struct Rest {
    pub nodes: Vec<Vec3>,
    pub chest: f32,
    pub hip: f32,
    pub limbs: Vec<RestLimb>,
    pub loose: Vec<RestLoose>,
    /// За что держится каждая несгибаемая часть, по порядку их костей.
    pub owns: Vec<Bind>,
    /// Наибольшая полуширина и полувысота туловища: по ним строится столкновение.
    pub half_w: f32,
    pub half_h: f32,
    /// Самое переднее место морды и её полутолщина: этим бодают.
    pub snout: (Vec3, f32),
    pub kilos: f32,
    /// Центр тяжести в покое.
    pub heart: Vec3,
    /// Докуда вперёд достаёт морда.
    pub nose: f32,
    /// Полуширина и полувысота у каждого позвонка.
    pub girth: Vec<Vec2>,
}

impl Rest {
    pub fn new(g: &Genome, c: &Creature) -> Rest {
        let limbs = c
            .solids
            .iter()
            .filter_map(|s| {
                let Body::Limb(r) = &c.grown[s.piece].body else { return None };
                let f = |p: Vec3| crate::creature::flip(p, s.flip);
                Some(RestLimb {
                    at: c.grown[s.piece].at,
                    stand: r.limb.stand,
                    hind: r.limb.bend.cos() > 0.3,
                    piece: s.piece,
                    tag: c.tags[s.piece],
                    host: (g.pieces[s.piece].on > 0).then_some(s.bind),
                    side: if s.flip { -1.0 } else { 1.0 },
                    hip: f(r.hip),
                    knee: f(r.knee),
                    ankle: f(r.ankle),
                    ball: f(r.ball),
                    toe: f(r.toe),
                    thick: r.limb.thick,
                    end: r.limb.end,
                })
            })
            .collect();
        let loose = c.solids.iter().filter(|s| s.loose.is_some()).filter_map(|s| {
            let Body::Lump(l) = &c.grown[s.piece].body else { return None };
            let f = |p: Vec3| crate::creature::flip(p, s.flip);
            let (root, tip) = (f(l.root()), f(l.tip()));
            Some(RestLoose { root, tip, tag: c.tags[s.piece], side: if s.flip { -1.0 } else { 1.0 }, slim: (root.distance(tip) / l.reach.max(1e-3)).clamp(0.1, 1.0), own: s.own.bone[0] as usize, rate: (1.35 / root.distance(tip).max(0.03).sqrt()).clamp(1.4, 5.0) })
        });
        // у кого рта нет, тот бодает концом хребта
        let n0 = &g.nodes[0];
        let bare = (Vec3::new(0.0, n0.at.y + n0.sag, n0.at.x + 0.6 * n0.half_w), n0.half_w);
        let snout = c.solids.iter().filter(|s| g.pieces[s.piece].on == 0).filter_map(|s| {
            let Body::Jaws(k) = &c.grown[s.piece].body else { return None };
            // только голова спереди: рот на боку или на хвосте не таранит
            (k.o.z > n0.at.x - 0.35).then(|| (k.o + k.f * 0.80 * k.l, 0.13 * k.l))
        });
        let snout = snout.fold(bare, |a, b| if b.0.z > a.0.z { b } else { a });
        let core = &g.nodes[g.chest as usize..=g.hip as usize];
        Rest {
            nodes: g.nodes.iter().map(|n| Vec3::new(0.0, n.at.y + n.sag, n.at.x)).collect(),
            chest: g.chest as f32,
            hip: g.hip as f32,
            limbs,
            loose: loose.collect(),
            owns: c.solids.iter().filter(|s| s.limb.is_none()).map(|s| s.bind).collect(),
            half_w: core.iter().map(|n| n.half_w).fold(0.0, f32::max),
            half_h: core.iter().map(|n| n.half_h).fold(0.0, f32::max),
            snout,
            kilos: 0.0,
            heart: Vec3::ZERO,
            nose: g.nodes[0].at.x + 0.6 * g.nodes[0].half_w,
            girth: g.nodes.iter().map(|n| Vec2::new(n.half_w, n.half_h)).collect(),
        }
    }
}
