//! Готовые звери. От них же отталкивается «Удиви меня»: пропорции, части и окрас шевелятся
//! вокруг удачных, поэтому случайный зверь тоже похож на зверя.
use crate::creature::Creature;
use crate::genome::{Genome, Node};
use crate::plan::*;
use crate::surprise::Dice;
use glam::{Vec2, Vec3};
use std::f32::consts::PI;
use std::sync::OnceLock;

fn n(z: f32, y: f32, w: f32, h: f32) -> Node {
    Node { at: Vec2::new(z, y), half_w: w, half_h: h, sag: 0.0 }
}

const NOSE: Vec3 = Vec3::Z;

/// Лепит на заготовку: номер с лотка, основа, место, размер.
fn put(g: &mut Genome, look: u8, on: usize, u: f32, dir: Vec3, size: f32, f: impl FnOnce(&mut Piece)) -> usize {
    let mut p = Piece { on: on as u8, u, dir: dir.normalize(), size, twin: dir.x.abs() > 1e-3, ..Piece::new(look) };
    f(&mut p);
    g.pieces.push(p);
    g.pieces.len()
}

/// Поворачивает последнюю часть вдоль `axis`.
fn aim(g: &mut Genome, axis: Vec3) {
    let c = Creature::new(g, 0.02);
    let i = g.pieces.len() - 1;
    g.pieces[i].lean = c.lean_for(&g.pieces[i], c.grown[i].seat.n, axis.normalize());
}

fn pitch(a: f32) -> Vec3 {
    Vec3::new(0.0, a.sin(), a.cos())
}

fn bare(nodes: Vec<Node>, chest: u8, hip: u8, tone: f32, hide: Hide) -> Genome {
    Genome { nodes, chest, hip, tone, pieces: vec![], hide }
}

const LEG: Limb = Limb {
    stand: true, end: End::Paw, thick: 0.1, thin: 0.03, reach: Vec3::new(0.0, 0.0, -0.03), upper: 0.48, straight: 0.9, bend: 0.25, meta: 0.2, heel: 0.5,
    toes: 4, foot: 0.15, claw: 0.2, extra: 0, mids: [Mid::NONE; EXTRA],
};

/// Пушистый лазутчик: две ноги, руки с пальцами, огромные уши, хвост для равновесия.
fn make_fluff() -> Genome {
    let mut g = bare(
        vec![
            n(0.45, 1.335, 0.058, 0.066), n(0.37, 1.235, 0.066, 0.078), n(0.28, 1.115, 0.090, 0.108), n(0.14, 0.985, 0.132, 0.162),
            n(-0.05, 0.880, 0.128, 0.148), n(-0.23, 0.815, 0.118, 0.138), n(-0.42, 0.800, 0.126, 0.148), n(-0.62, 0.810, 0.070, 0.080),
            n(-0.88, 0.830, 0.048, 0.050), n(-1.15, 0.850, 0.044, 0.045), n(-1.41, 0.915, 0.040, 0.041), n(-1.63, 1.040, 0.032, 0.033), n(-1.79, 1.215, 0.020, 0.020),
        ],
        3, 6, 0.45,
        Hide {
            cover: Cover::Fur, back: [74, 96, 128], belly: [242, 234, 218], accent: [236, 112, 40], mark: [22, 27, 42], pattern: Pattern::Stripes,
            scale: 0.17, contrast: 0.85, grain: 0.050, gloss: 0.3, mane: 0.06,
        },
    );
    let m = put(&mut g, 7, 0, 0.0, NOSE, 0.290, |_| {});
    aim(&mut g, pitch(-0.16));
    put(&mut g, 0, m, 0.46, Vec3::new(0.93, 0.42, 0.0), 0.040, |_| {});
    aim(&mut g, Vec3::new(0.70, 0.05, 0.70));
    put(&mut g, 15, m, 0.07, Vec3::new(0.62, 0.78, 0.0), 0.249, |_| {});
    aim(&mut g, Vec3::new(0.55, 0.87, -0.30));
    put(&mut g, 31, 0, 3.0, Vec3::new(0.90, -0.42, 0.0), 1.0, |p| {
        p.limb = Some(Limb { stand: false, end: End::Hand, thick: 0.062, thin: 0.0235, reach: Vec3::new(0.05, -0.29, 0.29), straight: 0.86, upper: 0.5, bend: PI - 0.45, toes: 4, foot: 0.112, claw: 0.16, ..LEG });
    });
    put(&mut g, 25, 0, 6.0, Vec3::new(0.98, -0.16, 0.0), 1.0, |p| {
        p.limb = Some(Limb { thick: 0.132, thin: 0.030, upper: 0.47, meta: 0.31, heel: 0.46, straight: 0.80, toes: 4, foot: 0.175, claw: 0.17, ..LEG });
    });
    g
}

