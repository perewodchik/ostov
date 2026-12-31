//! Зверь целиком: туловище и всё, что на него налепили, одним объёмом, плюс твёрдые детали.
use crate::Flesh;
use crate::design::{Family, Pupil};
use crate::form::{Hard, Part, smin, smooth};
use crate::genome::Genome;
use crate::limbs::Rig;
use crate::lump::{Lump, Mark, Seat};
use crate::plan::{Cover, End, Hide, Limb, Piece};
use crate::rig::{BONES, Bind, LOOSE, LOOSES, OWN, PER_LIMB};
use crate::skull::{Head, Skull};
use glam::{Mat3, Quat, Vec3};
use std::sync::Arc;

pub enum Body {
    Jaws(Skull),
    Limb(Box<Rig>),
    Lump(Box<Lump>),
}

/// Форма одной части для правой стороны. Левую даёт отражение.
pub struct Grown {
    pub body: Body,
    pub seat: Seat,
    /// Под каким местом хребта сидит вся цепочка, на которой она держится.
    pub at: f32,
    pub flips: Vec<bool>,
}

/// Часть на своём месте: какая форма и отражена ли.
#[derive(Clone, Debug)]
pub struct Solid {
    pub piece: usize,
    pub flip: bool,
    pub centre: Vec3,
    pub reach: f32,
    /// За что часть держится корнем.
    pub bind: Bind,
    /// Её собственная кость: едет за корнем, а в редакторе и сама по себе. У ноги это бедро.
    pub own: Bind,
    /// У конечности номер её цепочки.
    pub limb: Option<usize>,
    /// Своя мягкая кость, если часть болтается.
    pub loose: Option<usize>,
}

pub struct Creature {
    pub torso: Flesh,
    pub grown: Vec<Arc<Grown>>,
    /// Бирка и величина каждой части.
    pub tags: Vec<u16>,
    pub sizes: Vec<f32>,
    pub solids: Vec<Solid>,
    pub hide: Hide,
    pub hard: Hard,
    /// За какую кость держится каждая точка твёрдых деталей и чья она.
    pub hard_bind: Vec<Bind>,
    pub hard_owner: Vec<Owner>,
    /// Самые мягкие стыки: у черепов и у всего остального, м.
    jaw: f32,
    root: f32,
    /// Щель между ногой и всем, чего она только касается, м: она шире клетки сетки, поэтому кожа там не срастётся.
    gap: f32,
    /// Отпечатки формы туловища и каждой части вместе с её основой.
    trunk_key: u64,
    /// Как сходятся конечности: номер одной на число всех плюс номер другой.
    meet: Vec<Meet>,
    keys: Vec<u64>,
}

fn key(what: impl std::hash::Hash) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    what.hash(&mut h);
    std::hash::Hasher::finish(&h)
}

/// Чья точка: 0 туловище, k + 1 часть k. И с какой она стороны.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Owner {
    pub part: u8,
    pub flip: bool,
}

pub struct EyeBall {
    pub c: Vec3,
    pub r: f32,
    pub look: Vec3,
    pub up: Vec3,
    pub pupil: Pupil,
    pub tint: [u8; 3],
    pub bind: Bind,
    pub owner: Owner,
}

/// Что рядом с точкой или блоком: остальное считать незачем.
pub struct Near {
    rings: Option<(usize, usize)>,
    solids: Vec<(u16, Vec<u16>)>,
}

/// Всё, что шейдеру и скелету нужно знать про место на коже.
#[derive(Clone, Copy, Debug, Default)]
pub struct Spotlight {
    pub s: f32,
    /// 0 у носа, 1 у кончика хвоста.
    pub length: f32,
    /// 0 хребет, 1 живот.
    pub belly: f32,
    /// На конечности 0 у туловища и 1 на пальцах, на морде 0 у затылка и 1 у носа.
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
    pub owner: Owner,
}

pub fn flip(p: Vec3, on: bool) -> Vec3 {
    if on { Vec3::new(-p.x, p.y, p.z) } else { p }
}

/// Что делать там, где две конечности заходят друг в друга.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Meet {
    /// Между ними остаётся щель.
    Apart,
    /// Срастаются у корня.
    Root,
    /// Срастаются везде, где касаются.
    Whole,
}

/// Где стопа встала бы сама.
fn first_x(l: &Limb, hip: Vec3, clear: f32) -> f32 {
    (hip.x * 0.92 + l.reach.x).max(clear)
}

fn vary(t: f32, by: f32) -> f32 {
    by.powf(2.0 * t - 1.0)
}

/// Докуда достаёт самый мягкий стык среди частей.
fn soften(parts: &[Part], k: f32) -> f32 {
    1.5 * parts.iter().map(|p| p.k).fold(k, f32::max) * parts.iter().map(Part::slope).fold(1.0, f32::max)
}

/// Проекция `v` поперёк `axis`.
fn across(v: Vec3, axis: Vec3, spare: Vec3) -> Vec3 {
    let q = v - axis * v.dot(axis);
    if q.length() > 0.12 { q.normalize() } else { (spare - axis * spare.dot(axis)).normalize_or(axis.any_orthonormal_vector()) }
}

/// Касательные, в которых меряется наклон части: вбок и вверх.
pub fn tangents(axis: Vec3) -> (Vec3, Vec3) {
    let up = across(Vec3::Y, axis, Vec3::NEG_Z);
    (up.cross(axis), up)
}

impl Near {
    pub fn has(&self, solid: u16) -> bool {
        self.solids.iter().any(|s| s.0 == solid)
    }
}

impl Creature {
    pub fn new(g: &Genome, cell: f32) -> Creature {
        Creature::like(g, cell, None)
    }

