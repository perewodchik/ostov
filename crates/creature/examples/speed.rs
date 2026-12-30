use creature::{Flesh, Genome, Mesh, mesh::cell_for};
use std::time::Instant;

fn main() {
    let tail = {
        let g = Genome::starter();
        let n = g.nodes.len() - 1;
        g.drag(n, g.nodes[n].at - creature::glam::Vec2::X * 2.0).0
    };
    for (name, g) in [("обычное тело", Genome::starter()), ("длинный хвост", tail)] {
        for draft in [true, false] {
            let cell = cell_for(g.length(), draft);
            let mut t = vec![];
            let mut m = Mesh::default();
            for _ in 0..9 {
                let s = Instant::now();
                m = Mesh::build(&Flesh::new(&g, cell), cell);
                t.push(s.elapsed().as_secs_f32() * 1000.0);
            }
            t.sort_by(f32::total_cmp);
            println!(
                "{name}, {:.1} м, {} байт, ячейка {:.1} см: {} точек, {:.0} мс, {:.0} кг, кусков {}, открытых рёбер {}",
                g.length(), g.to_bytes().len(), cell * 100.0, m.pos.len(), t[4], m.volume() * 1000.0, m.pieces(), m.open_edges()
            );
        }
    }
}
