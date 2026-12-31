//! Рот: череп с мордой, челюстью, ноздрями и зубами. Сидит где угодно, затылком в теле.
//! Все размеры в долях длины черепа, оси: вперёд, вверх, вбок.
use crate::form::{Hard, Part, smin, smooth};
use glam::{Mat3, Quat, Vec3};

/// Каким вырастет череп: облик с лотка плюс тонкости этой части.
#[derive(Clone, Copy, Debug)]
pub struct Head {
    pub size: f32,
    pub wide: f32,
    pub muzzle: f32,
    /// Где кончается морда и начинается лоб: меньше = морда длиннее.
    pub snout: f32,
    pub jaw: f32,
    pub gape: f32,
    pub teeth: f32,
    /// Зубов почти не видно, но со злости он их покажет.
    pub bare: bool,
}

pub struct Skull {
    pub o: Vec3,
    pub f: Vec3,
    pub u: Vec3,
    pub r: Vec3,
    pub l: f32,
    pub head: Head,
    bone: Vec<Part>,
    jaw: Vec<Part>,
    pub hard: Hard,
    /// С какой вершины в `hard` начинается то, что растёт на нижней челюсти.
    pub low: usize,
    /// На сколько челюсть в сетке открыта шире, чем её носят: у закрытого рта губы иначе срослись бы.
    pub ajar: f32,
    pub centre: Vec3,
    pub reach: f32,
}

/// Что за место на морде: доля вдоль черепа и маски.
pub struct Face {
    pub f: f32,
    pub u: f32,
    pub bare: f32,
    pub wet: f32,
    pub flesh: f32,
}

/// Вид зуба, который виден только в оскале.
pub const BARE: f32 = 1.25;

impl Skull {
    /// Уже этого рот в сетке не бывает, рад.
    const AJAR: f32 = 0.24;

    pub fn new(mut head: Head, o: Vec3, f: Vec3, u: Vec3) -> Skull {
        let ajar = (Self::AJAR - head.gape).max(0.0);
        head.gape += ajar;
        let r = u.cross(f);
        let l = head.size;
        let w = head.wide;
        let at = |a: f32, b: f32, x: f32| o + (f * a + u * b + r * x) * l;
        let axes = Mat3::from_cols(r, u, f);
        let m = head.muzzle;
        let mut bone = vec![
            Part::ball(at(0.17, 0.075, 0.0), axes, Vec3::new(0.150 * w, 0.150, 0.215) * l, 0.0),
            // морда: от глазниц к носу, чуть сплющена с боков
            Part::cone(at(0.34, 0.050, 0.0), at(0.88, 0.012 + m * 0.15, 0.0), 0.125 * l, m * 0.66 * l, 0.10 * l).flat(r, 0.95 * w.powf(0.6)),
            Part::ball(at(0.90, m * 0.22, 0.0), axes, Vec3::new(m * 0.56 * w.sqrt(), m * 0.44, m * 0.50) * l, 0.09 * l),
        ];
        let hinge = at(0.10, -0.05, 0.0);
        let turned = |p: Vec3, by: f32| hinge + Quat::from_axis_angle(r, by) * (p - hinge);
        let turn = |p: Vec3| turned(p, head.gape);
        let half = |p: Vec3| turned(p, head.gape * 0.5);
        let j = head.jaw;
        let mut jaw = vec![
            Part::cone(turn(at(0.26, -0.105 - 0.05 * j, 0.0)), turn(at(0.80, -0.050 - 0.02 * j, 0.0)), (0.060 + 0.035 * j) * l, m * 0.40 * l, 0.0).flat(r, 1.10 * w.powf(0.6)),
        ];
        for s in [1.0f32, -1.0] {
            let x = s * w;
            // скула, жевательная мышца, ветвь челюсти
            bone.push(Part::cone(at(0.10, -0.015, 0.125 * x), at(0.50, 0.000, 0.080 * x), 0.048 * l, 0.030 * l, 0.07 * l));
            bone.push(Part::ball(at(0.12, -0.07, 0.105 * x), axes, Vec3::new(0.055, 0.115, 0.115) * l * (0.8 + 0.4 * j), 0.07 * l));
            bone.push(Part::cone(at(0.52, 0.055, 0.045 * x), at(0.86, 0.030 + m * 0.2, m * 0.32 * x), 0.040 * l, 0.022 * l, 0.05 * l));
            jaw.push(Part::cone(turn(at(0.12, -0.075, 0.105 * x)), turn(at(0.34, -0.115 - 0.05 * j, 0.060 * x)), 0.055 * l, 0.050 * l, 0.05 * l));
            // угол рта: щека тянется между челюстями
            jaw.push(Part::ball(half(at(0.29, -0.055, 0.080 * x)), axes, Vec3::new(0.026, 0.055 + 0.13 * head.gape, 0.10) * l, 0.05 * l));
        }
        let mut s = Skull { o, f, u, r, l, head, bone, jaw, hard: Hard::default(), low: 0, ajar, centre: o, reach: 0.0 };
        s.grow_teeth(&turn);
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for p in s.bone.iter().chain(&s.jaw) {
            lo = lo.min(p.centre - p.reach);
            hi = hi.max(p.centre + p.reach);
        }
        s.centre = (lo + hi) * 0.5;
        s.reach = s.bone.iter().chain(&s.jaw).map(|p| p.centre.distance(s.centre) + p.reach).fold(0.0, f32::max);
        s
    }

