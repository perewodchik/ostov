//! Части садятся туда, куда их донесли, и живут дальше, что бы ни делали с телом.
use creature::creature::{Creature, flip};
use creature::design::count;
use creature::glam::Vec3;
use creature::plan::Piece;
use creature::{Mesh, mesh::cell_for, zoo};

/// Для каждой точки кожи: куда сядет глаз, если отпустить его ровно здесь.
#[test]
fn a_part_lands_where_it_was_dropped() {
    let mut all = zoo::all().to_vec();
    all.push(zoo::blob());
    all.last_mut().unwrap().fix(1);
    for (k, g) in all.iter().enumerate() {
        let cell = cell_for(g.length(), true);
        let c = Creature::new(g, cell);
        let m = Mesh::build(&c, cell, true);
        let mut off: Vec<(f32, Vec3, u8)> = vec![];
        for i in (0..m.pos.len()).step_by(97) {
            let (p, o) = (m.pos[i], m.skin[i].owner);
            let s = c.spot(g, p, o, true);
            let g2 = g.with_piece(Piece { on: s.on, u: s.u, dir: s.dir, out: s.out, twin: !s.centred, size: 0.02, ..Piece::new(0) }, 5);
            if g2.pieces.len() == g.pieces.len() { continue; }
            let c2 = Creature::new(&g2, cell);
            let seat = c2.grown.last().unwrap();
            let q = seat.flips.iter().map(|f| flip(seat.seat.p, *f).distance(p)).fold(f32::MAX, f32::min);

            off.push((q, p, s.on));
        }
        off.sort_by(|a, b| b.0.total_cmp(&a.0));
        let far = off.iter().filter(|o| o.0 > 0.03).count();
        println!("зверь {k}: мест {}, дальше 3 см {far}, хуже всех {:?}", off.len(), &off[..off.len().min(6)]);
        assert!(far * 16 < off.len(), "зверь {k}: мимо {far} из {}", off.len());
    }
    let _ = count();
}
