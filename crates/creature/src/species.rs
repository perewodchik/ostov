//! Кто живёт на берегу: восемь диких видов и их детёныши. Номера те же, что в `life::kinds`.
//! Собраны из тех же деталей, что лежат на полке, поэтому зверь игрока отличается от них не больше, чем они друг от друга.
use crate::design::{Family, Pupil};
use crate::genome::Genome;
use crate::plan::*;
use crate::wild::Clay;
use glam::{Vec2, Vec3};
use std::f32::consts::PI;
use std::sync::OnceLock;

pub const SPECIES: usize = 8;

const FRONT: Vec3 = Vec3::Z;

/// Спина, живот, акцент, рисунок.
type Paint = [[u8; 3]; 4];

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn body(nodes: &[[f32; 4]], chest: u8, hip: u8, tone: f32, cover: Cover, pattern: Pattern, paint: Paint, f: impl FnOnce(&mut Hide)) -> Clay {
    let mut c = Clay::new(nodes, chest, hip, tone, cover, 0, pattern);
    let h = &mut c.0.hide;
    [h.back, h.belly, h.accent, h.mark] = paint;
    f(h);
    c
}

impl Clay {
    /// Нога или рука с размерами в метрах: дикий зверь стоит ровно на той высоте, на какой слеплен.
    fn leg(&mut self, look: u8, u: f32, dir: Vec3, f: impl FnOnce(&mut Limb)) {
        let mut p = Piece { u, dir: dir.normalize(), size: 1.0, ..Piece::new(look) };
        if let Some(l) = &mut p.limb {
            l.reach = Vec3::ZERO;
            f(l);
        }
        self.0.pieces.push(p);
    }

    /// Деталь размером `size` м, которая смотрит вдоль `axis`.
    fn part(&mut self, look: u8, on: usize, u: f32, dir: Vec3, size: f32, axis: Vec3, f: impl FnOnce(&mut Piece)) -> usize {
        let dir = dir.normalize();
        let mut p = Piece { on: on as u8, u, dir, size, twin: dir.x.abs() > 1e-3, ..Piece::new(look) };
        f(&mut p);
        self.0.pieces.push(p);
        if axis != Vec3::ZERO {
            self.aim(axis);
        }
        self.0.pieces.len()
    }
}

/// Весь зверь целиком крупнее или мельче, вместе с деталями.
fn sized(mut g: Genome, k: f32) -> Genome {
    for n in &mut g.nodes {
        n.at *= k;
        n.half_w *= k;
        n.half_h *= k;
    }
    for p in &mut g.pieces {
        match &mut p.limb {
            Some(l) => {
                l.reach *= k;
                l.thick *= k;
                l.thin *= k;
                l.foot *= k;
            }
            None => p.size *= k,
        }
    }
    g.fix(g.nodes.len() / 2);
    g
}

/// Лопух: пушистый бочонок на копытцах, уши лопухами до щёк, рожки пеньками. Окрас как у репейника: лист и цветок.
fn burdock() -> Genome {
    let mut c = body(
        &[[0.45, 0.985, 0.070, 0.078], [0.37, 0.930, 0.082, 0.096], [0.28, 0.850, 0.100, 0.122], [0.14, 0.775, 0.138, 0.160], [-0.03, 0.745, 0.154, 0.178], [-0.20, 0.760, 0.146, 0.164],
          [-0.33, 0.790, 0.108, 0.118], [-0.42, 0.785, 0.050, 0.054], [-0.50, 0.740, 0.028, 0.028]],
        3, 5, 0.6, Cover::Fur, Pattern::Spots,
        [[166, 154, 106], [252, 240, 216], [184, 96, 132], [78, 64, 50]],
        |h| (h.grain, h.scale, h.contrast, h.gloss) = (0.085, 0.15, 0.40, 0.25),
    );
    c.leg(27, 2.9, v(0.86, -0.50, 0.0), |l| (l.thick, l.thin, l.foot, l.reach.z) = (0.074, 0.030, 0.086, -0.01));
    c.leg(27, 5.0, v(0.92, -0.35, 0.0), |l| (l.thick, l.thin, l.foot, l.bend, l.heel, l.straight) = (0.090, 0.030, 0.086, 0.0, 0.86, 0.90));
    let m = c.part(7, 0, 0.0, FRONT, 0.27, v(0.0, -0.20, 1.0), |p| p.tune = [0.0, 0.80, 0.5, 0.5]);
    c.part(0, m, 0.42, v(0.90, 0.42, 0.0), 0.035, v(0.86, 0.10, 0.50), |p| (p.tint, p.tune[0]) = ([112, 66, 30], 0.78));
    c.part(61, m, 0.02, v(0.86, 0.50, 0.0), 0.31, v(0.80, -0.42, -0.34), |p| p.tune[0] = 0.44);
    c.part(46, m, 0.16, v(0.36, 0.93, 0.0), 0.070, v(0.30, 0.95, -0.10), |_| {});
    c.part(57, 0, 7.8, Vec3::NEG_Z, 0.17, Vec3::ZERO, |_| {});
    c.done()
}