    fn at(&self, a: f32, b: f32, x: f32) -> Vec3 {
        self.o + (self.f * a + self.u * b + self.r * x) * self.l
    }

    /// Вокруг чего ходит нижняя челюсть.
    pub fn hinge(&self) -> Vec3 {
        self.at(0.10, -0.05, 0.0)
    }

    /// Насколько точка держится за нижнюю челюсть: углы рта посередине, затылок и горло стоят на месте.
    pub fn lower(&self, p: Vec3) -> f32 {
        let q = (p - self.o) / self.l;
        let (a, b, g) = (q.dot(self.f), q.dot(self.u), self.head.gape);
        smooth(0.05 * g, 0.95 * g, (-(b + 0.05)).atan2(a - 0.10)) * smooth(0.10, 0.30, a)
    }

    /// Ось черепа: от неё отсчитываются глаза, уши и всё, что на морде.
    pub fn axis(&self, a: f32) -> Vec3 {
        let a = a.clamp(0.04, 0.92);
        self.at(a, 0.075 * (1.0 - smooth(0.2, 0.8, a)) + self.head.muzzle * 0.12, 0.0)
    }

    pub fn along(&self, p: Vec3) -> f32 {
        ((p - self.o).dot(self.f) / self.l).clamp(0.04, 0.92)
    }

    fn grow_teeth(&mut self, turn: &dyn Fn(Vec3) -> Vec3) {
        let h = self.head;
        let mut hard = std::mem::take(&mut self.hard);
        let mut under = Hard::default();
        // второй набор спрятан под губой: его показывает шейдер, когда зверь скалится
        for (much, out, kind) in [(h.teeth, 0.76, 1.0), (if h.bare && h.gape > 0.12 { 1.25 } else { 0.0 }, 1.0, BARE)] {
            if much < 0.01 {
                continue;
            }
            let n = 11;
            for s in [1.0f32, -1.0] {
                for i in 0..n {
                    let t = i as f32 / (n - 1) as f32;
                    let a = 0.42 + 0.44 * t + 0.008 * ((i * 7 % 5) as f32 - 2.0);
                    // клыки ближе к носу, позади зубы мельчают; у саблезуба клык всего один и огромный
                    let fang = (-((t - 0.80) / 0.07).powi(2)).exp() * (1.0 + 2.2 * smooth(1.2, 1.9, much));
                    let len = much.min(1.25) * self.l * (0.040 + 0.040 * fang + 0.010 * (i % 2) as f32) * (0.65 + 0.35 * t);
                    let r = len * 0.19 / (1.0 + 0.5 * fang * smooth(1.2, 1.9, much)) + 0.0010;
                    let x = s * self.half_width(a, -0.002) * out;
                    let top = self.at(a, -0.018 - 0.030 * (1.0 - t), x);
                    hard.tube(&[top + self.u * r * 1.2, top - self.u * len * 0.45 + self.f * len * 0.05, top - self.u * len - self.f * len * 0.16], &[r, r * 0.74, 0.0005], self.f, 0.72, kind);
                    if h.gape > 0.12 {
                        let b = a - 0.022;
                        let low = turn(self.at(b, -0.056 - 0.03 * (1.0 - t), x * 0.84));
                        let up = (turn(self.at(b, 0.1, x * 0.84)) - low).normalize();
                        let len = (len * 0.85).min(0.07 * self.l);
                        under.tube(&[low - up * r * 1.2, low + up * len * 0.45 + self.f * len * 0.05, low + up * len - self.f * len * 0.14], &[r * 0.92, r * 0.68, 0.0005], self.f, 0.72, kind);
                    }
                }
            }
        }
        if h.gape > 0.12 {
            // язык лежит на нижней челюсти и приподнят к кончику
            let p = |a: f32, b: f32| turn(self.at(a, b, 0.0));
            let w = self.l * (h.muzzle / 0.112).clamp(0.8, 1.8);
            under.tube(&[p(0.24, -0.085), p(0.42, -0.062), p(0.58, -0.040), p(0.70, -0.030), p(0.77, -0.036)], &[0.050 * w, 0.048 * w, 0.040 * w, 0.028 * w, 0.004 * w], self.u, 0.36, 1.5);
        }
        self.low = hard.pos.len();
        hard.add(&under, false);
        self.hard = hard;
    }

