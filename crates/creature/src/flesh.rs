//! Объём тела: сечения вдоль позвоночника плюс кости и мышцы под кожей.
use crate::form::smooth;
use crate::genome::{Genome, Node};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::f32::consts::{PI, TAU};

const PER_SEGMENT: usize = 6;

/// Одно сечение: центр и касательная в плоскости симметрии, полуоси, место вдоль тела.
#[derive(Clone, Copy, Debug)]
struct Ring {
    at: Vec2,
    dir: Vec2,
    size: Vec2,
    s: f32,
}

/// Мышца, кость или складка: мазок по поверхности от точки к точке.
/// Точка = (место вдоль тела в метрах, угол от хребта к животу).
#[derive(Clone, Copy)]
struct Stroke {
    a: Vec2,
    b: Vec2,
    /// Радиус тела, в котором меряются расстояния вдоль.
    unit: f32,
    width: f32,
    height: f32,
}

/// Место на коже: номер позвонка с дробной частью и направление от хребта.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub node: f32,
    /// +1 спина, 0 бок, -1 живот.
    pub up: f32,
    pub pos: Vec3,
    pub normal: Vec3,
}

pub struct Flesh {
    rings: Vec<Ring>,
    strokes: Vec<Stroke>,
    /// Место вдоль тела для каждого позвонка.
    marks: Vec<f32>,
    chest: f32,
    hip: f32,
    rib_end: f32,
    rib_step: f32,
    lean: f32,
    fat: f32,
    floor: f32,
    /// Самый большой промежуток между кольцами.
    gap: f32,
    /// Самый мягкий стык с тем, что на тело налепили, м.
    pub(crate) soft: f32,
}

/// Наклоны монотонной кривой: толщина не «выстреливает» между узлами.
fn monotone(x: &[f32], y: &[f32]) -> Vec<f32> {
    let n = x.len();
    let d: Vec<f32> = (0..n - 1).map(|i| (y[i + 1] - y[i]) / (x[i + 1] - x[i])).collect();
    (0..n)
        .map(|i| match i {
            0 => d[0],
            i if i == n - 1 => d[n - 2],
            i if d[i - 1] * d[i] <= 0.0 => 0.0,
            i => 2.0 * d[i - 1] * d[i] / (d[i - 1] + d[i]),
        })
        .collect()
}

/// Интеграл колокола, точность около 0,0005.
fn erf(x: f32) -> f32 {
    let a = x.abs();
    let d = 1.0 + a * (0.278_393 + a * (0.230_389 + a * (0.000_972 + a * 0.078_108)));
    (1.0 - 1.0 / d.powi(4)).copysign(x)
}

fn hermite(y0: f32, y1: f32, m0: f32, m1: f32, h: f32, t: f32) -> f32 {
    let (t2, t3) = (t * t, t * t * t);
    (2.0 * t3 - 3.0 * t2 + 1.0) * y0 + (t3 - 2.0 * t2 + t) * h * m0 + (3.0 * t2 - 2.0 * t3) * y1 + (t3 - t2) * h * m1
}

/// Гладкая ось тела и его толщина: кривая через позвонки, на которой держится всё остальное.
pub(crate) struct Curve {
    /// Место вдоль тела для каждого позвонка, м.
    pub marks: Vec<f32>,
    at: [Vec<f32>; 2],
    way: [Vec<f32>; 2],
    size: [Vec<f32>; 2],
    grow: [Vec<f32>; 2],
}

