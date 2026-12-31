//! Куст с ягодами, упавший плод и ракушки.
use super::*;

/// Гроздей на кусте.
pub const CLUSTERS: usize = 6;

/// Для шейдера куста: лист, ветка, ягода.
const LEAF: f32 = 0.0;
const TWIG: f32 = 1.0;
const BERRY: f32 = 2.0;

/// Кожистый лист: широкий к кончику, сложен по жилке и чуть выгнут.
fn leaf(s: &mut Shape, root: Vec3, dir: Vec3, up: Vec3, len: f32, tone: f32, rough: bool) {
    let d = dir.normalize_or(Vec3::X);
    let side = d.cross(up).normalize_or(d.any_orthonormal_vector());
    let n = side.cross(d).normalize();
    let wide = len * 0.34;
    let c = Vec3::new(tone, 0.0, 0.0);
    let base = s.pos.len() as u32;
    if rough {
        for (t, x) in [(0.0, 0.0), (0.6, -1.25), (0.6, 1.25), (1.05, 0.0)] {
            s.dot(root + d * len * t + side * wide * x + n * len * 0.06 * (x as f32).abs(), n, [t, 0.5 + 0.4 * x], [LEAF, tone], c, 1.0);
        }
        s.tri(base, base + 1, base + 2);
        s.tri(base + 1, base + 2, base + 3);
        return;
    }
    // черешок, два пояса и кончик
    s.dot(root, n, [0.0, 0.5], [LEAF, tone], c, 1.0);
    for (t, w) in [(0.36f32, 0.78f32), (0.76, 0.94)] {
        let mid = root + d * len * t + n * len * (0.16 * t - 0.26 * t * t);
        for x in [-1.0f32, 0.0, 1.0] {
            let lift = n * wide * w * 0.34 * x.abs();
            s.dot(mid + side * wide * w * x + lift, n - side * x * 0.42 + d * (0.35 * t - 0.12), [t, 0.5 + 0.5 * x], [LEAF, tone], c, 1.0);
        }
    }
    s.dot(root + d * len - n * len * 0.10, n + d * 0.3, [1.0, 0.5], [LEAF, tone], c, 1.0);
    let q = |j: u32, i: u32| base + 1 + j * 3 + i;
    for i in 0..2 {
        s.tri(base, q(0, i), q(0, i + 1));
        s.tri(q(0, i), q(0, i + 1), q(1, i));
        s.tri(q(0, i + 1), q(1, i + 1), q(1, i));
        s.tri(q(1, i), q(1, i + 1), base + 7);
    }
}

struct Twig {
    path: Vec<Vec3>,
    thick: f32,
    level: usize,
}

/// Ветки куста: стволики от земли дважды расходятся. Вся крона это неровный купол, просветы в ней от веток.
fn twigs(seed: u32) -> Vec<Twig> {
    let mut r = Dice::new(seed * 131 + 17);
    let mut out: Vec<Twig> = vec![];
    let stems = 6;
    let grow = |r: &mut Dice, from: Vec3, dir: Vec3, len: f32, steps: usize| {
        let (mut p, mut d) = (from, dir.normalize());
        let mut path = vec![p];
        for _ in 0..steps {
            p += d * len / steps as f32;
            // к свету, но не по прямой
            d = (d + r.dir() * 0.30 + Vec3::Y * 0.10).normalize();
            path.push(p);
        }
        path
    };
    for i in 0..stems {
        let a = (i as f32 + 0.7 * r.f()) / stems as f32 * TAU;
        let o = Vec3::new(a.cos(), 0.0, a.sin());
        // через один: крутые держат верх, пологие юбку
        let lean = if i % 2 == 0 { r.range(0.30, 0.55) } else { r.range(0.95, 1.35) };
        let len = if i % 2 == 0 { r.range(0.50, 0.62) } else { r.range(0.38, 0.46) };
        let path = grow(&mut r, o * 0.05 - Vec3::Y * 0.05, Vec3::Y + o * lean, len, 4);
        for k in 0..5 {
            let at = if k > 2 { path[4] } else { path[1 + k].lerp(path[2 + k], r.f()) };
            let d = (path[4] - path[2]).normalize();
            let b = k as f32 * 2.4 + r.f() * 1.2;
            let out_ = (d.any_orthonormal_vector() * b.cos() + d.cross(d.any_orthonormal_vector()) * b.sin()).normalize();
            let dir = if k == 3 { d + out_ * 0.25 } else if k == 4 { d + out_ * 0.9 } else { d * 0.55 + out_ * 0.95 + o * 0.25 + Vec3::Y * 0.12 };
            let len = r.range(0.17, 0.27);
            let sub = grow(&mut r, at, dir, len, 3);
            out.push(Twig { path: sub, thick: 0.0062, level: 1 });
        }
        out.push(Twig { path, thick: 0.013, level: 0 });
    }
    out
}

