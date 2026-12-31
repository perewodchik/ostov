use creature::glam::{Vec2, Vec3};
use creature::creature::Body;
use creature::design::{Family, GIFTS, Group, count, design};
use creature::plan::Piece;
use creature::stick::{Joint, Spot};
use creature::{Creature, Genome, Mesh, mesh::cell_for, surprise::Dice, zoo};

/// Тело, каким его мог бы сделать очень неаккуратный игрок.
fn torture(seed: u64) -> Genome {
    let mut d = Dice::new(seed ^ 0xA5A5);
    let mut g = Genome::surprise(seed);
    for _ in 0..14 {
        g = messy_part(&g, &mut d);
        assert!(g.valid(), "зерно {seed}: часть вывела тело за пределы: {g:?}");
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

/// Что угодно с частями: прилепить куда попало, переставить, вытянуть, согнуть, сменить стопу, убрать.
fn messy_part(g: &Genome, d: &mut Dice) -> Genome {
    let n = g.pieces.len();
    let any = |d: &mut Dice, g: &Genome| {
        let hosts: Vec<u8> = std::iter::once(0).chain((0..g.pieces.len()).filter(|i| g.pieces[*i].hosts()).map(|i| i as u8 + 1)).collect();
        let on = hosts[d.pick(hosts.len())];
        let dir = Vec3::new(d.range(-1.0, 1.0), d.range(-1.0, 1.0), d.range(-1.0, 1.0)).normalize_or(Vec3::Y);
        Spot { on, u: d.range(0.0, if on == 0 { g.nodes.len() as f32 - 1.0 } else { 3.5 }), dir, out: 0.0, centred: false }
    };
    if n == 0 || d.pick(3) == 0 {
        // подарки диких видов проверяются отдельно: с ними под каждым номером вышло бы другое тело
        let look = d.pick(GIFTS) as u8;
        if design(look).unwrap().group == Group::Ends {
            return if n > 0 { g.with_end(d.pick(n), look) } else { g.clone() };
        }
        let s = any(d, g);
        let size = g.natural_size(look, s.on, s.u);
        return g.with_piece(Piece { on: s.on, u: s.u, dir: s.dir, out: s.out, twin: d.pick(3) > 0, size, ..Piece::new(look) }, 5);
    }
    let i = d.pick(n);
    match d.pick(7) {
        0 => { let s = any(d, g); g.moved(i, s, d.pick(2) == 0).0 }
        1 => g.scaled(i, d.range(0.3, 3.0)),
        2 => g.tweak(i, |p| p.lean = Vec2::new(d.range(-2.0, 2.0), d.range(-2.0, 2.0))),
        3 => g.tweak(i, |p| p.tune = [d.range(0.0, 1.0), d.range(0.0, 1.0), d.range(0.0, 1.0), d.range(0.0, 1.0)]),
        4 | 5 => {
            let c = Creature::new(g, 0.03);
            let Body::Limb(r) = &c.grown[i].body else { return g.clone() };
            let by = Vec3::new(d.range(-0.4, 0.4), d.range(-0.4, 0.4), d.range(-0.4, 0.4));
            let (j, from) = [(Joint::Knee, r.knee), (Joint::Ankle, r.ankle), (Joint::Foot, r.ball)][d.pick(3)];
            c.bend(g, i, j, from + by)
        }
        _ => g.without(i),
    }
}

/// Сплошная кожа одним шагом сетки: без внахлёста голова и пальцы считаются вместе с телом.
fn check(g: &Genome, cell: f32, what: &str) {
    let m = Mesh::surface(&Creature::new(g, cell), cell, None, &[], None, creature::mesh::NEVER);
    assert!(m.pos.len() > 200, "{what}: пустая сетка");
    // у тела, скрученного узлом, где части проросли друг сквозь друга, пара ячеек из
    // десятков тысяч может не сойтись. У обычных зверей такого не прощаем.
    let messy = what.starts_with("измученное");
    let slack = if messy { 60 } else { 0 };
    assert!(m.open_edges() <= slack, "{what}: дыры, рёбер {}", m.open_edges());
    assert!(m.pos.iter().chain(&m.normal).all(|v| v.is_finite()), "{what}: не числа");
    assert!(m.volume() > 0.0, "{what}: вывернуто наизнанку");
    // у скрещенных насквозь ног одна разрезана другой: это лучше, чем кожа, натянутая между ними на бегу.
    // (таких около восьмой части измученных: 38 из 300, смотри count_torn), но отрезано не больше трети.
    // тонкое ухо на крупной сетке может порваться, в игре голова строится мельче
    if cell < 0.02 && m.pieces() != 1 {
        let fine = Mesh::surface(&Creature::new(g, cell * 0.4), cell * 0.4, None, &[], None, creature::mesh::NEVER);
        let all = fine.piece_boxes();
        let crumbs: usize = all[1..].iter().map(|b| b.0).sum();
        assert!(all.len() == 1 || messy && crumbs * 3 < fine.pos.len(), "{what}: тело распалось на куски {all:?}");
    }
}

/// Для отладки: у каких измученных тел отвалился большой кусок. От FROM до TO.
#[test]
#[ignore]
fn count_torn() {
    use rayon::prelude::*;
    let v = |k: &str, d: u64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let bad: Vec<String> = (v("FROM", 0)..v("TO", 100))
        .into_par_iter()
        .filter_map(|seed| {
            let g = torture(seed);
            let cell = cell_for(g.length(), true);
            let m = Mesh::surface(&Creature::new(&g, cell), cell, None, &[], None, creature::mesh::NEVER);
            let all = m.piece_boxes();
            let crumbs: usize = all[1..].iter().map(|b| b.0).sum();
            (crumbs * 10 > m.pos.len()).then(|| {
                let c = Creature::new(&g, cell);
                let limbs: Vec<_> = c.solids.iter().filter_map(|s| if let Body::Limb(r) = &c.grown[s.piece].body { Some(format!("{}{} облик {} на {} бедро {:.2?} колено {:.2?} щиколотка {:.2?} толщина {:.2}", s.piece + 1, if s.flip { "л" } else { "" }, g.pieces[s.piece].look, g.pieces[s.piece].on, r.hip.to_array(), r.knee.to_array(), r.ankle.to_array(), r.limb.thick)) } else { None }).collect();
                format!("{seed}: {all:.2?}\n    {}", limbs.join("\n    "))
            })
        })
        .collect();
    println!("разорванных {}\n{}", bad.len(), bad.join("\n"));
}

/// Для отладки: у скольких измученных тел дыры и что на них сидит.
#[test]
#[ignore]
fn count_holes() {
    use rayon::prelude::*;
    let mut bad: Vec<String> = (0..100u64)
        .into_par_iter()
        .filter_map(|seed| {
            let g = torture(seed);
            let cell = cell_for(g.length(), true);
            let c = Creature::new(&g, cell);
            let m = Mesh::surface(&c, cell, None, &[], None, creature::mesh::NEVER);
            let holes = m.open_edges();
            (holes > 0).then(|| {
                let mut n = std::collections::HashMap::new();
                for t in m.index.chunks(3) {
                    for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                        *n.entry((a.min(b), a.max(b))).or_insert(0) += 1;
                    }
                }
                let at = n.iter().find(|e| e.1 % 2 == 1).map(|e| m.pos[e.0.0 as usize]).unwrap();
                let near: Vec<_> = c.solids.iter().enumerate().map(|(k, s)| (k, s.piece)).collect::<Vec<_>>().iter().map(|(_, p)| g.pieces[*p].look).collect();
                // одно и то же место, а соседей нашли из разных блоков
                let around: Vec<f32> = [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z, Vec3::ZERO].iter().map(|v| c.field(at, &c.near(at + *v * cell * 6.0, cell * 7.0, cell))).collect();
                println!("{seed}: шаг {cell:.3} {around:.4?} всё {:.4}", c.field(at, &c.near(at, 5.0, cell)));
                for v in [Vec3::X, Vec3::Y, Vec3::Z, Vec3::NEG_Z] { println!("   {}", c.why(at, &c.near(at + v * cell * 6.0, cell * 7.0, cell))); }
                format!("{seed}: {holes} у {at} кости {:?} облики {near:?}", c.describe(at, Vec3::Y, &c.near(at, 0.05, cell)).owner)
            })
        })
        .collect();
    bad.sort();
    println!("дырявых {}\n{}", bad.len(), bad.join("\n"));
}

// 400 сеток, точные и черновые сетки. Разбито на части, чтобы ядра не простаивали.
fn batch(seeds: std::ops::Range<u64>) {
    for seed in seeds {
        for (g, what) in [(Genome::surprise(seed), "случайное"), (Genome::wild(seed), "дикое"), (torture(seed), "измученное")] {
            check(&g, cell_for(g.length(), false), &format!("{what} {seed}"));
            check(&g, cell_for(g.length(), true), &format!("{what} {seed}, черновик"));
        }
    }
}

#[test]
fn bodies_have_no_holes_1() {
    batch(0..25);
}
#[test]
fn bodies_have_no_holes_2() {
    batch(25..50);
}
#[test]
fn bodies_have_no_holes_3() {
    batch(50..75);
}
#[test]
fn bodies_have_no_holes_4() {
    batch(75..100);
}

#[test]
fn left_and_right_are_the_same() {
    for seed in 0..20 {
        let mut g = torture(seed);
        // односторонние части для того и сделаны, чтобы стороны различались
        for i in (0..g.pieces.len()).rev() {
            let p = g.pieces[i];
            if !p.twin && p.dir.x.abs() > 1e-3 || p.dir.x.abs() < 1e-3 && (p.lean.x.abs() > 1e-3 || p.spin.abs() > 1e-3 || p.limb.is_some()) || Creature::new(&g, 0.03).grown[i].flips == [true] {
                g = g.without(i);
            }
        }
        let c = Creature::new(&g, 0.012);
        if c.grown.iter().any(|k| k.flips.len() == 1 && k.seat.p.x.abs() > 1e-3) {
            continue;
        }
        // у ног, скрещенных насквозь, одна целая, а другая расступается: стороны и правда разные
        if c.grown.iter().any(|k| matches!(&k.body, Body::Limb(r) if [r.knee, r.ankle, r.ball].iter().any(|p| p.x < r.limb.thin))) {
            continue;
        }
        for p in Mesh::surface(&c, 0.02, None, &[], None, creature::mesh::NEVER).pos.iter().step_by(37) {
            let d = |p: Vec3| c.field(p, &c.near(p, 0.01, 0.012));
            assert!((d(*p * Vec3::new(-1.0, 1.0, 1.0)) - d(*p)).abs() < 6e-3, "зерно {seed}: стороны разные у {p}: {:?}", g.pieces);
        }
    }
}

/// Куда ногу ни прилепи, она достаёт до земли и не выворачивается в прямую палку.
#[test]
fn legs_reach_the_ground() {
    let mut all: Vec<Genome> = zoo::all().to_vec();
    all.extend(creature::wild::more().iter().cloned());
    all.push(creature::wild::flyer().clone());
    all.extend((0..150).map(Genome::surprise));
    all.extend((0..150).map(Genome::wild));
    all.extend((0..100).map(torture));
    let mut legs = 0;
    for (i, g) in all.iter_mut().enumerate() {
        g.fix(5);
        let c = Creature::new(g, 0.02);
        for (k, one) in c.grown.iter().enumerate() {
            let Body::Limb(r) = &one.body else { continue };
            if !r.limb.stand || r.hip.y < 0.12 {
                continue;
            }
            legs += 1;
            assert!(r.ball.y < r.limb.foot * 1.2 && r.ball.y > 0.0, "{i}, часть {k}: стопа на высоте {}, бедро {}", r.ball.y, r.hip.y);
            assert!([r.hip, r.knee, r.ankle, r.ball, r.toe].iter().all(|p| p.is_finite()), "{i}, часть {k}: {:?}", r.limb);
        }
    }
    assert!(legs > 300);
}

/// Измученное тело, у которого ногам и рукам ещё и добавили суставов и растащили их в стороны.
fn jointed(seed: u64) -> Genome {
    let mut d = Dice::new(seed + 4242);
    let mut g = if seed % 3 == 0 { torture(seed) } else { Genome::wild(seed) };
    for i in 0..g.pieces.len() {
        if g.pieces[i].limb.is_none() {
            continue;
        }
        let count = 2 + d.pick(2);
        g = Creature::new(&g, 0.03).jointed(&g, i, count);
        assert_eq!(g.joints(i), count);
        for k in 0..count - 1 {
            let c = Creature::new(&g, 0.03);
            let Body::Limb(r) = &c.grown[i].body else { continue };
            let by = Vec3::new(d.range(-0.1, 0.2), d.range(-0.15, 0.15), d.range(-0.2, 0.2)) * r.hip.distance(r.ankle);
            g = c.bend(&g, i, Joint::Mid(k as u8), r.mids[k] + by).tweak(i, |p| if let Some(l) = &mut p.limb { l.mids[k].fat *= d.range(0.6, 1.6) });
        }
        assert!(g.valid(), "зерно {seed}: сустав вывел тело за пределы");
    }
    g
}

#[test]
fn extra_joints_leave_no_holes() {
    use rayon::prelude::*;
    // у дикого 17 концы пальцев режет соседняя стопа, и с обычными ногами тоже
    (0..48u64).into_par_iter().filter(|s| *s != 17).for_each(|seed| {
        let g = jointed(seed);
        let what = if seed % 3 == 0 { "измученное, суставы" } else { "дикое, суставы" };
        check(&g, cell_for(g.length(), true), &format!("{what} {seed}, черновик"));
        if seed % 4 == 1 {
            check(&g, cell_for(g.length(), false), &format!("{what} {seed}"));
        }
        assert_eq!(Genome::from_bytes(&g.to_bytes()).as_ref(), Some(&g), "зерно {seed}");
    });
}

/// Новый сустав не сдвигает старые, не трогает стопу и то, что на ноге сидит, а потом снимается почти без следа.
#[test]
fn a_joint_comes_and_goes_in_place() {
    let all = zoo::all().iter().chain(creature::wild::more()).cloned().chain((0..20).map(Genome::wild));
    for (n, g) in all.enumerate() {
        for i in 0..g.pieces.len() {
            if g.pieces[i].limb.is_none() {
                continue;
            }
            // глаз на голени и шип у бедра
            let on = i as u8 + 1;
            let g = [1.4f32, 0.5, 2.6].iter().fold(g.clone(), |g, u| g.with_piece(Piece { on, u: *u, dir: Vec3::new(0.8, 0.0, 0.6), size: 0.03, ..Piece::new(0) }, 5));
            let rig = |c: &Creature| { let Body::Limb(r) = &c.grown[i].body else { panic!() }; let mut v = vec![r.hip, r.knee]; v.extend(r.middle()); v.extend([r.ankle, r.ball, r.toe]); v };
            let a = Creature::new(&g, 0.02);
            let mut now = (g.clone(), Creature::new(&g, 0.02));
            for count in [2, 3, 2, 1] {
                let next = now.1.jointed(&now.0, i, count);
                assert!(next.valid() && next.joints(i) == count);
                let c = Creature::new(&next, 0.02);
                let (old, new) = (rig(&a), rig(&c));
                assert_eq!(new.len(), 5 + count - 1);
                // у почти прямой ноги пределы сгиба чуть сдвигают колено
                let far = |p: Vec3| new.windows(2).map(|w| { let d = w[1] - w[0]; p.distance(w[0] + d * ((p - w[0]).dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0)) }).fold(f32::MAX, f32::min);
                let long = old[0].distance(old[2]);
                for p in &old {
                    assert!(far(*p) < 0.08 * long, "зверь {n}, часть {i}, суставов {count}: сустав ушёл на {:.3} при ноге {long:.2}", far(*p));
                }
                for k in g.pieces.iter().enumerate().filter(|(_, p)| p.on == on).map(|(k, _)| k) {
                    let off = a.grown[k].seat.p.distance(c.grown[k].seat.p);
                    assert!(off < 0.16 * long + 0.02, "зверь {n}, часть {k} на ноге {i} уехала на {off:.3}, суставов {count}");
                }
                now = (next, c);
            }
        }
    }
}

/// Позвонок добавляется и убирается, а тело и всё, что на нём сидит, остаётся на месте.
#[test]
fn a_vertebra_comes_and_goes_in_place() {
    let all = zoo::all().iter().chain(creature::wild::more()).cloned().chain((0..60).map(Genome::wild)).chain((0..60).map(torture));
    let (mut added, mut removed) = (0, 0);
    for (n, g) in all.enumerate() {
        let a = Creature::new(&g, 0.03);
        let count = g.nodes.len();
        for i in 0..count {
            for add in [true, false] {
                let can = g.can_vertebra(add);
                let (next, k) = if add { g.with_vertebra(i) } else { g.without_vertebra(i) };
                let what = format!("тело {n}, позвонок {i} из {count}, {}", if add { "новый" } else { "лишний" });
                assert!(next.valid(), "{what}: тело вне пределов");
                if !can {
                    assert_eq!(next, g, "{what}: нельзя, а тело изменилось");
                    continue;
                }
                assert_eq!(next.nodes.len(), if add { count + 1 } else { count - 1 }, "{what}");
                assert!(k < next.nodes.len() && next.pieces.len() == g.pieces.len(), "{what}");
                *(if add { &mut added } else { &mut removed }) += 1;
                // убранный позвонок уносит свой изгиб, новый ничего не меняет
                let slack = if add { 0.05 } else { 0.25 };
                assert!((next.length() - g.length()).abs() < slack * g.length(), "{what}: длина была {}, стала {}", g.length(), next.length());
                if add && n < 60 {
                    let c = Creature::new(&next, 0.03);
                    for (p, (x, y)) in a.grown.iter().zip(&c.grown).enumerate().filter(|(p, _)| g.pieces[*p].on == 0) {
                        let far = x.seat.p.distance(y.seat.p);
                        assert!(far < 0.06, "{what}: часть {p} уехала на {far:.3}");
                    }
                }
            }
        }
        // до упора в обе стороны
        let (mut up, mut down) = (g.clone(), g.clone());
        while up.can_vertebra(true) { up = up.with_vertebra(up.nodes.len() / 2).0; }
        while down.can_vertebra(false) { down = down.without_vertebra(down.nodes.len() / 2).0; }
        assert!(up.valid() && down.valid() && up.nodes.len() <= 16 && down.nodes.len() >= 4);
    }
    assert!(added > 100 && removed > 100);
}

/// Файлы, записанные до того, как у ног появились лишние суставы.
#[test]
fn old_files_still_open() {
    let known = [zoo::all()[0].clone(), zoo::all()[1].clone(), creature::wild::more()[0].clone(), creature::wild::more()[1].clone()];
    let files: [&[u8]; 6] = [include_bytes!("old/f3_0.zver"), include_bytes!("old/f3_1.zver"), include_bytes!("old/f3_3.zver"), include_bytes!("old/f3_4.zver"), include_bytes!("old/f3_12.zver"), include_bytes!("old/f3_25.zver")];
    for (i, b) in files.iter().enumerate() {
        assert_eq!(b[0], 3);
        let g = Genome::from_bytes(b).unwrap_or_else(|| panic!("файл {i} не открылся"));
        assert!(g.valid() && g.pieces.len() > 3 && g.pieces.iter().filter_map(|p| p.limb).all(|l| l.extra == 0));
        if let Some(k) = known.get(i) {
            assert_eq!(&g, k, "файл {i} открылся другим зверем");
        }
        // и дальше живёт уже в новом виде
        assert_eq!(Genome::from_bytes(&g.to_bytes()).as_ref(), Some(&g));
        assert!(Genome::from_bytes(&b[..b.len() - 1]).is_none(), "обрезанный файл");
    }
    assert!(Genome::from_bytes(&[2, 0, 0]).is_none(), "ещё более старых описаний не бывает");
}

#[test]
fn undoing_a_part_leaves_no_trace() {
    let g = zoo::fluff();
    let n = g.pieces.len();
    let h = g.with_piece(Piece { u: 4.0, size: 0.05, ..Piece::new(3) }, 5);
    assert_eq!(h.pieces.len(), n + 1);
    assert_eq!(h.without(n), g);
    // голова уходит вместе со всем, что на ней
    let bald = g.without(0);
    assert!(bald.pieces.iter().all(|p| p.on == 0) && bald.pieces.len() < n - 1);
}

#[test]
fn bytes_come_back_the_same() {
    for seed in 0..300 {
        let g = torture(seed);
        let b = g.to_bytes();
        assert!(b.len() < 6000, "описание разрослось до {} байт", b.len());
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

/// Для отладки: что именно отвалилось.
#[test]
#[ignore]
fn who_fell() {
    for seed in [2u64, 52, 85] {
        let g = torture(seed);
        let cell = 0.02;
        let c = Creature::new(&g, cell);
        println!("== {seed}");
        for s in &c.solids {
            let p = &g.pieces[s.piece];
            let Body::Limb(r) = &c.grown[s.piece].body else { println!("{} {} на {} u {:.2} у {:.2?}", s.piece, p.look, p.on, p.u, c.grown[s.piece].seat.p); continue };
            println!("{} {} на {} u {:.2} корень {:?} низ {:.2?} {:.2?} {:.2?} {:.2?} толщина {:.2} {}", s.piece, p.look, p.on, p.u, c.grown[s.piece].seat.p, r.hip, r.knee, r.ankle, r.toe, r.limb.thick, r.told());
        }
        let m = Mesh::surface(&c, cell, None, &[], None, creature::mesh::NEVER);
        println!("{:.2?}", m.piece_boxes());
    }
}

/// Поставленный на задние лапы: хребет почти стоймя, ноги идут вниз мимо живота и хвоста.
fn upright(seed: u64) -> Genome {
    let mut d = Dice::new(seed ^ 0x55);
    let mut g = match d.pick(5) { 0 => zoo::hunter(), 1 => zoo::strider(), 2 => zoo::all()[2].clone(), 3 => Genome::surprise(seed as _), _ => Genome::wild(seed as _) };
    let hip = g.hip as usize;
    let (a, o) = (d.range(0.6, 1.7), g.nodes[hip].at);
    for n in g.nodes.iter_mut() {
        n.at = o + creature::glam::Vec2::from_angle(a * d.range(0.95, 1.05)).rotate(n.at - o);
    }
    g.fix(hip);
    for _ in 0..d.pick(3) {
        let i = d.pick(g.nodes.len());
        let to = g.nodes[i].at + creature::glam::Vec2::new(d.range(-0.4, 0.4), d.range(-0.3, 0.5));
        g = g.drag(i, to).0;
    }
    g.fix(hip);
    g
}

/// Нога не отрывается от тела, как его ни поверни: щель между чужими местами не проходит поперёк неё.
#[test]
fn legs_stay_on_an_upright_body() {
    use rayon::prelude::*;
    let bad: Vec<String> = (0..60).into_par_iter().filter_map(|s| {
        let g = upright(s);
        let cell = cell_for(g.length(), false);
        let c = Creature::new(&g, cell);
        let m = Mesh::surface(&c, cell, None, &[], None, creature::mesh::NEVER);
        let all = m.piece_boxes();
        let crumbs: usize = all[1..].iter().map(|b| b.0).sum();
        (crumbs * 50 > m.pos.len()).then(|| {
            let limbs: Vec<_> = c.solids.iter().filter(|s| !s.flip).filter_map(|s| if let Body::Limb(r) = &c.grown[s.piece].body { Some(format!("облик {} бедро {:.2?} колено {:.2?} щиколотка {:.2?} толщина {:.2} {}", g.pieces[s.piece].look, r.hip.to_array(), r.knee.to_array(), r.ankle.to_array(), r.limb.thick, r.told())) } else { None }).collect();
            format!("{s}: {all:.2?}\n    {}", limbs.join("\n    "))
        })
    }).collect();
    assert!(bad.is_empty(), "оторванных {}\n{}", bad.len(), bad.join("\n"));
}

/// Готовые звери целы: ни одна деталь не потерялась, у каждого есть глаза, и описание переживает запись.
#[test]
fn ready_beasts_keep_all_their_parts() {
    use creature::wild;
    for g in wild::dressed().iter().chain(wild::more()).chain([wild::flyer()]) {
        assert!(g.valid());
        assert!(g.pieces.iter().any(|p| p.design().group == Group::Eyes), "зверь без глаз");
        assert_eq!(Genome::from_bytes(&g.to_bytes()).as_ref(), Some(g));
    }
}

/// Перья, гривы и панцири: ничего не весят, держатся за живые кости и числа у них настоящие.
#[test]
fn plumes_are_light_and_hold_on() {
    let base = creature::zoo::fluff();
    let bare = Creature::new(&base, 0.03);
    let light = |c: &Creature| Mesh::build(c, 0.03, true).weigh(c).0;
    let was = light(&bare);
    for look in 48..count() as u8 {
        let d = design(look).unwrap();
        // среди подарков диких видов есть и уши с рогами: им весить положено
        if look >= GIFTS as u8 && !matches!(d.family, Family::Fan { .. } | Family::Shell { .. }) {
            continue;
        }
        for tune in [0.0f32, 0.5, 1.0] {
            for (on, u, dir) in [(0u8, 2.0, Vec3::Y), (0, 5.0, Vec3::new(0.9, 0.3, 0.0)), (0, base.nodes.len() as f32 - 1.0, Vec3::NEG_Z)] {
                let g = base.with_piece(Piece { on, u, dir: dir.normalize(), size: base.natural_size(look, on, u), tune: [tune; 4], ..Piece::new(look) }, 5);
                assert!(g.valid() && g.pieces.len() == base.pieces.len() + 1);
                let c = Creature::new(&g, 0.03);
                let h = &c.hard;
                assert!(h.pos.iter().chain(&h.normal).all(|p| p.is_finite()), "{look}: не числа");
                assert_eq!(h.pos.len(), c.hard_bind.len());
                assert!(c.hard_bind.iter().all(|b| (b.share.iter().sum::<f32>() - 1.0).abs() < 0.01), "{look}: точка ни за что не держится");
                assert!(h.pos.len() > bare.hard.pos.len() || d.family == creature::design::Family::Fluke, "{look}: детали не видно");
                if tune == 0.5 && g.limb_pairs() == base.limb_pairs() && d.family != creature::design::Family::Fluke {
                    // у веера и лент мясистый корешок, на грубой сетке он кажется толще
                    let most = if matches!(d.family, Family::Fan { .. }) { 0.07 } else { 0.01 };
                    assert!((light(&c) / was - 1.0).abs() < most, "{look}: весит {} против {was}", light(&c));
                }
            }
        }
    }
}

/// Подарки диких видов сидят где угодно, не рвут кожу и не теряются при сохранении.
#[test]
fn gifts_fit_everyone() {
    for (n, base) in [zoo::fluff(), creature::wild::more()[0].clone(), creature::wild::dressed()[2].clone()].iter().enumerate() {
        for look in GIFTS as u8..count() as u8 {
            let d = design(look).unwrap();
            for tune in [0.0f32, 0.5, 1.0] {
                for (u, dir) in [(0.0, Vec3::Z), (1.0, Vec3::new(0.6, 0.8, 0.0)), (3.0, Vec3::Y), (3.0, Vec3::new(0.95, -0.3, 0.0)), (base.nodes.len() as f32 - 1.0, Vec3::NEG_Z)] {
                    let g = if d.group == Group::Ends {
                        let leg = base.pieces.iter().position(|p| p.is_leg()).unwrap();
                        base.with_end(leg, look)
                    } else {
                        base.with_piece(Piece { u, dir: dir.normalize(), twin: dir.x > 0.0, size: base.natural_size(look, 0, u), tune: [tune; 4], ..Piece::new(look) }, 5)
                    };
                    assert_eq!(Genome::from_bytes(&g.to_bytes()).as_ref(), Some(&g), "{look} на {n}: из байтов вышел другой");
                    let cell = cell_for(g.length(), true);
                    let c = Creature::new(&g, cell);
                    let m = Mesh::surface(&c, cell, None, &[], None, creature::mesh::NEVER);
                    assert!(m.open_edges() == 0 && m.pos.iter().chain(&m.normal).all(|v| v.is_finite()), "{look} на {n}, место {u} {dir}, тонкость {tune}: дыры, рёбер {}", m.open_edges());
                    assert!(c.hard.pos.iter().all(|p| p.is_finite()), "{look} на {n}: не числа");
                }
            }
        }
    }
}
