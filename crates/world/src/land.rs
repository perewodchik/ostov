//! Земля у лагуны: высота, где растёт трава и где что стоит.
use crate::{fbm, flora, hash, landmarks, map, noise};
use glam::{Vec2, Vec3};
use std::collections::HashMap;
use std::sync::OnceLock;

pub const WATER: f32 = -0.32;
/// Где стоят звери игроков. Вокруг этих мест земля ровная.
pub const PLACES: [Vec2; 4] = [Vec2::new(0.0, 0.0), Vec2::new(-3.4, -4.2), Vec2::new(3.0, -3.8), Vec2::new(-0.6, -8.4)];

fn flat(p: Vec2, f: f32, seed: u32) -> f32 {
    noise(Vec3::new(p.x * f, 0.37, p.y * f), seed) - 0.5
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Где по этой широте кромка моря: бухта за лагуной, мыс на севере, мелкий залив с манграми на юге.
fn coast(z: f32) -> f32 {
    let far = smooth(26.0, 60.0, z.abs());
    -8.2 + smooth(-14.0, -34.0, z) * 13.0 + smooth(16.0, 40.0, z) * 6.0
        - bump(z, -58.0, -80.0, -104.0, -126.0) * 42.0
        + bump(z, 72.0, 98.0, 118.0, 152.0) * 32.0
        + far * (16.0 * flat(Vec2::new(0.0, z), 0.021, 41) + 6.0 * flat(Vec2::new(0.0, z), 0.07, 40))
}

/// До изрезанного берега меряем по прямой, а не поперёк карты.
fn from_coast(p: Vec2) -> f32 {
    static LINE: OnceLock<Vec<Vec2>> = OnceLock::new();
    let line = LINE.get_or_init(|| (-160..=160).map(|i| i as f32 * 2.0).map(|z| Vec2::new(coast(z), z)).collect());
    let across = p.x - coast(p.y);
    let near = smooth(20.0, 40.0, p.y.abs());
    if near <= 0.0 || across.abs() > 90.0 {
        return across;
    }
    let mid = (p.y / 2.0) as i32 + 160;
    let mut best = across.abs();
    for k in (mid - 46).max(0)..(mid + 46).min(320) {
        let (a, b) = (line[k as usize], line[k as usize + 1]);
        let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
        best = best.min(p.distance(a.lerp(b, t)));
    }
    let k = near * smooth(90.0, 60.0, across.abs());
    across + (best.copysign(across) - across) * k
}

/// Поднимается от `a` к `b`, держится до `c` и сходит к `d`.
fn bump(x: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    smooth(a, b, x) * smooth(d, c, x)
}

/// Сколько метров до кромки моря: плюс на суше.
pub fn inland(p: Vec2) -> f32 {
    from_coast(p) + 3.4 * flat(p, 0.085, 3) + 1.3 * flat(p, 0.33, 4) + 0.35 * flat(p, 1.1, 5)
}

/// Полширины реки: у озера и в устье шире.
fn river_width(t: f32) -> f32 {
    3.2 + 4.5 * smooth(0.72, 1.0, t) + 5.5 * smooth(0.10, 0.0, t)
}

/// Метров от берега реки или озера: минус в воде.
fn bank(p: Vec2) -> f32 {
    let (off, t) = map::along(p, &map::RIVER);
    off - river_width(t) + 2.4 * flat(p, 0.11, 61) + 0.8 * flat(p, 0.45, 62)
}

/// Метров до любой воды. Вдоль реки пляж вдвое уже морского.
pub fn shore(p: Vec2) -> f32 {
    inland(p).min(bank(p) * 2.0)
}

/// Насколько мы внутри места: 1 посередине, 0 снаружи, край неровный.
fn inside(i: usize, p: Vec2) -> f32 {
    let s = &map::SITES[i];
    let d = p.distance(s.at) + s.round * 0.55 * (flat(p, 0.045, 70 + i as u32) + 0.5 * flat(p, 0.13, 80 + i as u32));
    smooth(s.round * 1.10, s.round * 0.72, d)
}

/// Метров вглубь плоскогорья: минус внизу.
fn brow(p: Vec2) -> f32 {
    let near_fall = smooth(34.0, 7.0, p.distance(Vec2::new(163.0, 26.0)));
    let wild = 58.0 * flat(p, 0.0135, 63) + 17.0 * flat(p, 0.043, 64) + 5.0 * flat(p, 0.14, 65) + 1.6 * flat(p, 0.42, 65);
    p.x - 163.0 - wild * (1.0 - near_fall) + 0.6 * flat(p, 0.8, 66)
}

/// Чем покрыта земля, всё от 0 до 1.
#[derive(Clone, Copy, Default, Debug)]
pub struct Cover {
    /// Прелая листва под пологом.
    pub forest: f32,
    /// Ил на отмели.
    pub mud: f32,
    /// Голый камень плоскогорья и мыса.
    pub rock: f32,
    /// Цветная корка горячих источников.
    pub mineral: f32,
    /// Сыпучий песок дюн.
    pub dune: f32,
    /// Рыжая глина оврагов.
    pub clay: f32,
    /// Луг с высокой травой.
    pub meadow: f32,
    /// Протоптанная тропа.
    pub trail: f32,
}

pub fn cover(p: Vec2) -> Cover {
    let up = smooth(-1.0, 4.0, brow(p));
    let trail = trail(p);
    Cover {
        forest: inside(4, p) * (1.0 - 0.8 * up),
        mud: inside(2, p),
        rock: (up * (0.45 + 0.55 * inside(8, p))).max(inside(5, p)),
        mineral: inside(7, p),
        dune: inside(1, p),
        clay: inside(9, p) * (1.0 - up),
        meadow: inside(3, p),
        trail: smooth(1.35, 0.15, trail + 1.5 * flat(p, 0.55, 67)) * (0.62 + 0.55 * noise(Vec3::new(p.x * 0.16, 0.0, p.y * 0.16), 32)).min(1.0),
    }
}

/// Тропа как её проложили: через каждые полтора метра место и высота. Подъём нигде не круче 20 градусов.
struct Track {
    dots: Vec<Vec3>,
    low: Vec2,
    high: Vec2,
}

fn tracks() -> &'static [Track] {
    static T: OnceLock<Vec<Track>> = OnceLock::new();
    T.get_or_init(|| {
        let mut all: Vec<Track> = vec![];
        for line in &map::TRAILS {
            // следующая тропа начинается с высоты прежних, поэтому на развилке нет ступеньки
            let lay = |p: Vec2| tread(p, lay(p), &all);
            let mut dots = vec![];
            // углы ломаной скругляет сплайн: звери прямо не ходят
            for i in 0..line.len() - 1 {
                let at = |k: isize| line[(i as isize + k).clamp(0, line.len() as isize - 1) as usize];
                let (a, b, c, d) = (at(-1), at(0), at(1), at(2));
                let n = (b.distance(c) / 1.5).ceil() as usize;
                for k in 0..n {
                    let t = k as f32 / n as f32;
                    let q = 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t);
                    dots.push(Vec3::new(q.x, lay(q).max(WATER - 0.17), q.y));
                }
            }
            let e = *line.last().unwrap();
            dots.push(Vec3::new(e.x, lay(e).max(WATER - 0.17), e.y));
            // склон размазывается вдоль тропы, пока по нему не станет легко идти
            for _ in 0..900 {
                let was: Vec<f32> = dots.iter().map(|d| d.y).collect();
                for i in 1..was.len() - 1 {
                    let run = 1.5 * 0.34;
                    if (was[i] - was[i - 1]).abs() > run || (was[i + 1] - was[i]).abs() > run {
                        dots[i].y = was[i] * 0.4 + (was[i - 1] + was[i + 1]) * 0.3;
                    }
                }
            }
            for _ in 0..6 {
                let was: Vec<f32> = dots.iter().map(|d| d.y).collect();
                for i in 1..was.len() - 1 {
                    dots[i].y = (was[i - 1] + 2.0 * was[i] + was[i + 1]) * 0.25;
                }
            }
            let flat = dots.iter().map(|d: &Vec3| Vec2::new(d.x, d.z));
            let (low, high) = (flat.clone().fold(Vec2::MAX, Vec2::min) - 26.0, flat.fold(Vec2::MIN, Vec2::max) + 26.0);
            all.push(Track { dots, low, high });
        }
        all
    })
}

