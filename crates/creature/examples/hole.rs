//! Где у дикого зверя дыра: зерна в строке запуска.
use creature::{Creature, Genome, Mesh, mesh::cell_for};
fn main() {
    for seed in std::env::args().skip(1).map(|a| a.parse().unwrap()) {
        let g = Genome::wild(seed);
        for draft in [false, true] {
            let cell = cell_for(g.length(), draft);
            let c = Creature::new(&g, cell);
            let m = Mesh::surface(&c, cell, None, &[], None, creature::mesh::NEVER);
            let mut n = std::collections::HashMap::new();
            for t in m.index.chunks(3) {
                for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                    *n.entry((a.min(b), a.max(b))).or_insert(0) += 1;
                }
            }
            println!("{seed} шаг {cell:.4} дыр {}", m.open_edges());
            for (e, _) in n.iter().filter(|e| e.1 % 2 == 1).take(4) {
                let at = m.pos[e.0 as usize];
                let near = c.near(at, 0.05, cell);
                println!("  {at:.3} {}", c.why(at, &near));
                for v in [creature::glam::Vec3::X, creature::glam::Vec3::NEG_X, creature::glam::Vec3::Y, creature::glam::Vec3::NEG_Y, creature::glam::Vec3::Z, creature::glam::Vec3::NEG_Z] {
                    let n = c.near(at + v * cell * 6.0, cell * 7.0, cell);
                    let line: Vec<f32> = (-3..=3).map(|k| c.field(at + v * cell * k as f32, &n)).collect();
                    println!("     {v} {line:.4?} {}", c.why(at, &n));
                }
            }
        }
    }
}
