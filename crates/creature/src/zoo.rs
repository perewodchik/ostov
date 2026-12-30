//! Готовые звери. От них же отталкивается «Удиви меня»: пропорции и окрас шевелятся
//! вокруг удачных, поэтому случайный зверь тоже похож на зверя.
use crate::genome::{Genome, Node};
use crate::plan::*;
use crate::surprise::Dice;
use glam::Vec2;

fn n(z: f32, y: f32, w: f32, h: f32) -> Node {
    Node { at: Vec2::new(z, y), half_w: w, half_h: h, sag: 0.0 }
}

const LEG: Limb = Limb {
    at: 0.0, end: End::Paw, hind: false, thick: 0.1, thin: 0.03, len: 0.5, upper: 0.48, meta: 0.2, heel: 0.5,
    straight: 0.9, sprawl: 0.0, toes: 4, foot: 0.15, claw: 0.2,
};

/// Пушистый лазутчик: две ноги, руки с пальцами, огромные уши, хвост для равновесия.
pub fn fluff() -> Genome {
    Genome {
        nodes: vec![
            n(0.45, 1.335, 0.058, 0.066), n(0.37, 1.235, 0.066, 0.078), n(0.28, 1.115, 0.090, 0.108), n(0.14, 0.985, 0.132, 0.162),
            n(-0.05, 0.880, 0.128, 0.148), n(-0.23, 0.815, 0.118, 0.138), n(-0.42, 0.800, 0.126, 0.148), n(-0.62, 0.810, 0.070, 0.080),
            n(-0.88, 0.830, 0.048, 0.050), n(-1.15, 0.850, 0.044, 0.045), n(-1.41, 0.915, 0.040, 0.041), n(-1.63, 1.040, 0.032, 0.033), n(-1.79, 1.215, 0.020, 0.020),
        ],
        chest: 3,
        hip: 6,
        tone: 0.45,
        limbs: vec![
            Limb { at: 3.0, end: End::Hand, thick: 0.062, thin: 0.0235, len: 0.50, upper: 0.50, straight: 0.86, toes: 4, foot: 0.112, claw: 0.16, ..LEG },
            Limb { at: 6.0, hind: true, thick: 0.132, thin: 0.030, upper: 0.47, meta: 0.31, heel: 0.46, straight: 0.80, toes: 4, foot: 0.175, claw: 0.17, ..LEG },
        ],
        head: Head {
            size: 0.290, pitch: -0.16, wide: 1.42, muzzle: 0.150, eye_at: 0.50, eye: 0.138, eye_side: 0.36, pupil: Pupil::Round, iris: [240, 150, 30],
            brow: 0.15, jaw: 0.30, gape: 0.0, teeth: 0.0, ear: 0.86, ear_low: 0.22, ear_wide: 0.50, horn: 0.0, horn_curl: 0.0,
        },
        hide: Hide {
            cover: Cover::Fur, back: [74, 96, 128], belly: [242, 234, 218], accent: [236, 112, 40], mark: [22, 27, 42], pattern: Pattern::Stripes,
            scale: 0.17, contrast: 0.85, grain: 0.050, gloss: 0.3, crest: 0.06,
        },
    }
}