/// Тонконог: цапля ростом с жирафёнка, шея лебединая, клюв иглой, на затылке и хвосте ленты.
fn stilt() -> Genome {
    let mut c = body(
        &[[0.70, 2.62, 0.044, 0.050], [0.62, 2.56, 0.049, 0.056], [0.53, 2.43, 0.038, 0.044], [0.51, 2.26, 0.036, 0.042], [0.53, 2.09, 0.038, 0.045], [0.50, 1.92, 0.050, 0.061], [0.38, 1.77, 0.084, 0.102],
          [0.18, 1.68, 0.136, 0.152], [-0.06, 1.64, 0.148, 0.154], [-0.28, 1.63, 0.116, 0.116], [-0.46, 1.63, 0.064, 0.060], [-0.60, 1.64, 0.034, 0.030]],
        7, 8, 0.45, Cover::Fur, Pattern::Plain,
        [[78, 112, 146], [250, 247, 240], [248, 198, 128], [226, 88, 62]],
        |h| (h.grain, h.gloss) = (0.018, 0.35),
    );
    c.leg(29, 8.1, v(0.95, -0.30, 0.0), |l| (l.thick, l.thin, l.foot, l.meta, l.straight, l.reach.z, l.claw) = (0.094, 0.0225, 0.20, 0.46, 0.88, 0.05, 0.22));
    c.part(62, 0, 0.0, FRONT, 0.22, v(0.0, -0.20, 1.0), |p| p.tune = [0.80, 0.55, 0.5, 0.5]);
    c.part(0, 0, 0.42, v(0.95, 0.25, 0.0), 0.022, v(0.90, 0.05, 0.42), |p| p.tint = [250, 206, 60]);
    c.part(56, 0, 1.0, v(0.0, 1.0, 0.0), 0.40, v(0.0, 0.05, -1.0), |p| p.tune = [0.35, 0.9, 0.5, 0.5]);
    c.part(48, 0, 9.9, Vec3::Y, 0.42, Vec3::ZERO, |p| p.tune = [0.24, 0.95, 0.5, 0.5]);
    c.leg(59, 6.7, v(0.93, 0.30, 0.0), |l| (l.thick, l.thin, l.foot, l.reach) = (0.052, 0.020, 0.34, v(0.56, 0.16, 0.05)));
    c.done()
}

