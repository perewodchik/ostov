//! Сколько стоит одно движение руки и одна сетка.
use creature::creature::Owner;
use creature::glam::Vec3;
use creature::{Creature, Mesh, mesh::{Cling, cell_for}, plan::Piece, zoo};
use std::time::Instant;

fn main() {
    let names = ["многоног", "толстокожий", "бегун", "прыгун", "змей"];
    let more = names.into_iter().zip(creature::wild::more().iter().cloned());
    for (name, g) in [("пушистый", zoo::fluff()), ("охотник", zoo::hunter()), ("голенастый", zoo::strider())].into_iter().chain(more) {
        let time = |what: &str, f: &mut dyn FnMut()| {
            let t = Instant::now();
            for _ in 0..3 { f() }
            println!("{name}: {what} {:.1} мс", t.elapsed().as_secs_f32() * 1e3 / 3.0);
        };
        let c = Creature::new(&g, 0.02);
        time("форма", &mut || { Creature::new(&g, 0.02); });
        time("место", &mut || { c.spot(&g, Vec3::new(0.15, 0.9, 0.0), Owner::default(), true); });
        time("прилепить", &mut || { g.with_piece(Piece { u: 4.0, size: 0.04, ..Piece::new(0) }, 5); });
        for draft in [true, false] {
            let cell = cell_for(g.length(), draft);
            time(if draft { "черновик" } else { "точная" }, &mut || { Mesh::build(&Creature::new(&g, cell), cell, draft); });
        }
        let fine = cell_for(g.length(), false);
        let c = Creature::new(&g, fine);
        time("рамки", &mut || { let f = c.frames(); std::hint::black_box(c.fit(&f, &f, creature::fit::Sewn::Whole, &|_| false)); });
        for i in 0..g.pieces.len() {
            let m = Mesh::parts(&c, fine, &|p| p == i, Cling::Laid, creature::mesh::NEVER);
            time(&format!("одна часть {i} ({:?}), {} точек", g.pieces[i].design().group as u8, m.pos.len()), &mut || { Mesh::parts(&c, fine, &|p| p == i, Cling::Laid, creature::mesh::NEVER); });
        }
        let m = Mesh::build(&Creature::new(&g, cell_for(g.length(), false)), cell_for(g.length(), false), false);
        time("шерсть", &mut || { creature::fur::grow(&m, 0.05, 150_000); });
        println!("{} точек", m.pos.len());
    }
}
