use creature::{Creature, Genome, zoo, rig::Rest};
use std::time::Instant;
fn main() {
    let mut all: Vec<(String, Genome)> = zoo::all().iter().enumerate().map(|(i, g)| (format!("zoo{i}"), g.clone())).collect();
    for p in std::env::args().skip(1) {
        if let Some(g) = std::fs::read(&p).ok().and_then(|b| Genome::from_bytes(&b)) { all.push((p, g)); }
    }
    for (n, g) in all {
        let t = Instant::now();
        for _ in 0..50 { let c = Creature::new(&g, 0.02); std::hint::black_box(Rest::new(&g, &c)); }
        println!("{n}: частей {} Creature::new {:.2} мс", g.pieces.len(), t.elapsed().as_secs_f64() * 20.0);
    }
}
