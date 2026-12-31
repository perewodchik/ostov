//! Докуда на самом деле достаёт укус на разной высоте: cargo run --release -p motion --example bite
use creature::glam::{Vec2, Vec3};
use creature::rig::Rest;
use creature::{Creature, Genome, zoo};
use motion::{Drive, Walker, strike};

fn main() {
    let mut all: Vec<(String, Genome)> = (0..3).map(|i| (format!("p{i}"), zoo::all()[i].clone())).collect();
    all.extend([2, 6, 9, 10, 11, 14, 16, 17, 20].map(|i| (format!("s{i}"), Genome::wild(i))));
    for (name, g) in all {
        let r = Rest { kilos: 150.0, ..Rest::new(&g, &Creature::new(&g, 0.02)) };
        let Some(m) = r.maw else { continue };
        println!("{name} {:?}, конец рта {:.2}", m.chew, m.tip);
        for y in [f32::NAN, 0.1, 0.4, 0.7, 1.0, 1.4, 1.8] {
            let mut w = Walker::new(r.clone());
            let d = Drive::default();
            let step = |w: &mut Walker| { let n = w.probes(&d).len(); w.step(1.0 / 60.0, &d, &vec![0.0; n]) };
            for _ in 0..40 { step(&mut w); }
            let next = w.bite(0, Vec2::new(0.0, y));
            let mut best = (f32::MAX, Vec3::ZERO);
            let mut far = Vec3::ZERO;
            for _ in 0..100 {
                step(&mut w);
                for c in &w.cuts {
                    let p = c.to;
                    if p.z > far.z { far = p }
                    if (p.y - y).abs() < best.0 { best = ((p.y - y).abs(), p) }
                }
            }
            println!("  на {y:.1}: обещает {:.2}, у цели вперёд {:.2} на высоте {:.2}, дальше всего {:.2} на {:.2}, снова через {next:.2}", strike::bite_reach(&r, y), best.1.z, best.1.y, far.z, far.y);
        }
    }
}
