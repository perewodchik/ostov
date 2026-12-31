//! Что кроме позвоночника: части, которые лепят на тело, и покров.
//! Часть помнит не точку в пространстве, а место на теле, поэтому переживает любую лепку под собой.
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

/// Чем кончается конечность.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum End {
    Paw,
    Hoof,
    /// Круглая подошва, как у слона.
    Pad,
    Bird,
    Hand,
    Claw,
    /// Остриё, как у насекомого.
    Point,
    /// Длинный палец, на котором натянута перепонка: рука становится крылом.
    Wing,
    /// То же, но вместо перепонки перья.
    Plume,
    /// Перепонка на нескольких пальцах с вырезанным краем, как у дракона.
    Dragon,
    /// Ласта: длинные пальцы веером, между ними перепонка.
    Web,
}

impl End {
    pub fn wing(self) -> bool {
        matches!(self, End::Wing | End::Plume | End::Dragon)
    }
}

/// Больше лишних суставов между коленом и щиколоткой не бывает: вместе с коленом их три.
/// Нога и с тремя читается как нога, дальше это уже щупальце, а костей на всех не хватит.
pub const EXTRA: usize = 2;

/// Лишний сустав между коленом и щиколоткой. Место считается от линии колено–щиколотка в долях её длины,
/// поэтому он едет вместе с ними.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mid {
    /// Доля пути вдоль линии, вынос в сторону сгиба колена, вынос вбок.
    pub at: Vec3,
    /// Во сколько раз сустав толще обычного.
    pub fat: f32,
}

impl Mid {
    /// Сустава нет.
    pub const NONE: Mid = Mid { at: Vec3::new(0.5, 0.0, 0.0), fat: 1.0 };
}

/// Сустав за суставом. Размеры в метрах, места от точки крепления.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Limb {
    /// Нога стоит на земле и достаёт до неё сама, рука висит, куда вытянули.
    pub stand: bool,
    pub end: End,
    /// Толщина мышц у тела и у запястья.
    pub thick: f32,
    pub thin: f32,
    /// Куда вынесена стопа или запястье: наружу, вверх, вперёд. У ноги высота не нужна.
    pub reach: Vec3,
    /// Доля верхнего отдела.
    pub upper: f32,
    /// Насколько вытянута: 1 = прямая.
    pub straight: f32,
    /// Куда смотрит колено: 0 вперёд, π/2 наружу, π назад.
    pub bend: f32,
    /// Длина плюсны, доля высоты ноги, и подъём пятки: 0 вся ступня, 1 на копыте.
    pub meta: f32,
    pub heel: f32,
    pub toes: u8,
    pub foot: f32,
    pub claw: f32,
    /// Сколько суставов добавлено к колену, от 0 до [`EXTRA`], и где они. Лишние записи равны [`Mid::NONE`].
    pub extra: u8,
    pub mids: [Mid; EXTRA],
}

impl Limb {
    /// Крыло: рука, на которой натянута перепонка.
    pub fn wing(&self) -> bool {
        !self.stand && self.end.wing()
    }

    /// Гнётся ли последний отдел отдельно: у ноги это пальцы, у крыла длинный палец. Кисть руки едет целиком.
    pub fn jointed(&self) -> bool {
        self.stand || self.wing()
    }
}

/// Бирка: по ней часть узнают, как бы её ни переставляли в списке. В описание зверя не входит:
/// два одинаковых зверя равны, какие бы бирки на них ни висели.
#[derive(Clone, Copy, Default)]
pub struct Tag(pub u16);

impl PartialEq for Tag {
    fn eq(&self, _: &Tag) -> bool {
        true
    }
}

impl std::fmt::Debug for Tag {
    fn fmt(&self, _: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Ok(())
    }
}

/// Одна прилепленная часть.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Piece {
    /// Номер в [`crate::design::DESIGNS`].
    pub look: u8,
    /// На чём сидит: 0 туловище, k + 1 часть номер k (рот или конечность, стоит раньше в списке).
    pub on: u8,
    /// Место вдоль основы и направление от её оси наружу: вбок, вверх, вперёд.
    pub u: f32,
    pub dir: Vec3,
    /// Расстояние от оси в толщинах основы. Ноль: первая кожа на этом пути; иначе место на пальцах или за складкой.
    pub out: f32,
    /// Есть ли зеркальная пара.
    pub twin: bool,
    pub size: f32,
    /// Поворот вокруг своей оси и наклон оси.
    pub spin: f32,
    pub lean: Vec2,
    /// До четырёх тонкостей, у каждого семейства свои, от 0 до 1.
    pub tune: [f32; 4],
    pub tint: [u8; 3],
    pub limb: Option<Limb>,
    #[serde(skip)]
    pub tag: Tag,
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
    /// Грива на загривке у мехового зверя, м.
    pub mane: f32,
}
