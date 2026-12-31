//! Туши и старые кости. Череп у каждого вида свой: по нему узнаёшь, чей он.
use super::clay::{carve, cast, egg, join, stick};
use super::*;
use crate::kinds::*;

fn ivory() -> Vec3 {
    rgb(184.0, 172.0, 148.0)
}

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Череп зверя с мордой, длина равна единице: затылок в -0,5, нос в +0,5.
struct Skull {
    /// Мозговая коробка: полуширина, полувысота.
    brain: [f32; 2],
    /// Морда: полуширина у глаз и у носа, полувысота там же.
    snout: [f32; 4],
    /// Глазница: вбок, вверх, вперёд и радиус.
    eye: [f32; 4],
    /// Скулы: насколько вбок.
    cheek: f32,
    /// Гребень на темени.
    crest: f32,
    /// Ноздря: радиус.
    nose: f32,
    /// Выгиб морды вниз к носу.
    dip: f32,
}

impl Skull {
    fn field(&self, p: Vec3) -> f32 {
        let q = v(p.x.abs(), p.y, p.z);
        let [bw, bh] = self.brain;
        let mut d = egg(q, v(0.0, 0.05, -0.27), v(bw, bh, 0.24));
        // морда: сплюснутый конус от глаз к носу
        let t = ((q.z + 0.12) / 0.60).clamp(0.0, 1.0);
        let (w, h) = (lerp(self.snout[0], self.snout[1], t.powf(0.85)), lerp(self.snout[2], self.snout[3], t));
        let mid = v(0.0, 0.015 - self.dip * t * t, -0.12 + 0.60 * t);
        let e = (q - mid) / v(w, h, (w + h) * 0.5);
        d = join(d, (e.length() - 1.0) * w.min(h), 0.10);
        // нёбо плоское, вдоль края зубной валик
        let under = -0.055 - self.dip * t * t;
        d = carve(d, q.y - under, 0.03);
        let rim = stick(q, v(self.snout[0] * 0.86, under + 0.012, 0.02), v(self.snout[1] * 0.80, under + 0.012, 0.43), 0.026, 0.022);
        d = join(d, rim, 0.035);
        // скуловая дуга: между ней и виском просвет
        let c = self.cheek;
        let arch = stick(q, v(self.snout[0] * 0.95, -0.030, 0.06), v(c, -0.020, -0.07), 0.030, 0.021).min(stick(q, v(c, -0.020, -0.07), v(bw * 0.90, 0.005, -0.27), 0.021, 0.028));
        d = join(d, arch, 0.030);
        // надбровье и гребень
        let [ex, ey, ez, er] = self.eye;
        // у глазастого вместо брови кольцо вокруг всей глазницы
        let huge = er > 0.12;
        d = if huge { d } else { join(d, stick(q, v(ex * 0.72, ey + er * 0.95, ez + er * 0.8), v(ex * 1.05, ey + er * 0.80, ez - er * 0.9), 0.022, 0.026), 0.045) };
        if self.crest > 0.0 {
            d = join(d, egg(q, v(0.0, 0.05 + bh * 0.80, -0.30), v(0.020, self.crest + bh * 0.25, 0.20)), 0.05);
        }
        d = carve(d, egg(q, v(ex, ey, ez), v(er, er, er * 1.08)), 0.018);
        if huge {
            let e = q - v(ex * 0.90, ey, ez);
            let ring = glam::Vec2::new(glam::Vec2::new(e.y, e.z).length() - er * 0.94, e.x + 0.35 * e.y.max(0.0) + 0.25 * e.z.max(0.0)).length() - 0.026;
            d = join(d, ring, 0.055);
        }
        // за глазницей височная яма
        d = carve(d, egg(q, v(bw * 1.12, 0.045, -0.13), v(bw * 0.52, bh * 0.62, 0.10)), 0.030);
        // ноздри: одна ямка сердечком
        let n = self.nose;
        let tip = 0.015 - self.dip + self.snout[3] * 0.72;
        d = carve(d, egg(q, v(n * 0.40, tip, 0.455), v(n * 0.62, n * 0.72, n * 1.9)), 0.012);
        d + 0.007 * lump(p, 9.0, 31) + 0.004 * lump(p, 26.0, 33)
    }
}