impl Curve {
    pub fn new(g: &Genome) -> Curve {
        let n = g.nodes.len();
        let centre = |q: &Node| q.at + Vec2::Y * q.sag;
        let mut marks = vec![0.0];
        for w in g.nodes.windows(2) {
            marks.push(marks.last().unwrap() + centre(&w[0]).distance(centre(&w[1])).max(1e-3));
        }
        let col = |f: &dyn Fn(&Node) -> f32| g.nodes.iter().map(f).collect::<Vec<f32>>();
        let (px, py) = (col(&|q| centre(q).x), col(&|q| centre(q).y));
        let (w, h) = (col(&|q| q.half_w), col(&|q| q.half_h));
        // Касательные позвоночника взвешены по длине отрезков (неравномерный Катмулл-Ром).
        let slope = |y: &[f32]| -> Vec<f32> {
            (0..n)
                .map(|i| {
                    let (a, b) = (i.saturating_sub(1), (i + 1).min(n - 1));
                    if a == i || b == i {
                        return (y[b] - y[a]) / (marks[b] - marks[a]);
                    }
                    let (l, r) = (marks[i] - marks[a], marks[b] - marks[i]);
                    ((y[i] - y[a]) / l * r + (y[b] - y[i]) / r * l) / (l + r)
                })
                .collect()
        };
        let way = [slope(&px), slope(&py)];
        let grow = [monotone(&marks, &w), monotone(&marks, &h)];
        Curve { at: [px, py], way, size: [w, h], grow, marks }
    }

    /// Центр сечения и его полуоси за позвонком `i` на доле `t` пути к следующему.
    pub fn at(&self, i: usize, t: f32) -> (Vec2, Vec2) {
        let l = self.marks[i + 1] - self.marks[i];
        let f = |y: &[f32], m: &[f32]| hermite(y[i], y[i + 1], m[i], m[i + 1], l, t);
        let both = |y: &[Vec<f32>; 2], m: &[Vec<f32>; 2]| Vec2::new(f(&y[0], &m[0]), f(&y[1], &m[1]));
        (both(&self.at, &self.way), both(&self.size, &self.grow))
    }
}

impl Flesh {
    /// `cell` = шаг будущей сетки: тоньше двух ячеек тело не бывает, иначе в нём появятся дыры.
    pub fn new(g: &Genome, cell: f32) -> Flesh {
        let n = g.nodes.len();
        let curve = Curve::new(g);
        let mut rings = Vec::with_capacity((n - 1) * PER_SEGMENT + 1);
        for i in 0..n - 1 {
            let l = curve.marks[i + 1] - curve.marks[i];
            for k in 0..PER_SEGMENT + usize::from(i == n - 2) {
                let t = k as f32 / PER_SEGMENT as f32;
                let (at, size) = curve.at(i, t);
                rings.push(Ring {
                    at,
                    dir: Vec2::ZERO,
                    size: size.max(Vec2::splat(cell * 1.4)),
                    s: curve.marks[i] + l * t,
                });
            }
        }
        let last = rings.len() - 1;
        for i in 0..=last {
            let (a, b) = (rings[i.saturating_sub(1)].at, rings[(i + 1).min(last)].at);
            rings[i].dir = (b - a).normalize_or(Vec2::NEG_X);
        }
        // Сечения поворачиваются постепенно, за длину порядка толщины тела:
        // иначе у толстой шеи на крутом сгибе соседние сечения пересекались бы.
        let blur = |f: &dyn Fn(usize) -> Vec2, reach: f32| -> Vec<Vec2> {
            (0..=last)
                .map(|i| {
                    let w = (rings[i].size.max_element() * reach).max(1e-3);
                    let (mut sum, mut all) = (Vec2::ZERO, 0.0);
                    for k in 0..=last {
                        let q = 1.0 - ((rings[k].s - rings[i].s) / w).powi(2);
                        if q > 0.0 {
                            sum += f(k) * q * q;
                            all += q * q;
                        }
                    }
                    sum / all
                })
                .collect()
        };
        let dirs = blur(&|k| rings[k].dir, 1.5);
        for i in 0..=last {
            rings[i].dir = dirs[i].normalize_or(rings[i].dir);
        }

        let marks = curve.marks;
        let (chest, hip) = (marks[g.chest as usize], marks[g.hip as usize]);
        let lean = 1.0 - smooth(0.0, 0.45, g.tone);
        let fat = smooth(0.55, 1.0, g.tone);
        let gap = rings.windows(2).map(|w| w[1].s - w[0].s).fold(0.0, f32::max) * 1.5;
        let mut f = Flesh {
            gap,
            soft: 0.0,
            rings,
            strokes: vec![],
            marks,
            chest,
            hip,
            rib_end: chest + (hip - chest) * 0.72,
            rib_step: ((hip - chest) * 0.72 / 7.0).max(cell * 5.0),
            lean,
            fat,
            floor: cell * 1.4,
        };
        f.strokes = f.muscles(1.0 - ((g.tone - 0.45).abs() / 0.7).min(1.0));
        f
    }

