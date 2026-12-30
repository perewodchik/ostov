//! Голова: череп, челюсть, глазницы с веками, ноздри, уши.
//! Все размеры в долях длины черепа, оси: вперёд, вверх, вбок.
use crate::form::{Hard, Part, smax, smin, smooth};
use crate::plan::Head;
use glam::{Mat3, Vec3};

#[derive(Clone, Copy, Debug)]
pub struct Eye {
    pub c: Vec3,
    pub r: f32,
    pub look: Vec3,
    /// Вдоль века (к носу) и поперёк (вверх).
    pub along: Vec3,
    pub up: Vec3,
}

pub struct Skull {
    pub o: Vec3,
    pub f: Vec3,
    pub u: Vec3,
    pub l: f32,
    pub head: Head,
    bone: Vec<Part>,
    jaw: Vec<Part>,
    ears: Vec<[Part; 3]>,
    pub eyes: [Eye; 2],
    pub hard: Hard,
    pub centre: Vec3,
    pub reach: f32,
    wrinkle: f32,
}

/// Что за место на голове: доли вдоль черепа и маски.
pub struct Face {
    pub f: f32,
    pub u: f32,
    pub bare: f32,
    pub wet: f32,
    pub ear: f32,
    /// Внутренность ушной раковины.
    pub cup: f32,
    pub flesh: f32,
    pub lid: f32,
}

impl Skull {
    pub fn new(head: Head, o: Vec3) -> Skull {
        let (f, u) = (Vec3::new(0.0, head.pitch.sin(), head.pitch.cos()), Vec3::new(0.0, head.pitch.cos(), -head.pitch.sin()));
        let l = head.size;
        let w = head.wide;
        let at = |a: f32, b: f32, x: f32| o + (f * a + u * b + Vec3::X * x) * l;
        let axes = Mat3::from_cols(Vec3::X, u, f);
        let m = head.muzzle;
        let mut bone = vec![
            Part::ball(at(0.17, 0.075, 0.0), axes, Vec3::new(0.150 * w, 0.150, 0.215) * l, 0.0),
            // морда: от глазниц к носу, чуть сплющена с боков
            Part::cone(at(0.34, 0.050, 0.0), at(0.88, 0.012 + m * 0.15, 0.0), 0.125 * l, m * 0.66 * l, 0.10 * l).flat(Vec3::X, 0.95 * w.powf(0.6)),
            Part::ball(at(0.90, m * 0.22, 0.0), axes, Vec3::new(m * 0.56 * w.sqrt(), m * 0.44, m * 0.50) * l, 0.09 * l),
        ];
        let turn = |p: Vec3| -> Vec3 {
            let h = at(0.10, -0.05, 0.0);
            h + glam::Quat::from_axis_angle(Vec3::X, head.gape) * (p - h)
        };
        let half = |p: Vec3| glam::Quat::from_axis_angle(Vec3::X, head.gape * 0.5) * (p - at(0.10, -0.05, 0.0)) + at(0.10, -0.05, 0.0);
        let j = head.jaw;
        let mut jaw = vec![
            Part::cone(turn(at(0.26, -0.105 - 0.05 * j, 0.0)), turn(at(0.80, -0.050 - 0.02 * j, 0.0)), (0.060 + 0.035 * j) * l, m * 0.40 * l, 0.0).flat(Vec3::X, 1.10 * w.powf(0.6)),
        ];
        for s in [1.0f32, -1.0] {
            let x = s * w;
            // скула, надбровье, жевательная мышца, ветвь челюсти
            bone.push(Part::cone(at(0.10, -0.015, 0.125 * x), at(0.50, 0.000, 0.080 * x), 0.048 * l, 0.030 * l, 0.07 * l));
            let lid = 0.085 + head.eye * 1.12;
            bone.push(Part::cone(at(head.eye_at - 0.12, lid + 0.012, 0.095 * x), at(head.eye_at + 0.12, lid - 0.012 + 0.012 * head.brow, 0.080 * x), (0.012 + 0.040 * head.brow) * l, (0.010 + 0.026 * head.brow) * l, 0.09 * l));
            bone.push(Part::ball(at(0.12, -0.07, 0.105 * x), axes, Vec3::new(0.055, 0.115, 0.115) * l * (0.8 + 0.4 * j), 0.07 * l));
            bone.push(Part::cone(at(0.52, 0.055, 0.045 * x), at(0.86, 0.030 + m * 0.2, m * 0.32 * x), 0.040 * l, 0.022 * l, 0.05 * l));
            jaw.push(Part::cone(turn(at(0.12, -0.075, 0.105 * x)), turn(at(0.34, -0.115 - 0.05 * j, 0.060 * x)), 0.055 * l, 0.050 * l, 0.05 * l));
            // угол рта: щека тянется между челюстями
            jaw.push(Part::ball(half(at(0.27, -0.055, 0.085 * x)), axes, Vec3::new(0.030, 0.055 + 0.10 * head.gape, 0.070) * l, 0.05 * l));
        }
        let mut s = Skull { o, f, u, l, head, bone, jaw, ears: vec![], eyes: [Eye { c: o, r: 0.0, look: f, along: f, up: u }; 2], hard: Hard::default(), centre: o, reach: 0.0, wrinkle: 0.35 + 0.65 * head.brow.min(1.0) };
        s.place_eyes();
        s.grow_ears();
        s.grow_horns();
        s.grow_teeth(&turn);
        s.centre = at(0.42, 0.02, 0.0);
        s.reach = l * (0.66 + 0.25 * head.gape);
        for e in &s.ears {
            for p in e {
                s.reach = s.reach.max(p.centre.distance(s.centre) + p.reach);
            }
        }
        s
    }