/// Зуб или клык: чуть загнутый конус.
fn tooth(s: &mut Shape, root: Vec3, dir: Vec3, back: Vec3, len: f32, r: f32, rough: bool) {
    let n = if rough { 2 } else { 6 };
    let path: Vec<Vec3> = (0..=n).map(|k| {
        let t = k as f32 / n as f32;
        root + dir * len * t + back * len * 0.28 * t * t
    }).collect();
    let tone = |t: f32, _: f32| rgb(196.0, 166.0, 116.0).lerp(rgb(240.0, 230.0, 206.0), t);
    s.tube(&path, |t| r * (1.0 - t.powf(1.7) * 0.97), if rough { 3 } else { 6 }, stuff::TOOTH, 0.5, tone, true);
}

/// Длинная кость с суставами на концах.
fn shank(s: &mut Shape, a: Vec3, b: Vec3, r: f32, rough: bool, seed: f32) {
    let bow = (b - a).cross(Vec3::Y).normalize_or(Vec3::X) * a.distance(b) * 0.05;
    let n = if rough { 2 } else { 10 };
    let path: Vec<Vec3> = (0..=n).map(|k| {
        let t = k as f32 / n as f32;
        a.lerp(b, t) + bow * (t * PI).sin()
    }).collect();
    let swell = move |t: f32| r * (0.72 + 1.15 * (-(t / 0.10).powi(2)).exp() + 0.95 * (-((1.0 - t) / 0.09).powi(2)).exp());
    s.tube(&path, swell, if rough { 4 } else { 8 }, stuff::BONE, seed, |t, a| ivory() * (0.92 + 0.08 * (a * TAU).cos()) * (1.0 - 0.18 * (-(t / 0.05).powi(2)).exp()), true);
    if !rough {
        let d = (b - a).normalize();
        for (p, s0) in [(a, -1.0f32), (b, 1.0)] {
            for k in [-1.0f32, 1.0] {
                s.ball(p + d * s0 * r * 0.2 + bow.normalize() * k * r * 0.95, Quat::IDENTITY, Vec3::splat(r * 1.15), 8, 5, stuff::BONE, seed, |_| ivory() * 0.95);
            }
        }
    }
}

/// Позвонок: тело, отросток вверх и два вбок.
fn vertebra(s: &mut Shape, at: Vec3, along: Vec3, up: Vec3, r: f32, spine: f32, rough: bool) {
    let side = along.cross(up).normalize();
    let q = Quat::from_mat3(&glam::Mat3::from_cols(side, up, along)).normalize();
    if rough {
        s.ball(at, q, v(r * 0.9, r * 1.1, r * 1.1), 4, 2, stuff::BONE, 0.4, |_| ivory());
        return;
    }
    let path = [at - along * r * 0.95, at - along * r * 0.62, at + along * r * 0.62, at + along * r * 0.95];
    s.tube(&path, |t| r * if (0.2..0.8).contains(&t) { 0.72 } else { 0.92 }, 7, stuff::BONE, 0.4, |_, _| ivory(), true);
    s.ball(at + up * (r * 0.6 + spine * 0.5) - along * spine * 0.18, q * Quat::from_rotation_x(-0.32), v(r * 0.17, spine * 0.62 + r * 0.3, r * 0.42), 6, 4, stuff::BONE, 0.5, |_| ivory());
    for k in [-1.0f32, 1.0] {
        s.ball(at + side * k * r * 1.15 + up * r * 0.25, q * Quat::from_rotation_z(k * 0.25), v(r * 0.75, r * 0.16, r * 0.30), 5, 3, stuff::BONE, 0.6, |_| ivory() * 0.95);
    }
}

