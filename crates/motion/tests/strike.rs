//! Удар на самых разных телах: рука не рвётся, не улетает, не лезет в своё тело и в землю и возвращается к бегу.
use creature::glam::{Affine3A, Quat, Vec2, Vec3};
use creature::plan::Piece;
use creature::rig::{HEAD, LIMB, PER_LIMB, Rest};
use creature::{Creature, Genome, zoo};
use motion::{Drive, Walker};

const DT: f32 = 1.0 / 60.0;

fn rest(g: &Genome) -> Rest {
    let c = Creature::new(g, 0.02);
    Rest { kilos: 150.0, ..Rest::new(g, &c) }
}

/// Звери с руками где попало: на боку, на спине, на животе, на голове, одна, шесть, длинные и крохотные.
fn beasts() -> Vec<(String, Genome)> {
    let mut all: Vec<(String, Genome)> = zoo::all().iter().enumerate().map(|(i, g)| (format!("зверь {i}"), g.clone())).collect();
    all.extend((0..30).map(|i| (format!("случайный {i}"), Genome::surprise(i))));
    all.extend((0..30).map(|i| (format!("дикий {i}"), Genome::wild(i))));
    let spots = [("грудь", 3.0, Vec3::new(0.9, -0.4, 0.0)), ("спина", 3.5, Vec3::new(0.3, 0.95, 0.0)), ("живот", 4.0, Vec3::new(0.4, -0.9, 0.0)), ("бок", 4.5, Vec3::new(1.0, 0.0, 0.0)), ("таз", 5.5, Vec3::new(0.95, 0.3, 0.0)), ("шея", 1.0, Vec3::new(0.9, 0.0, 0.0))];
    for (b, base) in [("охотник", zoo::hunter()), ("ходок", zoo::strider())] {
        for look in [31, 32, 33] {
            for (name, u, dir) in spots {
                all.push((format!("{b}, рука {look}, {name}"), base.clone().with_piece(Piece { u, dir, ..Piece::new(look) }, 5)));
            }
        }
        for size in [0.45, 2.2] {
            all.push((format!("{b}, рука в {size}"), base.clone().with_piece(Piece { u: 3.0, dir: spots[0].2, size, ..Piece::new(31) }, 5)));
        }
        all.push((format!("{b}, одна рука"), base.clone().with_piece(Piece { u: 3.0, dir: spots[0].2, twin: false, ..Piece::new(31) }, 5)));
        let four = base.clone().with_piece(Piece { u: 3.0, dir: spots[0].2, ..Piece::new(31) }, 5).with_piece(Piece { u: 4.2, dir: spots[3].2, ..Piece::new(33) }, 5);
        all.push((format!("{b}, четыре руки"), four));
    }
    all.iter_mut().for_each(|g| g.1.fix(5));
    all
}

struct Seen {
    bad: Vec<String>,
}

fn go(w: &mut Walker, d: &mut Drive, speed: f32, secs: f32, dt: f32, mut see: impl FnMut(&Walker, &Drive)) {
    for _ in 0..(secs / dt) as usize {
        let now = d.vel.length() + (speed - d.vel.length()).clamp(-20.0 * dt, 14.0 * dt);
        d.vel = Quat::from_rotation_y(d.yaw) * Vec3::Z * now;
        d.pos += d.vel * dt;
        let ground = vec![0.0; w.probes(d).len()];
        w.step(dt, d, &ground);
        see(w, d);
    }
}

