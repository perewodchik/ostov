//! Удар на самых разных телах: рука не рвётся, не улетает, не лезет в своё тело и в землю и возвращается к бегу.
use creature::glam::{Affine3A, Quat, Vec2, Vec3};
use creature::plan::Piece;
use creature::rig::{Chew, HEAD, LIMB, PER_LIMB, Rest};
use creature::{Creature, Genome, zoo};
use motion::strike::Way;
use motion::{Drive, Walker};
use std::f32::consts::PI;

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
    // те же руки с двумя и тремя суставами
    for k in 0..all.len() {
        if k % 3 == 0 {
            let (name, mut g) = all[k].clone();
            let count = 2 + k / 3 % 2;
            for i in 0..g.pieces.len() {
                g = Creature::new(&g, 0.03).jointed(&g, i, count);
            }
            all.push((format!("{name}, суставов {count}"), g));
        }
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
        for (k, next, p) in l.joints() {
            let gap = b(k).transform_point3(p).distance(b(next).transform_point3(p));
            if gap > 0.03 * w.hip_height().max(1.0) { say(format!("сустав {k} конечности {i} разошёлся на {gap:.3}")); }
        }
        // в укусе ноги просто бегут, их проверяет gait.rs
        if l.stand && (w.blow.way.bites() || !motion::strike::fights(&w.rest, i)) || l.wing() { continue; }
        for k in (0..if l.stand { 2 } else { 4 }).chain(4..4 + l.extra as usize) {
            let m = b(k);
            if !m.is_finite() || (m.matrix3.determinant() - 1.0).abs() > 0.02 { say(format!("кость {k} руки {i} растянута")); }
            if let Some(old) = last {
                let old = old[LIMB + i * PER_LIMB + k];
                let turn = Quat::from_mat3a(&(w.spun.inverse() * m).matrix3).angle_between(Quat::from_mat3a(&old.matrix3));
                if turn > if name.ends_with("драка") { 1.4 } else { 1.1 } { say(format!("кость {k} руки {i} повернулась за кадр на {turn:.2}")); }
            }
        }
        let low = b(if l.stand { 3 } else { 2 }).transform_point3(l.toe).y.min(b(2).transform_point3(l.ball).y);
        if low < -0.05 { say(format!("рука {i} в земле на {low:.2}")); }
    }
    if let Some(old) = last {
        let p = w.rest.nodes[0];
        // обернулся вокруг себя: голова меряется относительно тела
        let jump = (w.spun.inverse() * w.bones[HEAD]).transform_point3(p).distance(old[HEAD].transform_point3(p));
        let neck: f32 = w.rest.nodes[..=w.rest.chest as usize].windows(2).map(|w| w[0].distance(w[1])).sum();
        if jump > 0.20 + 0.09 * neck && !name.ends_with("драка") { say(format!("голова прыгнула на {jump:.2}")); }
    }
    let plain = w.spun.inverse();
    *last = Some(w.bones.iter().map(|b| plain * *b).collect());
}

// звери поделены на три части, чтобы считались разом
#[test]
fn a_strike_keeps_every_arm_whole_1() { whole(0) }

#[test]
fn a_strike_keeps_every_arm_whole_2() { whole(1) }

#[test]
fn a_strike_keeps_every_arm_whole_3() { whole(2) }

