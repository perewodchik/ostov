//! Что лежит на лотке: готовые облики частей. Картинки к ним снимает робот, порядок здесь
//! и есть номер в описании зверя, поэтому новые дописываются только в конец.
use crate::plan::{EXTRA, End, Limb, Mid, Piece};
use glam::{Vec2, Vec3};
use std::f32::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pupil {
    Round,
    Slit,
    Bar,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Family {
    /// Веки сверху и снизу, посадка, стебель, надбровье.
    Eye { pupil: Pupil, top: f32, low: f32, out: f32, stalk: f32, brow: f32 },
    /// Череп с челюстью: ширина, кончик морды, где глаз кончал бы морду, челюсть, пасть, зубы.
    Jaws { wide: f32, muzzle: f32, snout: f32, jaw: f32, gape: f32, teeth: f32, sink: f32 },
    /// `spoon`: во сколько раз кончик шире корня, 0 острый.
    Beak { long: f32, hook: f32, deep: f32, spoon: f32 },
    /// Хобот или щупальце: изгиб и сужение.
    Trunk { curl: f32, taper: f32 },
    /// `tuft`: на кончике кисть из волос.
    Ear { wide: f32, tip: f32, bowl: f32, limp: f32, tuft: bool },
    Horn { curl: f32, thick: f32, flat: f32, prongs: u8 },
    /// Ряд вдоль тела: 0 шипы, 1 пластины, 2 бугры.
    /// 3 перья, 4 конская грива.
    Row { kind: u8 },
    /// Кольцо вокруг шеи: грива льва или воротник из перьев.
    Ruff { hair: bool },
    /// Панцирь из щитков или из поясов, гладкий или с шипами.
    Shell { bands: bool, spikes: bool },
    /// Пучок из одного места: 0 веер, 1 ленты, 2 кисточка, 3 хохолок, 4 корона.
    Fan { kind: u8 },
    Fluke,
    Fin { long: f32, rays: u8 },
    Club,
    Sting,
    Limb(Limb),
    /// Кладётся на конец готовой конечности.
    End(End),
}

#[derive(Clone, Copy, Debug)]
pub struct Design {
    pub group: Group,
    pub family: Family,
    /// Размер по умолчанию, доли толщины тела под частью, с пределами в метрах.
    pub size: f32,
    pub min: f32,
    pub max: f32,
    /// Куда смотрит сама: доли нормали, верха и переда.
    pub axis: Vec3,
    pub tint: [u8; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Eyes,
    Mouths,
    Ears,
    Horns,
    Legs,
    Arms,
    Ends,
    Spikes,
    Fins,
    Plumes,
}

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

const LEG: Limb = Limb {
    stand: true, end: End::Paw, thick: 0.10, thin: 0.034, reach: v(0.0, 0.0, 0.0), upper: 0.48, straight: 0.88, bend: 0.0, meta: 0.27, heel: 0.48,
    toes: 4, foot: 0.17, claw: 0.25, extra: 0, mids: [Mid::NONE; EXTRA],
};
const ARM: Limb = Limb {
    stand: false, end: End::Hand, thick: 0.062, thin: 0.0235, reach: v(0.05, -0.30, 0.30), upper: 0.50, straight: 0.86, bend: PI, meta: 0.2, heel: 0.5,
    toes: 4, foot: 0.112, claw: 0.16, extra: 0, mids: [Mid::NONE; EXTRA],
};

const fn eye(pupil: Pupil, top: f32, low: f32, out: f32, stalk: f32, brow: f32, tint: [u8; 3]) -> Design {
    Design { group: Group::Eyes, family: Family::Eye { pupil, top, low, out, stalk, brow }, size: 0.34, min: 0.012, max: 0.16, axis: v(1.0, 0.06, 0.28), tint }
}
#[allow(clippy::too_many_arguments)]
const fn jaws(wide: f32, muzzle: f32, snout: f32, jaw: f32, gape: f32, teeth: f32, sink: f32, size: f32) -> Design {
    Design { group: Group::Mouths, family: Family::Jaws { wide, muzzle, snout, jaw, gape, teeth, sink }, size, min: 0.12, max: 1.1, axis: v(1.0, 0.0, 0.0), tint: [0; 3] }
}
const fn ear(wide: f32, tip: f32, bowl: f32, limp: f32, size: f32) -> Design {
    Design { group: Group::Ears, family: Family::Ear { wide, tip, bowl, limp, tuft: false }, size, min: 0.04, max: 0.7, axis: v(0.55, 0.95 - limp, -0.22), tint: [0; 3] }
}
const fn horn(curl: f32, thick: f32, flat: f32, prongs: u8, size: f32) -> Design {
    Design { group: Group::Horns, family: Family::Horn { curl, thick, flat, prongs }, size, min: 0.03, max: 0.9, axis: v(0.55, 0.85, -0.30), tint: [0; 3] }
}
const fn row(kind: u8, size: f32) -> Design {
    Design { group: Group::Spikes, family: Family::Row { kind }, size, min: 0.02, max: 0.45, axis: v(1.0, 0.0, -0.35), tint: [0; 3] }
}
const fn limb(l: Limb) -> Design {
    Design { group: if l.stand { Group::Legs } else { Group::Arms }, family: Family::Limb(l), size: 1.0, min: 0.4, max: 2.5, axis: v(1.0, 0.0, 0.0), tint: [0; 3] }
}
const fn end(e: End) -> Design {
    Design { group: Group::Ends, family: Family::End(e), size: 1.0, min: 0.4, max: 2.5, axis: v(1.0, 0.0, 0.0), tint: [0; 3] }
}

pub const DESIGNS: [Design; 44] = [
    // глаза
    eye(Pupil::Round, 0.60, 0.40, 0.48, 0.0, 0.15, [240, 150, 30]),
    eye(Pupil::Slit, 0.46, 0.38, 0.46, 0.0, 1.00, [214, 232, 40]),
    eye(Pupil::Bar, 0.55, 0.38, 0.48, 0.0, 0.55, [236, 178, 60]),
    eye(Pupil::Bar, 0.86, 0.70, 0.95, 0.0, 0.0, [250, 206, 40]),
    eye(Pupil::Round, 0.90, 0.80, 1.0, 3.2, 0.0, [70, 200, 200]),
    eye(Pupil::Round, 0.12, 0.46, 0.52, 0.0, 0.45, [120, 190, 240]),
    eye(Pupil::Round, 2.0, 2.0, 0.62, 0.0, 0.0, [16, 14, 20]),
    // рты
    jaws(1.42, 0.150, 0.50, 0.30, 0.0, 0.0, 0.20, 2.2),
    jaws(0.92, 0.112, 0.40, 0.75, 0.33, 1.0, 0.22, 2.4),
    jaws(0.82, 0.148, 0.36, 0.20, 0.0, 0.0, 0.20, 3.2),
    jaws(1.60, 0.235, 0.54, 0.10, 0.16, 0.25, 0.42, 2.0),
    jaws(1.10, 0.170, 0.46, 0.95, 0.26, 1.9, 0.26, 2.3),
    Design { group: Group::Mouths, family: Family::Beak { long: 1.0, hook: 0.8, deep: 0.62, spoon: 0.0 }, size: 1.5, min: 0.06, max: 0.7, axis: v(1.0, 0.0, 0.0), tint: [0; 3] },
    Design { group: Group::Mouths, family: Family::Beak { long: 1.7, hook: 0.15, deep: 0.36, spoon: 0.0 }, size: 1.7, min: 0.06, max: 0.9, axis: v(1.0, 0.0, 0.0), tint: [0; 3] },
    Design { group: Group::Mouths, family: Family::Trunk { curl: 1.0, taper: 0.55 }, size: 3.6, min: 0.12, max: 1.4, axis: v(1.0, -0.15, 0.1), tint: [0; 3] },
    // уши
    ear(0.50, 0.09, 1.0, 0.0, 1.5),
    ear(0.92, 0.72, 1.0, 0.1, 0.9),
    ear(0.34, 0.20, 1.0, -0.2, 2.4),
    ear(0.60, 0.45, 0.8, 1.55, 1.7),
    ear(1.15, 0.30, 0.5, 0.45, 1.5),
    // рога
    horn(0.35, 1.0, 0.9, 0, 1.3),
    horn(-1.25, 0.9, 0.86, 0, 1.8),
    horn(-3.9, 1.35, 0.8, 0, 2.2),
    horn(-0.7, 0.55, 0.9, 3, 2.4),
    horn(-0.5, 1.7, 0.8, 0, 1.0),
    // ноги
    limb(LEG),
    limb(Limb { bend: PI, meta: 0.15, thick: 0.095, reach: v(0.03, 0.0, 0.03), ..LEG }),
    limb(Limb { end: End::Hoof, thick: 0.11, thin: 0.036, straight: 0.93, bend: PI, meta: 0.28, heel: 0.95, foot: 0.095, claw: 0.0, ..LEG }),
    limb(Limb { end: End::Pad, thick: 0.15, thin: 0.085, straight: 0.97, bend: PI, meta: 0.10, heel: 0.75, foot: 0.17, claw: 0.10, ..LEG }),
    limb(Limb { end: End::Bird, thick: 0.10, thin: 0.020, straight: 0.80, meta: 0.42, heel: 0.55, toes: 3, foot: 0.20, claw: 0.35, ..LEG }),
    limb(Limb { end: End::Point, thick: 0.055, thin: 0.022, reach: v(0.55, 0.0, 0.05), straight: 0.62, bend: PI * 0.5, meta: 0.20, heel: 1.0, foot: 0.06, claw: 0.0, ..LEG }),
    // руки
    limb(ARM),
    limb(Limb { end: End::Claw, thick: 0.060, thin: 0.030, reach: v(0.16, -0.18, 0.36), foot: 0.17, ..ARM }),
    limb(Limb { thick: 0.045, thin: 0.017, reach: v(0.02, -0.12, 0.17), straight: 0.78, toes: 3, foot: 0.075, claw: 0.55, ..ARM }),
    // стопы и кисти
    end(End::Paw),
    end(End::Hoof),
    end(End::Pad),
    end(End::Bird),
    end(End::Hand),
    end(End::Claw),
    // шипы и гребни
    row(0, 0.85),
    row(1, 1.1),
    row(2, 0.8),
    // плавники и хвосты
    Design { group: Group::Fins, family: Family::Fin { long: 1.0, rays: 6 }, size: 2.4, min: 0.06, max: 0.9, axis: v(0.70, 0.75, -0.45), tint: [0; 3] },
];

/// Тех, кого нет в сплошном списке выше, проще дописать здесь.
pub const MORE: [Design; 25] = [
    Design { group: Group::Fins, family: Family::Club, size: 1.5, min: 0.04, max: 0.5, axis: v(1.0, 0.0, 0.0), tint: [0; 3] },
    Design { group: Group::Fins, family: Family::Sting, size: 1.7, min: 0.04, max: 0.5, axis: v(1.0, 0.2, 0.0), tint: [0; 3] },
    Design { group: Group::Horns, family: Family::Horn { curl: 0.0, thick: 1.5, flat: 0.95, prongs: 0 }, size: 0.7, min: 0.02, max: 0.5, axis: v(1.0, 0.0, 0.0), tint: [0; 3] },
    // крыло из руки, как у птеродактиля
    limb(Limb { end: End::Wing, thick: 0.074, thin: 0.021, reach: v(1.15, 0.30, 0.16), upper: 0.44, straight: 0.90, toes: 3, foot: 0.62, claw: 0.10, ..ARM }),
    // перья и гривы
    Design { group: Group::Plumes, max: 0.6, ..row(3, 1.5) },
    Design { group: Group::Plumes, max: 0.7, ..row(4, 2.0) },
    Design { group: Group::Plumes, family: Family::Ruff { hair: true }, size: 2.6, min: 0.05, max: 0.7, axis: v(1.0, 0.0, 0.0), tint: [0; 3] },
    Design { group: Group::Plumes, family: Family::Ruff { hair: false }, size: 1.9, min: 0.05, max: 0.6, axis: v(1.0, 0.0, 0.0), tint: [0; 3] },
    Design { group: Group::Plumes, family: Family::Fan { kind: 3 }, size: 2.2, min: 0.05, max: 0.7, axis: v(1.0, 0.35, -0.25), tint: [0; 3] },
    // панцири
    Design { group: Group::Spikes, family: Family::Shell { bands: false, spikes: false }, size: 0.62, min: 0.02, max: 0.35, axis: v(1.0, 0.0, 0.0), tint: [0; 3] },
    Design { group: Group::Spikes, family: Family::Shell { bands: true, spikes: false }, size: 0.42, min: 0.02, max: 0.25, axis: v(1.0, 0.0, 0.0), tint: [0; 3] },
    // хвосты
    Design { group: Group::Fins, family: Family::Fan { kind: 0 }, size: 7.0, min: 0.10, max: 1.5, axis: v(1.0, 0.15, 0.0), tint: [0; 3] },
    Design { group: Group::Fins, family: Family::Fan { kind: 1 }, size: 6.5, min: 0.12, max: 1.8, axis: v(1.0, 0.10, 0.0), tint: [0; 3] },
    Design { group: Group::Fins, family: Family::Fan { kind: 2 }, size: 2.8, min: 0.06, max: 0.7, axis: v(1.0, 0.0, 0.0), tint: [0; 3] },
    Design { group: Group::Fins, family: Family::Fluke, size: 3.2, min: 0.10, max: 1.0, axis: v(1.0, 0.0, 0.0), tint: [0; 3] },
    // крыло из перьев и крыло дракона
    limb(Limb { end: End::Plume, thick: 0.080, thin: 0.024, reach: v(1.05, 0.30, 0.10), upper: 0.42, straight: 0.88, toes: 1, foot: 0.40, claw: 0.0, ..ARM }),
    limb(Limb { end: End::Dragon, thick: 0.090, thin: 0.027, reach: v(1.00, 0.42, 0.22), upper: 0.46, straight: 0.84, toes: 2, foot: 0.70, claw: 0.22, ..ARM }),
    // подарки диких видов, по порядку `species`: пока вид не покорён, на полке стоит тень
    Design { family: Family::Ear { wide: 0.78, tip: 0.14, bowl: 0.70, limp: 1.45, tuft: true }, max: 0.8, ..ear(0.78, 0.14, 0.70, 1.45, 2.3) },
    Design { group: Group::Mouths, family: Family::Beak { long: 1.9, hook: 0.10, deep: 0.36, spoon: 1.7 }, size: 1.7, min: 0.06, max: 0.9, axis: v(1.0, 0.0, 0.0), tint: [0; 3] },
    Design { group: Group::Spikes, family: Family::Shell { bands: false, spikes: true }, size: 0.62, min: 0.02, max: 0.35, axis: v(1.0, 0.0, 0.0), tint: [0; 3] },
    limb(Limb { thick: 0.135, thin: 0.028, upper: 0.46, straight: 0.76, meta: 0.42, heel: 0.62, toes: 4, foot: 0.24, claw: 0.12, ..LEG }),
    jaws(0.60, 0.078, 0.28, 0.42, 0.26, 1.15, 0.20, 3.3),
    Design { axis: v(1.0, -0.90, 0.30), ..horn(-1.10, 1.25, 0.42, 0, 1.6) },
    Design { group: Group::Plumes, family: Family::Fan { kind: 4 }, size: 2.6, min: 0.05, max: 0.7, axis: v(1.0, 0.35, -0.25), tint: [0; 3] },
    end(End::Web),
];

/// Первая деталь, которую дарят дикие виды: дальше они идут по порядку видов.
pub const GIFTS: usize = 61;

pub fn design(i: u8) -> Option<&'static Design> {
    let i = i as usize;
    DESIGNS.get(i).or_else(|| MORE.get(i.checked_sub(DESIGNS.len())?))
}

pub fn count() -> usize {
    DESIGNS.len() + MORE.len()
}

impl Piece {
    pub fn design(&self) -> &'static Design {
        design(self.look).unwrap_or(&DESIGNS[0])
    }

    /// Новая часть с лотка: место ей назначат, когда донесут до тела.
    pub fn new(look: u8) -> Piece {
        let d = design(look).unwrap_or(&DESIGNS[0]);
        let limb = if let Family::Limb(l) = d.family { Some(l) } else { None };
        Piece {
            look, on: 0, u: 0.0, dir: Vec3::X, out: 0.0, twin: true, size: d.min, spin: 0.0, lean: Vec2::ZERO, tune: [0.5; 4], tint: d.tint, limb, tag: Default::default(),
        }
    }

    /// Можно ли лепить на неё другие части.
    pub fn hosts(&self) -> bool {
        matches!(self.design().family, Family::Jaws { .. } | Family::Limb(_) | Family::Ear { .. } | Family::Trunk { .. } | Family::Fin { .. } | Family::Club)
    }

    pub fn is_leg(&self) -> bool {
        self.limb.is_some_and(|l| l.stand)
    }
}
