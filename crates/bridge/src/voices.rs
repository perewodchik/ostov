//! Голос тела для Godot. Считается в своём потоке: кадр не ждёт, пока зверь прокашляется.
use creature::Genome;
use creature::design::{Family, Group};
use creature::plan::End;
use godot::prelude::*;
use sound::voice::{CRIES, Mouth, Throat};
use std::sync::mpsc::{Receiver, channel};

/// Сколько разных криков каждого вида держать наготове.
const TAKES: u64 = 3;

fn throat(g: &Genome, kilos: f32) -> Throat {
    // говорит самым большим ртом
    let mouth = g.pieces.iter().filter(|p| p.design().group == Group::Mouths).max_by(|a, b| a.size.total_cmp(&b.size));
    let kind = mouth.map_or(Mouth::None, |p| match p.design().family {
        Family::Beak { .. } => Mouth::Beak,
        Family::Trunk { .. } => Mouth::Trunk,
        Family::Jaws { teeth, .. } if teeth > 0.5 => Mouth::Fangs,
        Family::Jaws { wide, .. } if wide > 1.5 => Mouth::Wide,
        _ => Mouth::Muzzle,
    });
    let neck = g.nodes[..=(g.chest as usize).min(g.nodes.len() - 1)].windows(2).map(|w| w[0].at.distance(w[1].at)).sum();
    // голос держится, пока лепят бока и лапы, а с другим ртом меняется
    let seed = mouth.map_or(99, |p| p.look as u64) * 8 + g.hide.cover as u64;
    Throat { kilos: if kilos.is_finite() { kilos } else { 60.0 }, mouth: mouth.map_or(0.0, |p| p.size), neck, kind, seed }
}

#[derive(GodotClass)]
#[class(init, base = RefCounted)]
struct Voice {
    coming: Option<Receiver<(i64, Vec<u8>)>>,
}

#[godot_api]
impl Voice {
    /// Подбирает голос под тело. Прежний заказ, если он ещё не готов, бросает.
    #[func]
    fn tune(&mut self, body: PackedByteArray, kilos: f32) -> bool {
        let Some(g) = Genome::from_bytes(body.as_slice()) else { return false };
        let t = throat(&g, kilos);
        let (send, get) = channel();
        self.coming = Some(get);
        std::thread::spawn(move || {
            for take in 0..TAKES {
                for (i, c) in CRIES.into_iter().enumerate() {
                    let pcm = t.cry(c, take).iter().flat_map(|x| ((x * 32767.0) as i16).to_le_bytes()).collect();
                    if send.send((i as i64, pcm)).is_err() {
                        return; // голос уже не нужен
                    }
                }
            }
        });
        true
    }

    /// Следующий готовый крик: `what` и `pcm`, 16 бит, 44 100 Гц, один канал. Пусто, если ничего не готово.
    #[func]
    fn next(&mut self) -> VarDictionary {
        let mut d = VarDictionary::new();
        if let Some((what, pcm)) = self.coming.as_ref().and_then(|c| c.try_recv().ok()) {
            d.set("what", what);
            d.set("pcm", &PackedByteArray::from(pcm.as_slice()));
        }
        d
    }

    /// Крылья из перьев, а не из кожи: машут они по-разному. Если есть и те и другие, решает большее.
    #[func]
    fn feathered(body: PackedByteArray) -> bool {
        Genome::from_bytes(body.as_slice()).is_some_and(|g| {
            let wings = g.pieces.iter().filter_map(|p| p.limb.as_ref().filter(|l| l.wing()).map(|l| (p.size, l.end)));
            wings.max_by(|a, b| a.0.total_cmp(&b.0)).is_some_and(|w| w.1 == End::Plume)
        })
    }

    /// Обычная нота этого тела в герцах: для проверок.
    #[func]
    fn note(body: PackedByteArray, kilos: f32) -> f32 {
        Genome::from_bytes(body.as_slice()).map_or(0.0, |g| throat(&g, kilos).note())
    }
}
