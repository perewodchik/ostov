//! Мир: земля, вода, трава и камни. Глыбы сколоты по случайным плоскостям.
pub mod flora;
pub mod critters;
pub mod land;
pub mod landmarks;
pub mod map;
pub mod plants;

use glam::{Vec2, Vec3};

/// Лес, великан, мангры и скалы сверху: где стоит и какого радиуса. Стволы пальм и камни-россыпи сюда не входят.
pub fn obstacles() -> Vec<(Vec2, f32)> {
    let mut v = landmarks::blocks();
    for k in [land::Kind::Kapok, land::Kind::Slim, land::Kind::Gnarl, land::Kind::Log, land::Kind::Mangrove] {
        for p in flora::woods().of(k) {
            let (s, c) = p.turn.sin_cos();
            for (a, b, r) in flora::solid(k, p.size) {
                // выше роста зверю не мешает
                for q in if a.y.abs() < 2.0 { [Some(a), (b.y < 2.2 / p.size).then_some(b)] } else { [None, None] }.into_iter().flatten() {
                    let q = q * p.size;
                    v.push((Vec2::new(p.at.x + c * q.x + s * q.z, p.at.z - s * q.x + c * q.z), r * p.size));
                }
            }
        }
    }
    v.push((map::GIANT, 2.4));
    v
}


pub fn hash(x: i32, y: i32, z: i32, seed: u32) -> f32 {
    let mut h = seed ^ 0x9E37_79B9;
    for v in [x, y, z] {
        h = (h ^ v as u32).wrapping_mul(0x85EB_CA6B);
        h ^= h >> 13;
        h = h.wrapping_mul(0xC2B2_AE35);
        h ^= h >> 16;
    }
    h as f32 / u32::MAX as f32
}

pub fn noise(p: Vec3, seed: u32) -> f32 {
    let i = p.floor();
    let f = p - i;
    let f = f * f * (Vec3::splat(3.0) - 2.0 * f);
    let i = i.as_ivec3();
    let c = |x: i32, y: i32, z: i32| hash(i.x + x, i.y + y, i.z + z, seed);
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let face = |z: i32| mix(mix(c(0, 0, z), c(1, 0, z), f.x), mix(c(0, 1, z), c(1, 1, z), f.x), f.y);
    mix(face(0), face(1), f.z)
}

pub fn fbm(p: Vec3, seed: u32) -> f32 {
    (0..4).map(|o| (noise(p * 2f32.powi(o) * 1.01, seed + o as u32) - 0.5) * 0.5f32.powi(o)).sum()
}

pub struct Rock {
    pub pos: Vec<Vec3>,
    pub normal: Vec<Vec3>,
    pub index: Vec<u32>,
}

