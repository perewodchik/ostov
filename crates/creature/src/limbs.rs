//! Ноги и руки: суставы, мышцы, пальцы, когти и копыта. Всё строится для правой стороны.
use crate::form::{smooth, Hard, Part, knee, smin};
use crate::plan::{End, Limb};
use glam::{Mat3, Quat, Vec3};

pub struct Rig {
    pub limb: Limb,
    pub hip: Vec3,
    pub knee: Vec3,
    pub ankle: Vec3,
    pub ball: Vec3,
    pub toe: Vec3,
    pub parts: Vec<Part>,
    pub hard: Hard,
    /// Мягкость стыка с туловищем.
    pub root_k: f32,
    /// Лежит ли где-то одна кость вплотную к другой, не соседней по суставу.
    folded: bool,
    bend: Crook,
    /// Сколько ноги спрятано в теле и на какой длине она от него отделяется, м.
    out: f32,
    ramp: f32,
    /// Центр и радиус кисти или стопы.
    pub end: (Vec3, f32),
    pub centre: Vec3,
    pub reach: f32,
}

fn axes(along: Vec3, side: Vec3) -> Mat3 {
    let y = along.normalize_or(Vec3::Y);
    let x = (side - y * side.dot(y)).normalize_or(y.any_orthonormal_vector());
    Mat3::from_cols(x, y, x.cross(y))
}

/// Куда ставится стопа и какой высоты бывает её подушечка.
fn sole(l: &Limb) -> f32 {
    let r = l.foot;
    (match l.end {
        End::Hoof => r * 0.9,
        End::Pad => r * 0.42,
        End::Point => r * 0.35,
        End::Bird => r * 0.16,
        _ => r * 0.22,
    })
    .max(0.010)
}

