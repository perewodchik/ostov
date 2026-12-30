use creature::{Creature, Mesh, fur::grow, mesh::cell_for, plan::Pose, zoo};
use std::time::Instant;

fn main() {
    for (name, g) in ["пушистый", "чешуйчатый", "голенастый"].into_iter().zip(zoo::all()) {
        for draft in [true, false] {
            let cell = cell_for(g.length(), draft);
            let mut t: Vec<f32> = (0..5)
                .map(|_| {
                    let s = Instant::now();
                    std::hint::black_box(Mesh::build(&Creature::new(&g, Pose::STILL, cell), cell, draft));
                    s.elapsed().as_secs_f32() * 1000.0
                })
                .collect();
            t.sort_by(f32::total_cmp);
            let m = Mesh::build(&Creature::new(&g, Pose::STILL, cell), cell, draft);
            let s = Instant::now();
            let f = grow(&m, 0.05, 150_000);
            println!("{name}, черновик {draft}: {} точек за {:.0} мс, шерсть {} пучков за {:.0} мс, {:.0} кг", m.pos.len(), t[2], f.pos.len() / 7, s.elapsed().as_secs_f32() * 1000.0, m.volume() * 1000.0);
        }
    }
}