/// Валун: замшелый купол на столбах, по бокам зубцы, хвост булавой, широкая тупая морда у самой земли.
fn boulder() -> Genome {
    let mut c = body(
        &[[0.94, 0.66, 0.130, 0.115], [0.80, 0.69, 0.155, 0.142], [0.63, 0.77, 0.210, 0.190], [0.40, 0.84, 0.295, 0.260], [0.11, 0.90, 0.350, 0.310], [-0.20, 0.89, 0.345, 0.300], [-0.46, 0.80, 0.270, 0.235],
          [-0.66, 0.71, 0.150, 0.135], [-0.86, 0.62, 0.085, 0.080], [-1.08, 0.56, 0.066, 0.062], [-1.28, 0.55, 0.060, 0.056]],
        3, 5, 0.6, Cover::Scales, Pattern::Spots,
        [[106, 112, 104], [206, 192, 156], [104, 116, 72], [48, 52, 44]],
        |h| (h.grain, h.scale, h.contrast, h.gloss) = (0.028, 0.14, 0.45, 0.30),
    );
    c.leg(28, 2.9, v(0.86, -0.55, 0.0), |l| (l.thick, l.thin, l.foot, l.reach.z) = (0.140, 0.084, 0.180, 0.0));
    c.leg(28, 5.2, v(0.88, -0.50, 0.0), |l| (l.thick, l.thin, l.foot, l.bend, l.straight) = (0.150, 0.086, 0.180, 0.0, 0.94));
    let m = c.part(10, 0, 0.0, FRONT, 0.40, v(0.0, -0.26, 1.0), |p| p.tune = [0.10, 0.62, 0.24, 0.0]);
    c.part(2, m, 0.42, v(0.93, 0.38, 0.0), 0.030, v(0.90, 0.10, 0.42), |p| p.tint = [240, 176, 60]);
    c.part(24, m, 0.10, v(0.80, 0.60, 0.0), 0.17, v(0.90, 0.35, -0.30), |_| {});
    c.part(63, 0, 4.4, Vec3::Y, 0.075, Vec3::ZERO, |p| p.tune = [0.66, 0.74, 0.5, 0.5]);
    for (u, k) in [(2.5, 0.75), (3.4, 1.0), (4.4, 1.1), (5.4, 0.9)] {
        c.part(46, 0, u, v(0.95, -0.30, 0.0), 0.23 * k, v(0.93, 0.05, -0.36), |_| {});
    }
    c.part(42, 0, 8.4, Vec3::Y, 0.075, Vec3::ZERO, |p| p.tune = [0.42, 0.5, 0.5, 0.5]);
    c.part(44, 0, 9.8, Vec3::NEG_Z, 0.19, Vec3::ZERO, |_| {});
    c.done()
}

/// Скок: тушканчик с глазами в полголовы, ноги пружиной, хвост с кистью.
fn hopper() -> Genome {
    let mut c = body(
        &[[0.207, 0.494, 0.042, 0.045], [0.135, 0.460, 0.048, 0.053], [0.062, 0.415, 0.055, 0.062], [-0.018, 0.375, 0.064, 0.070], [-0.095, 0.350, 0.062, 0.067], [-0.172, 0.333, 0.036, 0.038],
          [-0.260, 0.315, 0.020, 0.020], [-0.365, 0.310, 0.020, 0.020], [-0.470, 0.345, 0.020, 0.020], [-0.555, 0.415, 0.020, 0.020]],
        2, 4, 0.5, Cover::Fur, Pattern::Plain,
        [[222, 158, 92], [255, 248, 234], [204, 92, 50], [70, 40, 40]],
        |h| (h.grain, h.gloss) = (0.024, 0.3),
    );
    c.leg(64, 4.0, v(0.97, -0.15, 0.0), |l| (l.thick, l.thin, l.foot, l.meta, l.straight, l.heel, l.reach) = (0.057, 0.0130, 0.082, 0.44, 0.66, 0.66, v(0.010, 0.0, 0.060)));
    let m = c.part(7, 0, 0.0, FRONT, 0.160, v(0.0, -0.16, 1.0), |p| p.tune = [0.02, 0.70, 0.5, 0.5]);
    c.part(0, m, 0.38, v(0.92, 0.40, 0.0), 0.036, v(0.90, 0.12, 0.42), |p| (p.tint, p.tune[0]) = ([88, 44, 24], 0.95));
    c.part(15, m, 0.06, v(0.55, 0.83, 0.0), 0.235, v(0.46, 0.86, -0.24), |p| p.tune[0] = 0.55);
    c.leg(33, 1.9, v(0.86, -0.50, 0.0), |l| (l.thick, l.thin, l.foot, l.reach) = (0.021, 0.012, 0.034, v(0.0, -0.070, 0.062)));
    c.part(57, 0, 8.9, Vec3::NEG_Z, 0.15, v(0.0, 0.5, -0.87), |_| {});
    c.done()
}

