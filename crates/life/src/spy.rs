//! Подсмотреть за одним зверем: только для проверок.
use crate::*;
impl Wild {
    pub fn spy(&self, id: u8) -> String {
        self.index(id).map(|i| &self.beasts[i]).map_or("нет".into(), |b| {
            let h = &self.herds[b.herd];
            format!("({:.1},{:.1}) v{:.1} {:?} хочет {:?} {:.1} м x{:.1} | {:?} {:.1} | стая {:?} {:.0} spot {:.0} трев {:.0} | страх {:.2} голод {:.2} жажда {:.2} враг {:?}", b.at.x, b.at.y, b.speed, b.act, b.want.act, b.want.to.distance(b.at), b.want.pace, b.task, b.task_t, h.mode, h.left, h.spot.distance(b.at), h.alarm, b.fear, b.hunger, b.thirst, b.foe)
        })
    }
}
