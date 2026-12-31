//! Что звери знают о земле: где твёрдо, где глубоко, где гнёзда, водопои и еда.
//! Всё выводится из `world`, поэтому, когда меняется берег, звери сами находят себе места.
use crate::kinds::*;
use crate::{Nest, NOBODY};
use glam::{Vec2, Vec3};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};
use world::land::{self, PLACES, WATER};
use world::map;

/// Квадрат, который покрывают сетки, м.
const SPAN: i32 = 440;
const CELL: f32 = 4.0;
const CELLS: i32 = SPAN / 4;
/// Насколько далеко от предмета о нём знает клетка.
const AWARE: f32 = 3.2;
/// Не ближе этого к столам игроков, м.
pub const DESK: f32 = 3.0;

/// Дом одной стаи.
#[derive(Clone, Copy, Debug)]
pub struct Lair {
    pub nest: Nest,
}

pub struct Ground {
    heights: Vec<AtomicU32>,
    pub solids: Vec<(Vec2, f32)>,
    cells: Vec<Vec<u16>>,
    pub trees: Vec<Vec2>,
    /// Мелкие места у самой кромки воды.
    pub shore: Vec<Vec2>,
    pub lairs: Vec<Lair>,
    pub bushes: Vec<Vec2>,
    /// Где лежат старые кости.
    pub relics: Vec<Vec2>,
    pub trail: Vec<Vec2>,
}

pub fn ground() -> &'static Ground {
    static G: OnceLock<Ground> = OnceLock::new();
    G.get_or_init(Ground::new)
}

/// Гнёзда видов: у всех игроков одни и те же.
pub fn nests() -> Vec<Nest> {
    ground().lairs.iter().map(|l| l.nest).collect()
}

fn corner() -> Vec2 {
    map::MIDDLE - Vec2::splat(SPAN as f32 * 0.5)
}

/// Ровная россыпь точек вокруг места, от ближних к дальним.
pub fn spiral(from: Vec2, step: f32, n: usize) -> impl Iterator<Item = Vec2> {
    (0..n).map(move |k| from + Vec2::from_angle(k as f32 * 2.399_963) * step * (k as f32).sqrt())
}

/// Кто где хочет жить: вид, место на карте, сколько метров от его середины и в какую сторону (доли круга от востока к северу).
/// Первые живут у лагуны, где начинается игра.
const WISHES: &[(u8, &str, f32, f32)] = &[
    (LOPUH, "лагуна", 20.0, 0.95),
    (SKOK, "лагуна", 14.0, 0.12),
    (HOHLACH, "лагуна", 17.0, 0.27),
    (PLESKUN, "лагуна", 17.0, 0.64),
    (TONKONOG, "лагуна", 22.0, 0.40),
    (KLYKACH, "луг", 34.0, 0.62),
    (SHNYR, "кости", 6.0, 0.0),
    (VALUN, "луг", 24.0, 0.30),
    (LOPUH, "луг", 16.0, 0.90),
    (LOPUH, "луг", 26.0, 0.10),
    (HOHLACH, "луг", 34.0, 0.45),
    (SKOK, "луг", 12.0, 0.75),
    (TONKONOG, "мангры", 20.0, 0.30),
    (PLESKUN, "мангры", 26.0, 0.60),
    (SHNYR, "лес", 16.0, 0.20),
    (KLYKACH, "лес", 26.0, 0.80),
    (SKOK, "лес", 14.0, 0.50),
    (VALUN, "лес", 34.0, 0.05),
    (PLESKUN, "мыс", 12.0, 0.45),
    (HOHLACH, "иглы", 14.0, 0.40),
    (TONKONOG, "водопад", 12.0, 0.55),
    (LOPUH, "водопад", 24.0, 0.80),
    (VALUN, "источники", 14.0, 0.50),
];

