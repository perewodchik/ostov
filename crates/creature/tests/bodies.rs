use creature::glam::{Vec2, Vec3};
use creature::{Creature, Flesh, Genome, Mesh, mesh::cell_for, plan::Pose, surprise::Dice, zoo};

/// Тело, каким его мог бы сделать очень неаккуратный игрок.
fn torture(seed: u64) -> Genome {
    let mut d = Dice::new(seed ^ 0xA5A5);
    let mut g = Genome::surprise(seed);
    for _ in 0..12 {
        let n = g.nodes.len();
        let i = d.pick(n);
        let at = d.range(0.0, n as f32 - 1.0);
        g = match d.pick(6) {
            0 | 1 => g.drag(i, g.nodes[i].at + Vec2::new(d.range(-0.7, 0.7), d.range(-0.7, 0.7))).0,
            2 => g.pull(at, d.range(-1.0, 1.0), d.range(-0.4, 0.4), d.range(-0.4, 0.4)),
            3 => g.swell(at, d.range(-12.0, 12.0)),
            4 => g.flatten(at, d.range(-12.0, 12.0)),
            _ => g.with_tone(d.range(0.0, 1.0)),
        };
        assert!(g.valid(), "зерно {seed}: лепка вывела тело за пределы: {g:?}");
    }
    g
}

const POSE: Pose = Pose { head_turn: 0.3, tail_sway: 0.45, step: 0.09 };

/// Сплошная кожа одним шагом сетки: без внахлёста голова и пальцы считаются вместе с телом.
fn check(g: &Genome, cell: f32, what: &str) {
    let m = Mesh::surface(&Creature::new(g, POSE, cell), cell, None);
    assert!(m.pos.len() > 200, "{what}: пустая сетка");
    assert_eq!(m.open_edges(), 0, "{what}: дыры");
    assert!(m.pos.iter().chain(&m.normal).all(|v| v.is_finite()), "{what}: не числа");
    assert!(m.volume() > 0.0, "{what}: вывернуто наизнанку");
    let low = m.pos.iter().map(|p| p.y).fold(f32::MAX, f32::min);
    assert!(low > -0.03, "{what}: зверь ушёл в землю на {low} м");
    // тонкое ухо на крупной сетке может порваться, в игре голова строится мельче
    if cell < 0.02 && m.pieces() != 1 {
        let fine = Mesh::surface(&Creature::new(g, POSE, cell * 0.4), cell * 0.4, None);
        assert_eq!(fine.pieces(), 1, "{what}: тело распалось на куски {:?}", fine.piece_boxes());
    }
}

// 500 тел, точные и черновые сетки. Разбито на части, чтобы ядра не простаивали.
fn batch(seeds: std::ops::Range<u64>) {
    for seed in seeds {
        for (g, what) in [(Genome::surprise(seed), "случайное"), (torture(seed), "измученное")] {
            check(&g, cell_for(g.length(), false), &format!("{what} {seed}"));
            check(&g, cell_for(g.length(), true), &format!("{what} {seed}, черновик"));
        }
    }
}

#[test]
fn bodies_have_no_holes_1() {
    batch(0..63);
}
#[test]
fn bodies_have_no_holes_2() {
    batch(63..125);
}
#[test]
fn bodies_have_no_holes_3() {
    batch(125..188);
}
#[test]
fn bodies_have_no_holes_4() {
    batch(188..250);
}

#[test]
fn left_and_right_are_the_same() {
    for seed in 0..20 {
        let mut g = torture(seed);
        // руки в покое держат по-разному, поэтому сверяются тела без рук
        g.limbs.retain(|l| l.end != creature::plan::End::Hand);
        let c = Creature::new(&g, Pose::STILL, 0.012);
        for p in Mesh::surface(&c, 0.02, None).pos.iter().step_by(37) {
            let d = |p: Vec3| c.field(p, &c.near(p, 0.01, 0.012));
            assert!((d(*p * Vec3::new(-1.0, 1.0, 1.0)) - d(*p)).abs() < 2e-3);
        }
    }
}

