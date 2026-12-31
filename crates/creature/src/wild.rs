//! Ещё пять готовых зверей, непохожих на первых трёх, и «Случайный», который берёт за основу любого из восьми.
//! Собраны теми же деталями и по тем же правилам, что и руками с полки.
use crate::creature::Creature;
use crate::genome::{Genome, Node};
use crate::plan::*;
use crate::surprise::Dice;
use crate::zoo;
use glam::{Vec2, Vec3};
use std::sync::OnceLock;

pub(crate) struct Clay(pub(crate) Genome);

impl Clay {
    /// Позвонки от головы к хвосту: вперёд, вверх, полуширина, полувысота.
    pub(crate) fn new(nodes: &[[f32; 4]], chest: u8, hip: u8, tone: f32, cover: Cover, colors: usize, pattern: Pattern) -> Clay {
        let c = zoo::PALETTES[colors];
        let nodes = nodes.iter().map(|n| Node { at: Vec2::new(n[0], n[1]), half_w: n[2], half_h: n[3], sag: 0.0 }).collect();
        let hide = Hide {
            cover, back: c[0], belly: c[1], accent: c[2], mark: c[3], pattern, scale: 0.18, contrast: 0.85,
            grain: match cover { Cover::Fur => 0.045, Cover::Scales => 0.020, Cover::Skin => 0.012 }, gloss: 0.45, mane: 0.0,
        };
        Clay(Genome { nodes, chest, hip, tone, pieces: vec![], hide })
    }

    /// Деталь с полки на своё место. `k`: во сколько раз больше обычной. Возвращает, на что сажать следующие.
    pub(crate) fn put(&mut self, look: u8, on: usize, u: f32, dir: Vec3, k: f32) -> usize {
        self.with(look, on, u, dir, k, |_| {})
    }

    pub(crate) fn with(&mut self, look: u8, on: usize, u: f32, dir: Vec3, k: f32, f: impl FnOnce(&mut Piece)) -> usize {
        let dir = dir.normalize();
        let size = self.0.natural_size(look, on as u8, u) * k;
        let mut p = Piece { on: on as u8, u, dir, size, twin: dir.x.abs() > 1e-3, ..Piece::new(look) };
        f(&mut p);
        self.0 = self.0.with_piece_up(p, self.0.nodes.len() / 2, 2.4);
        self.0.pieces.len()
    }

    /// Поворачивает последнюю деталь вдоль `axis`.
    pub(crate) fn aim(&mut self, axis: Vec3) {
        let c = Creature::new(&self.0, 0.02);
        let i = self.0.pieces.len() - 1;
        self.0.pieces[i].lean = c.lean_for(&self.0.pieces[i], c.grown[i].seat.n, axis.normalize());
    }

    fn limbs(&mut self, i: usize, f: impl FnOnce(&mut Limb)) {
        if let Some(l) = &mut self.0.pieces[i - 1].limb {
            f(l);
        }
    }

    pub(crate) fn done(mut self) -> Genome {
        self.0.fix(self.0.nodes.len() / 2);
        self.0
    }
}

const FRONT: Vec3 = Vec3::Z;

