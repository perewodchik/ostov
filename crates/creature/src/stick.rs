//! Лепка частей: прилепить, снять, повернуть, растянуть, согнуть сустав.
use crate::creature::{Body, Creature, Owner, flip};
use crate::design::{Family, Group, design};
use crate::genome::{Genome, PAIRS, PIECES};
use crate::plan::{Cover, EXTRA, End, Limb, Mid, Pattern, Piece, Tag};
use glam::{Vec2, Vec3};

/// Ближе этого к середине часть садится ровно на неё и пары не получает.
const SNAP: f32 = 0.28;
/// И не дальше трёх сантиметров: на толстом боку часть иначе прыгала бы от мыши к середине.
const NEAR: f32 = 0.03;

/// Сколько суставов бывает между телом и щиколоткой.
pub const JOINTS: std::ops::RangeInclusive<usize> = 1..=1 + EXTRA;

/// Сустав, за который можно взяться.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Joint {
    Knee,
    /// Лишний сустав, считая от колена.
    Mid(u8),
    Ankle,
    Foot,
}

/// Новая бирка. Идут по кругу: на одном звере столько частей не бывает.
pub fn fresh_tag() -> Tag {
    use std::sync::atomic::{AtomicU16, Ordering};
    static NEXT: AtomicU16 = AtomicU16::new(0);
    Tag(NEXT.fetch_add(1, Ordering::Relaxed) % 2000 + 1)
}

impl Genome {
    /// Вешает бирки тем, у кого их нет, и меняет повторы.
    pub fn name(&mut self) {
        for i in 0..self.pieces.len() {
            let t = self.pieces[i].tag.0;
            if t == 0 || self.pieces[..i].iter().any(|p| p.tag.0 == t) {
                let used = |t: Tag| self.pieces.iter().any(|p| p.tag.0 == t.0);
                let mut new = fresh_tag();
                while used(new) {
                    new = fresh_tag();
                }
                self.pieces[i].tag = new;
            }
        }
    }

    /// Описание пришло без бирок: узнаём части по прежнему телу.
    pub fn name_like(&mut self, old: &Genome) {
        let mut left: Vec<&Piece> = old.pieces.iter().collect();
        for (i, p) in self.pieces.iter_mut().enumerate() {
            let far = |q: &Piece| (q.u - p.u).abs() + q.dir.distance(p.dir) * 2.0 + if q.on == p.on { 0.0 } else { 3.0 } + if old.pieces.get(i).is_some_and(|o| o.tag.0 == q.tag.0) { 0.0 } else { 1.0 };
            let best = (0..left.len()).filter(|k| left[*k].look == p.look).min_by(|a, b| far(left[*a]).total_cmp(&far(left[*b])));
            p.tag = best.map_or(Tag(0), |k| left.remove(k).tag);
        }
        self.name();
    }

    pub fn piece(&self, tag: u16) -> Option<usize> {
        self.pieces.iter().position(|p| p.tag.0 == tag)
    }

    /// Сколько суставов у части между телом и щиколоткой. Ноль: это не нога и не рука.
    pub fn joints(&self, i: usize) -> usize {
        self.pieces.get(i).and_then(|p| p.limb).map_or(0, |l| 1 + l.extra as usize)
    }

    pub fn limb_pairs(&self) -> usize {
        self.pieces.iter().filter(|p| p.limb.is_some()).count()
    }

    pub fn room_for(&self, look: u8) -> bool {
        let limb = design(look).is_some_and(|d| matches!(d.family, Family::Limb(_)));
        self.pieces.len() < PIECES && !(limb && self.limb_pairs() >= PAIRS)
    }

    /// Высота спины у места `u`: от неё считаются размеры новой ноги.
    pub fn shoulder(&self, u: f32) -> f32 {
        let i = (u as usize).min(self.nodes.len() - 2);
        let y = |n: &crate::Node| n.at.y + n.sag;
        (y(&self.nodes[i]) + (y(&self.nodes[i + 1]) - y(&self.nodes[i])) * (u - i as f32)).clamp(0.3, 2.2)
    }