/// Шнырь: поджарый стайный охотник, длинная морда с зубами, щетина дыбом, полосы.
fn prowler() -> Genome {
    let mut c = body(
        &[[0.68, 0.955, 0.062, 0.070], [0.57, 0.900, 0.066, 0.080], [0.44, 0.810, 0.078, 0.106], [0.25, 0.725, 0.104, 0.146], [0.03, 0.725, 0.094, 0.118], [-0.19, 0.750, 0.080, 0.092], [-0.38, 0.750, 0.084, 0.106],
          [-0.53, 0.710, 0.048, 0.054], [-0.75, 0.630, 0.031, 0.033], [-0.97, 0.560, 0.029, 0.030], [-1.19, 0.530, 0.027, 0.027], [-1.39, 0.555, 0.020, 0.020]],
        3, 6, 0.25, Cover::Fur, Pattern::Stripes,
        [[118, 128, 134], [242, 234, 216], [230, 104, 40], [22, 22, 32]],
        |h| (h.grain, h.scale, h.contrast, h.gloss, h.mane) = (0.026, 0.12, 0.95, 0.35, 0.16),
    );
    c.leg(26, 3.0, v(0.86, -0.42, 0.0), |l| (l.thick, l.thin, l.foot, l.meta, l.straight) = (0.074, 0.0225, 0.115, 0.16, 0.93));
    c.leg(25, 6.0, v(0.95, -0.20, 0.0), |l| (l.thick, l.thin, l.foot, l.meta, l.straight, l.reach.z) = (0.096, 0.0225, 0.115, 0.30, 0.82, -0.02));
    let m = c.part(65, 0, 0.0, FRONT, 0.35, v(0.0, -0.14, 1.0), |p| p.tune = [0.70, 0.50, 0.24, 0.55]);
    c.part(1, m, 0.38, v(0.72, 0.68, 0.0), 0.027, v(0.66, 0.20, 0.72), |p| (p.tint, p.tune[0]) = ([250, 220, 60], 0.72));
    c.part(17, m, 0.04, v(0.58, 0.80, 0.0), 0.17, v(0.50, 0.80, -0.35), |p| p.tune[0] = 0.72);
    c.done()
}

/// Клыкач: одиночка с горбом мышц на плечах и саблями из пасти, зад легче переда, по холке шипы.
fn tusker() -> Genome {
    let mut c = body(
        &[[0.98, 1.16, 0.120, 0.130], [0.85, 1.19, 0.140, 0.165], [0.68, 1.19, 0.175, 0.225], [0.42, 1.12, 0.215, 0.285], [0.14, 1.04, 0.180, 0.225], [-0.14, 0.97, 0.140, 0.165], [-0.40, 0.92, 0.138, 0.160],
          [-0.60, 0.87, 0.075, 0.082], [-0.80, 0.76, 0.042, 0.044], [-1.00, 0.64, 0.032, 0.033], [-1.18, 0.58, 0.022, 0.022]],
        3, 6, 0.35, Cover::Fur, Pattern::Stripes,
        [[92, 78, 90], [178, 146, 128], [150, 34, 30], [14, 10, 18]],
        |h| (h.grain, h.scale, h.contrast, h.gloss, h.mane) = (0.034, 0.24, 0.85, 0.45, 0.14),
    );
    c.leg(26, 3.0, v(0.88, -0.36, 0.0), |l| (l.thick, l.thin, l.foot, l.meta, l.straight, l.claw) = (0.160, 0.052, 0.235, 0.12, 0.93, 0.45));
    c.leg(25, 6.0, v(0.94, -0.22, 0.0), |l| (l.thick, l.thin, l.foot, l.meta, l.straight, l.claw) = (0.138, 0.038, 0.190, 0.27, 0.80, 0.40));
    let m = c.part(11, 0, 0.0, FRONT, 0.62, v(0.0, -0.24, 1.0), |p| p.tune = [0.10, 0.60, 0.32, 0.75]);
    c.part(1, m, 0.42, v(0.74, 0.66, 0.0), 0.032, v(0.66, 0.14, 0.74), |p| (p.tint, p.tune[0]) = ([255, 170, 24], 0.60));
    c.part(66, m, 0.74, v(0.90, -0.12, 0.0), 0.26, v(0.34, -0.80, 0.50), |p| p.tune = [0.5, 0.40, 0.5, 0.5]);
    c.part(16, m, 0.03, v(0.80, 0.60, 0.0), 0.11, v(0.85, 0.42, -0.35), |_| {});
    c.part(21, m, 0.12, v(0.50, 0.86, 0.0), 0.36, v(0.80, 0.50, -0.35), |p| p.tune = [0.42, 0.62, 0.5, 0.5]);
    c.part(40, 0, 3.0, Vec3::Y, 0.24, Vec3::ZERO, |p| p.tune = [0.56, 0.30, 0.5, 0.5]);
    c.done()
}

