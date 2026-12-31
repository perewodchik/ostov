//! Как надеть сетку одного тела на другое, не строя её заново: у каждой кости есть своя рамка,
//! и сетка переезжает из старых рамок в новые. Пока тело тянут, видно именно это.
use crate::creature::{Body, Creature, flip};
use crate::rig::{BONES, Bind, HEAD, PER_LIMB, SPINE};
use glam::{Affine3A, Mat3, Vec3, Vec3A};

/// Рамки одной части с одной стороны.
struct Part {
    tag: u16,
    flip: bool,
    /// Чем держится и где корень на коже.
    root: Bind,
    seat: Vec3,
    /// Куда стянуть её кожу, когда её рисует кто-то другой: у глаза внутрь шара, чтобы стянутое не видно было между век.
    sunk: Vec3,
    first: usize,
    bones: Vec<Affine3A>,
    loose: Option<usize>,
}

/// Рамки всех костей в покое.
pub struct Frames {
    spine: Vec<Affine3A>,
    /// Концы, грудь и таз: по ним позвонки двух тел находят друг друга.
    knots: [f32; 4],
    parts: Vec<Part>,
}

/// Срослись ли части сетки с кожей вокруг.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sewn {
    /// Нет, каждая сама по себе.
    No,
    /// Только кромкой: повернуться на месте такая может, а переехать нет.
    Rim,
    /// Со всем зверем.
    Whole,
}

/// Кость старой сетки на новом теле: за какими костями ехать и какой поправкой.
#[derive(Clone, Copy, Debug)]
pub struct Hold {
    pub to: Bind,
    pub map: Affine3A,
}

impl Default for Hold {
    fn default() -> Self {
        Hold { to: Bind::one(0), map: Affine3A::IDENTITY }
    }
}

impl Hold {
    /// Кости больше нет на экране: всё, что за неё держалось, собрано в точку.
    pub fn shut(&self) -> bool {
        self.map.matrix3.x_axis.length_squared() < 1e-6
    }

    /// Готовая кость в позе `bones`.
    pub fn pose(&self, bones: &[Affine3A]) -> Affine3A {
        if self.to.share[0] > 0.999 {
            return bones[self.to.bone[0] as usize] * self.map;
        }
        let mut m = Affine3A { matrix3: glam::Mat3A::ZERO, translation: Vec3A::ZERO };
        for i in (0..4).filter(|i| self.to.share[*i] > 0.0) {
            let b = bones[self.to.bone[i] as usize];
            m.matrix3 += b.matrix3 * self.to.share[i];
            m.translation += b.translation * self.to.share[i];
        }
        m * self.map
    }
}

fn between(k: &[f32; 4], to: &[f32; 4], u: f32) -> f32 {
    for i in 0..3 {
        if u <= k[i + 1] || i == 2 {
            let t = ((u - k[i]) / (k[i + 1] - k[i]).max(1e-3)).clamp(0.0, 1.0);
            return to[i] + (to[i + 1] - to[i]) * t;
        }
    }
    u
}

fn line(u: f32) -> Bind {
    let i = (u.max(0.0) as usize).min(SPINE - 2);
    let f = (u - i as f32).clamp(0.0, 1.0);
    if f < 1e-3 { Bind::one(i) } else if f > 0.999 { Bind::one(i + 1) } else { Bind { bone: [i as u8, i as u8 + 1, 0, 0], share: [1.0 - f, f, 0.0, 0.0] } }
}

/// Собирает всё в одну точку.
fn point(p: Vec3) -> Affine3A {
    // не ровно ноль: из такой матрицы движок ещё может вынуть направления
    Affine3A::from_scale_rotation_translation(Vec3::splat(1e-5), glam::Quat::IDENTITY, p)
}

impl Creature {
    fn spine_frame(&self, u: f32) -> Affine3A {
        let last = self.torso.last_node();
        let (c, back, size) = self.torso.frame(self.torso.mark(u));
        let (a, b) = ((u - 1.0).max(0.0), (u + 1.0).min(last));
        let seg = (self.torso.mark(b) - self.torso.mark(a)) / (b - a);
        let fwd = -back;
        Affine3A::from_mat3_translation(Mat3::from_cols(Vec3::X * size.x, fwd.cross(Vec3::X) * size.y, fwd * seg), c)
    }

    /// Как сильно хребет тянет кожу между соседними позвонками: метров на метр. Около единицы картинка уже плывёт.
    pub fn strain(hold: &[Hold], old: &Frames) -> f32 {
        let mut most = 0.0f32;
        for i in 0..old.spine.len().saturating_sub(1) {
            let (a, b) = (old.spine[i], old.spine[i + 1]);
            for e in [Vec3::X, Vec3::Y, Vec3::NEG_Y] {
                let q = (a.transform_point3(e) + b.transform_point3(e)) * 0.5;
                let way = a.translation.distance(b.translation).max(0.03);
                most = most.max(hold[i].map.transform_point3(q).distance(hold[i + 1].map.transform_point3(q)) / way);
            }
        }
        most
    }

