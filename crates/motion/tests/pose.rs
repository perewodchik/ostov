//! Позы и жесты на любых телах: кости целы, ничего не прыгает и не уходит в землю, а потом зверь встаёт таким же, каким был.
use creature::glam::{Affine3A, Quat, Vec3};
use creature::rig::{Chew, HEAD, LIMB, LOOSE, PER_LIMB, Rest};
use creature::{Creature, Genome, Mesh, wild, zoo};
use motion::{Ask, Drive, Walker};
use std::sync::OnceLock;

const DT: f32 = 1.0 / 60.0;

fn beasts() -> &'static Vec<(String, Rest)> {
    static ALL: OnceLock<Vec<(String, Rest)>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all: Vec<(String, Genome)> = vec![];
        let mut add = |name: &str, g: Vec<Genome>| all.extend(g.into_iter().enumerate().map(|(i, g)| (format!("{name} {i}"), g)));
        add("зверь", zoo::all().to_vec());
        add("ещё", wild::more().to_vec());
        add("летун", vec![wild::flyer().clone()]);
        add("наряженный", wild::dressed().to_vec());
        add("нелепый", zoo::freaks());
        add("случайный", (0..40).map(Genome::surprise).collect());
        add("дикий", (0..40).map(Genome::wild).collect());
        all.into_iter().map(|(name, mut g)| {
            g.fix(5);
            let c = Creature::new(&g, 0.02);
            let (kilos, heart, nose) = Mesh::build(&c, 0.05, true).weigh(&c);
            (name, Rest { kilos, heart, nose, ..Rest::new(&g, &c) })
        }).collect()
    })
}