/// Куст без ягод. Начало координат у корня.
pub fn bush(seed: u32, rough: bool) -> Shape {
    let mut s = Shape::default();
    let all = twigs(seed);
    let mut r = Dice::new(seed * 577 + 3);
    let bark = |t: f32, _: f32| Vec3::splat(t);
    for t in &all {
        let far = [t.path[0], t.path[t.path.len() / 2], *t.path.last().unwrap()];
        if rough {
            if t.level == 0 {
                s.tube(&far, |k| t.thick * (1.3 - 0.7 * k), 3, TWIG, 0.0, bark, false);
            }
        } else {
            s.tube(&t.path, |k| t.thick * (1.15 - 0.75 * k) + if t.level == 0 { 0.010 * (1.0 - k).powi(4) } else { 0.0 }, if t.level == 0 { 5 } else { 3 }, TWIG, 0.0, bark, false);
        }
    }
    // листья сидят у концов веточек розеткой и по одному вдоль
    for t in all.iter().filter(|t| t.level == 1) {
        let end = *t.path.last().unwrap();
        let d = (end - t.path[t.path.len() - 2]).normalize();
        let x = d.any_orthonormal_vector();
        let y = d.cross(x);
        let young = r.f();
        for k in 0..11 {
            let tip = k < 7;
            let a = k as f32 * 2.4 + young * 6.0;
            let o = x * a.cos() + y * a.sin();
            let at = if tip { end - d * 0.012 * k as f32 } else { t.path[0].lerp(t.path[2], 0.3 + 0.7 * r.f()) };
            let open = if tip { 0.35 + 0.22 * k as f32 } else { 1.4 };
            let dir = d + o * open + Vec3::Y * 0.10 - Vec3::Y * 0.10 * k as f32;
            let len = if k == 0 { 0.075 } else { r.range(0.095, 0.142) };
            // молодые у самого кончика светлее и с краснотой
            let tone = if k < 2 { 0.78 + 0.22 * r.f() } else { 0.62 * r.f() };
            let up = (Vec3::Y * 1.0 + (at - Vec3::Y * 0.25).normalize_or(Vec3::Y) * 0.9 + r.dir() * 0.25).normalize();
            if !rough {
                leaf(&mut s, at, dir, up, len, tone, false);
            } else if k % 3 == 1 {
                leaf(&mut s, at, dir, up, len * 1.5, tone, true);
            }
        }
    }
    s
}