    pub fn frames(&self) -> Frames {
        let last = self.torso.last_node();
        let node = |s: f32| self.torso.node_at(s);
        let mirror = |m: Affine3A, on: bool| if on { Affine3A::from_scale(Vec3::new(-1.0, 1.0, 1.0)) * m } else { m };
        let parts = self
            .solids
            .iter()
            .map(|s| {
                let g = &self.grown[s.piece];
                let at = &g.seat;
                let bones = match &g.body {
                    Body::Limb(r) => {
                        let (a, b) = (r.hip.distance(r.knee), r.knee.distance(r.ankle));
                        let crook = r.knee - r.hip.lerp(r.ankle, a / (a + b).max(1e-3));
                        let crook = if r.limb.extra > 0 { r.crook } else { crook };
                        let hinge = (r.ankle - r.hip).cross(crook).normalize_or(Vec3::X);
                        let low = r.middle().last().copied().unwrap_or(r.knee);
                        let bone = |a: Vec3, b: Vec3, wide: f32| {
                            let y = (b - a).normalize_or(Vec3::NEG_Y);
                            let z = (hinge - y * hinge.dot(y)).normalize_or(y.any_orthonormal_vector());
                            // у короткой кости кожа торчит далеко за её концы: по длине её тянет не больше, чем по толщине
                            let long = (a.distance_squared(b) + 0.5 * wide * wide).sqrt();
                            Affine3A::from_mat3_translation(Mat3::from_cols(y.cross(z) * wide, y * long, z * wide), (a + b) * 0.5)
                        };
                        let l = &r.limb;
                        let shin = (l.thick + 2.0 * l.thin) / 3.0;
                        // стопа растёт целиком, а не вытягивается
                        let foot = |a: Vec3, b: Vec3| {
                            let mut m = bone(a, b, l.foot);
                            m.matrix3.y_axis = m.matrix3.y_axis.normalize() * l.foot;
                            m
                        };
                        let mut all = if l.jointed() {
                            vec![bone(r.hip, r.knee, l.thick), bone(low, r.ankle, shin), bone(r.ankle, r.ball, (l.thin * l.foot).sqrt()), foot(r.ball, r.toe)]
                        } else {
                            vec![bone(r.hip, r.knee, l.thick), bone(low, r.ankle, shin), foot(r.ankle, r.toe), foot(r.ankle, r.toe)]
                        };
                        let mut from = r.knee;
                        for m in r.middle() {
                            all.push(bone(from, *m, shin));
                            from = *m;
                        }
                        all
                    }
                    body => {
                        let k = match body { Body::Jaws(j) => j.l, _ => self.sizes[s.piece] }.max(1e-3);
                        vec![Affine3A::from_mat3_translation(Mat3::from_cols(at.side, at.up, at.axis) * k, at.p)]
                    }
                };
                Part {
                    tag: self.tags[s.piece],
                    flip: s.flip,
                    root: s.bind,
                    seat: flip(at.p, s.flip),
                    sunk: flip(match &g.body { Body::Lump(l) => l.eye.map_or(at.p, |e| e.c - e.look * e.r * 0.4), _ => at.p }, s.flip),
                    first: s.own.bone[0] as usize,
                    bones: bones.into_iter().map(|b| mirror(b, s.flip)).collect(),
                    loose: s.loose.map(|k| crate::rig::LOOSE + k),
                }
            })
            .collect();
        Frames { spine: (0..=last as usize).map(|i| self.spine_frame(i as f32)).collect(), knots: [0.0, node(self.torso.chest_at()), node(self.torso.hip_at()), last], parts }
    }