fn watch(name: &str, w: &Walker, last: &mut Option<Vec<Affine3A>>, seen: &mut Seen) {
    let mut say = |t: String| seen.bad.push(format!("{name}: {t}"));
    for (i, l) in w.rest.limbs.iter().enumerate() {
        let b = |k: usize| w.bones[LIMB + i * PER_LIMB + k];
        for (k, p) in [(0, l.knee), (1, l.ankle)] {
            let gap = b(k).transform_point3(p).distance(b(k + 1).transform_point3(p));
            if gap > 0.03 * w.hip_height().max(1.0) { say(format!("сустав {k} конечности {i} разошёлся на {gap:.3}")); }
        }
        if l.stand { continue; }
        for k in 0..4 {
            let m = b(k);
            if !m.is_finite() || (m.matrix3.determinant() - 1.0).abs() > 0.02 { say(format!("кость {k} руки {i} растянута")); }
            if let Some(old) = last {
                let old = old[LIMB + i * PER_LIMB + k];
                let turn = Quat::from_mat3a(&m.matrix3).angle_between(Quat::from_mat3a(&old.matrix3));
                if turn > if name.ends_with("драка") { 1.4 } else { 1.1 } { say(format!("кость {k} руки {i} повернулась за кадр на {turn:.2}")); }
            }
        }
        let low = b(2).transform_point3(l.toe).y.min(b(2).transform_point3(l.ball).y);
        if low < -0.05 { say(format!("рука {i} в земле на {low:.2}")); }
    }
    if let Some(old) = last {
        let p = w.rest.nodes[0];
        let jump = w.bones[HEAD].transform_point3(p).distance(old[HEAD].transform_point3(p));
        let neck: f32 = w.rest.nodes[..=w.rest.chest as usize].windows(2).map(|w| w[0].distance(w[1])).sum();
        if jump > 0.20 + 0.09 * neck && !name.ends_with("драка") { say(format!("голова прыгнула на {jump:.2}")); }
    }
    *last = Some(w.bones.clone());
}

#[test]
fn a_strike_keeps_every_arm_whole() {
    let mut seen = Seen { bad: vec![] };
    for (name, g) in beasts() {
        let r = rest(&g);
        let arms = r.limbs.iter().filter(|l| !l.stand).count();
        let mut w = Walker::new(r);
        let (walk, _, dash) = w.speeds();
        for speed in [0.0, walk, dash] {
            let mut d = Drive::default();
            go(&mut w, &mut d, speed, 1.0, DT, |_, _| {});
            for n in 0..3u8 {
                for aim in [Vec2::new(0.0, f32::NAN), Vec2::new(0.9, 1.6), Vec2::new(-0.9, 0.5)] {
                    let what = format!("{name}, скорость {speed:.1}, удар {n}, куда {aim}");
                    let mut last = None;
                    let next = w.strike(n, aim);
                    assert!((0.15..1.3).contains(&next), "{what}: ждать {next}");
                    let mut cut = 0;
                    let mut by_head = false;
                    let mut far = 0.0f32;
                    go(&mut w, &mut d, speed, 1.6, DT, |w, _| {
                        watch(&what, w, &mut last, &mut seen);
                        cut += w.cuts.len();
                        by_head |= w.cuts.iter().any(|c| c.limb.is_none());
                        let way = Quat::from_rotation_y(aim.x * 0.4) * Vec3::Z;
                        far = w.cuts.iter().map(|c| (c.to - c.root).dot(way)).fold(far, f32::max);
                    });
                    if cut < 3 { seen.bad.push(format!("{what}: ничем не ударил")); }
                    if arms > 0 && !by_head {
                        let most = w.rest.limbs.iter().filter(|l| !l.stand).map(motion::strike::long).fold(0.0, f32::max);
                        if far < if aim.y.is_nan() { 0.55 } else { 0.30 } * most { seen.bad.push(format!("{what}: рука не дошла вперёд, {far:.2} из {most:.2}")); }
                    }
                }
            }
        }
    }
    assert!(seen.bad.is_empty(), "{} бед\n{}", seen.bad.len(), seen.bad.join("\n"));
}