    pub fn thickness(&self, u: f32) -> f32 {
        let i = (u.max(0.0) as usize).min(self.nodes.len() - 2);
        let (a, b) = (self.nodes[i].radius(), self.nodes[i + 1].radius());
        a + (b - a) * (u - i as f32).clamp(0.0, 1.0)
    }

    /// Каким по величине часть просится в это место.
    pub fn natural_size(&self, look: u8, on: u8, u: f32) -> f32 {
        let Some(d) = design(look) else { return 0.1 };
        let r = match on {
            0 => self.thickness(u),
            k => {
                let h = &self.pieces[k as usize - 1];
                match h.limb {
                    Some(l) => l.thin.lerp(l.thick, (1.0 - u * (2.0 / (2.0 + l.extra as f32)) * 0.5).clamp(0.0, 1.0)) * 1.3,
                    None => h.size * 0.20,
                }
            }
        };
        // на тонком хвосте часть крупнее, чем просит толщина, на бочке мельче
        let r = r.max(0.045) * (0.10 / r.max(0.045)).powf(0.35);
        (r * d.size).clamp(d.min, d.max)
    }

    /// Кладёт часть на тело. Нога под первым делом поднимает лежачего зверя.
    pub fn with_piece(&self, p: Piece, anchor: usize) -> Genome {
        self.with_piece_up(p, anchor, 3.2)
    }

    /// `up`: на сколько полувысот тела поднимают его первые ноги.
    pub(crate) fn with_piece_up(&self, mut p: Piece, anchor: usize, up: f32) -> Genome {
        let mut g = self.clone();
        if !g.room_for(p.look) {
            return g;
        }
        if let Some(l) = &mut p.limb {
            let first = l.stand && !g.stands();
            if first {
                let up = (g.nodes.iter().map(|n| n.half_h).fold(0.0, f32::max) * up).clamp(0.35, 1.1);
                g.nodes.iter_mut().for_each(|n| n.at.y += up);
            }
            let u = if p.on == 0 { p.u } else { g.root_of(p.on) };
            g.size_limb(l, u);
        }
        g.pieces.push(p);
        g.fix(anchor);
        g
    }

    /// Конечность с лотка подгоняется под рост и толщину тела.
    fn size_limb(&self, l: &mut Limb, u: f32) {
        let (h, r) = (self.shoulder(u), self.thickness(u));
        l.reach *= if l.stand { h } else { (h * 0.45 + r * 2.0).clamp(0.35, 1.6) };
        let k = (0.35 * h + 3.2 * r).clamp(0.35, 1.8);
        l.thick *= k;
        l.thin *= k;
        l.foot *= k;
    }

    fn root_of(&self, on: u8) -> f32 {
        let mut p = &self.pieces[on as usize - 1];
        while p.on > 0 {
            p = &self.pieces[p.on as usize - 1];
        }
        p.u
    }

    /// Снимает часть вместе со всем, что на ней сидит.
    pub fn without(&self, i: usize) -> Genome {
        let mut g = self.clone();
        if i >= g.pieces.len() {
            return g;
        }
        let gone = g.family_of(i);
        let mut to = vec![0u8; g.pieces.len()];
        let mut n = 0;
        for (k, gone) in gone.iter().enumerate() {
            if !gone {
                n += 1;
                to[k] = n;
            }
        }
        let mut k = 0;
        g.pieces.retain(|_| {
            k += 1;
            !gone[k - 1]
        });
        for p in &mut g.pieces {
            if p.on > 0 {
                p.on = to[p.on as usize - 1];
            }
        }
        g.fix(self.nodes.len() / 2);
        g
    }

    /// Сама часть и всё, что держится на ней.
    pub fn family_of(&self, i: usize) -> Vec<bool> {
        let mut own = vec![false; self.pieces.len()];
        for (k, p) in self.pieces.iter().enumerate() {
            own[k] = k == i || p.on > 0 && own[p.on as usize - 1];
        }
        own
    }