fn beaked(kind: u8, p: Vec3) -> f32 {
    let q = v(p.x.abs(), p.y, p.z);
    let mut d;
    if kind == TONKONOG {
        // цапля: маленькая голова и длинный прямой клюв
        d = egg(q, v(0.0, 0.03, -0.355), v(0.105, 0.105, 0.135));
        let t = ((q.z + 0.30) / 0.80).clamp(0.0, 1.0);
        let (w, h) = (lerp(0.075, 0.010, t.powf(0.55)), lerp(0.062, 0.010, t.powf(0.75)));
        let e = (q - v(0.0, 0.015 - 0.02 * t, -0.30 + 0.79 * t)) / v(w, h, h);
        d = join(d, (e.length() - 1.0) * w.min(h), 0.045);
        d = carve(d, egg(q, v(0.088, 0.035, -0.305), v(0.050, 0.055, 0.062)), 0.010);
        d = carve(d, egg(q, v(0.040, 0.040, -0.135), v(0.016, 0.012, 0.060)), 0.008);
        // нижняя половина клюва приоткрыта
        let t = ((q.z + 0.33) / 0.74).clamp(0.0, 1.0);
        let jaw = stick(q, v(0.080 * (1.0 - t.powf(0.5)) + 0.004, -0.055 - 0.055 * t, -0.33 + 0.74 * t), v(0.004, -0.110, 0.42), 0.017, 0.009);
        d = d.min(jaw);
    } else {
        // танцор: короткий крючковатый клюв и костяной шлем
        d = egg(q, v(0.0, 0.02, -0.18), v(0.175, 0.175, 0.225));
        let t = ((q.z + 0.05) / 0.52).clamp(0.0, 1.0);
        let (w, h) = (lerp(0.135, 0.016, t.powf(0.80)), lerp(0.125, 0.030, t));
        let e = (q - v(0.0, 0.035 - 0.21 * t.powf(2.6), -0.05 + 0.50 * t)) / v(w, h, h);
        d = join(d, (e.length() - 1.0) * w.min(h), 0.07);
        let helm = egg(q, v(0.0, 0.235, -0.215), v(0.030, 0.215, 0.215));
        d = join(d, helm, 0.075);
        d = carve(d, egg(q, v(0.150, 0.045, -0.100), v(0.085, 0.092, 0.100)), 0.014);
        d = carve(d, egg(q, v(0.066, 0.075, 0.120), v(0.030, 0.022, 0.050)), 0.010);
        let jaw = stick(q, v(0.125, -0.115, -0.20), v(0.012, -0.195, 0.29), 0.032, 0.020);
        d = d.min(jaw);
    }
    d + 0.006 * lump(p, 9.0, 41) + 0.003 * lump(p, 28.0, 43)
}

/// Череп вида длиной `long`, носом вдоль +Z. `cells`: сколько клеток на длину.
fn skull(kind: u8, long: f32, cells: f32, floor: f32, pose: Quat, at: Vec3, rough: bool) -> Shape {
    let bone = move |p: Vec3| ivory() * (0.96 + 0.25 * lump(p, 6.0, 51));
    let mut s = Shape::default();
    let field: Box<dyn Fn(Vec3) -> f32> = match kind {
        TONKONOG | HOHLACH => Box::new(move |p| beaked(kind, p)),
        _ => {
            let k = match kind {
                LOPUH => Skull { brain: [0.165, 0.150], snout: [0.150, 0.075, 0.130, 0.070], eye: [0.165, 0.075, -0.035, 0.078], cheek: 0.205, crest: 0.0, nose: 0.060, dip: 0.030 },
                SKOK => Skull { brain: [0.255, 0.225], snout: [0.170, 0.060, 0.150, 0.062], eye: [0.205, 0.085, -0.020, 0.150], cheek: 0.290, crest: 0.0, nose: 0.045, dip: 0.050 },
                SHNYR => Skull { brain: [0.120, 0.105], snout: [0.098, 0.050, 0.092, 0.050], eye: [0.108, 0.070, -0.050, 0.055], cheek: 0.185, crest: 0.045, nose: 0.040, dip: 0.012 },
                PLESKUN => Skull { brain: [0.200, 0.115], snout: [0.250, 0.190, 0.095, 0.060], eye: [0.165, 0.105, -0.040, 0.082], cheek: 0.330, crest: 0.0, nose: 0.045, dip: 0.0 },
                VALUN => Skull { brain: [0.230, 0.180], snout: [0.215, 0.150, 0.170, 0.120], eye: [0.215, 0.080, 0.020, 0.072], cheek: 0.290, crest: 0.0, nose: 0.085, dip: 0.055 },
                _ => Skull { brain: [0.150, 0.130], snout: [0.140, 0.092, 0.135, 0.085], eye: [0.140, 0.095, -0.045, 0.058], cheek: 0.250, crest: 0.085, nose: 0.062, dip: 0.020 },
            };
            Box::new(move |p| k.field(p))
        }
    };
    let (wide, low, high) = match kind {
        TONKONOG => (0.16, -0.17, 0.18),
        HOHLACH => (0.24, -0.26, 0.50),
        SKOK => (0.36, -0.20, 0.34),
        PLESKUN => (0.40, -0.16, 0.26),
        VALUN => (0.36, -0.22, 0.30),
        KLYKACH => (0.32, -0.20, 0.32),
        _ => (0.27, -0.18, 0.28),
    };
    let far = (floor - at.y) / long;
    let back = pose.inverse();
    // считаем уже повёрнутым: так подземное не попадает в сетку
    let turned = |p: Vec3| field(back * p);
    let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
    for k in 0..8 {
        let c = pose * v(if k & 1 == 0 { -wide } else { wide }, if k & 2 == 0 { low } else { high }, if k & 4 == 0 { -0.56 } else { 0.56 });
        (lo, hi) = (lo.min(c), hi.max(c));
    }
    lo.y = lo.y.max(far - 0.06);
    s.add(&cast(&turned, lo, hi, 1.0 / cells, far, stuff::BONE, 0.2, &|p| bone(back * p)));
    let mut t = Shape::default();
    let under = -0.055;
    match kind {
        SHNYR | KLYKACH | PLESKUN | LOPUH | VALUN => {
            let (many, len, from, to, w0, w1) = match kind {
                SHNYR => (11, 0.052, 0.43, 0.06, 0.042, 0.082),
                KLYKACH => (8, 0.070, 0.41, 0.06, 0.074, 0.118),
                PLESKUN => (17, 0.034, 0.44, 0.02, 0.150, 0.205),
                _ => (6, 0.030, 0.20, 0.00, 0.100, 0.125),
            };
            let many = if rough { many / 3 } else { many };
            for side in [-1.0f32, 1.0] {
                for i in 0..many {
                    let q = (i as f32 + 0.3 * hash(i, side as i32, 4, 61)) / many as f32;
                    // одного-двух зубов уже нет
                    if hash(i, side as i32, 5, 63) < 0.13 && i > 1 {
                        continue;
                    }
                    let fang = match kind { SHNYR if i == 1 => 2.5, KLYKACH if i == 0 => 1.3, _ => 0.75 + 0.5 * hash(i, 2, side as i32, 62) };
                    let flat = matches!(kind, LOPUH | VALUN);
                    let root = v(side * lerp(w0, w1, q), under - if kind == PLESKUN { 0.0 } else { 0.012 }, lerp(from, to, q));
                    tooth(&mut t, root + Vec3::Y * 0.012, v(side * 0.10, -1.0, 0.05).normalize(), v(0.0, 0.0, -1.0), len * fang, len * if flat { 0.55 } else { 0.26 } * fang.sqrt(), rough);
                }
                if kind == KLYKACH {
                    // сабли
                    tooth(&mut t, v(side * 0.088, -0.045, 0.335), v(side * 0.10, -1.0, 0.16).normalize(), v(0.0, 0.0, -1.0), 0.335, 0.034, rough);
                }
                if kind == LOPUH {
                    tooth(&mut t, v(side * 0.090, 0.150, -0.150), v(side * 0.45, 0.85, -0.25).normalize(), v(0.0, 0.0, -1.0), 0.20, 0.042, rough);
                }
            }
        }
        SKOK => {
            for side in [-1.0f32, 1.0] {
                tooth(&mut t, v(side * 0.021, -0.085, 0.450), v(0.0, -0.9, 0.42).normalize(), v(0.0, 0.0, -1.0), 0.15, 0.022, rough);
            }
        }
        _ => {}
    }
    s.add(&t.turned(pose, Vec3::ZERO, 1.0));
    s.turned(Quat::IDENTITY, at, long)
}

