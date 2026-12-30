//! Насколько переехавшая сетка расходится с настоящей поверхностью нового тела.
use creature::creature::Owner;
use creature::glam::Vec3;
use creature::{Creature, Mesh, zoo};
fn main() {
    let mut g = zoo::fluff();
    g.name();
    let c = Creature::new(&g, 0.02);
    let m = Mesh::build(&c, 0.03, true);
    let leg = g.pieces.iter().position(|p| p.is_leg()).unwrap();
    let seat = c.grown[leg].seat.p;
    let s = c.spot(&g, seat + Vec3::new(0.0, 0.0, 0.25), Owner::default(), true);
    for (name, h) in [("рост", g.scaled(leg, 1.4)), ("перенос", g.moved(leg, s, true).0), ("толще", g.tweak(leg, |p| p.limb.as_mut().unwrap().thick *= 1.4))] {
        let d = Creature::new(&h, 0.02);
        let hold = d.fit(&d.frames(), &c.frames(), creature::fit::Sewn::Whole, &|_| false);
        let mut worst = std::collections::BTreeMap::new();
        for (p, k) in m.pos.iter().zip(&m.skin) {
            let q = (0..4).filter(|i| k.bind.share[*i] > 0.0).fold(Vec3::ZERO, |s, i| s + hold[k.bind.bone[i] as usize].map.transform_point3(*p) * k.bind.share[i]);
            let v = d.field(q, &d.near(q, 0.05, 0.02));
            let e = worst.entry(k.bind.bone[0]).or_insert((0.0f32, *p, q, 0));
            e.3 += 1;
            if v.abs() > e.0.abs() { (e.0, e.1, e.2) = (v, *p, q); }
        }
        println!("{name}");
        for (b, w) in worst { if w.0.abs() > 0.01 { println!("  кость {b}: {:.3} м, точка {:.2?} уехала в {:.2?} ({} точек)", w.0, w.1.to_array(), w.2.to_array(), w.3); } }
        for (a, b) in [(&c, "было"), (&d, "стало")] { if let creature::creature::Body::Limb(r) = &a.grown[leg].body { println!("  {b} {:.2?} {:.2?} {:.2?} {:.2?} {:.2?} {:?}", r.hip, r.knee, r.ankle, r.ball, r.toe, (r.limb.thick, r.limb.thin, r.limb.foot)); } }
        println!("  бёдра {:?}", d.solids.iter().map(|s| s.own.bone[0]).collect::<Vec<_>>());
    }
}
