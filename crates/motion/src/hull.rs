//! Твёрдое тело зверя: цепочка капсул от морды до крестца. Хвост, ноги и уши гнутся и ни во что не упираются.
use crate::Walker;
use creature::glam::{Quat, Vec3};
use creature::rig::Rest;

/// Больше точек в цепочке не бывает: капсул на одну меньше, и каждая стоит проверки столкновения.
pub const MOST: usize = 6;

/// Цепочка в покое: место и радиус. Низ приподнят: о то, через что можно перешагнуть, тело не спотыкается.
pub fn chain(r: &Rest, hip: f32) -> Vec<(Vec3, f32)> {
    if r.nodes.is_empty() || r.girth.len() != r.nodes.len() {
        return vec![];
    }
    let rump = (r.hip.round() as usize).min(r.nodes.len() - 1);
    // мышцы и шерсть толще хребтового мяса
    let lift = |p: Vec3, wide: f32, high: f32| -> (Vec3, f32) {
        let top = p.y + high * 1.1;
        let low = (0.45 * hip).min(0.5 * top);
        let rad = (wide * 1.2 + 0.02).clamp(0.09, 0.80).min(((top - low) * 0.5).max(0.05));
        (p.with_y(p.y.max(low + rad)), rad)
    };
    let mut all: Vec<(Vec3, f32)> = r.nodes.iter().zip(&r.girth).take(rump + 1).map(|(p, g)| lift(*p, g.x, g.y)).collect();
    // морда длиннее хребта
    let tip = lift(r.nodes[0], r.girth[0].x * 0.9, r.girth[0].y);
    if r.nose - tip.1 > r.nodes[0].z + 0.05 {
        all.insert(0, (tip.0.with_z(r.nose - tip.1), tip.1));
    }
    // выбрасываем точки, без которых цепочка почти та же
    while all.len() > 2 {
        let (i, off) = (1..all.len() - 1).map(|i| {
            let (a, b, p) = (all[i - 1], all[i + 1], all[i]);
            let t = ((p.0 - a.0).dot(b.0 - a.0) / (b.0 - a.0).length_squared().max(1e-6)).clamp(0.0, 1.0);
            (i, p.0.distance(a.0.lerp(b.0, t)) + (p.1 - a.1 - (b.1 - a.1) * t).abs())
        }).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        if off > 0.05 && all.len() <= MOST {
            break;
        }
        all.remove(i);
    }
    all
}

/// Ноги от коленей и выше: столбик на каждый ряд ног, чтобы высокий зверь не проходил сквозь камень и соседа под своим брюхом.
fn columns(r: &Rest, hip: f32) -> Vec<(Vec3, Vec3, f32)> {
    let mut rows: Vec<(f32, f32, f32, f32)> = vec![]; // место вдоль тела, верх, полуширина, сколько ног
    for l in r.limbs.iter().filter(|l| l.stand && l.host.is_none()) {
        let (z, wide) = ((l.hip.z + l.ball.z) * 0.5, (l.knee.x.abs().max(l.ball.x.abs()) + l.thick).min(0.5));
        if let Some(o) = rows.iter_mut().find(|o| (o.0 - z).abs() < 0.22) {
            *o = ((o.0 * o.3 + z) / (o.3 + 1.0), o.1.max(l.hip.y), o.2.max(wide), o.3 + 1.0);
        } else {
            rows.push((z, l.hip.y, wide, 1.0));
        }
    }
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    // средние ряды прикрыты крайними
    let ends = [rows.last().copied(), rows.first().copied().filter(|_| rows.len() > 1)];
    ends.into_iter().flatten().filter_map(|(z, top, wide, _)| {
        let low = 0.45 * hip + wide;
        (top > low).then_some((Vec3::new(0.0, low, z), Vec3::new(0.0, top, z), wide))
    }).collect()
}

/// Руки от плеча почти до кисти. Прижатая к середине пара это одна капсула, растопыренная рука своя.
fn arms(r: &Rest) -> Vec<(Vec3, Vec3, f32)> {
    let mut out: Vec<(Vec3, Vec3, f32)> = vec![];
    for l in r.limbs.iter().filter(|l| !l.stand && l.host.is_none()) {
        let hand = l.hip.lerp(l.ankle, 0.9);
        let wide = hand.x.abs().max(l.hip.x.abs());
        let all = if wide < 0.30 {
            (l.hip.with_x(0.0), hand.with_x(0.0), (hand.x.abs() + 0.04).max(0.08))
        } else {
            (l.hip, hand, (l.thick * 0.7).clamp(0.06, 0.25))
        };
        if out.len() < 4 && !out.iter().any(|o| o.1.distance(all.1) < 0.12) {
            out.push(all);
        }
    }
    out
}

impl Walker {
    /// Капсулы в осях зверя с нынешним наклоном тела: начало, конец, радиус. Поворот головы не в счёт: взглядом дерево не толкают.
    pub fn hull(&self) -> Vec<(Vec3, Vec3, f32)> {
        let r = &self.rest;
        if r.nodes.is_empty() {
            return vec![];
        }
        let mid = r.nodes[((r.chest + r.hip) * 0.5) as usize];
        let q = Quat::from_rotation_x(-self.pitch + self.now.tip);
        let down = self.now.drop + self.sink;
        let pose = |p: Vec3, b: f32| {
            let p = mid + q * (p - mid) - Vec3::Y * down;
            p.with_y(p.y.max(b + 0.04))
        };
        let c = chain(r, self.hip_height());
        let mut out: Vec<(Vec3, Vec3, f32)> = c.windows(2).map(|w| (pose(w[0].0, w[0].1), pose(w[1].0, w[1].1), (w[0].1 + w[1].1) * 0.5)).collect();
        if c.len() == 1 {
            out.push((pose(c[0].0, c[0].1), pose(c[0].0, c[0].1), c[0].1));
        }
        if self.now.fall < 0.5 {
            out.extend(columns(r, self.hip_height()));
        }
        out.extend(arms(r).into_iter().map(|(a, b, w)| (pose(a, w), pose(b, w), w)));
        out
    }
}
