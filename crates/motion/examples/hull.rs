//! Из каких шаров состоит твёрдое тело у зверей из набора.
use creature::rig::Rest;
use creature::{Creature, Genome, Mesh, zoo};
fn main() {
    let all = zoo::all().iter().cloned().chain((0..8).map(Genome::surprise));
    for (i, g) in all.enumerate() {
        let c = Creature::new(&g, 0.02);
        let (kilos, heart, nose) = Mesh::build(&c, 0.03, false).weigh(&c);
        let w = motion::Walker::new(Rest { kilos, heart, nose, ..Rest::new(&g, &c) });
        println!("{i}: {kilos:.0} кг, нос {nose:.2}, бедро {:.2}", w.hip_height());
        for (a, b, r) in w.hull() {
            println!("   {a:5.2} {b:5.2} r {r:.2}");
        }
    }
}
