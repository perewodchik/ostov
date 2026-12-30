//! Что кроме позвоночника: конечности, голова, покров. Всё это числа из описания,
//! те же, что потом получат ручки в редакторе.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum End {
    Paw,
    Hoof,
    Hand,
}

/// Пара конечностей. Зеркалится сама.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Limb {
    /// Место на позвоночнике, номер позвонка с дробью.
    pub at: f32,
    pub end: End,
    /// Колено вперёд (задняя нога) или локоть назад (передняя, рука).
    pub hind: bool,
    /// Толщина мышц у туловища, м.
    pub thick: f32,
    /// Толщина у запястья или щиколотки, м.
    pub thin: f32,
    /// Длина руки, м. Ноги сами достают до земли.
    pub len: f32,
    /// Доля верхнего отдела в паре «верхний + средний».
    pub upper: f32,
    /// Длина плюсны, доля высоты ноги.
    pub meta: f32,
    /// 0 = вся ступня на земле, 0,5 = на пальцах, 1 = на копыте.
    pub heel: f32,
    /// Насколько нога распрямлена.
    pub straight: f32,
    /// Постановка: 0 под телом, 1 вбок.
    pub sprawl: f32,
    pub toes: u8,
    /// Размер стопы или кисти, м.
    pub foot: f32,
    pub claw: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Pupil {
    Round,
    Slit,
    Bar,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Head {
    /// Длина черепа от затылка до носа, м.
    pub size: f32,
    /// Наклон к горизонту, рад.
    pub pitch: f32,
    pub wide: f32,
    /// Ширина и высота кончика морды, доли длины черепа.
    pub muzzle: f32,
    /// Доля длины, на которой сидит глаз: меньше = морда длиннее.
    pub eye_at: f32,
    pub eye: f32,
    /// 0 = глаза вперёд, 1 = по бокам.
    pub eye_side: f32,
    pub pupil: Pupil,
    pub iris: [u8; 3],
    pub brow: f32,
    pub jaw: f32,
    /// Раскрытие пасти, рад.
    pub gape: f32,
    pub teeth: f32,
    pub ear: f32,
    /// 0 = торчат вверх, 1 = в стороны и вниз.
    pub ear_low: f32,
    pub ear_wide: f32,
    pub horn: f32,
    pub horn_curl: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Cover {
    Skin,
    Scales,
    Fur,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Pattern {
    Plain,
    Stripes,
    Spots,
    Net,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hide {
    pub cover: Cover,
    pub back: [u8; 3],
    pub belly: [u8; 3],
    pub accent: [u8; 3],
    pub mark: [u8; 3],
    pub pattern: Pattern,
    /// Размер рисунка, м.
    pub scale: f32,
    pub contrast: f32,
    /// Длина шерсти или размер чешуи, м.
    pub grain: f32,
    pub gloss: f32,
    /// Гребень вдоль спины: высота, м. У меха это грива.
    pub crest: f32,
}

/// Поза: живое тело не стоит по линейке.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub head_turn: f32,
    pub tail_sway: f32,
    pub step: f32,
}

impl Pose {
    pub const STILL: Pose = Pose { head_turn: 0.0, tail_sway: 0.0, step: 0.0 };
}
