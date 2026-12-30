//! Сколько точек у каждого готового зверя и дыр в точной сетке.
use creature::{Creature, Mesh, mesh::cell_for, wild, zoo};
fn main() {
    for (i, g) in zoo::all().iter().chain(wild::more()).enumerate() {
        let cell = cell_for(g.length(), false);
        let c = Creature::new(g, cell);
        let t = std::time::Instant::now();
        let m = Mesh::build(&c, cell, false);
        println!("{i}: шаг {cell:.4}, {} точек, {:.0} мс, мелкие {:?}", m.pos.len(), t.elapsed().as_secs_f32() * 1e3, c.close_ups().iter().map(|u| (u.1 * 1e3) as i32).zip(c.close_ups().iter().map(|u| (u.2 * 1e4) as i32)).collect::<Vec<_>>());
    }
}