/// Чешуйчатый охотник: низкий, длинный, с гребнем и открытой пастью.
pub fn hunter() -> Genome {
    Genome {
        nodes: vec![
            n(0.99, 1.035, 0.098, 0.112), n(0.82, 0.985, 0.108, 0.130), n(0.63, 0.905, 0.132, 0.170), n(0.38, 0.835, 0.172, 0.222),
            n(0.10, 0.815, 0.176, 0.212), n(-0.18, 0.825, 0.158, 0.182), n(-0.45, 0.835, 0.150, 0.186), n(-0.72, 0.795, 0.108, 0.130),
            n(-1.04, 0.730, 0.080, 0.092), n(-1.38, 0.670, 0.058, 0.064), n(-1.72, 0.630, 0.040, 0.043), n(-2.04, 0.630, 0.027, 0.028), n(-2.32, 0.670, 0.020, 0.020),
        ],
        chest: 3,
        hip: 6,
        tone: 0.40,
        limbs: vec![
            Limb { at: 3.1, thick: 0.108, thin: 0.036, upper: 0.50, meta: 0.13, heel: 0.45, straight: 0.90, sprawl: 0.20, toes: 4, foot: 0.175, claw: 0.36, ..LEG },
            Limb { at: 6.0, hind: true, thick: 0.150, thin: 0.036, upper: 0.48, meta: 0.29, heel: 0.50, straight: 0.83, sprawl: 0.10, toes: 4, foot: 0.185, claw: 0.36, ..LEG },
        ],
        head: Head {
            size: 0.52, pitch: -0.05, wide: 0.92, muzzle: 0.112, eye_at: 0.40, eye: 0.066, eye_side: 0.62, pupil: Pupil::Slit, iris: [214, 232, 40],
            brow: 1.0, jaw: 0.75, gape: 0.33, teeth: 1.0, ear: 0.0, ear_low: 0.0, ear_wide: 0.0, horn: 0.0, horn_curl: 0.0,
        },
        hide: Hide {
            cover: Cover::Scales, back: [12, 96, 98], belly: [236, 224, 158], accent: [244, 92, 30], mark: [6, 26, 38], pattern: Pattern::Stripes,
            scale: 0.24, contrast: 0.9, grain: 0.020, gloss: 0.65, crest: 0.17,
        },
    }
}

/// Голенастый: высокий, с длинной шеей, рогами и сетчатым рисунком.
pub fn strider() -> Genome {
    Genome {
        nodes: vec![
            n(1.10, 2.560, 0.060, 0.072), n(1.01, 2.390, 0.064, 0.080), n(0.92, 2.160, 0.070, 0.092), n(0.81, 1.930, 0.086, 0.120),
            n(0.66, 1.725, 0.122, 0.172), n(0.44, 1.560, 0.168, 0.232), n(0.15, 1.500, 0.182, 0.232), n(-0.14, 1.520, 0.172, 0.212),
            n(-0.41, 1.560, 0.152, 0.198), n(-0.60, 1.500, 0.074, 0.088), n(-0.77, 1.330, 0.038, 0.042), n(-0.87, 1.110, 0.027, 0.029), n(-0.91, 0.890, 0.022, 0.022),
        ],
        chest: 5,
        hip: 8,
        tone: 0.30,
        limbs: vec![
            Limb { at: 5.0, end: End::Hoof, thick: 0.116, thin: 0.0385, upper: 0.47, meta: 0.27, heel: 0.97, straight: 0.955, foot: 0.098, ..LEG },
            Limb { at: 8.0, end: End::Hoof, hind: true, thick: 0.160, thin: 0.0385, upper: 0.47, meta: 0.29, heel: 0.86, straight: 0.91, foot: 0.098, ..LEG },
        ],
        head: Head {
            size: 0.46, pitch: -0.30, wide: 0.82, muzzle: 0.148, eye_at: 0.36, eye: 0.080, eye_side: 0.95, pupil: Pupil::Bar, iris: [236, 178, 60],
            brow: 0.55, jaw: 0.20, gape: 0.0, teeth: 0.0, ear: 0.46, ear_low: 0.70, ear_wide: 0.42, horn: 0.62, horn_curl: -1.25,
        },
        hide: Hide {
            cover: Cover::Skin, back: [112, 62, 138], belly: [250, 214, 200], accent: [30, 176, 170], mark: [52, 26, 78], pattern: Pattern::Net,
            scale: 0.19, contrast: 0.8, grain: 0.012, gloss: 0.4, crest: 0.055,
        },
    }
}

pub fn all() -> [Genome; 3] {
    [fluff(), hunter(), strider()]
}