/// Чешуйчатый охотник: низкий, длинный, с гребнем и открытой пастью.
fn make_hunter() -> Genome {
    let mut g = bare(
        vec![
            n(0.99, 1.035, 0.098, 0.112), n(0.82, 0.985, 0.108, 0.130), n(0.63, 0.905, 0.132, 0.170), n(0.38, 0.835, 0.172, 0.222),
            n(0.10, 0.815, 0.176, 0.212), n(-0.18, 0.825, 0.158, 0.182), n(-0.45, 0.835, 0.150, 0.186), n(-0.72, 0.795, 0.108, 0.130),
            n(-1.04, 0.730, 0.080, 0.092), n(-1.38, 0.670, 0.058, 0.064), n(-1.72, 0.630, 0.040, 0.043), n(-2.04, 0.630, 0.027, 0.028), n(-2.32, 0.670, 0.020, 0.020),
        ],
        3, 6, 0.40,
        Hide {
            cover: Cover::Scales, back: [12, 96, 98], belly: [236, 224, 158], accent: [244, 92, 30], mark: [6, 26, 38], pattern: Pattern::Stripes,
            scale: 0.24, contrast: 0.9, grain: 0.020, gloss: 0.65, mane: 0.0,
        },
    );
    let m = put(&mut g, 8, 0, 0.0, NOSE, 0.52, |_| {});
    aim(&mut g, pitch(-0.05));
    put(&mut g, 1, m, 0.37, Vec3::new(0.90, 0.52, 0.0), 0.0345, |_| {});
    aim(&mut g, Vec3::new(0.86, 0.08, 0.50));
    put(&mut g, 40, 0, 4.0, Vec3::Y, 0.17, |p| p.tune = [0.80, 0.52, 0.5, 0.5]);
    put(&mut g, 26, 0, 3.1, Vec3::new(0.86, -0.52, 0.0), 1.0, |p| {
        p.limb = Some(Limb { thick: 0.108, thin: 0.036, upper: 0.50, meta: 0.13, heel: 0.45, straight: 0.90, reach: Vec3::new(0.065, 0.0, -0.04), bend: PI - 0.2, foot: 0.175, claw: 0.36, ..LEG });
    });
    put(&mut g, 25, 0, 6.0, Vec3::new(0.98, -0.20, 0.0), 1.0, |p| {
        p.limb = Some(Limb { thick: 0.150, thin: 0.036, meta: 0.29, heel: 0.50, straight: 0.83, reach: Vec3::new(0.035, 0.0, -0.03), foot: 0.185, claw: 0.36, ..LEG });
    });
    g
}

