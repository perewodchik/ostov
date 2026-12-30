//! Ноги и руки: суставы, мышцы, пальцы, когти и копыта.
use crate::form::{Hard, Part, knee, smin, smooth};
use crate::plan::{End, Limb};
use glam::{Mat3, Quat, Vec3};

pub struct Rig {
    pub limb: Limb,
    pub side: f32,
    pub hip: Vec3,
    pub knee: Vec3,
    pub ankle: Vec3,
    pub ball: Vec3,
    pub parts: Vec<Part>,
    /// Мягкость стыка с туловищем.
    pub root_k: f32,
    /// Центр и радиус кисти или стопы.
    pub end: (Vec3, f32),
    pub height: f32,
}

fn axes(along: Vec3, side: Vec3) -> Mat3 {
    let y = along.normalize_or(Vec3::Y);
    let x = (side - y * side.dot(y)).normalize_or(y.any_orthonormal_vector());
    Mat3::from_cols(x, y, x.cross(y))
}

impl Rig {
    /// `hip`: сустав внутри туловища. `step`: сдвиг стопы вперёд, доля высоты.
    pub fn new(limb: Limb, side: f32, hip: Vec3, step: f32, len: f32, hard: &mut Hard) -> Rig {
        let x = Vec3::X * side;
        let fwd = Vec3::Z;
        let h = hip.y;
        let hand = limb.end == End::Hand;
        let r = limb.foot;
        let (mut ankle, ball, bend);
        if hand {
            // рука согнута и чуть вынесена вперёд, левая и правая по-разному
            let to = Vec3::new(side * 0.10, -0.62 + if step == 0.0 { 0.0 } else { 0.10 * step.signum() }, 0.62 + step * 1.2) * len;
            ankle = hip + to * (0.80 + 0.12 * limb.straight);
            // низкому зверю руки не должны уходить в землю
            ankle.y = ankle.y.max(r * 1.3);
            ball = ankle + (Vec3::new(-side * 0.18, -0.30 + step * 0.5, 0.75)).normalize() * r;
            bend = -fwd * 0.9 + x * 0.45 - Vec3::Y * 0.3;
        } else {
            let foot_x = hip.x * 0.92 + side * limb.sprawl * h * 0.42;
            let base = Vec3::new(foot_x, 0.0, hip.z + step * h + if limb.hind { -0.03 } else { -0.05 } * h);
            let br = (r * if limb.end == End::Hoof { 0.9 } else { 0.22 }).max(0.012);
            ball = base + Vec3::Y * br;
            let lean = if limb.hind { 1.42 - 1.55 * limb.heel + 0.33 * limb.heel * limb.heel } else { 1.35 - 2.2 * limb.heel + 0.9 * limb.heel * limb.heel };
            let lean = lean + step * if limb.hind { -0.9 } else { 0.5 };
            ankle = ball + (Vec3::Y * lean.cos() - fwd * lean.sin()) * (limb.meta * h).max(r * 0.5);
            bend = if limb.hind { fwd + x * 0.25 } else { -fwd + x * 0.12 } + x * limb.sprawl * 1.2;
        }
        let total = hip.distance(ankle) / limb.straight.clamp(0.6, 0.995);
        let (l1, l2) = (total * limb.upper, total * (1.0 - limb.upper));
        let kn = knee(hip, ankle, l1, l2, bend);
        let (t, s) = (limb.thick, limb.thin);
        let mut parts = vec![];
        let up = (hip - kn).normalize();
        let shin = (ankle - kn).normalize();
        let back = |along: Vec3, d: Vec3| (d - along * d.dot(along)).normalize_or(Vec3::Z);
        let kr = s * 1.35 + t * 0.14;
        if limb.hind {
            // бедро, мышцы сзади, икра, ахилл, голень
            let rear = back(up, -fwd);
            parts.push(Part::cone(hip + up * t * 0.1, kn, t, kr, 0.0).flat(x, 0.72));
            parts.push(Part::cone(hip + rear * t * 0.55 - Vec3::Y * t * 0.10, kn + shin * l2 * 0.18 + rear * kr * 0.7, t * 0.66, s * 0.9, t * 0.55).flat(x, 0.70));
            parts.push(Part::cone(hip - rear * t * 0.40 + up * t * 0.15, kn - rear * kr * 0.35, t * 0.62, kr * 0.85, t * 0.45).flat(x, 0.70));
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
            parts.push(Part::cone(hip + Vec3::Y * t * 0.35, kn, t * 0.86, kr, 0.0).flat(x, 0.74));
            parts.push(Part::cone(hip + rear * t * 0.75 + Vec3::Y * t * 0.25, kn + rear * kr * 0.65, t * 0.62, s * 0.75, t * 0.5).flat(x, 0.68));
            parts.push(Part::cone(hip - rear * t * 0.45, kn - rear * kr * 0.35 + up * l1 * 0.15, t * 0.58, kr * 0.62, t * 0.45).flat(x, 0.8));
            parts.push(Part::ball(kn + rear * kr * 0.62, Mat3::IDENTITY, Vec3::splat(s * 0.70), s * 0.5));
            parts.push(Part::cone(kn, ankle, kr * 0.95, s * 0.88, kr * 0.5));
            let front = back(shin, fwd);
            parts.push(Part::ball(kn + shin * l2 * 0.24 + front * kr * 0.35 + x * kr * 0.18, axes(shin, x), Vec3::new(kr * 0.82, l2 * 0.27, kr * 0.88), kr * 0.6));
            parts.push(Part::ball(kn + shin * l2 * 0.30 - front * kr * 0.30, axes(shin, x), Vec3::new(kr * 0.66, l2 * 0.26, kr * 0.62), kr * 0.6));
        }
        parts.push(Part::ball(ankle, axes(shin, x), Vec3::new(s * 1.02, s * 1.15, s * 1.08), s * 0.5));
        let mut end = (ball, r * 1.5);
        match limb.end {
            End::Hand => Self::hand(&mut parts, hard, &limb, side, ankle, ball, shin, &mut end),
            End::Hoof => {
                parts.push(Part::cone(ankle, ball, s * 0.84, s * 0.92, s * 0.4));
                parts.push(Part::ball(ball + Vec3::Y * r * 0.15, Mat3::IDENTITY, Vec3::new(r * 0.50, r * 0.34, r * 0.52), s * 0.6));
                for half in [0.27f32, -0.27] {
                    let c = Vec3::new(ball.x + half * r, 0.0, ball.z + r * 0.18);
                    let top = Vec3::new(ball.x + half * r * 0.8, r * 0.88, ball.z + r * 0.02);
                    hard.tube(&[top, top.lerp(c, 0.5) + fwd * r * 0.04, c - Vec3::Y * 0.004], &[r * 0.36, r * 0.46, r * 0.56], Vec3::X, 0.56, 0.0);
                }
            }
            End::Paw => Self::paw(&mut parts, hard, &limb, ankle, ball, side, s),
        }
        Rig { limb, side, hip, knee: kn, ankle, ball, parts, root_k: t * 0.75, end, height: h }
    }