    /// Мышцы и кости четвероногого, растянутые под плечи и таз этого тела.
    fn muscles(&self, m: f32) -> Vec<Stroke> {
        let end = self.rings.last().unwrap().s;
        let r_at = |s: f32| {
            let r = self.rings.iter().min_by(|a, b| (a.s - s).abs().total_cmp(&(b.s - s).abs())).unwrap();
            (r.size.x * r.size.y).sqrt()
        };
        let (c, h) = (self.chest, self.hip);
        let (rc, rh) = (r_at(c), r_at(h));
        let (span, neck, tail) = (h - c, c, end - h);
        let (lean, soft) = (self.lean, 1.0 - 0.75 * self.fat);
        let v = Vec2::new;
        let mut out = vec![];
        let mut add = |a: Vec2, b: Vec2, unit: f32, width: f32, height: f32| {
            out.push(Stroke { a, b, unit, width, height: height * unit });
        };
        // плечевой пояс
        add(v(c + 0.30 * rc, 0.42), v(c - 0.25 * rc, 1.35), rc, 0.34, (0.05 + 0.06 * lean) * soft);
        add(v(c - 0.05 * rc, 1.25), v(c - 0.22 * rc, 1.95), rc, 0.66, 0.10 + 0.10 * m);
        add(v(c - 0.45 * rc, 2.50), v(c + 0.45 * rc, 2.80), rc, 0.50, 0.05 + 0.06 * m);
        // шея
        add(v(c + 0.15 * rc, 0.45), v(c - 0.62 * neck, 0.50), rc, 0.62, 0.03 + 0.05 * m);
        add(v(c - 0.40 * rc, 2.30), v(c - 0.80 * neck, 1.25), rc, 0.50, 0.03 + 0.05 * m);
        // спина и бок
        add(v(c + 0.20 * rc, 1.55), v(c + 0.75 * span, 0.65), rc, 0.60, 0.02 + 0.05 * m);
        add(v(c, 0.36), v(h, 0.36), rc.min(rh), 0.26, 0.025 + 0.05 * m);
        add(v(c + 0.45 * span, 2.05), v(h - 0.10 * rh, 1.65), rh, 0.42, 0.02 + 0.03 * m);
        // таз и корень хвоста
        add(v(h - 0.50 * rh, 0.42), v(h - 0.12 * rh, 0.98), rh, 0.22, 0.09 * lean * soft);
        add(v(h - 0.25 * rh, 0.65), v(h + 0.50 * rh, 1.25), rh, 0.60, 0.07 + 0.09 * m);
        add(v(h - 0.05 * rh, 1.45), v(h + 0.10 * rh, 2.00), rh, 0.72, 0.10 + 0.11 * m);
        add(v(h + 0.35 * rh, 0.95), v(h + 0.50 * tail, 1.20), rh, 0.42, 0.02 + 0.04 * m);
        out
    }

