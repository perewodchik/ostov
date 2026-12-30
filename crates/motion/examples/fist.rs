//! Путь кулака по кадрам: cargo run --release -p motion --example fist -- /tmp/zver12 0 0.79
use creature::glam::{Vec2, Vec3};
use creature::rig::Rest;
use creature::{Creature, Genome};
use motion::{Drive, Walker, strike};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let g = match a[1].parse::<usize>() {
        Ok(i) => creature::zoo::all()[i].clone(),
        _ => Genome::from_bytes(&std::fs::read(&a[1]).unwrap()).unwrap(),
    };
    let r = Rest { kilos: 150.0, ..Rest::new(&g, &Creature::new(&g, 0.02)) };
    let y: f32 = a.get(3).map_or(f32::NAN, |s| s.parse().unwrap());
    for l in r.limbs.iter().filter(|l| !l.stand) {
        println!("рука: плечо {:.2} длина {:.2} кисть {:.2}", l.hip, strike::long(l), l.ankle.distance(l.toe));
    }
    println!("грудь {:.2} морда {:.2} достаёт на {y}: {:.2}", r.nodes[r.chest as usize], r.snout.0, strike::reach(&r, y));
    let mut w = Walker::new(r);
    let step = |w: &mut Walker| { let n = w.probes(&Drive::default()).len(); w.step(1.0 / 60.0, &Drive::default(), &vec![0.0; n]) };
    for _ in 0..60 { step(&mut w); }
    let next = w.strike(a[2].parse().unwrap(), Vec2::new(0.0, y));
    println!("снова через {next:.2}");
    for i in 0..60 {
        step(&mut w);
        for c in &w.cuts { println!("{:.3} c  {:?} кулак {:.2} от плеча {:.2} {}", i as f32 / 60.0, c.limb, c.to, c.to - c.root, if c.low { "земля" } else { "" }); }
    }
    let _ = Vec3::ZERO;
}