impl Track {
    /// Сколько до этой тропы и какой она тут высоты. Дальше 26 метров не ищет.
    fn near(&self, p: Vec2) -> (f32, f32) {
        let mut best = (f32::MAX, 0.0);
        if p.x < self.low.x || p.y < self.low.y || p.x > self.high.x || p.y > self.high.y {
            return best;
        }
        for w in self.dots.windows(2) {
            let (a, b) = (Vec2::new(w[0].x, w[0].z), Vec2::new(w[1].x, w[1].z));
            if (p.x - a.x).abs() > 28.0 || (p.y - a.y).abs() > 28.0 {
                continue;
            }
            let k = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-4)).clamp(0.0, 1.0);
            let off = p.distance(a.lerp(b, k));
            if off < best.0 {
                best = (off, w[0].y + (w[1].y - w[0].y) * k);
            }
        }
        best
    }
}

/// Метров до ближайшей тропы.
pub(crate) fn trail(p: Vec2) -> f32 {
    tracks().iter().map(|t| t.near(p).0).fold(f32::MAX, f32::min)
}

/// Высота с врезанными в склон тропами: чем больше срыто или насыпано, тем шире откос.
fn tread(p: Vec2, mut h: f32, tracks: &[Track]) -> f32 {
    for t in tracks {
        let (off, y) = t.near(p);
        if off < 26.0 {
            let wide = 1.0 + (1.15 + 0.7 * flat(p, 0.21, 33)) * (h - y).abs();
            h += (y + 0.05 * flat(p, 0.9, 43) - h) * smooth(wide + 1.2, 0.9, off);
        }
    }
    h
}