impl Rig {
    /// `clear`: дальше этого от середины стопа не должна уходить под тело.
    pub fn new(limb: Limb, hip: Vec3, clear: f32) -> Rig {
        let x = Vec3::X;
        let fwd = Vec3::Z;
        let h = hip.y;
        let r = limb.foot;
        let front = limb.bend.cos();
        let hind = front > 0.3;
        let out = limb.bend.sin();
        let bend = fwd * front + x * out;
        let (ankle, ball);
        if limb.stand {
            let br = sole(&limb);
            let foot_x = (hip.x * 0.92 + limb.reach.x).max(clear);
            ball = Vec3::new(foot_x, br, hip.z + limb.reach.z);
            let lean = if hind { 1.42 - 1.55 * limb.heel + 0.33 * limb.heel * limb.heel } else { 1.35 - 2.2 * limb.heel + 0.9 * limb.heel * limb.heel };
            // у паучьей ноги голень приходит к земле сбоку
            let away = x * out * 0.9;
            let up = Vec3::Y * lean.cos() - fwd * lean.sin() * (1.0 - 0.8 * out.abs()) + away * (limb.reach.x / h.max(0.1)).clamp(0.0, 0.8);
            ankle = ball + up.normalize() * (limb.meta * h).max(r * 0.5).max(br * 1.3);
        } else {
            let mut to = limb.reach;
            // низкому зверю руки не должны уходить в землю
            to.y = to.y.max(r * 1.3 - hip.y);
            ankle = hip + to;
            let d = to.normalize_or(fwd);
            ball = ankle + (d * 0.45 + fwd * 0.55 - Vec3::Y * 0.10 - x * 0.12).normalize() * r;
        }
        let total = hip.distance(ankle) / limb.straight.clamp(0.35, 0.995);
        let (l1, l2) = (total * limb.upper, total * (1.0 - limb.upper));
        let kn = knee(hip, ankle, l1, l2, bend + Vec3::Y * if limb.stand { out.abs() * 0.8 } else { -0.3 });
        let (t, s) = (limb.thick, limb.thin);
        let mut parts = vec![];
        let mut hard = Hard::default();
        let up = (hip - kn).normalize_or(Vec3::Y);
        let shin = (ankle - kn).normalize_or(Vec3::NEG_Y);
        let back = |along: Vec3, d: Vec3| (d - along * d.dot(along)).normalize_or(Vec3::Z);
        let kr = s * 1.35 + t * 0.14;
        let side = x;
        if limb.end == End::Point && limb.stand {
            // членистая нога: два тонких веретена
            parts.push(Part::cone(hip, kn, t, kr * 0.9, 0.0));
            parts.push(Part::ball(kn, Mat3::IDENTITY, Vec3::splat(kr * 1.15), kr * 0.8));
            parts.push(Part::cone(kn, ankle, kr * 1.05, s * 0.85, kr * 0.4));
        } else if hind {
            // бедро, мышцы сзади, икра, ахилл, голень
            let rear = back(up, -fwd);
            parts.push(Part::cone(hip + up * t * 0.1, kn, t, kr, 0.0).flat(side, 0.72));
            parts.push(Part::cone(hip + rear * t * 0.55 - Vec3::Y * t * 0.10, kn + shin * l2 * 0.18 + rear * kr * 0.7, t * 0.66, s * 0.9, t * 0.55).flat(side, 0.70));
            parts.push(Part::cone(hip - rear * t * 0.40 + up * t * 0.15, kn - rear * kr * 0.35, t * 0.62, kr * 0.85, t * 0.45).flat(side, 0.70));
            let calf = back(shin, -fwd);
            parts.push(Part::cone(kn, ankle, kr * 0.92, s * 0.86, kr * 0.6));
            parts.push(Part::ball(kn + shin * l2 * 0.30 + calf * kr * 0.60, axes(shin, x), Vec3::new(kr * 0.72, l2 * 0.30, kr * 0.86), kr * 0.7));
            let heel = ankle + calf * s * 0.95 + Vec3::Y * s * 0.25;
            parts.push(Part::cone(kn + shin * l2 * 0.48 + calf * kr * 0.75, heel, s * 0.50, s * 0.46, s * 0.55));
            parts.push(Part::ball(heel, Mat3::IDENTITY, Vec3::splat(s * 0.62), s * 0.5));
            parts.push(Part::ball(kn - back(up, -fwd) * kr * 0.45, Mat3::IDENTITY, Vec3::splat(kr * 0.62), kr * 0.5));
        } else {
            // лопатка и дельта, трицепс к локтю, предплечье, запястье
            let rear = back(up, -fwd);
            let lift = if limb.stand { Vec3::Y } else { up };
            parts.push(Part::cone(hip + lift * t * 0.35, kn, t * 0.86, kr, 0.0).flat(side, 0.74));
            parts.push(Part::cone(hip + rear * t * 0.75 + lift * t * 0.25, kn + rear * kr * 0.65, t * 0.62, s * 0.75, t * 0.5).flat(side, 0.68));
            parts.push(Part::cone(hip - rear * t * 0.45, kn - rear * kr * 0.35 + up * l1 * 0.15, t * 0.58, kr * 0.62, t * 0.45).flat(side, 0.8));
            parts.push(Part::ball(kn + rear * kr * 0.62, Mat3::IDENTITY, Vec3::splat(s * 0.70), s * 0.5));
            parts.push(Part::cone(kn, ankle, kr * 0.95, s * 0.88, kr * 0.5));
            let front = back(shin, fwd);
            parts.push(Part::ball(kn + shin * l2 * 0.24 + front * kr * 0.35 + x * kr * 0.18, axes(shin, x), Vec3::new(kr * 0.82, l2 * 0.27, kr * 0.88), kr * 0.6));
            parts.push(Part::ball(kn + shin * l2 * 0.30 - front * kr * 0.30, axes(shin, x), Vec3::new(kr * 0.66, l2 * 0.26, kr * 0.62), kr * 0.6));
        }
        parts.push(Part::ball(ankle, axes(shin, x), Vec3::new(s * 1.02, s * 1.15, s * 1.08), s * 0.5));

        // оси стопы: вбок, к тылу, вперёд. На земле они ровные, у руки идут за предплечьем
        let dir = (ball - ankle).normalize_or(fwd);
        let frame = if limb.stand {
            Quat::from_rotation_y(0.10 + 0.5 * out.max(0.0) * f32::from(limb.reach.x > 0.2)) * Vec3::Z
        } else {
            dir
        };
        let foot = if limb.stand {
            Mat3::from_cols(Vec3::Y.cross(frame), Vec3::Y, frame)
        } else {
            // ладонь смотрит внутрь и вниз
            let palm = Vec3::new(-1.0, -0.75, 0.0);
            let palm = (palm - dir * palm.dot(dir)).normalize_or(Vec3::NEG_Y);
            Mat3::from_cols((-palm).cross(dir), -palm, dir)
        };
        let mut end = (ball, r * 1.5);
        let e = Tip { parts: &mut parts, hard: &mut hard, limb: &limb, ankle, ball, f: foot, s };
        match limb.end {
            End::Hand if !limb.stand => end = e.hand(),
            End::Claw => end = e.claw(),
            End::Hoof => e.hoof(),
            End::Pad => e.pad(),
            End::Bird => e.bird(),
            End::Point => e.point(),
            _ => e.paw(),
        }
        let toe = ball + foot.z_axis * r * if matches!(limb.end, End::Hoof | End::Pad | End::Point) { 0.5 } else { 1.0 };
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for p in &parts {
            lo = lo.min(p.centre - p.reach);
            hi = hi.max(p.centre + p.reach);
        }
        let centre = (lo + hi) * 0.5;
        let reach = parts.iter().map(|p| p.centre.distance(centre) + p.reach).fold(0.0, f32::max);
        let mut rig = Rig { folded: false, bend: Crook::new([hip, kn, ankle, ball, toe], &limb), out: 0.0, ramp: t, limb, hip, knee: kn, ankle, ball, toe, parts, hard, root_k: t * 0.75, end, centre, reach };
        rig.folded = rig.folds();
        rig
    }