    /// То же, но части, которые с прошлого раза не изменились, берутся готовыми.
    pub fn like(g: &Genome, cell: f32, old: Option<&Creature>) -> Creature {
        let mut c = Creature { torso: Flesh::new(g, cell), tags: g.pieces.iter().map(|p| p.tag.0).collect(), sizes: g.pieces.iter().map(|p| p.size).collect(), grown: vec![], solids: vec![], hide: g.hide, hard: Hard::default(), hard_bind: vec![], hard_owner: vec![], jaw: 0.0, root: 0.0, gap: 2.1 * cell, meet: vec![], trunk_key: key((format!("{:?} {}", g.nodes, g.tone), g.chest, g.hip, cell.to_bits())), keys: vec![] };
        for p in &g.pieces {
            let host = if p.on == 0 { c.trunk_key } else { c.keys[p.on as usize - 1] };
            c.keys.push(key((format!("{:?}", Piece { on: 0, tint: [0; 3], ..*p }), host)));
        }
        let (mut limbs, mut looses, mut owns) = (0, 0, 0);
        for (i, p) in g.pieces.iter().enumerate() {
            let same = old.and_then(|o| o.keys.iter().position(|k| *k == c.keys[i]).map(|k| o.grown[k].clone()));
            let one = same.unwrap_or_else(|| Arc::new(c.grow(p)));
            for f in one.flips.clone() {
                let bind = c.root_bind(p, &one, f);
                let (centre, reach, limb) = match &one.body {
                    Body::Jaws(s) => (s.centre, s.reach + 0.28 * s.l, None),
                    // у сплющенных частей мягкий стык достаёт дальше, чем кажется по числу
                    Body::Limb(r) => (r.centre, r.reach + soften(&r.parts, r.root_k), Some(limbs)),
                    Body::Lump(l) => (l.centre, l.reach + soften(&l.parts, l.k) + l.eye.map_or(0.0, |e| 1.3 * e.r), None),
                };
                limbs += usize::from(limb.is_some());
                let soft = matches!(p.design().family, Family::Ear { .. } | Family::Fin { .. } | Family::Fan { .. } | Family::Fluke | Family::Trunk { .. } | Family::Jaws { .. } | Family::Beak { .. });
                let loose = (soft && looses < LOOSES).then_some(looses);
                looses += usize::from(soft);
                let own = limb.map_or_else(|| Bind::one(OWN + owns), |n| Bind::limb(n, 0));
                owns += usize::from(limb.is_none());
                c.solids.push(Solid { piece: i, flip: f, centre: flip(centre, f), reach, bind, own, limb, loose });
            }
            match &one.body {
                Body::Jaws(s) => c.jaw = c.jaw.max(0.16 * s.l),
                Body::Limb(r) => c.root = c.root.max(r.root_k),
                Body::Lump(l) => c.root = c.root.max(l.k),
            }
            c.torso.soft = c.jaw + c.root;
            c.grown.push(one);
        }
        let n = c.solids.len() as u16;
        c.meet = (0..n).flat_map(|i| (0..n).map(move |j| (i, j))).map(|(i, j)| c.meeting(i, j)).collect();
        for s in &c.solids {
            let (hard, one) = match &c.grown[s.piece].body {
                Body::Jaws(k) => (&k.hard, s.own),
                Body::Limb(r) => (&r.hard, Bind::limb(s.limb.unwrap(), if r.limb.stand { 3 } else { 2 })),
                Body::Lump(l) => (&l.hard, s.loose.map_or(s.own, |k| s.own.mix(Bind::one(LOOSE + k), 0.6))),
            };
            let base = c.hard.pos.len();
            c.hard.add(hard, s.flip);
            let owner = Owner { part: s.piece as u8 + 1, flip: s.flip };
            c.hard_owner.resize(c.hard.pos.len(), owner);
            // нижние зубы, язык и низ клюва ходят вместе с челюстью
            let jaw = match (&c.grown[s.piece].body, s.loose) {
                (Body::Jaws(k), Some(n)) => Some((k.low, n)),
                (Body::Lump(l), Some(n)) => l.jaw.map(|j| (j.0, n)),
                _ => None,
            };
            if let Some((low, n)) = jaw {
                c.hard_bind.resize(base + low, s.own);
                c.hard_bind.resize(c.hard.pos.len(), Bind::one(LOOSE + n));
                continue;
            }
            // ряд вдоль спины гнётся вместе с ней, остальное держится целиком
            if matches!(g.pieces[s.piece].design().family, Family::Row { .. } | Family::Ruff { .. } | Family::Shell { .. }) && g.pieces[s.piece].on == 0 {
                let Body::Lump(l) = &c.grown[s.piece].body else { unreachable!() };
                for k in base..c.hard.pos.len() {
                    // перо едет за своим корнем: кончик над соседним позвонком оторвался бы
                    let u = c.torso.node_at(c.torso.beside(l.roots.get(k - base).map_or(c.hard.pos[k], |r| flip(*r, s.flip))));
                    c.hard_bind.push(Bind::spine(u));
                }
            } else {
                c.hard_bind.resize(c.hard.pos.len(), one);
            }
            if let Body::Limb(r) = &c.grown[s.piece].body && r.limb.wing() {
                let (web, bind) = c.web(s, r, g.hip as f32, g.pieces[s.piece].on == 0);
                c.hard.add(&web, s.flip);
                c.hard_bind.extend(bind);
                c.hard_owner.resize(c.hard.pos.len(), owner);
            }
        }
        c
    }

    /// Ось основы у места `u`: точка внутри и оси «вбок, вверх, вперёд».
    fn axis_of(&self, on: u8, u: f32) -> (Vec3, Mat3) {
        if on == 0 {
            let (c, back, _) = self.torso.frame(self.torso.mark(u));
            let fwd = -back;
            return (c, Mat3::from_cols(Vec3::X, fwd.cross(Vec3::X), fwd));
        }
        match &self.grown[on as usize - 1].body {
            Body::Jaws(s) => (s.axis(u), Mat3::from_cols(s.r, s.u, s.f)),
            Body::Limb(r) => {
                let (c, d) = r.axis(u);
                let z = across(Vec3::Z, d, Vec3::Y);
                (c, Mat3::from_cols((-d).cross(z), -d, z))
            }
            Body::Lump(l) => {
                let (c, d) = l.axis_at(u);
                let z = across(Vec3::Z, d, Vec3::Y);
                (c, Mat3::from_cols((-d).cross(z), -d, z))
            }
        }
    }

    /// Самая передняя точка кожи туловища.
    pub(crate) fn tip(&self) -> Vec3 {
        self.surface(0, 0.0, Vec3::Z, 0.0).0
    }

    /// Своя мерка толщины у каждой основы: растёт основа, растёт и мерка.
    pub(crate) fn girth(&self, on: u8, u: f32) -> f32 {
        match on.checked_sub(1).map(|h| &self.grown[h as usize].body) {
            Some(Body::Limb(r)) => [r.limb.thick, r.limb.thin, r.limb.foot * 0.5, r.limb.foot * 0.5][(u as usize).min(3)],
            Some(Body::Jaws(s)) => 0.15 * s.l,
            Some(Body::Lump(l)) => l.reach * 0.3,
            None => self.torso.section_at(u).1.x,
        }
    }

    fn base_dist(&self, on: u8, p: Vec3) -> f32 {
        if on == 0 {
            return self.torso.field(p);
        }
        match &self.grown[on as usize - 1].body {
            Body::Jaws(s) => s.dist(p),
            Body::Limb(r) => r.dist(p, &(0..r.parts.len() as u16).collect::<Vec<_>>()),
            Body::Lump(l) => l.over(1e3, p),
        }
    }