/// Земля без троп.
fn lay(p: Vec2) -> f32 {
    let d = inland(p);
    let beach = WATER + if d > 0.0 { 0.32 * smooth(0.0, 6.5, d) + 0.02 * d.min(3.0) } else { -(d.abs() * 0.075).min(2.6) - 0.10 * smooth(0.0, 2.0, -d) };
    let near = PLACES.iter().map(|c| c.distance(p)).fold(f32::MAX, f32::min);
    let calm = smooth(1.8, 5.0, near);
    let bumps = flat(p, 0.22, 7) * 0.42 + flat(p, 0.75, 8) * 0.13 + flat(p, 1.6, 9) * 0.045;
    let mut h = beach + bumps * calm * smooth(-1.0, 4.0, d);
    // холмы за спиной
    let hill = smooth(12.0, 60.0, d);
    let roll = noise(Vec3::new(p.x * 0.028, 0.0, p.y * 0.028), 11);
    h += hill * (3.0 + 7.0 * roll);
    // луг ровнее, а дерево стоит на бугре
    let meadow = inside(3, p);
    if meadow > 0.0 {
        let soft = 3.6 + 1.8 * roll + 0.9 * flat(p, 0.075, 68);
        h += (soft + bumps - h) * meadow * 0.85;
    }
    h += 3.4 * (-(p.distance(map::GIANT) / 13.0).powi(2)).exp();
    // лес на буграх, между ними сырые ложбины
    let forest = inside(4, p);
    if forest > 0.0 {
        let knoll = noise(Vec3::new(p.x * 0.085, 0.0, p.y * 0.085), 69);
        h += forest * (2.6 * knoll * knoll + 0.5 * flat(p, 0.45, 60) - 0.6);
    }
    // овраги: останцы из слоёв глины, между ними сухие русла
    let clay = inside(9, p);
    if clay > 0.0 {
        let q = p + Vec2::new(flat(p, 0.09, 38), flat(p, 0.09, 37)) * 9.0;
        let v = (2.0 * noise(Vec3::new(q.x * 0.047, 0.0, q.y * 0.047), 36) - 1.0).abs();
        let w = (2.0 * noise(Vec3::new(q.x * 0.12, 0.0, q.y * 0.12), 35) - 1.0).abs();
        let tall = smooth(0.10, 0.42, v) * (4.5 + 6.0 * roll) * (0.55 + 0.45 * smooth(0.05, 0.30, w));
        // каждый слой чуть выступает полкой
        let k = tall / 1.15;
        let shelf = (k.floor() + smooth(0.30, 0.95, k - k.floor())) * 1.15;
        h += (2.2 + 2.0 * roll + shelf + 0.10 * flat(p, 1.3, 34) - h) * clay;
    }
    // дюны: пологий бок к морю, крутой от моря
    let dune = inside(1, p) * smooth(3.0, 9.0, d);
    if dune > 0.0 {
        let wave = p.x * 0.17 + p.y * 0.07 + 2.6 * flat(p, 0.06, 59);
        let k = wave - wave.floor();
        let ridge = if k < 0.72 { smooth(0.0, 0.72, k) } else { smooth(1.0, 0.72, k) };
        let ridge = ridge + (0.45 - ridge) * landmarks::sheltered(p);
        h += (0.9 + 1.7 * ridge * (0.45 + 1.1 * noise(Vec3::new(p.x * 0.07, 3.0, p.y * 0.07), 58)) - h) * dune * 0.9;
    }
    // мыс: плита из тёмного камня, обрывается в море
    let cape = inside(5, p);
    if cape > 0.0 {
        let slab = smooth(0.0, 5.0, d) * (2.6 + 2.2 * roll + 0.9 * (flat(p, 0.16, 57) * 5.0).round() / 5.0 + 0.25 * flat(p, 1.1, 56)) + WATER;
        h += (slab - h) * cape * smooth(-1.0, 2.0, d);
    }
    // плоскогорье: стена в два уступа
    let e = brow(p);
    if e > -14.0 {
        // уступ то широкий, то сходит на нет, а стену режут промоины
        let cut = 3.4 * (1.0 - (2.0 * noise(Vec3::new(p.x * 0.10, 0.0, p.y * 0.10), 31) - 1.0).abs()).powi(3) * smooth(6.0, 14.0, p.distance(map::FALL_LIP));
        let e = e - cut;
        let part = 0.35 + 0.5 * noise(Vec3::new(p.x * 0.035, 0.0, p.y * 0.035), 30);
        let wide = 0.3 + 5.5 * noise(Vec3::new(p.x * 0.05, 0.0, p.y * 0.05), 55).powi(2);
        let step = part * smooth(-1.6, 0.7, e) + (1.0 - part) * smooth(wide, wide + 2.2, e + 1.5 * flat(p, 0.17, 55));
        let foot = 1.8 * smooth(-13.0, -1.5, e) * (0.5 + flat(p, 0.2, 54));
        let top = 21.0 + 3.0 * flat(p, 0.022, 53) + 1.1 * flat(p, 0.10, 52) + 0.35 * flat(p, 0.5, 51);
        h = h + foot.max(0.0) * (1.0 - step) + (top - h) * step;
        // источники сидят в плоской чаше с уступами
        let bowl = inside(7, p);
        if bowl > 0.0 {
            let r = p.distance(map::SITES[7].at) + 16.0 * flat(p, 0.05, 50) + 6.0 * flat(p, 0.17, 39);
            let shelf = r / 5.5;
            let shelf = shelf.floor() + smooth(0.72, 1.0, shelf - shelf.floor());
            h += (19.2 + 0.42 * shelf - h) * bowl;
        }
        // на иглах рваный камень
        let raw = inside(8, p);
        h += raw * (1.6 * (noise(Vec3::new(p.x * 0.14, 0.0, p.y * 0.14), 49) - 0.4).max(0.0) + 0.5 * flat(p, 0.6, 48));
        // ручей бежит к краю и точит в нём ложбину
        let (off, t) = map::along(p, &map::STREAM);
        if off < 6.0 {
            h -= (0.75 + 0.8 * smooth(0.7, 1.0, t)) * smooth(2.6 + flat(p, 0.4, 47), 0.7, off) * smooth(0.0, 0.08, t) * smooth(-0.5, 2.5, e);
        }
    }
    // отмель: ил и островки, вода по щиколотку
    let mud = inside(2, p);
    if mud > 0.0 {
        let isle = noise(Vec3::new(p.x * 0.10, 0.0, p.y * 0.10), 46);
        let bed = WATER - 0.30 + 0.75 * smooth(0.42, 0.78, isle) + 0.16 * flat(p, 0.5, 45) + 0.05 * flat(p, 1.5, 44);
        let deep = smooth(-30.0, -8.0, d);
        h += (bed - h) * mud * deep;
    }
    // русло: вода вровень с морем, берег пологий, в холмах круче
    let b = bank(p);
    if b < 40.0 {
        let wall = if b < 0.0 {
            WATER - 0.12 - 0.95 * smooth(0.0, -3.4, b) - 0.9 * smooth(-4.0, -8.0, b)
        } else {
            WATER - 0.12 + 0.20 * b.min(2.5) + 0.34 * (b - 2.5).max(0.0) + 0.012 * b * b + bumps * smooth(0.5, 3.0, b)
        };
        // под водопадом стена остаётся стеной
        let k = 0.8;
        let low = -((-h / k).exp() + (-wall / k).exp()).ln() * k;
        h += (low.min(h) - h) * smooth(1.5, -2.5, e);
    }
    h
}