    /// Насколько кожа приподнята над гладким сечением, м.
    fn relief(&self, s: f32, angle: f32, radius: f32) -> f32 {
        let p = Vec2::new(s, angle);
        let mut up = 0.0;
        for k in &self.strokes {
            let scale = Vec2::new(1.0 / k.unit, 1.0);
            let (a, q) = ((k.b - k.a) * scale, (p - k.a) * scale);
            let t = (q.dot(a) / a.length_squared().max(1e-6)).clamp(0.0, 1.0);
            let d = (q - a * t).length_squared() / (k.width * k.width);
            if d < 1.0 {
                // концы мышцы сходят в сухожилие
                up += k.height * (1.0 - d) * (1.0 - d) * (1.0 - 0.45 * (2.0 * t - 1.0).powi(2));
            }
        }
        let inside = |a: f32, b: f32, f: f32| smooth(a - f, a + f, s) * (1.0 - smooth(b - f, b + f, s));
        if self.lean > 0.0 {
            let trunk = inside(self.chest + 0.4 * self.rib_step, self.rib_end, self.rib_step);
            let side = smooth(0.70, 1.05, angle) * (1.0 - smooth(1.9, 2.5, angle));
            let wave = 0.5 + 0.5 * (TAU * (s - 0.35 * radius * angle) / self.rib_step).cos();
            up += self.lean * trunk * side * (wave - 0.5) * (0.055 * radius).min(0.16 * self.rib_step);
            let ridge = (-(angle / 0.17).powi(2)).exp();
            let bump = 0.6 + 0.4 * (TAU * s / self.rib_step).cos();
            let along = smooth(0.0, self.chest * 0.6, s);
            up += self.lean * ridge * bump * along * 0.055 * radius;
        }
        if self.fat > 0.0 {
            let neck = inside(self.chest * 0.35, self.chest * 0.85, self.chest * 0.18);
            let fold = 0.5 + 0.5 * (TAU * (s + 0.25 * radius * angle) / (0.62 * radius)).cos();
            up += self.fat * neck * smooth(0.9, 1.8, angle) * fold.powi(2) * 0.055 * radius;
            up += self.fat * 0.06 * radius;
        }
        // у тонкого хвоста рельефа меньше, чем шаг сетки: там он только шумит
        up * smooth(self.floor, self.floor * 4.0, radius)
    }

    /// Поле расстояний: минус внутри, плюс снаружи.
    pub fn field(&self, p: Vec3) -> f32 {
        self.field_on(p, 0, self.rings.len() - 1).0
    }

    /// Поле только по кольцам `from..=to`; вторым числом место вдоль тела.
    ///
    /// Тело это свёртка: каждый кусочек позвоночника размазан колоколом по своему сечению,
    /// и кожа проходит там, где сумма равна сумме для ровной трубы. Поэтому на любом сгибе
    /// поверхность остаётся гладкой: внутренний угол заплывает мясом, а не режет сам себя.
    pub(crate) fn field_on(&self, p: Vec3, from: usize, to: usize) -> (f32, f32) {
        const SHARP: f32 = 2.2;
        let q = p.zy();
        let mut part = [(0.0f32, 0.0f32, 0u32, 0.0f32); 16 * PER_SEGMENT];
        let mut count = 0;
        let mut least = f32::MAX;
        let mut prev = (f32::MAX, 1.0);
        for i in from..=to {
            let b = &self.rings[i];
            let ahead = (q - b.at).dot(b.dir);
            let past = erf(ahead / (b.size.x * b.size.y).sqrt() * SHARP.sqrt());
            if i > from {
                let a = &self.rings[i - 1];
                let w = prev.1 - past;
                if w > 1e-5 {
                    let gap: f32 = prev.0 - ahead;
                    let t = if gap > 1e-9 { (prev.0 / gap).clamp(0.0, 1.0) } else { 0.5 };
                    let size = a.size.lerp(b.size, t);
                    let n = (q - a.at.lerp(b.at, t)).dot(-a.dir.lerp(b.dir, t).perp());
                    let e2 = (p.x / size.x).powi(2) + (n / size.y).powi(2);
                    part[count] = (w * 0.5, e2, i as u32, t);
                    count += 1;
                    least = least.min(e2);
                }
            }
            prev = (ahead, past);
        }
        let (mut sum, mut s, mut c, mut dir, mut size) = (1e-12f32, 0.0, Vec2::ZERO, Vec2::ZERO, Vec2::ZERO);
        for (w, e2, i, t) in &part[..count] {
            let w = w * (-SHARP * (e2 - least)).exp();
            let (a, b) = (&self.rings[*i as usize - 1], &self.rings[*i as usize]);
            sum += w;
            s += w * (a.s + (b.s - a.s) * t);
            c += w * a.at.lerp(b.at, *t);
            dir += w * a.dir.lerp(b.dir, *t);
            size += w * a.size.lerp(b.size, *t);
        }
        if sum < 1e-9 {
            // далеко за концом тела: хватит расстояния до ближайшего кольца
            let far = |r: &Ring| (Vec3::new(0.0, r.at.y, r.at.x) - p).length() - r.size.min_element();
            let k = self.rings[from..=to].iter().min_by(|a, b| far(a).total_cmp(&far(b))).unwrap();
            return (far(k).max(1e-3), k.s);
        }
        let k = 1.0 / sum;
        let (s, c, size) = (s * k, c * k, size * k);
        let e = (least - sum.ln() / SHARP).max(0.0).sqrt();
        let n = (q - c).dot(-dir.normalize_or(Vec2::NEG_X).perp());
        let radius = (size.x * size.y).sqrt();
        // грудь сужается к грудине, рыхлое тело обвисает книзу
        let trunk = smooth(self.chest * 0.6, self.chest, s) * (1.0 - smooth(self.hip, self.hip + 2.0 * size.x, s));
        let v = (n / size.y).clamp(-1.0, 1.0);
        let round = (p.x / size.x).powi(2) / e.powi(2).max(1e-3);
        let e = e * (1.0 - trunk * (0.12 - 0.26 * self.fat) * v * round.min(1.0));
        let d = if e < 0.35 {
            (e - 1.0) * size.min_element()
        } else {
            let out = Vec3::new(p.x, q.y - c.y, q.x - c.x).length().max(size.min_element() * e * 0.5);
            out * (1.0 - 1.0 / e)
        };
        if d.abs() > radius * 0.6 {
            return (d, s);
        }
        let angle = (p.x.abs() / size.x).atan2(n / size.y);
        // вдали от кожи рельеф сходит на нет, иначе на бедре остаётся зазубрина
        (d - self.relief(s, angle.clamp(0.0, PI), radius) * smooth(0.6, 0.35, d.abs() / radius), s)
    }