/// Гроздь номер `which`: висит на кончике ветки снаружи куста. Стоит там же, где и на кусте, поэтому качается вместе с ним.
pub fn berries(seed: u32, which: usize, rough: bool) -> Shape {
    let mut s = Shape::default();
    let all = twigs(seed);
    let want = which as f32 / CLUSTERS as f32 * TAU + seed as f32;
    let o = Vec3::new(want.cos(), 0.0, want.sin());
    // самый торчащий в эту сторону кончик на удобной высоте
    let high = 0.56 + 0.16 * (which % 3) as f32;
    let end = all.iter().filter(|t| t.level == 1).map(|t| *t.path.last().unwrap()).max_by(|a, b| {
        let fit = |p: &Vec3| p.dot(o) - 1.1 * (p.y - high).abs();
        fit(a).total_cmp(&fit(b))
    }).unwrap();
    let mut r = Dice::new(seed * 97 + which as u32 * 13 + 5);
    let out = Vec3::new(end.x, 0.0, end.z).normalize_or(o);
    let long = r.range(0.13, 0.17);
    let root = end - Vec3::Y * 0.005;
    let path: Vec<Vec3> = (0..5).map(|k| {
        let t = k as f32 / 4.0;
        root + out * (0.085 * (t * 1.6).min(1.0)) - Vec3::Y * long * t * t + Vec3::Y * 0.02 * (t * PI).sin()
    }).collect();
    let many = if rough { 3 } else { 11 };
    if !rough {
        s.tube(&path, |t| 0.0032 - 0.0014 * t, 3, TWIG, 1.0, |_, _| Vec3::splat(0.9), false);
    }
    for k in 0..many {
        let t = if rough { 0.45 + 0.27 * k as f32 } else { 0.30 + 0.70 * (k as f32 / (many - 1) as f32).powf(0.85) };
        let f = t * 4.0;
        let i = (f as usize).min(3);
        let p = path[i].lerp(path[i + 1], f - i as f32);
        let a = k as f32 * 2.4 + r.f();
        let fat = 0.0135 + 0.0045 * r.f();
        let off = (0.026 * (1.25 - t) + 0.007) * if rough { 0.2 } else { 1.0 };
        let q = p + Vec3::new(a.cos(), 0.0, a.sin()) * off - Vec3::Y * fat * 0.5;
        let ripe = 0.35 + 0.65 * r.f();
        let axis = Quat::from_rotation_arc(Vec3::Y, (Vec3::Y * 0.8 - Vec3::new(a.cos(), 0.0, a.sin()) * 0.6).normalize());
        let size = if rough { Vec3::new(0.034, 0.030, 0.034) } else { Vec3::new(fat, fat * 1.08, fat) };
        let (sides, rows) = if rough { (4, 2) } else { (6, 4) };
        s.ball(q, axis, size, sides, rows, BERRY, ripe, |_| Vec3::splat(ripe));
    }
    s
}

/// Сорванная гроздь с парой листьев: её несут в зубах.
pub fn sprig() -> Shape {
    let mut s = berries(0, 0, false);
    let (lo, hi) = s.pos.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
    let top = Vec3::new((lo.x + hi.x) * 0.5, hi.y, (lo.z + hi.z) * 0.5);
    for k in 0..4 {
        let a = k as f32 * 1.7 + 0.4;
        leaf(&mut s, top, Vec3::new(a.cos(), 0.35, a.sin()), Vec3::Y, 0.10, 0.2 * k as f32, false);
    }
    s.bend(|p| (p - top) * 1.2);
    s
}