impl Ground {
    fn new() -> Ground {
        let n = (SPAN + 1) as usize;
        let mut g = Ground {
            heights: (0..n * n).map(|_| AtomicU32::new(f32::NAN.to_bits())).collect(),
            solids: vec![],
            cells: vec![vec![]; (CELLS * CELLS) as usize],
            trees: vec![],
            shore: vec![],
            lairs: vec![],
            bushes: vec![],
            relics: vec![],
            trail: vec![],
        };
        for (at, size, ..) in land::stones() {
            if size.x >= 0.7 {
                g.solid(Vec2::new(at.x, at.z), size.x.max(size.z) * 0.5);
            }
        }
        for (a, b, r) in land::KINDS.into_iter().filter(|k| matches!(k, land::Kind::Tree | land::Kind::TreeFern)).flat_map(|k| land::trunks(k, &land::plant(k))) {
            let foot = Vec2::new(a.x, a.z);
            let low = land::height(foot);
            // к стволу зверь подходит боком, а изгиб выше головы ему не мешает
            if a.y > low + 1.6 {
                continue;
            }
            g.solid(foot, r);
            if b.y < low + 2.2 {
                g.solid(Vec2::new(b.x, b.z), r);
            }
            if a.y < low - 0.1 {
                g.trees.push(foot);
            }
        }
        let mid = map::MIDDLE;
        let far = (map::REACH / 3.0) as i32 + 1;
        for j in -far..=far {
            for i in -far..=far {
                let p = mid + Vec2::new(i as f32, j as f32) * 3.0;
                if land::edge(p) > 4.0 {
                    let h = land::height(p);
                    if h < WATER - 0.02 && h > WATER - 0.30 && g.free(p, 0.7) && PLACES.iter().all(|c| c.distance(p) > 6.0) {
                        g.shore.push(p);
                    }
                }
            }
        }
        for line in map::TRAILS {
            for w in line.windows(2) {
                let n = (w[0].distance(w[1]) / 8.0).ceil().max(1.0) as i32;
                g.trail.extend((0..n).map(|k| w[0].lerp(w[1], k as f32 / n as f32)).filter(|p| land::edge(*p) > 6.0 && land::height(*p) > WATER - 0.2));
            }
        }
        g.settle();
        g.plant();
        g
    }

    fn solid(&mut self, at: Vec2, r: f32) {
        let i = self.solids.len() as u16;
        self.solids.push((at, r));
        let (lo, hi) = ((at - corner() - r - AWARE) / CELL, (at - corner() + r + AWARE) / CELL);
        for y in (lo.y as i32).max(0)..=(hi.y as i32).min(CELLS - 1) {
            for x in (lo.x as i32).max(0)..=(hi.x as i32).min(CELLS - 1) {
                self.cells[(y * CELLS + x) as usize].push(i);
            }
        }
    }

