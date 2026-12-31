//! Кто живёт на берегу. Тела лежат в `creature::species` под теми же номерами.

/// Характер и сложение вида. Скорости не больше тех, что даёт походка этого тела.
#[derive(Clone, Copy, Debug)]
pub struct Kind {
    pub name: &'static str,
    pub kilos: f32,
    pub hp: f32,
    /// Шаг, бег и рывок, м/с.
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
}

pub const KINDS: [Kind; 8] = [
    Kind { name: "Лопух", kilos: 72.0, hp: 60.0, pace: [1.0, 3.4, 5.4], reach: 0.5, high: 0.85, grass: true, meat: false, brave: 0.25, curious: 0.7, herd: 0.9, night: false, many: 5, cubs: 2 },
    Kind { name: "Тонконог", kilos: 105.0, hp: 70.0, pace: [1.4, 4.4, 7.5], reach: 0.5, high: 1.83, grass: true, meat: false, brave: 0.35, curious: 0.5, herd: 0.5, night: false, many: 3, cubs: 0 },
    Kind { name: "Валун", kilos: 425.0, hp: 220.0, pace: [0.9, 3.0, 5.0], reach: 0.85, high: 1.15, grass: true, meat: false, brave: 0.85, curious: 0.2, herd: 0.4, night: false, many: 2, cubs: 1 },
    Kind { name: "Скок", kilos: 10.0, hp: 18.0, pace: [0.75, 2.35, 3.8], reach: 0.25, high: 0.45, grass: true, meat: false, brave: 0.05, curious: 0.9, herd: 0.7, night: false, many: 6, cubs: 0 },
    Kind { name: "Шнырь", kilos: 75.0, hp: 60.0, pace: [1.1, 3.8, 6.0], reach: 0.75, high: 0.87, grass: false, meat: true, brave: 0.6, curious: 0.5, herd: 0.8, night: false, many: 3, cubs: 1 },
    Kind { name: "Клыкач", kilos: 300.0, hp: 180.0, pace: [1.2, 4.0, 6.8], reach: 1.0, high: 1.3, grass: false, meat: true, brave: 0.95, curious: 0.3, herd: 0.0, night: true, many: 1, cubs: 0 },
    Kind { name: "Хохлач", kilos: 48.0, hp: 45.0, pace: [1.2, 3.9, 6.2], reach: 0.4, high: 1.14, grass: true, meat: false, brave: 0.5, curious: 0.8, herd: 0.6, night: false, many: 3, cubs: 1 },
    Kind { name: "Плескун", kilos: 114.0, hp: 90.0, pace: [0.6, 1.9, 3.1], reach: 0.7, high: 0.5, grass: false, meat: true, brave: 0.4, curious: 0.6, herd: 0.8, night: false, many: 4, cubs: 1 },
];

pub fn kind(i: u8) -> &'static Kind {
    &KINDS[(i as usize).min(KINDS.len() - 1)]
}
