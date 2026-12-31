//! Кто живёт на берегу. Тела лежат в `creature::species` под теми же номерами.
use crate::Dish;

pub const LOPUH: u8 = 0;
pub const TONKONOG: u8 = 1;
pub const VALUN: u8 = 2;
pub const SKOK: u8 = 3;
pub const SHNYR: u8 = 4;
pub const KLYKACH: u8 = 5;
pub const HOHLACH: u8 = 6;
pub const PLESKUN: u8 = 7;

/// Характер и сложение вида. Скорости не больше тех, что даёт походка этого тела.
#[derive(Clone, Copy, Debug)]
pub struct Kind {
    pub name: &'static str,
    pub kilos: f32,
    pub hp: f32,
    /// Шаг, бег и рывок, м/с. Рывок Скока быстрее его бега: он уходит прыжками.
    pub pace: [f32; 3],
    /// Полудлина туловища и его высота, м: для столкновений.
    pub reach: f32,
    pub high: f32,
    /// Чем питается.
    pub grass: bool,
    pub meat: bool,
    /// Насколько смел 0..1, любопытен, привязан к стае.
    pub brave: f32,
    pub curious: f32,
    pub herd: f32,
    /// Ночной ли.
    pub night: bool,
    /// Сколько взрослых и детёнышей в стае.
    pub many: u8,
    pub cubs: u8,
    /// До какой глубины заходит в воду, м.
    pub wade: f32,
    /// Сила удара: столько здоровья из ста теряет равный по весу.
    pub harm: f32,
    /// Докуда от гнезда бродит стая, м.
    pub range: f32,
    /// Ближе этого к гнезду или к себе чужих не терпит, м. Ноль: терпит.
    pub guard: f32,
    pub eggs: u8,
}

pub const KINDS: [Kind; 8] = [
    Kind { name: "Лопух", kilos: 72.0, hp: 60.0, pace: [1.0, 3.4, 5.4], reach: 0.5, high: 0.85, grass: true, meat: false, brave: 0.25, curious: 0.7, herd: 0.9, night: false, many: 5, cubs: 2, wade: 0.35, harm: 7.0, range: 26.0, guard: 0.0, eggs: 0 },
    Kind { name: "Тонконог", kilos: 105.0, hp: 70.0, pace: [1.4, 4.4, 7.5], reach: 0.5, high: 1.83, grass: true, meat: false, brave: 0.35, curious: 0.5, herd: 0.5, night: false, many: 3, cubs: 0, wade: 0.75, harm: 9.0, range: 34.0, guard: 0.0, eggs: 2 },
    Kind { name: "Валун", kilos: 425.0, hp: 220.0, pace: [0.9, 3.0, 5.0], reach: 0.85, high: 1.15, grass: true, meat: false, brave: 0.85, curious: 0.2, herd: 0.4, night: false, many: 2, cubs: 1, wade: 0.5, harm: 24.0, range: 30.0, guard: 3.6, eggs: 0 },
    Kind { name: "Скок", kilos: 10.0, hp: 18.0, pace: [0.75, 2.35, 5.2], reach: 0.25, high: 0.45, grass: true, meat: false, brave: 0.05, curious: 0.9, herd: 0.7, night: false, many: 6, cubs: 0, wade: 0.1, harm: 2.0, range: 18.0, guard: 0.0, eggs: 4 },
    Kind { name: "Шнырь", kilos: 75.0, hp: 60.0, pace: [1.1, 3.8, 6.0], reach: 0.75, high: 0.87, grass: false, meat: true, brave: 0.6, curious: 0.5, herd: 0.8, night: false, many: 3, cubs: 1, wade: 0.35, harm: 11.0, range: 45.0, guard: 0.0, eggs: 0 },
    Kind { name: "Клыкач", kilos: 300.0, hp: 180.0, pace: [1.2, 4.0, 6.8], reach: 1.0, high: 1.3, grass: false, meat: true, brave: 0.95, curious: 0.3, herd: 0.0, night: true, many: 1, cubs: 0, wade: 0.55, harm: 26.0, range: 60.0, guard: 5.0, eggs: 0 },
    Kind { name: "Хохлач", kilos: 48.0, hp: 45.0, pace: [1.2, 3.9, 6.2], reach: 0.4, high: 1.14, grass: true, meat: false, brave: 0.5, curious: 0.8, herd: 0.6, night: false, many: 3, cubs: 1, wade: 0.3, harm: 6.0, range: 20.0, guard: 4.0, eggs: 3 },
    Kind { name: "Плескун", kilos: 114.0, hp: 90.0, pace: [0.6, 1.9, 3.1], reach: 0.7, high: 0.5, grass: false, meat: true, brave: 0.4, curious: 0.6, herd: 0.8, night: false, many: 4, cubs: 1, wade: 1.1, harm: 10.0, range: 16.0, guard: 0.0, eggs: 0 },
];

pub fn kind(i: u8) -> &'static Kind {
    &KINDS[(i as usize).min(KINDS.len() - 1)]
}

/// Охотится ли вид `a` на `b`.
pub fn hunts(a: u8, b: u8, cub: bool) -> bool {
    match a {
        SHNYR => b == SKOK || cub && matches!(b, LOPUH | HOHLACH | PLESKUN),
        KLYKACH => matches!(b, LOPUH | TONKONOG | HOHLACH) || b == PLESKUN || cub && b == VALUN,
        _ => false,
    }
}

/// Боится ли вид `a` хищника `b`. Взрослый Валун не боится никого.
pub fn fears(a: u8, cub: bool, b: u8) -> bool {
    match b {
        SHNYR => matches!(a, LOPUH | SKOK | HOHLACH | TONKONOG) || cub && a != SHNYR && a != KLYKACH,
        KLYKACH => a != KLYKACH && (a != VALUN || cub),
        _ => false,
    }
}

/// Любит ли вид такую еду: от этого зависит, примет ли угощение. 0 нет, 1 очень.
pub fn likes(a: u8, d: Dish) -> f32 {
    let k = kind(a);
    match d {
        Dish::Berry if k.grass => 0.8,
        Dish::Fruit if k.grass => 1.0,
        Dish::Meat if k.meat && a != PLESKUN => 1.0,
        Dish::Meat if a == PLESKUN => 0.7,
        Dish::Shell if a == PLESKUN || a == TONKONOG => 1.0,
        Dish::Shell if k.meat => 0.4,
        _ => 0.0,
    }
}
