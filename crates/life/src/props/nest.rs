//! Гнёзда. Каждое лежит на своём куске земли, поэтому считается для места, а не общей сеткой:
//! подстилка и прутья сами повторяют неровности. Подстилку красит тот же шейдер, что и землю вокруг, и шва не видно.
use super::bones::{prey_skull, scrap};
use super::*;
use crate::kinds::*;
use crate::Nest;
use glam::Vec2;
use std::sync::OnceLock;
use world::land::{self, PLACES, Terrain};

/// Гнездо: вещи и земля под ними, от середины гнезда.
pub struct Bed {
    pub things: Shape,
    pub soil: Terrain,
}

/// Радиус гнезда игрока, м.
pub const HOME: f32 = 1.3;

/// Не растёт ли тут трава из-за гнезда: на подстилке она торчала бы сквозь прутья.
pub fn bald(p: Vec2) -> bool {
    static ALL: OnceLock<Vec<(Vec2, f32)>> = OnceLock::new();
    ALL.get_or_init(|| {
        let homes = PLACES.iter().map(|c| (*c, HOME * 1.12));
        crate::nests().iter().map(|n| (Vec2::new(n.at.x, n.at.z), n.r * if matches!(n.kind, TONKONOG | SKOK | HOHLACH) { 1.05 } else { 1.22 })).chain(homes).collect()
    }).iter().any(|(c, r)| c.distance_squared(p) < r * r)
}

struct Site {
    at: Vec3,
    r: f32,
    turn: f32,
}

impl Site {
    /// Точка у гнезда: угол, доля радиуса и сколько над землёй.
    fn on(&self, a: f32, k: f32, y: f32) -> Vec3 {
        self.lay(Vec3::new(a.cos() * self.r * k, y, a.sin() * self.r * k))
    }

    /// Кладёт на настоящую землю то, что лежало бы на ровной.
    fn lay(&self, p: Vec3) -> Vec3 {
        let (k, tall) = self.warp(p.z.atan2(p.x));
        let p = Vec3::new(p.x * k, if p.y > 0.0 { p.y * tall } else { p.y }, p.z * k);
        let ground = land::height(Vec2::new(p.x + self.at.x, p.z + self.at.z)) - self.at.y;
        p + Vec3::Y * ground
    }

    /// Ровных кругов звери не вьют: где-то край шире, где-то примят.
    fn warp(&self, a: f32) -> (f32, f32) {
        let q = |f: f32, s: u32| lump(Vec3::new(a.cos() * f + self.turn, 0.5, a.sin() * f), 1.0, s);
        (1.0 + 0.16 * q(1.1, 21) + 0.07 * q(3.0, 22), (1.0 + 0.75 * q(1.6, 23) + 0.35 * q(4.0, 24)).clamp(0.55, 1.4))
    }

    /// Подстилка: `rise` это сколько над землёй на угле и доле радиуса, `paint` меняет краски земли.
    fn soil(&self, far: f32, rough: bool, rise: impl Fn(f32, f32) -> f32, paint: impl Fn(f32, f32, &mut Vec2, &mut Vec2, &mut [f32; 4])) -> Terrain {
        let (rings, sides) = if rough { (6u32, 18u32) } else { (20, 48) };
        let mut t = Terrain::default();
        let point = |k: f32, a: f32| {
            let p = Vec2::new(a.cos(), a.sin()) * self.r * k * self.warp(a).0;
            let q = p + Vec2::new(self.at.x, self.at.z);
            // у края подстилка прячется под землю
            Vec3::new(q.x, land::height(q) + rise(k, a) - 0.05 * smooth(far * 0.88, far, k), q.y)
        };
        for j in 0..=rings {
            for i in 0..=sides {
                let (k, a) = (far * j as f32 / rings as f32, i as f32 / sides as f32 * TAU);
                let p = point(k, a);
                let e = 0.02;
                let radial = point(k + e, a) - point((k - e).max(0.001), a);
                let around = point(k.max(0.05), a + e) - point(k.max(0.05), a - e);
                let n = around.cross(radial).normalize_or(Vec3::Y);
                let from = t.pos.len();
                t.dot(Vec2::new(p.x, p.z), p.y, if n.y < 0.0 { -n } else { n });
                t.pos[from] -= self.at;
                let (mut kind, mut way, mut cover) = (t.kind[from], t.way[from], t.cover[from]);
                paint(k, a, &mut kind, &mut way, &mut cover);
                (t.kind[from], t.way[from], t.cover[from]) = (kind, way, cover);
            }
        }
        let w = sides + 1;
        for j in 0..rings {
            for i in 0..sides {
                let q = i + j * w;
                t.index.extend([q, q + 1, q + w, q + 1, q + w + 1, q + w]);
            }
        }
        // лицом вверх: проверяем на одном и переворачиваем все сразу
        let v = |k: usize| t.pos[t.index[k] as usize];
        let far = t.index.len() - 3;
        if (v(far + 1) - v(far)).cross(v(far + 2) - v(far)).y > 0.0 {
            t.index.chunks_mut(3).for_each(|c| c.swap(1, 2));
        }
        t
    }
}