/// Горы вокруг мира: ходить туда нельзя, их видно отовсюду.
fn ridge(p: Vec2) -> f32 {
    let far = smooth(map::REACH - 6.0, map::REACH + 150.0, p.distance(map::MIDDLE));
    if far <= 0.0 {
        return 0.0;
    }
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
    far * (sum * 96.0 - 11.0)
}

fn shape(p: Vec2) -> f32 {
    tread(p, lay(p) + ridge(p), tracks())
}

/// Шаг сетки высот, м. На ней стоят и рисунок земли, и столкновения, и лапы, поэтому они не расходятся.
pub const GRAIN: f32 = 0.25;
const LOW: Vec2 = Vec2::new(-104.0, -200.0);
const WIDE: usize = 1600;
const DEEP: usize = 1600;

struct Table {
    h: Vec<f32>,
}

fn table() -> &'static Table {
    static T: OnceLock<Table> = OnceLock::new();
    T.get_or_init(|| {
        tracks();
        let mut h = vec![0f32; (WIDE + 1) * (DEEP + 1)];
        let crew = std::thread::available_parallelism().map_or(4, |n| n.get()).min(16);
        let next = std::sync::Mutex::new(h.chunks_mut(WIDE + 1).enumerate());
        std::thread::scope(|s| {
            for _ in 0..crew {
                s.spawn(|| loop {
                    let Some((j, row)) = next.lock().unwrap().next() else { return };
                    for (i, v) in row.iter_mut().enumerate() {
                        *v = shape(LOW + Vec2::new(i as f32, j as f32) * GRAIN);
                    }
                });
            }
        });
        Table { h }
    })
}

/// Высота земли. Внутри мира берётся с готовой сетки, поэтому быстрая и ровно такая, как нарисовано.
pub fn height(p: Vec2) -> f32 {
    let q = (p - LOW) / GRAIN;
    if !(q.x >= 0.0 && q.y >= 0.0 && q.x < WIDE as f32 && q.y < DEEP as f32) {
        return if p.is_finite() { shape(p) } else { WATER - 3.0 };
    }
    let (i, j) = (q.x as usize, q.y as usize);
    let (x, y) = (q.x - i as f32, q.y - j as f32);
    let t = table();
    let at = |i: usize, j: usize| t.h[i + j * (WIDE + 1)];
    let (b, c) = (at(i + 1, j), at(i, j + 1));
    if x + y < 1.0 {
        let a = at(i, j);
        a + (b - a) * x + (c - a) * y
    } else {
        let d = at(i + 1, j + 1);
        d + (c - d) * (1.0 - x) + (b - d) * (1.0 - y)
    }
}

/// Сколько метров до края мира: внутри плюс. Дальше края ни игрок, ни звери не ходят.
pub fn edge(p: Vec2) -> f32 {
    map::REACH - p.distance(map::MIDDLE)
}

/// Насколько круто: 0 ровно, 1 стена.
pub fn steep(p: Vec2) -> f32 {
    1.0 - normal(p, 0.5).y
}

/// Густота травы: 0 голая земля, 1 луг.
pub fn grass(p: Vec2) -> f32 {
    grass_on(p, &cover(p))
}

pub fn grass_on(p: Vec2, c: &Cover) -> f32 {
    let d = shore(p);
    let near = PLACES.iter().map(|c| c.distance(p)).fold(f32::MAX, f32::min);
    let patch = 0.5 + fbm(Vec3::new(p.x * 0.30, 0.0, p.y * 0.30), 21) * 1.5;
    let edge = smooth(2.2, 7.0, d + (patch - 0.5) * 5.5) * smooth(0.4, 1.4, d);
    // под ногами трава вытоптана
    let g = edge * smooth(0.0, 0.45, patch + 0.25 + 0.6 * smooth(14.0, 34.0, d)) * (0.22 + 0.78 * smooth(0.9, 2.4, near + (patch - 0.5) * 1.2));
    let thin = smooth(0.35, 0.75, patch);
    (g * (1.0 - 0.75 * c.forest * (1.0 - 0.5 * thin)) * (1.0 - c.mud) * (1.0 - c.rock * (1.0 - 0.45 * thin)) * (1.0 - 0.97 * c.mineral) * (1.0 - 0.93 * c.clay)
        * (1.0 - 0.92 * c.dune * (1.0 - 0.6 * smooth(0.62, 0.85, patch))) * (1.0 - 0.94 * c.trail) * smooth(0.22, 0.10, steep(p))).clamp(0.0, 1.0)
}