    /// Переставляет часть `i` на новое место. Основа может оказаться позже в списке,
    /// поэтому порядок наводится заново: сначала основы, потом то, что на них.
    pub fn moved(&self, i: usize, to: Spot, twin: bool) -> (Genome, usize) {
        let mut g = self.clone();
        let on = to.on;
        if i >= g.pieces.len() || on as usize > g.pieces.len() || on > 0 && (g.family_of(i)[on as usize - 1] || !g.pieces[on as usize - 1].hosts()) {
            return (g, i);
        }
        let p = &mut g.pieces[i];
        (p.on, p.u, p.dir, p.out, p.twin) = (on, to.u, to.dir, to.out, twin);
        let at = g.sort_pieces(i);
        g.fix(self.nodes.len() / 2);
        (g, at)
    }

    fn sort_pieces(&mut self, watch: usize) -> usize {
        let n = self.pieces.len();
        let mut order: Vec<usize> = vec![];
        while order.len() < n {
            let before = order.len();
            for k in 0..n {
                let on = self.pieces[k].on as usize;
                if !order.contains(&k) && (on == 0 || order.contains(&(on - 1))) {
                    order.push(k);
                }
            }
            if order.len() == before {
                break;
            }
        }
        let old = std::mem::take(&mut self.pieces);
        for &k in &order {
            let mut p = old[k];
            if p.on > 0 {
                p.on = order.iter().position(|o| *o == p.on as usize - 1).unwrap() as u8 + 1;
            }
            self.pieces.push(p);
        }
        order.iter().position(|k| *k == watch).unwrap_or(watch)
    }

    /// Поднимает или опускает всё тело: ноги длиннее или короче.
    pub fn lifted(&self, by: f32) -> Genome {
        let mut g = self.clone();
        g.nodes.iter_mut().for_each(|n| n.at.y += by);
        g.fix(self.nodes.len() / 2);
        g
    }

    pub fn tweak(&self, i: usize, f: impl FnOnce(&mut Piece)) -> Genome {
        let mut g = self.clone();
        if let Some(p) = g.pieces.get_mut(i) {
            f(p);
        }
        g.fix(self.nodes.len() / 2);
        g
    }

    /// Меняет величину. У ноги растут мышцы и стопа, у руки ещё и длина.
    pub fn scaled(&self, i: usize, by: f32) -> Genome {
        self.tweak(i, |p| match &mut p.limb {
            Some(l) => {
                for v in [&mut l.thick, &mut l.thin, &mut l.foot] {
                    *v *= by;
                }
                if !l.stand {
                    l.reach *= by;
                }
            }
            None => p.size *= by,
        })
    }

    /// Стопа или кисть с лотка на конец готовой конечности.
    pub fn with_end(&self, i: usize, look: u8) -> Genome {
        let Some(Family::End(e)) = design(look).map(|d| d.family) else { return self.clone() };
        let k = self.pieces.get(i).map_or(1.0, |p| self.shoulder(if p.on == 0 { p.u } else { self.root_of(p.on) }));
        self.tweak(i, |p| {
            let Some(l) = &mut p.limb else { return };
            l.end = e;
            l.toes = match e { End::Bird => 3, End::Web => 5, _ => 4 };
            l.foot = k * match e { End::Hoof => 0.10, End::Pad => 0.15, End::Hand => 0.14, End::Claw => 0.18, End::Point => 0.07, End::Web => 0.24, _ => 0.19 };
            l.claw = match e { End::Bird => 0.35, End::Hand => 0.16, End::Pad => 0.10, End::Web => 0.05, _ => 0.25 };
            if l.stand {
                // копыто и подошва требуют своей постановки пятки
                match e {
                    End::Hoof => (l.heel, l.meta) = (l.heel.max(0.85), l.meta.max(0.24)),
                    End::Pad => (l.heel, l.meta) = (l.heel.max(0.7), l.meta.min(0.16)),
                    _ => l.heel = l.heel.min(0.6),
                }
            }
        })
    }

    pub fn with_palette(&self, i: usize) -> Genome {
        let mut g = self.clone();
        let k = &mut g.hide;
        [k.back, k.belly, k.accent, k.mark] = crate::zoo::PALETTES[i % crate::zoo::PALETTES.len()];
        g
    }

    pub fn with_cover(&self, c: Cover) -> Genome {
        let mut g = self.clone();
        if c != g.hide.cover {
            g.hide.cover = c;
            g.hide.grain = match c { Cover::Skin => 0.012, Cover::Scales => 0.020, Cover::Fur => 0.048 };
        }
        g
    }