    pub fn dist(&self, p: Vec3, near: &[u16]) -> f32 {
        near.iter().fold(1e9, |d, i| {
            let q = &self.parts[*i as usize];
            smin(d, q.dist(p), q.k)
        })
    }

    /// 0 у корня, где нога вырастает из тела, 1 дальше, где она уже сама по себе.
    pub fn free(&self, p: Vec3) -> f32 {
        let c = self.chain();
        let at = self.bones_from(p);
        let k = (0..4).min_by(|a, b| at[*a].0.total_cmp(&at[*b].0)).unwrap();
        let s: f32 = (0..k).map(|i| c[i].distance(c[i + 1])).sum::<f32>() + at[k].1 * c[k].distance(c[k + 1]);
        smooth(self.out + 0.9 * self.ramp, self.out + 2.0 * self.ramp, s)
    }

    #[doc(hidden)]
    pub fn told(&self) -> String {
        format!("спрятано {:.2} переход {:.2}", self.out, self.ramp)
    }

    /// Находит, где нога выходит из тела наружу: бедро уходит вглубь, а иногда и колено ещё внутри.
    pub fn emerge(&mut self, host: impl Fn(Vec3) -> f32) {
        let c = self.chain();
        let long: f32 = c.windows(2).map(|w| w[0].distance(w[1])).sum();
        let mut out = 0.0;
        let mut s = 0.0;
        'all: for i in 0..4 {
            let l = c[i].distance(c[i + 1]);
            let n = (l / 0.02).ceil().max(1.0) as usize;
            for k in 0..n {
                if host(c[i].lerp(c[i + 1], (k as f32 + 0.5) / n as f32)) > 0.0 {
                    break 'all;
                }
                out = s + l * (k + 1) as f32 / n as f32;
            }
            s += l;
        }
        (self.out, self.ramp) = (out, self.limb.thick.min(0.30 * (long - out)).max(0.012));
    }

    /// Полутолщина ноги в месте, ближайшем к точке.
    pub fn wide_at(&self, p: Vec3) -> f32 {
        let at = self.bones_from(p);
        let l = &self.limb;
        let k = (0..4).min_by(|a, b| at[*a].0.total_cmp(&at[*b].0)).unwrap();
        match k {
            0 => l.thick + (1.35 * l.thin + 0.14 * l.thick - l.thick) * at[0].1,
            1 => l.thin * 1.2,
            _ => l.thin.max(l.foot * 0.6),
        }
    }

    /// Расстояние до каждой кости и доля вдоль неё.
    pub(crate) fn bones_from(&self, p: Vec3) -> [(f32, f32); 4] {
        let c = self.chain();
        std::array::from_fn(|i| {
            let (a, d) = (c[i], c[i + 1] - c[i]);
            let t = ((p - a).dot(d) / d.length_squared().max(1e-8)).clamp(0.0, 1.0);
            ((p - a - d * t).length(), t)
        })
    }

    /// Как далеко друг от друга по самой ноге места двух костей рядом с точкой. Мерка: толщина ноги у этого сустава.
    fn way(&self, at: &[(f32, f32); 4], i: usize, j: usize) -> f32 {
        let (i, j) = (i.min(j), i.max(j));
        let l = &self.bend.long;
        let way = l[i] * (1.0 - at[i].1) + l[j] * at[j].1 + (i + 1..j).map(|k| l[k]).sum::<f32>();
        way * self.bend.near[i][j]
    }

    /// 0 это один сустав, 1 это чужие места, которые только сложились вместе.
    fn apart(&self, at: &[(f32, f32); 4], i: usize, j: usize) -> f32 {
        // слоновья стопа толще собственной плюсны: щиколотка и пальцы у неё одно целое, щель порвала бы её спереди
        if self.limb.end == End::Pad && i.min(j) > 0 {
            return 0.0;
        }
        let shut = if i.abs_diff(j) == 1 { self.bend.shut[i.min(j)] } else { 1.0 };
        if shut == 0.0 { 0.0 } else { shut * smooth(1.6, 2.7, self.way(at, i, j)) }
    }

    /// Насколько кожа ещё общая у двух соседних костей. Там, где щели нет, она общая вся:
    /// иначе половина складки ушла бы за одной костью, половина за другой.
    fn shared(&self, at: &[(f32, f32); 4], i: usize, j: usize) -> f32 {
        let much = smooth(0.80, 0.95, self.bend.shut[i.min(j)]);
        if much == 0.0 { 1.0 } else { 1.0 - much * smooth(2.4, 4.2, self.way(at, i, j)) }
    }

    fn folds(&self) -> bool {
        let c = self.chain();
        (0..4).any(|i| (0..=8).any(|k| {
            let p = c[i].lerp(c[i + 1], k as f32 / 8.0);
            let at = self.bones_from(p);
            (0..4).any(|j| j != i && self.apart(&at, i, j) > 0.0 && at[j].0 < 2.6 * self.limb.thick.max(self.limb.foot) + 0.05)
        }))
    }

    /// Щель между бедром и голенью, когда нога сложена так, что они лежат друг на друге.
    pub fn fold(&self, p: Vec3, d: f32, gap: f32) -> f32 {
        if d > gap || !self.folded {
            return d;
        }
        let at = self.bones_from(p);
        let me = (0..4).min_by(|a, b| at[*a].0.total_cmp(&at[*b].0)).unwrap();
        (0..4).filter(|j| *j != me && at[*j].0 - at[me].0 < gap && (me.abs_diff(*j) > 1 || self.bend.shut[me.min(*j)] > 0.0)).fold(d, |d, j| {
            // у самого сустава щели нет вовсе. Ноль здесь не годится: поле стало бы нулём посреди мяса,
            // и поперёк каждого колена прошёл бы разрез
            let much = self.apart(&at, me, j);
            d.max((gap * much - (1.0 - much) - (at[j].0 - at[me].0)) * 0.5)
        })
    }

    /// Сколько кожа у сустава отдаёт соседней кости `j`.
    pub fn lend(&self, p: Vec3, me: usize, j: usize) -> f32 {
        let at = self.bones_from(p);
        let l = &self.limb;
        let r = if me.min(j) == 0 { l.thick * 0.5 + l.thin * 0.5 } else { l.thin };
        0.5 * smooth(1.3 * r, 0.0, at[j].0 - at[me].0) * self.shared(&at, me, j)
    }

    fn chain(&self) -> [Vec3; 5] {
        [self.hip, self.knee, self.ankle, self.ball, self.toe]
    }

    /// Ближайшая кость (0 верх, 1 низ, 2 плюсна или ладонь, 3 пальцы) и доля вдоль неё.
    pub fn bone_at(&self, p: Vec3) -> (usize, f32) {
        let chain = self.chain();
        // пальцы кисти не гнутся отдельно от ладони
        let count = if self.limb.stand { 4 } else { 3 };
        let mut best = (f32::MAX, 0, 0.0);
        for i in 0..count {
            let (a, d) = (chain[i], chain[i + 1] - chain[i]);
            let t = ((p - a).dot(d) / d.length_squared().max(1e-8)).clamp(0.0, 1.0);
            let q = (p - a - d * t).length();
            if q < best.0 {
                best = (q, i, t);
            }
        }
        if !self.limb.stand && best.1 == 2 {
            best.2 = best.2.min(0.5);
        }
        (best.1, best.2)
    }

    /// Точка на оси: 0 бедро, 1 колено, 2 щиколотка, 3 подушечка, 4 пальцы. И направление кости.
    pub fn axis(&self, u: f32) -> (Vec3, Vec3) {
        let c = self.chain();
        let i = (u.clamp(0.0, 3.999)) as usize;
        let d = c[i + 1] - c[i];
        (c[i] + d * (u - i as f32).clamp(0.0, 1.0), d.normalize_or(Vec3::NEG_Y))
    }

    /// Доля пути от бедра к пальцам и направление вдоль кости.
    pub fn along(&self, p: Vec3) -> (f32, Vec3) {
        let mark = [0.0, 0.42, 0.78, 0.92, 1.0];
        let c = self.chain();
        let at = self.bones_from(p);
        let me = (0..4).min_by(|a, b| at[*a].0.total_cmp(&at[*b].0)).unwrap();
        // под коленом точка одинаково близка к двум костям: рисунок и мех переходят с одной на другую плавно,
        // а не прыжком, иначе поперёк складки виден шов
        let soft = 0.5 * at[me].0.max(0.004);
        let (mut t, mut d, mut sum) = (0.0, Vec3::ZERO, 0.0);
        for i in me.saturating_sub(1)..=(me + 1).min(3) {
            let w = smooth(soft, 0.0, at[i].0 - at[me].0) * if i == me { 1.0 } else { self.shared(&at, me, i) };
            t += (mark[i] + (mark[i + 1] - mark[i]) * at[i].1) * w;
            d += (c[i + 1] - c[i]).normalize_or(Vec3::NEG_Y) * w;
            sum += w;
        }
        (t / sum, d.normalize_or(Vec3::NEG_Y))
    }
}

