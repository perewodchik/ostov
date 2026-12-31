//! Приметы долины, которые видно издалека: кости великана, водопад с ручьём, горячие лужи, арка в море,
//! базальтовые столбы и каменные иглы. Кости и скалы это сетки по расстоянию до поверхности: такую форму
//! легко сложить из простых и вырезать в ней дыру, а подробность это просто размер клетки.
use crate::{fbm, hash, land, map, noise};
use glam::{Mat3, Quat, Vec2, Vec3};
use std::f32::consts::TAU;

/// Где лежит скелет: середина рёбер и куда смотрит морда. Тропа проходит между черепом и рёбрами.
const BONES: Vec2 = Vec2::new(15.5, 49.0);
const FACE: Vec2 = Vec2::new(-0.932, -0.362);
/// Иглы: место, высота, толщина.
const NEEDLES: [(f32, f32, f32, f32); 9] = [
    (223.0, -42.0, 20.0, 2.7), (228.2, -38.6, 14.0, 1.9), (218.6, -36.6, 9.5, 1.5), (227.6, -47.8, 16.5, 2.2), (234.0, -43.4, 11.5, 1.8),
    (220.4, -50.2, 12.5, 1.7), (235.4, -52.0, 8.0, 1.4), (229.6, -29.8, 10.0, 1.6), (239.6, -36.4, 13.0, 2.0),
];
/// Горячие лужи: место и радиус. Каждая на ровной ступени.
pub const POOLS: [(f32, f32, f32); 7] = [(217.0, 75.2, 4.8), (219.0, 52.8, 4.0), (215.6, 57.8, 2.7), (215.4, 62.8, 2.9), (214.6, 67.8, 3.0), (225.0, 68.6, 2.5), (229.4, 65.0, 1.7)];
/// Гейзер: конус из накипи.
pub const GEYSER: Vec2 = Vec2::new(223.4, 60.6);
/// Верх базальтовой лестницы.
const STEPS: Vec2 = Vec2::new(-34.5, -96.0);
const ARCH: Vec2 = Vec2::new(map::ARCH.x - 1.5, map::ARCH.y);

/// Занято приметой: тут не лежат камни и не растут деревья.
pub fn taken(p: Vec2) -> bool {
    if p.distance_squared(BONES) < 196.0 {
        let (z, x) = ((p - BONES).dot(FACE), (p - BONES).perp_dot(FACE));
        return (-12.0..13.0).contains(&z) && x.abs() < 3.6;
    }
    NEEDLES.iter().any(|n| p.distance_squared(Vec2::new(n.0, n.1)) < (n.3 + 1.4).powi(2))
        || POOLS.iter().any(|q| p.distance_squared(Vec2::new(q.0, q.1)) < (q.2 + 1.2).powi(2))
        || p.distance_squared(GEYSER) < 9.0
        || p.distance_squared(STEPS) < 121.0
        || p.distance_squared(ARCH) < 225.0
        || (p.x > 156.0 && p.x < 207.0 && map::along(p, &map::STREAM).0 < 2.6)
}

/// Кругами то, что дикому зверю надо обходить: иглы, лужи, гейзер, верх лестницы, опоры арки, череп.
pub fn blocks() -> Vec<(Vec2, f32)> {
    let mut v: Vec<_> = NEEDLES.iter().map(|n| (Vec2::new(n.0, n.1), n.3 * 0.95)).collect();
    v.extend(POOLS.iter().map(|q| (Vec2::new(q.0, q.1), q.2 + 0.3)));
    v.extend([(GEYSER, 2.0), (STEPS, 8.0), (ARCH + Vec2::Y * 6.0, 3.5), (ARCH - Vec2::Y * 6.0, 3.5), (BONES + FACE * 10.5, 1.5)]);
    v
}

/// Внутри скелета ветер сгладил гребни дюн: зверь проходит под рёбрами, а не съезжает с крутого бока.
pub fn sheltered(p: Vec2) -> f32 {
    let z = (p - BONES).dot(FACE).clamp(-5.0, 6.0);
    smooth(5.5, 2.6, p.distance(BONES + FACE * z))
}

/// Тут лежит череп: трава сквозь кость не растёт.
fn skull_lies(p: Vec2) -> bool {
    p.distance_squared(BONES + FACE * 10.5) < 1.9
}

/// Под водой ручья или горячей лужи: тут не растёт совсем ничего.
pub fn wet(p: Vec2) -> bool {
    skull_lies(p) || p.x > 166.0 && p.x < 235.0 && p.y > 24.0 && p.y < 82.0
        && (map::along(p, &map::STREAM).0 < 1.7 || POOLS.iter().any(|q| p.distance_squared(Vec2::new(q.0, q.1)) < (q.2 + 0.6).powi(2)) || p.distance_squared(GEYSER) < 5.0)
}

#[derive(Default, Clone)]
pub struct Form {
    pub pos: Vec<Vec3>,
    pub normal: Vec<Vec3>,
    /// У кости: вдоль чего она тянется и насколько открыта небу. У скалы: насколько открыта, своё число столба, верх ли это, ничего.
    pub tint: Vec<[f32; 4]>,
    /// x: метров до земли, y: своё для каждого вида.
    pub uv: Vec<Vec2>,
    pub index: Vec<u32>,
}

impl Form {
    fn join(&mut self, o: Form) {
        let base = self.pos.len() as u32;
        self.pos.extend(o.pos);
        self.normal.extend(o.normal);
        self.tint.extend(o.tint);
        self.uv.extend(o.uv);
        self.index.extend(o.index.iter().map(|i| i + base));
    }

    /// Поставить на место и узнать, сколько от каждой точки до земли.
    fn stand(mut self, turn: Quat, at: Vec3) -> Form {
        self.pos.iter_mut().for_each(|p| *p = turn * *p + at);
        self.normal.iter_mut().for_each(|n| *n = turn * *n);
        for t in &mut self.tint {
            let d = turn * (Vec3::new(t[0], t[1], t[2]) * 2.0 - 1.0);
            [t[0], t[1], t[2]] = (d * 0.5 + 0.5).to_array();
        }
        self
    }

    fn feet(mut self) -> Form {
        self.uv = self.pos.iter().map(|p| Vec2::new(p.y - land::height(Vec2::new(p.x, p.z)), 0.0)).collect();
        self
    }
}

