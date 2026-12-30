use creature::glam::{Vec2, Vec3};
use creature::{Flesh, Genome, Mesh, mesh::cell_for, surprise::Dice};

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

fn check(g: &Genome, draft: bool, what: &str) {
    let cell = cell_for(g.length(), draft);
    let m = Mesh::build(&Flesh::new(g, cell), cell);
    assert!(m.pos.len() > 200, "{what}: пустая сетка");
    assert_eq!(m.open_edges(), 0, "{what}: дыры");
    assert_eq!(m.pieces(), 1, "{what}: тело распалось на куски");
    assert!(m.pos.iter().chain(&m.normal).all(|v| v.is_finite()), "{what}: не числа");
    assert!(m.volume() > 0.0, "{what}: вывернуто наизнанку");
    let low = m.pos.iter().map(|p| p.y).fold(f32::MAX, f32::min);
    assert!(low > 0.0, "{what}: тело ушло в камень на {low} м");
}

// 500 тел, точные и черновые сетки. Разбито на части, чтобы ядра не простаивали.
fn batch(seeds: std::ops::Range<u64>) {
    for seed in seeds {
        for draft in [false, true] {
            check(&Genome::surprise(seed), draft, &format!("случайное {seed}, черновик {draft}"));
            check(&torture(seed), draft, &format!("измученное {seed}, черновик {draft}"));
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
        let g = torture(seed);
        let f = Flesh::new(&g, 0.012);
        for p in Mesh::build(&f, 0.012).pos.iter().step_by(37) {
            let d = f.field(*p * Vec3::new(-1.0, 1.0, 1.0)) - f.field(*p);
            assert!(d.abs() < 1e-5);
        }
    }
}

#[test]
fn bytes_come_back_the_same() {
    for seed in 0..500 {
        let g = torture(seed);
        let b = g.to_bytes();
        assert!(b.len() < 400, "описание разрослось до {} байт", b.len());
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
    let (long, i) = g.drag(last, g.nodes[last].at + Vec2::new(-0.8, 0.1));
    assert!(long.nodes.len() > g.nodes.len() && i == long.nodes.len() - 1);
    assert!(long.length() > g.length() + 0.5);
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
    let hit = f.hit(Vec3::new(5.0, 1.03, -0.04), Vec3::NEG_X).expect("бок на месте");
    assert!((hit.node - 6.45).abs() < 0.3 && hit.up.abs() < 0.3 && hit.normal.x > 0.8, "{hit:?}");
    let top = f.hit(Vec3::new(0.0, 5.0, -0.04), Vec3::NEG_Y).expect("спина на месте");
    assert!(top.up > 0.9 && top.normal.y > 0.8, "{top:?}");
    assert!(f.hit(Vec3::new(5.0, 3.5, 0.0), Vec3::NEG_X).is_none());
}