fn asks() -> [(&'static str, Ask); 10] {
    let z = Ask::default();
    [
        ("нагнулся", Ask { stoop: 1.0, chew: 1.0, ..z }),
        ("пасётся", Ask { stoop: 1.0, chew: 1.0, easy: 1.0, ..z }),
        ("куст", Ask { stoop: 1.0, stoop_y: 0.6, ..z }),
        ("лёг", Ask { lie: 1.0, ..z }),
        ("спит", Ask { lie: 1.0, sleep: 1.0, ..z }),
        ("упал", Ask { limp: 1.0, ..z }),
        ("крадётся", Ask { crouch: 1.0, ..z }),
        ("пугает", Ask { bristle: 1.0, ..z }),
        ("жуёт", Ask { chew: 1.0, ..z }),
        ("всё сразу", Ask { stoop: 1.0, stoop_y: 0.3, crouch: 0.6, bristle: 0.7, chew: 1.0, ..z }),
    ]
}

fn step(w: &mut Walker, d: &mut Drive, speed: f32, hill: &dyn Fn(Vec3) -> f32) {
    let now = d.vel.with_y(0.0).length();
    d.vel = Quat::from_rotation_y(d.yaw) * Vec3::Z * (now + (speed - now).clamp(-8.0 * DT, 8.0 * DT));
    d.pos += d.vel * DT;
    d.pos.y = hill(d.pos);
    let ground: Vec<f32> = w.probes(d).into_iter().map(hill).collect();
    w.step(DT, d, &ground);
}

/// Самое худшее за всё время, чтобы видеть, кто и где.
#[derive(Default)]
struct Worst(Vec<(&'static str, f32, f32, String)>);

impl Worst {
    fn see(&mut self, what: &'static str, v: f32, most: f32, who: &dyn Fn() -> String) {
        if !(v <= most) {
            match self.0.iter_mut().find(|o| o.0 == what && o.3 == who()) {
                Some(o) if o.1 < v => o.1 = v,
                Some(_) => {}
                None => self.0.push((what, v, most, who())),
            }
        }
    }

    fn done(mut self) {
        self.0.sort_by(|a, b| (b.1 / b.2).total_cmp(&(a.1 / a.2)));
        assert!(self.0.is_empty(), "{} бед\n{}", self.0.len(), self.0.iter().take(3000).map(|b| format!("{}: {:.3} при {:.3}: {}", b.0, b.1, b.2, b.3)).collect::<Vec<_>>().join("\n"));
    }
}

fn check(w: &Walker, d: &Drive, last: &mut Option<Vec<Affine3A>>, hill: &dyn Fn(Vec3) -> f32, soft: f32, up: bool, worst: &mut Worst, who: &dyn Fn() -> String) {
    let r = &w.rest;
    // на склоне передняя нога, вставая, на миг складывается впритык, и локоть проскакивает быстрее
    let slope = soft > 0.05;
    let world = |p: Vec3| d.pos + Quat::from_rotation_y(d.yaw) * p;
    let under = |p: Vec3| { let p = world(p); hill(p) - p.y };
    if !w.bones.iter().all(|b| b.is_finite()) {
        worst.see("не число", 9.0, 0.0, who);
        return;
    }
    for (i, l) in r.limbs.iter().enumerate() {
        let b = |k: usize| w.bones[LIMB + i * PER_LIMB + k];
        for (k, next, p) in l.joints() {
            worst.see("сустав разошёлся", b(k).transform_point3(p).distance(b(next).transform_point3(p)), 0.03 * w.hip_height().max(1.0), who);
        }
        if l.host.is_some() { continue; }
        // подушечка в покое стоит на высоте ball.y, а рука и лежачая нога касаются земли толщиной кисти
        let ball = b(if l.stand { 3 } else { 2 }).transform_point3(l.ball);
        worst.see(if l.stand { "стопа в земле" } else { "кисть в земле" }, under(ball) + if l.stand && up { l.ball.y } else { 0.0 }, 0.03 + soft, who);
        // у кого ноги своего веса не держат, тот и без всякой позы волочит колени
        if w.stance.fall > 0.35 { continue; }
        worst.see("колено в земле", under(b(0).transform_point3(l.knee)), 0.03 + soft, who);
        worst.see("пятка в земле", under(b(2).transform_point3(l.ankle)), 0.03 + soft, who);
    }
    for (i, (n, g)) in r.nodes.iter().zip(&r.girth).enumerate() {
        let m = &w.bones[i];
        let tall = ((g.x * m.matrix3.x_axis.y).powi(2) + (g.y * m.matrix3.y_axis.y).powi(2)).sqrt();
        worst.see("тело в земле", under(m.transform_point3(*n)) + tall, 0.05 + 1.5 * soft, who);
    }
    let maw = r.maw.filter(|m| m.chew != Chew::Trunk).map_or(w.bones[HEAD].transform_point3(r.snout.0), |m| w.bones[m.bone].transform_point3(m.tip));
    worst.see("рот в земле", under(maw), 0.03 + soft, who);
    if let Some(old) = last {
        for (b, m) in w.bones.iter().enumerate().take(LOOSE) {
            let turn = Quat::from_mat3a(&m.matrix3).normalize().angle_between(Quat::from_mat3a(&old[b].matrix3).normalize());
            if b < LIMB || (b - LIMB) / PER_LIMB < r.limbs.len() {
                // у кого ноги своего веса не держат, у того они и на ходу подламываются как попало
                if w.stance.fall < 0.35 || b < LIMB { worst.see("кость повернулась за кадр", turn, if b < LIMB { 0.42 } else if slope { 1.5 } else { 1.1 }, who); }
            }
            if b < LIMB {
                let p = if b == HEAD { r.nodes[0] } else { r.nodes[b.min(r.nodes.len() - 1)] };
                // длинная шея и хвост на конце быстрее спины
                let far = 0.15 + 0.07 * p.distance(r.nodes[r.hip as usize]);
                worst.see("позвонок прыгнул", m.transform_point3(p).distance(old[b].transform_point3(p)), far, who);
            }
        }
    }
    *last = Some(w.bones.clone());
}

/// Как стоит сейчас, если перестать дышать и махать хвостом: место груди, таза и черепа.
fn stand(w: &mut Walker, d: &mut Drive, hill: &dyn Fn(Vec3) -> f32) -> Vec<Vec3> {
    let mut sum = [Vec3::ZERO; 3];
    let r = w.rest.clone();
    for _ in 0..240 {
        step(w, d, 0.0, hill);
        for (s, (b, n)) in sum.iter_mut().zip([(HEAD, 0), (r.chest as usize, r.chest as usize), (r.hip as usize, r.hip as usize)]) {
            *s += w.bones[b].transform_point3(r.nodes[n]) / 240.0;
        }
    }
    sum.to_vec()
}

fn run(slope: f32, bumps: f32) {
    let hill = move |p: Vec3| p.z * slope + p.x * 0.4 * slope + bumps * (p.z * 1.6).sin() * (p.x * 1.1).cos();
    // под коленом и пяткой на склоне земля не меряется, а считается по наклону тела
    let soft = if slope != 0.0 { 0.06 } else if bumps > 0.0 { 0.035 } else { 0.0 };
    let mut worst = Worst::default();
    for (name, r) in beasts() {
        for (pose, ask) in asks() {
            let mut w = Walker::new(r.clone());
            let mut d = Drive::default();
            for _ in 0..90 { step(&mut w, &mut d, 0.0, &hill); }
            let was = if slope == 0.0 && bumps == 0.0 { stand(&mut w, &mut d, &hill) } else { vec![] };
            let mut last = None;
            let slow = if matches!(pose, "крадётся" | "нагнулся" | "пасётся") { 0.5 * w.speeds().0 } else { 0.0 };
            // просит, бросает на полпути, просит снова и держит
            for (secs, on, speed) in [(0.3, true, 0.0), (0.15, false, 0.0), (2.2, true, 0.0), (0.8, true, slow), (1.8, false, 0.0)] {
                w.ask = if on { ask } else { Ask::default() };
                for k in 0..(secs / DT) as usize {
                    step(&mut w, &mut d, speed, &hill);
                    let t = k as f32 * DT;
                    check(&w, &d, &mut last, &hill, soft, ask.lie.max(ask.limp) == 0.0 || secs == 1.8 && t > 1.2, &mut worst, &|| format!("{name}, {pose}, фаза {secs}"));
                    // к концу долгой фазы поза должна быть видна
                    if secs == 2.2 && t > 2.1 { reached(&w, &d, &ask, &hill, &mut worst, &|| format!("{name}, {pose}")); }
                }
            }
            if !was.is_empty() {
                for (a, b) in was.iter().zip(stand(&mut w, &mut d, &hill)) {
                    worst.see("не вернулся", a.distance(b), 0.05, &|| format!("{name}, {pose}"));
                }
            }
        }
    }
    worst.done();
}

fn reached(w: &Walker, d: &Drive, ask: &Ask, hill: &dyn Fn(Vec3) -> f32, worst: &mut Worst, who: &dyn Fn() -> String) {
    let r = &w.rest;
    let up = |p: Vec3| { let p = d.pos + p; p.y - hill(p) };
    let mid = ((r.chest + r.hip) * 0.5) as usize;
    let belly = {
        let m = &w.bones[mid];
        let g = r.girth[mid];
        up(m.transform_point3(r.nodes[mid])) - ((g.x * m.matrix3.x_axis.y).powi(2) + (g.y * m.matrix3.y_axis.y).powi(2)).sqrt()
    };
    if ask.lie.max(ask.limp) > 0.0 { worst.see("висит над землёй", belly, 0.12 + 0.12 * r.girth[mid].y, who); }
    if ask.stoop == 1.0 && ask.stoop_y == 0.0 && ask.crouch == 0.0 {
        let tip = match r.maw {
            Some(m) => w.bones[m.bone].transform_point3(m.tip),
            None => w.bones[HEAD].transform_point3(r.snout.0),
        };
        worst.see("рот не достал", up(tip), 0.10 + 0.20 * ask.easy + 2.0 * r.maw.map_or(r.snout.1, |m| m.r), who);
    }
}

#[test]
fn poses_hold_on_the_flat() { run(0.0, 0.0) }

#[test]
fn poses_hold_on_a_slope() { run(0.25, 0.0) }

#[test]
fn poses_hold_on_bumps() { run(0.0, 0.10) }

/// Любой жест стоя и на ходу, один поверх другого, кончается в срок и ничего после себя не оставляет.
#[test]
fn gestures_come_and_go() {
    let hill = |_: Vec3| 0.0;
    let mut worst = Worst::default();
    for (name, r) in beasts() {
        let mut w = Walker::new(r.clone());
        let mut d = Drive::default();
        for _ in 0..90 { step(&mut w, &mut d, 0.0, &hill); }
        let was = stand(&mut w, &mut d, &hill);
        let walk = w.speeds().0;
        for kind in 0..6u8 {
            for (speed, cut) in [(0.0, false), (walk, false), (0.0, true)] {
                let mut last = None;
                w.gesture(kind);
                assert!(w.gesturing());
                for k in 0..110 {
                    if cut && k == 25 { w.gesture((kind + 1) % 6) }
                    step(&mut w, &mut d, speed, &hill);
                    check(&w, &d, &mut last, &hill, 0.0, true, &mut worst, &|| format!("{name}, жест {kind}, скорость {speed:.1}, перебит {cut}"));
                    if !cut { assert!(!w.gesturing() || k < 98, "{name}: жест {kind} не кончился"); }
                }
                for _ in 0..30 { step(&mut w, &mut d, 0.0, &hill); }
            }
        }
        for (a, b) in was.iter().zip(stand(&mut w, &mut d, &hill)) {
            worst.see("не вернулся", a.distance(b), 0.05, &|| name.clone());
        }
    }
    worst.done();
}

/// Валится, пока летит от удара, бьёт из любой позы, теряет сознание на бегу.
#[test]
fn a_mess_of_everything_stays_whole() {
    let hill = |_: Vec3| 0.0;
    let mut worst = Worst::default();
    for (n, (name, r)) in beasts().iter().enumerate() {
        let mut w = Walker::new(r.clone());
        let mut d = Drive::default();
        let dash = w.speeds().2;
        let mut last = None;
        for k in 0..900usize {
            if k % 70 == 0 {
                let pick = (k / 70 * 7 + n) % 11;
                w.ask = asks().get(pick).map_or(Ask::default(), |a| a.1);
            }
            if k % 53 == 0 { w.gesture((k / 53 % 6) as u8); }
            // удар в прыжке приседает рывком и без всяких поз, это забота удара
            if k % 97 == 0 && (40..120).contains(&(k % 200)) { w.strike((k / 97) as u8, creature::glam::Vec2::new(0.3, 0.6)); }
            if k % 131 == 0 { w.jolt(Vec3::new(1.0, 0.0, 0.2), 1.0); }
            let fly = (k % 200) as f32 * DT;
            d.air = fly < 0.6;
            let speed = if k % 300 < 150 && w.ask.limp == 0.0 && w.ask.lie == 0.0 { dash * 0.5 } else { 0.0 };
            d.vel = Vec3::new(0.0, if d.air { 3.0 - 10.0 * fly } else { 0.0 }, d.vel.z + (speed - d.vel.z).clamp(-0.3, 0.3));
            d.pos += d.vel * DT;
            d.pos.y = if d.air { (3.0 * fly - 5.0 * fly * fly).max(0.0) } else { 0.0 };
            let ground: Vec<f32> = w.probes(&d).into_iter().map(hill).collect();
            w.step(DT, &d, &ground);
            assert!(w.bones.iter().all(|b| b.is_finite()), "{name}: кадр {k}");
            for (i, l) in w.rest.limbs.iter().enumerate() {
                for (a, b, p) in l.joints() {
                    let gap = w.bones[LIMB + i * PER_LIMB + a].transform_point3(p).distance(w.bones[LIMB + i * PER_LIMB + b].transform_point3(p));
                    worst.see("сустав разошёлся", gap, 0.04 * w.hip_height().max(1.0), &|| name.clone());
                }
            }
            if let Some(old) = &last {
                let old: &Vec<Affine3A> = old;
                for b in 0..LIMB {
                    let p = if b == HEAD { w.rest.nodes[0] } else { w.rest.nodes[b.min(w.rest.nodes.len() - 1)] };
                    worst.see("позвонок прыгнул", (w.spun.inverse() * w.bones[b]).transform_point3(p).distance(old[b].transform_point3(p)), 0.40 + 0.13 * p.distance(w.rest.nodes[w.rest.hip as usize]), &|| name.clone());
                }
            }
            // ударил хвостом с разворота: сам поворот прыжком не считается
            let plain = w.spun.inverse();
            last = Some(w.bones.iter().map(|b| plain * *b).collect());
        }
    }
    worst.done();
}