/// Как сложена нога: считается один раз, спрашивают об этом у каждой точки.
#[derive(Clone, Copy, Debug, Default)]
struct Crook {
    /// Длина каждой кости.
    long: [f32; 4],
    /// Единица на мерку толщины у каждой пары костей.
    near: [[f32; 4]; 4],
    /// Лежат ли соседние кости друг на друге: ноль, пока нога согнута не круче прямого угла. У согнутой слегка
    /// мясо под коленом общее, и щель там выглядела бы разрезом поперёк ноги.
    shut: [f32; 3],
}

impl Crook {
    fn new(c: [Vec3; 5], l: &Limb) -> Crook {
        let mut o = Crook { long: std::array::from_fn(|i| c[i].distance(c[i + 1])), ..Default::default() };
        // 1 вытянуты в линию, 0 прямой угол, -1 сложены вдвое
        let turn = |i: usize, j: usize| (c[i + 1] - c[i]).normalize_or_zero().dot((c[j + 1] - c[j]).normalize_or_zero());
        let r = [l.thick, (l.thick + l.thin) * 0.6, l.thin.max(l.foot * 0.6), l.foot * 0.8];
        for i in 0..4 {
            for j in i + 1..4 {
                // толстая короткая нога складывается на своей длине, а не на толщине
                let r = r[i].max(r[j]).min(0.3 * o.long[i].min(o.long[j]).max(0.02));
                // чем круче сложена, тем ближе к суставу кончается общая складка
                o.near[i][j] = 1.0 / (r * (1.0 - 0.65 * smooth(0.0, -0.8, turn(i, j)))).max(1e-4);
            }
        }
        o.shut = std::array::from_fn(|i| smooth(0.10, -0.45, turn(i, i + 1)));
        o
    }
}