    fn at(&self, a: f32, b: f32, x: f32) -> Vec3 {
        self.o + (self.f * a + self.u * b + Vec3::X * x) * self.l
    }

    fn place_eyes(&mut self) {
        let h = self.head;
        let yaw = 0.45 + 0.95 * h.eye_side;
        for (i, s) in [1.0f32, -1.0].into_iter().enumerate() {
            let look = (self.f * yaw.cos() + Vec3::X * s * yaw.sin() + self.u * 0.10).normalize();
            let r = h.eye * self.l;
            // глазное яблоко садится под самую поверхность черепа
            let mut c = self.at(h.eye_at, 0.085, 0.02 * s);
            for _ in 0..60 {
                let d = self.raw(c + look * r * 0.52);
                if d > -0.001 {
                    break;
                }
                c += look * (-d).max(0.001) * 0.6;
            }
            let along = (self.f - look * self.f.dot(look)).normalize();
            let up = (self.u - look * self.u.dot(look) - along * self.u.dot(along)).normalize();
            self.eyes[i] = Eye { c, r, look, along, up };
        }
    }

    fn grow_ears(&mut self) {
        let h = self.head;
        if h.ear < 0.02 {
            return;
        }
        for s in [1.0f32, -1.0] {
            let base = self.at(0.055, 0.155, 0.098 * s * h.wide);
            let up = 1.0 - h.ear_low;
            let dir = (self.u * (0.15 + up) + Vec3::X * s * (0.38 + 0.9 * h.ear_low) - self.f * (0.30 + 0.2 * h.ear_low)).normalize();
            let len = h.ear * self.l;
            // раковина смотрит вперёд и вбок
            let face = (self.f * 0.85 + Vec3::X * s * 0.75 - self.u * 0.1).normalize();
            let face = (face - dir * face.dot(dir)).normalize();
            let wide = len * h.ear_wide;
            let bend = -self.f * len * 0.06;
            // тоньше шести миллиметров ухо рассыпается на ступеньки
            let thin = (0.0065 / (wide * 0.5)).clamp(0.22, 0.6);
            let a = Part::cone(base - dir * 0.02 * self.l, base + dir * len * 0.42, wide * 0.34, wide * 0.56, 0.0).flat(face, thin);
            let b = Part::cone(base + dir * len * 0.42, base + dir * len + bend, wide * 0.56, (wide * 0.09).max(0.0062 / thin), wide * 0.18).flat(face, thin);
            let bowl = Part::cone(base + dir * len * 0.16 + face * wide * (0.12 + 0.25 * thin), base + dir * len * 0.70 + face * wide * (0.10 + 0.25 * thin) + bend, wide * 0.36, wide * 0.20, 0.0).flat(face, 0.36);
            self.ears.push([a, b, bowl]);
        }
    }

    fn grow_horns(&mut self) {
        let h = self.head;
        if h.horn < 0.02 {
            return;
        }
        let len = h.horn * self.l;
        for s in [1.0f32, -1.0] {
            let root = self.at(0.20, 0.155, 0.070 * s * h.wide);
            let mut d = (self.u * 0.85 - self.f * 0.35 + Vec3::X * s * 0.42).normalize();
            let axis = (Vec3::X * 1.0 + self.f * 0.35 * s).normalize();
            let (mut p, mut path) = (root - d * 0.05 * self.l, vec![]);
            for _ in 0..7 {
                path.push(p);
                p += d * len / 6.0;
                d = glam::Quat::from_axis_angle(axis, h.horn_curl / 6.0) * d;
                d = (d + Vec3::X * s * 0.05).normalize();
            }
            let r = 0.052 * self.l * (0.7 + 0.5 * h.horn);
            let radii: Vec<f32> = (0..7).map(|i| r * (1.0 - i as f32 / 6.0).powf(0.75) + 0.0015).collect();
            self.hard.tube(&path, &radii, self.f, 0.86, 0.0);
        }
    }