/// Голенастый: высокий, с длинной шеей, рогами и сетчатым рисунком.
fn make_strider() -> Genome {
    let mut g = bare(
        vec![
            n(1.10, 2.560, 0.060, 0.072), n(1.01, 2.390, 0.064, 0.080), n(0.92, 2.160, 0.070, 0.092), n(0.81, 1.930, 0.086, 0.120),
            n(0.66, 1.725, 0.122, 0.172), n(0.44, 1.560, 0.168, 0.232), n(0.15, 1.500, 0.182, 0.232), n(-0.14, 1.520, 0.172, 0.212),
            n(-0.41, 1.560, 0.152, 0.198), n(-0.60, 1.500, 0.074, 0.088), n(-0.77, 1.330, 0.038, 0.042), n(-0.87, 1.110, 0.027, 0.029), n(-0.91, 0.890, 0.022, 0.022),
        ],
        5, 8, 0.30,
        Hide {
            cover: Cover::Skin, back: [112, 62, 138], belly: [250, 214, 200], accent: [30, 176, 170], mark: [52, 26, 78], pattern: Pattern::Net,
            scale: 0.19, contrast: 0.8, grain: 0.012, gloss: 0.4, mane: 0.0,
        },
    );
    let m = put(&mut g, 9, 0, 0.0, NOSE, 0.46, |_| {});
    aim(&mut g, pitch(-0.30));
    put(&mut g, 2, m, 0.34, Vec3::new(0.95, 0.42, 0.0), 0.037, |_| {});
    aim(&mut g, Vec3::new(0.96, 0.06, 0.26));
    put(&mut g, 15, m, 0.07, Vec3::new(0.70, 0.70, 0.0), 0.212, |_| {});
    aim(&mut g, Vec3::new(0.95, 0.42, -0.42));
    put(&mut g, 21, m, 0.20, Vec3::new(0.42, 0.90, 0.0), 0.285, |_| {});
    aim(&mut g, Vec3::new(0.42, 0.74, -0.58));
    put(&mut g, 26, 0, 5.0, Vec3::new(0.80, -0.58, 0.0), 1.0, |p| {
        p.look = 27;
        p.limb = Some(Limb { end: End::Hoof, thick: 0.116, thin: 0.0385, upper: 0.47, meta: 0.27, heel: 0.97, straight: 0.955, reach: Vec3::new(0.0, 0.0, -0.075), bend: PI - 0.12, foot: 0.098, claw: 0.0, ..LEG });
    });
    put(&mut g, 27, 0, 8.0, Vec3::new(0.97, -0.24, 0.0), 1.0, |p| {
        p.limb = Some(Limb { end: End::Hoof, thick: 0.160, thin: 0.0385, upper: 0.47, meta: 0.29, heel: 0.86, straight: 0.91, foot: 0.098, claw: 0.0, ..LEG });
    });
    g
}

pub fn all() -> &'static [Genome; 3] {
    static ALL: OnceLock<[Genome; 3]> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut a = [make_fluff(), make_hunter(), make_strider()];
        a.iter_mut().for_each(|g| g.fix(5));
        a
    })
}

pub fn fluff() -> Genome {
    all()[0].clone()
}

pub fn hunter() -> Genome {
    all()[1].clone()
}

pub fn strider() -> Genome {
    all()[2].clone()
}

/// Нелепые тела, на которых проверяют равновесие: безногий, на одной паре ног у хвоста, на спичках, с одной тяжёлой
/// лапой, с огромной головой на двух ногах, коротконогая бочка.
pub fn freaks() -> Vec<Genome> {
    let legs = |g: &Genome| -> Vec<usize> { (0..g.pieces.len()).filter(|i| g.pieces[*i].is_leg()).collect() };
    let mut none = hunter();
    none.pieces.retain(|p| p.limb.is_none());
    let mut hind = hunter();
    let first = legs(&hind)[0];
    hind.pieces.remove(first);
    let mut sticks = hunter();
    for n in &mut sticks.nodes {
        (n.half_w, n.half_h) = (n.half_w * 1.7, n.half_h * 1.6);
    }
    for i in legs(&sticks) {
        if let Some(l) = &mut sticks.pieces[i].limb {
            (l.thick, l.thin) = (l.thick * 0.35, l.thin * 0.45);
        }
    }
    let mut lame = hunter();
    put(&mut lame, 31, 0, 3.0, Vec3::new(0.95, 0.25, 0.0), 1.0, |p| {
        p.twin = false;
        p.limb = Some(Limb { stand: false, end: End::Hand, thick: 0.24, thin: 0.12, reach: Vec3::new(0.75, 0.05, 0.15), straight: 0.9, upper: 0.5, bend: PI - 0.45, toes: 4, foot: 0.22, claw: 0.16, ..LEG });
    });
    let mut head = fluff();
    head.pieces.iter_mut().filter(|p| p.look == 8).for_each(|p| p.size *= 2.2);
    for n in &mut head.nodes[..3] {
        (n.half_w, n.half_h) = (n.half_w * 2.4, n.half_h * 2.4);
    }
    let mut barrel = hunter();
    for n in &mut barrel.nodes {
        (n.half_w, n.half_h) = (n.half_w * 1.9, n.half_h * 1.7);
    }
    for i in legs(&barrel) {
        barrel.pieces[i].size *= 0.75;
    }
    let mut all = vec![none, hind, sticks, lame, head, barrel];
    all.iter_mut().for_each(|g| g.fix(5));
    all
}