#[derive(Default)]
pub struct Terrain {
    pub pos: Vec<Vec3>,
    pub normal: Vec<Vec3>,
    /// x: трава, больше единицы там, где она высокая; y: насколько близко камень, 1 у самой подошвы.
    pub kind: Vec<Vec2>,
    /// x: тропа, y: горы за краем мира, а с минусом рыжая глина.
    pub way: Vec<Vec2>,
    /// Лес (больше половины) или ил (меньше), дюны, камень, корка источников.
    pub cover: Vec<[f32; 4]>,
    pub index: Vec<u32>,
}

fn normal(p: Vec2, e: f32) -> Vec3 {
    let f = |x: f32, y: f32| height(p + Vec2::new(x, y));
    Vec3::new(f(-e, 0.0) - f(e, 0.0), 2.0 * e, f(0.0, -e) - f(0.0, e)).normalize()
}

/// Сторона куска земли, м, и сколько их в ряду: весь мир это 10 на 10 кусков.
pub const PATCH: f32 = 40.0;
pub const PATCHES: i32 = 10;
/// Через сколько узлов сетки берётся вершина на каждом уровне подробности.
pub const STRIDES: [usize; 4] = [1, 2, 4, 10];

/// Насколько близко камень: 1 у самой подошвы. Там земля темнее.
pub(crate) fn shade(p: Vec2) -> f32 {
    static G: OnceLock<HashMap<(i32, i32), Vec<(Vec2, f32, f32)>>> = OnceLock::new();
    let grid = G.get_or_init(|| {
        let mut g: HashMap<(i32, i32), Vec<_>> = HashMap::new();
        for (c, size, ..) in stones() {
            let c = Vec2::new(c.x, c.z);
            let wide = (size.x + size.z) * 0.22 + 0.4 + 0.8 * size.y;
            let (lo, hi) = (((c - wide) / 4.0).floor(), ((c + wide) / 4.0).floor());
            for j in lo.y as i32..=hi.y as i32 {
                for i in lo.x as i32..=hi.x as i32 {
                    g.entry((i, j)).or_default().push((c, (size.x + size.z) * 0.22, 0.07 + 0.16 * size.y));
                }
            }
        }
        g
    });
    let k = (p / 4.0).floor();
    grid.get(&(k.x as i32, k.y as i32)).map_or(0.0, |v| v.iter().map(|(c, out, soft)| (-(p.distance(*c) - out).max(0.0) / soft).exp()).fold(0.0, f32::max))
}

impl Terrain {
    /// Точка земли со всем, что нужно её шейдеру.
    pub fn dot(&mut self, p: Vec2, y: f32, n: Vec3) {
        let c = cover(p);
        self.pos.push(Vec3::new(p.x, y, p.y));
        self.normal.push(n);
        let g = grass_on(p, &c);
        self.kind.push(Vec2::new(g + g * high_grass(p, &c), shade(p)));
        let wild = smooth(map::REACH - 4.0, map::REACH + 26.0, p.distance(map::MIDDLE));
        self.way.push(Vec2::new(c.trail, wild - c.clay * (1.0 - wild)));
        self.cover.push([0.5 + 0.5 * (c.forest - c.mud).clamp(-1.0, 1.0), c.dune, c.rock, c.mineral]);
    }

    fn weave(&mut self, base: u32, w: u32, h: u32, skip: impl Fn(u32, u32) -> bool) {
        for j in 0..h - 1 {
            for i in 0..w - 1 {
                if !skip(i, j) {
                    let q = base + i + j * w;
                    self.index.extend([q, q + 1, q + w, q + 1, q + w + 1, q + w]);
                }
            }
        }
    }
}

/// Кусок земли. По краям у него опущенная юбка: на стыке кусков разной подробности не видно щели.
pub fn patch(cx: i32, cz: i32, level: usize) -> Terrain {
    let stride = STRIDES[level.min(3)];
    let step = stride as f32 * GRAIN;
    let n = (PATCH / step).round() as i32;
    let corner = LOW + Vec2::new(cx as f32, cz as f32) * PATCH;
    let mut t = Terrain::default();
    for j in -1..=n + 1 {
        for i in -1..=n + 1 {
            let (a, b) = (i.clamp(0, n), j.clamp(0, n));
            let p = corner + Vec2::new(a as f32, b as f32) * step;
            let low = if (a, b) == (i, j) { 0.0 } else { 0.25 + step * 0.7 };
            if low > 0.0 {
                t.pos.push(Vec3::new(p.x, height(p) - low, p.y));
                t.normal.push(normal(p, (step * 0.5).max(GRAIN)));
                t.kind.push(Vec2::new(0.0, 0.0));
                t.way.push(Vec2::ZERO);
                t.cover.push([0.0; 4]);
            } else {
                t.dot(p, height(p), normal(p, (step * 0.5).max(GRAIN)));
            }
        }
    }
    let w = n as u32 + 3;
    // юбка красится, как край над ней
    for j in 0..w {
        for i in 0..w {
            let (a, b) = (i.clamp(1, w - 2), j.clamp(1, w - 2));
            if (a, b) != (i, j) {
                let (from, to) = ((a + b * w) as usize, (i + j * w) as usize);
                t.kind[to] = t.kind[from];
                t.way[to] = t.way[from];
                t.cover[to] = t.cover[from];
            }
        }
    }
    t.weave(0, w, w, |_, _| false);
    t
}