/// Бьют часто, попадают, получают сдачи, прыгают, а кадров мало.
#[test]
fn a_brawl_never_tears_a_beast() {
    let mut seen = Seen { bad: vec![] };
    for (k, (name, g)) in beasts().into_iter().enumerate() {
        let mut w = Walker::new(rest(&g));
        let mut d = Drive::default();
        let jog = w.speeds().1;
        let mut dice = k as u32 * 7919 + 1;
        let mut roll = || { dice = dice.wrapping_mul(1_103_515_245).wrapping_add(12345); (dice >> 16) as f32 / 65536.0 };
        for (dt, turn_most) in [(1.0 / 60.0, true), (1.0 / 24.0, false)] {
            let mut last = None;
            for i in 0..40u8 {
                w.strike(i, Vec2::new(roll() * 2.0 - 1.0, if roll() < 0.3 { f32::NAN } else { roll() * 2.5 }));
                d.air = roll() < 0.2;
                let (speed, long) = (if i % 8 < 4 { jog } else { 0.0 }, 0.05 + 0.4 * roll());
                go(&mut w, &mut d, speed, long, dt, |w, _| {
                    // прыжки здесь начинаются и кончаются как попало, поэтому голову не меряем
                    if turn_most { watch(&format!("{name}, драка"), w, &mut last, &mut seen) }
                    assert!(w.bones.iter().all(|b| b.is_finite()), "{name}: кости не числа");
                });
                if let Some(c) = w.cuts.first().copied() { w.bounce(c.limb, dt * roll(), 0.06); }
                if roll() < 0.4 { w.jolt(Vec3::new(roll() - 0.5, 0.0, roll() - 0.5), roll()); }
            }
        }
    }
    assert!(seen.bad.is_empty(), "{} бед\n{}", seen.bad.len(), seen.bad.join("\n"));
}

/// После удара зверь бежит ровно так же, как бежал бы без него.
#[test]
fn the_arm_comes_back() {
    for (name, g) in beasts() {
        let (mut a, mut b) = (Walker::new(rest(&g)), Walker::new(rest(&g)));
        let (mut da, mut db) = (Drive::default(), Drive::default());
        let jog = a.speeds().1;
        go(&mut a, &mut da, jog, 1.0, DT, |_, _| {});
        go(&mut b, &mut db, jog, 1.0, DT, |_, _| {});
        a.strike(0, Vec2::new(0.0, f32::NAN));
        go(&mut a, &mut da, jog, 2.6, DT, |_, _| {});
        go(&mut b, &mut db, jog, 2.6, DT, |_, _| {});
        for (i, l) in a.rest.limbs.iter().enumerate().filter(|(_, l)| !l.stand) {
            let at = |w: &Walker| w.bones[LIMB + i * PER_LIMB + 2].transform_point3(l.ankle);
            assert!(at(&a).distance(at(&b)) < 0.02, "{name}: рука {i} осталась в стороне на {}", at(&a).distance(at(&b)));
        }
    }
}

/// Рука не проходит сквозь своё туловище глубже, чем лежала там в покое.
#[test]
fn a_strike_goes_around_the_own_body() {
    let mut bad = vec![];
    for (name, g) in beasts() {
        let mut w = Walker::new(rest(&g));
        let mut d = Drive::default();
        for n in 0..3u8 {
            let deep = |w: &Walker| -> f32 {
                w.rest.limbs.iter().enumerate().filter(|(_, l)| !l.stand).map(|(i, l)| {
                    let b = LIMB + i * PER_LIMB;
                    [w.bones[b + 2].transform_point3(l.ball), w.bones[b + 1].transform_point3(l.ankle)].iter().map(|p| w.skin(*p).0).fold(f32::MAX, f32::min)
                }).fold(f32::MAX, f32::min)
            };
            go(&mut w, &mut d, 0.0, 1.5, DT, |_, _| {});
            let still = deep(&w);
            w.strike(n, Vec2::new(0.0, f32::NAN));
            let mut worst = f32::MAX;
            go(&mut w, &mut d, 0.0, 1.2, DT, |w, _| worst = worst.min(deep(w)));
            if worst < still.min(0.0) - 0.09 { bad.push(format!("{name}, удар {n}: в теле на {:.3}, в покое {:.3}", -worst, -still)); }
        }
    }
    assert!(bad.is_empty(), "{} бед\n{}", bad.len(), bad.join("\n"));
}

/// Зверь без единой конечности, только что загруженный из файла, бьёт головой и задевает ею.
#[test]
fn a_worm_hits_with_its_head() {
    let mut r = rest(&beasts()[0].1);
    r.limbs.clear();
    let mut w = Walker::new(Rest::default());
    w.adopt(r);
    let mut d = Drive::default();
    go(&mut w, &mut d, 0.0, 0.5, DT, |_, _| {});
    w.strike(0, Vec2::new(0.0, f32::NAN));
    let mut cuts = 0;
    go(&mut w, &mut d, 0.0, 1.0, DT, |w, _| cuts += w.cuts.len());
    assert!(cuts > 2, "голова ничего не задела");
}