/// Многоног: плоский, восемь тонких ног, клешни, глаза на стеблях, жало.
fn scuttler() -> Genome {
    let mut c = Clay::new(
        &[[0.40, 0.30, 0.10, 0.075], [0.28, 0.31, 0.19, 0.12], [0.12, 0.32, 0.23, 0.14], [-0.05, 0.33, 0.21, 0.13], [-0.22, 0.35, 0.16, 0.12],
          [-0.38, 0.42, 0.09, 0.085], [-0.52, 0.55, 0.075, 0.072], [-0.60, 0.72, 0.066, 0.064], [-0.58, 0.90, 0.056, 0.054], [-0.48, 1.03, 0.044, 0.042]],
        2, 4, 0.2, Cover::Scales, 4, Pattern::Stripes,
    );
    for (u, z) in [(1.2, 0.34), (2.0, 0.12), (2.8, -0.10), (3.6, -0.32)] {
        let i = c.put(30, 0, u, Vec3::new(0.95, 0.10, 0.0), 1.0);
        c.limbs(i, |l| {
            l.reach.x = 0.40;
            l.reach.z = z;
            l.thick *= 0.9;
        });
    }
    c.0 = c.0.lifted(-0.16);
    c.put(12, 0, 0.0, FRONT, 1.1);
    c.put(4, 0, 0.7, Vec3::new(0.45, 0.9, 0.0), 1.1);
    let i = c.put(32, 0, 0.8, Vec3::new(0.9, -0.1, 0.0), 1.0);
    c.limbs(i, |l| {
        l.reach = Vec3::new(0.12, -0.02, 0.36);
        l.foot *= 1.5;
        l.thin *= 1.3;
    });
    c.put(45, 0, 9.0, Vec3::NEG_Z, 1.2);
    c.put(40, 0, 6.0, Vec3::Y, 0.6);
    c.done()
}

/// Толстокожий: бочка на столбах, хобот, уши веером, бивни.
fn bulk() -> Genome {
    let mut c = Clay::new(
        &[[1.02, 1.42, 0.20, 0.23], [0.84, 1.43, 0.25, 0.29], [0.62, 1.38, 0.24, 0.29], [0.36, 1.27, 0.30, 0.36], [0.06, 1.21, 0.36, 0.42], [-0.26, 1.20, 0.37, 0.43],
          [-0.58, 1.21, 0.33, 0.38], [-0.84, 1.18, 0.20, 0.24], [-1.02, 1.02, 0.06, 0.07], [-1.10, 0.82, 0.035, 0.035], [-1.13, 0.62, 0.032, 0.032]],
        3, 6, 0.65, Cover::Skin, 7, Pattern::Plain,
    );
    for (u, down) in [(3.3, -0.70), (6.0, -0.62)] {
        let i = c.put(28, 0, u, Vec3::new(0.75, down, 0.0), 1.0);
        c.limbs(i, |l| {
            l.reach.z = 0.0;
            l.thick *= 0.66;
            l.thin *= 0.85;
        });
    }
    // первая нога подняла лежачее тело, как и в редакторе; ставим его обратно
    c.0 = c.0.lifted(-0.98);
    c.put(14, 0, 0.0, FRONT, 0.95);
    c.aim(Vec3::new(0.0, -0.55, 0.83));
    c.with(0, 0, 0.55, Vec3::new(0.92, 0.30, 0.0), 0.62, |p| p.tint = [120, 190, 240]);
    c.put(19, 0, 1.6, Vec3::new(0.93, 0.36, 0.0), 1.5);
    c.aim(Vec3::new(0.90, 0.10, -0.55));
    c.put(21, 0, 0.35, Vec3::new(0.66, -0.75, 0.0), 0.62);
    c.aim(Vec3::new(0.28, -0.45, 0.85));
    c.done()
}

