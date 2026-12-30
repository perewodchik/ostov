//! Зверь целиком: туловище, голова и конечности одним объёмом, плюс твёрдые детали и поза.
use crate::Flesh;
use crate::form::{Hard, Part, smin, smooth};
use crate::genome::Genome;
use crate::limbs::Rig;
use crate::plan::{Cover, End, Hide, Pose};
use crate::rig::{Bind, HEAD, LIMB, PER_LIMB};
use crate::skull::Skull;
use glam::{Quat, Vec3};

pub struct Creature {
    pub torso: Flesh,
    pub skull: Skull,
    pub rigs: Vec<Rig>,
    pub hide: Hide,
    pub hard: Hard,
    /// За какую кость держится каждая точка твёрдых деталей.
    pub hard_bind: Vec<Bind>,
    pose: Pose,
    /// Поворот и сдвиг середины тела вбок по кольцам: место, поворот, новая середина.
    bend: Vec<(f32, f32, Vec3, Vec3)>,
    pub ground: f32,
}

/// Что рядом с точкой или блоком: остальное считать незачем.
pub struct Near {
    rings: Option<(usize, usize)>,
    head: bool,
    limbs: Vec<(u8, Vec<u16>)>,
}

/// Всё, что шейдеру нужно знать про место на коже.
#[derive(Clone, Copy, Debug, Default)]
pub struct Spotlight {
    pub s: f32,
    /// 0 у носа, 1 у кончика хвоста.
    pub length: f32,
    /// 0 хребет, 1 живот.
    pub belly: f32,
    /// На конечности 0 у туловища и 1 на пальцах, на голове 0 у затылка и 1 у носа.
    pub distal: f32,
    pub bare: f32,
    pub wet: f32,
    pub thin: f32,
    pub flesh: f32,
    /// 0 туловище, 1 голова, -1 конечности: так переход к ноге не проходит через голову.
    pub part: f32,
    pub flow: Vec3,
    pub fur: f32,
    pub bind: Bind,
}

impl Creature {
    pub fn new(g: &Genome, pose: Pose, cell: f32) -> Creature {
        let torso = Flesh::new(g, cell);
        let mut hard = Hard::default();
        let mut hard_bind = vec![];
        let n0 = &g.nodes[0];
        let mut skull = Skull::new(g.head, Vec3::new(0.0, n0.at.y + n0.sag, n0.at.x));
        let start = std::mem::take(&mut skull.hard);
        let mut rigs = vec![];
        for (i, l) in g.limbs.iter().enumerate() {
            let (c, size) = torso.section_at(l.at);
            for side in [1.0f32, -1.0] {
                // шаг: диагональные ноги вместе
                let step = pose.step * side * if (i % 2 == 0) ^ l.hind { 1.0 } else { -1.0 };
                let hip = c + if l.hind { Vec3::new(side * size.x * 0.56, -size.y * 0.12, 0.0) } else { Vec3::new(side * size.x * 0.62, -size.y * 0.30, 0.0) };
                rigs.push(Rig::new(*l, side, hip, step, l.len, &mut hard));
                // копыта и когти сидят на пальцах, ногти на кисти
                let last = if l.end == End::Hand { 2 } else { 3 };
                hard_bind.resize(hard.pos.len(), Bind::one(LIMB + (rigs.len() - 1) * PER_LIMB + last));
            }
        }
        let mut c = Creature { torso, skull, rigs, hide: g.hide, hard, hard_bind, pose, bend: vec![], ground: 0.0 };
        c.make_bend();
        // детали конечностей стоят как есть, детали головы поворачиваются вместе с ней
        let mut head = start;
        for (p, n) in head.pos.iter_mut().zip(&mut head.normal) {
            (*p, *n) = c.posed(*p, *n, 0.0);
        }
        c.grow_crest(g);
        c.hard.append(head);
        c.hard_bind.resize(c.hard.pos.len(), Bind::one(HEAD));
        c
    }