/// До середины щитка и до шва: щитки лежат неровной сеткой, крупные по хребту, мелкие по краю.
fn scute(p: Vec3) -> (f32, f32) {
    let g = glam::Vec2::new(p.x.signum() * p.x.abs().powf(0.9), p.z) * 5.4;
    let (mut a, mut b) = (9.0f32, 9.0f32);
    let (x, y) = (g.x.floor() as i32, g.y.floor() as i32);
    for j in -1..=1 {
        for i in -1..=1 {
            let c = glam::IVec2::new(x + i, y + j);
            let shift = if c.y.rem_euclid(2) == 0 { 0.25 } else { -0.25 };
            let mid = c.as_vec2() + glam::Vec2::new(0.5 + shift + 0.16 * (hash(c.x, c.y, 1, 81) - 0.5), 0.5 + 0.16 * (hash(c.x, c.y, 2, 81) - 0.5));
            let d = (g - mid).length();
            if d < a { (a, b) = (d, a) } else if d < b { b = d }
        }
    }
    (a, b - a)
}

/// Обломок панциря Валуна: купол из щитков с отбитым краем и проломом.
fn dome(rough: bool) -> Shape {
    let (r, high) = (0.41f32, 0.27f32);
    let field = move |p: Vec3| {
        let (mid, seam) = scute(p);
        // по хребту тупой киль
        let keel = 0.020 * (-(p.x / 0.07).powi(2)).exp();
        let shell = egg(p, v(0.0, -0.02, 0.0), v(r, high, r * 1.18)) + 0.009 * (1.0 - smooth(0.0, 0.16, seam)) - 0.010 * (1.0 - smooth(0.0, 0.6, mid)) - keel;
        let solid = carve(shell, egg(p, v(0.0, -0.05, 0.0), v(r - 0.066, high - 0.046, r * 1.18 - 0.066)), 0.006);
        // край отломан зубцами, спереди пролом
        let jag = 0.12 * lump(p, 3.4, 71) + 0.05 * lump(p, 9.0, 73);
        let gap = egg(p, v(0.30, 0.04, 0.30), v(0.15, 0.17, 0.17)) + jag;
        carve(solid, gap, 0.006)
    };
    let cell = if rough { 0.062 } else { 0.0285 };
    let tone = |_: Vec3| ivory();
    let mut s = cast(&field, v(-r - 0.05, -0.06, -r * 1.18 - 0.05), v(r + 0.05, high + 0.08, r * 1.18 + 0.05), cell, -0.03, stuff::BONE, 0.9, &tone);
    for (p, uv) in s.pos.iter().zip(&mut s.uv) {
        let (mid, seam) = scute(*p);
        *uv = [mid, seam];
    }
    s
}