    /// Ближе этого кожи туловища точно нет, м.
    pub(crate) fn at_least(&self, p: Vec3) -> f32 {
        self.rings.iter().map(|k| Vec3::new(p.x, p.y - k.at.y, p.z - k.at.x).length() - k.size.max_element()).fold(f32::MAX, f32::min).max(1e-4)
    }

    /// Кольца, которые могут достать до шара; `None`, если поверхности там точно нет.
    pub(crate) fn reach(&self, c: Vec3, r: f32) -> Option<(usize, usize)> {
        self.pick(c, r, 0, self.rings.len() - 1)
    }

    /// Может ли кожа туловища вместе с мягким стыком зайти в шар.
    pub(crate) fn touches(&self, c: Vec3, r: f32, soft: f32) -> bool {
        self.rings.iter().any(|k| Vec3::new(c.x, c.y - k.at.y, c.z - k.at.x).length_squared() < (r + k.size.max_element() * 1.35 + soft + self.gap).powi(2))
    }

    /// То же для одной точки внутри уже найденного участка.
    pub(crate) fn reach_within(&self, p: Vec3, wide: (usize, usize)) -> Option<(usize, usize)> {
        self.pick(p, 0.0, wide.0, wide.1)
    }

    fn pick(&self, c: Vec3, r: f32, from: usize, to: usize) -> Option<(usize, usize)> {
        let near = |k: &Ring| {
            let d = Vec3::new(c.x, c.y - k.at.y, c.z - k.at.x).length_squared();
            // дальше 2,6 толщины вклад сечения меньше стотысячной доли
            // но мягкий стык ноги с тонким хвостом достаёт дальше
            d < (r + (k.size.max_element() * 2.6).max(k.size.max_element() + self.soft) + self.gap).powi(2)
        };
        let part = &self.rings[from..=to];
        let a = from + part.iter().position(near)?;
        let b = from + part.iter().rposition(near)?;
        Some((a.saturating_sub(1), (b + 1).min(self.rings.len() - 1)))
    }

    pub fn normal(&self, p: Vec3, e: f32) -> Vec3 {
        let f = |d: Vec3| self.field(p + d * e) - self.field(p - d * e);
        Vec3::new(f(Vec3::X), f(Vec3::Y), f(Vec3::Z)).normalize_or(Vec3::Y)
    }

    pub fn bounds(&self) -> (Vec3, Vec3) {
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        for r in &self.rings {
            let (c, e) = (Vec3::new(0.0, r.at.y, r.at.x), Vec3::splat(r.size.max_element() * 1.5));
            lo = lo.min(c - e);
            hi = hi.max(c + e);
        }
        (lo, hi)
    }