/// Бегун: две птичьи ноги, шея дугой, клюв, хвост и крылья из плавников.
fn racer() -> Genome {
    let mut c = Clay::new(
        &[[0.62, 1.86, 0.082, 0.090], [0.54, 1.78, 0.078, 0.088], [0.47, 1.62, 0.052, 0.058], [0.44, 1.44, 0.050, 0.056], [0.42, 1.27, 0.062, 0.070], [0.32, 1.12, 0.115, 0.130],
          [0.12, 1.04, 0.185, 0.200], [-0.12, 1.03, 0.200, 0.205], [-0.34, 1.07, 0.150, 0.150], [-0.52, 1.13, 0.080, 0.075], [-0.66, 1.18, 0.040, 0.036]],
        5, 7, 0.45, Cover::Fur, 6, Pattern::Spots,
    );
    c.0.hide.mane = 0.05;
    let i = c.put(29, 0, 6.9, Vec3::new(0.95, -0.35, 0.0), 1.0);
    c.limbs(i, |l| {
        l.reach.z = 0.10;
        l.thick *= 0.72;
        l.foot *= 1.1;
    });
    c.0 = c.0.lifted(-0.36);
    c.put(12, 0, 0.0, FRONT, 1.25);
    c.with(0, 0, 0.45, Vec3::new(0.95, 0.25, 0.0), 1.25, |p| p.tint = [240, 150, 30]);
    c.put(43, 0, 9.6, Vec3::Y, 2.2);
    c.aim(Vec3::new(0.0, 0.62, -0.78));
    c.put(43, 0, 6.2, Vec3::new(0.93, 0.36, 0.0), 1.7);
    c.aim(Vec3::new(0.40, 0.28, -0.88));
    c.put(17, 0, 0.6, Vec3::new(0.40, 0.92, 0.0), 0.75);
    c.aim(Vec3::new(0.25, 0.75, -0.60));
    c.done()
}

/// Прыгун: сел на задние лапы, рот до ушей, глаза на макушке, хвоста нет.
fn hopper() -> Genome {
    let mut c = Clay::new(
        &[[0.44, 0.52, 0.17, 0.115], [0.30, 0.55, 0.235, 0.165], [0.12, 0.54, 0.265, 0.205], [-0.07, 0.50, 0.255, 0.205], [-0.25, 0.44, 0.205, 0.165], [-0.40, 0.38, 0.11, 0.09]],
        2, 4, 0.75, Cover::Skin, 5, Pattern::Spots,
    );
    c.0.hide.gloss = 0.9;
    let i = c.put(26, 0, 1.7, Vec3::new(0.88, -0.45, 0.0), 1.0);
    c.limbs(i, |l| {
        l.reach.x = 0.14;
        l.reach.z = 0.10;
        l.thick *= 0.85;
    });
    let i = c.put(25, 0, 3.8, Vec3::new(0.95, -0.10, 0.0), 1.0);
    c.limbs(i, |l| {
        l.reach.x = 0.20;
        l.reach.z = 0.02;
        l.straight = 0.75;
        l.thick *= 1.25;
        l.foot *= 1.35;
        l.meta = 0.22;
    });
    c.0 = c.0.lifted(-0.41);
    c.with(10, 0, 0.0, FRONT, 1.35, |p| p.tune = [0.0, 1.0, 0.45, 0.2]);
    c.with(3, 0, 0.75, Vec3::new(0.62, 0.80, 0.0), 1.25, |p| p.tint = [250, 206, 40]);
    c.put(42, 0, 2.6, Vec3::Y, 0.55);
    c.done()
}

/// Змей: ног нет, тело волной, капюшон и пасть с клыками.
fn creeper() -> Genome {
    let mut c = Clay::new(
        &[[1.02, 0.72, 0.092, 0.080], [0.92, 0.70, 0.100, 0.088], [0.80, 0.60, 0.105, 0.080], [0.68, 0.44, 0.110, 0.088], [0.54, 0.27, 0.115, 0.100], [0.34, 0.14, 0.125, 0.115], [0.08, 0.12, 0.135, 0.120],
          [-0.20, 0.13, 0.135, 0.122], [-0.50, 0.12, 0.125, 0.112], [-0.80, 0.11, 0.105, 0.096], [-1.10, 0.09, 0.080, 0.074], [-1.38, 0.08, 0.055, 0.050], [-1.62, 0.12, 0.030, 0.028]],
        3, 9, 0.35, Cover::Scales, 1, Pattern::Net,
    );
    c.put(11, 0, 0.0, FRONT, 0.95);
    c.with(1, 1, 0.42, Vec3::new(0.88, 0.50, 0.0), 1.1, |p| p.tint = [235, 70, 50]);
    c.put(43, 0, 2.2, Vec3::new(0.97, 0.10, 0.0), 1.0);
    c.aim(Vec3::new(0.86, 0.10, -0.50));
    c.put(41, 0, 6.5, Vec3::Y, 0.75);
    c.put(24, 0, 0.9, Vec3::new(0.5, 0.85, 0.0), 0.8);
    c.done()
}

