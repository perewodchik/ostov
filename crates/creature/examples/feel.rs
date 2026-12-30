//! Куда уходит время при построении сетки.
use creature::{Creature, Mesh, mesh::cell_for, zoo};
use std::time::Instant;

fn main() {
    let g = zoo::all()[std::env::args().nth(1).map_or(0, |a| a.parse().unwrap())].clone();
    for draft in [true, false] {
        let cell = cell_for(g.length(), draft);
        let c = Creature::new(&g, cell);
        let mut zones: Vec<_> = c.close_ups().into_iter().map(|u| (Some((u.0, u.1)), if draft { (u.2 * 2.0).min(cell) } else { u.2 })).collect();
        zones.push((None, cell));
        for (z, k) in &zones {
            let t = Instant::now();
            let m = Mesh::surface(&c, *k, *z, &[], None, creature::mesh::NEVER);
            println!("шаг {:.4} радиус {:.3}: {} точек, {:.1} мс", k, z.map_or(0.0, |z| z.1), m.pos.len(), t.elapsed().as_secs_f32() * 1e3);
        }
        let t = Instant::now();
        let m = Mesh::build(&c, cell, draft);
        println!("всё: {} точек, {:.1} мс, из них приметы {:.1}", m.pos.len(), t.elapsed().as_secs_f32() * 1e3, { let mut m = m.clone(); let t = Instant::now(); m.finish(&c, cell, creature::mesh::NEVER); t.elapsed().as_secs_f32() * 1e3 });
    }
}
