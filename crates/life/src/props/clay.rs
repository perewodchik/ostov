//! Глина: форма задана расстоянием до поверхности, а сетка выходит сама. Так лепятся черепа, у которых
//! сквозные дуги, глазницы и ямки, и трубками их не собрать.
use super::Shape;
use glam::Vec3;

/// Шар, вытянутый по осям.
pub fn egg(p: Vec3, c: Vec3, r: Vec3) -> f32 {
    let q = p - c;
    let k = (q / r).length();
    if k < 1e-4 { -r.min_element() } else { k * (k - 1.0) / (q / (r * r)).length() }
}

/// Палочка, у которой концы разной толщины.
pub fn stick(p: Vec3, a: Vec3, b: Vec3, ra: f32, rb: f32) -> f32 {
    let (q, d) = (p - a, b - a);
    let t = (q.dot(d) / d.length_squared()).clamp(0.0, 1.0);
    (q - d * t).length() - (ra + (rb - ra) * t)
}

/// Слить: чем больше `k`, тем мягче стык.
pub fn join(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

/// Вырезать `b` из `a`.
pub fn carve(a: f32, b: f32, k: f32) -> f32 {
    -join(-a, b, k)
}

/// Сетка поверхности `f` внутри коробки: по точке на каждую клетку, через которую она проходит.
/// Что целиком ниже `floor`, выбрасывается: оно под землёй.
pub fn cast(f: &dyn Fn(Vec3) -> f32, lo: Vec3, hi: Vec3, cell: f32, floor: f32, stuff: f32, seed: f32, tone: &dyn Fn(Vec3) -> Vec3) -> Shape {
    let n = ((hi - lo) / cell).ceil().as_uvec3() + 1;
    let (nx, ny, nz) = (n.x as usize + 1, n.y as usize + 1, n.z as usize + 1);
    let at = |x: usize, y: usize, z: usize| lo + Vec3::new(x as f32, y as f32, z as f32) * cell;
    let id = |x: usize, y: usize, z: usize| x + nx * (y + ny * z);
    let mut v = vec![0f32; nx * ny * nz];
    for z in 0..nz {
        for y in 0..ny {
            for x in 0..nx {
                v[id(x, y, z)] = f(at(x, y, z));
            }
        }
    }
    let mut s = Shape::default();
    let mut own = vec![u32::MAX; v.len()];
    let e = cell * 0.35;
    let slope = |p: Vec3| {
        let g = |d: Vec3| f(p + d * e) - f(p - d * e);
        Vec3::new(g(Vec3::X), g(Vec3::Y), g(Vec3::Z)) / (2.0 * e)
    };
    let size = (hi - lo).max_element();
    for z in 0..nz - 1 {
        for y in 0..ny - 1 {
            for x in 0..nx - 1 {
                let (mut mid, mut many) = (Vec3::ZERO, 0.0);
                for (a, b) in EDGES {
                    let (a, b) = ([x + a[0], y + a[1], z + a[2]], [x + b[0], y + b[1], z + b[2]]);
                    let (va, vb) = (v[id(a[0], a[1], a[2])], v[id(b[0], b[1], b[2])]);
                    if (va < 0.0) != (vb < 0.0) {
                        mid += at(a[0], a[1], a[2]).lerp(at(b[0], b[1], b[2]), va / (va - vb));
                        many += 1.0;
                    }
                }
                if many == 0.0 {
                    continue;
                }
                let mut p = mid / many;
                // ближе к настоящей поверхности: края глазниц и гребни выходят острее
                for _ in 0..2 {
                    let g = slope(p);
                    let step = g * f(p) / g.length_squared().max(0.05);
                    p -= step.clamp_length_max(cell * 0.4);
                }
                let g = slope(p).normalize_or(Vec3::Y);
                // насколько место открыто: во впадинах и глазницах темно
                let mut shut = 0.0;
                for (k, d) in [0.03, 0.07, 0.14].into_iter().enumerate() {
                    let d = d * size;
                    shut += (1.0 - f(p + g * d) / d).clamp(0.0, 1.5) * [0.35, 0.40, 0.45][k];
                }
                own[id(x, y, z)] = s.dot(p, g, [p.z, p.x], [stuff, seed], tone(p), (1.0 - 0.85 * shut).clamp(0.05, 1.0));
            }
        }
    }
    for z in 1..nz - 1 {
        for y in 1..ny - 1 {
            for x in 1..nx - 1 {
                let here = v[id(x, y, z)] < 0.0;
                for (there, quad) in [
                    (id(x + 1, y, z), [id(x, y - 1, z - 1), id(x, y, z - 1), id(x, y, z), id(x, y - 1, z)]),
                    (id(x, y + 1, z), [id(x - 1, y, z - 1), id(x, y, z - 1), id(x, y, z), id(x - 1, y, z)]),
                    (id(x, y, z + 1), [id(x - 1, y - 1, z), id(x, y - 1, z), id(x, y, z), id(x - 1, y, z)]),
                ] {
                    if here == (v[there] < 0.0) {
                        continue;
                    }
                    let q = quad.map(|i| own[i]);
                    if q.contains(&u32::MAX) || q.iter().all(|i| s.pos[*i as usize].y < floor) {
                        continue;
                    }
                    // Режем по короткой диагонали. Лицо по нормалям на остром крае могло бы ошибиться, поэтому берём знак поля
                    let p = |k: usize| s.pos[q[k] as usize];
                    let short = p(0).distance(p(2)) < p(1).distance(p(3));
                    let two = if short { [[0, 1, 2], [0, 2, 3]] } else { [[1, 2, 3], [1, 3, 0]] };
                    for t in two {
                        s.tri(q[t[0]], q[t[1]], q[t[2]]);
                    }
                }
            }
        }
    }
    tidy(s)
}

/// Убирает точки, на которые не смотрит ни один треугольник.
fn tidy(s: Shape) -> Shape {
    let mut to = vec![u32::MAX; s.pos.len()];
    let mut o = Shape::default();
    for i in &s.index {
        let k = *i as usize;
        if to[k] == u32::MAX {
            to[k] = o.pos.len() as u32;
            o.pos.push(s.pos[k]);
            o.normal.push(s.normal[k]);
            o.uv.push(s.uv[k]);
            o.what.push(s.what[k]);
            o.color.push(s.color[k]);
        }
        o.index.push(to[k]);
    }
    o
}

const EDGES: [([usize; 3], [usize; 3]); 12] = [
    ([0, 0, 0], [1, 0, 0]), ([0, 1, 0], [1, 1, 0]), ([0, 0, 1], [1, 0, 1]), ([0, 1, 1], [1, 1, 1]),
    ([0, 0, 0], [0, 1, 0]), ([1, 0, 0], [1, 1, 0]), ([0, 0, 1], [0, 1, 1]), ([1, 0, 1], [1, 1, 1]),
    ([0, 0, 0], [0, 0, 1]), ([1, 0, 0], [1, 0, 1]), ([0, 1, 0], [0, 1, 1]), ([1, 1, 0], [1, 1, 1]),
];