/// Птеродактиль: короткое тело на птичьих ногах, длинный клюв, гребень на затылке и крылья из рук.
fn make_flyer() -> Genome {
    let mut c = Clay::new(
        &[[0.62, 1.16, 0.050, 0.056], [0.54, 1.08, 0.054, 0.064], [0.44, 0.97, 0.060, 0.074], [0.32, 0.87, 0.086, 0.104], [0.15, 0.80, 0.138, 0.152], [-0.04, 0.75, 0.132, 0.142],
          [-0.22, 0.70, 0.104, 0.112], [-0.37, 0.67, 0.056, 0.060], [-0.50, 0.65, 0.026, 0.028]],
        4, 6, 0.55, Cover::Fur, 3, Pattern::Stripes,
    );
    c.0.hide.back = [92, 74, 66];
    c.0.hide.belly = [232, 214, 186];
    c.0.hide.accent = [226, 96, 48];
    c.0.hide.mark = [38, 28, 32];
    c.0.hide.grain = 0.014;
    c.0.hide.mane = 0.0;
    c.put(13, 0, 0.0, FRONT, 1.35);
    c.with(0, 0, 0.45, Vec3::new(0.95, 0.25, 0.0), 1.1, |p| p.tint = [240, 176, 40]);
    c.put(20, 0, 0.35, Vec3::Y, 1.2);
    c.aim(Vec3::new(0.0, 0.50, -0.86));
    c.put(47, 0, 3.75, Vec3::new(0.90, 0.42, 0.0), 1.0);
    let i = c.put(29, 0, 5.7, Vec3::new(0.95, -0.25, 0.0), 1.0);
    c.limbs(i, |l| {
        l.reach.x = 0.05;
        l.reach.z = 0.16;
        // у низкого зверя длинная плюсна загоняла бы щиколотку под самое бедро
        l.meta = 0.28;
        l.straight = 0.88;
        l.thick *= 0.9;
    });
    c.done()
}

/// Жар-птица: крылья и хвост из перьев, хохолок.
fn firebird() -> Genome {
    let mut c = Clay::new(
        &[[0.50, 1.24, 0.062, 0.066], [0.42, 1.18, 0.070, 0.078], [0.33, 1.06, 0.062, 0.070], [0.25, 0.94, 0.080, 0.092], [0.12, 0.84, 0.130, 0.142], [-0.06, 0.78, 0.138, 0.146],
          [-0.23, 0.75, 0.108, 0.112], [-0.37, 0.75, 0.062, 0.060], [-0.48, 0.77, 0.034, 0.030]],
        4, 6, 0.50, Cover::Fur, 0, Pattern::Plain,
    );
    c.0.hide.back = [168, 40, 34];
    c.0.hide.belly = [246, 206, 120];
    c.0.hide.accent = [238, 116, 30];
    c.0.hide.mark = [92, 20, 44];
    c.0.hide.grain = 0.018;
    c.put(12, 0, 0.0, FRONT, 1.15);
    c.aim(Vec3::new(0.0, -0.12, 1.0));
    c.with(0, 0, 0.40, Vec3::new(0.95, 0.25, 0.0), 1.1, |p| p.tint = [250, 214, 70]);
    c.put(52, 0, 0.75, Vec3::Y, 1.0);
    c.put(59, 0, 3.95, Vec3::new(0.88, 0.46, 0.0), 1.0);
    c.put(55, 0, 7.8, Vec3::NEG_Z, 1.0);
    let i = c.put(29, 0, 5.6, Vec3::new(0.95, -0.25, 0.0), 1.0);
    c.limbs(i, |l| {
        l.reach.x = 0.05;
        l.reach.z = 0.12;
        l.meta = 0.30;
        l.thick *= 0.9;
    });
    c.done()
}