    /// Основа вместе с туловищем, в которое она вросла: у корня ноги настоящая кожа выше её самой.
    fn skin_dist(&self, on: u8, p: Vec3) -> f32 {
        let own = self.base_dist(on, p);
        let k = match on.checked_sub(1).map(|h| &self.grown[h as usize].body) {
            Some(Body::Jaws(s)) => 0.16 * s.l,
            Some(Body::Limb(r)) => r.root_k,
            _ => return own,
        };
        self.torso.reach(p, 0.0).map_or(own, |w| smin(self.torso.field_on(p, w.0, w.1).0, own, k))
    }

    /// Где поверхность основы пересекает луч от её оси.
    /// `out`: на каком расстоянии от оси её видели, в толщинах основы; ноль, если всё равно.
    pub(crate) fn surface(&self, on: u8, u: f32, dir: Vec3, out: f32) -> (Vec3, Vec3) {
        let (c, f) = self.axis_of(on, u);
        let d = (f * dir).normalize_or(Vec3::Y);
        let far = match on.checked_sub(1).map(|h| &self.grown[h as usize].body) {
            Some(Body::Limb(r)) => 2.6 * r.limb.thick,
            Some(Body::Jaws(s)) => 0.6 * s.l,
            _ => f32::MAX,
        };
        let mut t = 0.0;
        for _ in 0..70 {
            // луч ушёл сквозь туловище на другую сторону: хватит поверхности самой основы
            let v = if t < far { self.skin_dist(on, c + d * t) } else { self.base_dist(on, c + d * t) };
            if v > -0.0008 {
                break;
            }
            t += (-v * 0.75).max(0.0015);
        }
        let e = 0.004;
        let slope = |p: Vec3| {
            let g = |a: Vec3| self.skin_dist(on, p + a * e) - self.skin_dist(on, p - a * e);
            Vec3::new(g(Vec3::X), g(Vec3::Y), g(Vec3::Z)).normalize_or(d)
        };
        let mut p = c + d * t;
        if out > 0.0 {
            // за первой кожей есть ещё одна: спускаемся на неё с того расстояния, где её видели
            let mut q = c + d * self.girth(on, u) * out;
            for _ in 0..14 {
                let v = self.skin_dist(on, q);
                if v.abs() < 0.0008 {
                    break;
                }
                q -= slope(q) * v.clamp(-0.05, 0.05) * 0.9;
            }
            if self.skin_dist(on, q).abs() < 0.006 {
                p = q;
            }
        }
        (p, slope(p))
    }

    /// Обратное действие: куда на основе приходится точка кожи. `p` уже для правой стороны.
    pub fn place(&self, on: u8, p: Vec3) -> (f32, Vec3, f32) {
        let u = if on == 0 {
            self.torso.node_at(self.torso.nearest(p))
        } else {
            match &self.grown[on as usize - 1].body {
                Body::Jaws(s) => s.along(p),
                Body::Limb(r) => {
                    let (k, t) = r.bone_at(p);
                    k as f32 + t
                }
                Body::Lump(l) => l.along(p),
            }
        };
        let (c, f) = self.axis_of(on, u);
        let dir = (f.transpose() * (p - c)).normalize_or(Vec3::Y);
        let far = self.surface(on, u, dir, 0.0).0.distance(p);
        (u, dir, if far < 0.004 { 0.0 } else { (p.distance(c) / self.girth(on, u)).max(1e-3) })
    }

    /// Собственная ось части до наклона.
    fn rest_axis(piece: &Piece, n: Vec3) -> Vec3 {
        let a = piece.design().axis;
        (n * a.x + Vec3::Y * a.y + Vec3::Z * a.z).normalize_or(n)
    }

    fn seat(&self, piece: &Piece, dir: Vec3) -> Seat {
        let (p, n) = self.surface(piece.on, piece.u, dir, piece.out);
        // рот на переднем конце смотрит вперёд, а не туда, куда кончик шеи
        let mouth = matches!(piece.design().family, Family::Jaws { .. } | Family::Beak { .. });
        let n = if piece.on == 0 && mouth { (n + Vec3::Z * 1.6 * smooth(0.45, 0.75, dir.z)).normalize() } else { n };
        let a = Self::rest_axis(piece, n);
        let (r, u) = tangents(a);
        let axis = (a + r * piece.lean.x + u * piece.lean.y).normalize_or(a);
        let turn = Quat::from_axis_angle(axis, piece.spin);
        // рот на спине открывается вперёд, на животе тоже; у самого верха темя не вертится от каждого сантиметра
        let sky = if mouth { Vec3::Y * (1.0 - axis.y.abs().powi(4)) - Vec3::Z * axis.y.signum() * axis.y.abs().powi(4) } else { Vec3::Y };
        let up = turn * across(sky, axis, if axis.y > 0.0 { Vec3::NEG_Z } else { Vec3::Z });
        let fwd = turn * across(Vec3::Z, axis, Vec3::Y);
        Seat { p, n, axis, up, side: up.cross(axis), fwd, spin: piece.spin }
    }

    /// Наклон, при котором часть смотрит вдоль `axis`.
    pub fn lean_for(&self, piece: &Piece, n: Vec3, axis: Vec3) -> glam::Vec2 {
        let a = Self::rest_axis(piece, n);
        let (r, u) = tangents(a);
        let k = axis.dot(a).max(0.18);
        glam::Vec2::new(axis.dot(r) / k, axis.dot(u) / k)
    }