/// Высоты куска для столкновений: (n + 1)² чисел через `GRAIN * 2`.
pub fn solid(cx: i32, cz: i32) -> Vec<f32> {
    let step = GRAIN * 2.0;
    let n = (PATCH / step) as i32;
    let corner = LOW + Vec2::new(cx as f32, cz as f32) * PATCH;
    (0..=n).flat_map(|j| (0..=n).map(move |i| height(corner + Vec2::new(i as f32, j as f32) * step))).collect()
}

/// Где у куска середина.
pub fn patch_middle(cx: i32, cz: i32) -> Vec2 {
    LOW + (Vec2::new(cx as f32, cz as f32) + 0.5) * PATCH
}

/// Горы вокруг: крупная сетка с дырой на месте мира.
pub fn rim() -> Terrain {
    const N: i32 = 132;
    let step = 10.0;
    let corner = LOW - Vec2::splat(46.0 * step);
    let mut t = Terrain::default();
    for j in 0..=N {
        for i in 0..=N {
            let p = corner + Vec2::new(i as f32, j as f32) * step;
            t.dot(p, height(p), normal(p, step * 0.35));
        }
    }
    let hole = 46..46 + 40;
    t.weave(0, N as u32 + 1, N as u32 + 1, |i, j| hole.contains(&i) && hole.contains(&j));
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
    /// Высокая сухая трава луга.
    Tall,
    /// Деревья леса: с досками корней, стройное, корявое на три ствола.
    Kapok,
    Slim,
    Gnarl,
    /// Поваленный ствол.
    Log,
    Mangrove,
    /// Колышки мангровых корней в иле.
    Pencil,
    /// Подлесок с крупными листьями.
    Shrub,
    /// Грибы кучкой и большой гриб.
    Caps,
    Parasol,
    /// Сочные столбики в оврагах.
    Succulent,
    /// Жёсткие подушки и сухие кустики наверху.
    Cushion,
    Twigs,
    /// Плодовый куст.
    Berry,
}

pub const KINDS: [Kind; 20] = [
    Kind::Meadow, Kind::Sedge, Kind::Flower, Kind::Fern, Kind::Tree, Kind::TreeFern, Kind::Tall, Kind::Kapok, Kind::Slim, Kind::Gnarl, Kind::Log, Kind::Mangrove, Kind::Pencil,
    Kind::Shrub, Kind::Caps, Kind::Parasol, Kind::Succulent, Kind::Cushion, Kind::Twigs, Kind::Berry,
];

impl Kind {
    /// Стоит по общему списку `flora::woods`, а не рассыпано по клеткам.
    pub fn placed(self) -> bool {
        matches!(self, Kind::Kapok | Kind::Slim | Kind::Gnarl | Kind::Log | Kind::Mangrove | Kind::Berry)
    }

    /// Шаг посадки, м.
    fn step(self) -> f32 {
        match self {
            Kind::Meadow => 0.135,
            Kind::Sedge => 0.26,
            Kind::Flower => 0.55,
            Kind::Fern => 1.9,
            Kind::Tree => 4.6,
            Kind::TreeFern => 5.2,
            Kind::Tall => 0.24,
            Kind::Pencil => 0.62,
            Kind::Shrub => 1.45,
            Kind::Caps => 1.3,
            Kind::Parasol => 2.3,
            Kind::Succulent => 2.1,
            Kind::Cushion => 1.25,
            Kind::Twigs => 1.9,
            _ => 5.0,
        }
    }

    fn salt(self) -> u32 {
        self as u32 * 101 + 31
    }

