use creature::creature::Body;
use creature::glam::{Affine3A, Quat, Vec3};
use creature::plan::Piece;
use creature::rig::{BONES, LIMB, LOOSE, PER_LIMB, Rest, SPINE};
use creature::stick::Joint;
use creature::surprise::Dice;
use creature::{Creature, Genome, zoo};
use motion::{Drive, Walker};

const DT: f32 = 1.0 / 60.0;

fn rest(g: &Genome) -> Rest {
    let c = Creature::new(g, 0.02);
    let (kilos, heart, nose) = creature::Mesh::build(&c, 0.05, true).weigh(&c);
    Rest { kilos, heart, nose, ..Rest::new(g, &c) }
}

fn beasts() -> Vec<Genome> {
    let mut all: Vec<Genome> = zoo::all().to_vec();
    all.extend(creature::wild::more().iter().cloned());
    all.push(creature::wild::flyer().clone());
    all.extend((0..40).map(Genome::surprise));
    all.extend((0..40).map(Genome::wild));
    // шестиногий и с парой рук сверх ног
    all.push(zoo::hunter().with_piece(Piece { u: 4.5, dir: Vec3::new(0.9, -0.4, 0.0), ..Piece::new(26) }, 5));
    all.push(zoo::strider().with_piece(Piece { u: 4.0, dir: Vec3::new(0.9, -0.4, 0.0), ..Piece::new(31) }, 5));
    // с лишними суставами: по два и по три, тянутыми как попало
    for (i, g) in zoo::all().iter().chain(creature::wild::more()).chain([creature::wild::flyer()]).enumerate() {
        all.push(jointed(g, 2, None));
        all.push(jointed(g, 3, None));
        all.push(jointed(g, 2 + i % 2, Some(i as u64)));
    }
    all.iter_mut().for_each(|g| g.fix(5));
    all
}

/// Тот же зверь, но у каждой ноги и руки `count` суставов. С зерном их ещё и растаскивают в стороны.
fn jointed(g: &Genome, count: usize, seed: Option<u64>) -> Genome {
    let mut g = g.clone();
    let mut d = Dice::new(seed.unwrap_or(0) + 77);
    for i in 0..g.pieces.len() {
        if g.pieces[i].limb.is_none() { continue; }
        g = Creature::new(&g, 0.03).jointed(&g, i, count);
        assert_eq!(g.joints(i), count);
        for k in 0..count - 1 {
            if seed.is_none() { break; }
            let c = Creature::new(&g, 0.03);
            let Body::Limb(r) = &c.grown[i].body else { continue };
            let by = Vec3::new(d.range(-0.08, 0.20), d.range(-0.12, 0.12), d.range(-0.22, 0.22)) * r.hip.distance(r.ankle);
            g = c.bend(&g, i, Joint::Mid(k as u8), r.mids[k] + by);
        }
    }
    g
}

/// Пробегает `secs` секунд с поворотом `turn` рад/с. `hill`: высота земли в точке.
fn run(w: &mut Walker, d: &mut Drive, speed: f32, turn: f32, secs: f32, hill: impl Fn(Vec3) -> f32, mut see: impl FnMut(&Walker, &Drive)) {
    for _ in 0..(secs / DT) as usize {
        d.yaw += turn * DT;
        let now = d.vel.length() + ((speed - d.vel.length()).clamp(-20.0 * DT, 14.0 * DT));
        d.vel = Quat::from_rotation_y(d.yaw) * Vec3::Z * now;
        d.pos += d.vel * DT;
        d.pos.y = hill(d.pos);
        let ground: Vec<f32> = w.probes(d).into_iter().map(&hill).collect();
        w.step(DT, d, &ground);
        see(w, d);
    }
}

