//! Мелкая живность: птицы, крабы, насекомые, рыбёшка, лягушки. Живёт только вокруг камеры и ни на что в игре не влияет,
//! поэтому у каждого игрока своя и может быть случайной. Здесь только поведение: сетки и шейдеры в game/scripts/critters.gd.
mod birds;
mod bugs;
mod shoreline;

use crate::land::{self, WATER};
use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

/// Чисел на одну копию: 12 на место, 4 цвета и 4 своих. Что в них лежит, знают шейдеры.
pub const EACH: usize = 20;

/// Кто здесь ходит и кого стоит бояться.
#[derive(Clone, Copy, Debug)]
pub struct Beast {
    pub at: Vec3,
    pub high: f32,
    pub pace: f32,
}

/// Что вокруг в этот миг.
pub struct Scene<'a> {
    pub eye: Vec3,
    pub look: Vec3,
    pub beasts: &'a [Beast],
    /// Рык или удар: где и на сколько метров его боятся.
    pub noise: &'a [(Vec3, f32)],
    pub dark: f32,
    pub rain: f32,
    /// Какую долю живности показывать: на простой картинке меньше.
    pub share: f32,
}

impl Scene<'_> {
    /// Появляться и пропадать можно только там, где игрок не увидит.
    fn hidden(&self, p: Vec3, far: f32) -> bool {
        let to = p - self.eye;
        let d = to.length();
        d > far || to.dot(self.look) < 0.45 * d
    }

    fn off(&self, p: Vec3) -> f32 {
        flat(p).distance(flat(self.eye))
    }

    /// Ближайший зверь: метров до него и он сам.
    fn near(&self, p: Vec3) -> (f32, Option<&Beast>) {
        let mut best = (f32::MAX, None);
        for b in self.beasts {
            let d = b.at.distance(p);
            if d < best.0 {
                best = (d, Some(b));
            }
        }
        best
    }
}

/// Что стало слышно.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Say {
    /// Стая взлетела, птица помельче взлетела, крик чайки, писк мелкой, крик бродячей.
    Burst,
    Flutter,
    Gull,
    Chirp,
    Heron,
    /// Краб юркнул, лягушка плюхнулась, кузнечик прыснул, рыбёшка брызнула, птица клюнула в воду.
    Scuttle,
    Plop,
    Hop,
    Flick,
    Stab,
}

/// Кого рисовать. Порядок тот же, что в critters.gd.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Gull,
    Wader,
    Finch,
    Crab,
    Burrow,
    Frog,
    Fry,
    Butterfly,
    Dragonfly,
    Hopper,
    Firefly,
}
pub const KINDS: usize = 11;

pub(crate) struct Dice(u32);

impl Dice {
    fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }

    fn within(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.unit()
    }

    fn chance(&mut self, p: f32) -> bool {
        self.unit() < p
    }

    fn way(&mut self) -> Vec2 {
        Vec2::from_angle(self.unit() * TAU)
    }
}

/// Копии одного вида, готовые для MultiMesh.
#[derive(Default)]
pub struct Herd {
    pub look: Vec<f32>,
    pub count: usize,
}

impl Herd {
    fn put(&mut self, at: Vec3, x: Vec3, y: Vec3, z: Vec3, color: [f32; 4], own: [f32; 4]) {
        let i = self.count * EACH;
        if i + EACH > self.look.len() {
            return;
        }
        self.look[i..i + 12].copy_from_slice(&[x.x, y.x, z.x, at.x, x.y, y.y, z.y, at.y, x.z, y.z, z.z, at.z]);
        self.look[i + 12..i + 16].copy_from_slice(&color);
        self.look[i + 16..i + 20].copy_from_slice(&own);
        self.count += 1;
    }
}

/// Оси тела: нос вдоль z, вверх y. Крен вокруг носа.
fn axes(yaw: f32, pitch: f32, roll: f32, size: f32) -> (Vec3, Vec3, Vec3) {
    let z = Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos());
    let x = Vec3::new(yaw.cos(), 0.0, -yaw.sin());
    let y = z.cross(x);
    let (s, c) = roll.sin_cos();
    ((x * c + y * s) * size, (y * c - x * s) * size, z * size)
}

fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}

fn ground(p: Vec2) -> f32 {
    land::height(p)
}

/// Стоит на земле: сама земля и насколько она выше воды.
fn stand(p: Vec2) -> Vec3 {
    Vec3::new(p.x, ground(p), p.y)
}

/// Кратчайший поворот от `a` к `b`.
fn turn(a: f32, b: f32) -> f32 {
    (b - a + PI).rem_euclid(TAU) - PI
}

fn ease(rate: f32, dt: f32) -> f32 {
    1.0 - (-rate * dt).exp()
}

fn slope(p: Vec2) -> f32 {
    let e = 0.35;
    let f = |x: f32, y: f32| ground(p + Vec2::new(x, y));
    (f(e, 0.0) - f(-e, 0.0)).hypot(f(0.0, e) - f(0.0, -e)) / (2.0 * e)
}

/// Вопрос к твёрдому миру: можно ли здесь стоять. Отвечает Godot лучом сверху: он знает и камни, и стволы, и всё, что поставят потом.
#[derive(Clone, Copy, Debug)]
pub struct Ask {
    pub who: usize,
    pub at: Vec3,
}

pub struct Critters {
    dice: Dice,
    birds: birds::Birds,
    edge: shoreline::Shoreline,
    bugs: bugs::Bugs,
    pub herds: [Herd; KINDS],
    pub said: Vec<(Say, Vec3, f32)>,
    pub asks: Vec<Ask>,
    /// Большие камни: середина, радиус.
    stones: Vec<(Vec3, f32)>,
    seen: Vec3,
}

impl Critters {
    pub fn new(seed: u32) -> Self {
        let mut herds: [Herd; KINDS] = Default::default();
        for (h, n) in herds.iter_mut().zip([26, 3, 18, 26, 26, 3, 54, 14, 6, 12, 44]) {
            h.look = vec![0.0; n * EACH];
        }
        Self {
            dice: Dice(seed | 1),
            birds: birds::Birds::new(),
            edge: Default::default(),
            bugs: Default::default(),
            herds,
            said: vec![],
            asks: vec![],
            stones: land::stones().into_iter().filter(|s| s.1.max_element() > 0.5).map(|(at, size, _, seed)| (at, if size.x < 0.7 { size.z } else if (60..100).contains(&seed) { size.z * 1.3 } else { size.x.max(size.z) } * 0.55)).collect(),
            seen: Vec3::INFINITY,
        }
    }

    pub fn step(&mut self, dt: f32, s: &Scene) {
        let dt = dt.min(0.1);
        self.said.clear();
        self.asks.clear();
        // перенеслись разом: прежних бросаем, новые могут появиться и на виду
        if s.eye.distance(self.seen) > 45.0 {
            self.birds = birds::Birds::new();
            self.edge = Default::default();
            self.bugs = Default::default();
        }
        self.seen = s.eye;
        for h in &mut self.herds {
            h.look[..h.count * EACH].fill(0.0);
            h.count = 0;
        }
        let feet: Vec<Vec3> = self.birds.census().into_iter().filter(|c| c.2 && c.0 != Kind::Finch).map(|c| c.1).collect();
        let mut hand = Hand { feet: &feet, dice: &mut self.dice, said: &mut self.said, asks: &mut self.asks, stones: &self.stones, herds: &mut self.herds };
        self.birds.step(dt, s, &mut hand);
        self.edge.step(dt, s, &mut hand);
        self.bugs.step(dt, s, &mut hand);
    }

    /// Ответ на вопрос: на какой высоте там твёрдое и годится ли оно.
    pub fn answer(&mut self, who: usize, y: f32, good: bool) {
        self.birds.answer(who, y, good);
    }

    /// Для проверок и съёмки: где кто. Вид, место, на земле ли (у краба: снаружи ли).
    pub fn census(&self) -> Vec<(Kind, Vec3, bool)> {
        let mut out = self.birds.census();
        out.extend(self.edge.census());
        out.extend(self.bugs.census());
        out
    }
}