fn whole(part: usize) {
    let mut seen = Seen { bad: vec![] };
    for (name, g) in beasts().into_iter().skip(part).step_by(3) {
        let r = rest(&g);
        let arms = r.limbs.iter().filter(|l| l.arm()).count();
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
                    let (mut far, mut aside) = (0.0f32, 0.0f32);
                    go(&mut w, &mut d, speed, 1.6, DT, |w, d| {
                        watch(&what, w, &mut last, &mut seen);
                        cut += w.cuts.len();
                        by_head |= w.blow.way.bites() || w.blow.head_cuts() || w.cuts.iter().any(|c| c.limb.is_none()) && w.blow.way != Way::Tail;
                        if let Some(c) = w.cuts.iter().find(|c| c.limb.is_none()) {
                            let off = (c.to.x - d.pos.x).atan2(c.to.z - d.pos.z) - aim.x;
                            aside = aside.max((off + PI).rem_euclid(2.0 * PI) - PI).max(PI - (off + PI).rem_euclid(2.0 * PI));
                        }
                        let way = Quat::from_rotation_y(aim.x * 0.4) * Vec3::Z;
                        far = w.cuts.iter().map(|c| (c.to - c.root).dot(way)).fold(far, f32::max);
                    });
                    if cut < 3 { seen.bad.push(format!("{what}: ничем не ударил")); }
                    if by_head { seen.bad.push(format!("{what}: бьёт головой")); }
                    if aside > 1.0 { seen.bad.push(format!("{what}: хвост задевает сбоку, {aside:.2}")); }
                    if arms > 0 {
                        let most = w.rest.limbs.iter().filter(|l| l.arm()).map(motion::strike::long).fold(0.0, f32::max);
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
        for (i, l) in a.rest.limbs.iter().enumerate().filter(|(i, l)| l.arm() || motion::strike::fights(&a.rest, *i)) {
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

/// Зверь без единой конечности, только что загруженный из файла, бьёт хвостом с разворота и возвращается носом вперёд.
#[test]
fn a_worm_hits_with_its_tail() {
    let mut r = rest(&beasts()[0].1);
    r.limbs.clear();
    let mut w = Walker::new(Rest::default());
    w.adopt(r);
    let mut d = Drive::default();
    go(&mut w, &mut d, 0.0, 0.5, DT, |_, _| {});
    w.strike(0, Vec2::new(0.0, f32::NAN));
    let mut cuts = 0;
    go(&mut w, &mut d, 0.0, 2.0, DT, |w, _| cuts += w.cuts.len());
    assert!(cuts > 2, "хвост ничего не задел");
    assert!(w.spun == Affine3A::IDENTITY, "остался повёрнут");
}

/// Каждым ртом, какой есть на лотке, на обычной и на длинной шее, и вовсе без рта.
fn biters() -> Vec<(String, Genome)> {
    let mut all = beasts();
    for (b, base) in [("охотник", zoo::hunter()), ("ходок", zoo::strider()), ("пушистый", zoo::fluff())] {
        for look in (0..creature::design::count() as u8).filter(|l| creature::design::design(*l).is_some_and(|d| d.group == creature::design::Group::Mouths)) {
            let mut g = base.clone();
            let i = g.pieces.iter().position(|p| p.design().group == creature::design::Group::Mouths).unwrap();
            let size = g.pieces[i].size;
            g.pieces[i] = Piece { size, u: g.pieces[i].u, dir: g.pieces[i].dir, twin: false, ..Piece::new(look) };
            g.fix(5);
            all.push((format!("{b}, рот {look}"), g));
        }
    }
    all
}

/// Укус: рот долетает до цели и низко, и высоко, в землю не входит, голова не рвётся, руки ни при чём.
#[test]
fn a_bite_reaches_and_stays_above_ground() {
    let mut seen = Seen { bad: vec![] };
    let mut kinds = std::collections::HashSet::new();
    let mut runs = (0, 0);
    for (name, g) in biters() {
        let mut w = Walker::new(rest(&g));
        let Some(m) = w.rest.maw else { continue };
        kinds.insert(format!("{:?}", m.chew));
        let jog = w.speeds().1;
        let tall = w.rest.nodes[0].y;
        let mut d = Drive::default();
        for speed in [0.0, jog] {
            go(&mut w, &mut d, speed, 1.0, DT, |_, _| {});
            for aim in [Vec2::new(0.0, f32::NAN), Vec2::new(0.0, 0.1), Vec2::new(0.5, 0.6), Vec2::new(-0.5, 1.2), Vec2::new(0.0, tall)] {
                let what = format!("{name}, {:?}, скорость {speed:.1}, куда {aim}", m.chew);
                let still = w.bones[m.bone].transform_point3(m.tip);
                let mut last = None;
                let next = w.bite(0, aim);
                assert!((0.12..1.8).contains(&next), "{what}: ждать {next}");
                let (mut cut, mut far, mut near, mut low, mut fast) = (0, f32::MIN, f32::MAX, f32::MAX, 0.0f32);
                let mut was: Option<Vec3> = None;
                go(&mut w, &mut d, speed, 2.6, DT, |w, d| {
                    watch(&what, w, &mut last, &mut seen);
                    let tip = w.bones[m.bone].transform_point3(m.tip);
                    if w.blow.on {
                        low = low.min(tip.y - still.y.min(0.8 * m.r));
                        if let Some(was) = was { fast = fast.max(tip.distance(was)); }
                    }
                    was = Some(tip);
                    for c in &w.cuts {
                        assert!(c.limb.is_none(), "{what}: кусает рукой");
                        cut += 1;
                        let p = Quat::from_rotation_y(-d.yaw) * (c.to - d.pos);
                        far = far.max(p.z);
                        if !aim.y.is_nan() { near = near.min((p.y - aim.y).abs()); }
                    }
                });
                if cut < 3 { seen.bad.push(format!("{what}: ничего не задел")); }
                if low < -0.03 { seen.bad.push(format!("{what}: рот в земле на {low:.2}")); }
                if m.chew != Chew::Trunk && speed == 0.0 && aim.y.is_nan() && far < m.tip.z { seen.bad.push(format!("{what}: не дошёл вперёд, {far:.2} из {:.2}", m.tip.z)); }
                if fast > 1.0 { seen.bad.push(format!("{what}: рот прыгнул за кадр на {fast:.2}")); }
                if speed == 0.0 && !aim.y.is_nan() {
                    runs.0 += 1;
                    if near > 0.25 { runs.1 += 1; println!("{what}: мимо по высоте на {near:.2}"); }
                }
            }
        }
    }
    assert!(seen.bad.is_empty(), "{} бед\n{}", seen.bad.len(), seen.bad.join("\n"));
    assert_eq!(kinds.len(), 3, "не все рты проверены: {kinds:?}");
    println!("по высоте мимо {} из {}", runs.1, runs.0);
    assert!(runs.1 * 10 < runs.0, "по высоте мимо {} из {}", runs.1, runs.0);
}

/// Без рта кусать нечем: кивнул, никого не задел.
#[test]
fn no_mouth_no_bite() {
    let mut g = zoo::hunter();
    let i = g.pieces.iter().position(|p| p.design().group == creature::design::Group::Mouths).unwrap();
    g.pieces.truncate(i);
    let mut w = Walker::new(rest(&g));
    assert!(w.rest.maw.is_none());
    let mut d = Drive::default();
    go(&mut w, &mut d, 0.0, 0.5, DT, |_, _| {});
    w.bite(0, Vec2::new(0.0, 0.5));
    assert!(w.blow.on && w.blow.way == motion::strike::Way::Huff);
    go(&mut w, &mut d, 0.0, 1.0, DT, |w, _| assert!(w.cuts.is_empty()));
}

/// Рот раскрывается перед укусом, смыкается к его концу и возвращается; на голос открывается и закрывается сам.
#[test]
fn the_jaw_opens_and_shuts() {
    use creature::rig::{Chew, LOOSE};
    let mut tried = 0;
    for (name, g) in biters() {
        let mut w = Walker::new(rest(&g));
        let Some(m) = w.rest.maw.filter(|m| m.chew != Chew::Trunk) else { continue };
        let Some(k) = w.rest.loose.iter().position(|l| l.jaw.is_some() && l.own == m.bone) else { panic!("{name}: рот без челюсти") };
        tried += 1;
        let l = w.rest.loose[k];
        let (axis, rest_turn) = (l.jaw.unwrap().axis, -l.jaw.unwrap().ajar);
        // на сколько челюсть повёрнута относительно черепа, в плюс открыта
        let open = |w: &Walker| {
            let q = Quat::from_mat3a(&(w.bones[l.own].inverse() * w.bones[LOOSE + k]).matrix3);
            2.0 * Vec3::new(q.x, q.y, q.z).dot(axis).atan2(q.w) - rest_turn
        };
        let mut d = Drive::default();
        let mut idle = 0.0f32;
        go(&mut w, &mut d, 0.0, 0.5, 1.0 / 60.0, |w, _| idle = idle.max(open(w).abs()));
        assert!(idle < 1e-3, "{name}: рот сам открылся на {idle}");
        w.bite(0, Vec2::ZERO);
        let (mut most, mut at, mut last, mut end) = (0.0f32, 0, 0.0, 0.0f32);
        let mut n = 0;
        go(&mut w, &mut d, 0.0, 4.0, 1.0 / 60.0, |w, _| {
            let now = open(w);
            assert!((now - last).abs() < 0.45, "{name}: челюсть прыгнула с {last} на {now}");
            if now > most { (most, at) = (now, n) }
            (last, end, n) = (now, now, n + 1);
        });
        assert!(most > 0.35, "{name}: рот раскрылся только на {most}");
        assert!(at < 90 && end.abs() < 1e-3, "{name}: рот остался открыт на {end}");
        w.say(1.0, 0.8);
        let (mut most, mut end) = (0.0f32, 0.0);
        go(&mut w, &mut d, 0.0, 1.0, 1.0 / 60.0, |w, _| { end = open(w); most = most.max(end) });
        assert!(most > 0.35 && end.abs() < 1e-3, "{name}: на рыке {most}, после {end}");
    }
    assert!(tried >= 3, "ртов с челюстью проверено всего {tried}");
}

/// Кто чем бьёт: связка из трёх разных ударов, и ни одного ртом.
#[test]
fn every_body_has_its_own_combo() {
    let mut all = std::collections::HashMap::new();
    for (name, g) in beasts() {
        let mut w = Walker::new(rest(&g));
        let mut combo = vec![];
        for n in 0..3u8 {
            w.strike(n, Vec2::new(0.0, f32::NAN));
            combo.push((w.blow.way, w.blow.side as i32));
            assert!(!w.blow.way.bites(), "{name}: левой кнопкой кусает");
        }
        assert!(combo[0] != combo[1] && combo[1] != combo[2], "{name}: связка повторяется {combo:?}");
        all.entry(format!("{:?}", motion::strike::tool(&w.rest))).or_insert_with(Vec::new).push(name);
    }
    for (tool, who) in &all { println!("{tool}: {} {:?}", who.len(), &who[..who.len().min(6)]); }
    for t in ["Arm", "Paw", "Kick"] { assert!(all.contains_key(t), "никто не бьёт: {t}"); }
}