/// Хохлач: танцор в перьях, хвост веером, хохол короной.
fn dancer() -> Genome {
    let mut c = body(
        &[[0.42, 1.66, 0.042, 0.046], [0.34, 1.60, 0.048, 0.054], [0.28, 1.48, 0.038, 0.044], [0.28, 1.34, 0.038, 0.045], [0.27, 1.20, 0.052, 0.062], [0.18, 1.08, 0.088, 0.102], [0.03, 1.01, 0.116, 0.126],
          [-0.13, 1.00, 0.108, 0.114], [-0.27, 1.03, 0.068, 0.068], [-0.38, 1.08, 0.036, 0.033]],
        6, 7, 0.45, Cover::Fur, Pattern::Plain,
        [[10, 140, 160], [255, 212, 76], [242, 58, 84], [62, 30, 132]],
        |h| (h.grain, h.gloss) = (0.020, 0.4),
    );
    c.leg(29, 7.0, v(0.95, -0.28, 0.0), |l| (l.thick, l.thin, l.foot, l.meta, l.straight, l.reach.z, l.claw) = (0.080, 0.0175, 0.145, 0.42, 0.84, 0.045, 0.28));
    c.part(12, 0, 0.0, FRONT, 0.115, v(0.0, -0.14, 1.0), |_| {});
    c.part(0, 0, 0.42, v(0.95, 0.25, 0.0), 0.021, v(0.90, 0.05, 0.42), |p| p.tint = [255, 240, 120]);
    c.part(67, 0, 0.8, Vec3::Y, 0.34, v(0.0, 0.86, -0.5), |p| p.tune = [0.78, 0.95, 0.5, 0.5]);
    c.part(55, 0, 8.8, Vec3::NEG_Z, 0.80, v(0.0, 0.55, -0.84), |p| p.tune = [0.62, 0.7, 0.5, 0.5]);
    c.leg(59, 5.4, v(0.92, 0.34, 0.0), |l| (l.thick, l.thin, l.foot, l.reach) = (0.042, 0.016, 0.25, v(0.40, 0.13, 0.05)));
    c.done()
}

/// Плескун: гладкий увалень у самой воды, рот до ушей с усами, ласты и хвост лопастью.
fn splasher() -> Genome {
    let mut c = body(
        &[[0.66, 0.475, 0.115, 0.098], [0.54, 0.465, 0.138, 0.120], [0.38, 0.410, 0.150, 0.144], [0.16, 0.375, 0.172, 0.166], [-0.08, 0.355, 0.172, 0.162], [-0.32, 0.325, 0.142, 0.136], [-0.54, 0.300, 0.098, 0.102],
          [-0.76, 0.300, 0.062, 0.076], [-0.98, 0.285, 0.040, 0.054], [-1.16, 0.300, 0.030, 0.036]],
        3, 5, 0.8, Cover::Skin, Pattern::Spots,
        [[34, 88, 114], [255, 224, 200], [84, 190, 186], [12, 34, 56]],
        |h| (h.grain, h.scale, h.contrast, h.gloss) = (0.010, 0.15, 0.80, 0.95),
    );
    c.leg(26, 2.7, v(0.95, -0.25, 0.0), |l| (l.end, l.thick, l.thin, l.foot, l.toes, l.claw, l.reach, l.straight, l.bend) = (End::Web, 0.066, 0.036, 0.200, 5, 0.05, v(0.12, 0.0, 0.06), 0.84, PI * 0.70));
    c.leg(25, 5.1, v(0.95, -0.20, 0.0), |l| (l.end, l.thick, l.thin, l.foot, l.toes, l.claw, l.reach, l.straight, l.bend) = (End::Web, 0.068, 0.036, 0.200, 5, 0.05, v(0.12, 0.0, 0.02), 0.82, PI * 0.30));
    let m = c.part(10, 0, 0.0, FRONT, 0.33, v(0.0, 0.0, 1.0), |p| p.tune = [0.02, 0.80, 0.24, 0.0]);
    c.part(6, m, 0.40, v(0.78, 0.62, 0.0), 0.040, v(0.80, 0.26, 0.54), |_| {});
    c.part(14, m, 0.86, v(0.92, 0.10, 0.0), 0.19, v(0.90, -0.05, -0.10), |p| p.tune = [0.35, 0.0, 0.5, 0.5]);
    c.part(43, 0, 4.0, Vec3::Y, 0.28, v(0.0, 0.72, -0.69), |_| {});
    c.part(58, 0, 8.8, Vec3::NEG_Z, 0.42, Vec3::ZERO, |_| {});
    c.done()
}