/// Упавший плод: ребристый, мясистый, с хвостиком и чашелистиками, лопнул от удара.
pub fn fruit(which: u32, rough: bool) -> Shape {
    let mut s = Shape::default();
    let (sides, rows) = if rough { (12, 8) } else { (56, 30) };
    let ribs = [8.0, 7.0][which as usize % 2];
    let r0 = 0.106;
    let (split_a, split_long) = ([-1.30f32, -1.85][which as usize % 2], [0.62f32, 0.80][which as usize % 2]);
    let green = rgb(98.0, 104.0, 46.0);
    let gold = [rgb(190.0, 112.0, 40.0), rgb(168.0, 78.0, 44.0)][which as usize % 2];
    let red = [rgb(132.0, 40.0, 30.0), rgb(96.0, 26.0, 40.0)][which as usize % 2];
    for j in 0..=rows {
        for i in 0..=sides {
            let (a, b) = (i as f32 / sides as f32 * TAU, j as f32 / rows as f32);
            let d = Vec3::new(a.cos() * (b * PI).sin(), (b * PI).cos(), a.sin() * (b * PI).sin());
            // доли: между ними глубокие складки, у хвостика ямка
            let fold = (a * ribs * 0.5).sin().abs().powf(0.45);
            let mut r = r0 * (0.86 + 0.14 * lerp(1.0, fold, (b * PI).sin()));
            r *= 1.0 - 0.20 * (-(b / 0.11).powi(2)).exp() - 0.06 * (-((1.0 - b) / 0.09).powi(2)).exp();
            r *= 1.0 + 0.05 * lump(d * 1.7, 1.0, 60 + which);
            // трещина: щель от носика вверх, рваная, края вывернуты
            let along = (b - (1.0 - split_long)) / split_long;
            let jag = 0.10 * lump(Vec3::new(b * 14.0, 1.0, 2.0), 1.0, 71 + which);
            let mut da = (a - split_a + PI).rem_euclid(TAU) - PI;
            da = (da + jag) * (b * PI).sin();
            let gape = 0.30 * (along.clamp(0.0, 1.0) * PI).sin().max(0.0).powf(0.7);
            let deep = if along > 0.0 && along < 1.0 { 1.0 - smooth(gape * 0.55, gape + 0.03, da.abs()) } else { 0.0 };
            let lip = (-((da.abs() - gape - 0.05) / 0.05).powi(2)).exp() * smooth(0.0, 0.2, along) * smooth(1.0, 0.85, along);
            r *= 1.0 - 0.24 * deep + 0.045 * lip;
            let blush = smooth(0.2, 0.8, 0.5 + 0.5 * (a - 0.6).cos() * (b * PI).sin() + 0.8 * lump(d * 2.0, 1.0, 80));
            let mut c = gold.lerp(red, blush);
            c = c.lerp(green, smooth(0.30, 0.04, b) * 0.85) * lerp(0.55, 1.0, fold);
            s.dot(d * r * Vec3::new(1.0, 1.08, 1.0), d, [b, a / TAU], [stuff::FRUIT, which as f32 * 0.37], c, deep);
        }
    }
    s.weave(0, sides as u32 + 1, rows as u32 + 1);
    s.smooth_from(0, 0);
    // хвостик и чашелистики
    let top = Vec3::Y * r0 * 0.86;
    let wood = |t: f32, _: f32| rgb(92.0, 72.0, 44.0) * (0.8 + 0.5 * t);
    let path: Vec<Vec3> = (0..5).map(|k| top + Vec3::new(0.010 * k as f32 * k as f32 * 0.35, 0.014 * k as f32 - 0.012, 0.002 * k as f32)).collect();
    s.tube(&path, |t| 0.0085 - 0.0035 * t + 0.004 * t.powi(6), if rough { 3 } else { 7 }, stuff::STRAW, 0.3, wood, true);
    for k in 0..5 {
        let a = k as f32 / 5.0 * TAU + 0.3;
        let o = Vec3::new(a.cos(), 0.0, a.sin());
        s.blade(top + o * 0.006, o + Vec3::Y * 0.25, o.cross(Vec3::Y), 0.062, 0.034, Vec3::new(0.0, -0.9, 0.0) + Vec3::Y * 0.35 * hash(k, 2, 3, 9), if rough { 1 } else { 4 }, stuff::LEAF, 0.2 * k as f32, rgb(104.0, 100.0, 46.0));
    }
    // лежит на боку, трещиной вверх
    let turn = Quat::from_rotation_y(0.4) * Quat::from_rotation_x([1.18, 0.95][which as usize % 2]);
    let mut s = s.turned(turn, Vec3::ZERO, 1.0);
    let low = s.pos.iter().fold(0f32, |m, p| m.min(p.y));
    s.bend(|p| p - Vec3::Y * (low + 0.012));
    s
}

/// Ракушка: 0 витая, 1 ребристый веер.
pub fn shell(which: u32, rough: bool) -> Shape {
    if which % 2 == 0 { whelk(rough) } else { scallop(rough) }
}

fn whelk(rough: bool) -> Shape {
    let mut s = Shape::default();
    let (rows, sides) = if rough { (30, 6) } else { (118, 16) };
    let turns = 5.4 * TAU;
    let k = 1.62f32.ln() / TAU;
    let last = (k * turns).exp();
    for j in 0..=rows {
        let q = j as f32 / rows as f32;
        // у вершины витки мелкие, и точек там нужно меньше
        let th = turns * q.powf(0.8);
        let g = (k * th).exp() / last;
        let lip = smooth(0.955, 1.0, q);
        for i in 0..=sides {
            let u = i as f32 / sides as f32 * TAU;
            // плечо витка с бугорками, книзу он вытянут в носик
            let knob = 0.17 * (-((u - 0.85) / 0.42).powi(2)).exp() * (0.5 + 0.5 * (th * 1.75).cos()).powf(1.6);
            let wide = 0.50 * (1.0 + knob) + 0.13 * lip * (0.5 + 0.5 * (u - 0.3).cos());
            let tall = if u > PI { 0.98 } else { 0.56 };
            let ro = Vec3::new((0.44 + wide * u.cos()) * g, (0.62 * u.sin() * tall * (1.0 + 0.10 * lip) + 1.95) * g, 0.0);
            let p = Quat::from_rotation_y(-th) * ro;
            let p = Vec3::new(p.x, -p.y, p.z);
            let n = Quat::from_rotation_y(-th) * Vec3::new(u.cos(), -u.sin(), 0.0);
            // полосы вдоль витка, на бугорках светлее
            let band = 0.5 + 0.5 * (u * 5.0 + 0.6 * (th * 2.0).sin()).sin();
            let mut c = rgb(186.0, 156.0, 122.0).lerp(rgb(98.0, 46.0, 32.0), 0.85 * smooth(0.35, 0.75, band) * smooth(0.0, 0.3, q));
            c = c.lerp(rgb(150.0, 84.0, 78.0), 0.5 * (1.0 - q)).lerp(rgb(206.0, 188.0, 162.0), (knob * 5.0).min(1.0) * 0.8);
            s.dot(p, n, [q, u / TAU], [stuff::SHELL, 0.2], c, smooth(0.80, 1.0, q));
        }
    }
    s.weave(0, sides as u32 + 1, rows as u32 + 1);
    s.smooth_from(0, 0);
    // лежит на боку, устьем к зрителю
    let s = s.turned(Quat::from_rotation_y(0.5) * Quat::from_rotation_z(1.36) * Quat::from_rotation_y(2.2), Vec3::ZERO, 1.0);
    seat(s, 0.175, 0.010)
}