/// Стопа или кисть в сборке.
struct Tip<'a> {
    parts: &'a mut Vec<Part>,
    hard: &'a mut Hard,
    limb: &'a Limb,
    ankle: Vec3,
    ball: Vec3,
    f: Mat3,
    s: f32,
}

impl Tip<'_> {
    fn at(&self, x: f32, y: f32, z: f32) -> Vec3 {
        self.ball + self.f * Vec3::new(x, y, z)
    }

    fn paw(self) {
        let (r, s, limb) = (self.limb.foot, self.s, self.limb);
        let (up, side) = (self.f.y_axis, self.f.x_axis);
        self.parts.push(Part::cone(self.ankle, self.at(0.0, r * 0.10, -r * 0.02), s * 0.90, r * 0.235, s * 0.5).flat(side, 1.30));
        self.parts.push(Part::ball(self.at(0.0, 0.0, r * 0.06), self.f, Vec3::new(r * 0.42, r * 0.22, r * 0.36), r * 0.22));
        let n = limb.toes.max(1);
        let tr = r * (0.62 / n as f32).clamp(0.12, 0.22);
        // пальцы руки на земле длиннее звериных
        let long = if limb.end == End::Hand { 1.35 } else { 1.0 };
        for i in 0..n {
            let t = if n == 1 { 0.0 } else { i as f32 / (n - 1) as f32 * 2.0 - 1.0 };
            let dir = Quat::from_axis_angle(up, t * 0.42) * self.f.z_axis;
            let len = r * (0.66 - 0.17 * t * t) * long;
            let root = self.at(t * r * 0.30, r * 0.04, r * 0.16);
            let mid = root + dir * len * 0.50 + up * r * 0.085;
            let drop = tr * 0.90 - r * 0.26;
            let tip = root + dir * len + up * drop;
            self.parts.push(Part::cone(root, mid, tr * 1.15, tr * 1.10, tr * 0.8));
            self.parts.push(Part::cone(mid, tip, tr * 1.08, tr * 0.96, tr * 0.6));
            self.parts.push(Part::ball(tip - up * tr * 0.12, self.f, Vec3::new(tr * 1.12, tr * 0.80, tr * 1.20), tr * 0.5));
            let c = limb.claw * r;
            if c > 0.004 {
                let a = tip + dir * tr * 0.55 + up * tr * 0.50;
                let high = a - up * (c * 0.42).min(tr * 1.25);
                self.hard.tube(&[a, a + dir * c * 0.55 + up * c * 0.10, high + dir * c], &[tr * 0.52, tr * 0.40, 0.0008], side, 0.72, 0.0);
            }
        }
    }

    fn hoof(self) {
        let (r, s) = (self.limb.foot, self.s);
        let (up, side, fwd) = (self.f.y_axis, self.f.x_axis, self.f.z_axis);
        self.parts.push(Part::cone(self.ankle, self.ball, s * 0.84, s * 0.92, s * 0.4));
        self.parts.push(Part::ball(self.ball + up * r * 0.15, self.f, Vec3::new(r * 0.50, r * 0.34, r * 0.52), s * 0.6));
        for half in [0.27f32, -0.27] {
            let c = self.at(half * r, -r * 0.9, r * 0.18);
            let top = self.at(half * r * 0.8, -r * 0.02, r * 0.02);
            self.hard.tube(&[top, top.lerp(c, 0.5) + fwd * r * 0.04, c - up * 0.004], &[r * 0.36, r * 0.46, r * 0.56], side, 0.56, 0.0);
        }
    }

    fn pad(self) {
        let (r, s) = (self.limb.foot, self.s);
        let up = self.f.y_axis;
        self.parts.push(Part::cone(self.ankle, self.at(0.0, r * 0.10, 0.0), s * 0.95, r * 0.56, s * 0.6));
        self.parts.push(Part::ball(self.at(0.0, -r * 0.06, r * 0.04), self.f, Vec3::new(r * 0.66, r * 0.36, r * 0.70), r * 0.3));
        let n = self.limb.toes.clamp(3, 5);
        for i in 0..n {
            let t = i as f32 / (n - 1) as f32 * 2.0 - 1.0;
            let d = Quat::from_axis_angle(up, t * 0.95) * self.f.z_axis;
            let p = self.at(0.0, -r * 0.20, r * 0.04) + d * r * 0.62;
            let q = r * 0.17;
            self.hard.tube(&[p - d * q * 0.6 + up * q * 0.8, p + d * q * 0.25 + up * q * 0.2, p + d * q * 0.35 - up * q * 0.9], &[q * 0.7, q * 1.0, q * 0.95], up.cross(d), 1.15, 0.0);
        }
    }

    fn bird(self) {
        let (r, s, limb) = (self.limb.foot, self.s, self.limb);
        let up = self.f.y_axis;
        self.parts.push(Part::cone(self.ankle, self.at(0.0, r * 0.06, 0.0), s * 0.90, s * 1.0, s * 0.4));
        self.parts.push(Part::ball(self.at(0.0, r * 0.02, 0.0), self.f, Vec3::splat(s * 1.35), s * 0.5));
        let n = limb.toes.clamp(2, 4);
        let tr = (r * 0.095).max(0.008);
        for i in 0..=n {
            // последний палец смотрит назад
            let rear = i == n;
            let t = i as f32 / (n - 1) as f32 * 2.0 - 1.0;
            let yaw = if rear { 3.0 } else { t * 0.62 };
            let d = Quat::from_axis_angle(up, yaw) * self.f.z_axis;
            let len = r * if rear { 0.42 } else { 1.0 - 0.18 * t * t };
            let root = self.at(0.0, r * 0.02, 0.0);
            let mid = root + d * len * 0.5 + up * r * 0.05;
            let tip = root + d * len + up * (tr - r * 0.18);
            self.parts.push(Part::cone(root, mid, tr * 1.25, tr * 1.15, tr));
            self.parts.push(Part::ball(mid, self.f, Vec3::splat(tr * 1.35), tr * 0.5));
            self.parts.push(Part::cone(mid, tip, tr * 1.1, tr * 0.9, tr * 0.5));
            let c = limb.claw * r * if rear { 0.7 } else { 1.0 };
            if c > 0.004 {
                self.hard.tube(&[tip, tip + d * c * 0.5 + up * c * 0.16, tip + d * c - up * tr * 0.7], &[tr * 0.8, tr * 0.6, 0.0008], up.cross(d), 0.8, 0.0);
            }
        }
    }

    fn point(self) {
        let (r, s) = (self.limb.foot, self.s);
        let up = self.f.y_axis;
        self.parts.push(Part::cone(self.ankle, self.ball + up * r * 0.6, s * 0.9, s * 0.55, s * 0.4));
        let d = (self.ball - self.ankle).normalize_or(Vec3::NEG_Y);
        let tip = if self.limb.stand { self.at(0.0, -r * 0.35 + 0.002, 0.0) } else { self.ball + d * r };
        self.hard.tube(&[self.ball + up * r * 0.9, self.ball.lerp(tip, 0.3), tip], &[s * 0.62, s * 0.42, 0.001], self.f.x_axis, 0.9, 0.0);
    }

    /// Клешня: толстая неподвижная половина и тонкая подвижная.
    fn claw(self) -> (Vec3, f32) {
        let (r, s) = (self.limb.foot, self.s);
        let (x, y, z) = (self.f.x_axis, self.f.y_axis, self.f.z_axis);
        let w = self.ankle;
        let dir = (self.ball - self.ankle).normalize_or(z);
        let x = (x - dir * x.dot(dir)).normalize_or(y);
        let y = dir.cross(x);
        let palm = w + dir * r * 0.62;
        self.parts.push(Part::cone(w - dir * r * 0.05, palm, s * 0.9, r * 0.40, s * 0.6).flat(y, 0.66));
        self.parts.push(Part::ball(palm, Mat3::from_cols(x, y, dir), Vec3::new(r * 0.46, r * 0.30, r * 0.50), r * 0.2));
        for (k, big) in [(1.0f32, 1.0f32), (-1.0, 0.72)] {
            let a = palm + x * k * r * 0.24 + dir * r * 0.25;
            let len = r * 1.15 * (0.75 + 0.25 * big);
            self.hard.tube(
                &[a - dir * r * 0.15, a + dir * len * 0.38 + x * k * r * 0.24, a + dir * len * 0.78 + x * k * r * 0.12, a + dir * len - x * k * r * 0.14],
                &[r * 0.24 * big, r * 0.23 * big, r * 0.13 * big, 0.001],
                y, 0.70, 0.0,
            );
        }
        (w + dir * r * 0.9, r * 1.5)
    }

    fn hand(self) -> (Vec3, f32) {
        let (r, limb, wrist) = (self.limb.foot, self.limb, self.ankle);
        let dir = (self.ball - wrist).normalize_or(Vec3::Z);
        let palm = -self.f.y_axis;
        let across = palm.cross(dir).normalize();
        self.parts.push(Part::cone(wrist - dir * r * 0.05, wrist + dir * r * 0.75, limb.thin * 0.85, r * 0.40, limb.thin * 0.6).flat(palm, 0.52));
        let n = limb.toes.clamp(3, 5) - 1;
        let fr = r * 0.135;
        for i in 0..n {
            let t = if n == 1 { 0.0 } else { i as f32 / (n - 1) as f32 * 2.0 - 1.0 };
            let mut p = wrist + dir * r * (0.80 - 0.10 * t * t) + across * t * r * 0.36;
            let mut d = (dir + across * t * 0.32).normalize();
            let curl = 0.30 + 0.12 * t;
            let len = r * (0.98 - 0.16 * (t - 0.15).powi(2));
            let mut a = fr * 1.05;
            for (j, part) in [0.42f32, 0.33, 0.25].into_iter().enumerate() {
                let axis = palm.cross(d).normalize();
                d = Quat::from_axis_angle(-axis, curl * [0.5, 1.0, 1.1][j]) * d;
                let q = p + d * len * part;
                self.parts.push(Part::cone(p, q, a, a * 0.90, a * if j == 0 { 0.9 } else { 0.35 }));
                (p, a) = (q, a * 0.90);
            }
            Self::nail(self.hard, p, d, palm, a, limb.claw * r);
        }
        // большой палец
        let mut p = wrist + dir * r * 0.26 - across * r * 0.30;
        let mut d = (dir * 0.62 - across * 0.72 + palm * 0.35).normalize();
        let mut a = fr * 1.2;
        for part in [0.38f32, 0.32] {
            let q = p + d * r * part;
            self.parts.push(Part::cone(p, q, a, a * 0.88, a * 0.7));
            (p, a) = (q, a * 0.88);
            d = (d + dir * 0.35 + palm * 0.18).normalize();
        }
        Self::nail(self.hard, p, d, palm, a, limb.claw * r);
        (wrist + dir * r * 0.95, r * 1.45)
    }

    fn nail(hard: &mut Hard, tip: Vec3, d: Vec3, palm: Vec3, a: f32, c: f32) {
        if c > 0.004 {
            let s = tip + d * a * 0.5 - palm * a * 0.35;
            hard.tube(&[s, s + d * c * 0.55, s + d * c + palm * c * 0.45], &[a * 0.62, a * 0.46, 0.0008], palm.cross(d), 0.75, 0.0);
        }
    }
}
