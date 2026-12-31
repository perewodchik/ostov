//! Земля у лагуны: высота, где растёт трава и где что стоит.
use crate::{fbm, hash, noise};
use glam::{Vec2, Vec3};
use std::cell::RefCell;
use std::collections::HashMap;

pub const WATER: f32 = -0.32;
/// Где стоят звери игроков. Вокруг этих мест земля ровная.
pub const PLACES: [Vec2; 4] = [Vec2::new(0.0, 0.0), Vec2::new(-3.4, -4.2), Vec2::new(3.0, -3.8), Vec2::new(-0.6, -8.4)];
const SIZE: f32 = 520.0;

fn flat(p: Vec2, f: f32, seed: u32) -> f32 {
    noise(Vec3::new(p.x * f, 0.37, p.y * f), seed) - 0.5
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Сколько метров до кромки воды: плюс на суше.
pub fn inland(p: Vec2) -> f32 {
    p.x + 8.2 + 3.4 * flat(p, 0.085, 3) + 1.3 * flat(p, 0.33, 4) + 0.35 * flat(p, 1.1, 5)
        // берег заворачивает: вода видна и за дальними местами
        - smooth(-14.0, -34.0, p.y) * 13.0
        - smooth(16.0, 40.0, p.y) * 6.0
}

pub fn height(p: Vec2) -> f32 {
    let d = inland(p);
    let beach = WATER + if d > 0.0 { 0.32 * smooth(0.0, 6.5, d) + 0.02 * d.min(3.0) } else { -(d.abs() * 0.075).min(2.6) - 0.10 * smooth(0.0, 2.0, -d) };
    let near = PLACES.iter().map(|c| c.distance(p)).fold(f32::MAX, f32::min);
    let calm = smooth(1.8, 5.0, near);
    let bumps = flat(p, 0.22, 7) * 0.42 + flat(p, 0.75, 8) * 0.13 + flat(p, 2.3, 9) * 0.045;
    let mut h = beach + bumps * calm * smooth(-1.0, 4.0, d) + flat(p, 1.7, 10) * 0.02;
    // холмы за спиной и горы за водой
    h += smooth(12.0, 60.0, d) * (3.0 + 7.0 * noise(Vec3::new(p.x * 0.028, 0.0, p.y * 0.028), 11));
    let r = p.length();
    let far = smooth(85.0, 230.0, r);
    if far > 0.0 {
        // хребты: каждая следующая октава сильнее там, где предыдущая уже подняла гребень
        let (mut sum, mut amp, mut keep, mut f) = (0.0, 0.5, 1.0, 0.0062);
        for o in 0..7 {
            let q = Vec3::new(p.x * f + o as f32 * 3.7, 0.0, p.y * f);
            let v = 1.0 - (2.0 * noise(q, 12 + o) - 1.0).abs();
            let v = v * v * keep;
            sum += v * amp;
            keep = (v * 1.9).clamp(0.0, 1.0);
            amp *= 0.52;
            f *= 2.07;
        }
        h += far * (sum * 74.0 - 9.0);
    }
    h
}

/// Почти то же, что [`height`], но в десятки раз быстрее: высоты через четверть метра посчитаны один раз и помнятся
/// плитками, между ними ровный скат. Расходится на сантиметр-другой: для диких зверей, у которых сотни точек на кадр.
pub fn about(p: Vec2) -> f32 {
    const STEP: f32 = 0.25;
    const N: usize = 8;
    thread_local!(static TILES: RefCell<HashMap<(i32, i32), [f32; (N + 1) * (N + 1)]>> = RefCell::default());
    let q = p / STEP;
    if !q.is_finite() || q.abs().max_element() > 1e6 {
        return height(p);
    }
    let cell = q.floor().as_ivec2();
    let (n, f) = (N as i32, q - q.floor());
    let tile = (cell.x.div_euclid(n), cell.y.div_euclid(n));
    let (i, j) = (cell.x.rem_euclid(n) as usize, cell.y.rem_euclid(n) as usize);
    TILES.with_borrow_mut(|all| {
        let t = all.entry(tile).or_insert_with(|| std::array::from_fn(|k| height(Vec2::new((tile.0 * n + (k % (N + 1)) as i32) as f32, (tile.1 * n + (k / (N + 1)) as i32) as f32) * STEP)));
        let at = |i: usize, j: usize| t[i + j * (N + 1)];
        let (a, b) = (at(i, j) + (at(i + 1, j) - at(i, j)) * f.x, at(i, j + 1) + (at(i + 1, j + 1) - at(i, j + 1)) * f.x);
        a + (b - a) * f.y
    })
}

/// Сколько метров до края мира: внутри плюс. Дальше края ни игрок, ни звери не ходят.
pub fn edge(p: Vec2) -> f32 {
    58.0 - p.distance(Vec2::new(-1.0, -4.0))
}

/// Густота травы: 0 голый песок, 1 луг.
pub fn grass(p: Vec2) -> f32 {
    let d = inland(p);
    let near = PLACES.iter().map(|c| c.distance(p)).fold(f32::MAX, f32::min);
    let patch = 0.5 + fbm(Vec3::new(p.x * 0.30, 0.0, p.y * 0.30), 21) * 1.5;
    let edge = smooth(2.2, 7.0, d + (patch - 0.5) * 5.5) * smooth(0.4, 1.4, d);
    // под ногами трава вытоптана
    (edge * smooth(0.0, 0.45, patch + 0.25) * (0.22 + 0.78 * smooth(0.9, 2.4, near + (patch - 0.5) * 1.2))).clamp(0.0, 1.0)
}

pub struct Terrain {
    pub pos: Vec<Vec3>,
    pub normal: Vec<Vec3>,
    /// x: трава, y: насколько близко камень, 1 у самой подошвы.
    pub kind: Vec<Vec2>,
    pub index: Vec<u32>,
}

fn normal(p: Vec2, e: f32) -> Vec3 {
    let f = |x: f32, y: f32| height(p + Vec2::new(x, y));
    Vec3::new(f(-e, 0.0) - f(e, 0.0), 2.0 * e, f(0.0, -e) - f(0.0, e)).normalize()
}

/// Сетка земли: у зверей частая, к горам редкая.
pub fn terrain(n: usize) -> Terrain {
    let at = |i: usize| {
        let u = i as f32 * 2.0 / n as f32 - 1.0;
        (u * 0.075 + u.abs().powf(1.6) * u * 0.925) * SIZE * 0.5
    };
    let mut t = Terrain { pos: vec![], normal: vec![], kind: vec![], index: vec![] };
    let mid = Vec2::new(-1.0, -4.0);
    let rocks = stones();
    let shade = |p: Vec2| {
        rocks.iter().map(|(c, size, ..)| {
            let out = p.distance(Vec2::new(c.x, c.z)) - (size.x + size.z) * 0.22;
            (-out.max(0.0) / (0.07 + 0.16 * size.y)).exp()
        }).fold(0.0, f32::max)
    };
    for j in 0..=n {
        for i in 0..=n {
            let p = mid + Vec2::new(at(i), at(j));
            let step = (at((i + 1).min(n)) - at(i.max(1) - 1)).abs().max(0.1);
            t.pos.push(Vec3::new(p.x, height(p), p.y));
            t.normal.push(normal(p, step * 0.35));
            t.kind.push(Vec2::new(grass(p), if p.length() < 32.0 { shade(p) } else { 0.0 }));
        }
    }
    let w = n as u32 + 1;
    for j in 0..n as u32 {
        for i in 0..n as u32 {
            let q = i + j * w;
            t.index.extend([q, q + 1, q + w, q + 1, q + w + 1, q + w]);
        }
    }
    t
}

/// Посадка: место, поворот вокруг вертикали, размер и случайное число.
#[derive(Clone, Copy, Debug)]
pub struct Plant {
    pub at: Vec3,
    pub turn: f32,
    pub size: f32,
    pub seed: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// Луговая трава.
    Meadow,
    /// Осока у воды.
    Sedge,
    Flower,
    Fern,
    /// Кокосовая пальма.
    Tree,
    /// Древовидный папоротник.
    TreeFern,
}

pub fn plant(kind: Kind) -> Vec<Plant> {
    let salt = kind as u32 * 101 + 31;
    let (step, reach): (f32, f32) = match kind {
        Kind::Meadow => (0.135, 21.0),
        Kind::Sedge => (0.26, 24.0),
        Kind::Flower => (0.55, 20.0),
        Kind::Fern => (1.9, 34.0),
        Kind::Tree => (4.6, 95.0),
        Kind::TreeFern => (5.2, 80.0),
    };
    let n = (reach / step) as i32;
    let mid = Vec2::new(-1.0, -4.0);
    let mut out = vec![];
    for j in -n..=n {
        for i in -n..=n {
            let r = |k: i32| hash(i, j, k, salt);
            // деревья отходят от клетки дальше, чем на её размер: рядов и кучек не видно
            let loose = if matches!(kind, Kind::Tree | Kind::TreeFern) { 2.6 } else { 1.0 };
            let p = mid + Vec2::new(i as f32 + (r(1) - 0.5) * loose, j as f32 + (r(2) - 0.5) * loose) * step;
            let away = p.distance(mid);
            if away > reach {
                continue;
            }
            let (g, d) = (grass(p), inland(p));
            let near = PLACES.iter().map(|c| c.distance(p)).fold(f32::MAX, f32::min);
            let clump = 0.5 + fbm(Vec3::new(p.x * 0.5, 0.0, p.y * 0.5), salt) * 1.6;
            let (chance, size) = match kind {
                // вдали травинок меньше, но они крупнее
                Kind::Meadow => (g * (0.85 + 0.3 * smooth(0.30, 0.62, clump)) * (1.0 - 0.72 * smooth(7.0, 20.0, away)), (0.62 + 0.90 * g * clump.clamp(0.1, 1.3)) * (0.80 + 0.70 * r(5) * r(8)) * (1.0 + 0.9 * smooth(7.0, 20.0, away))),
                Kind::Sedge => (smooth(-1.4, -0.3, d) * smooth(2.6, 1.0, d) * smooth(0.45, 0.70, clump) * smooth(2.0, 3.0, near), 0.7 + 0.6 * r(5)),
                Kind::Flower => (g * smooth(0.55, 0.80, clump) * 0.42 * smooth(1.5, 2.5, near), 0.55 + 0.5 * r(5)),
                Kind::Fern => (g * smooth(0.35, 0.6, clump) * 0.65 * smooth(3.2, 4.6, near), 0.65 + 0.7 * r(5)),
                // пальмы любят берег и стоят врозь, папоротники прячутся выше и гуще
                Kind::Tree => {
                    let grove = 0.5 + fbm(Vec3::new(p.x * 0.055, 1.0, p.y * 0.055), 91) * 1.7;
                    let shore = 1.0 - 0.75 * smooth(9.0, 40.0, d);
                    (smooth(3.6, 6.5, d) * smooth(9.0, 13.0, near) * (0.05 + 0.42 * smooth(0.42, 0.75, grove)) * shore, 0.62 + 0.75 * r(5).powf(0.8))
                }
                Kind::TreeFern => {
                    let grove = 0.5 + fbm(Vec3::new(p.x * 0.07, 2.0, p.y * 0.07), 92) * 1.7;
                    (smooth(8.0, 18.0, d) * smooth(10.0, 15.0, near) * (0.02 + 0.40 * smooth(0.45, 0.8, grove)), 0.55 + 1.0 * r(5))
                }
            };
            if r(3) < chance && (kind == Kind::Sedge || height(p) > WATER + 0.03) {
                out.push(Plant { at: Vec3::new(p.x, height(p), p.y), turn: r(4) * std::f32::consts::TAU, size: size * (0.85 + 0.3 * r(6)), seed: r(7) });
            }
        }
    }
    out
}

/// До какой высоты стволы твёрдые: выше не достаёт ни одна голова.
const REACH: f32 = 4.4;

/// Твёрдые стволы, кусками вдоль изгиба: низ, верх и толщина. Только там, куда можно дойти.
pub fn trunks() -> Vec<(Vec3, Vec3, f32)> {
    let mut out = vec![];
    for (kind, t) in [(Kind::Tree, crate::plants::PALM), (Kind::TreeFern, crate::plants::FERN)] {
        for p in plant(kind).iter().filter(|p| p.at.length() < 64.0) {
            let (s, c) = p.turn.sin_cos();
            let at = |k: f32| {
                let m = t.mid(k) * p.size;
                p.at + Vec3::new(c * m.x + s * m.z, m.y, -s * m.x + c * m.z)
            };
            let top = (REACH / (t.high() * p.size)).min(1.0);
            // внизу ствол гнётся слабее всего, поэтому первый кусок длинный
            let marks = [0.0, 0.34 * top, 0.68 * top, top];
            for w in marks.windows(2) {
                out.push((at(w[0]) - Vec3::Y * if w[0] == 0.0 { 0.3 } else { 0.0 }, at(w[1]), t.thick((w[0] + w[1]) * 0.5) * p.size + 0.01));
            }
        }
    }
    out
}

/// Камни: место подошвы, размер, поворот. Подошва опущена до самой низкой земли под камнем.
pub fn stones() -> Vec<(Vec3, Vec3, f32, u32)> {
    let mut out = vec![];
    let mut put = |x: f32, z: f32, size: Vec3, sink: f32, seed: u32| {
        let r = size.x.max(size.z) * 0.45;
        let low = (0..10).map(|k| height(Vec2::new(x, z) + Vec2::from_angle(k as f32 * 0.628) * r)).fold(height(Vec2::new(x, z)), f32::min);
        out.push((Vec3::new(x, low - size.y * sink, z), size, hash(seed as i32, 1, 1, 5) * std::f32::consts::TAU, seed));
    };
    // большие, расставлены рукой: у воды, в воде и по краям кадра
    for (i, (x, z, a, b)) in [
        (-8.6, -1.6, 1.9, 1.3), (-9.9, -3.0, 1.1, 0.7), (-11.6, -8.4, 3.0, 2.2), (-13.8, -6.4, 1.6, 1.0), (-7.6, -12.6, 2.2, 1.5), (4.9, -12.6, 2.6, 1.7),
        (7.4, -2.4, 1.7, 1.0), (-7.2, 4.8, 1.5, 0.9), (-18.5, -17.0, 5.4, 4.4), (-23.5, -9.5, 4.2, 3.0), (-15.0, 9.5, 3.4, 2.4), (9.8, -14.5, 3.6, 2.6), (3.4, 5.2, 1.3, 0.7),
    ].into_iter().enumerate() {
        put(x, z, Vec3::new(a, b, a * 0.8), 0.20, 40 + i as u32);
    }
    // мелочь собирается у кромки воды и возле больших
    for i in 0..230 {
        let r = |k: i32| hash(i, k, 77, 9);
        let p = if i % 3 == 0 {
            let z = -22.0 + 34.0 * r(1);
            let mut x = -8.0;
            for _ in 0..6 { x -= inland(Vec2::new(x, z)) - (r(2) * 3.0 - 1.2) }
            Vec2::new(x, z)
        } else {
            Vec2::new(-1.0, -4.0) + Vec2::from_angle(r(1) * 6.283) * (1.5 + 15.0 * r(2).sqrt())
        };
        if PLACES.iter().any(|c| c.distance(p) < 1.7) || !(-3.0..30.0).contains(&inland(p)) {
            continue;
        }
        let s = 0.05 + 0.30 * r(3).powi(3) + 0.05 * r(4);
        put(p.x, p.y, Vec3::new(s * 1.3, s * 0.8, s), 0.28, 100 + i as u32 % 12);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_quick_height_is_close_to_the_true_one() {
        let mut worst = 0.0f32;
        for i in 0..20_000 {
            let p = Vec2::new(hash(i, 1, 2, 7) - 0.5, hash(i, 3, 4, 7) - 0.5) * 120.0;
            worst = worst.max((about(p) - height(p)).abs());
        }
        assert!(worst < 0.03, "расходится на {worst} м");
        // через границу плитки без ступеньки
        for i in 0..400 {
            let z = i as f32 * 0.07 - 14.0;
            assert!((about(Vec2::new(-1e-4, z)) - about(Vec2::new(1e-4, z))).abs() < 1e-3);
        }
    }

    #[test]
    fn players_stand_on_flat_dry_ground() {
        for c in PLACES {
            for k in 0..40 {
                let p = c + Vec2::from_angle(k as f32) * (k as f32 / 40.0 * 1.5);
                let h = height(p);
                assert!(h > WATER + 0.15 && h.abs() < 0.13, "{c}: {h}");
            }
        }
    }

    #[test]
    fn stones_touch_the_ground() {
        for (at, size, ..) in stones() {
            assert!(at.y <= height(Vec2::new(at.x, at.z)) + 0.001 && at.y + size.y > WATER - 3.0);
        }
    }

    /// Твёрдый ствол не расходится с нарисованным: проверяем по кольцам сетки.
    #[test]
    fn trunks_follow_the_bark() {
        let bark = crate::plants::tree(false);
        let palm = plant(Kind::Tree);
        let hard = trunks();
        let mut seen = 0;
        for p in palm.iter().filter(|p| p.at.length() < 40.0).take(30) {
            let (s, c) = p.turn.sin_cos();
            for (v, uv) in bark.pos.iter().zip(&bark.uv).filter(|(v, uv)| uv[1] == 0.5 && uv[0] < 0.8 && v.y > 0.35) {
                let _ = uv;
                let v = *v * p.size;
                let v = p.at + Vec3::new(c * v.x + s * v.z, v.y, -s * v.x + c * v.z);
                if v.y - p.at.y > REACH - 0.1 {
                    continue;
                }
                let off = hard.iter().map(|(a, b, r)| {
                    let t = ((v - *a).dot(*b - *a) / (*b - *a).length_squared()).clamp(0.0, 1.0);
                    v.distance(a.lerp(*b, t)) - r
                }).fold(f32::MAX, f32::min);
                assert!(off.abs() < 0.10, "кора в {off} от твёрдого");
                seen += 1;
            }
        }
        assert!(seen > 1000, "{seen}");
    }

    #[test]
    fn plants_grow_where_they_should() {
        for k in [Kind::Meadow, Kind::Sedge, Kind::Flower, Kind::Fern, Kind::Tree, Kind::TreeFern] {
            let v = plant(k);
            assert!(v.len() > 20, "{k:?}: {}", v.len());
            assert!(v.iter().all(|p| (p.at.y - height(Vec2::new(p.at.x, p.at.z))).abs() < 1e-3));
            if k != Kind::Sedge {
                assert!(v.iter().all(|p| p.at.y > WATER), "{k:?} растёт в воде");
            }
        }
        assert!(plant(Kind::Meadow).len() < 60_000);
    }
}