/// Прутья по кругу: каждый лежит на валике и нырнул под соседей.
#[derive(Clone, Copy)]
struct Weave {
    many: usize,
    /// Где валик: доля радиуса, его полуширина и высота, м.
    ring: f32,
    wide: f32,
    high: f32,
    thick: [f32; 2],
    /// Длина прута в долях круга.
    span: [f32; 2],
    /// Насколько концы торчат.
    wild: f32,
}

fn wicker(s: &mut Shape, site: &Site, w: Weave, r: &mut Dice, rough: bool, tones: &[Vec3]) {
    let many = if rough { w.many / 5 } else { w.many };
    for i in 0..many {
        let a0 = r.f() * TAU;
        let span = r.range(w.span[0], w.span[1]) * if r.f() < 0.5 { 1.0 } else { -1.0 };
        // место на валике в разрезе: снаружи, сверху или внутри
        let phi = lerp(-0.35, PI + 0.25, (i as f32 + r.f()) / many as f32);
        let drift = r.both() * 0.9;
        let deep = r.range(0.90, 1.14);
        let steps = if rough { 4 } else { 7 };
        let stick = r.f().powi(3) * w.wild;
        let wave = r.f() * TAU;
        let path: Vec<Vec3> = (0..=steps).map(|k| {
            let t = k as f32 / steps as f32;
            let q = phi + drift * (t - 0.5) + 0.16 * (t * 9.0 + wave).sin();
            let a = a0 + span * (t - 0.5);
            // концы отходят от круга по прямой
            let off = stick * ((t - 0.5).abs() * 2.0).powi(4);
            let rad = w.ring * site.r + q.cos() * w.wide * deep + off;
            site.lay(Vec3::new(a.cos() * rad, (q.sin() * w.high * deep).max(-0.02) + off * 0.45 * r.0.count_ones() as f32 / 16.0, a.sin() * rad))
        }).collect();
        let c = tones[(r.f() * tones.len() as f32) as usize % tones.len()] * r.range(0.65, 1.15);
        let fat = lerp(w.thick[0], w.thick[1], r.f().powi(2)) * if rough { 2.0 } else { 1.0 };
        s.tube(&path, |t| fat * (1.0 - 0.55 * t), 3, stuff::STRAW, r.f(), |t, _| c * (0.8 + 0.3 * t), false);
    }
}

/// Валик под прутьями: закрывает щели, в которые было бы видно насквозь.
fn core(s: &mut Shape, site: &Site, w: Weave, rough: bool, c: Vec3) {
    let base = s.pos.len() as u32;
    let first = s.index.len();
    let (rings, sides) = if rough { (4u32, 16u32) } else { (9, 40) };
    for j in 0..=rings {
        for i in 0..=sides {
            let (q, a) = (lerp(-0.45, PI + 0.45, j as f32 / rings as f32), i as f32 / sides as f32 * TAU);
            let o = Vec3::new(a.cos(), 0.0, a.sin());
            let bump = 0.80 + 0.35 * lump(o * 6.0 + Vec3::Y * q, 1.0, 77);
            let p = o * (w.ring * site.r + q.cos() * w.wide * bump) + Vec3::Y * q.sin() * w.high * bump;
            s.dot(site.lay(p), o * q.cos() / w.wide + Vec3::Y * q.sin() / w.high, [a * 1.9, q * 0.3], [stuff::STRAW, 0.9], c * 0.62, 0.55);
        }
    }
    s.weave(base, sides + 1, rings + 1);
    s.smooth_from(base as usize, first);
}