/// Комочек, на котором снимают картинки частей.
pub fn blob() -> Genome {
    let mut g = bare(
        vec![n(0.17, 0.5, 0.10, 0.10), n(0.06, 0.5, 0.17, 0.17), n(-0.06, 0.5, 0.17, 0.17), n(-0.17, 0.5, 0.10, 0.10)],
        1, 2, 0.5,
        Hide {
            cover: Cover::Skin, back: [64, 158, 150], belly: [246, 226, 190], accent: [244, 128, 60], mark: [22, 60, 74], pattern: Pattern::Plain,
            scale: 0.12, contrast: 0.7, grain: 0.0055, gloss: 0.5, mane: 0.0,
        },
    );
    g.nodes.iter_mut().for_each(|n| n.at.y = 0.5);
    // лежит на полу сразу: иначе с первой же деталью упал бы туда и пропал из кадра
    g.fix(1);
    g
}

/// Сочетания, которые живут вместе: спина, живот, акцент, рисунок.
pub const PALETTES: [[[u8; 3]; 4]; 12] = [
    [[74, 96, 128], [242, 234, 218], [236, 112, 40], [22, 27, 42]],
    [[12, 96, 98], [236, 224, 158], [244, 92, 30], [6, 26, 38]],
    [[112, 62, 138], [250, 214, 200], [30, 176, 170], [52, 26, 78]],
    [[214, 206, 190], [250, 246, 236], [52, 120, 190], [34, 38, 48]],
    [[196, 62, 52], [250, 226, 190], [250, 180, 40], [58, 14, 30]],
    [[62, 122, 70], [226, 236, 170], [230, 60, 110], [14, 46, 40]],
    [[232, 164, 52], [252, 240, 208], [40, 70, 140], [70, 30, 24]],
    [[60, 74, 86], [204, 226, 232], [60, 210, 220], [14, 18, 28]],
    [[208, 104, 44], [252, 236, 208], [30, 120, 128], [66, 24, 16]],
    [[150, 108, 70], [240, 222, 186], [120, 190, 60], [44, 28, 22]],
    [[226, 120, 140], [255, 238, 226], [90, 70, 190], [96, 24, 60]],
    [[30, 34, 44], [246, 200, 60], [240, 80, 40], [246, 214, 96]],
];

impl Genome {
    pub fn surprise(seed: u64) -> Genome {
        let mut d = Dice::new(seed);
        let kind = d.pick(3);
        let mut g = all()[kind].clone();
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
        // рот первый, глаза вторые: у готовых зверей порядок одинаковый
        let mouths = [7u8, 7, 8, 9, 9, 10, 11, 12];
        if d.pick(2) == 0 {
            g.pieces[0].look = mouths[d.pick(mouths.len())];
        }
        for p in &mut g.pieces {
            if let Some(l) = &mut p.limb {
                l.thick *= fat.sqrt() * tall;
                l.thin *= d.range(0.9, 1.25) * tall;
                l.foot *= d.range(0.9, 1.2);
            } else {
                p.size *= d.range(0.85, 1.18) * tall;
                p.tune.iter_mut().for_each(|t| *t = (*t + d.range(-0.25, 0.25)).clamp(0.0, 1.0));
            }
        }
        let beak = g.pieces[0].look == 12;
        if beak {
            // клюв маленький, глаза с него переезжают на шею
            g.pieces[0].size *= 0.45;
        }
        let eyes = [0u8, 1, 2, 3, 5, 0];
        g.pieces[1].look = eyes[d.pick(eyes.len())];
        g.pieces[1].tint = [[240, 150, 30], [214, 232, 40], [60, 200, 190], [235, 70, 50], [120, 190, 240]][d.pick(5)];
        if beak {
            for p in &mut g.pieces {
                if p.on == 1 {
                    (p.on, p.u, p.lean) = (0, 0.25 + 0.3 * p.u, Vec2::ZERO);
                }
            }
        }
        let room = |g: &Genome| (g.thickness(3.0) * 1.0).max(0.05);
        if d.pick(3) == 0 {
            let r = room(&g);
            put(&mut g, 20 + d.pick(5) as u8, if beak { 0 } else { 1 }, 0.22, Vec3::new(0.45, 0.9, 0.0), r * d.range(1.0, 2.2), |_| {});
        }
        if d.pick(3) == 0 && kind != 1 {
            let r = room(&g);
            put(&mut g, 40 + d.pick(3) as u8, 0, d.range(3.0, 6.0), Vec3::Y, r * d.range(0.4, 0.9), |p| p.tune = [d.range(0.3, 0.9), 0.5, 0.5, 0.5]);
        }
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
        k.mane = d.range(0.0, 0.12);
        g.fix((chest + hip) / 2);
        g
    }
}