    /// Куда попал луч: нужно, чтобы хватать тело мышью.
    pub fn hit(&self, from: Vec3, dir: Vec3) -> Option<Spot> {
        let dir = dir.normalize_or_zero();
        let mut t = 0.0;
        for _ in 0..160 {
            let p = from + dir * t;
            let (d, s) = self.field_on(p, 0, self.rings.len() - 1);
            if d < 0.002 {
                let k = self.rings.iter().min_by(|a, b| (a.s - s).abs().total_cmp(&(b.s - s).abs()))?;
                let n = (p.zy() - k.at).dot(-k.dir.perp()) / k.size.y;
                let up = n / Vec2::new(p.x / k.size.x, n).length().max(1e-4);
                return Some(Spot { node: self.node_at(s), up, pos: p, normal: self.normal(p, 0.004) });
            }
            t += (d * 0.7).max(0.001);
            if t > 40.0 {
                break;
            }
        }
        None
    }

    pub fn node_at(&self, s: f32) -> f32 {
        let i = self.marks.partition_point(|m| *m <= s).clamp(1, self.marks.len() - 1);
        i as f32 - 1.0 + ((s - self.marks[i - 1]) / (self.marks[i] - self.marks[i - 1])).clamp(0.0, 1.0)
    }

    fn ring(&self, s: f32) -> Ring {
        let i = self.rings.partition_point(|r| r.s <= s).clamp(1, self.rings.len() - 1);
        let (a, b) = (&self.rings[i - 1], &self.rings[i]);
        let t = ((s - a.s) / (b.s - a.s)).clamp(0.0, 1.0);
        Ring { at: a.at.lerp(b.at, t), dir: a.dir.lerp(b.dir, t).normalize_or(a.dir), size: a.size.lerp(b.size, t), s }
    }

    /// Место вдоль тела для позвонка с дробью.
    pub fn mark(&self, node: f32) -> f32 {
        let i = (node.max(0.0) as usize).min(self.marks.len() - 2);
        self.marks[i] + (self.marks[i + 1] - self.marks[i]) * (node - i as f32).clamp(0.0, 1.0)
    }

    pub fn section_at(&self, node: f32) -> (Vec3, Vec2) {
        let r = self.ring(self.mark(node));
        (Vec3::new(0.0, r.at.y, r.at.x), r.size)
    }

    /// Середина сечения, направление к хвосту, полуоси.
    pub fn frame(&self, s: f32) -> (Vec3, Vec3, Vec2) {
        let r = self.ring(s);
        (Vec3::new(0.0, r.at.y, r.at.x), Vec3::new(0.0, r.dir.y, r.dir.x), r.size)
    }

    /// Точка на хребте, вверх и к хвосту.
    pub fn ridge(&self, s: f32) -> (Vec3, Vec3, Vec3) {
        let (c, back, size) = self.frame(s);
        let up = Vec3::new(0.0, -back.z, back.y);
        (c + up * size.y, up, back)
    }

    /// Место вдоль тела, к которому точка ближе всего.
    pub fn nearest(&self, p: Vec3) -> f32 {
        self.field_on(p, 0, self.rings.len() - 1).1
    }

    /// То же, но по одной оси, без поля: для мелочи вроде шипов хватает, а считается в сотню раз быстрее.
    pub fn beside(&self, p: Vec3) -> f32 {
        let q = p.zy();
        let mut best = (f32::MAX, 0.0);
        for w in self.rings.windows(2) {
            let d = w[1].at - w[0].at;
            let t = ((q - w[0].at).dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0);
            let far = q.distance_squared(w[0].at + d * t);
            if far < best.0 {
                best = (far, w[0].s + (w[1].s - w[0].s) * t);
            }
        }
        best.1
    }

    pub fn end(&self) -> f32 {
        self.rings[self.rings.len() - 1].s
    }

    pub fn last_node(&self) -> f32 {
        self.marks.len() as f32 - 1.0
    }

    pub fn chest_at(&self) -> f32 {
        self.chest
    }

    pub fn hip_at(&self) -> f32 {
        self.hip
    }
}
