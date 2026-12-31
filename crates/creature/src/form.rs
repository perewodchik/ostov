//! Простые объёмы, из которых складываются голова и конечности.
use glam::{Mat3, Vec3};

pub fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k.max(1e-6);
    a.min(b) - h * h * k * 0.25
}

pub fn smax(a: f32, b: f32, k: f32) -> f32 {
    -smin(-a, -b, k)
}

pub fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[derive(Clone, Copy, Debug)]
pub enum Form {
    /// Капсула с разными радиусами на концах.
    Cone { a: Vec3, b: Vec3, ra: f32, rb: f32 },
    /// Эллипсоид: `turn` переводит мир в его оси.
    Ball { c: Vec3, r: Vec3, turn: Mat3 },
}

#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub form: Form,
    /// Сплющенность: ось и доля.
    pub flat: Option<(Vec3, f32)>,
    /// Мягкость стыка с уже сложенными частями своей группы, м.
    pub k: f32,
    pub centre: Vec3,
    pub reach: f32,
}

impl Part {
    pub fn cone(a: Vec3, b: Vec3, ra: f32, rb: f32, k: f32) -> Part {
        Part { form: Form::Cone { a, b, ra, rb }, flat: None, k, centre: (a + b) * 0.5, reach: a.distance(b) * 0.5 + ra.max(rb) }
    }

    /// Эллипсоид с осями `x`, `y`, `z` и полуосями `r`.
    pub fn ball(c: Vec3, axes: Mat3, r: Vec3, k: f32) -> Part {
        // у эллипсоида тоньше листа расстояние вдоль него почти ноль и за полметра: мышца смятой ноги рвала бы кожу
        let r = r.max(Vec3::splat(0.12 * r.max_element()));
        Part { form: Form::Ball { c, r, turn: axes.transpose() }, flat: None, k, centre: c, reach: r.max_element() }
    }

    pub fn flat(mut self, axis: Vec3, by: f32) -> Part {
        self.flat = Some((axis.normalize(), by));
        self.reach *= by.max(1.0);
        self
    }

    /// Насколько быстро может меняться [`Part::dist`]: у сплющенных круче единицы.
    pub fn slope(&self) -> f32 {
        self.flat.map_or(1.15, |f| 1.15 / f.1.min(1.0).sqrt())
    }

    pub fn dist(&self, p: Vec3) -> f32 {
        let (p, scale) = match self.flat {
            Some((n, f)) => (p + n * ((p - self.centre).dot(n) * (1.0 / f - 1.0)), f.min(1.0).sqrt()),
            None => (p, 1.0),
        };
        scale
            * match self.form {
                Form::Cone { a, b, ra, rb } => round_cone(p, a, b, ra, rb),
                Form::Ball { c, r, turn } => {
                    let q = turn * (p - c);
                    let (k0, k1) = ((q / r).length(), (q / (r * r)).length());
                    if k1 < 1e-6 { -r.min_element() } else { k0 * (k0 - 1.0) / k1 }
                }
            }
    }
}

fn round_cone(p: Vec3, a: Vec3, b: Vec3, r1: f32, r2: f32) -> f32 {
    let ba = b - a;
    let l2 = ba.length_squared().max(1e-8);
    let rr = r1 - r2;
    let a2 = l2 - rr * rr;
    let pa = p - a;
    if a2 <= 1e-8 {
        return (pa.length() - r1).min((p - b).length() - r2);
    }
    let il2 = 1.0 / l2;
    let y = pa.dot(ba);
    let z = y - l2;
    let x2 = (pa * l2 - ba * y).length_squared();
    let y2 = y * y * l2;
    let z2 = z * z * l2;
    let k = rr.signum() * rr * rr * x2;
    if z.signum() * a2 * z2 > k {
        (x2 + z2).sqrt() * il2 - r2
    } else if y.signum() * a2 * y2 < k {
        (x2 + y2).sqrt() * il2 - r1
    } else {
        ((x2 * a2 * il2).sqrt() + y * rr) * il2 - r1
    }
}

