//! Стыки: сустав не разрезан, отдельная часть закрывает всё, что за неё держится, ноги не срастаются.
use creature::creature::{Body, flip};
use creature::glam::Vec3;
use creature::mesh::{Cling, NEVER, cell_for};
use creature::rig::{LIMB, LOOSE, PER_LIMB};
use creature::stick::Joint;
use creature::surprise::Dice;
use creature::{Creature, Genome, Mesh, zoo};
use rayon::prelude::*;

fn jointed(mut g: Genome, count: usize) -> Genome {
    for i in 0..g.pieces.len() {
        g = Creature::new(&g, 0.03).jointed(&g, i, count);
    }
    g
}

/// Внутри колена и щиколотки сплошное мясо: щель сложенной ноги начинается дальше от сустава.
#[test]
fn joints_are_not_cut() {
    let all = zoo::all().iter().cloned().chain((0..60).map(Genome::surprise)).chain((0..40).map(Genome::wild)).chain((0..30).map(|i| jointed(Genome::wild(i), 2 + i as usize % 2)));
    for g in all {
        let c = Creature::new(&g, 0.012);
        for s in &c.solids {
            let Body::Limb(r) = &c.grown[s.piece].body else { continue };
            for p in [r.knee, r.ankle].iter().chain(r.middle()).copied() {
                let p = flip(p, s.flip);
                let d = c.field(p, &c.near(p, 0.02, 0.012));
                assert!(d < -0.35 * r.limb.thin, "сустав разрезан: поле {d:.4} при толщине {:.3}, {:?}", r.limb.thin, r.limb);
            }
        }
    }
}

/// Пока часть меняют, тело прячет всё, что держится за её кости. Там, где спрятано, должна лежать кожа самой части.
#[test]
fn a_shell_covers_what_the_body_hides() {
    for g in zoo::all().iter().cloned().chain([7, 11, 33].map(Genome::surprise)).chain([jointed(zoo::strider(), 2), jointed(zoo::fluff(), 3)]) {
        let cell = cell_for(g.length(), false);
        let c = Creature::new(&g, cell);
        let m = Mesh::build(&c, cell, false);
        for i in 0..g.pieces.len() {
            let shell = Mesh::parts(&c, cell, &|k| k == i, Cling::Sewn, NEVER);
            for s in c.solids.iter().filter(|s| s.piece == i) {
                let bare = m.pos.par_iter().zip(&m.skin).step_by(7).filter(|(_, k)| c.share(s, &k.bind) > 0.06).filter(|(p, _)| !shell.pos.iter().any(|q| q.distance_squared(**p) < (2.0 * cell).powi(2))).count();
                assert!(bare == 0, "часть {i} (облик {}) не закрыла {bare} точек", g.pieces[i].look);
            }
        }
    }
}

/// Ноги, поставленные крест-накрест, не срастаются вдали от корней: на ходу кожа между ними тянулась бы треугольниками.
#[test]
fn crossed_legs_stay_apart() {
    let bad: usize = (0..60u64)
        .into_par_iter()
        .map(|seed| {
            let mut d = Dice::new(seed + 900);
            let mut g = zoo::all()[d.pick(3)].clone();
            for i in 0..g.pieces.len() {
                let c = Creature::new(&g, 0.03);
                let Body::Limb(r) = &c.grown[i].body else { continue };
                let (j, from) = [(Joint::Knee, r.knee), (Joint::Foot, r.ball)][d.pick(2)];
                g = c.bend(&g, i, j, from + Vec3::new(d.range(-0.35, 0.05), d.range(-0.2, 0.2), d.range(-0.3, 0.3)));
            }
            let cell = cell_for(g.length(), true);
            let m = Mesh::build(&Creature::new(&g, cell), cell, true);
            let limb = |i: u32| {
                let b = &m.skin[i as usize].bind;
                (0..4).find(|k| b.share[*k] > 0.9 && (LIMB..LOOSE).contains(&(b.bone[*k] as usize))).map(|k| (b.bone[k] as usize - LIMB) / PER_LIMB)
            };
            let n = m.index.chunks(3).filter(|t| { let l: Vec<_> = t.iter().filter_map(|i| limb(*i)).collect(); l.iter().any(|a| *a != l[0]) }).count();
            usize::from(n > 0)
        })
        .sum();
    assert!(bad <= 3, "срослись у {bad} из 60");
}

/// Соседние точки кожи на ноге держатся почти за одни и те же кости. Где доли прыгают, на сгибе вырастает клин.
#[test]
fn skin_passes_from_bone_to_bone_smoothly() {
    let thick = |k: f32| {
        // толстая и короткая нога: оба сустава влияют на всю голень
        let mut g = zoo::strider();
        g.pieces.iter_mut().filter_map(|p| p.limb.as_mut()).for_each(|l| (l.thick, l.thin, l.foot) = (l.thick * k, l.thin * k * 1.8, l.foot * k));
        g
    };
    let all: Vec<Genome> = zoo::all().iter().cloned().chain([1.3, 1.8, 2.4].map(thick)).chain((0..24).map(Genome::wild)).chain((0..12).map(|i| jointed(Genome::wild(i), 2 + i as usize % 2))).collect();
    let worst: Vec<(usize, usize, usize)> = all.par_iter().enumerate().map(|(n, g)| {
        let cell = cell_for(g.length(), true);
        let c = Creature::new(g, cell);
        let m = Mesh::build(&c, cell, true);
        let (mut bad, mut seen) = (0, 0);
        for t in m.index.chunks(3) {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                let (a, b) = (&m.skin[a as usize], &m.skin[b as usize]);
                if a.owner.part == 0 || a.owner.part != b.owner.part || a.owner.flip != b.owner.flip || g.pieces[a.owner.part as usize - 1].limb.is_none() { continue; }
                let mut much = [0.0f32; 256];
                (0..4).for_each(|i| { much[a.bind.bone[i] as usize] += a.bind.share[i]; much[b.bind.bone[i] as usize] -= b.bind.share[i]; });
                seen += 1;
                bad += usize::from(much.iter().map(|v| v.abs()).sum::<f32>() > 0.7);
            }
        }
        (n, bad, seen)
    }).collect();
    let bad: usize = worst.iter().map(|w| w.1).sum();
    assert!(bad * 400 < worst.iter().map(|w| w.2).sum(), "доли прыгают на {bad} рёбрах");
}