/// Детёныш: тот же зверь вполроста, но голова и глаза крупнее, морда короче, тело круглее, лапы толще, клыков и шипов нет.
fn young(g: &Genome, k: f32) -> Genome {
    let mut g = g.clone();
    // оружие ещё не выросло, остаются одни пеньки на темени и боках
    for i in (0..g.pieces.len()).rev() {
        let p = g.pieces[i];
        let armed = match p.design().family {
            Family::Horn { .. } => p.look != 46 || p.on > 0 && p.u > 0.5,
            Family::Row { kind } => kind == 0,
            _ => false,
        };
        if armed {
            g = g.without(i);
        }
    }
    let (chest, hip) = (g.chest as usize, g.hip as usize);
    let old: Vec<Vec2> = g.nodes.iter().map(|n| n.at).collect();
    let low = if g.pieces.iter().filter(|p| p.is_leg()).count() > 1 { 0.93 } else { 0.84 };
    // ниже на ногах и короче: шея, туловище и хвост ужимаются каждый по-своему
    for (i, n) in g.nodes.iter_mut().enumerate() {
        n.at *= k * if i == hip { low } else { 1.0 };
        let head = 1.0 + 0.62 * (1.0 - i as f32 / chest as f32).max(0.0).powf(0.7);
        n.half_w *= k * 1.14 * head;
        n.half_h *= k * 1.10 * head;
    }
    for i in (0..hip).rev() {
        let by = if i < chest { 0.74 } else { 0.86 };
        g.nodes[i].at = g.nodes[i + 1].at + (old[i] - old[i + 1]) * k * by;
    }
    for i in hip + 1..g.nodes.len() {
        g.nodes[i].at = g.nodes[i - 1].at + (old[i] - old[i - 1]) * k * 0.72;
    }
    let skull = g.nodes[0].radius();
    for p in &mut g.pieces {
        let d = p.design().family;
        if let Some(l) = &mut p.limb {
            l.reach *= k * if l.wing() { 0.7 } else { 1.0 };
            l.thick *= k * 1.18;
            l.thin *= k * 1.45;
            l.foot *= k * if l.wing() { 0.7 } else { 1.25 };
            l.claw *= 0.5;
            continue;
        }
        p.size *= k * match d {
            Family::Jaws { .. } => 1.50,
            Family::Eye { .. } => 1.70,
            Family::Ear { .. } => 1.20,
            Family::Beak { .. } => 1.10,
            Family::Horn { .. } => 0.45,
            Family::Fan { kind: 0 | 1 | 3 | 4 } => 0.60,
            Family::Row { .. } => 0.7,
            _ => 1.0,
        };
        match d {
            // шипы на панцире ещё не прорезались
            Family::Shell { bands: false, .. } => p.look = 53,
            Family::Jaws { .. } => {
                // у малышей одна морда на всех: короткая, тупая, затылком глубоко в голове, рот закрыт и без зубов
                p.tune = [0.15, if p.look == 10 { p.tune[1].max(0.7) } else { 0.30 }, 0.23, 0.0];
                p.look = 10;
                p.size = p.size.min(2.6 * skull).max(0.12);
            }
            Family::Eye { pupil, .. } => {
                // глаза круглые и без суровых бровей, сидят у самого лба
                p.look = if pupil == Pupil::Round { p.look } else { 0 };
                p.tint = p.tint.map(|c| (c as f32 * 0.78) as u8);
                (p.tune[0], p.tune[2]) = (p.tune[0].max(0.75), 0.2);
                p.u = if p.on > 0 { 0.44 } else { p.u };
            }
            Family::Beak { .. } => p.tune[0] *= 0.45,
            _ => {}
        }
    }
    let h = &mut g.hide;
    let pale = |a: [u8; 3], b: [u8; 3], t: f32| std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8);
    const MILK: [u8; 3] = [250, 240, 222];
    h.back = pale(h.back, MILK, 0.26);
    h.accent = pale(h.accent, MILK, 0.24);
    h.mark = pale(h.mark, h.back, 0.28);
    h.contrast *= 0.75;
    h.scale *= 0.62;
    // пух: на вид гуще взрослой шерсти
    h.grain = if h.cover == Cover::Fur { (h.grain * 0.75).max(0.024) } else { h.grain * 0.7 };
    h.mane *= 0.3;
    g.fix((chest + hip) / 2);
    g
}