    /// Насколько вероятно растение в этой точке и какого оно роста.
    fn fits(self, p: Vec2, r: &dyn Fn(i32) -> f32) -> (f32, f32) {
        let d = shore(p);
        let c = cover(p);
        let g = grass_on(p, &c);
        let near = PLACES.iter().map(|c| c.distance(p)).fold(f32::MAX, f32::min);
        let clump = 0.5 + fbm(Vec3::new(p.x * 0.5, 0.0, p.y * 0.5), self.salt()) * 1.6;
        let clear = smooth(1.6, 3.2, trail(p));
        // наверху ветрено и сухо: пальмам там не место
        let below = smooth(2.0, -3.0, brow(p));
        match self {
            Kind::Meadow => (g * (0.85 + 0.3 * smooth(0.30, 0.62, clump)) * (1.0 - 0.80 * high_grass(p, &c)), (0.62 + 0.90 * g * clump.clamp(0.1, 1.3)) * (0.80 + 0.70 * r(5) * r(8))),
            Kind::Sedge => (smooth(-1.4, -0.3, d) * smooth(2.6, 1.0, d) * smooth(0.45, 0.70, clump) * smooth(2.0, 3.0, near) * clear, 0.7 + 0.6 * r(5)),
            Kind::Flower => (g * smooth(0.55, 0.80, clump) * 0.42 * smooth(1.5, 2.5, near), 0.55 + 0.5 * r(5)),
            Kind::Fern => ((g * smooth(0.35, 0.6, clump) * 0.65 * smooth(3.2, 4.6, near) * (1.0 - 0.9 * c.meadow)).max(c.forest * 0.62 * smooth(0.30, 0.55, clump)) * clear, (0.65 + 0.7 * r(5)) * (1.0 + 0.5 * c.forest)),
            // пальмы любят берег и стоят врозь, папоротники прячутся выше и гуще
            Kind::Tree => {
                let grove = 0.5 + fbm(Vec3::new(p.x * 0.055, 1.0, p.y * 0.055), 91) * 1.7;
                let shore = 1.0 - 0.93 * smooth(9.0, 46.0, inland(p));
                let calm = (1.0 - c.meadow) * (1.0 - c.forest) * (1.0 - c.rock) * (1.0 - c.mud) * (1.0 - 0.95 * c.clay) * (1.0 - 0.7 * c.dune) * clear;
                (smooth(3.6, 6.5, d) * smooth(9.0, 13.0, near) * (0.05 + 0.42 * smooth(0.42, 0.75, grove)) * shore * calm * below, 0.62 + 0.75 * r(5).powf(0.8))
            }
            Kind::TreeFern => {
                let grove = 0.5 + fbm(Vec3::new(p.x * 0.07, 2.0, p.y * 0.07), 92) * 1.7;
                let calm = (1.0 - 0.96 * c.meadow) * (1.0 - c.rock) * (1.0 - c.mud) * (1.0 - 0.95 * c.clay) * (1.0 - c.dune) * clear;
                (smooth(8.0, 18.0, d) * smooth(10.0, 15.0, near) * (0.02 + 0.30 * smooth(0.45, 0.8, grove) + 0.28 * c.forest) * calm * below * room(p, c.forest), 0.55 + 1.0 * r(5))
            }
            Kind::Tall => (high_grass(p, &c) * g * (0.35 + 0.65 * smooth(0.25, 0.6, clump)), (0.70 + 0.55 * clump.clamp(0.0, 1.2)) * (0.8 + 0.4 * r(5))),
            // колышки торчат из ила только вокруг мангров
            Kind::Pencil => {
                let h = height(p) - WATER;
                (c.mud * smooth(-0.24, -0.10, h) * smooth(0.20, 0.08, h) * smooth(5.5, 2.0, flora::near(p, &[Kind::Mangrove])) * clear * 0.85, 0.75 + 0.6 * r(5))
            }
            Kind::Shrub => (c.forest * smooth(0.42, 0.62, clump) * 0.80 * clear * room(p, c.forest * 0.4), 0.70 + 0.75 * r(5)),
            Kind::Caps => (c.forest * smooth(0.50, 0.72, clump) * 0.42 * clear, 0.7 + 0.7 * r(5)),
            Kind::Parasol => (c.forest * smooth(0.52, 0.70, clump) * 0.30 * clear, 0.55 + 0.65 * r(5) * r(8)),
            Kind::Succulent => (c.clay * smooth(0.42, 0.62, clump) * 0.62 * smooth(0.30, 0.14, steep(p)) * clear, 0.60 + 0.75 * r(5)),
            Kind::Cushion => (dry(p, &c) * smooth(0.46, 0.66, clump) * 0.60 * clear, 0.60 + 1.0 * r(5)),
            Kind::Twigs => ((dry(p, &c) * 0.40 + 0.22 * c.clay) * smooth(0.40, 0.62, clump) * smooth(0.30, 0.14, steep(p)) * clear, 0.70 + 0.7 * r(5)),
            _ => (0.0, 1.0),
        }
    }
}

/// Мелким деревьям место там, где они не перекроют проход между большими: 1 свободно, 0 тесно.
fn room(p: Vec2, wood: f32) -> f32 {
    if wood < 0.02 && p.distance(map::GIANT) > 12.0 {
        return 1.0;
    }
    let tight = flora::woods().all.iter().any(|(k, q)| Vec2::new(q.at.x, q.at.z).distance(p) < flora::girth(*k) * q.size + if wood > 0.45 { 1.9 } else { 0.4 });
    if tight || p.distance(map::GIANT) < 11.0 { 0.0 } else { 1.0 }
}

/// Голое ветреное плоскогорье: камень, но не мокрая корка источников.
fn dry(p: Vec2, c: &Cover) -> f32 {
    smooth(3.0, 9.0, brow(p)) * (1.0 - c.mineral) * smooth(0.26, 0.12, steep(p))
}

/// Где на лугу трава по грудь: пятнами, а вокруг дерева и на полянах её нет.
fn high_grass(p: Vec2, c: &Cover) -> f32 {
    let sweep = 0.5 + fbm(Vec3::new(p.x * 0.055, 0.0, p.y * 0.055), 42) * 1.8;
    c.meadow * smooth(0.36, 0.60, sweep) * smooth(8.0, 14.0, p.distance(map::GIANT))
}

/// Растения одного вида в квадрате со стороной `side`. Квадраты сходятся без швов.
pub fn plant_in(kind: Kind, cx: i32, cz: i32, side: f32) -> Vec<Plant> {
    let (step, salt) = (kind.step(), kind.salt());
    // деревья отходят от клетки дальше, чем на её размер: рядов и кучек не видно
    let loose = if matches!(kind, Kind::Tree | Kind::TreeFern) { 2.6 } else { 1.0 };
    let mid = Vec2::new(-1.0, -4.0);
    let low = Vec2::new(cx as f32, cz as f32) * side;
    let high = low + side;
    if kind.placed() {
        return flora::woods().of(kind).filter(|p| p.at.x >= low.x && p.at.z >= low.y && p.at.x < high.x && p.at.z < high.y).copied().collect();
    }
    let from = ((low - mid) / step - loose).floor().as_ivec2();
    let to = ((high - mid) / step + loose).ceil().as_ivec2();
    let mut out = vec![];
    for j in from.y..=to.y {
        for i in from.x..=to.x {
            let r = |k: i32| hash(i, j, k, salt);
            let p = mid + Vec2::new(i as f32 + (r(1) - 0.5) * loose, j as f32 + (r(2) - 0.5) * loose) * step;
            if p.x < low.x || p.y < low.y || p.x >= high.x || p.y >= high.y || edge(p) < -24.0 {
                continue;
            }
            let y = height(p);
            if !matches!(kind, Kind::Sedge | Kind::Pencil) && y < WATER + 0.03 || y < WATER - 0.5 {
                continue;
            }
            let (chance, size) = kind.fits(p, &r);
            if r(3) < chance && !landmarks::wet(p) && !(matches!(kind, Kind::Tree | Kind::TreeFern | Kind::Fern) && landmarks::taken(p)) {
                out.push(Plant { at: Vec3::new(p.x, y, p.y), turn: r(4) * std::f32::consts::TAU, size: size * (0.85 + 0.3 * r(6)), seed: r(7) });
            }
        }
    }
    out
}