    fn grow_teeth(&mut self, turn: &dyn Fn(Vec3) -> Vec3) {
        let h = self.head;
        if h.teeth < 0.01 {
            return;
        }
        let mut hard = std::mem::take(&mut self.hard);
        let n = 11;
        for s in [1.0f32, -1.0] {
            for i in 0..n {
                let t = i as f32 / (n - 1) as f32;
                let a = 0.42 + 0.44 * t + 0.008 * ((i * 7 % 5) as f32 - 2.0);
                // клыки ближе к носу, позади зубы мельчают
                let fang = (-((t - 0.80) / 0.07).powi(2)).exp();
                let len = h.teeth * self.l * (0.040 + 0.040 * fang + 0.010 * (i % 2) as f32) * (0.65 + 0.35 * t);
                let r = len * 0.19 + 0.0010;
                let x = s * self.half_width(a, -0.002) * 0.88;
                let top = self.at(a, -0.006 - 0.030 * (1.0 - t), x);
                hard.tube(&[top + self.u * r * 1.2, top - self.u * len * 0.45 + self.f * len * 0.05, top - self.u * len - self.f * len * 0.16], &[r, r * 0.74, 0.0005], self.f, 0.72, 1.0);
                if h.gape > 0.12 {
                    let b = a - 0.022;
                    let low = turn(self.at(b, -0.056 - 0.03 * (1.0 - t), x * 0.84));
                    let up = (turn(self.at(b, 0.1, x * 0.84)) - low).normalize();
                    let len = len * 0.85;
                    hard.tube(&[low - up * r * 1.2, low + up * len * 0.45 + self.f * len * 0.05, low + up * len - self.f * len * 0.14], &[r * 0.92, r * 0.68, 0.0005], self.f, 0.72, 1.0);
                }
            }
        }
        if h.gape > 0.12 {
            // язык лежит на нижней челюсти и приподнят к кончику
            let p = |a: f32, b: f32| turn(self.at(a, b, 0.0));
            hard.tube(&[p(0.24, -0.085), p(0.42, -0.062), p(0.58, -0.040), p(0.70, -0.030), p(0.77, -0.036)], &[0.050 * self.l, 0.048 * self.l, 0.040 * self.l, 0.028 * self.l, 0.004 * self.l], self.u, 0.36, 1.5);
        }
        self.hard = hard;
    }

    /// Полуширина морды на доле `a`, в долях черепа.
    fn half_width(&self, a: f32, b: f32) -> f32 {
        let (mut lo, mut hi) = (0.0, 0.4);
        for _ in 0..18 {
            let mid = (lo + hi) * 0.5;
            let p = self.at(a, b, mid);
            if self.bone.iter().fold(1e9, |d, q| smin(d, q.dist(p), q.k)) < 0.0 { lo = mid } else { hi = mid }
        }
        lo
    }

    fn raw(&self, p: Vec3) -> f32 {
        let d = self.bone.iter().fold(1e9, |d, q| smin(d, q.dist(p), q.k));
        let j = self.jaw.iter().fold(1e9, |d, q| smin(d, q.dist(p), q.k));
        smin(d, j, 0.022 * self.l)
    }

    /// Просвет века в долях радиуса глаза: минус внутри щели.
    fn gap(e: &Eye, p: Vec3) -> (f32, f32, f32) {
        let q = (p - e.c) / e.r;
        let (a, h, v) = (q.dot(e.look), q.dot(e.along), q.dot(e.up));
        // внутренний угол глаза ниже наружного, верхнее веко круглее нижнего
        let v = v + 0.10 * h;
        let arch = (1.0 - (h / 1.02).powi(2)).max(-0.5);
        ((v - 0.60 * arch).max(-0.40 * arch - v), a, q.length())
    }