/// Всё, что нужно в руках каждому виду за один шаг.
struct Hand<'a> {
    /// Где стоят птицы покрупнее: крабы их сторонятся.
    feet: &'a [Vec3],
    dice: &'a mut Dice,
    said: &'a mut Vec<(Say, Vec3, f32)>,
    asks: &'a mut Vec<Ask>,
    stones: &'a [(Vec3, f32)],
    herds: &'a mut [Herd; KINDS],
}

impl Hand<'_> {
    fn say(&mut self, what: Say, at: Vec3, power: f32) {
        self.said.push((what, at, power));
    }

    fn clear_of_stones(&self, p: Vec2, room: f32) -> bool {
        self.stones.iter().all(|(at, r)| flat(*at).distance_squared(p) > (r + room) * (r + room))
    }

    fn herd(&mut self, k: Kind) -> &mut Herd {
        &mut self.herds[k as usize]
    }
}

/// Насколько земля выше воды.
fn above(p: Vec2) -> f32 {
    ground(p) - WATER
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Долгая жизнь в каждом месте долины: никто не под землёй, не потерял числа и все на месте.
    #[test]
    fn life_goes_on_everywhere() {
        for site in &crate::map::SITES {
            let mut c = Critters::new(7);
            let eye = stand(site.at) + Vec3::Y * 2.5;
            let mut most = [0; KINDS];
            for i in 0..5400 {
                let a = i as f32 * 0.004;
                // зверь ходит кругами и пугает
                let p = site.at + Vec2::from_angle(a) * 9.0;
                let beasts = [Beast { at: stand(p), high: 1.0, pace: 3.0 }];
                let s = Scene { eye, look: Vec3::new(a.cos(), -0.1, a.sin()).normalize(), beasts: &beasts, noise: &[], dark: if i > 4000 { 1.0 } else { 0.0 }, rain: 0.0, share: 1.0 };
                c.step(1.0 / 60.0, &s);
                for q in std::mem::take(&mut c.asks) {
                    c.answer(q.who, ground(flat(q.at)), true);
                }
                for (h, m) in c.herds.iter().zip(&mut most) {
                    assert!(h.look.iter().all(|v| v.is_finite()), "{}: кадр {i}", site.name);
                    *m = h.count.max(*m);
                }
                for (k, at, _) in c.census() {
                    if !matches!(k, Kind::Fry | Kind::Crab | Kind::Frog) {
                        assert!(at.y > ground(flat(at)) - 0.02, "{}: {k:?} под землёй на {}", site.name, ground(flat(at)) - at.y);
                    }
                }
            }
            println!("{:<12} {most:?}", site.name);
        }
    }

    #[test]
    fn a_flock_leaves_when_a_beast_comes() {
        let mut c = Critters::new(3);
        let eye = stand(Vec2::ZERO) + Vec3::Y * 2.0;
        let quiet = |c: &mut Critters, beasts: &[Beast], n: usize| {
            let mut burst = 0;
            for _ in 0..n {
                c.step(1.0 / 60.0, &Scene { eye, look: Vec3::X, beasts, noise: &[], dark: 0.0, rain: 0.0, share: 1.0 });
                for q in std::mem::take(&mut c.asks) {
                    c.answer(q.who, ground(flat(q.at)), true);
                }
                burst += c.said.iter().filter(|e| e.0 == Say::Burst).count();
            }
            burst
        };
        quiet(&mut c, &[], 240);
        let down: Vec<Vec3> = c.census().into_iter().filter(|e| e.0 == Kind::Gull && e.2).map(|e| e.1).collect();
        assert!(down.len() >= 5, "на песке только {}", down.len());
        let beast = [Beast { at: down[0], high: 1.0, pace: 3.0 }];
        assert!(quiet(&mut c, &beast, 60) >= 1);
        assert!(c.census().iter().filter(|e| e.0 == Kind::Gull && e.2).all(|e| e.1.distance(down[0]) > 5.0));
    }
}