/// Все растения вида в мире. Для деревьев: травы тут были бы миллионы.
pub fn plant(kind: Kind) -> Vec<Plant> {
    const SIDE: f32 = 40.0;
    (-6..=5).flat_map(|j| (-4..=7).flat_map(move |i| plant_in(kind, i, j, SIDE))).collect()
}

/// До какой высоты стволы твёрдые: выше не достаёт ни одна голова.
const REACH: f32 = 4.4;

/// Твёрдые стволы одного вида, кусками вдоль изгиба: низ, верх и толщина. У травы их нет.
pub fn trunks(kind: Kind, plants: &[Plant]) -> Vec<(Vec3, Vec3, f32)> {
    let mut out = vec![];
    let t = match kind {
        Kind::Tree => crate::plants::PALM,
        Kind::TreeFern => crate::plants::FERN,
        _ => {
            for p in plants {
                let (s, c) = p.turn.sin_cos();
                let at = |v: Vec3| p.at + Vec3::new(c * v.x + s * v.z, v.y, -s * v.x + c * v.z) * p.size;
                out.extend(flora::solid(kind, p.size).into_iter().map(|(a, b, r)| (at(a), at(b), r * p.size)));
            }
            return out;
        }
    };
    {
        for p in plants {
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
        out.push((Vec3::new(x, low - size.y * sink, z), size, if (60..70).contains(&seed) { hash((x * 7.0) as i32, (z * 7.0) as i32, 1, 5) } else { hash(seed as i32, 1, 1, 5) } * std::f32::consts::TAU, seed));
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
    // по всей долине: у обрыва и на камне часто, на лугу редко. Тропы и поляна у начала чистые
    let cells = (map::REACH / 5.5) as i32;
    for j in -cells..=cells {
        for i in -cells..=cells {
            let r = |k: i32| hash(i, j, k, 88);
            let p = map::MIDDLE + Vec2::new(i as f32 + r(1) * 0.9, j as f32 + r(2) * 0.9) * 5.5;
            if edge(p) < 1.0 || p.length() < 26.0 || inland(p) < -9.0 || trail(p) < 3.0 || p.distance(map::GIANT) < 9.0 || p.distance(map::FALL_FOOT) < 11.0 || landmarks::taken(p) {
                continue;
            }
            let (c, e, b) = (cover(p), brow(p), bank(p));
            let mut chance = 0.035 + 0.16 * c.forest + 0.30 * c.rock + 0.06 * c.clay;
            if (-9.0..-2.0).contains(&e) { chance = 0.50 }
            if (-1.5..3.0).contains(&b) { chance = chance.max(0.20) }
            if r(3) > chance * (1.0 - 0.8 * c.mineral) * (1.0 - 0.9 * c.dune) * (1.0 - 0.8 * c.mud) {
                continue;
            }
            let s = 0.62 + 2.3 * r(4).powi(4) + 0.6 * r(5) * (c.rock + smooth(-9.0, -3.0, e) * smooth(0.0, -2.0, e));
            put(p.x, p.y, Vec3::new(s * 1.3, s * (0.8 + 0.3 * r(6)), s), 0.26, 60 + (r(7) * 9.99) as u32);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let hard = trunks(Kind::Tree, &palm);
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
        for k in [Kind::Meadow, Kind::Sedge, Kind::Flower, Kind::Fern, Kind::Tree, Kind::TreeFern, Kind::Tall] {
            let v: Vec<_> = (-2..3).flat_map(|j| (-1..5).flat_map(move |i| plant_in(k, i, j, 24.0))).collect();
            assert!(v.len() > 20, "{k:?}: {}", v.len());
            assert!(v.iter().all(|p| (p.at.y - height(Vec2::new(p.at.x, p.at.z))).abs() < 1e-3));
            if k != Kind::Sedge {
                assert!(v.iter().all(|p| p.at.y > WATER), "{k:?} растёт в воде");
            }
        }
        // у каждого нового вида своё место
        for (k, site) in [(Kind::Kapok, 4), (Kind::Shrub, 4), (Kind::Caps, 4), (Kind::Parasol, 4), (Kind::Mangrove, 2), (Kind::Pencil, 2), (Kind::Succulent, 9), (Kind::Cushion, 8), (Kind::Twigs, 8)] {
            let v = plant(k);
            let s = &map::SITES[site];
            let near = v.iter().filter(|p| Vec2::new(p.at.x, p.at.z).distance(s.at) < s.round * 1.4).count();
            println!("{k:?}: {} всего, {near} у «{}»", v.len(), s.name);
            assert!(near >= 20, "{k:?}: {near}");
        }
    }
}
