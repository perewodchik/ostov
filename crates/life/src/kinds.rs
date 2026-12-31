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
    Kind { name: "Лопух", kilos: 60.0, hp: 60.0, pace: [0.9, 3.4, 6.2], reach: 0.65, high: 0.95, grass: true, meat: false, brave: 0.25, curious: 0.7, herd: 0.9, night: false, many: 5, cubs: 2 },
    Kind { name: "Тонконог", kilos: 90.0, hp: 70.0, pace: [1.1, 3.6, 6.5], reach: 0.6, high: 1.8, grass: true, meat: false, brave: 0.35, curious: 0.5, herd: 0.5, night: false, many: 3, cubs: 0 },
    Kind { name: "Валун", kilos: 420.0, hp: 220.0, pace: [0.7, 2.2, 4.2], reach: 1.1, high: 1.4, grass: true, meat: false, brave: 0.85, curious: 0.2, herd: 0.4, night: false, many: 2, cubs: 1 },
    Kind { name: "Скок", kilos: 9.0, hp: 18.0, pace: [0.9, 3.6, 6.8], reach: 0.25, high: 0.45, grass: true, meat: false, brave: 0.05, curious: 0.9, herd: 0.7, night: false, many: 6, cubs: 0 },
    Kind { name: "Шнырь", kilos: 65.0, hp: 60.0, pace: [1.0, 3.8, 7.0], reach: 0.75, high: 0.85, grass: false, meat: true, brave: 0.6, curious: 0.5, herd: 0.8, night: false, many: 3, cubs: 1 },
    Kind { name: "Клыкач", kilos: 280.0, hp: 180.0, pace: [1.0, 3.6, 7.0], reach: 1.2, high: 1.4, grass: false, meat: true, brave: 0.95, curious: 0.3, herd: 0.0, night: true, many: 1, cubs: 0 },
    Kind { name: "Хохлач", kilos: 40.0, hp: 45.0, pace: [1.0, 3.6, 6.5], reach: 0.45, high: 1.2, grass: true, meat: false, brave: 0.5, curious: 0.8, herd: 0.6, night: false, many: 3, cubs: 1 },
    Kind { name: "Плескун", kilos: 110.0, hp: 90.0, pace: [0.6, 1.6, 2.8], reach: 0.85, high: 0.6, grass: false, meat: true, brave: 0.4, curious: 0.6, herd: 0.8, night: false, many: 4, cubs: 1 },
];

pub fn kind(i: u8) -> &'static Kind {
    &KINDS[(i as usize).min(KINDS.len() - 1)]
}