/// Травяная выстилка: ленты по кругу, прижаты к земле.
#[allow(clippy::too_many_arguments)]
fn thatch(s: &mut Shape, site: &Site, many: usize, from: f32, to: f32, y: impl Fn(f32) -> f32, len: [f32; 2], wide: f32, loose: f32, r: &mut Dice, rough: bool, tones: &[Vec3]) {
    let many = if rough { many / 5 } else { many };
    for _ in 0..many {
        let k = lerp(from, to, r.f().powf(0.8));
        let a = r.f() * TAU;
        let len = r.range(len[0], len[1]);
        let turn = if r.f() < 0.8 { 1.0 } else { -1.0 };
        let steps = if rough { 2 } else { 5 };
        let out = loose * r.both();
        let c = tones[(r.f() * tones.len() as f32) as usize % tones.len()] * r.range(0.70, 1.15);
        let base = s.pos.len() as u32;
        let wide = wide * r.range(0.7, 1.3) * if rough { 2.6 } else { 1.0 };
        let seed = r.f();
        let hop = r.f() * loose * 0.18;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let k2 = (k + out * t * t * len / site.r).max(0.02);
            let b = a + turn * len * t / (site.r * k.max(0.35));
            let h = y(k2) + 0.006 + 0.012 * seed + hop * (t * PI).sin() + loose * 0.10 * t * t * seed;
            let p = site.on(b, k2, h);
            let o = Vec3::new(b.cos(), 0.0, b.sin());
            let w = wide * 0.5 * (1.0 - t.powi(3)).max(0.05) * (0.6 + 1.4 * t).min(1.0);
            for q in [-1.0f32, 1.0] {
                s.dot(p + o * w * q, Vec3::Y + o * q * 0.35, [t, 0.5 + 0.5 * q], [stuff::STRAW, seed], c, 1.0);
            }
        }
        s.weave(base, 2, steps as u32 + 1);
    }
}

/// Сухая трава внахлёст, как бросили: мягкий пол гнезда.
fn litter(s: &mut Shape, site: &Site, many: usize, far: f32, r: &mut Dice, rough: bool, tones: &[Vec3]) {
    for _ in 0..if rough { many / 6 } else { many } {
        let (a, k) = (r.f() * TAU, far * r.f().sqrt());
        let mid = Vec3::new(a.cos() * site.r * k, 0.0, a.sin() * site.r * k);
        let way = r.f() * TAU;
        let len = r.range(0.12, 0.30);
        let bend = r.both() * 1.0;
        let c = tones[(r.f() * tones.len() as f32) as usize % tones.len()] * r.range(0.40, 1.0);
        let wide = r.range(0.005, 0.012) * if rough { 3.0 } else { 1.0 };
        let (up, seed) = (0.008 + 0.022 * r.f(), r.f());
        let base = s.pos.len() as u32;
        let steps = if rough { 1 } else { 3 };
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let d = way + bend * (t - 0.5);
            let p = mid + Vec3::new(d.cos(), 0.0, d.sin()) * len * (t - 0.5) + Vec3::Y * (up + 0.012 * (t * PI).sin());
            let side = Vec3::new(-d.sin(), 0.0, d.cos());
            for q in [-1.0f32, 1.0] {
                s.dot(site.lay(p + side * wide * 0.5 * q * (1.0 - 0.8 * t * t)), Vec3::Y + side * q * 0.4, [t, 0.5 + 0.5 * q], [stuff::STRAW, seed], c, 1.0);
            }
        }
        s.weave(base, 2, steps as u32 + 1);
    }
}