    fn make_bend(&mut self) {
        let rings = self.torso.rings_at();
        let (chest, hip, end) = (self.torso.chest_at(), self.torso.hip_at(), rings.last().unwrap().0);
        let yaw = |s: f32| {
            if s < chest {
                self.pose.head_turn * smooth(chest, chest * 0.12, s)
            } else {
                let t = ((s - hip) / (end - hip)).clamp(0.0, 1.0);
                self.pose.tail_sway * (1.6 * (t * 3.6).sin() * t.sqrt())
            }
        };
        let mid = rings.iter().position(|r| r.0 >= (chest + hip) * 0.5).unwrap_or(0);
        let mut out: Vec<(f32, f32, Vec3, Vec3)> = rings.iter().map(|(s, c)| (*s, yaw(*s), *c, *c)).collect();
        for i in mid + 1..out.len() {
            let d = out[i].2 - out[i - 1].2;
            out[i].3 = out[i - 1].3 + Quat::from_rotation_y((out[i].1 + out[i - 1].1) * 0.5) * d;
        }
        for i in (0..mid).rev() {
            let d = out[i].2 - out[i + 1].2;
            out[i].3 = out[i + 1].3 + Quat::from_rotation_y((out[i].1 + out[i + 1].1) * 0.5) * d;
        }
        self.bend = out;
    }