/// Старая находка: череп вида, до половины ушедший в песок, и кость-другая рядом.
pub fn relic(kind: u8, rough: bool) -> Shape {
    let kind = kind.min(7);
    let mut s = Shape::default();
    let tilt = |x: f32, y: f32, z: f32| Quat::from_rotation_y(y) * Quat::from_rotation_x(x) * Quat::from_rotation_z(z);
    let cells = |n: f32| if rough { n * 0.36 } else { n * 0.86 };
    // нос задран, затылок в земле: видно и зубы, и глазницы
    let (long, n, pose, at) = match kind {
        LOPUH => (0.40, 46.0, tilt(-0.30, 0.0, 0.22), v(0.0, 0.055, 0.0)),
        TONKONOG => (0.62, 74.0, tilt(-0.13, 0.0, -0.42), v(0.0, 0.055, 0.05)),
        VALUN => (0.30, 34.0, tilt(-0.10, 0.75, 0.05), v(0.36, 0.045, 0.36)),
        SKOK => (0.30, 44.0, tilt(-0.30, 0.0, 0.20), v(0.0, 0.050, 0.0)),
        SHNYR => (0.52, 58.0, tilt(-0.24, 0.0, 0.30), v(0.0, 0.075, 0.0)),
        KLYKACH => (0.64, 54.0, tilt(-0.30, 0.0, 0.16), v(0.0, 0.135, 0.0)),
        HOHLACH => (0.36, 46.0, tilt(-0.06, 0.0, 0.34), v(0.0, 0.070, 0.0)),
        _ => (0.50, 46.0, tilt(-0.26, 0.0, -0.18), v(0.0, 0.060, 0.0)),
    };
    s.add(&skull(kind, long, cells(n), -0.035, pose, at, rough));
    if kind == VALUN {
        s.add(&dome(rough).turned(Quat::from_rotation_x(-0.12) * Quat::from_rotation_z(0.10), v(-0.08, 0.0, -0.08), 1.0));
        return s;
    }
    let k = (long / 0.5).clamp(0.6, 1.2);
    let mut r = Dice::new(kind as u32 * 41 + 9);
    let side = if r.f() < 0.5 { -1.0 } else { 1.0 };
    shank(&mut s, v(side * 0.30, 0.012, -0.24) * k, v(side * 0.38, 0.026, 0.17) * k, 0.019 * k, rough, 0.3);
    // пара рёбер торчит из песка дугой
    for i in 0..3 {
        let z = (-0.34 - 0.075 * i as f32) * k;
        let h = (0.20 - 0.035 * i as f32) * k;
        let path: Vec<Vec3> = (0..=if rough { 3 } else { 9 }).map(|j| {
            let t = j as f32 / if rough { 3.0 } else { 9.0 } * 1.25;
            v(-side * (0.02 + 0.30 * k * (1.0 - (t * 1.35).cos())), -0.03 + h * (t * 2.1).sin(), z - 0.06 * t * k)
        }).collect();
        s.tube(&path, |t| 0.0105 * k * (1.0 - 0.45 * t), if rough { 3 } else { 6 }, stuff::BONE, 0.1 * i as f32, |_, _| ivory() * 0.95, true);
    }
    vertebra(&mut s, v(-side * 0.27, 0.022, 0.24) * k, v(0.5, 0.1, 0.8).normalize(), v(0.3, 0.9, -0.3).normalize(), 0.032 * k, 0.05 * k, rough);
    s
}

/// Сколько порций в туше взрослого.
pub fn portions(kind: u8) -> usize {
    (crate::kind(kind).kilos / 12.0).clamp(2.0, 14.0) as usize
}

