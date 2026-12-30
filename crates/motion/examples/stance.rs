//! Стойка нелепых зверей: куда валятся, насколько лежат и как быстро ходят.
use creature::rig::Rest;
use creature::{Creature, Mesh, zoo};
fn main() {
    for (i, g) in zoo::all().iter().cloned().chain(zoo::freaks()).enumerate() {
        let c = Creature::new(&g, 0.02);
        let (kilos, heart, nose) = Mesh::build(&c, 0.03, false).weigh(&c);
        let w = motion::Walker::new(Rest { kilos, heart, nose, ..Rest::new(&g, &c) });
        println!("{i}: {kilos:.0} кг {:.2?} ход {:.2?} прыжок {:.2} бодрость {:.2?} в гору {:.2}", w.stance, w.speeds(), w.leap(), w.nimble(0.0), w.climb(0.3));
    }
}
