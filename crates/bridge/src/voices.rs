//! Чем говорит тело: по рту и шкуре игра подбирает ему записи голоса.
use creature::Genome;
use creature::design::{Family, Group};
use creature::plan::{Cover, End};
use godot::prelude::*;

#[derive(GodotClass)]
#[class(init, base = RefCounted)]
struct Voice {}

#[godot_api]
impl Voice {
    /// Каким ртом говорит: 0 клюв, 1 хобот, 2 клыки, 3 широкая пасть, 4 губы, 5 рта нет.
    /// К этому +10, если тело в шерсти. Ртов несколько, значит, говорит самый большой.
    #[func]
    fn mouth(body: PackedByteArray) -> i64 {
        let Some(g) = Genome::from_bytes(body.as_slice()) else { return 5 };
        let mouth = g.pieces.iter().filter(|p| p.design().group == Group::Mouths).max_by(|a, b| a.size.total_cmp(&b.size));
        let kind = mouth.map_or(5, |p| match p.design().family {
            Family::Beak { .. } => 0,
            Family::Trunk { .. } => 1,
            Family::Jaws { teeth, .. } if teeth > 0.5 => 2,
            Family::Jaws { wide, .. } if wide > 1.5 => 3,
            _ => 4,
        });
        kind + if g.hide.cover == Cover::Fur { 10 } else { 0 }
    }

    /// Крылья из перьев, а не из кожи: машут они по-разному. Если есть и те и другие, решает большее.
    #[func]
    fn feathered(body: PackedByteArray) -> bool {
        Genome::from_bytes(body.as_slice()).is_some_and(|g| {
            let wings = g.pieces.iter().filter_map(|p| p.limb.as_ref().filter(|l| l.wing()).map(|l| (p.size, l.end)));
            wings.max_by(|a, b| a.0.total_cmp(&b.0)).is_some_and(|w| w.1 == End::Plume)
        })
    }
}