    /// Надевает сетку тела с рамками `old` на это тело. `hide`: части, которые сейчас рисует кто-то другой;
    /// они и те, кого больше нет, собираются в точку на своём прежнем месте.
    /// `sewn`: части срослись с телом. Если такую переставили далеко, кожа между ними порвалась бы через весь экран,
    /// поэтому она прячется, пока не построится на новом месте.
    pub fn fit(&self, now: &Frames, old: &Frames, sewn: Sewn, hide: &dyn Fn(u16) -> bool) -> Vec<Hold> {
        let mut out = vec![Hold::default(); BONES];
        let same = old.spine.len() == now.spine.len();
        for (i, f) in old.spine.iter().enumerate() {
            let u = if same { i as f32 } else { between(&old.knots, &now.knots, i as f32) };
            let new = if u.fract() < 1e-3 { now.spine[u as usize] } else { self.spine_frame(u) };
            out[i] = Hold { to: line(u), map: if *f == new { Affine3A::IDENTITY } else { new * f.inverse() } };
        }
        out[HEAD] = Hold { to: Bind::one(HEAD), map: out[0].map };
        for p in &old.parts {
            let new = now.parts.iter().find(|n| n.tag == p.tag && n.flip == p.flip && !hide(p.tag));
            // суставов стало больше или меньше: сама нога почти там же, поэтому каждая старая кость едет с ближайшей новой,
            // пока не построится точная. Иначе нога моргнула бы
            if let Some(n) = new.filter(|n| n.bones.len() != p.bones.len()) {
                for (k, a) in p.bones.iter().enumerate() {
                    let near = |i: &usize| n.bones[*i].translation.distance_squared(a.translation);
                    let to = (0..n.bones.len()).min_by(|x, y| near(x).total_cmp(&near(y))).unwrap_or(0);
                    out[p.first + k] = Hold { to: Bind::one(n.first + to), map: Affine3A::IDENTITY };
                }
                continue;
            }
            let carried = |out: &[Hold], at: Vec3| {
                let (mut q, mut w) = (Vec3::ZERO, 0.0);
                for i in (0..4).filter(|i| p.root.share[*i] > 0.0) {
                    q += out[p.root.bone[i] as usize].map.transform_point3(at) * p.root.share[i];
                    w += p.root.share[i];
                }
                q / w.max(1e-6)
            };
            // корень уехал или часть сильно выросла: кожа вокруг неё порвалась бы
            let torn = |map: &Affine3A, most: f32| {
                let m = p.bones[0].matrix3;
                map.transform_point3(p.seat).distance(carried(&out, p.seat)) > most
                    || [m.x_axis, -m.x_axis, m.z_axis, -m.z_axis].into_iter().any(|e| { let q = p.seat + Vec3::from(e); map.transform_point3(q).distance(carried(&out, q)) > most })
            };
            let root = |n: &Part| n.bones[0] * p.bones[0].inverse();
            let whole = |n: &&Part| {
                let most = if p.bones.len() > 1 { 0.10 } else { 0.06 };
                carried(&out, p.seat).distance(n.seat) <= most && !torn(&root(n), most)
            };
            let new = new.filter(|n| sewn != Sewn::Whole || whole(n));
            // пришитая кромкой не прячется, а отстаёт от руки ровно настолько, чтобы кромка не порвалась:
            // новая уже строится и придёт через мгновение
            let base = (0..4).filter(|i| p.root.share[*i] > 0.0).fold(Affine3A { matrix3: glam::Mat3A::ZERO, translation: Vec3A::ZERO }, |mut m, i| {
                let h = out[p.root.bone[i] as usize].map;
                m.matrix3 += h.matrix3 * p.root.share[i];
                m.translation += h.translation * p.root.share[i];
                m
            });
            let part = |a: Affine3A, t: f32| Affine3A { matrix3: base.matrix3 * (1.0 - t) + a.matrix3 * t, translation: base.translation * (1.0 - t) + a.translation * t };
            let lag = new.filter(|_| sewn == Sewn::Rim).and_then(|n| [1.0, 0.75, 0.5, 0.25, 0.0].into_iter().find(|t| !torn(&part(root(n), *t), 0.09))).unwrap_or(if sewn == Sewn::Rim { 0.0 } else { 1.0 });
            let mut set = |k: usize, h: Hold| out[p.first + k] = h;
            if let Some(n) = new {
                for (k, (a, b)) in p.bones.iter().zip(&n.bones).enumerate() {
                    let map = if a == b { Affine3A::IDENTITY } else { *b * a.inverse() };
                    set(k, Hold { to: Bind::one(n.first + k), map: if lag < 1.0 { part(map, lag) } else { map } });
                }
                if let Some(l) = p.loose {
                    out[l] = Hold { to: Bind::one(n.loose.unwrap_or(n.first)), map: out[p.first].map };
                }
            } else {
                let (mut to, mut q, mut w) = (Bind::one(0), Vec3::ZERO, 0.0);
                for i in (0..4).filter(|i| p.root.share[*i] > 0.0) {
                    let (h, s) = (out[p.root.bone[i] as usize], p.root.share[i]);
                    q += h.map.transform_point3(p.sunk) * s;
                    w += s;
                    to = if w == s { h.to } else { to.mix(h.to, s / w) };
                }
                let h = Hold { to, map: point(q / w.max(1e-6)) };
                for k in 0..PER_LIMB.min(p.bones.len()) {
                    out[p.first + k] = h;
                }
                if let Some(l) = p.loose {
                    out[l] = h;
                }
            }
        }
        out
    }
}