    pub fn dist(&self, p: Vec3) -> f32 {
        let l = self.l;
        let mut d = self.raw(p);
        let q = (p - self.o) / l;
        let (a, b, x) = (q.dot(self.f), q.dot(self.u), q.x.abs());
        if d < 0.12 * l {
            // линия рта
            if self.head.gape < 0.12 {
                let line = -0.028 - 0.045 * (1.0 - smooth(0.25, 0.75, a)) + 0.012 * (a * 22.0).sin() * 0.3;
                let along = smooth(self.head.eye_at - 0.12, self.head.eye_at + 0.02, a);
                d += l * along * (0.020 * (-((b - line) / 0.011).powi(2)).exp() - 0.007 * (-((b - line - 0.024) / 0.016).powi(2)).exp());
            }
            // ноздри с ободком
            let m = self.head.muzzle;
            let n = Vec3::new(a - (0.90 + m * 0.40), b - m * 0.42, x - m * 0.30) / m;
            let r = Vec3::new(n.x * 1.3, n.y * 1.9 + n.x * 0.5, n.z * 1.5).length();
            d += l * m * (0.26 * (-(r / 0.17).powi(2)).exp() - 0.05 * (-((r - 0.36) / 0.13).powi(2)).exp());
            // складки у глаз и на морде
            let e = &self.eyes[usize::from(p.x < 0.0)];
            let far = (p - e.c).length() / e.r;
            if far < 3.5 {
                d += e.r * 0.035 * self.wrinkle * (far * 9.0).sin() * smooth(3.4, 2.0, far) * smooth(1.3, 1.7, far);
            }
        }
        for ear in &self.ears {
            if (p - ear[1].centre).length() < ear[1].reach * 3.0 {
                let shell = smin(ear[0].dist(p), ear[1].dist(p), ear[1].k);
                d = smin(d, smax(shell, -ear[2].dist(p), 0.012 * l), 0.035 * l);
            }
        }
        let e = &self.eyes[usize::from(p.x < 0.0)];
        if (p - e.c).length() < e.r * 2.6 {
            let (gap, out, r) = Self::gap(e, p);
            d = smin(d, (r - 1.17) * e.r, 0.38 * e.r);
            let hole = (gap * 0.8).max(0.15 - out).max(r - 1.9);
            d = smax(d, -(hole.min(r - 1.0)) * e.r, 0.09 * e.r);
        }
        d
    }

    pub fn face(&self, p: Vec3, n: Vec3) -> Face {
        let q = (p - self.o) / self.l;
        let (a, b) = (q.dot(self.f), q.dot(self.u));
        let m = self.head.muzzle;
        let e = &self.eyes[usize::from(p.x < 0.0)];
        let (gap, out, r) = Self::gap(e, p);
        let lid = smooth(0.34, 0.02, gap.abs().max(0.6 * (r - 1.25).max(0.0))) * smooth(-0.1, 0.2, out) * smooth(1.6, 1.3, r);
        let nose = smooth(0.90 + m * 0.10, 0.90 + m * 0.34, a) * smooth(-0.12 * m, 0.12 * m, b);
        let ear = self
            .ears
            .iter()
            .map(|w| {
                let d = smin(w[0].dist(p), w[1].dist(p), w[1].k);
                smooth(0.012 * self.l, 0.0, d) * smooth(0.12, 0.2, b)
            })
            .fold(0.0, f32::max);
        let cup = self.ears.iter().map(|w| smooth(0.010 * self.l, 0.0, w[2].dist(p))).fold(0.0, f32::max) * ear;
        // внутренность пасти: поверхность между челюстями смотрит вверх или вниз
        let mut flesh = 0.0;
        if self.head.gape > 0.12 {
            let ray = Vec3::new(0.0, a - 0.10, b + 0.05);
            let ang = (-ray.z).atan2(ray.y);
            let between = smooth(0.03, 0.09, ang) * smooth(self.head.gape + 0.05, self.head.gape - 0.03, ang);
            flesh = between * smooth(0.25, 0.32, a) * smooth(0.55, 0.25, n.x.abs());
        }
        let lips = if self.head.gape < 0.12 { smooth(0.030, 0.008, (b + 0.028 + 0.045 * (1.0 - smooth(0.25, 0.75, a))).abs()) * smooth(self.head.eye_at - 0.08, self.head.eye_at + 0.06, a) } else { 0.0 };
        Face { f: a, u: b, bare: nose.max(lid).max(lips * 0.9).max(flesh), wet: nose.max(lid * 0.8).max(flesh).max(lips * 0.5), ear, cup, flesh, lid }
    }

    /// Направление шерсти: от носа назад, вокруг глаз расходится, вверх по ушам.
    pub fn flow(&self, p: Vec3) -> Vec3 {
        let b = (p - self.o).dot(self.u) / self.l;
        for w in &self.ears {
            if smin(w[0].dist(p), w[1].dist(p), w[1].k) < 0.004 {
                let Part { form: crate::form::Form::Cone { a, b, .. }, .. } = w[1] else { continue };
                return (b - a).normalize();
            }
        }
        (-self.f - self.u * 0.35 * smooth(0.05, -0.1, b) + Vec3::X * p.x.signum() * 0.25).normalize()
    }
}