    pub fn with_pattern(&self, p: Pattern) -> Genome {
        let mut g = self.clone();
        g.hide.pattern = p;
        g
    }

    /// Та же ли это форма: одинаковую не надо строить заново, хватит перекрасить.
    pub fn same_shape(&self, o: &Genome) -> bool {
        let bare = |g: &Genome| {
            let mut g = g.clone();
            let h = &mut g.hide;
            [h.back, h.belly, h.accent, h.mark] = [[0; 3]; 4];
            (h.pattern, h.scale, h.contrast, h.gloss) = (Pattern::Plain, 0.0, 0.0, 0.0);
            if h.cover != Cover::Fur {
                h.grain = 0.0;
            }
            g
        };
        bare(self) == bare(o)
    }
}

trait Lerp {
    fn lerp(self, o: f32, t: f32) -> f32;
}

impl Lerp for f32 {
    fn lerp(self, o: f32, t: f32) -> f32 {
        self + (o - self) * t
    }
}

/// Куда просится часть: основа, место, направление и садится ли она ровно посередине.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub on: u8,
    pub u: f32,
    pub dir: Vec3,
    pub out: f32,
    pub centred: bool,
}

impl Creature {
    /// Место под мышью: точка кожи в покое и чья она.
    pub fn spot(&self, g: &Genome, p: Vec3, owner: Owner, both: bool) -> Spot {
        // если попали в глаз или рог, часть садится на то, на чём сидят они
        let mut on = owner.part;
        while on > 0 && !g.pieces[on as usize - 1].hosts() {
            on = g.pieces[on as usize - 1].on;
        }
        let host = (on > 0).then(|| &self.grown[on as usize - 1]);
        let central = host.is_none_or(|h| h.flips == [false] && h.seat.p.x.abs() < 1e-4);
        let q = if central { p } else { flip(p, owner.flip) };
        let (u, mut dir, out) = self.place(on, q);
        let centred = central && both && dir.x.abs() < SNAP && q.x.abs() < NEAR;
        if centred {
            dir.x = 0.0;
        }
        Spot { on, u, out, dir: dir.normalize_or(Vec3::Y), centred }
    }

    /// То же для части `piece`: два рта, которые налезли бы друг на друга, становятся одним посередине.
    pub fn spot_for(&self, g: &Genome, piece: &Piece, p: Vec3, owner: Owner, both: bool) -> Spot {
        let s = self.spot(g, p, owner, both);
        let d = piece.design();
        if !both || s.centred || d.group != Group::Mouths || s.dir.x == 0.0 {
            return s;
        }
        let central = s.on == 0 || { let h = &self.grown[s.on as usize - 1]; h.flips == [false] && h.seat.p.x.abs() < 1e-4 };
        let size = if piece.size > d.min { piece.size } else { g.natural_size(piece.look, s.on, s.u) };
        let half = match d.family {
            Family::Jaws { wide, .. } => 0.15 * wide * size,
            _ => 0.18 * size,
        };
        if !central || p.x.abs() > half.min(0.6 * self.girth(s.on, s.u)) {
            return s;
        }
        Spot { dir: Vec3 { x: 0.0, ..s.dir }.normalize_or(Vec3::Y), centred: true, ..s }
    }

    /// Поднесли ли к самому кончику тела спереди: ближе его толщины.
    pub fn at_tip(&self, g: &Genome, s: &Spot, p: Vec3) -> bool {
        s.on == 0 && s.u < 1.0 && self.tip().distance(p) < 1.1 * g.thickness(0.0)
    }