    fn grow(&self, piece: &Piece) -> Grown {
        let host = (piece.on > 0).then(|| &*self.grown[piece.on as usize - 1]);
        let central = host.is_none_or(|h| h.flips == [false] && h.seat.p.x.abs() < 1e-4);
        let mut dir = piece.dir;
        let flips = match host {
            Some(h) if !central => h.flips.clone(),
            _ if piece.twin && dir.x.abs() > 1e-3 => vec![false, true],
            _ => vec![dir.x < -1e-3],
        };
        if central {
            dir.x = dir.x.abs();
            if dir.x <= 1e-3 {
                dir.x = 0.0;
            }
        }
        let seat = self.seat(piece, dir);
        let at = host.map_or(piece.u, |h| h.at);
        let t = piece.tune;
        let body = match piece.design().family {
            Family::Jaws { wide, muzzle, snout, jaw, gape, teeth, sink } => {
                let head = Head {
                    size: piece.size,
                    snout: (snout - (t[0] - 0.5) * 0.24).clamp(0.26, 0.60),
                    wide: (wide * vary(t[1], 1.35)).clamp(0.55, 1.9),
                    muzzle: (muzzle * vary(t[1], 1.25)).clamp(0.06, 0.27),
                    jaw,
                    gape: (gape + (t[2] - 0.5) * 0.6).clamp(0.0, 0.6),
                    teeth: if t[3] < 0.04 { 0.0 } else { (teeth.max(if t[3] > 0.55 { 0.4 } else { 0.0 }) * vary(t[3], 1.8)).min(2.4) },
                    bare: t[3] >= 0.04 && teeth * vary(t[3], 1.8) < 1.5 && gape + (t[2] - 0.5) * 0.6 < 0.40,
                };
                Body::Jaws(Skull::new(head, seat.p - seat.axis * sink * piece.size, seat.axis, seat.up))
            }
            Family::Limb(_) => {
                let l = piece.limb.unwrap_or_else(|| unreachable!("у ноги всегда есть суставы"));
                let (c, _) = self.axis_of(piece.on, piece.u);
                let hip = if piece.on == 0 {
                    let q = c + (seat.p - c) * 0.62;
                    // бедро прячется в теле, но не выше хребта
                    q - Vec3::Y * 0.10 * (seat.p - c).length()
                } else {
                    seat.p - seat.n * l.thick * 0.4
                };
                let wide = self.torso.section_at(at).1.x;
                let clear = if dir.x > 1e-3 && piece.on == 0 { (wide * 0.52).max(l.foot * 0.36) } else if piece.on == 0 { 0.0 } else { hip.x.max(0.0) };
                let mut rig = Rig::new(l, hip, clear);
                rig.emerge(self.gap, |p| self.base_dist(piece.on, p));
                if piece.on == 0 && dir.x > 1e-3 && l.stand {
                    rig = self.around(l, hip, clear, rig);
                }
                Body::Limb(Box::new(rig))
            }
            _ => {
                let surf = |u: f32, a: f32| -> Option<(Vec3, Vec3, Vec3)> {
                    let (p, n) = self.surface(piece.on, u, crate::plume::around(dir, a), 0.0);
                    let back = -self.axis_of(piece.on, u).1.z_axis;
                    let lean = Quat::from_axis_angle(back, piece.lean.x * 0.5) * n;
                    p.is_finite().then_some((p, lean, (back - lean * back.dot(lean)).normalize_or(back)))
                };
                let span = if piece.on == 0 {
                    (0.15, self.torso.last_node() - 0.15)
                } else if let Some(Grown { body: Body::Limb(_), .. }) = host {
                    (0.4, 2.6)
                } else {
                    (0.06, 0.88)
                };
                Body::Lump(Box::new(Lump::new(piece, seat, &surf, span)))
            }
        };
        Grown { body, seat, at, flips }
    }

    /// У прямоходящего нога идёт вниз мимо своего же живота, хвоста и соседней ноги. Сквозь них ей нельзя: щель
    /// между чужими местами отрезала бы её от бедра. Поэтому нога расставляется ровно настолько, чтобы обойти их сбоку.
    fn around(&self, l: Limb, hip: Vec3, clear: f32, first: Rig) -> Rig {
        let others: Vec<&Rig> = self.grown.iter().filter_map(|o| match &o.body { Body::Limb(r) if r.limb.stand && o.flips.len() == 2 => Some(&**r), _ => None }).collect();
        let tight = |r: &Rig| -> f32 {
            let root = 2.4 * l.thick + r.shown();
            let all = r.samples(0.03).into_iter().filter(|s| s.1 > root);
            all.map(|(p, _)| {
                let wide = r.wide_at(p);
                let trunk = 0.75 * wide + self.gap - self.torso.field(p);
                let legs = others.iter().map(|o| 0.8 * wide + self.gap - o.near(p)).fold(0.0, f32::max);
                trunk.max(legs).max(0.0)
            }).sum()
        };
        let was = tight(&first);
        if was <= 0.0 {
            return first;
        }
        let (mut best, mut least) = (first, was);
        let step = f32::max(0.35 * l.thick, 0.02);
        for k in 1..=14 {
            let more = step * k as f32;
            // колено тоже отходит вбок: иначе в тело упёрлось бы оно
            let limb = Limb { bend: l.bend + (std::f32::consts::FRAC_PI_2 - l.bend) * (0.05 * k as f32).min(0.5) * f32::from(l.bend.cos().abs() > 0.05), ..l };
            for hinge in [l, limb] {
                let mut r = Rig::new(hinge, hip, first_x(&l, hip, clear) + more);
                r.emerge(self.gap, |p| self.torso.field(p));
                let t = tight(&r);
                if t < least * 0.98 {
                    (best, least) = (r, t);
                }
                if least <= 0.0 {
                    return best;
                }
            }
        }
        best
    }

    /// За что держится основание части.
    fn root_bind(&self, piece: &Piece, one: &Grown, flipped: bool) -> Bind {
        if piece.on == 0 {
            return if piece.u < 0.75 { Bind::head() } else { Bind::spine(piece.u) };
        }
        let host = piece.on as usize - 1;
        let s = self.solids.iter().find(|s| s.piece == host && (s.flip == flipped || self.grown[host].flips.len() == 1)).expect("основа построена раньше");
        match (&self.grown[host].body, s.limb) {
            (Body::Limb(r), Some(n)) => Bind::limb(n, r.bone(r.bone_at(one.seat.p).0)),
            _ => self.hold(s, one.seat.p),
        }
    }

    /// За какие из костей самой части держалась бы эта точка, будь часть одна.
    pub fn lone(&self, o: Owner, p: Vec3) -> Option<Bind> {
        let s = self.solids.iter().find(|s| s.piece + 1 == o.part as usize && s.flip == o.flip)?;
        Some(self.hold(s, flip(p, s.flip)))
    }

    /// Какой долей точка держится за кости части `s`.
    pub fn share(&self, s: &Solid, b: &Bind) -> f32 {
        let first = s.own.bone[0] as usize;
        let mine = |b: usize| (first..first + if s.limb.is_some() { PER_LIMB } else { 1 }).contains(&b) || s.loose.is_some_and(|l| b == LOOSE + l);
        (0..4).filter(|i| b.share[*i] > 0.0 && mine(b.bone[*i] as usize)).map(|i| b.share[i]).sum()
    }

    /// Какой кости отвечает каждая, если смотреть на зверя в зеркало.
    pub fn mirror(&self) -> Vec<u8> {
        let mut to: Vec<u8> = (0..BONES as u8).collect();
        for a in &self.solids {
            let Some(b) = self.solids.iter().find(|b| b.piece == a.piece && b.flip != a.flip) else { continue };
            for i in 0..if a.limb.is_some() { PER_LIMB } else { 1 } {
                to[a.own.bone[0] as usize + i] = b.own.bone[0] + i as u8;
            }
            if let (Some(x), Some(y)) = (a.loose, b.loose) {
                to[LOOSE + x] = (LOOSE + y) as u8;
            }
        }
        to
    }