    /// Всё твёрдое рядом с точкой.
    pub fn near(&self, p: Vec2) -> impl Iterator<Item = (Vec2, f32)> + '_ {
        let c = ((p - corner()) / CELL).clamp(Vec2::ZERO, Vec2::splat(CELLS as f32 - 1.0));
        self.cells[(c.y as i32 * CELLS + c.x as i32) as usize].iter().map(|i| self.solids[*i as usize])
    }

    /// Пусто ли вокруг точки на `r` метров (не больше трёх).
    pub fn free(&self, p: Vec2, r: f32) -> bool {
        self.near(p).all(|(c, q)| c.distance(p) > q + r)
    }

    fn knot(&self, x: i32, y: i32) -> f32 {
        let i = (y * (SPAN + 1) + x) as usize;
        let h = f32::from_bits(self.heights[i].load(Ordering::Relaxed));
        if h.is_nan() {
            let h = land::height(corner() + Vec2::new(x as f32, y as f32));
            self.heights[i].store(h.to_bits(), Ordering::Relaxed);
            return h;
        }
        h
    }

    /// Высота земли по метровой сетке: быстро и с точностью до пары сантиметров.
    pub fn height(&self, p: Vec2) -> f32 {
        let q = (p - corner()).clamp(Vec2::ZERO, Vec2::splat(SPAN as f32 - 0.001));
        let (x, y, f) = (q.x as i32, q.y as i32, q.fract());
        let top = self.knot(x, y) * (1.0 - f.x) + self.knot(x + 1, y) * f.x;
        let low = self.knot(x, y + 1) * (1.0 - f.x) + self.knot(x + 1, y + 1) * f.x;
        top * (1.0 - f.y) + low * f.y
    }

    pub fn deep(&self, p: Vec2) -> f32 {
        WATER - self.height(p)
    }

    /// Можно ли тут стоять тому, кто заходит в воду не глубже `wade`.
    pub fn firm(&self, p: Vec2, wade: f32) -> bool {
        land::edge(p) > 1.5 && self.deep(p) <= wade
    }

    /// Насколько неровно вокруг, м на метр.
    pub fn steep(&self, p: Vec2, r: f32) -> f32 {
        let h = self.height(p);
        (0..8).map(|k| (self.height(p + Vec2::from_angle(k as f32 * 0.785) * r) - h).abs() / r).fold(0.0, f32::max)
    }

    fn waterside(&self, p: Vec2, r: f32) -> bool {
        (0..10).any(|k| self.deep(p + Vec2::from_angle(k as f32 * 0.628) * r) > 0.0)
    }

    /// Куда вниз по склону: у воды это к воде.
    pub fn down(&self, p: Vec2) -> Vec2 {
        let e = 1.2;
        Vec2::new(self.height(p - Vec2::X * e) - self.height(p + Vec2::X * e), self.height(p - Vec2::Y * e) - self.height(p + Vec2::Y * e)).normalize_or(Vec2::X)
    }

    /// Годится ли место под гнездо вида.
    fn suits(&self, k: u8, p: Vec2) -> bool {
        let r = kind(k).reach * 1.5;
        let dry = -self.deep(p);
        if land::edge(p) < 6.0 || dry < 0.05 || PLACES.iter().any(|c| c.distance(p) < 7.5) {
            return false;
        }
        if !self.free(p, (r + 0.8).min(3.0)) || self.steep(p, r.max(1.0)) > 0.35 || self.lairs.iter().any(|l| Vec2::new(l.nest.at.x, l.nest.at.z).distance(p) < 9.0) {
            return false;
        }
        let far = PLACES.iter().map(|c| c.distance(p)).fold(f32::MAX, f32::min);
        match k {
            LOPUH => dry > 0.2 && land::grass(p) > 0.35,
            TONKONOG => dry > 0.08 && self.waterside(p, 5.0),
            VALUN => dry > 0.3 && land::grass(p) > 0.2 && far > 22.0,
            SKOK => dry > 0.2 && self.trees.iter().any(|t| (0.9..5.0).contains(&t.distance(p))),
            SHNYR | KLYKACH => dry > 0.3 && far > 32.0,
            HOHLACH => dry > 0.2 && !self.waterside(p, 3.0),
            _ => dry < 0.45 && self.waterside(p, 3.0),
        }
    }

    fn settle(&mut self) {
        for (i, (k, name, off, turn)) in WISHES.iter().enumerate() {
            let site = map::SITES.iter().find(|s| s.name == *name).map_or(Vec2::ZERO, |s| s.at);
            let mut p = site + Vec2::from_angle(-turn * std::f32::consts::TAU) * *off;
            let wish = p;
            let start = *name == "лагуна";
            // места ещё может не быть: берег растёт. Тогда ищем ближе к началу
            for _ in 0..200 {
                if land::edge(p) > 8.0 {
                    break;
                }
                p += (PLACES[0] - p).normalize_or(Vec2::X) * 2.0;
            }
            if p.distance(wish) > 25.0 && self.lairs.iter().any(|l| l.nest.kind == *k) {
                continue;
            }
            let limit = if start { 45.0 } else { f32::MAX };
            let Some(at) = spiral(p, 0.9, 6000).find(|q| q.distance(PLACES[0]) < limit && self.suits(*k, *q)) else { continue };
            let turn = i as f32 * 1.7;
            self.lairs.push(Lair { nest: Nest { kind: *k, at: self.lift(at), turn, r: kind(*k).reach * 1.35 + 0.12, eggs: kind(*k).eggs } });
        }
    }

    pub fn lift(&self, p: Vec2) -> Vec3 {
        Vec3::new(p.x, land::height(p), p.y)
    }

    fn plant(&mut self) {
        // кусты гуще у начала игры, дальше по нескольку на место
        for s in &map::SITES {
            let (many, round) = if s.name == "лагуна" { (9, 40.0) } else { (4, s.round) };
            let mut put = 0;
            for (n, p) in spiral(s.at, round / 400f32.sqrt(), 400).enumerate() {
                if put >= many || (n * 7 + 3) % 5 != 0 {
                    continue;
                }
                let ok = land::edge(p) > 5.0 && self.deep(p) < -0.22 && land::grass(p) > 0.25 && self.steep(p, 1.0) < 0.5 && self.free(p, 0.9)
                    && PLACES.iter().all(|c| c.distance(p) > 5.0) && self.bushes.iter().all(|b| b.distance(p) > 6.5)
                    && self.lairs.iter().all(|l| Vec2::new(l.nest.at.x, l.nest.at.z).distance(p) > l.nest.r + 1.5);
                if ok {
                    self.bushes.push(p);
                    put += 1;
                }
            }
        }
        for s in &map::SITES {
            let from = if land::edge(s.at) > 4.0 { s.at } else { continue };
            if let Some(p) = spiral(from + Vec2::new(9.0, 7.0), 1.1, 900).find(|p| land::edge(*p) > 4.0 && self.deep(*p) < -0.1 && self.free(*p, 0.5) && self.relics.iter().all(|r| r.distance(*p) > 14.0) && PLACES.iter().all(|c| c.distance(*p) > 11.0)) {
                self.relics.push(p);
            }
        }
        // на старом маленьком берегу мест почти нет, а кости искать хочется
        for p in spiral(PLACES[0], 1.3, 1500) {
            if self.relics.len() >= 5 {
                break;
            }
            if land::edge(p) > 4.0 && self.deep(p) < -0.1 && self.free(p, 0.5) && self.relics.iter().all(|r| r.distance(p) > 18.0) && PLACES.iter().all(|c| c.distance(p) > 14.0) {
                self.relics.push(p);
            }
        }
    }
}

/// Чья это кость: у каждой своя, но всегда одна и та же.
pub fn relic_kind(i: usize) -> u8 {
    [KLYKACH, VALUN, HOHLACH, SHNYR, TONKONOG, PLESKUN, LOPUH, SKOK].get(i % 8).copied().unwrap_or(NOBODY)
}