/// Грива: большой зверь на мягких лапах, вокруг шеи львиная грива, на хвосте кисточка.
fn maned() -> Genome {
    let mut c = Clay::new(
        &[[0.86, 1.10, 0.130, 0.140], [0.70, 1.10, 0.165, 0.180], [0.52, 1.04, 0.175, 0.205], [0.28, 0.96, 0.200, 0.250], [0.02, 0.92, 0.185, 0.225], [-0.26, 0.92, 0.165, 0.190],
          [-0.50, 0.94, 0.160, 0.185], [-0.68, 0.94, 0.080, 0.090], [-0.90, 0.88, 0.042, 0.044], [-1.14, 0.74, 0.034, 0.035], [-1.36, 0.64, 0.030, 0.030]],
        3, 6, 0.60, Cover::Fur, 0, Pattern::Plain,
    );
    c.0.hide.back = [186, 138, 78];
    c.0.hide.belly = [236, 214, 172];
    c.0.hide.accent = [138, 74, 34];
    c.0.hide.mark = [52, 28, 20];
    c.0.hide.grain = 0.022;
    for (u, z) in [(3.0, 0.02), (6.0, -0.02)] {
        let i = c.put(if u < 4.0 { 26 } else { 25 }, 0, u, Vec3::new(0.80, -0.62, 0.0), 1.0);
        c.limbs(i, |l| l.reach.z = z);
    }
    c.0 = c.0.lifted(-0.55);
    let head = c.put(7, 0, 0.0, FRONT, 1.05);
    c.aim(Vec3::new(0.0, -0.18, 1.0));
    c.with(5, head, 0.42, Vec3::new(0.80, 0.55, 0.0), 1.0, |p| p.tint = [230, 170, 50]);
    c.put(16, 0, 0.55, Vec3::new(0.62, 0.78, 0.0), 0.9);
    c.put(50, 0, 1.75, Vec3::Y, 0.95);
    c.put(57, 0, 9.9, Vec3::NEG_Z, 1.4);
    c.done()
}

/// Панцирник: низкий, под куполом из щитков, с китовым хвостом.
fn shelled() -> Genome {
    let mut c = Clay::new(
        &[[0.96, 0.74, 0.090, 0.092], [0.82, 0.70, 0.105, 0.105], [0.66, 0.62, 0.095, 0.100], [0.48, 0.56, 0.190, 0.170], [0.22, 0.56, 0.330, 0.240], [-0.08, 0.56, 0.370, 0.260],
          [-0.38, 0.55, 0.310, 0.225], [-0.62, 0.52, 0.170, 0.140], [-0.82, 0.48, 0.080, 0.070], [-1.02, 0.46, 0.055, 0.048]],
        4, 6, 0.45, Cover::Scales, 7, Pattern::Net,
    );
    c.0.hide.back = [84, 118, 72];
    c.0.hide.belly = [226, 206, 150];
    c.0.hide.accent = [168, 110, 48];
    c.0.hide.mark = [44, 34, 28];
    for u in [3.9, 6.2] {
        let i = c.put(28, 0, u, Vec3::new(0.86, -0.50, 0.0), 1.0);
        c.limbs(i, |l| {
            l.reach.x = 0.10;
            l.thick *= 0.50;
            l.thin *= 0.75;
        });
    }
    c.0 = c.0.lifted(-0.34);
    c.put(12, 0, 0.0, FRONT, 0.95);
    c.aim(Vec3::new(0.0, -0.10, 1.0));
    c.with(1, 0, 0.45, Vec3::new(0.93, 0.32, 0.0), 1.0, |p| p.tint = [240, 180, 50]);
    c.with(53, 0, 5.0, Vec3::Y, 1.0, |p| p.tune = [0.62, 0.52, 0.5, 0.5]);
    c.put(58, 0, 8.9, Vec3::NEG_Z, 2.0);
    c.done()
}