    /// Сустав тянут в точку `to` (в покое, для той стороны, за которую взялись).
    pub fn bend(&self, g: &Genome, i: usize, joint: Joint, to: Vec3) -> Genome {
        let Some(Body::Limb(r)) = self.grown.get(i).map(|k| &k.body) else { return g.clone() };
        let (hip, ankle) = (r.hip, r.ankle);
        g.tweak(i, |p| {
            let Some(l) = &mut p.limb else { return };
            match joint {
                Joint::Knee => {
                    let (a, b) = (hip.distance(to), to.distance(ankle));
                    let whole = hip.distance(ankle);
                    l.upper = (a / (a + b)).clamp(if l.extra > 0 { 0.15 } else { 0.25 }, 0.75);
                    l.straight = (whole / (a + b)).clamp(0.40, if l.extra > 0 { 0.998 } else { 0.99 });
                    let line = (ankle - hip).normalize_or(Vec3::NEG_Y);
                    let off = to - hip;
                    let off = off - line * off.dot(line);
                    if off.length() > 0.012 {
                        l.bend = off.x.atan2(off.z);
                    }
                }
                Joint::Mid(k) => {
                    if let Some(m) = l.mids[..l.extra as usize].get_mut(k as usize) {
                        m.at = r.mid_for(to);
                    }
                }
                Joint::Ankle if l.stand => {
                    // щиколотка: выше = длиннее плюсна, вперёд или назад = подъём пятки
                    let d = to - r.ball;
                    l.meta = (d.length() / hip.y.max(0.1)).clamp(0.05, 0.5);
                    let lean = (-d.z).atan2(d.y.max(0.01));
                    let hind = l.bend.cos() > 0.3;
                    l.heel = (if hind { (1.42 - lean) / 1.30 } else { (1.35 - lean) / 1.50 }).clamp(0.0, 1.0);
                }
                Joint::Foot if l.stand => {
                    l.reach.x = to.x - hip.x * 0.92;
                    l.reach.z = to.z - hip.z;
                }
                _ => l.reach = to - hip,
            }
        })
    }

    /// Меняет число суставов между телом и щиколоткой у части `i`. Новый встаёт посреди самого длинного звена и чуть
    /// выгнут наружу; уходит тот, без которого нога меньше всего меняется. Остальные стоят, где стояли.
    pub fn jointed(&self, g: &Genome, i: usize, count: usize) -> Genome {
        let count = count.clamp(*JOINTS.start(), *JOINTS.end());
        let Some(Body::Limb(r)) = self.grown.get(i).map(|k| &k.body) else { return g.clone() };
        let mut line = vec![r.hip, r.knee];
        line.extend(r.middle());
        line.push(r.ankle);
        let mut fat = vec![1.0, 1.0];
        fat.extend(r.limb.mids[..r.limb.extra as usize].iter().map(|m| m.fat));
        fat.push(1.0);
        let had = line.len() - 2;
        if had == count {
            return g.clone();
        }
        while line.len() - 2 < count {
            let k = (0..line.len() - 1).max_by(|a, b| line[*a].distance(line[a + 1]).total_cmp(&line[*b].distance(line[b + 1]))).unwrap();
            let (a, b) = (line[k], line[k + 1]);
            let (n, d) = ((r.ankle - r.hip).normalize_or(Vec3::NEG_Y), (b - a).normalize_or(Vec3::NEG_Y));
            let out = (r.crook * d.dot(n) - n * d.dot(r.crook)).normalize_or(r.crook);
            // чуть-чуть: иначе прежний сустав окажется почти на прямой между новыми, и убран был бы он, а не новый
            line.insert(k + 1, a.midpoint(b) + out * 0.04 * a.distance(b));
            fat.insert(k + 1, 1.0);
        }
        while line.len() - 2 > count {
            let off = |k: usize| {
                let (a, d) = (line[k - 1], line[k + 1] - line[k - 1]);
                let p = line[k] - a;
                (p - d * (p.dot(d) / d.length_squared().max(1e-8)).clamp(0.0, 1.0)).length()
            };
            let k = (1..line.len() - 1).min_by(|a, b| off(*a).total_cmp(&off(*b))).unwrap();
            line.remove(k);
            fat.remove(k);
        }
        // сперва колено, потом остальные: они записаны от него
        let extra = count - 1;
        let g = g.tweak(i, |p| if let Some(l) = &mut p.limb { l.extra = extra as u8 });
        let mut g = g;
        let mut c = Creature::like(&g, 0.03, Some(self));
        for _ in 0..3 {
            // сторона сгиба двигает и щиколотку, поэтому второй раз считаем уже от новой
            let Some(Body::Limb(now)) = c.grown.get(i).map(|k| &k.body) else { return g };
            if line[1].distance(now.knee) < 2e-3 {
                break;
            }
            let ankle = now.ankle;
            g = g.tweak(i, |p| if let Some(l) = &mut p.limb { l.knee_to(r.hip, ankle, line[1]) });
            c = Creature::like(&g, 0.03, Some(self));
        }
        let Some(Body::Limb(now)) = c.grown.get(i).map(|k| &k.body) else { return g };
        let g = g.tweak(i, |p| {
            let Some(l) = &mut p.limb else { return };
            for k in 0..extra {
                l.mids[k] = Mid { at: now.mid_for(line[k + 2]), fat: fat[k + 2] };
            }
        });
        // всё, что сидит на этой ноге, остаётся на месте
        let c = Creature::like(&g, 0.03, Some(&c));
        let Some(Body::Limb(now)) = c.grown.get(i).map(|k| &k.body) else { return g };
        let mut g = g;
        for p in g.pieces.iter_mut().filter(|p| p.on as usize == i + 1) {
            let ankle = had as f32 + 1.0;
            p.u = if p.u >= ankle { p.u - had as f32 + count as f32 } else {
                let at = now.bones_from(r.axis(p.u).0);
                let k = (0..=count).min_by(|a, b| at[*a].0.total_cmp(&at[*b].0)).unwrap();
                (k as f32 + at[k].1).min(count as f32 + 0.999)
            };
        }
        g.fix(g.nodes.len() / 2);
        g
    }