    /// Одинаково ли тело вокруг части `k` и вокруг её пары: не сидит ли рядом что-то одностороннее.
    pub fn even(&self, k: usize) -> bool {
        let s = &self.solids[k];
        !self.solids.iter().any(|o| self.grown[o.piece].flips.len() == 1 && o.centre.x.abs() > 1e-3 && [false, true].iter().any(|f| flip(s.centre, *f).distance(o.centre) < s.reach + o.reach))
    }

    /// То же для точки `q` уже на правой стороне.
    fn hold(&self, s: &Solid, q: Vec3) -> Bind {
        match (&self.grown[s.piece].body, s.limb) {
            (Body::Limb(r), Some(n)) => r.hold(n, q),
            (Body::Jaws(k), _) => s.loose.map_or(s.own, |n| s.own.mix(Bind::one(LOOSE + n), k.lower(q))),
            // мясо у основания клюва стоит на месте: ходит только сам клюв
            (Body::Lump(l), _) if l.jaw.is_none() => s.loose.map_or(s.own, |k| s.own.mix(Bind::one(LOOSE + k), smooth(0.02, 0.65, l.share(q)))),
            _ => s.own,
        }
    }

    /// Насколько точка далека от самой части `k` и докуда та меняет кожу вокруг, м.
    /// `wide`: считая всю кожу, которая хоть немного держится за её кости.
    pub fn own(&self, k: usize, p: Vec3, wide: bool) -> (f32, f32) {
        let s = &self.solids[k];
        let q = flip(p, s.flip);
        match &self.grown[s.piece].body {
            Body::Jaws(j) => (j.dist(q), 0.10 * j.l),
            Body::Limb(r) => (r.dist(q, &(0..r.parts.len() as u16).collect::<Vec<_>>()), if wide { 1.1 } else { 0.6 } * r.root_k),
            Body::Lump(l) => {
                let soft = l.k + 0.006;
                let lids = l.eye.map_or(1e3, |e| (q - e.c).length() - 1.9 * e.r + soft);
                (if l.parts.is_empty() { lids } else { lids.min(l.over(1e3, q)) }, soft)
            }
        }
    }

    pub fn bounds(&self) -> (Vec3, Vec3) {
        let (mut lo, mut hi) = self.torso.bounds();
        for s in &self.solids {
            lo = lo.min(s.centre - s.reach);
            hi = hi.max(s.centre + s.reach);
        }
        (lo, hi)
    }

    /// Отпечаток всего, от чего зависит поверхность внутри шара: не поменялся, и сетку можно не считать.
    pub fn print(&self, zone: Option<(Vec3, f32)>, cell: f32, holes: &[(Vec3, f32)]) -> u64 {
        let bits = |v: Vec3| v.to_array().map(f32::to_bits);
        let who: Vec<_> = self.solids.iter().filter(|s| zone.is_none_or(|z| s.centre.distance(z.0) < s.reach + z.1 + 4.0 * cell + self.gap)).map(|s| (self.keys[s.piece], s.flip)).collect();
        let near = |h: &&(Vec3, f32)| zone.is_none_or(|z| h.0.distance(z.0) < h.1 + z.1);
        key((self.trunk_key, zone.map(|z| (bits(z.0), z.1.to_bits())), cell.to_bits(), who, holes.iter().filter(near).map(|h| (bits(h.0), h.1.to_bits())).collect::<Vec<_>>()))
    }

    /// Кто может повлиять на поверхность внутри шара.
    pub fn near(&self, c: Vec3, r: f32, cell: f32) -> Near {
        let margin = r + (2.0 * cell).max(self.gap + 0.3 * cell);
        let mut solids: Vec<(u16, Vec<u16>)> = vec![];
        // ноги и всё мелкое: им важны только соседи не дальше мягкого стыка
        for (i, s) in self.solids.iter().enumerate() {
            if (s.centre - c).length() >= s.reach + margin {
                continue;
            }
            let ids = match &self.grown[s.piece].body {
                Body::Jaws(_) => continue,
                Body::Lump(_) => vec![],
                Body::Limb(rig) => {
                    let q = flip(c, s.flip);
                    let far: Vec<f32> = rig.parts.iter().map(|p| p.dist(q)).collect();
                    let whole = far.iter().zip(&rig.parts).fold(1e9, |d, (v, p)| smin(d, *v, p.k));
                    if whole > 1.7 * margin + 1.1 * rig.root_k {
                        continue;
                    }
                    let k = rig.parts.iter().map(|p| p.k).fold(rig.root_k, f32::max);
                    // цепочка мягких стыков заходит глубже, чем каждая часть сама по себе
                    let sunk = far.iter().copied().fold(f32::MAX, f32::min) - whole;
                    (0..far.len()).filter(|j| far[*j] < margin * rig.parts[*j].slope() + k * 1.25 + 1.5 * sunk).map(|j| j as u16).collect()
                }
            };
            solids.push((i as u16, ids));
        }
        // череп срастается с шеей, а нога с ними обоими: стыки складываются
        let root = if solids.is_empty() { 0.0 } else { self.root };
        let mut jaw = 0.0f32;
        for (i, s) in self.solids.iter().enumerate() {
            if let Body::Jaws(k) = &self.grown[s.piece].body
                && (s.centre - c).length() < s.reach + margin + root + self.jaw
                && k.dist(flip(c, s.flip)) < 1.6 * margin + 1.1 * (0.16 * k.l + root)
            {
                solids.push((i as u16, vec![]));
                jaw = self.jaw;
            }
        }
        // дальше самого мягкого стыка туловище ни на что не влияет
        let rings = self.torso.reach(c, r).filter(|_| solids.is_empty() || self.torso.touches(c, margin, jaw + root));
        Near { rings, solids }
    }

    fn torso_at(&self, p: Vec3, near: &Near) -> (f32, f32) {
        near.rings.and_then(|w| self.torso.reach_within(p, w)).map_or((1.0, 0.0), |r| self.torso.field_on(p, r.0, r.1))
    }

    fn body(&self, i: u16) -> (&Solid, &Body) {
        let s = &self.solids[i as usize];
        (s, &self.grown[s.piece].body)
    }

