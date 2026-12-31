//! Земля твёрдая для всего тела: что бы зверь ни делал, туловище и голова не уходят в неё.
use creature::glam::{Quat, Vec2, Vec3};
use creature::plan::Piece;
use creature::rig::{HEAD, Rest};
use creature::{Creature, Genome, zoo};
use motion::{Drive, Walker};

const DT: f32 = 1.0 / 60.0;

fn rest(g: &Genome) -> Rest {
    let c = Creature::new(g, 0.02);
    let (kilos, heart, nose) = creature::Mesh::build(&c, 0.05, true).weigh(&c);
    Rest { kilos, heart, nose, ..Rest::new(g, &c) }
}

fn beasts() -> Vec<(String, Genome)> {
    let mut all: Vec<(String, Genome)> = zoo::all().iter().enumerate().map(|(i, g)| (format!("зверь {i}"), g.clone())).collect();
    all.extend(zoo::freaks().into_iter().enumerate().map(|(i, g)| (format!("нелепый {i}"), g)));
    all.extend((0..24).map(|i| (format!("случайный {i}"), Genome::surprise(i))));
    all.extend((0..24).map(|i| (format!("дикий {i}"), Genome::wild(i))));
    for (b, base) in [("охотник", zoo::hunter()), ("ходок", zoo::strider())] {
        for (size, u) in [(2.2, 3.0), (2.5, 1.0), (0.45, 3.0)] {
            all.push((format!("{b}, рука в {size} у {u}"), base.clone().with_piece(Piece { u, dir: Vec3::new(0.9, 0.2, 0.0), size, ..Piece::new(31) }, 5)));
        }
    }
    all.iter_mut().for_each(|g| g.1.fix(5));
    all
}

/// Насколько самое глубокое место туловища и головы ниже земли, м.
fn deep(w: &Walker, d: &Drive, hill: &dyn Fn(Vec3) -> f32) -> (f32, usize) {
    let r = &w.rest;
    let turn = Quat::from_rotation_y(d.yaw);
    let mut worst = (f32::MIN, 0);
    for (i, (n, g)) in r.nodes.iter().zip(&r.girth).enumerate() {
        let m = &w.bones[i];
        let y = m.matrix3.y_axis.y;
        let x = m.matrix3.x_axis.y;
        let p = d.pos + turn * m.transform_point3(*n);
        let low = p.y - ((g.x * x).powi(2) + (g.y * y).powi(2)).sqrt();
        let v = hill(p) - low;
        if v > worst.0 { worst = (v, i); }
    }
    let p = d.pos + turn * w.bones[HEAD].transform_point3(r.snout.0);
    let v = hill(p) - (p.y - r.snout.1);
    if v > worst.0 { worst = (v, 99); }
    worst
}

fn go(w: &mut Walker, d: &mut Drive, speed: f32, secs: f32, hill: &dyn Fn(Vec3) -> f32, mut see: impl FnMut(&Walker, &Drive)) {
    for _ in 0..(secs / DT) as usize {
        let now = d.vel.length() + (speed - d.vel.length()).clamp(-20.0 * DT, 14.0 * DT);
        d.vel = Quat::from_rotation_y(d.yaw) * Vec3::Z * now;
        d.pos += d.vel * DT;
        d.pos.y = hill(d.pos);
        let ground: Vec<f32> = w.probes(d).into_iter().map(hill).collect();
        w.step(DT, d, &ground);
        see(w, d);
    }
}

#[test]
fn nothing_sinks_on_the_flat() { check(0.0, 0.0) }

#[test]
fn nothing_sinks_uphill() { check(0.35, 0.0) }

#[test]
fn nothing_sinks_downhill() { check(-0.35, 0.0) }

#[test]
fn nothing_sinks_on_bumps() { check(0.0, 0.12) }

fn check(slope: f32, bumps: f32) {
    let mut bad = vec![];
    for (name, g) in beasts() {
        let r = rest(&g);
        {
            let hill = move |p: Vec3| p.z * slope + bumps * (p.z * 1.6).sin();
            let mut w = Walker::new(r.clone());
            let mut d = Drive::default();
            let dash = w.speeds().2;
            for speed in [0.0, dash] {
                go(&mut w, &mut d, speed, 0.8, &hill, |_, _| {});
                for n in 0..6u8 {
                    let aim = Vec2::new([0.0, 0.8, -0.8][n as usize % 3], [f32::NAN, 0.2, 2.0][n as usize / 2]);
                    w.strike(n, aim);
                    if n % 2 == 1 { w.jolt(Vec3::new(0.6, 0.0, 0.8), 1.0); }
                    let mut most = (0.0f32, 0);
                    go(&mut w, &mut d, speed, 1.1, &hill, |w, d| { let v = deep(w, d, &hill); if v.0 > most.0 { most = v; } });
                    // высота под позвонком известна с прошлого кадра, на крутом склоне это ещё сантиметр-два
                    if most.0 > 0.08 { bad.push((most.0, format!("{name}, склон {slope}, кочки {bumps}, скорость {speed:.1}, удар {n}: позвонок {} в земле на {:.2}", most.1, most.0))); }
                }
            }
        }
    }
    bad.sort_by(|a, b| b.0.total_cmp(&a.0));
    assert!(bad.is_empty(), "{} бед\n{}", bad.len(), bad.iter().take(40).map(|b| b.1.clone()).collect::<Vec<_>>().join("\n"));
}