    /// Наклон и размах части, если её кончик тянут в точку `to`.
    pub fn aim(&self, g: &Genome, i: usize, to: Vec3) -> Vec2 {
        let s = &self.grown[i].seat;
        self.lean_for(&g.pieces[i], s.n, (to - s.p).normalize_or(s.axis))
    }
}

/// Чем часть отличается от прежней.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Change {
    /// Ничем заметным.
    Same,
    /// Стоит на другом месте, повёрнута или подросла.
    Moved,
    /// Другой формы, или её раньше не было.
    Reshaped,
}

impl Genome {
    /// Сидит ли часть `i` там же, где в теле `old`: та же основа и то же место на ней.
    pub fn stays(&self, i: usize, old: &Genome) -> bool {
        let p = &self.pieces[i];
        let Some(q) = old.piece(p.tag.0).map(|k| &old.pieces[k]) else { return false };
        self.changed(i, old) == Change::Same || {
            let host = |g: &Genome, p: &Piece| if p.on == 0 { 0 } else { g.pieces[p.on as usize - 1].tag.0 };
            let slack = if self.nodes.len() == old.nodes.len() { 0.01 } else { 1.1 * self.nodes.len().abs_diff(old.nodes.len()) as f32 };
            (p.u - q.u).abs() <= slack && p.dir.distance(q.dir) <= 0.01 && (p.out - q.out).abs() <= 0.05 && p.twin == q.twin && host(self, p) == host(old, q)
        }
    }

    /// Что стало с частью `i` по сравнению с телом `old`.
    pub fn changed(&self, i: usize, old: &Genome) -> Change {
        let p = &self.pieces[i];
        let Some(q) = old.piece(p.tag.0).map(|k| &old.pieces[k]) else { return Change::Reshaped };
        let form = |p: &Piece| {
            // мышцы у сустава костями не покажешь: ногу и руку строим заново при любой правке
            (p.look, p.tune, p.limb)
        };
        if form(p) != form(q) {
            return Change::Reshaped;
        }
        let host = |g: &Genome, p: &Piece| if p.on == 0 { 0 } else { g.pieces[p.on as usize - 1].tag.0 };
        // хребет стал длиннее или короче: номер места сдвинулся сам
        let slack = if self.nodes.len() == old.nodes.len() { 0.01 } else { 1.1 * self.nodes.len().abs_diff(old.nodes.len()) as f32 };
        let far = (p.u - q.u).abs() > slack || p.dir.distance(q.dir) > 0.01 || (p.out - q.out).abs() > 0.05 || p.twin != q.twin;
        let turned = (p.size / q.size - 1.0).abs() > 0.02 || p.lean.distance(q.lean) > 0.02 || (p.spin - q.spin).abs() > 0.02;
        if far || turned || host(self, p) != host(old, q) { Change::Moved } else { Change::Same }
    }
}