/// Ноги достают до земли, колено смотрит вперёд, локоть назад, глаза снаружи черепа.
#[test]
fn animals_stand_on_their_feet() {
    let mut all: Vec<Genome> = zoo::all().to_vec();
    all.extend((0..200).map(Genome::surprise));
    for (i, g) in all.iter_mut().enumerate() {
        g.fix(5);
        let c = Creature::new(g, POSE, 0.012);
        for r in &c.rigs {
            if r.limb.end == creature::plan::End::Hand {
                continue;
            }
            assert!(r.ball.y < r.limb.foot && r.ball.y > 0.0, "{i}: стопа на высоте {}", r.ball.y);
            let line = r.hip.lerp(r.ankle, 0.5).z;
            assert!(if r.limb.hind { r.knee.z > line } else { r.knee.z < line }, "{i}: сустав вывернут");
        }
        for e in c.skull.eyes {
            let out = e.c + e.look * e.r * 1.02;
            assert!(c.skull.dist(out) > 0.0, "{i}: глаз закрыт черепом");
            assert!(c.skull.dist(e.c - e.look * e.r) < e.r, "{i}: глаз выпал");
        }
    }
}

#[test]
fn bytes_come_back_the_same() {
    for seed in 0..500 {
        let g = torture(seed);
        let b = g.to_bytes();
        assert!(b.len() < 600, "описание разрослось до {} байт", b.len());
        assert_eq!(Genome::from_bytes(&b).as_ref(), Some(&g), "зерно {seed}");
    }
}

#[test]
fn broken_bytes_never_break_the_game() {
    let good = Genome::starter().to_bytes();
    let mut d = Dice::new(7);
    let mut taken = 0;
    for _ in 0..20_000 {
        let mut b = good.clone();
        for _ in 0..1 + d.pick(6) {
            let i = d.pick(b.len());
            b[i] = d.pick(256) as u8;
        }
        b.truncate(1 + d.pick(good.len() * 2));
        if let Some(g) = Genome::from_bytes(&b) {
            assert!(g.valid());
            taken += 1;
        }
    }
    assert!(taken > 0, "проверка ничего не проверила");
    assert!(Genome::from_bytes(&vec![0; 9000]).is_none());
    assert!(Genome::from_bytes(&[]).is_none());
}

#[test]
fn moving_the_mouse_back_restores_the_body() {
    let g = Genome::starter();
    assert_eq!(g.drag(3, g.nodes[3].at).0, g);
    assert_eq!(g.pull(4.2, 0.9, 0.0, 0.0), g);
    assert_eq!(g.swell(4.0, 0.0), g);
}

#[test]
fn pulling_the_tail_grows_and_eats_vertebrae() {
    let g = Genome::starter();
    let last = g.nodes.len() - 1;
    let (long, i) = g.drag(last, g.nodes[last].at + Vec2::new(-0.6, 0.1));
    assert!(long.nodes.len() > g.nodes.len() && i == long.nodes.len() - 1);
    assert!(long.length() > g.length() + 0.4);
    let (short, i) = g.drag(last, g.nodes[last - 3].at);
    assert!(short.nodes.len() < g.nodes.len() && i == short.nodes.len() - 1);
    let (neck, i) = g.drag(0, g.nodes[0].at + Vec2::new(0.4, 0.6));
    assert!(neck.nodes.len() > g.nodes.len() && i == 0);
    assert_eq!(neck.hip - neck.chest, g.hip - g.chest, "плечи и таз остаются на своих позвонках");
}

#[test]
fn pulling_the_back_moves_the_back_and_not_the_belly() {
    let g = Genome::starter();
    let h = g.pull(5.0, 1.0, 0.1, 0.0);
    let (a, b) = (g.nodes[5], h.nodes[5]);
    assert!(((b.at.y + b.sag + b.half_h) - (a.at.y + a.sag + a.half_h) - 0.1).abs() < 0.01);
    assert!(((b.at.y + b.sag - b.half_h) - (a.at.y + a.sag - a.half_h)).abs() < 0.01);
}

#[test]
fn a_ray_finds_the_skin() {
    let g = Genome::starter();
    let f = Flesh::new(&g, 0.012);
    let hit = f.hit(Vec3::new(5.0, 0.82, 0.10), Vec3::NEG_X).expect("бок на месте");
    assert!((hit.node - 4.0).abs() < 0.3 && hit.up.abs() < 0.3 && hit.normal.x > 0.8, "{hit:?}");
    let top = f.hit(Vec3::new(0.0, 5.0, -0.04), Vec3::NEG_Y).expect("спина на месте");
    assert!(top.up > 0.9 && top.normal.y > 0.8, "{top:?}");
    assert!(f.hit(Vec3::new(5.0, 3.5, 0.0), Vec3::NEG_X).is_none());
}