    fn paw(parts: &mut Vec<Part>, hard: &mut Hard, limb: &Limb, ankle: Vec3, ball: Vec3, side: f32, s: f32) {
        let r = limb.foot;
        parts.push(Part::cone(ankle, ball + Vec3::new(0.0, r * 0.10, -r * 0.02), s * 0.90, r * 0.235, s * 0.5).flat(Vec3::X, 1.30));
        parts.push(Part::ball(ball + Vec3::new(0.0, r * 0.0, r * 0.06), Mat3::IDENTITY, Vec3::new(r * 0.42, r * 0.22, r * 0.36), r * 0.22));
        let n = limb.toes.max(1);
        let tr = r * (0.62 / n as f32).clamp(0.12, 0.22);
        for i in 0..n {
            let t = if n == 1 { 0.0 } else { i as f32 / (n - 1) as f32 * 2.0 - 1.0 };
            let yaw = t * 0.42 + side * 0.10;
            let dir = Quat::from_rotation_y(yaw) * Vec3::Z;
            let len = r * (0.66 - 0.17 * t * t);
            let root = ball + Vec3::new(t * r * 0.30, r * 0.04, r * 0.16);
            let mid = root + dir * len * 0.50 + Vec3::Y * r * 0.085;
            let tip = Vec3::new(0.0, tr * 0.90 - root.y, 0.0) + root + dir * len;
            parts.push(Part::cone(root, mid, tr * 1.15, tr * 1.10, tr * 0.8));
            parts.push(Part::cone(mid, tip, tr * 1.08, tr * 0.96, tr * 0.6));
            parts.push(Part::ball(tip - Vec3::Y * tr * 0.12, Mat3::IDENTITY, Vec3::new(tr * 1.12, tr * 0.80, tr * 1.20), tr * 0.5));
            let c = limb.claw * r;
            if c > 0.004 {
                let a = tip + dir * tr * 0.55 + Vec3::Y * tr * 0.50;
                hard.tube(&[a, a + dir * c * 0.55 + Vec3::Y * c * 0.10, (a + dir * c).with_y((a.y - c * 0.42).max(0.004))], &[tr * 0.52, tr * 0.40, 0.0008], Vec3::X, 0.72, 0.0);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn hand(parts: &mut Vec<Part>, hard: &mut Hard, limb: &Limb, side: f32, wrist: Vec3, ball: Vec3, shin: Vec3, end: &mut (Vec3, f32)) {
        let r = limb.foot;
        let dir = (ball - wrist).normalize();
        // ладонь смотрит внутрь и вниз
        let palm = (Vec3::new(-side, -0.75, 0.0) - dir * Vec3::new(-side, -0.75, 0.0).dot(dir)).normalize();
        let across = palm.cross(dir).normalize() * side;
        parts.push(Part::cone(wrist - shin * r * 0.05, wrist + dir * r * 0.75, limb.thin * 0.85, r * 0.40, limb.thin * 0.6).flat(palm, 0.52));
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
                parts.push(Part::cone(p, q, a, a * 0.90, a * if j == 0 { 0.9 } else { 0.35 }));
                (p, a) = (q, a * 0.90);
            }
            Self::nail(hard, p, d, palm, a, limb.claw * r);
        }
        // большой палец
        let mut p = wrist + dir * r * 0.26 - across * r * 0.30;
        let mut d = (dir * 0.62 - across * 0.72 + palm * 0.35).normalize();
        let mut a = fr * 1.2;
        for part in [0.38f32, 0.32] {
            let q = p + d * r * part;
            parts.push(Part::cone(p, q, a, a * 0.88, a * 0.7));
            (p, a) = (q, a * 0.88);
            d = (d + dir * 0.35 + palm * 0.18).normalize();
        }
        Self::nail(hard, p, d, palm, a, limb.claw * r);
        *end = (wrist + dir * r * 0.95, r * 1.45);
    }

    fn nail(hard: &mut Hard, tip: Vec3, d: Vec3, palm: Vec3, a: f32, c: f32) {
        if c > 0.004 {
            let s = tip + d * a * 0.5 - palm * a * 0.35;
            hard.tube(&[s, s + d * c * 0.55, s + d * c + palm * c * 0.45], &[a * 0.62, a * 0.46, 0.0008], palm.cross(d), 0.75, 0.0);
        }
    }

    pub fn dist(&self, p: Vec3, near: &[u16]) -> f32 {
        near.iter().fold(1e9, |d, i| {
            let q = &self.parts[*i as usize];
            smin(d, q.dist(p), q.k)
        })
    }

    /// Ближайшая кость (0 верх, 1 низ, 2 плюсна или ладонь, 3 пальцы) и доля вдоль неё.
    pub fn bone_at(&self, p: Vec3) -> (usize, f32) {
        let toe = self.ball + (self.ball - self.ankle).with_y(0.0).normalize_or(Vec3::Z) * self.limb.foot;
        let chain = [self.hip, self.knee, self.ankle, self.ball, toe];
        // пальцы кисти не гнутся отдельно от ладони
        let count = if self.limb.end == End::Hand { 3 } else { 4 };
        let mut best = (f32::MAX, 0, 0.0);
        for i in 0..count {
            let (a, d) = (chain[i], chain[i + 1] - chain[i]);
            let t = ((p - a).dot(d) / d.length_squared().max(1e-8)).clamp(0.0, 1.0);
            let q = (p - a - d * t).length();
            if q < best.0 {
                best = (q, i, t);
            }
        }
        if self.limb.end == End::Hand && best.1 == 2 {
            best.2 = best.2.min(0.5);
        }
        (best.1, best.2)
    }

    /// Доля пути от бедра к пальцам и направление вдоль кости.
    pub fn along(&self, p: Vec3) -> (f32, Vec3) {
        let toe = self.ball + (self.ball - self.ankle).with_y(0.0).normalize_or(Vec3::Z) * self.limb.foot;
        let chain = [self.hip, self.knee, self.ankle, self.ball, toe];
        let mark = [0.0, 0.42, 0.78, 0.92, 1.0];
        let mut best = (f32::MAX, 0.0, Vec3::NEG_Y);
        for i in 0..4 {
            let (a, d) = (chain[i], chain[i + 1] - chain[i]);
            let t = ((p - a).dot(d) / d.length_squared().max(1e-8)).clamp(0.0, 1.0);
            let q = (p - a - d * t).length();
            if q < best.0 {
                best = (q, mark[i] + (mark[i + 1] - mark[i]) * t, d.normalize_or(Vec3::NEG_Y));
            }
        }
        let _ = smooth;
        (best.1, best.2)
    }
}