    pub fn field(&self, p: Vec3, near: &Near) -> f32 {
        let mut d = self.torso_at(p, near).0;
        for (i, _) in &near.solids {
            if let (s, Body::Jaws(k)) = self.body(*i) {
                d = smin(d, k.dist(flip(p, s.flip)), 0.16 * k.l);
            }
        }
        let trunk = d;
        self.limbs(p, trunk, near, &mut |_, r, own, free, _| d = d.min(smin(trunk, own, (r.root_k * (1.0 - free)).max(0.002))));
        for (i, _) in &near.solids {
            if let (s, Body::Lump(l)) = self.body(*i) {
                d = l.over(d, flip(p, s.flip));
            }
        }
        for (i, _) in &near.solids {
            if let (s, Body::Lump(l)) = self.body(*i) {
                d = l.slit(d, flip(p, s.flip));
            }
        }
        d
    }

    /// Поле, которому можно верить издалека. У свёрнутого колечком хвоста расстояние вблизи кожи прыгает вверх,
    /// и по нему пропускался блок, через который кожа всё-таки проходит.
    pub(crate) fn wary(&self, p: Vec3, near: &Near) -> f32 {
        let d = self.field(p, near);
        if d <= 0.0 { d } else { d.min(self.torso.at_least(p)) }
    }

    /// Ноги и руки рядом с точкой. Они срастаются с телом у корня, а дальше, где только касаются его или друг друга,
    /// между ними остаётся щель: иначе на ходу кожа тянулась бы от одной к другой.
    /// В `take` идёт конечность, расстояние до неё с учётом щелей и насколько это место уже не корень.
    fn limbs(&self, p: Vec3, trunk: f32, near: &Near, take: &mut dyn FnMut(u16, &Rig, f32, f32, f32)) {
        let mut all: [(f32, u16); 16] = [(f32::MAX, 0); 16];
        let mut n = 0;
        for (i, ids) in &near.solids {
            if let (s, Body::Limb(r)) = self.body(*i)
                && n < all.len()
            {
                let q = flip(p, s.flip);
                all[n] = (r.fold(q, r.dist(q, ids), self.gap), *i);
                n += 1;
            }
        }
        for (d, i) in &all[..n] {
            let (s, Body::Limb(r)) = self.body(*i) else { unreachable!() };
            // дальше мягкого стыка нога на кожу уже не влияет
            if *d > trunk + 1.05 * r.root_k && *d > 0.0 {
                continue;
            }
            // и далеко от тела считать корень незачем
            if n == 1 && trunk > self.gap && trunk > d + r.root_k {
                take(*i, r, *d, 1.0, 1.0);
                continue;
            }
            let free = r.free(flip(p, s.flip));
            // сначала щель, и только потом кожа по её сторонам становится чужой
            let cut = smooth(0.0, 0.55, free);
            let mut own = d.max(self.gap * cut - (1.0 - cut) - trunk);
            for (e, j) in all[..n].iter().filter(|o| o.1 != *i) {
                // рука на ноге срастается с ней у своего корня
                let kin = self.kin(*i, *j);
                let much = if kin { let (t, Body::Limb(q)) = self.body(*j) else { unreachable!() }; free.min(q.free(flip(p, t.flip))) } else {
                    match self.meet[*i as usize * self.solids.len() + *j as usize] {
                        Meet::Apart => 1.0,
                        // одна нога вырастает там, где проходит другая: у корня они одно целое, иначе одна перерезала бы другую
                        Meet::Root => { let (t, Body::Limb(q)) = self.body(*j) else { unreachable!() }; free.min(q.free(flip(p, t.flip))) }
                        Meet::Whole => 0.0,
                    }
                };
                // ноги скрестились насквозь: одна остаётся целой, другая расступается вокруг неё. Иначе щель перерезала бы обе.
                // Чем глубже скрещение, тем дальше граница отходит от середины. Отходит она плавно и у обеих на одно и то же,
                // поэтому щель нигде не закрывается
                let deep = d.max(*e);
                let mut cut = (d - e + self.gap) * 0.5;
                let (t, Body::Limb(o)) = self.body(*j) else { unreachable!() };
                let thin = r.limb.thin.max(o.limb.thin);
                if deep < -0.35 * thin && !kin {
                    // толстые бёдра и широкие стопы рядом стоящих ног перекрываются и так: это ещё не крест
                    let wide = thin.max(r.wide_at(flip(p, s.flip))).max(o.wide_at(flip(p, t.flip)));
                    let shift = (-deep - 0.35 * wide).max(0.0) * 0.5;
                    cut += if i < j { shift.min(0.5 * self.gap) - shift } else { shift };
                }
                own = own.max(cut - (1.0 - much));
            }
            // в паху и под мышкой, где сходятся две ноги и тело, кожа держится за тело
            let next = all[..n].iter().filter(|o| o.1 != *i && !self.kin(*i, o.1)).map(|o| o.0 - d).fold(f32::MAX, f32::min);
            let core = smooth(0.0, 1.2 * r.root_k, next).max(smooth(0.1 * r.root_k, 0.9 * r.root_k, trunk));
            take(*i, r, own, free, core);
        }
    }

    /// Как сходятся две конечности одной стороны. Считается один раз на тело.
    fn meeting(&self, i: u16, j: u16) -> Meet {
        let ((a, Body::Limb(x)), (b, Body::Limb(y))) = (self.body(i), self.body(j)) else { return Meet::Apart };
        if a.piece == b.piece || a.flip != b.flip || x.centre.distance(y.centre) > x.reach + y.reach {
            return Meet::Apart;
        }
        // щель прошла бы через всю толщину: тонкая скрывается в толстой целиком
        let lost = |x: &Rig, y: &Rig| x.samples(0.03).into_iter().any(|(p, _)| y.near(p) < -0.45 * x.wide_at(p));
        if lost(x, y) || lost(y, x) {
            Meet::Whole
        } else if x.near(y.hip) < 0.5 * y.limb.thick || y.near(x.hip) < 0.5 * x.limb.thick {
            Meet::Root
        } else {
            Meet::Apart
        }
    }

    /// Держится ли одна из двух частей за другую.
    fn kin(&self, i: u16, j: u16) -> bool {
        let (a, b) = (&self.solids[i as usize], &self.solids[j as usize]);
        // корень одной лежит на костях другой
        let holds = |x: &Solid, y: &Solid| { let k = x.bind.bone[0] as i32 - y.own.bone[0] as i32; (0..4).contains(&k) };
        holds(a, b) || holds(b, a)
    }

    #[doc(hidden)]
    pub fn why(&self, p: Vec3, near: &Near) -> String {
        let t = self.torso_at(p, near).0;
        format!("тело {t:.4} кольца {:?} {:?}", near.rings, near.solids.iter().map(|(i, ids)| { let (s, b) = self.body(*i); let q = flip(p, s.flip); (s.piece, match b { Body::Jaws(k) => k.dist(q), Body::Limb(r) => r.dist(q, ids), Body::Lump(l) => l.over(1.0, q) }, ids.len()) }).collect::<Vec<_>>())
    }