fn eggs(s: &mut Shape, site: &Site, many: usize, long: f32, y: f32, c: Vec3, seed: f32, rough: bool) {
    for i in 0..many {
        let a = i as f32 / many as f32 * TAU + 0.5;
        let k = if many == 1 { 0.0 } else { long * 0.46 * (many as f32 / 2.6).max(1.0) / site.r };
        let r = Vec3::new(long * 0.37, long * 0.5, long * 0.37);
        let at = site.on(a, k, y + r.x * 0.86);
        let lean = Quat::from_rotation_y(-a) * Quat::from_rotation_z(1.25 + 0.2 * (i % 2) as f32);
        let base = s.pos.len();
        s.ball(at, lean, r, if rough { 7 } else { 18 }, if rough { 5 } else { 12 }, stuff::EGG, seed + 0.01 * i as f32, |_| c);
        // острый конец уже тупого
        for p in &mut s.pos[base..] {
            let d = lean.inverse() * (*p - at);
            let thin = 1.0 - 0.20 * (d.y / r.y).clamp(-1.0, 1.0);
            *p = at + lean * Vec3::new(d.x * thin, d.y, d.z * thin);
        }
    }
}

/// Клок шерсти: завитки из одной кучки.
fn tuft(s: &mut Shape, at: Vec3, size: f32, c: Vec3, r: &mut Dice, rough: bool) {
    for i in 0..if rough { 4 } else { 26 } {
        let o = r.dir() * Vec3::new(1.0, 0.45, 1.0);
        let dir = (Vec3::new(o.x, o.y.abs() * 0.8 + 0.12, o.z)).normalize();
        let curl = Vec3::new(-dir.z, -0.9, dir.x) * r.range(0.9, 2.0);
        s.blade(at + o * size * 0.10, dir, dir.cross(Vec3::Y).normalize_or(Vec3::X), size * r.range(0.6, 1.1), size * if rough { 0.4 } else { 0.085 }, curl, if rough { 2 } else { 5 }, stuff::FLUFF, r.f(), c * (0.75 + 0.05 * (i % 8) as f32));
    }
}

/// Перо-пушинка: изогнутый листок с пухом у корня.
fn feather(s: &mut Shape, at: Vec3, turn: f32, len: f32, c: Vec3, seed: f32, rough: bool) {
    let d = Vec3::new(turn.sin(), 0.28, turn.cos());
    s.blade(at, d, d.cross(Vec3::Y).normalize(), len, len * 0.30, Vec3::new(0.0, -0.62, 0.0), if rough { 1 } else { 6 }, stuff::FEATHER, seed, c);
}

fn weed(s: &mut Shape, site: &Site, a: f32, k: f32, len: f32, y: impl Fn(f32) -> f32, r: &mut Dice, rough: bool) {
    let steps = if rough { 4 } else { 14 };
    let way = r.f() * TAU;
    let (mut p, mut d) = (Vec2::new(a.cos(), a.sin()) * site.r * k, way);
    let base = s.pos.len() as u32;
    let wide = r.range(0.035, 0.065);
    let bend = r.both() * 2.4;
    let c = rgb(88.0, 74.0, 28.0).lerp(rgb(46.0, 62.0, 24.0), r.f());
    let seed = r.f();
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let side = Vec2::new(-d.sin(), d.cos());
        for q in [-1.0f32, 1.0] {
            let w = wide * 0.5 * (0.35 + 1.2 * t).min(1.0) * (1.0 - t.powi(4)).max(0.1) * (1.0 + 0.35 * (t * 26.0 + q).sin());
            let e = p + side * w * q;
            let ruff = 0.010 + 0.012 * (t * 31.0 + q * 1.6 + seed * 9.0).sin();
            let g = site.lay(Vec3::new(e.x, y(e.length() / site.r) + 0.012 + ruff, e.y));
            s.dot(g, Vec3::new(side.x * q * 0.5, 1.0, side.y * q * 0.5), [t, 0.5 + 0.5 * q], [stuff::WEED, seed], c, 1.0);
        }
        d += bend / steps as f32 + 0.9 * (t * 9.0 + seed * 20.0).sin() / steps as f32;
        p += Vec2::new(d.cos(), d.sin()) * len / steps as f32;
    }
    s.weave(base, 2, steps as u32 + 1);
}