/// Звери из перьев, грив и панцирей.
pub fn dressed() -> &'static [Genome; 3] {
    static ALL: OnceLock<[Genome; 3]> = OnceLock::new();
    ALL.get_or_init(|| [firebird(), maned(), shelled()])
}

pub fn flyer() -> &'static Genome {
    static ONE: OnceLock<Genome> = OnceLock::new();
    ONE.get_or_init(make_flyer)
}

pub fn more() -> &'static [Genome; 5] {
    static ALL: OnceLock<[Genome; 5]> = OnceLock::new();
    ALL.get_or_init(|| [scuttler(), bulk(), racer(), hopper(), creeper()])
}

impl Genome {
    /// Любой из восьми, но другой: пропорции, части и окрас шевелятся вокруг удачных.
    pub fn wild(seed: u64) -> Genome {
        let mut d = Dice::new(seed ^ 0x0057_0E);
        let kind = d.pick(8);
        if kind < 3 {
            return Genome::surprise(seed);
        }
        let mut g = more()[kind - 3].clone();
        let v = |d: &mut Dice, by: f32| d.range(1.0 - by, 1.0 + by);
        let (fat, tail, neck) = (v(&mut d, 0.18), v(&mut d, 0.25), v(&mut d, 0.15));
        let (chest, hip) = (g.chest as usize, g.hip as usize);
        let old: Vec<Vec2> = g.nodes.iter().map(|n| n.at).collect();
        for i in (0..chest).rev() {
            g.nodes[i].at = g.nodes[i + 1].at + (old[i] - old[i + 1]) * neck;
        }
        for i in hip + 1..g.nodes.len() {
            g.nodes[i].at = g.nodes[i - 1].at + (old[i] - old[i - 1]) * tail;
        }
        for n in &mut g.nodes {
            n.half_w *= fat;
            n.half_h *= fat;
        }
        g.tone = (g.tone + d.range(-0.2, 0.3)).clamp(0.0, 1.0);
        for p in &mut g.pieces {
            if let Some(l) = &mut p.limb {
                l.thick *= fat.sqrt() * d.range(0.9, 1.15);
                l.foot *= d.range(0.9, 1.2);
            } else {
                p.size *= d.range(0.85, 1.25);
                p.tune.iter_mut().for_each(|t| *t = (*t + d.range(-0.22, 0.22)).clamp(0.0, 1.0));
            }
        }
        // рога или шипы достаются не каждому
        if d.pick(3) == 0 {
            let k = d.range(0.8, 1.6);
            g = Clay(g).also(20 + d.pick(4) as u8, 0.9, Vec3::new(0.5, 0.86, 0.0), k);
        }
        let c = zoo::PALETTES[d.pick(zoo::PALETTES.len())];
        let k = &mut g.hide;
        [k.back, k.belly, k.accent, k.mark] = c;
        k.pattern = [Pattern::Stripes, Pattern::Spots, Pattern::Net, Pattern::Plain][d.pick(4)];
        k.scale *= d.range(0.7, 1.4);
        if d.pick(2) == 0 {
            k.cover = [Cover::Fur, Cover::Scales, Cover::Skin][d.pick(3)];
        }
        k.grain = match k.cover {
            Cover::Fur => d.range(0.025, 0.06),
            Cover::Scales => d.range(0.014, 0.028),
            Cover::Skin => 0.012,
        };
        g.fix((chest + hip) / 2);
        g
    }
}

impl Clay {
    fn also(mut self, look: u8, u: f32, dir: Vec3, k: f32) -> Genome {
        self.put(look, 0, u, dir, k);
        self.0
    }
}