fn scallop(rough: bool) -> Shape {
    let mut s = Shape::default();
    let (wide, rows) = if rough { (17, 6) } else { (68, 18) };
    let ribs = 11.0;
    for j in 0..=rows {
        let v = (j as f32 / rows as f32).powf(0.9);
        for i in 0..=wide {
            let u = i as f32 / wide as f32 * 2.0 - 1.0;
            let a = u * 1.16;
            // край по рёбрам волной
            let rib = (u * ribs * PI * 0.5 * 1.0).cos().abs();
            let r = v * (1.0 - 0.07 * u * u + 0.022 * rib * v);
            let dome = 0.36 * (v.powf(0.62) * (1.0 - v * 0.80) * 1.9) * (1.0 - 0.45 * u * u) + 0.045 * rib * v.sqrt();
            let p = Vec3::new(a.sin() * r, dome, a.cos() * r - 0.45);
            let grow = 0.5 + 0.5 * (v * 21.0 + 0.6 * lump(Vec3::new(u * 3.0, v * 3.0, 0.0), 1.0, 5)).sin();
            let c = rgb(196.0, 150.0, 128.0).lerp(rgb(132.0, 48.0, 48.0), smooth(0.02, 0.6, v) * (0.35 + 0.55 * grow)).lerp(rgb(212.0, 178.0, 156.0), 0.30 * rib);
            s.dot(p, Vec3::Y + p * 0.5, [v, u * 0.5 + 0.5], [stuff::SHELL, 0.7], c * lerp(0.50, 1.0, rib), 0.0);
        }
    }
    s.weave(0, wide as u32 + 1, rows as u32 + 1);
    s.smooth_from(0, 0);
    // ушки у замка
    for side in [-1.0f32, 1.0] {
        let base = s.pos.len() as u32;
        let first = s.index.len();
        for (x, z, y) in [(0.02, -0.47, 0.06), (0.33, -0.44, 0.02), (0.04, -0.34, 0.13), (0.27, -0.29, 0.05), (0.18, -0.25, 0.11)] {
            s.dot(Vec3::new(x * side, y, z), Vec3::Y, [0.1, 0.5 + x], [stuff::SHELL, 0.7], rgb(176.0, 122.0, 104.0), 0.0);
        }
        for t in [[0, 1, 2], [1, 3, 2], [2, 3, 4]] {
            s.tri(base + t[0], base + t[1], base + t[2]);
        }
        s.smooth_from(base as usize, first);
    }
    let s = s.turned(Quat::from_rotation_x(0.16) * Quat::from_rotation_z(0.10), Vec3::ZERO, 1.0);
    seat(s, 0.15, 0.012)
}

/// Подгоняет под длину и чуть вдавливает в песок.
fn seat(mut s: Shape, long: f32, sink: f32) -> Shape {
    let (lo, hi) = s.pos.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
    let k = long / (hi - lo).max_element();
    let mid = (lo + hi) * 0.5;
    s.bend(|p| Vec3::new(p.x - mid.x, p.y - lo.y, p.z - mid.z) * k - Vec3::Y * sink);
    s
}