fn dry() -> [Vec3; 4] {
    [rgb(190.0, 162.0, 100.0), rgb(160.0, 134.0, 82.0), rgb(206.0, 184.0, 128.0), rgb(132.0, 122.0, 66.0)]
}

/// Гнездо вида на его месте.
pub fn nest(n: &Nest, rough: bool) -> Bed {
    let site = Site { at: n.at, r: n.r, turn: n.turn };
    let mut s = Shape::default();
    let mut r = Dice::new(n.kind as u32 * 71 + (n.turn * 100.0) as u32);
    let straw = dry();
    let bark = [rgb(104.0, 78.0, 54.0), rgb(84.0, 64.0, 48.0), rgb(134.0, 108.0, 78.0), rgb(120.0, 112.0, 98.0), rgb(166.0, 140.0, 90.0)];
    // земля под гнездом: травы нет, утоптано
    let bare = |kind: &mut Vec2, way: &mut Vec2, k: f32, far: f32, much: f32| {
        // у самого края всё уже как вокруг: там подстилка ныряет под землю
        let m = smooth(far * 0.86, far * 0.60, k);
        kind.x *= 1.0 - m;
        way.x = way.x.max(m * much);
    };
    let soil = match n.kind {
        TONKONOG | SKOK | HOHLACH => {
            // под прутьями прелая труха
            let high = match n.kind { TONKONOG => 0.20, HOHLACH => 0.17, _ => 0.12 };
            let w = Weave { many: match n.kind { TONKONOG => 185, _ => 185 }, ring: 0.80, wide: n.r * 0.23, high, thick: if n.kind == SKOK { [0.0025, 0.0055] } else { [0.0050, 0.0125] }, span: [0.6, 1.9], wild: if n.kind == SKOK { 0.05 } else { 0.14 } };
            core(&mut s, &site, w, rough, rgb(86.0, 70.0, 46.0));
            let tones: &[Vec3] = if n.kind == SKOK { &straw } else { &bark };
            wicker(&mut s, &site, w, &mut r, rough, tones);
            // чаша выстлана мягким
            let cup = move |k: f32| 0.012 + high * 0.80 * smooth(0.42, 0.80, k) * smooth(1.10, 0.86, k);
            litter(&mut s, &site, 220, 0.66, &mut r, rough, &straw);
            thatch(&mut s, &site, 200, 0.40, 0.84, cup, [0.10, 0.10 + n.r * 0.34], 0.011, 0.16, &mut r, rough, &straw);
            let (long, c, seed) = match n.kind {
                TONKONOG => (0.195, rgb(176.0, 200.0, 206.0), 0.15),
                HOHLACH => (0.155, rgb(94.0, 176.0, 172.0), 0.45),
                _ => (0.090, rgb(236.0, 214.0, 178.0), 0.75),
            };
            eggs(&mut s, &site, n.eggs as usize, long, 0.022, c, seed, rough);
            let down = match n.kind { TONKONOG => rgb(214.0, 220.0, 226.0), HOHLACH => rgb(28.0, 140.0, 160.0), _ => rgb(222.0, 160.0, 98.0) };
            for i in 0..7 {
                let (a, k) = (r.f() * TAU, r.range(0.42, 1.12));
                let at = site.on(a, k, cup(k) + 0.012);
                if n.kind == SKOK { tuft(&mut s, at, 0.055, down, &mut r, rough) } else { feather(&mut s, at, r.f() * TAU, r.range(0.10, 0.19), if i % 3 == 0 && n.kind == HOHLACH { rgb(236.0, 70.0, 84.0) } else { down }, r.f(), rough) }
            }
            site.soil(1.40, rough, |k, _| 0.014 * smooth(1.4, 1.0, k), |k, _, kind, way, cover| {
                bare(kind, way, k, 1.40, 0.35);
                cover[0] = cover[0].max(0.86 * smooth(1.15, 0.85, k));
            })
        }
        LOPUH | VALUN => {
            // лёжка: трава примята по кругу, по краю отжата валиком
            let lift = |k: f32| 0.10 * (-((k - 0.96) / 0.17).powi(2)).exp();
            let fresh = [rgb(122.0, 126.0, 58.0), rgb(150.0, 140.0, 74.0), rgb(176.0, 156.0, 92.0), rgb(98.0, 106.0, 46.0)];
            thatch(&mut s, &site, if n.kind == VALUN { 330 } else { 280 }, 0.45, 1.12, |k| 0.012 + lift(k), [0.16, 0.36], 0.017, 0.75, &mut r, rough, &fresh);
            litter(&mut s, &site, if n.kind == VALUN { 1150 } else { 820 }, 1.02, &mut r, rough, &fresh);
            // стебли по краю склонились наружу
            for i in 0..if rough { 26 } else { 150 } {
                let a = i as f32 * 2.399 + r.f() * 0.3;
                let o = Vec3::new(a.cos(), 0.0, a.sin());
                let at = site.on(a, r.range(0.92, 1.16), 0.02);
                let dir = o * r.range(0.35, 1.1) + Vec3::Y * r.range(0.35, 0.9) + r.dir() * 0.3;
                s.blade(at, dir, dir.cross(Vec3::Y).normalize_or(Vec3::X), r.range(0.16, 0.36), if rough { 0.030 } else { 0.011 }, -Vec3::Y * 1.5 + o * 0.3, if rough { 2 } else { 4 }, stuff::STRAW, r.f(), fresh[i % 4] * r.range(0.8, 1.1));
            }
            for i in 0..if n.kind == LOPUH { 9 } else { 8 } {
                let (a, k) = (r.f() * TAU, r.range(0.25, 1.0));
                let at = site.on(a, k, 0.03 + lift(k));
                if n.kind == LOPUH {
                    tuft(&mut s, at, r.range(0.07, 0.12), if i % 3 == 0 { rgb(240.0, 226.0, 200.0) } else { rgb(172.0, 156.0, 112.0) }, &mut r, rough);
                } else {
                    // сброшенный щиток
                    let q = Quat::from_rotation_y(r.f() * TAU) * Quat::from_rotation_x(0.35 * r.both());
                    s.ball(at, q, Vec3::new(0.062, 0.011, 0.055) * r.range(0.7, 1.4), 6, if rough { 2 } else { 6 }, stuff::SCUTE, r.f(), |d| rgb(96.0, 104.0, 78.0) * (0.7 + 0.5 * d.y));
                }
            }
            site.soil(1.36, rough, |k, _| 0.010 * smooth(1.36, 1.0, k) + 0.45 * lift(k), |k, _, kind, _, cover| {
                // трава под лёжкой живая, только стёртая
                let m = smooth(1.17, 0.80, k);
                kind.x = lerp(kind.x.min(1.0), 0.34, m);
                kind.y = kind.y.max(0.45 * m);
                cover[0] = cover[0].max(0.70 * m);
            })
        }
        PLESKUN => {
            // лежбище: ямка в сыром песке, валик со следами боков, водоросли
            let rim = |k: f32, a: f32| {
                let gap = 0.55 + 0.45 * smooth(-0.5, 0.3, (a - 0.8).cos()) + 0.45 * lump(Vec3::new(a.cos() * 2.5, 1.0, a.sin() * 2.5), 1.0, 33);
                // ласты протащили по валику борозды
                let drag = 1.0 + 0.55 * lump(Vec3::new(a.cos() * k * 7.0, 2.0, a.sin() * k * 7.0), 1.0, 36) + 0.35 * lump(Vec3::new(a * 9.0, k * 2.0, 0.0), 1.0, 37) * smooth(3.0, 2.6, a.abs());
                0.125 * gap * drag * (-((k - 1.0) / 0.23).powi(2)).exp() + 0.012 * smooth(1.55, 1.2, k)
            };
            for _ in 0..9 {
                let a = r.f() * TAU;
                let k = r.range(0.55, 1.25);
                let len = r.range(0.35, 0.95);
                weed(&mut s, &site, a, k, len, |k| rim(k, a), &mut r, rough);
            }
            for i in 0..4 {
                let (a, k) = (r.f() * TAU, r.range(0.3, 1.2));
                s.add(&shell(1 - i / 3, true).turned(Quat::from_rotation_y(r.f() * TAU), site.on(a, k, rim(k, a)), 0.62));
                if !rough && i == 0 {
                    s.add(&shell(1, false).turned(Quat::from_rotation_y(r.f() * TAU), site.on(a + 2.0, 0.8, rim(0.8, a + 2.0)), 0.8));
                }
            }
            site.soil(1.60, rough, rim, |k, a, kind, way, cover| {
                bare(kind, way, k, 1.60, 0.25);
                // внутри сыро и темно
                let m = smooth(0.98, 0.62, k + 0.10 * lump(Vec3::new(a.cos() * 3.0, k * 3.0, a.sin() * 3.0), 1.0, 35));
                cover[0] = lerp(cover[0], 0.35, m);
                kind.y = kind.y.max(0.80 * m);
                cover[1] *= 1.0 - m;
            })
        }
        _ => {
            // логово: выскребли яму, землю выгребли назад горой, вокруг кости
            let heap = |k: f32, a: f32| {
                let back = smooth(-0.35, 0.75, (a - site.turn).cos());
                let lumpy = 1.0 + 0.9 * lump(Vec3::new(a.cos() * k * 2.4, 0.5, a.sin() * k * 2.4), 1.0, 39);
                n.r * (0.27 * back + 0.045) * (-((k - 1.04) / 0.27).powi(2)).exp() * lumpy + 0.010 * smooth(1.75, 1.4, k)
            };
            let k0 = n.r / 1.1;
            for i in 0..11 {
                let a = site.turn + PI + r.both() * 2.3;
                let k = r.range(0.35, 1.35);
                scrap(&mut s, site.on(a, k, heap(k, a) + 0.018), r.f() * TAU, r.range(0.16, 0.34) * k0.max(0.8), i, rough);
            }
            let a = site.turn + PI + 0.7;
            s.add(&prey_skull(site.on(a, 1.02, heap(1.02, a) + 0.045), a + 0.4, 0.17, rough));
            let a = site.turn + PI - 1.0;
            s.add(&prey_skull(site.on(a, 0.72, heap(0.72, a) + 0.035), a - 1.2, 0.13, rough));
            let fur = if n.kind == SHNYR { [rgb(200.0, 96.0, 44.0), rgb(110.0, 116.0, 120.0)] } else { [rgb(120.0, 34.0, 30.0), rgb(62.0, 52.0, 60.0)] };
            for i in 0..5 {
                let (a, k) = (r.f() * TAU, r.range(0.3, 1.1));
                tuft(&mut s, site.on(a, k, heap(k, a) + 0.01), 0.09, fur[i % 2], &mut r, rough);
            }
            // корешки торчат из вырытого
            for _ in 0..if rough { 4 } else { 16 } {
                let a = site.turn + r.both() * 0.9;
                let at = site.on(a, r.range(0.82, 1.0), heap(0.92, a) * r.range(0.5, 1.0));
                let o = -Vec3::new(a.cos(), 0.0, a.sin()) + r.dir() * 0.6;
                let mut p = at;
                let path: Vec<Vec3> = (0..5).map(|k| { let q = p; p += (o + Vec3::Y * (0.4 - 0.5 * k as f32)) * 0.035; q }).collect();
                s.tube(&path, |t| 0.0045 * (1.0 - 0.7 * t), 3, stuff::STRAW, r.f(), |_, _| bark[1], false);
            }
            site.soil(1.78, rough, heap, |k, a, kind, way, _| {
                bare(kind, way, k, 1.78, 0.95);
                // свежая земля темнее: на дне и на горе за ним
                kind.y = kind.y.max(0.75 * smooth(0.95, 0.35, k)).max(0.30 * smooth(1.35, 1.0, k) * smooth(0.0, 0.8, (a - site.turn).cos()));
            })
        }
    };
    Bed { things: s, soil }
}