/// Как лежит туша: полудлина грудины, толщина туловища, поворот на бок и подъём.
struct Lying {
    half: f32,
    wide: f32,
    deep: f32,
    q: Quat,
    up: f32,
}

fn lying(kind: u8) -> Lying {
    let k = crate::kind(kind);
    // толщина выходит из веса и длины
    let r = (k.kilos / 1000.0 / (TAU * k.reach)).sqrt() * 1.22;
    let (wide, deep) = (r * 0.88, r * 1.12);
    Lying { half: k.reach * 0.62, wide, deep, q: Quat::from_rotation_z(1.12), up: wide * 0.62 }
}

impl Lying {
    /// Точка на обводе туловища: `t` от -1 до 1 вдоль, `a` угол от хребта, `k` доля толщины.
    fn at(&self, t: f32, a: f32, k: f32) -> Vec3 {
        let swell = 1.0 - 0.34 * (t + 0.1).abs().powf(2.2);
        self.q * v(a.sin() * self.wide * swell * k, a.cos() * self.deep * swell * k, t * self.half) + Vec3::Y * self.up
    }
}

/// Шкура вида: цвет спины, но выгоревший.
fn hide_tone(kind: u8) -> Vec3 {
    let c = [rgb(150.0, 128.0, 88.0), rgb(92.0, 104.0, 118.0), rgb(98.0, 100.0, 88.0), rgb(176.0, 116.0, 66.0), rgb(98.0, 96.0, 94.0), rgb(78.0, 62.0, 66.0), rgb(44.0, 104.0, 112.0), rgb(48.0, 74.0, 84.0)][kind.min(7) as usize];
    // выгорела и засалилась: от живой окраски остался намёк
    c.lerp(rgb(92.0, 72.0, 54.0), 0.62) * 0.75
}