/// Глыба размером `size`. Начало координат в середине верхней площадки, если камень
/// служит подставкой, иначе в середине подошвы.
pub fn rock(seed: u32, size: Vec3, stand: bool, detail: usize) -> Rock {
    let half = size * 0.5;
    let r = |i: i32| hash(i, 17, 5, seed);
    let mut planes: Vec<(Vec3, f32)> = (0..18)
        .map(|i| {
            let (a, y) = (r(i) * std::f32::consts::TAU, (if stand { 0.75 } else { 1.5 }) * r(i + 100) - 0.55);
            let n = Vec3::new(a.cos(), y, a.sin()).normalize();
            (n, 0.74 + 0.26 * r(i + 200))
        })
        .collect();
    planes.push((Vec3::Y, 0.92));
    planes.push((Vec3::NEG_Y, 0.9));
    let radius = |d: Vec3| -> f32 {
        // мягкий минимум по плоскостям: рёбра слегка обкатаны
        let k = 26.0;
        // дальше четырёх радиусов плоскость добавляет ровно ноль, а экспонента дорогая
        let s: f32 = planes.iter().map(|(n, h)| h / d.dot(*n).max(1e-3)).filter(|far| *far < 4.0).map(|far| (-k * far).exp()).sum();
        -(s.ln()) / k
    };
    let scale = size.max_element();
    let surface = |d: Vec3| -> Vec3 {
        let p = d * radius(d) * half;
        let rough = fbm(p * 5.0 / scale.min(4.0), seed) * 0.10 * scale.min(4.0);
        let chip = fbm(p * 14.0 / scale.min(4.0), seed + 9) * 0.03 * scale.min(4.0);
        let mut p = p + d * (rough + chip);
        if stand {
            // Верх стёсан: всё, что выше площадки, срезано, край чуть скруглён.
            let (cut, soft) = (0.52 * half.y, 0.10 * half.y);
            let over = ((p.y - cut) / soft).clamp(-1.0, 1.0);
            if over > -1.0 {
                let top = cut - 0.25 * soft * (1.0 - over).powi(2);
                p.y = top + fbm(Vec3::new(p.x, 0.0, p.z) * 3.0, seed + 5) * 0.03;
            }
        }
        p
    };
    let mut out = Rock { pos: vec![], normal: vec![], index: vec![] };
    let n = detail;
    let side = |face: usize| {
        let (mut pos, mut normal) = (vec![], vec![]);
        let axis = face / 2;
        let sign = if face % 2 == 0 { 1.0 } else { -1.0 };
        let dir = |i: f32, j: f32| {
            let mut v = Vec3::ZERO;
            v[axis] = sign;
            v[(axis + 1) % 3] = ((i / n as f32 * 2.0 - 1.0) * std::f32::consts::FRAC_PI_4).tan() * sign;
            v[(axis + 2) % 3] = ((j / n as f32 * 2.0 - 1.0) * std::f32::consts::FRAC_PI_4).tan();
            v.normalize()
        };
        for j in 0..=n {
            for i in 0..=n {
                let (i, j) = (i as f32, j as f32);
                pos.push(surface(dir(i, j)));
                let e = 0.6;
                let a = surface(dir(i + e, j)) - surface(dir(i - e, j));
                let b = surface(dir(i, j + e)) - surface(dir(i, j - e));
                normal.push(a.cross(b).normalize_or(Vec3::Y));
            }
        }
        (pos, normal)
    };
    // подробную глыбу лепят шесть потоков, по грани каждый: иначе игра открывается на десять секунд дольше
    let sides: Vec<_> = if n < 20 {
        (0..6).map(side).collect()
    } else {
        std::thread::scope(|s| {
            let side = &side;
            (0..6).map(|face| s.spawn(move || side(face))).collect::<Vec<_>>().into_iter().map(|h| h.join().unwrap()).collect()
        })
    };
    for (pos, normal) in sides {
        let base = out.pos.len() as u32;
        out.pos.extend(pos);
        out.normal.extend(normal);
        let w = n as u32 + 1;
        for j in 0..n as u32 {
            for i in 0..n as u32 {
                let q = base + i + j * w;
                out.index.extend([q, q + w, q + 1, q + 1, q + w, q + w + 1]);
            }
        }
    }
    let shift = if stand { surface(Vec3::Y).y } else { surface(Vec3::NEG_Y).y };
    for p in &mut out.pos {
        p.y -= shift;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rocks_look_outward_and_stay_in_size() {
        for seed in 0..40 {
            for stand in [true, false] {
                let size = Vec3::new(2.0, 0.6, 2.8);
                let r = rock(seed, size, stand, 24);
                assert!(r.pos.iter().chain(&r.normal).all(|v| v.is_finite()));
                assert!(r.pos.iter().all(|p| p.x.abs() < size.x && p.z.abs() < size.z));
                let mid = r.pos.iter().sum::<Vec3>() / r.pos.len() as f32;
                let out = r.pos.iter().zip(&r.normal).filter(|(p, n)| (**p - mid).dot(**n) > 0.0).count();
                assert!(out as f32 > 0.95 * r.pos.len() as f32, "зерно {seed}: {out} из {}", r.pos.len());
                // Godot: лицевая сторона по часовой стрелке
                let v = |i: u32| r.pos[i as usize];
                let vol: f32 = r.index.chunks(3).map(|t| v(t[0]).dot(v(t[1]).cross(v(t[2])))).sum();
                assert!(vol < 0.0, "камень вывернут");
            }
        }
    }

    #[test]
    fn a_stand_is_flat_on_top() {
        for seed in 0..40 {
            let r = rock(seed, Vec3::new(2.3, 1.15, 3.3), true, 56);
            // Вверх почти ничего не торчит, иначе живот задевал бы камень. Край может быть ниже.
            let top: Vec<f32> = r.pos.iter().filter(|p| p.x.abs() < 0.4 && p.z.abs() < 0.6 && p.y > -0.4).map(|p| p.y).collect();
            assert!(top.len() > 20);
            let (lo, hi) = top.iter().fold((0f32, 0f32), |(a, b), y| (a.min(*y), b.max(*y)));
            assert!(hi < 0.05 && lo > -0.25, "зерно {seed}: от {lo} до {hi}");
            assert!(r.pos.iter().all(|p| p.y < 0.06), "зерно {seed}: над площадкой что-то торчит");
        }
    }
}