/// Колено между двумя точками: косточки `l1` и `l2`, сгиб в сторону `hint`.
pub fn knee(from: Vec3, to: Vec3, l1: f32, l2: f32, hint: Vec3) -> Vec3 {
    let d = to - from;
    let l = d.length().clamp((l1 - l2).abs() + 1e-4, l1 + l2 - 1e-4);
    let n = d.normalize_or(Vec3::NEG_Y);
    let a = (l1 * l1 - l2 * l2 + l * l) / (2.0 * l);
    let h = (l1 * l1 - a * a).max(0.0).sqrt();
    from + n * a + (hint - n * hint.dot(n)).normalize_or(Vec3::Z) * h
}

/// Твёрдая деталь: рог, коготь, зуб, шип. Труба вдоль ломаной с заострением.
#[derive(Default, Clone)]
pub struct Hard {
    pub pos: Vec<Vec3>,
    pub normal: Vec<Vec3>,
    pub index: Vec<u32>,
    /// x: вдоль детали 0..1, y: вокруг 0..1.
    pub uv: Vec<[f32; 2]>,
    /// 0 рог и коготь, 1 зуб, 1,5 язык, 2 гребень из кожи, 3 клюв.
    pub kind: Vec<f32>,
    /// Своё случайное число у каждой детали: оттенок и узор.
    pub seed: Vec<f32>,
}

impl Hard {
    /// `squash` сплющивает поперёк `side`. Радиусы заданы в узлах ломаной.
    pub fn tube(&mut self, path: &[Vec3], radii: &[f32], side: Vec3, squash: f32, kind: f32) {
        const SIDES: usize = 12;
        const STEPS: usize = 6;
        let n = path.len() - 1;
        let at = |t: f32| -> (Vec3, f32) {
            let x = (t * n as f32).min(n as f32 - 1e-4);
            let (i, f) = (x as usize, x.fract());
            let g = |k: i32| path[k.clamp(0, n as i32) as usize];
            let (a, b, c, d) = (g(i as i32 - 1), g(i as i32), g(i as i32 + 1), g(i as i32 + 2));
            let p = 0.5 * (2.0 * b + (c - a) * f + (2.0 * a - 5.0 * b + 4.0 * c - d) * f * f + (3.0 * b - a - 3.0 * c + d) * f * f * f);
            (p, radii[i] + (radii[i + 1] - radii[i]) * f)
        };
        let base = self.pos.len() as u32;
        let q = path[0] * 37.0;
        let seed = ((q.x.abs() * 12.9 + q.y * 78.2 + q.z * 37.7).sin() * 43758.5).fract().abs();
        let rows = n * STEPS;
        for j in 0..=rows {
            let t = j as f32 / rows as f32;
            let (c, r) = at(t);
            let d = (at((t + 0.02).min(1.0)).0 - at((t - 0.02).max(0.0)).0).normalize_or(Vec3::Y);
            let x = (side - d * side.dot(d)).normalize_or(d.any_orthonormal_vector());
            let y = d.cross(x);
            for i in 0..=SIDES {
                let a = i as f32 / SIDES as f32 * std::f32::consts::TAU;
                let o = x * (a.cos() * squash) + y * a.sin();
                self.pos.push(c + o * r);
                self.normal.push((x * (a.cos() / squash.max(0.05)) + y * a.sin()).normalize());
                self.uv.push([t, i as f32 / SIDES as f32]);
                self.kind.push(kind);
                self.seed.push(seed);
            }
        }
        let w = SIDES as u32 + 1;
        for j in 0..rows as u32 {
            for i in 0..SIDES as u32 {
                let q = base + i + j * w;
                self.index.extend([q, q + w, q + 1, q + 1, q + w, q + w + 1]);
            }
        }
    }
}