#[test]
fn planted_feet_do_not_slide() {
    let mut bad: Vec<String> = vec![];
    for (n, g) in beasts().iter().enumerate() {
        let mut w = Walker::new(rest(g));
        let (walk, jog, dash) = w.speeds();
        let h = w.hip_height();
        for (speed, turn) in [(walk, 0.0), (walk, 0.8), (jog, 0.0), (jog, 0.9), (dash, 0.0), (0.0, 0.0)] {
            let mut d = Drive::default();
            run(&mut w, &mut d, speed, turn, 1.5, |_| 0.0, |_, _| {});
            let mut last: Vec<Option<Vec3>> = vec![None; w.rest.limbs.len()];
            let (mut worst, mut deep, mut steps) = (0.0f32, 0.0f32, 0);
            run(&mut w, &mut d, speed, turn, 3.0, |_| 0.0, |w, d| {
                for (i, l) in w.rest.limbs.iter().enumerate().filter(|(_, l)| l.stand) {
                    let (p, down) = w.sole(i);
                    let world = d.pos + Quat::from_rotation_y(d.yaw) * p;
                    deep = deep.max(l.ball.y - world.y);
                    if !down {
                        steps += usize::from(last[i].is_some());
                    }
                    if let (true, Some(was)) = (down, last[i]) {
                        worst = worst.max(world.distance(was));
                    }
                    last[i] = down.then_some(world);
                }
            });
            let what = format!("зверь {n}, скорость {speed:.1}, поворот {turn}, бедро {h:.2}");
            if worst >= 0.012 * h.max(1.0) { bad.push(format!("{what}: опорная стопа едет на {:.1} мм за кадр", worst * 1000.0)); }
            if deep >= 0.03 { bad.push(format!("{what}: стопа ушла в землю на {deep}")); }
            if speed > 0.0 && w.rest.limbs.iter().any(|l| l.stand) {
                assert!(steps >= 2, "{what}: ноги не переступают");
            }
        }
    }
    assert!(bad.is_empty(), "{} бед\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn bones_move_smoothly_and_keep_their_shape() {
    for (n, g) in beasts().iter().enumerate() {
        let mut w = Walker::new(rest(g));
        let (walk, jog, dash) = w.speeds();
        let mut d = Drive::default();
        let hill = |p: Vec3| 0.12 * (p.x * 0.7).sin() + 0.16 * (p.z * 0.5).cos();
        for (speed, turn) in [(0.0, 0.0), (walk, 0.6), (jog, -1.0), (dash, 0.0), (jog, 1.4), (0.0, 0.0)] {
            let mut last: Option<Vec<Affine3A>> = None;
            run(&mut w, &mut d, speed, turn, 2.0, hill, |w, _| {
                assert_eq!(w.bones.len(), BONES);
                for (b, m) in w.bones.iter().enumerate() {
                    assert!(m.is_finite(), "зверь {n}: кость {b} не число");
                    // грудь дышит, живот плющится, а ноги и череп цельные
                    let room = if b < SPINE || b >= LOOSE { 0.35 } else { 0.01 };
                    assert!((m.matrix3.determinant() - 1.0).abs() < room, "зверь {n}: кость {b} растянута");
                }
                for (i, l) in w.rest.limbs.iter().enumerate() {
                    let b = |k: usize| w.bones[LIMB + i * PER_LIMB + k];
                    for (k, next, p) in l.joints() {
                        let gap = b(k).transform_point3(p).distance(b(next).transform_point3(p));
                        assert!(gap < 0.03 * w.hip_height().max(1.0), "зверь {n}: сустав {k} ноги {i} разошёлся на {gap}, скорость {speed}, звенья {:.2?}", l.joints().iter().map(|j| j.2.to_array()).collect::<Vec<_>>());
                    }
                }
                if let Some(old) = &last {
                    // бедро, вывернутое наизнанку, за один кадр поворачивается почти на пол-оборота
                    for (b, m) in w.bones.iter().enumerate().skip(LIMB).take(LOOSE - LIMB) {
                        let turn = Quat::from_mat3a(&m.matrix3).angle_between(Quat::from_mat3a(&old[b].matrix3));
                        // короткая стопа на рывке шлёпает о землю быстрее, это не выворот
                        let most = if (b - LIMB) % PER_LIMB == 2 { 1.55 } else { 1.1 };
                        assert!(turn < most, "зверь {n}: кость {b} повернулась за кадр на {turn} рад, скорость {speed}");
                    }
                    for (k, m) in w.bones.iter().enumerate().take(LIMB) {
                        let p = w.rest.nodes[k.min(w.rest.nodes.len() - 1)];
                        let jump = m.transform_point3(p).distance(old[k].transform_point3(p));
                        // кончик длинного хвоста быстрее, чем спина
                        let far = 0.12 + 0.05 * (p.z - w.rest.nodes[w.rest.hip as usize].z).abs();
                        assert!(jump < far, "зверь {n}: позвонок {k} прыгнул на {jump}, скорость {speed}, бедро {}, было {:?} стало {:?}", w.hip_height(), old[k].transform_point3(p), m.transform_point3(p));
                    }
                }
                last = Some(w.bones.clone());
            });
        }
    }
}

#[test]
fn a_standing_beast_calms_down() {
    for g in beasts() {
        let mut w = Walker::new(rest(&g));
        let mut d = Drive::default();
        let jog = w.speeds().1;
        run(&mut w, &mut d, jog, 0.5, 2.0, |_| 0.0, |_, _| {});
        run(&mut w, &mut d, 0.0, 0.0, 2.5, |_| 0.0, |_, _| {});
        let mut busy = 0;
        run(&mut w, &mut d, 0.0, 0.0, 1.0, |_| 0.0, |w, _| {
            busy += (0..w.rest.limbs.len()).filter(|i| w.rest.limbs[*i].stand && !w.sole(*i).1).count();
        });
        assert_eq!(busy, 0, "стоя переступает без конца");
    }
}

/// На столе редактора зверь дышит и смотрит, но стопы не отрывает, а под рукой замирает.
#[test]
fn a_beast_on_the_desk_breathes_and_stays_put() {
    for g in beasts() {
        let mut w = Walker::new(rest(&g));
        let look = Drive { desk: true, look: creature::glam::Vec2::new(0.6, 0.3), ..Default::default() };
        let mut moved = 0.0f32;
        for i in 0..240 {
            w.step(DT, &look, &[]);
            assert!(w.bones.iter().all(|b| b.is_finite()));
            for (k, l) in w.rest.limbs.iter().enumerate().filter(|(_, l)| l.stand) {
                assert!(w.sole(k).0.distance(l.ball) < 0.03, "стопа уехала на {}", w.sole(k).0.distance(l.ball));
            }
            if i > 60 {
                moved = moved.max(w.bones[1].translation.length());
            }
        }
        assert!(moved > 0.002, "зверь как каменный");
        for _ in 0..120 {
            w.step(DT, &Drive { calm: true, ..look }, &[]);
        }
        for (k, n) in w.rest.nodes.clone().iter().enumerate() {
            let off = w.bones[k].transform_point3(*n).distance(*n);
            assert!(off < 0.02, "под рукой позвонок {k} не на месте: {off}");
        }
    }
}

/// Кто не стоит, тот лежит: брюхо и хвост на земле и на ровном, и на склоне, и на кочках.
#[test]
fn a_crawler_lies_on_the_ground() {
    for (n, g) in [0usize, 2].map(|i| (i, zoo::freaks().swap_remove(i))) {
        let c = Creature::new(&g, 0.02);
        let m = creature::Mesh::build(&c, 0.04, false);
        for (slope, bumps) in [(0.0f32, 0.0f32), (0.27, 0.0), (-0.27, 0.0), (0.1, 0.10)] {
            let hill = |p: Vec3| p.z * slope + bumps * (p.z * 1.6).sin();
            let mut w = Walker::new(rest(&g));
            let mut d = Drive::default();
            let crawl = w.speeds().1;
            run(&mut w, &mut d, 0.0, 0.0, 1.5, hill, |_, _| {});
            let (mut high, mut deep, mut k) = (0.0f32, 0.0f32, 0);
            run(&mut w, &mut d, crawl, 0.0, 2.0, hill, |w, d| {
                k += 1;
                if k % 12 != 0 {
                    return;
                }
                let mut low = [9.0f32; 3];
                for (p, s) in m.pos.iter().zip(&m.skin) {
                    let b = s.bind;
                    if (0..4).any(|j| b.share[j] > 0.3 && b.bone[j] as usize >= LIMB) || p.z > w.rest.nodes[w.rest.chest as usize].z {
                        continue;
                    }
                    let q = (0..4).map(|j| w.bones[b.bone[j] as usize].transform_point3(*p) * b.share[j]).sum::<Vec3>();
                    let y = d.pos.y + q.y - hill(d.pos + Quat::from_rotation_y(d.yaw) * q);
                    let part = if p.z > w.rest.nodes[w.rest.hip as usize].z { 0 } else if p.z > w.rest.nodes.last().unwrap().z * 0.6 { 1 } else { 2 };
                    low[part] = low[part].min(y);
                }
                high = high.max(low.into_iter().fold(0.0, f32::max));
                deep = deep.max(-low.into_iter().fold(0.0, f32::min));
            });
            assert!(high < 0.05 && deep < 0.10, "зверь {n}, склон {slope}, кочки {bumps}: висит на {high:.3}, утонул на {deep:.3}");
        }
    }
}

/// Крыло любого числа суставов машет, не расходится в суставах и складывается обратно.
#[test]
fn wings_of_any_joints_hold_together() {
    for count in 1..=3 {
        for seed in [None, Some(1), Some(5)] {
            let mut w = Walker::new(rest(&jointed(creature::wild::flyer(), count, seed)));
            let mut d = Drive { pos: Vec3::Y * 8.0, vel: Vec3::new(0.0, 1.0, 7.0), air: true, ..Drive::default() };
            let (mut low, mut high) = (f32::MAX, f32::MIN);
            for k in 0..360 {
                let fly = k < 240;
                w.flight.on = fly;
                d.air = fly;
                if !fly { (d.pos.y, d.vel) = (0.0, Vec3::ZERO) }
                d.pos += d.vel * DT;
                let ground = vec![0.0; w.probes(&d).len()];
                w.step(DT, &d, &ground);
                for (i, l) in w.rest.limbs.iter().enumerate().filter(|(_, l)| l.wing()) {
                    let b = |k: usize, p: Vec3| w.bones[LIMB + i * PER_LIMB + k].transform_point3(p);
                    for (over, under, p) in l.joints().into_iter().chain([(2, 3, l.ball)]) {
                        let gap = b(over, p).distance(b(under, p));
                        assert!(gap < 0.01, "суставов {count}, зерно {seed:?}, кадр {k}: крыло разошлось на {gap}");
                    }
                    if (60..240).contains(&k) {
                        let up = b(3, l.ball).y - b(0, l.hip).y;
                        (low, high) = (low.min(up), high.max(up));
                    }
                }
            }
            assert!(high - low > 0.3, "суставов {count}, зерно {seed:?}: крыло почти не машет, {:.2} м", high - low);
        }
    }
}

/// Левая и правая отрываются по очереди на любой скорости, по кочкам и на повороте: иначе бег то и дело превращается
/// в прыжки. И идут каждая по своей стороне: пройди одна сквозь другую, это видно сразу.
#[test]
fn left_and_right_take_turns_and_keep_their_sides() {
    let mut bad: Vec<String> = vec![];
    for (n, g) in beasts().iter().enumerate() {
        let mut w = Walker::new(rest(g));
        let legs: Vec<usize> = (0..w.rest.limbs.len()).filter(|i| w.rest.limbs[*i].stand).collect();
        let [a, b] = legs[..] else { continue };
        if w.rest.limbs[a].side == w.rest.limbs[b].side { continue }
        let (_, jog, dash) = w.speeds();
        let hill = |p: Vec3| 0.12 * (p.x * 0.7).sin() + 0.16 * (p.z * 0.5).cos();
        for (speed, turn) in [(jog, 0.0), (jog, 1.8), (0.5 * (jog + dash), 0.0), (dash, 0.0), (dash, 1.8)] {
            let mut d = Drive::default();
            run(&mut w, &mut d, speed, turn, 1.0, hill, |_, _| {});
            let (mut off, mut was, mut k, mut cross) = ([vec![], vec![]], [true; 2], 0usize, 0.0f32);
            run(&mut w, &mut d, speed, turn, 6.0, hill, |w, _| {
                k += 1;
                let feet = [w.sole(a), w.sole(b)];
                for j in 0..2 {
                    if was[j] && !feet[j].1 { off[j].push(k) }
                    was[j] = feet[j].1;
                }
                // мимо друг друга: стопы на одной линии поперёк тела
                if (feet[0].0.z - feet[1].0.z).abs() < 0.08 && (feet[0].0.y - feet[1].0.y).abs() < 0.12 {
                    cross = cross.max((feet[1].0.x - feet[0].0.x) * w.rest.limbs[a].side);
                }
            });
            let mut both = 0;
            for t in off[0].windows(2) {
                for x in off[1].iter().filter(|x| t[0] <= **x && **x < t[1]) {
                    let f = (x - t[0]) as f32 / (t[1] - t[0]) as f32;
                    both += usize::from(!(0.25..=0.75).contains(&f));
                }
            }
            if both > 3 || off[0].len().abs_diff(off[1].len()) > 1 || cross > 0.0 {
                bad.push(format!("зверь {n} скорость {speed:.1} поворот {turn}: разом {both}, шагов {} и {}, накрест {cross:.2}", off[0].len(), off[1].len()));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
