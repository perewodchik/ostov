//! День на берегу без картинки: кто чем был занят. `cargo run --profile quick --example day -p life [минут] [зерно]`
use glam::Vec3;
use life::*;
use std::collections::BTreeMap;

fn main() {
    let arg = |i: usize, d: f32| std::env::args().nth(i).and_then(|a| a.parse().ok()).unwrap_or(d);
    let (long, seed) = (arg(1, 22.0), arg(2, 1.0) as u32);
    let t0 = std::time::Instant::now();
    let mut w = Wild::new(seed);
    println!("создан за {:.0} мс, зверей {}, гнёзд {}", t0.elapsed().as_secs_f32() * 1e3, w.shot(None).beasts.len(), nests().len());
    for n in nests() {
        println!("  гнездо {:9} ({:6.1}, {:6.1}) от начала {:4.0} м", kind(n.kind).name, n.at.x, n.at.z, n.at.with_y(0.0).length());
    }
    let mut dishes: BTreeMap<String, u32> = BTreeMap::new();
    for f in w.foods().1 {
        *dishes.entry(format!("{:?}", f.dish)).or_default() += 1;
    }
    println!("еда {dishes:?}");
    // игрок стоит у начала и иногда прогуливается
    let walk = std::env::args().any(|a| a == "walk");
    let mut folk = [Folk::default(); PLAYERS];
    let mut share: BTreeMap<(u8, String), f32> = BTreeMap::new();
    let mut total = [0.0f32; 8];
    let mut deeds: BTreeMap<String, u32> = BTreeMap::new();
    let dt = 0.05;
    let n = (long * 60.0 / dt) as usize;
    let mut twist = [(0.0f32, 0.0f32); 8];
    let mut was: BTreeMap<u8, (u8, f32)> = BTreeMap::new();
    let (mut work, mut most) = (0.0f64, 0);
    for i in 0..n {
        let t = i as f32 * dt;
        let hour = 10.0 + t / 1200.0 * 24.0;
        if walk {
            let a = t * 0.05;
            let p = Vec3::new(a.sin(), 0.0, a.cos()) * 14.0;
            folk[0] = Folk { on: true, at: p, vel: Vec3::new(a.cos(), 0.0, -a.sin()) * 0.7, kilos: 90.0, high: 1.2, wide: 0.25, mouth: 4, sharp: 0.3, ..Default::default() };
        }
        let c = std::time::Instant::now();
        w.step(dt, &folk, hour, 0.0);
        work += c.elapsed().as_secs_f64();
        for d in w.deeds() {
            let name = format!("{d:?}");
            let name = name.split([' ', '{']).next().unwrap().to_string() + &match d { Deed::Cry { what, .. } => format!(" {what}"), Deed::Gift { gift, .. } => format!(" {gift:?}"), Deed::Struck { who: 0, by, .. } => format!(" игрока {}", w.shot(None).beasts.iter().find(|b| b.id + 10 == by).map_or("?", |b| kind(b.kind).name)), _ => String::new() };
            *deeds.entry(name).or_default() += 1;
        }
        // виляет ли: сколько раз в минуту идущий поворачивает обратно больше чем на десять градусов
        for b in w.shot(None).beasts.iter().filter(|b| b.act == Act::Walk) {
            let e = was.entry(b.id).or_insert((b.yaw, 0.0));
            let d = b.yaw.wrapping_sub(e.0) as i8 as f32;
            twist[b.kind as usize].0 += dt;
            if d.signum() == e.1 && d != 0.0 {
                e.0 = b.yaw;
            } else if d.abs() > 7.0 {
                twist[b.kind as usize].1 += f32::from(e.1 != 0.0);
                *e = (b.yaw, d.signum());
            }
        }
        if i % 20 == 0 {
            let s = w.shot(None);
            most = most.max(s.beasts.len());
            for b in &s.beasts {
                *share.entry((b.kind, format!("{:?}", b.act))).or_default() += 1.0;
                total[b.kind as usize] += 1.0;
            }
            if i % 2400 == 0 {
                let mut per = [0; 8];
                s.beasts.iter().for_each(|b| per[b.kind as usize] += 1);
                let near = s.beasts.iter().filter(|b| (b.at[0] as f32).hypot(b.at[1] as f32) < 2500.0).count();
                println!("{:4.1} мин, {:04.1} ч: {per:?} всего {}, ближе 25 м {near}, хп {}", t / 60.0, hour % 24.0, s.beasts.len(), s.folk[0].hp);
            }
        }
    }
    for k in 0..8u8 {
        let mut v: Vec<_> = share.iter().filter(|(a, _)| a.0 == k).map(|(a, n)| (n / total[k as usize] * 100.0, &a.1)).collect();
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        println!("{:9} {}", kind(k).name, v.iter().map(|(p, a)| format!("{a} {p:.1}")).collect::<Vec<_>>().join(", "));
    }
    println!("смен стороны поворота в минуту шага: {}", twist.iter().enumerate().map(|(k, t)| format!("{} {:.0}", kind(k as u8).name, t.1 / t.0 * 60.0)).collect::<Vec<_>>().join(", "));
    println!("случаи {deeds:?}\nпогонь {} добыто {} родилось {} пришло {} ушло {}, больше всего {most}\nшаг {:.3} мс", w.tally[4], w.tally[0], w.tally[1], w.tally[2], w.tally[3], work * 1e3 / n as f64);
}
