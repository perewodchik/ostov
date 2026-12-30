//! Где доли костей прыгают между соседними точками кожи на ногах и руках.
use creature::creature::Body;
use creature::{Creature, Genome, Mesh, mesh::cell_for, zoo};
use std::collections::BTreeMap;
fn main() {
    for (n, g) in zoo::all().iter().cloned().chain((0..12).map(Genome::wild)).enumerate() {
        let cell = cell_for(g.length(), true);
        let c = Creature::new(&g, cell);
        let m = Mesh::build(&c, cell, true);
        let mut all: BTreeMap<String, (usize, f32, String)> = BTreeMap::new();
        for t in m.index.chunks(3) {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                let (p, q) = (m.pos[a as usize], m.pos[b as usize]);
                let (a, b) = (&m.skin[a as usize], &m.skin[b as usize]);
                if a.owner.part == 0 || a.owner != b.owner || g.pieces[a.owner.part as usize - 1].limb.is_none() { continue; }
                let mut much = [0.0f32; 256];
                (0..4).for_each(|i| { much[a.bind.bone[i] as usize] += a.bind.share[i]; much[b.bind.bone[i] as usize] -= b.bind.share[i]; });
                let sum = much.iter().map(|v| v.abs()).sum::<f32>();
                if sum > 0.7 {
                    let name = |k: &creature::rig::Bind| { let i = (0..4).max_by(|x, y| k.share[*x].total_cmp(&k.share[*y])).unwrap(); let b = k.bone[i] as usize; if (17..65).contains(&b) { format!("нога.{}", (b - 17) % 4) } else { format!("к{b}") } };
                    let mut two = [name(&a.bind), name(&b.bind)];
                    two.sort();
                    let e = all.entry(format!("облик {} {}", g.pieces[a.owner.part as usize - 1].look, two.join("-"))).or_default();
                    e.0 += 1;
                    if sum > e.1 {
                        let Body::Limb(r) = &c.grown[a.owner.part as usize - 1].body else { continue };
                        (e.1, e.2) = (sum, format!("{:.2?} {:.2?} ребро {:.3} | {:?} {:.2?} / {:?} {:.2?} | {:.2?}", p.to_array(), q.to_array(), p.distance(q), a.bind.bone, a.bind.share, b.bind.bone, b.bind.share, [r.hip, r.knee, r.ankle, r.ball].map(|v| v.to_array())));
                    }
                }
            }
        }
        println!("зверь {n}");
        all.iter().for_each(|(k, v)| println!("  {k}: {} {:.2} {}", v.0, v.1, v.2));
    }
}