    /// Полуширина морды на доле `a`, в долях черепа.
    fn half_width(&self, a: f32, b: f32) -> f32 {
        let (mut lo, mut hi) = (0.0, 0.5);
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

    pub fn dist(&self, p: Vec3) -> f32 {
        let l = self.l;
        let mut d = self.raw(p);
        let q = (p - self.o) / l;
        let (a, b, x) = (q.dot(self.f), q.dot(self.u), q.dot(self.r).abs());
        if d < 0.12 * l {
            // линия рта
            if self.head.gape < 0.12 {
                let line = -0.028 - 0.045 * (1.0 - smooth(0.25, 0.75, a)) + 0.012 * (a * 22.0).sin() * 0.3;
                let along = smooth(self.head.snout - 0.12, self.head.snout + 0.02, a);
                d += l * along * (0.020 * (-((b - line) / 0.011).powi(2)).exp() - 0.007 * (-((b - line - 0.024) / 0.016).powi(2)).exp());
            }
            // ноздри с ободком
            let m = self.head.muzzle;
            let n = Vec3::new(a - (0.90 + m * 0.40), b - m * 0.42, x - m * 0.30) / m;
            let r = Vec3::new(n.x * 1.3, n.y * 1.9 + n.x * 0.5, n.z * 1.5).length();
            d += l * m * (0.26 * (-(r / 0.17).powi(2)).exp() - 0.05 * (-((r - 0.36) / 0.13).powi(2)).exp());
        }
        d
    }

    pub fn face(&self, p: Vec3, n: Vec3) -> Face {
        let q = (p - self.o) / self.l;
        let (a, b) = (q.dot(self.f), q.dot(self.u));
        let m = self.head.muzzle;
        let nose = smooth(0.90 + m * 0.10, 0.90 + m * 0.34, a) * smooth(-0.12 * m, 0.12 * m, b);
        // внутренность пасти: поверхность между челюстями смотрит вверх или вниз
        let mut flesh = 0.0;
        if self.head.gape > 0.12 {
            let ang = (-(b + 0.05)).atan2(a - 0.10);
            let between = smooth(0.03, 0.09, ang) * smooth(self.head.gape + 0.05, self.head.gape - 0.03, ang);
            flesh = between * smooth(0.25, 0.32, a) * smooth(0.55, 0.25, n.dot(self.r).abs());
        }
        let lips = if self.head.gape < 0.12 {
            smooth(0.030, 0.008, (b + 0.028 + 0.045 * (1.0 - smooth(0.25, 0.75, a))).abs()) * smooth(self.head.snout - 0.08, self.head.snout + 0.06, a)
        } else {
            0.0
        };
        Face { f: a, u: b, bare: nose.max(lips * 0.9).max(flesh), wet: nose.max(flesh).max(lips * 0.5), flesh }
    }

    /// Направление шерсти: от носа назад.
    pub fn flow(&self, p: Vec3) -> Vec3 {
        let q = (p - self.o) / self.l;
        (-self.f - self.u * 0.35 * smooth(0.05, -0.1, q.dot(self.u)) + self.r * q.dot(self.r).signum() * 0.25).normalize()
    }
}