/// Во сколько раз детёныш меньше взрослого.
const YOUNG: [f32; SPECIES] = [0.52, 0.50, 0.50, 0.70, 0.52, 0.48, 0.52, 0.52];

pub fn species(i: usize) -> &'static Genome {
    static ALL: OnceLock<[Genome; SPECIES]> = OnceLock::new();
    &ALL.get_or_init(|| [sized(burdock(), 0.90), stilt(), sized(boulder(), 0.88), sized(hopper(), 0.95), prowler(), sized(tusker(), 0.93), dancer(), sized(splasher(), 0.92)])[i.min(SPECIES - 1)]
}

pub fn cub(i: usize) -> &'static Genome {
    static ALL: OnceLock<[Genome; SPECIES]> = OnceLock::new();
    &ALL.get_or_init(|| std::array::from_fn(|i| young(species(i), YOUNG[i])))[i.min(SPECIES - 1)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creature::Body;
    use crate::{Creature, Mesh};

    fn all() -> impl Iterator<Item = (String, &'static Genome)> {
        (0..SPECIES).map(|i| (format!("вид {i}"), species(i))).chain((0..SPECIES).map(|i| (format!("детёныш {i}"), cub(i))))
    }

    #[test]
    fn genomes_hold() {
        for (n, g) in all() {
            assert!(g.valid(), "{n} не проходит по пределам");
            let b = g.to_bytes();
            assert_eq!(Genome::from_bytes(&b).as_ref(), Some(g), "{n}: из байтов вышел другой зверь");
            assert!(g.stands(), "{n} без ног");
            assert!(g.pieces.iter().all(|p| p.twin == (p.dir.x.abs() > 1e-3)), "{n}: одна сторона не как другая");
        }
    }

    /// Рога, уши и глаза сидят на коже, а не висят рядом, и тело в сетке одно целое.
    #[test]
    fn nothing_floats() {
        for (n, g) in all() {
            let c = Creature::new(g, 0.014);
            let m = Mesh::surface(&c, 0.014, None, &[], None, crate::mesh::NEVER);
            assert_eq!(m.open_edges(), 0, "{n}: в коже дыра");
            assert_eq!(m.pieces(), 1, "{n}: кожа из нескольких кусков {:?}", m.piece_boxes());
            let (l, r) = m.pos.iter().fold((0.0f32, 0.0f32), |a, p| (a.0.min(p.x), a.1.max(p.x)));
            assert!((l + r).abs() < 0.01, "{n}: слева {l}, справа {r}");
            for o in &c.grown {
                if let Body::Limb(x) = &o.body && x.limb.stand {
                    assert!(x.ball.y < 0.25 * x.hip.y, "{n}: стопа не на земле");
                }
            }
        }
    }

    #[test]
    fn cubs_are_smaller_and_harmless() {
        for i in 0..SPECIES {
            let (a, b) = (species(i), cub(i));
            let k = b.length() / a.length();
            assert!((0.30..0.85).contains(&k), "{i}: детёныш {k:.2} взрослого");
            assert!(b.pieces.iter().all(|p| !matches!(p.design().family, Family::Row { kind: 0 })), "{i}: у детёныша шипы");
        }
    }
}