    pub fn describe(&self, p: Vec3, n: Vec3, near: &Near) -> Spotlight {
        let end = self.torso.end();
        let (torso, s) = self.torso_at(p, near);
        let mut o = Spotlight { s, length: s / end, fur: 1.0, bind: Bind::spine(self.torso.node_at(s)), ..Default::default() };
        let (c, dir, size) = self.torso.frame(s);
        // живот: и по месту на сечении, и по тому, куда смотрит кожа
        let v = (p - c).dot(dir.cross(Vec3::X).normalize_or(Vec3::Y)) / size.y;
        let v = if dir.cross(Vec3::X).y < 0.0 { -v } else { v };
        o.belly = smooth(0.25, -0.75, 0.6 * v + 0.4 * n.y);
        o.flow = dir + Vec3::NEG_Y * 0.40 * (1.0 - n.y.abs());
        let neck = smooth(self.torso.chest_at() * 1.15, self.torso.chest_at() * 0.5, s);
        let tail = smooth(self.torso.hip_at(), end, s);
        // грива на загривке, пышный хвост, короткая шерсть на боках
        o.fur = 0.85 + (self.hide.mane * 9.0).min(1.3) * neck * smooth(0.1, 0.8, v) + 0.45 * neck * o.belly + 0.9 * (tail * std::f32::consts::PI).sin().max(0.0);
        let mut body = torso;
        for (i, _) in &near.solids {
            let (sol, Body::Jaws(k)) = self.body(*i) else { continue };
            let (q, m) = (flip(p, sol.flip), flip(n, sol.flip));
            let d = k.dist(q);
            let w = smooth(0.05 * k.l, -0.05 * k.l, d - torso);
            body = smin(body, d, 0.16 * k.l);
            if w > 0.0 {
                let f = k.face(q, m);
                o.s *= 1.0 - w;
                o.length *= 1.0 - w;
                // низ морды и щёки светлые
                let chin = smooth(0.075, -0.045, f.u) * smooth(0.75, -0.2, n.y);
                o.belly += (chin - o.belly) * w;
                o.flow = o.flow.lerp(flip(k.flow(q), sol.flip), w);
                let len = 0.25 + 0.42 * smooth(0.70, 0.10, f.f) + 0.95 * smooth(0.34, 0.10, f.f) * smooth(0.12, -0.10, f.u);
                o.fur += ((len * (1.0 - f.bare)).max(0.0) - o.fur) * w;
                // влажная кожаная мочка носа бывает только у пушистых
                o.bare = if self.hide.cover == Cover::Fur { f.bare } else { f.flesh } * w;
                o.wet = f.wet * w;
                o.flesh = f.flesh * w;
                o.part += (1.0 - o.part) * w;
                o.distal += (f.f.clamp(0.0, 1.0) - o.distal) * w;
                o.bind = o.bind.mix(self.hold(sol, q), w);
                if w > 0.5 {
                    o.owner = Owner { part: sol.piece as u8 + 1, flip: sol.flip };
                }
            }
        }
        // точка принадлежит одной ноге, самой близкой: соседняя рядом, но не при чём
        let mut leg: Option<(u16, f32, f32, f32)> = None;
        let (mut legs, mut count) = ([(0u16, 0.0f32, 0.0f32, 0.0f32); 16], 0);
        self.limbs(p, body, near, &mut |i, _, own, free, core| {
            if leg.is_none_or(|l| own < l.1) {
                leg = Some((i, own, free, core));
            }
            legs[count] = (i, own, free, core);
            count += 1;
        });
        if let Some((i, d, free, core)) = leg {
            let (sol, Body::Limb(r)) = self.body(i) else { unreachable!() };
            let (q, m) = (flip(p, sol.flip), flip(n, sol.flip));
            // у корня кожа переходит плавно, а по разные стороны щели она или тут, или там
            let grip = |k: f32, d: f32, free: f32| {
                let soft = smooth(0.55 * k, -0.35 * k, d);
                soft + (smooth(0.3 * self.gap, -0.3 * self.gap, d) - soft) * smooth(0.55, 1.0, free)
            };
            let w = grip(r.root_k, d - body, free) * core;
            if w > 0.0 {
                let (t, bone) = r.along(q);
                let bone = flip(bone, sol.flip);
                let inner = smooth(0.35, 1.0, -m.x) * (1.0 - smooth(0.12, 0.38, t));
                // у туловища нога красится как туловище, иначе на бедре видна заплата
                o.belly *= 1.0 - 0.9 * w * smooth(-0.35, 0.35, m.x);
                let own = w * smooth(0.02, 0.20, t);
                o.belly += (inner * 0.70 - o.belly) * own;
                o.distal += (t - o.distal) * w;
                o.flow = o.flow.lerp(bone, w * smooth(0.05, 0.35, t));
                let long = if r.limb.stand { 0.70 } else { 0.55 };
                let feather = 0.55 * smooth(0.2, 0.45, t) * smooth(0.8, 0.6, t) * smooth(0.2, 0.9, -n.z);
                o.fur += (long * (1.0 - 0.72 * smooth(0.35, 0.9, t)) + feather - o.fur) * w * smooth(0.0, 0.25, t).max(0.3);
                if !r.limb.stand {
                    let palm = smooth(0.84, 0.93, t) * smooth(0.1, 0.7, -m.x * 0.5 - m.y * 0.7);
                    o.bare = o.bare.max(palm * w);
                    o.fur *= 1.0 - 0.8 * smooth(0.88, 0.95, t) * w;
                } else {
                    o.bare = o.bare.max(w * smooth(0.86, 0.93, t) * smooth(-0.3, -0.8, n.y));
                }
                if matches!(r.limb.end, End::Bird | End::Point | End::Claw) {
                    o.bare = o.bare.max(w * smooth(0.55, 0.75, t));
                }
                o.s += (self.torso.mark(self.grown[sol.piece].at) - o.s) * w;
                o.part += (-1.0 - o.part) * w;
                if w > 0.5 {
                    o.owner = Owner { part: sol.piece as u8 + 1, flip: sol.flip };
                }
            }
            // кости переходят шире, чем краска: иначе на взмахе ноги кожа у корня собирается в складку.
            // Рука, которая растёт из другой руки, держится за неё, как та за тело
            let mut under = body;
            let bare = o.bind;
            legs[..count].sort_unstable_by_key(|l| self.solids[l.0 as usize].piece);
            for (j, d, free, core) in legs[..count].iter().filter(|l| l.0 == i || self.kin(l.0, i)) {
                let (sol, Body::Limb(r)) = self.body(*j) else { unreachable!() };
                let pull = grip(1.5 * r.root_k, d - under, *free) * core;
                if pull > 0.0 {
                    o.bind = o.bind.mix(self.hold(sol, flip(p, sol.flip)), pull);
                }
                under = under.min(*d);
            }
            // у корней толстые соседние ноги срослись кожей. Там, где они сходятся, она держится за обе поровну,
            // иначе на бегу между ними вытянулся бы клин
            for (j, far, loose, core) in legs[..count].iter().filter(|l| l.0 != i && !self.kin(l.0, i)) {
                let (sol, Body::Limb(other)) = self.body(*j) else { unreachable!() };
                let wide = 0.45 * r.limb.thick.min(other.limb.thick);
                let half = 0.5 * smooth(wide, 0.0, far - d) * (1.0 - smooth(0.55, 1.0, free.max(*loose)));
                if half > 0.0 {
                    let pull = grip(1.5 * other.root_k, far - body, *loose) * core;
                    o.bind = o.bind.mix(bare.mix(self.hold(sol, flip(p, sol.flip)), pull), half);
                }
            }
        }
        // чья точка и чем держится, решает та из накладных частей, что ближе. Пара у самой середины делит её поровну:
        // если бы вторая перебивала первую, между близко посаженными глазами одна сторона осталась бы без своей кожи
        let mut most = 0.35;
        let mut twin: Option<(usize, f32, Bind, Bind)> = None;
        for (i, _) in &near.solids {
            let (sol, Body::Lump(l)) = self.body(*i) else { continue };
            let q = flip(p, sol.flip);
            let w = l.mine(body, q);
            o.fur *= 1.0 - l.covered(q);
            if let Some(e) = &l.eye {
                // длинный мех вокруг глаза подстрижен, иначе глаза не видно
                o.fur *= 0.20 + 0.80 * smooth(1.5, 3.4, (q - e.c).length() / e.r);
            }
            if w > 0.0 {
                let m: Mark = l.mark(q);
                let limb = o.part.min(0.0);
                o.bare = o.bare.max(m.bare * w);
                o.wet = o.wet.max(m.wet * w);
                o.thin = o.thin.max(m.thin * w);
                if l.eye.is_none() {
                    o.flow = o.flow.lerp(flip(l.axis, sol.flip), w);
                    let len = if l.thin { 0.55 * (1.0 - 0.93 * m.cup) } else { 0.45 };
                    o.fur += (len - o.fur) * w;
                    // ухо и хобот красятся как голова, на ноге как нога
                    if limb > -0.5 && self.grown[sol.piece].at < 1.5 {
                        o.part += (1.0 - o.part) * w;
                        o.distal += (0.1 - o.distal) * w;
                        o.belly *= 1.0 - w;
                    }
                }
                let own = self.hold(sol, q);
                let under = match twin {
                    Some((k, v, under, other)) if k == sol.piece => {
                        o.bind = under.mix(other.mix(own, w * w / (v * v + w * w)), v.max(w));
                        under
                    }
                    _ => {
                        let under = o.bind;
                        o.bind = under.mix(own, w);
                        under
                    }
                };
                twin = Some((sol.piece, w, under, own));
                if w > most {
                    most = w;
                    o.owner = Owner { part: sol.piece as u8 + 1, flip: sol.flip };
                }
            }
        }
        o.fur = (o.fur * (1.0 - o.bare)).max(0.0);
        o.flow = (o.flow - n * o.flow.dot(n)).normalize_or(n.any_orthonormal_vector());
        o
    }