/// Туша без мяса: хребет, рёбра, ноги, череп и ссохшийся лоскут шкуры.
pub fn carcass(kind: u8, rough: bool) -> Shape {
    let kind = kind.min(7);
    let mut s = Shape::default();
    let l = lying(kind);
    let r = l.deep;
    let mut d = Dice::new(kind as u32 * 53 + 11);
    // хребет: грудь, таз, хвост и шея
    let bone = r * 0.135;
    let count = ((l.half * 2.0) / (bone * 2.3)) as usize;
    let count = count.clamp(8, 15);
    for i in 0..count {
        let t = lerp(-1.25, 1.05, i as f32 / (count - 1) as f32);
        let p = l.at(t, 0.0, 1.0);
        let up = l.q * Vec3::Y;
        vertebra(&mut s, p, Vec3::Z, up, bone, r * 0.26 * (1.0 - 0.3 * (t + 0.1).abs()), rough);
    }
    let long_neck = match kind { TONKONOG => 1.05, HOHLACH => 0.62, SHNYR => 0.34, VALUN => 0.30, _ => 0.26 };
    let from = l.at(1.12, 0.0, 1.0);
    let links = ((long_neck / (bone * 1.9)) as usize).clamp(3, 11);
    let neck = |t: f32| from + v(-0.34 * long_neck * (t * 1.9).sin(), (0.035 + bone - from.y) * smooth(0.0, 0.7, t), long_neck * 0.86 * t);
    for i in 1..=links {
        let t = i as f32 / links as f32;
        vertebra(&mut s, neck(t - 0.5 / links as f32), (neck(t) - neck(t - 0.1)).normalize(), l.q * Vec3::Y, bone * (0.85 - 0.25 * t), bone * 0.7, rough);
    }
    let head = match kind { LOPUH => 0.27, TONKONOG => 0.36, VALUN => 0.40, SKOK => 0.15, SHNYR => 0.36, KLYKACH => 0.50, HOHLACH => 0.20, _ => 0.34 };
    let end = neck(1.0);
    let way = (neck(1.0) - neck(0.9)).normalize();
    let yaw = Quat::from_rotation_y(way.x.atan2(way.z) - 0.35);
    let sit = v(end.x, head * 0.13, end.z) + yaw * v(0.0, 0.0, head * 0.42);
    s.add(&skull(kind, head, if rough { 9.0 } else { 27.0 }, -0.03, yaw * Quat::from_rotation_z(0.75) * Quat::from_rotation_x(0.05), sit, rough));
    let tail = match kind { TONKONOG | HOHLACH | LOPUH => 4, SKOK => 9, _ => 8 };
    for i in 0..tail {
        let t = i as f32 / tail as f32;
        // звенья к кончику мельчают и ложатся на песок вплотную друг к другу
        let p = l.at(-1.32, 0.0, 1.0) + v(0.10 * r * (t * 5.0).sin(), 0.0, -bone * 1.75 * i as f32 * (1.0 - 0.32 * t));
        let y = lerp(p.y, bone * (0.55 - 0.35 * t), smooth(-0.1, 0.30, t));
        vertebra(&mut s, v(p.x, y, p.z), Vec3::Z, l.q * Vec3::Y, bone * (0.8 - 0.5 * t), bone * 0.5 * (1.0 - t), rough);
    }
    // рёбра: верхний бок дугой к небу, нижний почти весь в песке
    let ribs = (count as f32 * 0.72) as usize;
    for side in [-1.0f32, 1.0] {
        for i in 0..ribs {
            let t = lerp(-0.42, 0.98, i as f32 / (ribs - 1) as f32);
            let whole = if d.f() < 0.16 { 0.55 } else { 1.0 };
            let long = (2.25 - 0.35 * (t - 0.3).abs()) * whole;
            let steps = if rough { 4 } else { 10 };
            let lean = -0.16 * r + 0.05 * d.both() * r;
            let path: Vec<Vec3> = (0..=steps).map(|j| {
                let q = j as f32 / steps as f32;
                l.at(t, side * (0.10 + long * q), 1.0 + 0.04 * (q * PI).sin()) + Vec3::Z * lean * q * 2.0
            }).collect();
            if path.iter().all(|p| p.y < -0.01) {
                continue;
            }
            let c = ivory() * d.range(0.82, 1.0);
            s.tube(&path, |q| bone * (0.40 - 0.14 * q) * (1.0 + 0.35 * (-(q / 0.08).powi(2)).exp()), if rough { 3 } else { 5 }, stuff::BONE, d.f(), |q, _| c.lerp(rgb(96.0, 52.0, 38.0), 0.55 * smooth(0.30, 0.0, q)), true);
        }
    }
    // таз
    for k in [-1.0f32, 1.0] {
        let p = l.at(-1.08, k * 0.55, 0.86);
        s.ball(p, l.q * Quat::from_rotation_z(k * -0.5) * Quat::from_rotation_x(0.5), v(r * 0.10, r * 0.44, r * 0.26), if rough { 4 } else { 10 }, if rough { 3 } else { 6 }, stuff::BONE, 0.3, |_| ivory());
    }
    // ноги вытянуты в сторону брюха
    let leg = (crate::kind(kind).high - r).clamp(0.16, 0.75);
    for (t, k, turn) in [(0.86f32, 1.0f32, 0.35f32), (0.70, 0.86, -0.1), (-1.02, 1.0, -0.5), (-1.15, 0.9, 0.12)] {
        let hip = l.at(t, 2.1, 0.75);
        let out = (l.q * v(0.0, -1.0, 0.0) * v(1.0, 0.0, 1.0)).normalize_or(Vec3::X);
        let dir = Quat::from_rotation_y(turn) * out;
        let a = v(hip.x, bone * 0.55, hip.z) + dir * r * 0.10;
        let knee = a + dir * leg * 0.50 * k;
        let bend = Quat::from_rotation_y(-turn * 2.2) * dir;
        let foot = knee + bend * leg * 0.52 * k;
        shank(&mut s, a, knee, bone * 0.50, rough, 0.2);
        shank(&mut s, knee + bend * bone * 0.6 + Vec3::Y * bone * 0.05, foot, bone * 0.36, rough, 0.6);
    }
    // лоскут шкуры на спине и боку, края рваные
    let (w, h) = if rough { (6, 5) } else { (22, 14) };
    let base = s.pos.len() as u32;
    let first = s.index.len();
    let tone = hide_tone(kind);
    for j in 0..=h {
        for i in 0..=w {
            let (x, y) = (i as f32 / w as f32, j as f32 / h as f32);
            let t = lerp(-1.22, 0.42 - 0.25 * y, x);
            let a = lerp(0.42, -1.55, y);
            // проваливается между рёбрами
            let sag = 0.075 * ((t + 0.42) / 1.40 * (ribs - 1) as f32 * TAU).cos() * smooth(0.0, 0.2, y);
            let p = l.at(t, a, 1.06 + sag + 0.12 * lump(v(x * 4.0, y * 4.0, 1.0), 1.0, 91));
            let edge = x.min(1.0 - x).min(y).min(1.0 - y) * 2.0;
            s.dot(p, l.q * v(a.sin(), a.cos(), 0.0), [x, y], [stuff::HIDE, kind as f32 / 8.0], tone, edge);
        }
    }
    s.weave(base, w as u32 + 1, h as u32 + 1);
    s.smooth_from(base as usize, first);
    s
}