/// Сочетания, которые живут вместе: спина, живот, акцент, рисунок.
pub const PALETTES: [[[u8; 3]; 4]; 8] = [
    [[74, 96, 128], [242, 234, 218], [236, 112, 40], [22, 27, 42]],
    [[12, 96, 98], [236, 224, 158], [244, 92, 30], [6, 26, 38]],
    [[112, 62, 138], [250, 214, 200], [30, 176, 170], [52, 26, 78]],
    [[214, 206, 190], [250, 246, 236], [52, 120, 190], [34, 38, 48]],
    [[196, 62, 52], [250, 226, 190], [250, 180, 40], [58, 14, 30]],
    [[62, 122, 70], [226, 236, 170], [230, 60, 110], [14, 46, 40]],
    [[232, 164, 52], [252, 240, 208], [40, 70, 140], [70, 30, 24]],
    [[60, 74, 86], [204, 226, 232], [60, 210, 220], [14, 18, 28]],
];

impl Genome {
    pub fn surprise(seed: u64) -> Genome {
        let mut d = Dice::new(seed);
        let mut g = all()[d.pick(3)].clone();
        let v = |d: &mut Dice, by: f32| d.range(1.0 - by, 1.0 + by);
        let (fat, tall, long, neck, tail) = (v(&mut d, 0.22), v(&mut d, 0.12), v(&mut d, 0.14), v(&mut d, 0.22), v(&mut d, 0.35));
        // длины отрезков меняются по отделам, углы остаются
        let (chest, hip) = (g.chest as usize, g.hip as usize);
        let old: Vec<Vec2> = g.nodes.iter().map(|n| n.at).collect();
        for i in (0..chest).rev() {
            g.nodes[i].at = g.nodes[i + 1].at + (old[i] - old[i + 1]) * neck;
        }
        for i in chest + 1..g.nodes.len() {
            g.nodes[i].at = g.nodes[i - 1].at + (old[i] - old[i - 1]) * if i <= hip { long } else { tail };
        }
        for n in &mut g.nodes {
            n.at.y *= tall;
            n.half_w *= fat * tall;
            n.half_h *= fat * tall;
        }
        g.tone = d.range(0.1, 0.9);
        for l in &mut g.limbs {
            l.thick *= fat.sqrt() * tall;
            l.thin *= d.range(0.9, 1.25) * tall;
            l.foot *= d.range(0.9, 1.2);
        }
        let h = &mut g.head;
        h.size *= d.range(0.88, 1.18) * tall;
        h.muzzle *= d.range(0.85, 1.3);
        h.wide *= d.range(0.9, 1.15);
        h.eye *= d.range(0.85, 1.2);
        h.jaw = (h.jaw + d.range(-0.15, 0.4)).clamp(0.0, 1.0);
        h.ear *= d.range(0.6, 1.15);
        h.ear_low = d.range(0.0, 0.8);
        h.horn = if d.pick(3) == 0 { d.range(0.25, 0.9) } else { h.horn * d.range(0.5, 1.2) };
        h.horn_curl = d.range(-2.2, 1.0);
        h.iris = [[240, 150, 30], [214, 232, 40], [60, 200, 190], [235, 70, 50], [120, 190, 240]][d.pick(5)];
        let c = PALETTES[d.pick(PALETTES.len())];
        let k = &mut g.hide;
        [k.back, k.belly, k.accent, k.mark] = c;
        k.pattern = [Pattern::Stripes, Pattern::Spots, Pattern::Net, Pattern::Stripes][d.pick(4)];
        k.scale *= d.range(0.6, 1.4);
        k.cover = [Cover::Fur, Cover::Fur, Cover::Scales, Cover::Skin][d.pick(4)];
        k.grain = match k.cover {
            Cover::Fur => d.range(0.025, 0.07),
            Cover::Scales => d.range(0.014, 0.030),
            Cover::Skin => 0.012,
        };
        k.crest = d.range(0.0, 0.18);
        g.fix((chest + hip) / 2);
        g
    }
}