    /// Место части `k`, которому нужна мелкая сетка: центр, радиус, шаг в метрах.
    pub fn close_up(&self, k: usize) -> Option<(Vec3, f32, f32)> {
        let s = &self.solids[k];
        let (c, r, cell) = match &self.grown[s.piece].body {
            Body::Jaws(k) => (k.centre, k.reach * 1.04, k.l * 0.0131),
            Body::Limb(r) if matches!(r.limb.end, End::Hoof | End::Point) => (r.ball, r.limb.foot * 1.2, r.limb.foot * 0.09),
            Body::Limb(r) => (r.end.0, r.end.1, r.limb.foot * if r.limb.stand { 0.040 } else { 0.046 }),
            Body::Lump(l) => {
                if l.fine == 0.0 || l.reach == 0.0 {
                    return None;
                }
                match &l.eye {
                    Some(e) if l.parts.len() < 2 => (e.c, e.r * 1.95, e.r * 0.115),
                    Some(e) => (l.centre, l.reach + e.r * 0.5, e.r * 0.125),
                    None if l.thin => (l.centre, l.reach * 1.05 + l.k, l.fine),
                    None => (l.centre, l.reach * 1.05 + l.k * 0.6, l.reach * 0.045),
                }
            }
        };
        Some((flip(c, s.flip), r, cell.clamp(0.0022, 0.02)))
    }

    /// Выходит ли часть за своё мелкое место: у стебля с глазом мелкая только верхушка, у лапы только стопа.
    pub fn beyond(&self, k: usize) -> bool {
        match &self.grown[self.solids[k].piece].body {
            Body::Limb(_) => true,
            Body::Jaws(_) => false,
            Body::Lump(l) => l.eye.is_some() && l.parts.len() == 1,
        }
    }

    pub fn close_ups(&self) -> Vec<(Vec3, f32, f32)> {
        let mut v: Vec<(Vec3, f32, f32)> = (0..self.solids.len()).filter_map(|k| self.close_up(k)).collect();
        v.sort_by(|a, b| a.2.total_cmp(&b.2));
        v
    }

    pub fn eyes(&self) -> Vec<EyeBall> {
        self.solids
            .iter()
            .filter_map(|s| {
                let Body::Lump(l) = &self.grown[s.piece].body else { return None };
                let e = l.eye.as_ref()?;
                Some(EyeBall {
                    c: flip(e.c, s.flip), r: e.r, look: flip(e.look, s.flip), up: flip(e.up, s.flip), pupil: e.pupil, tint: e.tint, bind: s.own,
                    owner: Owner { part: s.piece as u8 + 1, flip: s.flip },
                })
            })
            .collect()
    }
}

impl Hard {
    pub fn add(&mut self, o: &Hard, mirrored: bool) {
        let base = self.pos.len() as u32;
        self.pos.extend(o.pos.iter().map(|p| flip(*p, mirrored)));
        self.normal.extend(o.normal.iter().map(|p| flip(*p, mirrored)));
        self.uv.extend(&o.uv);
        self.kind.extend(&o.kind);
        self.seed.extend(&o.seed);
        for t in o.index.chunks(3) {
            self.index.extend(if mirrored { [t[0], t[2], t[1]] } else { [t[0], t[1], t[2]] }.map(|i| i + base));
        }
    }
}
