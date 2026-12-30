use creature::glam::{Affine3A, Quat, Vec3};
use creature::plan::Piece;
use creature::rig::{BONES, LIMB, LOOSE, PER_LIMB, Rest, SPINE};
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
    all.extend((0..40).map(Genome::surprise));
    all.extend((0..40).map(Genome::wild));
    // шестиногий и с парой рук сверх ног
    all.push(zoo::hunter().with_piece(Piece { u: 4.5, dir: Vec3::new(0.9, -0.4, 0.0), ..Piece::new(26) }, 5));
    all.push(zoo::strider().with_piece(Piece { u: 4.0, dir: Vec3::new(0.9, -0.4, 0.0), ..Piece::new(31) }, 5));
    all.iter_mut().for_each(|g| g.fix(5));
    all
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
                    for (k, p) in [(0, l.knee), (1, l.ankle)] {
                        let gap = b(k).transform_point3(p).distance(b(k + 1).transform_point3(p));
                        assert!(gap < 0.03 * w.hip_height().max(1.0), "зверь {n}: сустав {k} ноги {i} разошёлся на {gap}");
                    }
                }
                if let Some(old) = &last {
                    // бедро, вывернутое наизнанку, за один кадр поворачивается почти на пол-оборота
                    for (b, m) in w.bones.iter().enumerate().skip(LIMB).take(LOOSE - LIMB) {
                        let turn = Quat::from_mat3a(&m.matrix3).angle_between(Quat::from_mat3a(&old[b].matrix3));
                        // короткая стопа на рывке шлёпает о землю быстрее, это не выворот
                        let most = if (b - LIMB) % PER_LIMB == 2 { 1.45 } else { 1.1 };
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