/// Порция мяса номер `i`: ссохшийся тёмный кусок внутри рёбер. Последние съедают первыми, они лежат сверху.
pub fn flesh(kind: u8, i: usize, rough: bool) -> Shape {
    let kind = kind.min(7);
    let mut s = Shape::default();
    let l = lying(kind);
    let n = portions(kind);
    let two = n > 4;
    let rows = if two { n.div_ceil(2) } else { n };
    let (row, place) = if two { (i / rows, i % rows) } else { (0, i) };
    let t = lerp(-0.92, 0.74, (place as f32 + 0.5 + 0.25 * row as f32) / rows as f32);
    let long = 1.66 * l.half / rows as f32 * 0.74;
    let k = if two { 0.40 } else { 0.62 };
    let mid = l.at(t, if row == 0 { 2.2 } else { -0.80 }, if two { 0.40 } else { 0.10 });
    let (sides, h) = if rough { (6, 4) } else { (16, 11) };
    let seed = kind as u32 * 17 + i as u32;
    let r = v(l.wide * k, l.deep * k * 0.92, long.max(l.deep * 0.34));
    let dark = rgb(84.0, 36.0, 28.0).lerp(rgb(56.0, 30.0, 24.0), hash(i as i32, 3, 1, seed));
    for j in 0..=h {
        for q in 0..=sides {
            let (a, b) = (q as f32 / sides as f32 * TAU, j as f32 / h as f32 * PI);
            let d = v(a.cos() * b.sin(), b.cos(), a.sin() * b.sin());
            let bumpy = 1.0 + 0.75 * lump(d * 1.6, 1.0, seed) + 0.10 * lump(v(d.x * 9.0, d.y * 9.0, d.z * 2.0), 1.0, seed + 3);
            let p = mid + l.q * (d * r * bumpy);
            let c = dark * (0.75 + 0.55 * (0.5 + lump(d * 3.0, 1.0, seed + 7)));
            s.dot(v(p.x, p.y.max(-0.05), p.z), l.q * (d / r), [j as f32 / h as f32, q as f32 / sides as f32], [stuff::MEAT, hash(i as i32, 1, 1, 5)], c, 1.0);
        }
    }
    s.weave(0, sides as u32 + 1, h as u32 + 1);
    s.smooth_from(0, 0);
    s
}

/// Кусок мяса сам по себе: его несут в зубах или бросили на землю.
pub fn morsel(rough: bool) -> Shape {
    let mut s = flesh(LOPUH, 0, rough);
    let (lo, hi) = s.pos.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
    let k = 0.5 / (hi - lo).max_element();
    let mid = (lo + hi) * 0.5;
    s.bend(|p| Vec3::new(p.x - mid.x, p.y - lo.y - 0.01, p.z - mid.z) * k);
    if !rough {
        shank(&mut s, v(0.02, 0.12, -0.32), v(0.0, 0.14, 0.33), 0.034, false, 0.4);
    }
    s
}

/// Мелкая кость для логова.
pub(super) fn scrap(s: &mut Shape, at: Vec3, turn: f32, size: f32, which: usize, rough: bool) {
    let d = v(turn.sin(), 0.0, turn.cos());
    match which % 4 {
        0 | 1 => shank(s, at - d * size * 0.5, at + d * size * 0.5 + Vec3::Y * size * 0.04, size * 0.055, rough, turn),
        2 => {
            let o = d.cross(Vec3::Y);
            let path: Vec<Vec3> = (0..=6).map(|k| {
                let t = k as f32 / 6.0;
                at + d * size * (t - 0.5) + o * size * 0.28 * (t * PI).sin() + Vec3::Y * size * 0.10 * (t * PI).sin()
            }).collect();
            s.tube(&path, |t| size * 0.026 * (1.0 - 0.4 * t), if rough { 3 } else { 5 }, stuff::BONE, turn, |_, _| ivory() * 0.9, true);
        }
        _ => vertebra(s, at, d, v(0.35, 0.9, 0.1).normalize(), size * 0.14, size * 0.18, rough),
    }
}

/// Маленький череп добычи.
pub(super) fn prey_skull(at: Vec3, turn: f32, long: f32, rough: bool) -> Shape {
    skull(SKOK, long, if rough { 9.0 } else { 24.0 }, -9.0, Quat::from_rotation_y(turn) * Quat::from_rotation_z(0.5) * Quat::from_rotation_x(-0.2), at, rough)
}