    /// Переносит точку покоя в позу: шея и хвост изгибаются вбок.
    pub fn posed(&self, p: Vec3, n: Vec3, s: f32) -> (Vec3, Vec3) {
        let i = self.bend.partition_point(|b| b.0 <= s).clamp(1, self.bend.len() - 1);
        let (a, b) = (&self.bend[i - 1], &self.bend[i]);
        let t = ((s - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
        let q = Quat::from_rotation_y(a.1 + (b.1 - a.1) * t);
        (a.3.lerp(b.3, t) + q * (p - a.2.lerp(b.2, t)), q * n)
    }

    fn grow_crest(&mut self, g: &Genome) {
        let h = g.hide.crest;
        if h < 0.01 || g.hide.cover == Cover::Fur {
            return;
        }
        let end = self.bend.last().unwrap().0;
        let count = 26;
        let mut hard = Hard::default();
        for i in 0..count {
            let t = i as f32 / (count - 1) as f32;
            let s = end * (0.035 + 0.80 * t);
            let (top, up, back) = self.torso.ridge(s);
            // выше всего над плечами, к хвосту сходит на нет
            let k = 0.35 + 0.65 * (-((t - 0.24) / 0.20).powi(2)).exp();
            let k = k * smooth(0.0, 0.06, t) * (1.0 - 0.75 * smooth(0.5, 1.0, t)) * if i % 2 == 0 { 1.0 } else { 0.78 };
            let l = h * k;
            let w = l * 0.24 + 0.004;
            let a = top - up * w * 0.7;
            let tip = top + up * l + back * l * 0.85;
            let from = hard.pos.len();
            hard.tube(&[a, top + up * l * 0.45 + back * l * 0.18, top + up * l * 0.82 + back * l * 0.50, tip], &[w, w * 0.72, w * 0.36, 0.001], Vec3::X, 0.42, 2.0);
            for j in from..hard.pos.len() {
                let (p, n) = self.posed(hard.pos[j], hard.normal[j], s);
                (hard.pos[j], hard.normal[j]) = (p, n);
            }
            let hold = self.hold(Vec3::ZERO, s, 0.0, &[]);
            self.hard_bind.resize(self.hard.pos.len() + hard.pos.len(), hold);
        }
        self.hard.append(hard);
    }

    pub fn bounds(&self) -> (Vec3, Vec3) {
        let (mut lo, mut hi) = self.torso.bounds();
        let mut add = |c: Vec3, r: f32| {
            lo = lo.min(c - r);
            hi = hi.max(c + r);
        };
        add(self.skull.centre, self.skull.reach);
        for r in &self.rigs {
            for p in &r.parts {
                add(p.centre, p.reach);
            }
        }
        (lo, hi)
    }

    /// Кто может повлиять на поверхность внутри шара.
    pub fn near(&self, c: Vec3, r: f32, cell: f32) -> Near {
        let margin = r + 2.0 * cell;
        let touch = |p: &Part, k: f32| (p.centre - c).length() < p.reach + margin + k;
        let limbs = self
            .rigs
            .iter()
            .enumerate()
            .filter_map(|(i, rig)| {
                let ids: Vec<u16> = rig
                    .parts
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| touch(p, p.k.max(rig.root_k)) && p.dist(c) < margin + p.k.max(rig.root_k) * 1.2)
                    .map(|(j, _)| j as u16)
                    .collect();
                (!ids.is_empty()).then_some((i as u8, ids))
            })
            .collect();
        Near { rings: self.torso.reach(c, r), head: (self.skull.centre - c).length() < self.skull.reach + margin + 0.1 * self.skull.l, limbs }
    }

    fn torso_at(&self, p: Vec3, near: &Near) -> (f32, f32) {
        near.rings.and_then(|w| self.torso.reach_within(p, w)).map_or((1.0, 0.0), |r| self.torso.field_on(p, r.0, r.1))
    }

    pub fn field(&self, p: Vec3, near: &Near) -> f32 {
        let (mut body, _) = self.torso_at(p, near);
        if near.head {
            body = smin(body, self.skull.dist(p), 0.16 * self.skull.l);
        }
        let mut best = body;
        for (i, ids) in &near.limbs {
            let r = &self.rigs[*i as usize];
            best = best.min(smin(body, r.dist(p, ids), r.root_k));
        }
        best
    }

    pub fn describe(&self, p: Vec3, n: Vec3, near: &Near) -> Spotlight {
        let end = self.bend.last().unwrap().0;
        let (torso, s) = self.torso_at(p, near);
        let mut o = Spotlight { s, length: s / end, fur: 1.0, ..Default::default() };
        let (c, dir, size) = self.torso.frame(s);
        // живот: и по месту на сечении, и по тому, куда смотрит кожа
        let v = (p - c).dot(dir.cross(Vec3::X).normalize_or(Vec3::Y)) / size.y;
        let v = if dir.cross(Vec3::X).y < 0.0 { -v } else { v };
        o.belly = smooth(0.25, -0.75, 0.6 * v + 0.4 * n.y);
        o.flow = dir + Vec3::NEG_Y * 0.40 * (1.0 - n.y.abs());
        let neck = smooth(self.torso.chest_at() * 1.15, self.torso.chest_at() * 0.5, s);
        let tail = smooth(self.torso.hip_at(), end, s);
        // грива на загривке, пышный хвост, короткая шерсть на боках
        o.fur = 0.85 + (self.hide.crest * 9.0).min(1.3) * neck * smooth(0.1, 0.8, v) + 0.45 * neck * o.belly + 0.9 * (tail * std::f32::consts::PI).sin().max(0.0);
        let spine = s;
        let (mut skull, mut held) = (0.0, vec![]);
        if near.head {
            let d = self.skull.dist(p);
            let w = smooth(0.05 * self.skull.l, -0.05 * self.skull.l, d - torso);
            skull = w;
            if w > 0.0 {
                let f = self.skull.face(p, n);
                o.s *= 1.0 - w;
                o.length *= 1.0 - w;
                // низ морды и щёки светлые
                let chin = smooth(0.075, -0.045, f.u) * smooth(0.75, -0.2, n.y);
                o.belly += (chin - o.belly) * w;
                o.flow = o.flow.lerp(self.skull.flow(p), w);
                let len = 0.25 + 0.42 * smooth(0.70, 0.10, f.f) + 0.95 * smooth(0.34, 0.10, f.f) * smooth(0.12, -0.10, f.u);
                o.fur += ((len * (1.0 - f.bare)).max(0.0) * (1.0 - 0.45 * f.ear) * (1.0 - 0.93 * f.cup) - o.fur) * w;
                // влажная кожаная мочка носа бывает только у пушистых
                o.bare = if self.hide.cover == Cover::Fur { f.bare } else { f.lid.max(f.flesh) } * w;
                o.wet = f.wet * w;
                o.thin = f.ear * (0.25 + 0.75 * f.cup) * w;
                o.flesh = f.flesh * w;
                o.part = w;
                o.distal = f.f.clamp(0.0, 1.0) * w;
            }
        }
        for (i, ids) in &near.limbs {
            let r = &self.rigs[*i as usize];
            let d = r.dist(p, ids);
            let w = smooth(0.55 * r.root_k, -0.35 * r.root_k, d - torso);
            if w > 0.0 {
                let (t, bone) = r.along(p);
                held.push((*i as usize, w));
                let inner = smooth(0.35, 1.0, -n.x * r.side) * (1.0 - smooth(0.12, 0.38, t));
                // у туловища нога красится как туловище, иначе на бедре видна заплата
                o.belly *= 1.0 - 0.9 * w * smooth(-0.35, 0.35, n.x * r.side);
                let own = w * smooth(0.02, 0.20, t);
                o.belly += (inner * 0.70 - o.belly) * own;
                o.distal += (t - o.distal) * w;
                o.flow = o.flow.lerp(bone, w * smooth(0.05, 0.35, t));
                let long = if r.limb.end == End::Hand { 0.55 } else { 0.70 };
                let feather = 0.55 * smooth(0.2, 0.45, t) * smooth(0.8, 0.6, t) * smooth(0.2, 0.9, -n.z);
                o.fur += (long * (1.0 - 0.72 * smooth(0.35, 0.9, t)) + feather - o.fur) * w * smooth(0.0, 0.25, t).max(0.3);
                if r.limb.end == End::Hand {
                    let palm = smooth(0.84, 0.93, t) * smooth(0.1, 0.7, -n.x * r.side * 0.5 - n.y * 0.7);
                    o.bare = o.bare.max(palm * w);
                    o.fur *= 1.0 - 0.8 * smooth(0.88, 0.95, t) * w;
                } else {
                    o.bare = o.bare.max(w * smooth(0.86, 0.93, t) * smooth(-0.3, -0.8, n.y));
                }
                let (rs, _) = (self.torso.mark(r.limb.at), 0);
                o.s += (rs - o.s) * w;
                o.part += (-1.0 - o.part) * w;
            }
        }
        o.bind = self.hold(p, spine, skull, &held);
        o.fur = (o.fur * (1.0 - o.bare)).max(0.0);
        o.flow = (o.flow - n * o.flow.dot(n)).normalize_or(n.any_orthonormal_vector());
        o
    }

    /// Места, которым нужна мелкая сетка: центр, радиус, во сколько раз мельче.
    pub fn close_ups(&self) -> Vec<(Vec3, f32, f32)> {
        let mut v = vec![(self.skull.centre, self.skull.reach * 1.04, 0.40 * (self.skull.l / 0.42).clamp(0.6, 1.3))];
        for r in &self.rigs {
            if r.limb.end != End::Hoof {
                v.push((r.end.0, r.end.1, if r.limb.end == End::Hand { 0.38 } else { 0.48 }));
            }
        }
        v
    }

    /// За что взялась мышь, если не за туловище: 0 голова, 1 и дальше пары конечностей.
    /// Вместе с расстоянием по лучу.
    pub fn pick(&self, from: Vec3, dir: Vec3) -> Option<(usize, f32)> {
        // голова повёрнута вместе с шеей, поэтому луч переносится к ней в покой
        let b = &self.bend[0];
        let q = Quat::from_rotation_y(-b.1);
        let (hf, hd) = (q * (from - b.3) + b.2, q * dir);
        let march = |f: &dyn Fn(Vec3) -> f32, o: Vec3, d: Vec3, c: Vec3, r: f32| -> Option<f32> {
            let mid = (c - o).dot(d);
            let miss = (c - o - d * mid).length();
            if miss > r || mid < 0.0 {
                return None;
            }
            let half = (r * r - miss * miss).sqrt();
            let (mut t, end) = ((mid - half).max(0.0), mid + half);
            for _ in 0..90 {
                let v = f(o + d * t);
                if v < 0.003 {
                    return Some(t);
                }
                t += v * 0.8;
                if t > end {
                    return None;
                }
            }
            None
        };
        let mut best = march(&|p| self.skull.dist(p), hf, hd, self.skull.centre, self.skull.reach).map(|t| (0, t));
        for (i, r) in self.rigs.iter().enumerate() {
            let all: Vec<u16> = (0..r.parts.len() as u16).collect();
            let c = r.hip.lerp(r.ball, 0.5);
            let reach = r.hip.distance(r.ball) * 0.5 + r.knee.distance(c).max(r.limb.foot * 1.6) * 0.6 + r.limb.thick;
            if let Some(t) = march(&|p| r.dist(p, &all), from, dir, c, reach)
                && best.is_none_or(|b| t < b.1)
            {
                best = Some((1 + i / 2, t));
            }
        }
        best
    }

    /// Глаза в позе: середина, радиус, взгляд, верх.
    pub fn eyes(&self) -> [(Vec3, f32, Vec3, Vec3); 2] {
        self.skull.eyes.map(|e| {
            let (c, look) = self.posed(e.c, e.look, 0.0);
            let (_, up) = self.posed(e.c, e.up, 0.0);
            (c, e.r, look, up)
        })
    }
}

impl Hard {
    pub fn append(&mut self, o: Hard) {
        let base = self.pos.len() as u32;
        self.pos.extend(o.pos);
        self.normal.extend(o.normal);
        self.uv.extend(o.uv);
        self.kind.extend(o.kind);
        self.index.extend(o.index.iter().map(|i| i + base));
    }
}