/// Готовая примета: вид вблизи и издалека, глыбы для боков и капсулы для тонкого.
#[derive(Default)]
pub struct Mark {
    pub name: &'static str,
    pub near: Form,
    pub far: Form,
    /// От неё только тень: чуть меньше самой скалы, иначе грубая сетка вылезает и пачкает подробную чёрными пятнами.
    pub shade: Form,
    /// На это встают лапы и садятся летуны.
    pub floor: Form,
    pub lumps: Vec<Vec<Vec3>>,
    pub pills: Vec<(Vec3, Vec3, f32)>,
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn blend(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

fn carve(a: f32, b: f32, k: f32) -> f32 {
    -blend(-a, -b, k)
}

/// Палка, у которой концы разной толщины.
fn stick(p: Vec3, a: Vec3, b: Vec3, ra: f32, rb: f32) -> f32 {
    let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
    p.distance(a.lerp(b, t)) - (ra + (rb - ra) * t)
}

fn egg(p: Vec3, c: Vec3, r: Vec3) -> f32 {
    let q = (p - c) / r;
    let k = q.length();
    k * (k - 1.0) / (q / r).length().max(1e-4)
}

/// Сетка поверхности `f` = 0 в коробке. Пустые и сплошные кубы пропускает, поэтому мелкая клетка не дорога.
fn skin(f: &(dyn Fn(Vec3) -> f32 + Sync), lo: Vec3, hi: Vec3, cell: f32, reach: f32, tint: &dyn Fn(Vec3, Vec3, f32) -> [f32; 4]) -> Form {
    const B: usize = 6;
    let n = ((hi - lo) / cell).ceil().as_uvec3() / B as u32 + 1;
    let n = [n.x as usize * B, n.y as usize * B, n.z as usize * B];
    let w = [n[0] + 1, n[1] + 1, n[2] + 1];
    let id = |i: usize, j: usize, k: usize| i + w[0] * (j + w[1] * k);
    let mut d = vec![f32::MAX; w[0] * w[1] * w[2]];
    let at = |i: usize, j: usize, k: usize| lo + Vec3::new(i as f32, j as f32, k as f32) * cell;
    let half = B as f32 * cell * 0.5;
    let far = half * 1.733 * 1.35 + reach;
    let mut live = vec![];
    for k in (0..n[2]).step_by(B) {
        for j in (0..n[1]).step_by(B) {
            for i in (0..n[0]).step_by(B) {
                if f(at(i, j, k) + half).abs() < far {
                    live.push((i, j, k));
                    for c in k..=k + B {
                        for b in j..=j + B {
                            for a in i..=i + B {
                                let q = id(a, b, c);
                                if d[q] == f32::MAX {
                                    d[q] = f(at(a, b, c));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let mut out = Form::default();
    let mut dot = vec![u32::MAX; d.len()];
    for &(i, j, k) in &live {
        for c in k..k + B {
            for b in j..j + B {
                for a in i..i + B {
                    let v: [f32; 8] = std::array::from_fn(|q| d[id(a + (q & 1), b + (q >> 1 & 1), c + (q >> 2))]);
                    let inside = v.iter().filter(|v| **v < 0.0).count();
                    if inside == 0 || inside == 8 {
                        continue;
                    }
                    let (mut sum, mut many) = (Vec3::ZERO, 0.0);
                    for e in 0..12 {
                        let axis = e / 4;
                        let (u, w) = (e & 1, e >> 1 & 1);
                        let p = (u << ((axis + 1) % 3)) | (w << ((axis + 2) % 3));
                        let q = p | 1 << axis;
                        if (v[p] < 0.0) != (v[q] < 0.0) {
                            let t = v[p] / (v[p] - v[q]);
                            let corner = |q: usize| Vec3::new((q & 1) as f32, (q >> 1 & 1) as f32, (q >> 2) as f32);
                            sum += corner(p).lerp(corner(q), t);
                            many += 1.0;
                        }
                    }
                    dot[id(a, b, c)] = out.pos.len() as u32;
                    out.pos.push(at(a, b, c) + sum / many * cell);
                }
            }
        }
    }
    for &(i, j, k) in &live {
        for c in k..k + B {
            for b in j..j + B {
                for a in i..i + B {
                    let here = [a, b, c];
                    for axis in 0..3 {
                        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                        if here[u] == 0 || here[v] == 0 {
                            continue;
                        }
                        let mut up = here;
                        up[axis] += 1;
                        let (s, t) = (d[id(a, b, c)] < 0.0, d[id(up[0], up[1], up[2])] < 0.0);
                        if s == t {
                            continue;
                        }
                        let q = |du: usize, dv: usize| {
                            let mut h = here;
                            h[u] -= du;
                            h[v] -= dv;
                            dot[id(h[0], h[1], h[2])]
                        };
                        let (p0, p1, p2, p3) = (q(0, 0), q(1, 0), q(1, 1), q(0, 1));
                        if [p0, p1, p2, p3].contains(&u32::MAX) {
                            continue;
                        }
                        out.index.extend(if s { [p0, p2, p1, p0, p3, p2] } else { [p0, p1, p2, p0, p2, p3] });
                    }
                }
            }
        }
    }
    let e = cell * 0.5;
    for p in &out.pos {
        let g = |a: Vec3| f(*p + a * e) - f(*p - a * e);
        let nn = Vec3::new(g(Vec3::X), g(Vec3::Y), g(Vec3::Z)).normalize_or(Vec3::Y);
        out.normal.push(nn);
        // сколько свободного места перед точкой: в глазнице и щели его мало
        let open = [0.08, 0.25, 0.7].iter().map(|h| (f(*p + nn * *h * (1.0 + reach)) / (h * (1.0 + reach))).clamp(0.0, 1.0)).sum::<f32>() / 3.0;
        out.tint.push(tint(*p, nn, open));
    }
    out
}

/// Гнутая кость: по точкам, с плоским сечением. Конец закрыт, сломанный конец рваный.
fn rod(line: &[Vec3], flat: Vec3, size: &dyn Fn(f32) -> Vec2, sides: usize, seed: u32, torn: [bool; 2]) -> Form {
    let mut f = Form::default();
    let n = line.len() - 1;
    for (i, c) in line.iter().enumerate() {
        let t = (line[(i + 1).min(n)] - line[i.saturating_sub(1)]).normalize();
        let b = flat.cross(t).normalize_or(Vec3::X);
        let w = t.cross(b);
        let k = i as f32 / n as f32;
        let r = size(k);
        for s in 0..=sides {
            let a = (s % sides) as f32 / sides as f32 * TAU;
            let bump = 1.0 + 0.30 * (noise(*c * 2.3 + Vec3::new(a.cos(), a.sin(), 0.0) * 0.9, seed) - 0.5) + 0.14 * (noise(*c * 9.0 + Vec3::new(a.cos(), a.sin(), 0.0) * 2.0, seed + 1) - 0.5);
            let out = w * a.cos() * r.x + b * a.sin() * r.y;
            let rag = if i == n && torn[1] || i == 0 && torn[0] { t * (hash(s as i32 % sides as i32, i as i32, 3, seed) - 0.5) * r.x * 2.6 } else { Vec3::ZERO };
            f.pos.push(*c + out * bump + rag);
            f.normal.push((w * a.cos() / r.x + b * a.sin() / r.y).normalize());
            f.tint.push([t.x * 0.5 + 0.5, t.y * 0.5 + 0.5, t.z * 0.5 + 0.5, 1.0]);
        }
    }
    let w = sides as u32 + 1;
    for i in 0..n as u32 {
        for s in 0..sides as u32 {
            let q = i * w + s;
            f.index.extend([q, q + w, q + 1, q + 1, q + w, q + w + 1]);
        }
    }
    for (end, i) in [(0usize, 0usize), (1, n)] {
        let mid = f.pos.len() as u32;
        let t = (line[(i + 1).min(n)] - line[i.saturating_sub(1)]).normalize() * if end == 0 { -1.0 } else { 1.0 };
        f.pos.push(line[i] - t * if torn[end] { size(end as f32).x * 0.9 } else { -size(end as f32).y * 0.5 });
        f.normal.push(t);
        f.tint.push([0.5, 0.5, 0.5, if torn[end] { 0.15 } else { 1.0 }]);
        let base = i as u32 * w;
        for s in 0..sides as u32 {
            f.index.extend(if end == 0 { [mid, base + s, base + s + 1] } else { [mid, base + s + 1, base + s] });
        }
    }
    f
}

/// Кривая через точки (первое число это место на кривой).
fn curve<const N: usize>(at: &[(f32, f32); N], x: f32) -> f32 {
    let x = x.clamp(at[0].0, at[N - 1].0);
    let i = (1..N - 1).take_while(|i| at[*i].0 < x).count();
    let g = |k: isize| at[(i as isize + k).clamp(0, N as isize - 1) as usize];
    let (a, b, c, d) = (g(-1), g(0), g(1), g(2));
    let t = (x - b.0) / (c.0 - b.0);
    let h = c.0 - b.0;
    let (m, n) = ((c.1 - a.1) / (c.0 - a.0) * h, (d.1 - b.1) / (d.0 - b.0) * h);
    let (t2, t3) = (t * t, t * t * t);
    (2.0 * t3 - 3.0 * t2 + 1.0) * b.1 + (t3 - 2.0 * t2 + t) * m + (3.0 * t2 - 2.0 * t3) * c.1 + (t3 - t2) * n
}

/// Хребет великана: z вдоль тела вперёд, y вверх от песка.
fn spine(s: f32) -> Vec3 {
    let y = curve(&[(-11.4, -0.5), (-9.5, 0.35), (-7.2, 1.55), (-5.0, 2.85), (-3.2, 3.75), (0.0, 4.75), (2.4, 4.85), (3.9, 4.25), (5.2, 3.05)], s);
    let x = -1.9 * smooth(-5.0, -11.4, s).powi(2) + 0.10 * (s * 0.9).sin();
    Vec3::new(x, y, s)
}

fn weathered(p: Vec3, d: f32, seed: u32) -> f32 {
    d + 0.030 * (noise(p * 4.3, seed) - 0.5) + 0.016 * (noise(p * 13.0, seed + 1) - 0.5)
}

/// Позвонок: тело катушкой, остистый отросток вверх, поперечные в стороны. z вперёд.
fn vertebra(k: f32, tall: f32, lean: f32, seed: u32, cell: f32) -> Form {
    let grow = if cell > 0.06 { 0.022 } else { 0.0 };
    let broken = hash(seed as i32, 3, 3, 9) < 0.22;
    let tall = if broken { tall * 0.45 } else { tall };
    let top = Vec3::new(0.0, 0.20 + tall, -tall * lean);
    let f = move |p: Vec3| {
        let q = p / k;
        let r = 0.155 + 0.085 * smooth(0.05, 0.27, q.z.abs());
        let mut d = carve(q.truncate().length() - r, q.z.abs() - 0.285, 0.05);
        // торец вогнут
        d = carve(d, 0.42 - Vec3::new(q.x, q.y, q.z.abs() - 0.66).length(), 0.03);
        let along = ((q - Vec3::Y * 0.12).dot(top - Vec3::Y * 0.12) / (top - Vec3::Y * 0.12).length_squared()).clamp(0.0, 1.0);
        let c = (Vec3::Y * 0.12).lerp(top, along);
        let o = q - c;
        let plate = Vec3::new(o.x / (0.042 + 0.030 * smooth(0.75, 1.0, along)), o.y / 0.10, o.z / (0.17 - 0.05 * along));
        d = blend(d, (plate.length() - 1.0) * 0.045, 0.09);
        let m = Vec3::new(q.x.abs(), q.y, q.z);
        d = blend(d, stick(m, Vec3::new(0.10, 0.12, 0.0), Vec3::new(0.46, 0.20, -0.10), 0.075, 0.055), 0.08);
        d = blend(d, stick(m, Vec3::new(0.10, 0.20, -0.30), Vec3::new(0.11, 0.18, 0.30), 0.050, 0.050), 0.06);
        weathered(p + Vec3::splat(seed as f32 * 3.1), d * k, seed) - grow
    };
    let hi = Vec3::new(0.60, 0.40 + tall, 0.50 + tall * lean.max(0.0)) * k;
    let lo = Vec3::new(-0.60, -0.34, -0.45 - tall * lean.max(0.0)) * k;
    let up = Vec3::Y;
    skin(&f, lo, hi, cell, 0.0, &|p, _, open| {
        let d = if p.y > 0.32 * k { up } else { Vec3::Z };
        [d.x * 0.5 + 0.5, d.y * 0.5 + 0.5, d.z * 0.5 + 0.5, open]
    })
}

/// Череп зверя, которого никогда не было: длинная морда, глазницы, окна в скулах, надбровья и рога назад.
fn skull(p: Vec3) -> f32 {
    let m = Vec3::new(p.x.abs(), p.y, p.z);
    let v = Vec3::new;
    // коробка мозга и морда, которая сужается вперёд
    let mut d = egg(p, v(0.0, 0.78, -0.95), v(0.50, 0.46, 0.72));
    let t = ((p.z + 0.75) / 2.45).clamp(0.0, 1.0);
    let c = v(0.0, 0.70 - 0.20 * t + 0.07 * (t * 3.1).sin(), -0.75 + 2.45 * t);
    let r = Vec2::new(0.47 - 0.20 * t + 0.035 * smooth(0.75, 0.95, t), 0.43 - 0.19 * t);
    let o = (p - c) / v(r.x, r.y, 0.30);
    d = blend(d, ((o.x.powi(4) + o.y.powi(4)).sqrt() + o.z * o.z - 1.0) * r.y * 0.42, 0.16);
    // скуловая дуга, надбровье, рог, затылок
    d = blend(d, stick(m, v(0.40, 0.42, 0.10), v(0.70, 0.40, -0.70), 0.10, 0.10), 0.12);
    d = blend(d, stick(m, v(0.70, 0.40, -0.70), v(0.52, 0.36, -1.35), 0.10, 0.13), 0.10);
    d = blend(d, stick(m, v(0.62, 0.42, -0.72), v(0.48, 1.00, -0.76), 0.085, 0.09), 0.08);
    d = blend(d, stick(m, v(0.28, 0.98, 0.06), v(0.52, 1.10, -0.62), 0.09, 0.13), 0.12);
    let horn = [v(0.42, 1.05, -0.92), v(0.62, 1.34, -1.30), v(0.70, 1.42, -1.75), v(0.66, 1.33, -2.12)];
    for (i, w) in horn.windows(2).enumerate() {
        d = blend(d, stick(m, w[0], w[1], 0.165 - 0.048 * i as f32, 0.117 - 0.044 * i as f32), 0.07);
    }
    d = blend(d, stick(p, v(0.0, 0.62, -1.40), v(0.0, 1.10, -1.30), 0.16, 0.12), 0.14);
    d = blend(d, stick(p, v(0.0, 1.16, -0.95), v(0.0, 0.92, 0.55), 0.06, 0.05), 0.14);
    // бугры вдоль носа
    d = blend(d, egg(m, v(0.13, 0.86, 1.05), v(0.10, 0.10, 0.22)), 0.10);
    // глазница, окно за ней, окно перед ней, ноздря
    d = carve(d, -egg(m, v(0.58, 0.80, -0.40), v(0.36, 0.26, 0.31)), 0.05);
    d = carve(d, -egg(m, v(0.66, 0.68, -1.06), v(0.34, 0.24, 0.21)), 0.05);
    d = carve(d, -egg(m, v(0.44, 0.60, 0.28), v(0.17, 0.12, 0.25)), 0.04);
    d = carve(d, -egg(m, v(0.17, 0.66, 1.52), v(0.115, 0.085, 0.17)), 0.04);
    // внутри пусто: сквозь глазницу видно темноту, а не кость
    d = carve(d, -egg(p, v(0.0, 0.74, -0.70), v(0.36, 0.30, 0.66)), 0.04);
    d = carve(d, -egg(p, v(0.0, 0.58, 0.55), v(0.24, 0.17, 0.95)), 0.04);
    // нёбо: снизу череп пустой
    d = carve(d, -egg(p, v(0.0, 0.12, 0.35), v(0.27, 0.27, 1.45)), 0.06);
    d = carve(d, -egg(p, v(0.0, 0.50, -1.0), v(0.36, 0.30, 0.42)), 0.06);
    d = blend(d, teeth(m, 0.42, 0.0, -1.0), 0.025);
    d
}

/// Ряд зубов: сидят по краю челюсти, клык впереди крупнее, кое-где выпали.
fn teeth(m: Vec3, y: f32, back: f32, way: f32) -> f32 {
    let mut d = f32::MAX;
    for i in 0..13 {
        let t = i as f32 / 12.0;
        if [4, 9].contains(&(i + if way > 0.0 { 2 } else { 0 })) {
            continue;
        }
        let z = back + 1.62 * t - 0.02;
        let x = 0.385 - 0.150 * t - 0.12 * smooth(0.86, 1.0, t);
        let long = (0.17 + 0.17 * smooth(0.55, 0.78, t) * smooth(1.0, 0.85, t) + 0.05 * hash(i, 1, 2, 9)) * if way > 0.0 { 0.8 } else { 1.0 };
        let root = Vec3::new(x, y - 0.09 * t, z);
        if (m - root).length() > long + 0.3 {
            continue;
        }
        d = d.min(stick(m, root, root + Vec3::new(0.012, way * long, -0.05), 0.058, 0.010));
    }
    d
}

/// Нижняя челюсть: две ветви сходятся к подбородку.
fn jaw(p: Vec3) -> f32 {
    let m = Vec3::new(p.x.abs(), p.y, p.z);
    let v = Vec3::new;
    let bar = |a: Vec3, b: Vec3, r: f32, s: f32| {
        let t = ((m - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
        let o = m - a.lerp(b, t);
        let k = r + (s - r) * t;
        (Vec3::new(o.x / 0.55, o.y, o.z).length() - k) * 0.7
    };
    let mut d = bar(v(0.52, 0.10, -1.20), v(0.40, 0.02, -0.10), 0.17, 0.17);
    d = blend(d, bar(v(0.40, 0.02, -0.10), v(0.17, 0.0, 1.55), 0.17, 0.12), 0.08);
    d = blend(d, bar(v(0.52, 0.10, -1.05), v(0.55, 0.46, -0.98), 0.17, 0.10), 0.10);
    d = blend(d, egg(p, v(0.0, 0.0, 1.55), v(0.22, 0.12, 0.20)), 0.08);
    blend(d, teeth(m, 0.10, -0.05, 1.0), 0.025)
}

/// Большая кость ноги: два мыщелка на каждом конце.
fn limb(len: f32, r: f32, seed: u32, cell: f32) -> Form {
    let v = Vec3::new;
    let f = move |p: Vec3| {
        let m = v(p.x.abs(), p.y, p.z);
        let bow = v(p.x, p.y, p.z - 0.05 * len * (1.0 - (2.0 * p.y / len).powi(2)));
        let mut d = stick(bow, v(0.0, -len * 0.42, 0.0), v(0.0, len * 0.42, 0.0), r, r * 0.92);
        d = blend(d, egg(m, v(r * 0.80, -len * 0.46, 0.0), v(r * 1.05, r * 1.35, r * 1.45)), r * 0.9);
        d = blend(d, egg(p, v(r * 1.15, len * 0.45, 0.0), Vec3::splat(r * 1.40)), r * 0.9);
        d = blend(d, egg(p, v(-r * 1.0, len * 0.42, 0.0), v(r * 0.9, r * 1.3, r * 1.0)), r * 0.9);
        weathered(p + Vec3::splat(seed as f32), d, seed)
    };
    let half = v(r * 3.2, len * 0.5 + r * 2.0, r * 2.2 + 0.05 * len);
    skin(&f, -half, half, cell, 0.0, &|_, _, open| [0.5, 1.0, 0.5, open])
}

/// Половина таза: широкое крыло сверху, впадина для бедра и две ветви вниз.
fn hip(side: f32, cell: f32) -> Form {
    let v = Vec3::new;
    let f = move |p: Vec3| {
        let mut d = (v(p.x / 0.10, (p.y - 0.55 + 0.25 * p.z * p.z) / 0.52, (p.z - 0.15) / 0.95).length() - 1.0) * 0.09;
        d = blend(d, stick(p, v(0.0, 0.35, 0.0), v(0.10 * side, -0.10, -0.15), 0.17, 0.24), 0.16);
        d = blend(d, stick(p, v(0.10 * side, -0.10, -0.15), v(-0.25 * side, -0.95, -0.95), 0.15, 0.12), 0.12);
        d = blend(d, stick(p, v(0.08 * side, -0.15, -0.05), v(-0.42 * side, -0.95, 0.30), 0.13, 0.11), 0.12);
        d = carve(d, -egg(p, v(0.33 * side, -0.08, -0.15), Vec3::splat(0.23)), 0.05);
        weathered(p, d, 5)
    };
    skin(&f, v(-0.75, -1.25, -1.35), v(0.75, 1.25, 1.35), cell, 0.0, &|_, _, open| [0.5, 0.75, 0.9, open])
}

/// Весь скелет.
pub fn bones() -> Mark {
    let sand = |p: Vec2| land::height(p);
    let face = Vec3::new(FACE.x, 0.0, FACE.y);
    let turn = Quat::from_mat3(&Mat3::from_cols(Vec3::Y.cross(face), Vec3::Y, face));
    let level = (-3..=3).map(|k| sand(BONES + FACE * k as f32 * 1.5)).sum::<f32>() / 7.0 + 0.1;
    let base = Vec3::new(BONES.x, level, BONES.y);
    let place = |p: Vec3| turn * p + base;
    let mut m = Mark { name: "кости", ..Default::default() };
    // позвонки: шаг меньше к хвосту
    let mut s = 5.1;
    let mut i = 0;
    let mut ribs = vec![];
    let mut was = place(spine(s));
    let mut parts: Vec<(f32, f32, f32, u32, Vec3, Quat)> = vec![];
    while s > -11.3 {
        let k = curve(&[(-11.4, 0.30), (-8.0, 0.72), (-5.0, 1.12), (-1.0, 1.34), (3.0, 1.30), (5.2, 1.05)], s);
        let tall = curve(&[(-11.4, 0.06), (-8.0, 0.24), (-5.0, 0.46), (-1.0, 0.52), (2.2, 0.80), (3.6, 0.50), (5.2, 0.26)], s);
        let r = |q: i32| hash(i, q, 5, 71) - 0.5;
        let c = spine(s);
        let t = (spine(s + 0.2) - spine(s - 0.2)).normalize();
        let side = Vec3::Y.cross(t).normalize();
        let rot = Quat::from_mat3(&Mat3::from_cols(side, t.cross(side), t)) * Quat::from_euler(glam::EulerRot::XYZ, 0.12 * r(1), 0.14 * r(2), 0.16 * r(3));
        parts.push((k, tall, 0.35 + 0.3 * smooth(3.0, -6.0, s), 100 + i as u32, place(c), turn * rot));
        if (-3.1..3.9).contains(&s) {
            ribs.push(s);
        }
        let here = place(c);
        if i > 0 && i % 2 == 0 {
            m.pills.push((was, here, 0.26 * k));
            was = here;
        }
        // шаг меряем вдоль хребта: на крутой шее позвонки иначе расходились бы
        s -= 0.575 * k * t.z;
        i += 1;
    }
    // два шейных скатились на песок у тропы
    for (n, (z, x)) in [(6.9, -2.3), (7.9, 1.9), (-1.2, 3.6)].into_iter().enumerate() {
        let p = place(Vec3::new(x, 0.0, z));
        let y = sand(Vec2::new(p.x, p.z));
        parts.push((1.02, 0.30, 0.4, 140 + n as u32, Vec3::new(p.x, y + 0.10, p.z), Quat::from_euler(glam::EulerRot::YXZ, 1.9 * n as f32 + 0.7, 0.35, 1.1 + 0.9 * n as f32)));
    }
    for (k, tall, lean, seed, at, rot) in parts {
        m.near.join(vertebra(k, tall, lean, seed, 0.05).stand(rot, at));
        m.far.join(vertebra(k, tall, lean, seed, 0.11).stand(rot, at));
    }
    m.floor.join(m.far.clone());
    // рёбра: бочкой вниз, в песок. Часть сломана, через дыру видно, что внутри пусто
    let n = ribs.len();
    for (i, s) in ribs.iter().enumerate() {
        for side in [-1.0f32, 1.0] {
            let r = |q: i32| hash(i as i32, q, side as i32, 72);
            let t = i as f32 / (n - 1) as f32;
            let wide = curve(&[(0.0, 1.45), (0.35, 2.15), (0.7, 2.20), (1.0, 1.55)], t) * (0.96 + 0.08 * r(1));
            let c = spine(*s);
            let high = c.y * 0.5 + 0.35;
            let back = 0.55 + 0.45 * t + 0.3 * (r(2) - 0.5);
            let point = |a: f32| {
                let q = Vec3::new(side * wide * if a < 1.57 { a.sin().powf(0.85) } else { 1.0 - 0.30 * ((a - 1.57) / 1.2).powi(2) }, c.y - high + high * a.cos(), s - back * (a / 2.0).powi(2) + 0.12 * a.sin());
                place(q + Vec3::X * c.x * (1.0 - a / 3.0))
            };
            let mut end: f32 = 1.2;
            while end < 2.7 {
                let p = point(end);
                if p.y < sand(Vec2::new(p.x, p.z)) - 0.45 {
                    break;
                }
                end += 0.03;
            }
            // у пролома со стороны тропы два ребра обломаны, с другой стороны одно
            let gap = if side > 0.0 { i == 4 || i == 5 } else { i == 7 };
            let from = 0.06;
            let mut runs = vec![(from, end, [false, false])];
            if gap {
                runs = vec![(from, 0.75 + 0.35 * r(3), [false, true]), (end - 0.55 - 0.25 * r(4), end, [true, false])];
            } else if t > 0.93 && side < 0.0 {
                runs = vec![(from, 1.35, [false, true])];
            }
            let thick = 1.0 + 0.22 * (r(5) - 0.5);
            for (a, b, torn) in runs {
                let size = |k: f32| {
                    let a = a + (b - a) * k;
                    Vec2::new(0.165 + 0.055 * smooth(0.5, 1.5, a), 0.082 + 0.035 * smooth(0.5, 0.0, a)) * thick
                };
                for (rings, sides, far) in [(((b - a) * 17.0) as usize + 3, 10, false), (((b - a) * 6.0) as usize + 2, 6, true)] {
                    let line: Vec<Vec3> = (0..=rings).map(|k| point(a + (b - a) * k as f32 / rings as f32)).collect();
                    let f = rod(&line, face, &size, sides, 200 + i as u32, torn);
                    if far { m.far.join(f) } else { m.near.join(f) }
                }
                let cuts = ((b - a) / 0.42).ceil() as usize;
                for k in 0..cuts {
                    let at = |k: usize| point(a + (b - a) * k as f32 / cuts as f32);
                    m.pills.push((at(k), at(k + 1), 0.13 * thick));
                }
            }
        }
    }
    // отломанное ребро лежит на песке
    for (z, x, yaw, seed) in [(2.6, 4.3, 0.5, 1u32), (-3.4, -3.5, 2.2, 2)] {
        let o = place(Vec3::new(x, 0.0, z));
        let dir = Quat::from_rotation_y(yaw) * Vec3::X;
        let line: Vec<Vec3> = (0..=16).map(|k| {
            let t = k as f32 / 16.0 - 0.5;
            let p = o + dir * t * 2.3 + dir.cross(Vec3::Y) * (0.9 * t * t);
            Vec3::new(p.x, sand(Vec2::new(p.x, p.z)) + 0.08 - 0.9 * (t - 0.12).powi(2), p.z)
        }).collect();
        m.near.join(rod(&line, Vec3::Y, &|_| Vec2::new(0.085, 0.17), 10, 230 + seed, [true, true]));
        let rough: Vec<Vec3> = line.iter().step_by(4).copied().collect();
        m.far.join(rod(&rough, Vec3::Y, &|_| Vec2::new(0.085, 0.17), 6, 230 + seed, [true, true]));
    }
    // таз, бедро, которое его держит, и кости, что лежат рядом
    let mut big = |make: &dyn Fn(f32) -> Form, rot: Quat, at: Vec3, pill: Option<(Vec3, Vec3, f32)>| {
        m.near.join(make(0.055).stand(rot, at));
        let far = make(0.13).stand(rot, at);
        m.floor.join(far.clone());
        m.far.join(far);
        if let Some((a, b, r)) = pill { m.pills.push((rot * a + at, rot * b + at, r)) }
    };
    let c = spine(-5.0);
    for side in [-1.0f32, 1.0] {
        big(&|cell| hip(side, cell), turn * Quat::from_euler(glam::EulerRot::XYZ, -0.45, 0.0, side * 0.16), place(c + Vec3::new(side * 0.52, -0.42, 0.0)), Some((Vec3::new(0.0, 0.7, 0.2), Vec3::new(-0.2 * side, -0.9, -0.7), 0.2)));
    }
    let bone = |len: f32| Some((Vec3::Y * len * -0.45, Vec3::Y * len * 0.45, 0.20f32));
    let to = |a: Vec3, b: Vec3| (Quat::from_rotation_arc(Vec3::Y, (b - a).normalize()), (a + b) * 0.5, a.distance(b));
    let on = |x: f32, z: f32, up: f32| {
        let p = place(Vec3::new(x, 0.0, z));
        Vec3::new(p.x, sand(Vec2::new(p.x, p.z)) + up, p.z)
    };
    let (q, at, len) = to(on(1.55, -4.1, -0.5), place(c + Vec3::new(0.80, -0.62, -0.05)));
    big(&|cell| limb(len, 0.17, 11, cell), q, at, bone(len));
    let (q, at, len) = to(on(-1.9, -6.6, 0.12), on(-3.6, -4.5, 0.26));
    big(&|cell| limb(len, 0.17, 12, cell), q, at, bone(len));
    let (q, at, len) = to(on(-2.9, 3.0, -0.75), on(-2.45, 4.6, 0.95));
    big(&|cell| limb(len, 0.18, 13, cell), q, at, bone(len));
    let (q, at, len) = to(on(2.75, 5.0, 0.05), on(4.3, 3.7, 0.16));
    big(&|cell| limb(len, 0.13, 14, cell), q, at, bone(len));
    // череп по ту сторону тропы, на боку, челюсть отвалилась и зарылась
    let k = 1.32;
    let p = place(Vec3::new(0.2, 0.0, 10.6));
    let ground = (0..8).map(|a| sand(Vec2::new(p.x, p.z) + Vec2::from_angle(a as f32 * 0.785) * 1.1)).sum::<f32>() / 8.0;
    let head = Quat::from_rotation_y(-0.42) * turn * Quat::from_euler(glam::EulerRot::XYZ, 0.07, 0.0, -0.13);
    let at = Vec3::new(p.x, ground - 0.30, p.z);
    let along = |_: Vec3, _: Vec3, open: f32| [0.5, 0.5, 1.0, open];
    let (lo, hi) = (Vec3::new(-0.95, -0.1, -2.35) * k, Vec3::new(0.95, 1.65, 1.95) * k);
    let f = move |p: Vec3| weathered(p, skull(p / k) * k, 3);
    m.near.join(skin(&f, lo, hi, 0.040, 0.0, &along).stand(head, at));
    let far = skin(&f, lo, hi, 0.095, 0.0, &along).stand(head, at);
    // рога тонкие: им хватает лап, а в бока упирается глыба без них
    let solid: Vec<Vec3> = far.pos.iter().copied().filter(|p| { let q = head.inverse() * (*p - at); q.y < 1.15 * k && q.z > -1.5 * k }).collect();
    m.lumps.push(hull(&solid));
    m.floor.join(far.clone());
    m.far.join(far);
    let low = head * Quat::from_euler(glam::EulerRot::XYZ, 0.16, 0.10, -0.10);
    let at = at + head * Vec3::new(0.05, 0.02, 0.12) + Vec3::Y * 0.02;
    let g = move |p: Vec3| weathered(p, jaw(p / k) * k, 4);
    let (lo, hi) = (Vec3::new(-0.85, -0.3, -1.5) * k, Vec3::new(0.85, 0.75, 1.9) * k);
    m.near.join(skin(&g, lo, hi, 0.040, 0.0, &along).stand(low, at));
    m.far.join(skin(&g, lo, hi, 0.095, 0.0, &along).stand(low, at));
    m.near = m.near.feet();
    m.far = m.far.feet();
    m.floor = m.floor.feet();
    m.shaded(0.055)
}

impl Mark {
    fn shaded(mut self, much: f32) -> Mark {
        self.shade = self.far.clone();
        self.shade.pos.iter_mut().zip(&self.far.normal).for_each(|(p, n)| *p -= *n * much);
        self
    }
}

/// Крайние точки облака в сорока направлениях: по ним движок строит выпуклую глыбу.
fn hull(pos: &[Vec3]) -> Vec<Vec3> {
    let mut out: Vec<Vec3> = vec![];
    for i in 0..42 {
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / 42.0;
        let a = i as f32 * 2.399_963;
        let d = Vec3::new(a.cos() * (1.0 - y * y).sqrt(), y, a.sin() * (1.0 - y * y).sqrt());
        if let Some(p) = pos.iter().copied().max_by(|a, b| a.dot(d).total_cmp(&b.dot(d))) {
            if !out.contains(&p) { out.push(p) }
        }
    }
    out
}

/// Клетка неправильных шестигранников: расстояние до края и число клетки.
fn cells(p: Vec2, seed: u32) -> (f32, f32) {
    let i = p.floor();
    let (mut a, mut b, mut id) = (9.0f32, 9.0f32, 0.0);
    for y in -2..=2 {
        for x in -2..=2 {
            let c = i + Vec2::new(x as f32, y as f32);
            let odd = c.y as i32 & 1;
            let r = |k: i32| hash(c.x as i32, c.y as i32, k, seed);
            let q = Vec2::new(c.x + 0.5 * odd as f32 + 0.32 * (r(1) - 0.5) + 0.25, c.y + 0.5 + 0.32 * (r(2) - 0.5));
            let d = p.distance(q);
            if d < a { b = a; a = d; id = r(3) } else if d < b { b = d }
        }
    }
    (b - a, id)
}

/// Арка: гребень тёмного камня, промытый морем насквозь. Внизу столбы, сверху глыбы.
pub fn arch() -> Mark {
    let turn = Quat::from_rotation_y(0.22);
    let at = Vec3::new(ARCH.x, land::WATER, ARCH.y);
    let f = |p: Vec3| {
        let wob = Vec3::new(fbm(p * 0.16, 21), 0.0, fbm(p * 0.16, 22)) * 2.4;
        let q = p + wob;
        let low = smooth(4.0, -2.0, p.y);
        let top = 12.6 + 1.5 * (q.x * 0.14 + 0.5).cos() + 0.10 * q.x + 1.6 * fbm(Vec3::new(p.x * 0.35, 0.0, p.z * 0.35), 23);
        let thick = 2.5 + 0.45 * (q.x * 0.11).powi(2).min(3.0) + 1.5 * low - 0.5 * smooth(7.0, 14.0, p.y);
        let long = 11.0 + 2.4 * smooth(9.0, -2.0, p.y);
        let mut d = carve(q.z.abs() - thick, (q.x + 0.4).abs() - long, 2.6);
        d = carve(d, p.y - top, 1.8);
        let h = Vec2::new((q.x + 0.5 - 0.10 * p.y) / 6.3, (p.y - 0.8) / 8.6);
        d = carve(d, -(h.length() - 1.0) * 6.0, 1.0);
        // столбы: каждый выступает по-своему и обломан на своей высоте
        let (edge, id) = cells(Vec2::new(p.x, p.z) * 0.70, 24);
        let reach = 8.2 + 4.0 * (id * 7.3).fract() + 2.5 * fbm(Vec3::new(p.x, 0.0, p.z) * 0.25, 25);
        let post = smooth(0.25, -0.25, p.y - reach);
        d += post * (1.25 * (id - 0.70) + 0.30 * smooth(0.12, 0.0, edge));
        // над ними камень рваный: угловатые глыбы пластами
        let (crack, own) = cells(Vec2::new((p.x + p.z * 0.6) * 0.55, p.y * 0.85 + p.x * 0.05), 26);
        d + (1.0 - post) * (0.75 * (own - 0.55) + 0.28 * smooth(0.12, 0.0, crack)) + 0.22 * fbm(p * 1.3, 27)
    };
    let (lo, hi) = (Vec3::new(-16.0, -4.5, -7.5), Vec3::new(16.0, 17.0, 7.5));
    let tint = |p: Vec3, n: Vec3, open: f32| [open, cells(Vec2::new(p.x, p.z) * 0.70, 24).1, smooth(0.5, 0.9, n.y), 0.0];
    let make = |cell: f32| {
        let mut m = skin(&f, lo, hi, cell, 0.6, &tint);
        m.pos.iter_mut().for_each(|p| *p = turn * *p + at);
        m.normal.iter_mut().for_each(|n| *n = turn * *n);
        m.feet()
    };
    let (near, far) = std::thread::scope(|s| {
        let a = s.spawn(|| make(0.25));
        (a.join().unwrap(), make(0.52))
    });
    // глыбы по кругу: выпуклая не закрывает проём
    let lumps = (0..11).filter_map(|i| {
        let part: Vec<Vec3> = far.pos.iter().copied().filter(|p| {
            let q = turn.inverse() * (*p - at);
            let a = (q.y - 0.8).atan2(-q.x) / std::f32::consts::PI;
            // ниже середины дыры стоят две ноги
            let k = if q.y < 0.8 { if q.x < 0.0 { -0.5 } else { 10.5 } } else { a * 10.0 };
            (k - i as f32).abs() < 0.62
        }).collect();
        (part.len() > 8).then(|| hull(&part))
    }).collect();
    Mark { name: "арка", floor: far.clone(), near, far, lumps, ..Default::default() }.shaded(0.38)
}

/// Одна игла: слои разной твёрдости, поэтому край то выступает полкой, то подрезан.
fn needle(i: usize) -> (Vec3, impl Fn(Vec3) -> f32 + Sync, f32, f32) {
    let (x, z, high, wide) = NEEDLES[i];
    let seed = 300 + i as u32 * 7;
    let r = move |k: i32| hash(i as i32, k, 1, 33);
    let at = Vec3::new(x, land::height(Vec2::new(x, z)), z);
    let lean = Vec2::from_angle(r(1) * TAU) * high * 0.045;
    let f = move |p: Vec3| {
        let t = (p.y / high).clamp(-0.1, 1.0);
        let o = Vec2::new(p.x, p.z) - lean * t.max(0.0).powf(1.4) - Vec2::new(noise(Vec3::new(0.0, p.y * 0.16, 0.0), seed), noise(Vec3::new(5.0, p.y * 0.16, 0.0), seed)) * 0.9 + 0.45;
        let len = o.length().max(1e-3);
        let dir = o / len;
        // пласты лежат с одним наклоном у всех игл: это была одна гора
        let bed = p.y + at.y + 0.10 * (p.x + at.x) + 0.05 * (p.z + at.z) + 0.5 * fbm(p * 0.35, 40);
        let layer = |step: f32, salt: i32| {
            let k = bed / step;
            let v = |q: f32| hash(q as i32, salt, 3, 34) - 0.5;
            let a = k - k.floor();
            v(k.floor()) + (v(k.floor() + 1.0) - v(k.floor())) * smooth(0.86, 1.0, a)
        };
        let shelf = 0.55 * layer(2.3, 1) + 0.34 * layer(0.75, 2);
        let body = wide * (1.04 - 0.40 * t + 0.14 * smooth(0.82, 0.97, t)) - if i == 5 { 0.75 * smooth(0.86, 1.0, t) } else { 0.0 };
        // столб гранёный: каждый толстый пласт это глыба, чуть повёрнутая и сдвинутая
        let twist = 0.30 * layer(2.3, 5);
        let slide = Vec2::new(layer(2.3, 6), layer(2.3, 7)) * 0.22 * wide;
        let q = o + slide;
        let mut face = 0.0f32;
        for k in 0..7 {
            let g = |m: i32| hash(k, m, seed as i32, 35);
            let n = Vec2::from_angle((k as f32 + 0.75 * g(1)) / 7.0 * TAU + twist);
            face = face.max(q.dot(n) / (0.84 + 0.30 * g(2)));
        }
        let shape = face * 0.80 + len * 0.20;
        let joint = (noise(Vec3::new(dir.x * 2.6, p.y * 0.05, dir.y * 2.6), seed + 2) - 0.5).abs();
        let foot = 0.9 * wide * (-(p.y.max(-1.0) + 0.2) / (0.10 * high)).exp().min(1.4);
        let d = (shape - body - foot * 0.55 - shelf * (0.35 + 0.16 * wide) + 0.42 * smooth(0.045, 0.0, joint)) * 0.75;
        let d = carve(d, p.y - high - 0.7 * fbm(Vec3::new(p.x, 0.0, p.z) * 0.7, seed + 3), 0.7);
        d + 0.17 * fbm(p * 1.6, seed + 4)
    };
    (at, f, high, wide)
}

pub fn needles() -> Mark {
    let mut m = Mark { name: "иглы", ..Default::default() };
    let made: Vec<(Form, Form, Vec<Vec<Vec3>>)> = std::thread::scope(|s| {
        let all: Vec<_> = (0..NEEDLES.len()).map(|i| {
            s.spawn(move || {
                let (at, f, high, wide) = needle(i);
                // на третьей стоит камень, который вот-вот упадёт
                let top = Vec3::new(0.0, high, 0.0);
                let peak = if i == 5 {
                    let mut c = Vec2::ZERO;
                    let mut n = 0.0;
                    for a in -12..=12 { for b in -12..=12 {
                        let q = Vec2::new(a as f32, b as f32) * 0.25;
                        if f(Vec3::new(q.x, high - 0.9, q.y)) < 0.0 { c += q; n += 1.0 }
                    } }
                    c / f32::max(n, 1.0)
                } else { Vec2::ZERO };
                let g = |p: Vec3| {
                    let d = f(p);
                    if i != 5 { return d }
                    let c = top + Vec3::new(peak.x + 0.22, 1.12, peak.y);
                    let q = Quat::from_rotation_z(0.16) * (p - c);
                    let e = (Vec3::new(q.x / 1.95, q.y / 1.10, q.z / 1.55)).abs();
                    let k = (e.x.powf(2.6) + e.y.powf(2.6) + e.z.powf(2.6)).powf(1.0 / 2.6);
                    d.min((k - 1.0) * 1.0 + 0.30 * fbm(p * 1.1, 77))
                };
                let half = wide * 1.75 + 1.6;
                let (lo, hi) = (Vec3::new(-half, -1.9, -half), Vec3::new(half, high + if i == 5 { 3.0 } else { 1.0 }, half));
                let own = hash(i as i32, 8, 8, 8);
                let tint = move |_: Vec3, n: Vec3, open: f32| [open, own, smooth(0.5, 0.9, n.y), 0.0];
                let make = |cell: f32| {
                    let mut m = skin(&g, lo, hi, cell, 0.25, &tint);
                    m.pos.iter_mut().for_each(|p| *p += at);
                    m.feet()
                };
                let (near, far) = (make(0.22), make(0.45));
                let n = (high / 2.6).ceil() as usize + (i == 5) as usize;
                let step = high / (high / 2.6).ceil();
                let lumps = (0..n).filter_map(|k| {
                    let part: Vec<Vec3> = far.pos.iter().copied().filter(|p| (p.y - at.y - (k as f32 + 0.5) * step).abs() < step * 0.62 || k == 0 && p.y < at.y).collect();
                    (part.len() > 8).then(|| hull(&part))
                }).collect();
                (near, far, lumps)
            })
        }).collect();
        all.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for (near, far, lumps) in made {
        m.near.join(near);
        m.floor.join(far.clone());
        m.far.join(far);
        m.lumps.extend(lumps);
    }
    m.shaded(0.32)
}

/// Докуда поднимаются столбы лестницы: со стороны тропы ступенями вверх, к морю вниз, под самую воду.
fn stair(p: Vec2) -> f32 {
    let o = p - STEPS;
    let land_ = 3.3;
    let up = land_ + 4.0 - 0.46 * (o * Vec2::new(0.95, 0.80)).length();
    let sea = 6.6 - 0.98 * (-o.x - 0.5 * o.y).max(0.0);
    let round = 0.9 * (noise(Vec3::new(p.x * 0.35, 0.0, p.y * 0.35), 51) - 0.5);
    up.min(sea) + round
}

/// Сколько метров от столба до столба.
const POST: f32 = 1.0;

fn seat(i: i32, j: i32) -> Vec2 {
    let r = |k: i32| hash(i, j, k, 52);
    STEPS + Vec2::new(i as f32 + 0.5 * (j & 1) as f32 + 0.30 * (r(1) - 0.5), j as f32 * 0.866 + 0.30 * (r(2) - 0.5)) * POST
}

/// Верх столба, если он тут есть. Край рваный, но без одиноких столбов.
fn post(i: i32, j: i32) -> Option<f32> {
    let c = seat(i, j);
    let edge = 9.6 + 2.2 * (noise(Vec3::new(c.x * 0.4, 0.0, c.y * 0.4), 54) - 0.5) * 2.0;
    // столбы ломаются по одним и тем же слоям, поэтому выходят террасы, а с одной на другую можно запрыгнуть
    let top = ((stair(c) + 0.50 * (hash(i, j, 3, 53) - 0.5)) / 0.43).round() * 0.43 + 0.07 * hash(i, j, 4, 53);
    (c.distance(STEPS) <= edge && top >= land::height(c).max(land::WATER) + 0.12).then_some(top)
}

/// Шестигранные столбы вплотную друг к другу: середины сдвинуты с сетки, а границы проведены поровну между соседями.
pub fn steps() -> Mark {
    let mut m = Mark { name: "столбы", ..Default::default() };
    const S: f32 = POST;
    for j in -14..=14 {
        for i in -13..=13 {
            let c = seat(i, j);
            let ground = land::height(c);
            let r = |k: i32| hash(i, j, k, 53);
            let Some(top) = post(i, j) else { continue };
            let mut poly: Vec<Vec2> = (0..8).map(|k| Vec2::from_angle(k as f32 * 0.785) * S).collect();
            for dj in -2..=2 {
                for di in -2..=2 {
                    if (di, dj) == (0, 0) { continue }
                    let o = seat(i + di, j + dj) - c;
                    let (n, h) = (o.normalize(), o.length() * 0.5 - 0.012);
                    let mut cut = vec![];
                    for k in 0..poly.len() {
                        let (a, b) = (poly[k], poly[(k + 1) % poly.len()]);
                        let (da, db) = (a.dot(n) - h, b.dot(n) - h);
                        if da <= 0.0 { cut.push(a) }
                        if (da < 0.0) != (db < 0.0) { cut.push(a.lerp(b, da / (da - db))) }
                    }
                    poly = cut;
                }
            }
            poly.dedup_by(|a, b| a.distance(*b) < 0.05);
            let low = (0..6).map(|k| land::height(c + Vec2::from_angle(k as f32 * 1.05) * S)).fold(ground, f32::min) - 0.5;
            let tilt = Vec2::new(r(6) - 0.5, r(7) - 0.5) * 0.10;
            let lid = |q: Vec2| top + q.dot(tilt);
            let own = r(8);
            let prism = |f: &mut Form, close: bool| {
                // поперечные трещины: столб сложен из барабанов, каждый чуть сдвинут
                let mut marks = vec![low];
                if close {
                    let mut y = top - 0.7 - 0.9 * r(9);
                    while y > low + 0.3 { marks.insert(1, y); y -= 1.0 + 1.1 * hash(i, j, (y * 10.0) as i32, 55); }
                }
                marks.push(top);
                let n = poly.len();
                for (b, w) in marks.windows(2).enumerate() {
                    let last = b + 2 == marks.len();
                    let slip = Vec2::new(hash(i, j, b as i32, 56) - 0.5, hash(i, j, b as i32, 57) - 0.5) * 0.03;
                    let bevel = if close { 0.045 } else { 0.0 };
                    for k in 0..n {
                        let (a, e) = (poly[k], poly[(k + 1) % n]);
                        let side = (e - a).perp().normalize() * -1.0;
                        let nn = Vec3::new(side.x, 0.0, side.y);
                        let mut quad = |q: [Vec3; 4], n: Vec3, open: [f32; 2]| {
                            let base = f.pos.len() as u32;
                            for (z, q) in q.into_iter().enumerate() {
                                f.pos.push(q);
                                f.normal.push(n);
                                f.tint.push([open[z / 2], own, smooth(0.5, 0.9, n.y), 0.0]);
                            }
                            f.index.extend([base, base + 1, base + 2, base + 2, base + 1, base + 3]);
                        };
                        let y = |q: Vec2| if last { lid(q) } else { w[1] };
                        let v = |q: Vec2, y: f32, k: f32| { let q = c + slip + q * k; Vec3::new(q.x, y, q.y) };
                        quad([v(a, w[0], 1.0), v(e, w[0], 1.0), v(a, y(a) - bevel, 1.0), v(e, y(e) - bevel, 1.0)], nn, [0.50, 1.0]);
                        if close {
                            quad([v(a, y(a) - bevel, 1.0), v(e, y(e) - bevel, 1.0), v(a, y(a), 0.93), v(e, y(e), 0.93)], (nn + Vec3::Y).normalize(), [1.0, 1.0]);
                        }
                        if last {
                            let k = if close { 0.93 } else { 1.0 };
                            let mid = v(Vec2::ZERO, top - if close { 0.03 } else { 0.0 }, 1.0);
                            quad([v(a, y(a), k), v(e, y(e), k), mid, mid], Vec3::Y, [1.0, 1.0]);
                        }
                    }
                }
            };
            prism(&mut m.near, true);
            prism(&mut m.far, false);
            m.lumps.push(poly.iter().flat_map(|q| [Vec3::new(c.x + q.x, low, c.y + q.y), Vec3::new(c.x + q.x, lid(*q) - 0.02, c.y + q.y)]).collect());
        }
    }
    m.near = std::mem::take(&mut m.near).feet();
    m.far = std::mem::take(&mut m.far).feet();
    m.floor = m.far.clone();
    m.shaded(0.05)
}

/// Полотно воды: каждая струя падает сама, ударяется об уступ и прыгает дальше. uv: поперёк полотна и секунды от края.
pub fn fall(layer: usize) -> Form {
    let r = |k: i32| hash(layer as i32, k, 1, 61);
    let mut f = Form::default();
    const WIDE: usize = 28;
    const TALL: usize = 64;
    let lip = Vec2::new(167.6, 26.4);
    let body = [1.0, 0.72, 0.9][layer % 3];
    let paths: Vec<Vec<(Vec3, f32)>> = (0..=WIDE).map(|i| {
        let u = i as f32 / WIDE as f32 * 2.0 - 1.0;
        let own = |k: i32, s: f32| noise(Vec3::new(u * s, layer as f32 * 7.0, k as f32 * 3.0), 62) - 0.5;
        let mut p = Vec3::new(lip.x, 0.0, lip.y + u * 1.35 * body + 0.3 * (r(1) - 0.5));
        // на краю вода одного уровня, а по бокам её ложе выше
        p.y = land::height(lip) + 0.34 - 0.10 * u * u;
        let mut v = Vec3::new(-(1.9 + 0.5 * r(2) + 0.7 * own(1, 2.3)), 0.0, u * 0.35);
        let mut out = vec![(p, 0.0)];
        let mut t = 0.0;
        while p.y > land::WATER - 0.05 && t < 6.0 {
            let dt = 0.02;
            v.y -= 9.8 * dt * 0.88;
            p += v * dt;
            t += dt;
            let g = land::height(Vec2::new(p.x, p.z)) + 0.16 + 0.05 * layer as f32;
            if p.y < g {
                p.y = g;
                // об камень вода разбивается: отлетает вперёд и в стороны
                if v.y < -1.5 {
                    v = Vec3::new(-(2.9 + 1.1 * own(2, 3.0) + 0.5 * r(3)), 0.5 + 0.9 * own(3, 4.0), v.z + u * 0.55 + 0.9 * own(4, 3.0));
                } else {
                    v.y = v.y.max(-1.0);
                    v.x = v.x.min(-1.6);
                }
            }
            out.push((p, t));
        }
        out
    }).collect();
    for path in &paths {
        let all = path.last().unwrap().1;
        for j in 0..=TALL {
            let t = all * j as f32 / TALL as f32;
            let k = ((t / 0.02) as usize).min(path.len() - 1);
            f.pos.push(path[k].0);
            f.uv.push(Vec2::new(0.0, t));
            f.tint.push([0.0, 0.0, j as f32 / TALL as f32, 1.0]);
        }
    }
    let row = TALL + 1;
    for i in 0..=WIDE {
        for j in 0..=TALL {
            let at = |i: usize, j: usize| f.pos[i * row + j];
            let across = at((i + 1).min(WIDE), j) - at(i.saturating_sub(1), j);
            let down = at(i, (j + 1).min(TALL)) - at(i, j.saturating_sub(1));
            let n = down.cross(across).normalize_or(Vec3::NEG_X);
            f.normal.push(if n.x > 0.0 { -n } else { n });
            let k = i * row + j;
            f.uv[k].x = i as f32 / WIDE as f32;
        }
    }
    for i in 0..WIDE as u32 {
        for j in 0..TALL as u32 {
            let q = i * row as u32 + j;
            f.index.extend([q, q + 1, q + row as u32, q + row as u32, q + 1, q + row as u32 + 1]);
        }
    }
    f
}

/// Ручей от источников к краю. Вода держится ступенями: выше по течению не ниже, чем дальше по нему. uv: поперёк и метры пути.
pub fn brook() -> Form {
    let mut mids = vec![];
    for (i, w) in map::STREAM.windows(2).enumerate() {
        let n = (w[0].distance(w[1]) / 0.5).ceil() as usize;
        for k in 0..n {
            let p = w[0].lerp(w[1], k as f32 / n as f32);
            if i + 2 < map::STREAM.len() || p.x > 167.7 { mids.push(p) }
        }
    }
    mids.push(Vec2::new(167.6, 26.4));
    for _ in 0..4 {
        for i in 1..mids.len() - 1 { mids[i] = (mids[i - 1] + mids[i] * 2.0 + mids[i + 1]) * 0.25 }
    }
    let n = mids.len();
    let mut level = vec![0.0f32; n];
    let mut most = f32::MIN;
    for i in (0..n).rev() {
        most = most.max(land::height(mids[i]) + 0.13);
        level[i] = most;
    }
    level[n - 1] = land::height(mids[n - 1]) + 0.34;
    for _ in 0..6 { for i in 1..n - 1 { level[i] = (level[i - 1] + 2.0 * level[i] + level[i + 1]) * 0.25 } }
    let mut f = Form::default();
    let mut far = 0.0;
    const W: usize = 8;
    let edge = |i: usize, s: f32| {
        let d = (mids[(i + 1).min(n - 1)] - mids[i.saturating_sub(1)]).normalize().perp() * s;
        (1..=14).map(|k| k as f32 * 0.22).find(|r| land::height(mids[i] + d * *r) > level[i] + 0.03)
    };
    // ложбина начинается не сразу: пока вода не держится в берегах, ручья ещё нет
    let from = (0..n / 2).rev().find(|i| edge(*i, -1.0).is_none() || edge(*i, 1.0).is_none()).map_or(0, |i| i + 1);
    let n = n - from;
    let (mids, level) = (&mids[from..], &level[from..]);
    let edge = |i: usize, s: f32| edge(i + from, s);
    for i in 0..n {
        let d = (mids[(i + 1).min(n - 1)] - mids[i.saturating_sub(1)]).normalize();
        let side = d.perp();
        if i > 0 { far += mids[i].distance(mids[i - 1]) }
        let (a, b) = (edge(i, -1.0).unwrap_or(1.6) + 0.12, edge(i, 1.0).unwrap_or(1.6) + 0.12);
        for k in 0..=W {
            let t = k as f32 / W as f32;
            let p = mids[i] + side * (-a + (a + b) * t);
            f.pos.push(Vec3::new(p.x, level[i], p.y));
            f.normal.push(Vec3::Y);
            f.uv.push(Vec2::new(t, far));
            // куда и насколько быстро течёт: к краю быстрее
            f.tint.push([d.x * 0.5 + 0.5, d.y * 0.5 + 0.5, smooth(14.0, 1.0, mids[i].distance(mids[n - 1])), (level[i] - land::height(p)).clamp(0.0, 1.0)]);
        }
    }
    let w = W as u32 + 1;
    for i in 0..n as u32 - 1 {
        for k in 0..W as u32 {
            let q = i * w + k;
            f.index.extend([q, q + w, q + 1, q + 1, q + w, q + w + 1]);
        }
    }
    f
}

/// Горячая лужа: борт из накипи и вода. У борта внешний бок уходит в землю, поэтому нигде не висит.
/// Седьмая и дальше это конус гейзера.
pub fn pool(i: usize) -> (Form, Form, Vec3) {
    let cone = i >= POOLS.len();
    let (x, z, round) = if cone { (GEYSER.x, GEYSER.y, 1.9) } else { POOLS[i] };
    let c = Vec2::new(x, z);
    const SIDES: usize = 72;
    let edge = |a: f32| {
        let d = Vec2::from_angle(a);
        round * if cone { 1.0 } else { 1.0 + 0.85 * (noise(Vec3::new(d.x * 1.1, i as f32 * 5.0, d.y * 1.1), 64) - 0.5) + 0.22 * (noise(Vec3::new(d.x * 3.3, i as f32 * 5.0, d.y * 3.3), 65) - 0.5) }
    };
    let mut level = f32::MIN;
    for k in 0..SIDES {
        let a = k as f32 / SIDES as f32 * TAU;
        for r in [0.5, 1.0] { level = level.max(land::height(c + Vec2::from_angle(a) * edge(a) * r)) }
    }
    level += if cone { 1.15 } else { 0.10 };
    // сечение борта: от подошвы снаружи через кромку внутрь. Отступ от кромки и высота над водой
    let shape: &[(f32, f32)] = if cone {
        &[(1.9, -9.0), (1.55, -0.95), (1.15, -0.62), (0.78, -0.25), (0.55, 0.0), (0.42, 0.08), (0.33, 0.0), (0.28, -0.5)]
    } else {
        &[(1.10, -9.0), (0.62, -0.30), (0.34, -0.10), (0.16, 0.05), (0.02, 0.085), (-0.10, 0.045), (-0.22, -0.10), (-0.55, -0.6)]
    };
    let mut rim = Form::default();
    let point = |k: usize, j: usize| {
        let a = (k % SIDES) as f32 / SIDES as f32 * TAU;
        let d = Vec2::from_angle(a);
        let (o, y) = shape[j];
        let n = noise(Vec3::new(d.x * 4.0, j as f32 * 0.4, d.y * 4.0) * if cone { 1.0 } else { round * 0.6 }, 66 + i as u32) - 0.5;
        // натёки фестонами
        let lobe = 0.13 * ((a * round * 2.6 + 2.0 * n).sin().abs() - 0.5) * smooth(-0.1, 0.4, o);
        let r = if cone { o * round / 1.9 * (1.0 + 0.35 * n) } else { edge(a) + o * (1.0 + 0.5 * n) + lobe };
        let q = c + d * r;
        let mut h = level + y + 0.07 * n * smooth(0.0, 0.3, o);
        if j == 0 { h = land::height(q) - 0.25 } else { h = h.max(land::height(q) - 0.10 + if o > 0.3 { 0.02 } else { 0.0 }).max(level - 0.7) }
        if j == 1 && !cone { h = h.min(land::height(q) + 0.10).max(land::height(q) - 0.05) }
        Vec3::new(q.x, h, q.y)
    };
    let w = shape.len();
    for k in 0..=SIDES {
        for j in 0..w {
            rim.pos.push(point(k, j));
            let a = point(k, (j + 1).min(w - 1)) - point(k, j.saturating_sub(1));
            let b = point((k + 1) % SIDES, j) - point((k + SIDES - 1) % SIDES, j);
            let n = b.cross(a).normalize_or(Vec3::Y);
            rim.normal.push(if n.y < 0.0 && j + 2 < w { -n } else { n });
            rim.uv.push(Vec2::new(k as f32 / SIDES as f32, j as f32 / (w - 1) as f32));
            rim.tint.push([hash(i as i32, 2, 2, 67), 1.0, 1.0, 1.0]);
        }
    }
    for k in 0..SIDES as u32 {
        for j in 0..w as u32 - 1 {
            let q = k * w as u32 + j;
            rim.index.extend([q, q + 1, q + w as u32, q + w as u32, q + 1, q + w as u32 + 1]);
        }
    }
    let mut water = Form::default();
    const RINGS: usize = 8;
    for r in 0..=RINGS {
        for k in 0..=SIDES {
            let a = (k % SIDES) as f32 / SIDES as f32 * TAU;
            let t = r as f32 / RINGS as f32;
            let q = c + Vec2::from_angle(a) * if cone { 0.36 } else { edge(a) - 0.02 } * t;
            water.pos.push(Vec3::new(q.x, level - if cone { 0.12 } else { 0.0 }, q.y));
            water.normal.push(Vec3::Y);
            water.uv.push(Vec2::new((1.0 - t) * edge(a), i as f32));
            water.tint.push([1.0; 4]);
        }
    }
    let w = SIDES as u32 + 1;
    for r in 0..RINGS as u32 {
        for k in 0..SIDES as u32 {
            let q = r * w + k;
            water.index.extend([q, q + w, q + 1, q + 1, q + w, q + w + 1]);
        }
    }
    (rim, water, Vec3::new(x, level, z))
}

type Work = std::thread::JoinHandle<Mark>;
static BEGUN: std::sync::Mutex<Vec<Work>> = std::sync::Mutex::new(vec![]);

/// Начать строить заранее, каждую примету в своём потоке: пока игра расставляет камни и землю, они поспеют.
pub fn begin() {
    let mut all = BEGUN.lock().unwrap();
    if all.is_empty() {
        all.extend([bones as fn() -> Mark, arch, needles, steps].map(|f| std::thread::spawn(f)));
    }
}

/// Всё твёрдое разом.
pub fn marks() -> Vec<Mark> {
    begin();
    std::mem::take(&mut *BEGUN.lock().unwrap()).into_iter().map(|h| h.join().unwrap()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn volume(f: &Form) -> f32 {
        let v = |i: u32| f.pos[i as usize];
        f.index.chunks(3).map(|t| v(t[0]).dot(v(t[1]).cross(v(t[2])))).sum()
    }

    #[test]
    fn marks_are_whole_and_face_outward() {
        for m in marks() {
            for f in [&m.near, &m.far, &m.floor] {
                assert!(f.pos.iter().chain(&f.normal).all(|v| v.is_finite()), "{}", m.name);
                assert!(volume(&f.clone().shifted()) < 0.0, "{} вывернута", m.name);
            }
            eprintln!("{}: вблизи {} треугольников, вдали {}, глыб {}, капсул {}", m.name, m.near.index.len() / 3, m.far.index.len() / 3, m.lumps.len(), m.pills.len());
            assert!(m.near.index.len() / 3 < 260_000 && m.far.index.len() / 3 < 60_000);
        }
    }

    /// У подошвы скал сетка уходит под землю по всему кругу.
    #[test]
    fn rocks_do_not_hang() {
        for i in 0..NEEDLES.len() {
            let (at, f, ..) = needle(i);
            for k in 0..48 {
                let d = Vec2::from_angle(k as f32 * TAU / 48.0);
                let mut r = 0.0;
                while r < 9.0 {
                    let q = Vec2::new(at.x, at.z) + d * r;
                    if f(Vec3::new(d.x * r, land::height(q) - at.y, d.y * r)) > 0.0 { break }
                    r += 0.1;
                }
                let q = Vec2::new(at.x, at.z) + d * r;
                assert!((0.6..8.9).contains(&r) && land::height(q) - at.y > -1.7, "игла {i}: {r}");
            }
        }
    }

    /// Прыжок самого обычного зверя 0,67 м: по столбам можно забраться с земли доверху.
    #[test]
    fn steps_can_be_climbed() {
        let all: Vec<(Vec2, f32)> = (-14..=14).flat_map(|j| (-13..=13).filter_map(move |i| post(i, j).map(|t| (seat(i, j), t)))).collect();
        let mut got: Vec<bool> = all.iter().map(|(c, t)| c.x > STEPS.x && t - land::height(*c) < 0.51).collect();
        assert!(got.iter().any(|g| *g));
        for _ in 0..60 {
            for a in 0..all.len() {
                got[a] |= (0..all.len()).any(|b| got[b] && all[a].0.distance(all[b].0) < 1.4 && all[a].1 - all[b].1 < 0.51);
            }
        }
        let high = all.iter().map(|a| a.1).fold(f32::MIN, f32::max);
        let best = all.iter().zip(&got).filter(|(_, g)| **g).map(|(a, _)| a.1).fold(f32::MIN, f32::max);
        assert!(best > high - 0.5, "самый высокий {high}, допрыгнуть можно до {best}");
    }

    #[test]
    fn hot_pools_hold_water() {
        for i in 0..=POOLS.len() {
            let (rim, water, at) = pool(i);
            assert!(rim.pos.iter().chain(&water.pos).all(|p| p.is_finite()));
            let high = at.y - land::height(Vec2::new(at.x, at.z));
            assert!((0.05..1.6).contains(&high), "лужа {i}: борт {high}");
        }
    }

    impl Form {
        /// Объём считаем от своей середины, иначе мелкие щели далеко от нуля весят больше самой формы.
        fn shifted(mut self) -> Form {
            let mid = self.pos.iter().sum::<Vec3>() / self.pos.len() as f32;
            self.pos.iter_mut().for_each(|p| *p -= mid);
            self
        }
    }
}