/// Насколько венок гнезда игрока поднимает то, что на него упало, м над землёй. Вне гнёзд 0.
pub fn straw(p: Vec2) -> f32 {
    let one = |(slot, c): (usize, &Vec2)| {
        let site = Site { at: Vec3::ZERO, r: HOME, turn: slot as f32 };
        let d = p - *c;
        let (wide, tall) = site.warp(d.y.atan2(d.x));
        let k = d.length() / (HOME * wide);
        if k > 1.3 { 0.0 } else { crown(k) * tall }
    };
    PLACES.iter().enumerate().map(one).fold(0.0, f32::max)
}

/// Верх венка на доле радиуса `k`.
fn crown(k: f32) -> f32 {
    0.012 + 0.112 * (1.0 - ((k - 1.0) / 0.165).powi(2)).max(0.0).sqrt()
}

/// Гнездо игрока вокруг его места: мягкий низкий венок, внутри просторно, и зверя он не закрывает.
pub fn home(slot: usize, rough: bool) -> Bed {
    let c = PLACES[slot.min(3)];
    let site = Site { at: Vec3::new(c.x, land::height(c), c.y), r: HOME, turn: slot as f32 };
    let mut s = Shape::default();
    let mut r = Dice::new(slot as u32 * 19 + 401);
    let straw = dry();
    let w = Weave { many: 210, ring: 1.0, wide: 0.15, high: 0.105, thick: [0.0035, 0.0085], span: [0.25, 1.0], wild: 0.10 };
    core(&mut s, &site, w, rough, rgb(104.0, 88.0, 58.0));
    wicker(&mut s, &site, w, &mut r, rough, &[rgb(150.0, 122.0, 82.0), rgb(116.0, 92.0, 64.0), straw[0], straw[2]]);
    thatch(&mut s, &site, 370, 0.86, 1.14, crown, [0.14, 0.38], 0.011, 0.14, &mut r, rough, &straw);
    litter(&mut s, &site, 1350, 0.94, &mut r, rough, &[straw[0], straw[1], straw[3], rgb(120.0, 100.0, 66.0)]);
    // по краю стебли торчат наружу, как легли
    for i in 0..if rough { 20 } else { 120 } {
        let a = i as f32 * 2.399 + r.f() * 0.3;
        let o = Vec3::new(a.cos(), 0.0, a.sin());
        let at = site.on(a, r.range(0.98, 1.17), 0.05);
        let dir = o * r.range(0.2, 1.0) + Vec3::Y * r.range(0.05, 0.6) + r.dir() * 0.7;
        s.blade(at, dir, dir.cross(Vec3::Y).normalize_or(Vec3::X), r.range(0.10, 0.26), if rough { 0.026 } else { 0.010 }, -Vec3::Y * 1.6, if rough { 1 } else { 3 }, stuff::STRAW, r.f(), straw[i % 4] * r.range(0.6, 1.0));
    }
    // зелёные веточки и пух
    for i in 0..if rough { 6 } else { 15 } {
        let a = i as f32 * 2.399 + r.f();
        let o = Vec3::new(a.cos(), 0.0, a.sin());
        let at = site.on(a, 1.02 + 0.08 * r.both(), 0.10);
        let along = o.cross(Vec3::Y) * if r.f() < 0.5 { 1.0 } else { -1.0 };
        for k in 0..5 {
            let q = if k % 2 == 0 { 1.0 } else { -1.0 };
            let d = along + o * 0.55 * q + Vec3::Y * 0.28;
            s.blade(at + along * 0.028 * k as f32 + Vec3::Y * 0.006, d, d.cross(Vec3::Y).normalize(), 0.085 - 0.007 * k as f32, 0.026, -Vec3::Y * 0.8, if rough { 1 } else { 3 }, stuff::LEAF, r.f(), rgb(92.0, 122.0, 50.0) * r.range(0.8, 1.2));
        }
    }
    for i in 0..9 {
        let a = r.f() * TAU;
        let k = r.range(0.82, 1.14);
        feather(&mut s, site.on(a, k, crown(k) + 0.012), r.f() * TAU, r.range(0.09, 0.15), if i % 4 == 0 { rgb(232.0, 168.0, 150.0) } else { rgb(236.0, 230.0, 216.0) }, r.f(), rough);
    }
    let soil = site.soil(1.36, rough, |k, _| 0.008 * smooth(1.36, 1.1, k), |k, _, kind, _, cover| {
        let m = smooth(1.17, 0.85, k);
        kind.x *= 1.0 - m;
        cover[0] = cover[0].max(0.80 * smooth(1.10, 0.80, k));
    });
    Bed { things: s, soil }
}
