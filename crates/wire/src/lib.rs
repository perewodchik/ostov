//! Сообщения домашней сети. Всё, что пришло снаружи, проходит через [`open`]:
//! она либо отдаёт проверенное сообщение, либо ничего.
use creature::Genome;
use life::{ACTS, BEASTS, DISHES, Deed, FOODS, Food, KINDS, NOBODY, Plea, Shot};
use serde::{Deserialize, Serialize};

/// Меняется, когда старая и новая сборки перестают понимать друг друга.
pub const PROTOCOL: u16 = 15;
pub const PLAYERS: u8 = 4;
/// Сильнее чужой удар никого не толкнёт, м/с.
pub const SHOVE: f32 = 12.0;
/// Сколько зверей влезает в один снимок: он должен уместиться в одну посылку.
pub const SHOWN: usize = 48;
/// Дальше этого от начала мира никто не бывает, м.
const FAR: f32 = 320.0;
const MAGIC: [u8; 4] = *b"OSTV";
const MAX: usize = 9000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Message {
    /// Гость ищет игру в сети.
    Seek,
    /// Хозяин отвечает: кто он и сколько мест занято.
    Here { name: String, players: u8 },
    /// Хозяин говорит гостю, какой у него камень.
    Welcome { you: u8 },
    /// Тело игрока. `rev` растёт с каждым изменением: старое поверх нового не ляжет.
    Body { who: u8, rev: u32, body: Vec<u8> },
    Bye { who: u8 },
    /// Где игрок сейчас. `ms`: часы отправителя, по ним сосед восстанавливает плавный ход.
    Move { who: u8, ms: u32, at: [f32; 3], yaw: f32, vel: [f32; 3], how: How },
    /// Зверь подал голос: 2 рык, остальное то же, что в `Sounds`.
    Cry { who: u8, what: u8 },
    /// Ударил. `n`: который по счёту, от него зависит, какой рукой. `aim`: куда, сотые доли радиана, и высота цели по 3 см, -128 без цели.
    Blow { who: u8, ms: u32, n: u8, aim: [i8; 2] },
    /// Попал в игрока `whom`. Решает тот, кто бил: он видел, как рука дошла. `push`: толчок, м/с, `power`: сотые доли.
    Hit { who: u8, ms: u32, whom: u8, at: [f32; 3], push: [f32; 3], power: u8 },
    /// Укусил или клюнул. Всё как у `Blow`, а чем, сосед видит по телу.
    Bite { who: u8, ms: u32, n: u8, aim: [i8; 2] },
    /// Который час, сотые доли, и какая погода: 0 ясно, 1 туман, 2 дождь. `runs`: время идёт само. Говорит только хозяин.
    Sky { hour: u16, kind: u8, runs: bool },
    /// Что в лапах: 0 пусто, 1 рыба, с 2 по 5 игрок с этим номером камня, 6: сам вырвался из чужих лап.
    Hold { who: u8, what: u8 },
    /// Звери вокруг игрока, десять раз в секунду. Говорит только хозяин.
    Herd { shot: Shot },
    /// Вся еда на берегу. `rev` растёт с каждой переменой. Говорит только хозяин.
    Larder { rev: u32, foods: Vec<Food> },
    /// Случай из жизни зверей. Говорит только хозяин.
    Deed { deed: Deed },
    /// Игрок просит хозяина: ударил зверя, съел, угостил.
    Plea { who: u8, plea: Plea },
    /// Появился на берегу: 0 вылупляется из яйца, 1 то же, но коротко, 2 просыпается в гнезде, 3 просыпается там, где его оставили,
    /// 4 то же и отряхивается: его перелепили, 5 дальше без представления.
    Rise { who: u8, ms: u32, kind: u8 },
    /// Мяч. От гостя: «я его толкнул, он теперь здесь и летит так». От хозяина: где мяч у всех, `who` трогал последним, `hits`: сколько раз
    /// подряд подбросили, не уронив, `pass`: сколько пасов с прошлого гола, `goals`: очки за всю игру, `gate`: какой круг светится.
    Ball { who: u8, at: [f32; 3], vel: [f32; 3], hits: u16, pass: u8, goals: u16, gate: u8 },
    /// Общая игра: 0 никакой, 1 салки, 2 царь горы. `who`: водит или стоит на горе, 255 никто. `left`: сколько осталось, `score`: счёт по игрокам,
    /// всё в десятых секунды. Говорит только хозяин.
    Play { what: u8, who: u8, left: u16, score: [u16; PLAYERS as usize] },
    /// Прошёл забег `run` за `time` десятых секунды.
    Ran { who: u8, run: u8, time: u16 },
}

/// Сколько кругов для мяча и насколько быстро он летает, м/с.
pub const GATES: u8 = 6;
pub const KICK: f32 = 24.0;

/// Сколько разных появлений бывает.
pub const RISES: u8 = 6;

/// Сколько разных криков бывает.
pub const CRIES: u8 = 8;

/// На столе редактора и на берегу ещё не был, бежит по земле, в прыжке, летит или спит.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum How {
    Desk,
    Ground,
    Air,
    Fly,
    /// Игрок лепит, а зверь спит на берегу там, где его оставили.
    Abed,
}

#[derive(Debug, PartialEq)]
pub enum Opened {
    Fine(Message),
    /// Игра та же, а сборка другая: об этом нужно сказать, а не молчать.
    OtherVersion(u16),
}

pub fn seal(m: &Message) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    out.extend(PROTOCOL.to_le_bytes());
    out.extend(postcard::to_allocvec(m).expect("сообщение всегда сериализуется"));
    out
}

pub fn open(b: &[u8]) -> Option<Opened> {
    if b.len() > MAX || b.len() < 7 || b[..4] != MAGIC {
        return None;
    }
    let v = u16::from_le_bytes([b[4], b[5]]);
    if v != PROTOCOL {
        return Some(Opened::OtherVersion(v));
    }
    let (m, rest): (Message, _) = postcard::take_from_bytes(&b[6..]).ok()?;
    let ok = rest.is_empty()
        && match &m {
            Message::Seek => true,
            Message::Here { name, players } => name.chars().count() <= 40 && *players <= PLAYERS,
            Message::Welcome { you } => *you < PLAYERS,
            Message::Body { who, body, .. } => *who < PLAYERS && Genome::from_bytes(body).is_some(),
            Message::Bye { who } => *who < PLAYERS,
            Message::Sky { hour, kind, .. } => *hour < 2400 && *kind < 3,
            Message::Hold { who, what } => *who < PLAYERS && *what <= 6 && *what != who + 2,
            Message::Cry { who, what } => *who < PLAYERS && *what < CRIES,
            Message::Move { who, at, yaw, vel, .. } => *who < PLAYERS && yaw.is_finite() && yaw.abs() < 1e4 && at.iter().all(|v| v.abs() < 300.0) && vel.iter().all(|v| v.abs() < 60.0),
            Message::Herd { shot } => fine_shot(shot),
            Message::Larder { foods, .. } => foods.len() <= FOODS && foods.iter().all(fine_food),
            Message::Deed { deed } => fine_deed(deed),
            Message::Plea { who, plea } => *who < PLAYERS && fine_plea(plea),
            Message::Rise { who, kind, .. } => *who < PLAYERS && *kind < RISES,
            Message::Ball { who, at, vel, gate, .. } => *who < PLAYERS && *gate < GATES && at.iter().all(|v| v.abs() < 300.0) && vel.iter().all(|v| v.abs() <= KICK),
            Message::Play { what, who, left, score } => *what < 3 && (*who < PLAYERS || *who == NOBODY) && *left <= 3000 && score.iter().all(|s| *s <= 3000),
            Message::Ran { who, run, time } => *who < PLAYERS && *run < 16 && *time > 0,
            Message::Blow { who, .. } | Message::Bite { who, .. } => *who < PLAYERS,
            Message::Hit { who, whom, at, push, power, .. } => *who < PLAYERS && *whom < PLAYERS && who != whom && *power <= 100 && at.iter().all(|v| v.abs() < 300.0) && push.iter().all(|v| v.abs() <= SHOVE),
        };
    ok.then_some(Opened::Fine(m))
}

fn near(p: glam::Vec3) -> bool {
    p.is_finite() && p.x.abs() < FAR && p.z.abs() < FAR && p.y.abs() < 200.0
}

fn part(v: f32) -> bool {
    (0.0..=1.0).contains(&v)
}

/// Игрок 0..3, зверь 10 + номер.
fn body(who: u8) -> bool {
    who < PLAYERS || (10..10 + BEASTS as u8).contains(&who)
}

fn species(k: u8) -> bool {
    (k as usize) < KINDS.len()
}

fn fine_shot(s: &Shot) -> bool {
    let vital = |v: &life::Vital| v.hp <= 100 && v.food <= 100 && v.holds <= DISHES;
    s.beasts.len() <= SHOWN
        && s.folk.iter().all(vital)
        && s.beasts.iter().enumerate().all(|(i, b)| {
            (b.id as usize) < BEASTS
                && species(b.kind)
                && b.at.iter().all(|v| (*v as f32).abs() < FAR * 100.0)
                && (b.act as u8) < ACTS
                && (b.eye == NOBODY || body(b.eye))
                && b.anger < 16
                && b.fear < 16
                && b.hp <= 100
                && b.trust.iter().all(|t| *t < 16)
                && s.beasts[..i].iter().all(|o| o.id != b.id)
        })
}

fn fine_food(f: &Food) -> bool {
    near(f.at) && f.turn.is_finite() && f.turn.abs() < 100.0 && f.left <= 100 && (f.kind == NOBODY || species(f.kind))
}

fn push_ok(p: glam::Vec3) -> bool {
    p.is_finite() && p.abs().max_element() <= SHOVE
}

fn fine_deed(d: &Deed) -> bool {
    match *d {
        Deed::Cry { who, what } => body(who) && what < CRIES + 2,
        Deed::Swing { who, aim, .. } => body(who) && aim[0].abs() < 4.0 && (aim[1].is_nan() || aim[1].abs() < 20.0),
        Deed::Struck { who, by, at, push, power } => body(who) && (body(by) || by == NOBODY) && near(at) && push_ok(push) && part(power),
        Deed::Sign { who, .. } | Deed::Ate { who, .. } => body(who),
        Deed::Trust { beast, slot, now, .. } => (beast as usize) < BEASTS && slot < PLAYERS && now < 16,
        Deed::Fell { who, by } => body(who) && (body(by) || by == NOBODY),
        Deed::Woke { slot } => slot < PLAYERS,
        Deed::Born { beast } => (beast as usize) < BEASTS,
        Deed::Dug { beast, slot, .. } => (beast as usize) < BEASTS && slot < PLAYERS,
        Deed::Stray { beast, slot, nest, .. } => (beast as usize) < BEASTS && slot < PLAYERS && nest < 64,
        Deed::Gift { slot, kind, .. } => slot < PLAYERS && species(kind),
    }
}

fn fine_plea(p: &Plea) -> bool {
    match *p {
        Plea::Hit { beast, at, push, power, .. } => (beast as usize) < BEASTS && near(at) && push_ok(push) && part(power),
        Plea::Give { beast } | Plea::Ride { beast } => (beast as usize) < BEASTS,
        Plea::Fed { what, much } => what < 4 && part(much),
        Plea::Old { kind, .. } => species(kind),
        Plea::Eat { .. } | Plea::Take { .. } | Plea::Drop | Plea::Sign { .. } | Plea::Roar | Plea::Call | Plea::Off | Plea::Bid => true,
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;
    use life::{Act, Dish, Gift, Seen, Sign, Vital};
    use super::*;

    fn all() -> Vec<Message> {
        vec![
            Message::Seek,
            Message::Here { name: "ПК в зале".into(), players: 2 },
            Message::Welcome { you: 3 },
            Message::Body { who: 1, rev: 70_000, body: Genome::surprise(5).to_bytes() },
            Message::Bye { who: 2 },
            Message::Move { who: 1, ms: 123_456, at: [1.0, -0.2, 7.5], yaw: -2.0, vel: [0.0, 3.0, 6.0], how: How::Air },
            Message::Move { who: 2, ms: 9, at: [40.0, 1.0, -7.5], yaw: 1.0, vel: [0.0; 3], how: How::Abed },
            Message::Cry { who: 3, what: 2 },
            Message::Rise { who: 1, ms: 77, kind: 5 },
            Message::Ball { who: 1, at: [4.0, 1.5, -9.0], vel: [3.0, 6.0, -8.0], hits: 4, pass: 2, goals: 11, gate: 5 },
            Message::Play { what: 1, who: 3, left: 850, score: [10, 0, 300, 44] },
            Message::Play { what: 2, who: NOBODY, left: 10, score: [0; 4] },
            Message::Ran { who: 2, run: 4, time: 231 },
            Message::Blow { who: 1, ms: 123_460, n: 250, aim: [-90, 40] },
            Message::Hit { who: 1, ms: 123_700, whom: 0, at: [1.0, 0.6, 8.0], push: [0.5, 1.0, 4.0], power: 64 },
            Message::Bite { who: 2, ms: 123_800, n: 3, aim: [20, -128] },
            Message::Sky { hour: 2399, kind: 2, runs: true },
            Message::Hold { who: 1, what: 5 },
            Message::Herd { shot: crowd(3) },
            Message::Larder { rev: 9, foods: vec![Food { id: 159, dish: Dish::Bone, kind: 7, at: Vec3::new(1.0, 2.0, -200.0), turn: 1.0, left: 3 }] },
            Message::Deed { deed: Deed::Struck { who: 10, by: 3, at: Vec3::ONE, push: Vec3::new(1.0, 2.0, 3.0), power: 0.5 } },
            Message::Deed { deed: Deed::Trust { beast: 119, slot: 3, now: 15, up: true } },
            Message::Deed { deed: Deed::Gift { slot: 1, gift: Gift::Friend, kind: 7 } },
            Message::Deed { deed: Deed::Dug { beast: 119, slot: 3, dish: Dish::Bone } },
            Message::Deed { deed: Deed::Stray { beast: 4, slot: 0, nest: 22, how: life::Stray::Home } },
            Message::Deed { deed: Deed::Swing { who: 129, n: 250, bite: true, aim: [0.5, 1.0] } },
            Message::Plea { who: 2, plea: Plea::Hit { beast: 7, at: Vec3::ONE, push: Vec3::X, power: 1.0, bite: false } },
            Message::Plea { who: 2, plea: Plea::Sign { sign: Sign::Hop } },
            Message::Plea { who: 2, plea: Plea::Old { kind: 7, own: [255, 3] } },
            Message::Plea { who: 2, plea: Plea::Ride { beast: 9 } },
            Message::Plea { who: 2, plea: Plea::Bid },
            Message::Plea { who: 2, plea: Plea::Fed { what: 2, much: 0.3 } },
        ]
    }

    fn crowd(n: usize) -> Shot {
        let one = |i: usize| Seen { id: i as u8 + 60, kind: 7, cub: true, at: [-28_000, 28_000], yaw: 250, vel: [-70, 70], act: Act::Lost, eye: 129, anger: 15, fear: 15, hp: 100, trust: [15; 4], own: [255; 2] };
        Shot { ms: 3_600_000, beasts: (0..n).map(one).collect(), folk: [Vital { hp: 100, food: 100, down: true, holds: 5 }; 4] }
    }

    #[test]
    fn a_full_herd_fits_one_packet() {
        let long = seal(&Message::Herd { shot: crowd(SHOWN) }).len();
        assert!(long < 1200, "{long}");
        assert!(open(&seal(&Message::Herd { shot: crowd(SHOWN + 1) })).is_none());
        let food = Food { id: 255, dish: Dish::Meat, kind: 7, at: Vec3::splat(100.0), turn: 6.0, left: 100 };
        let all = seal(&Message::Larder { rev: u32::MAX, foods: vec![food; FOODS] }).len();
        assert!(all < MAX, "{all}");
    }

    #[test]
    fn wild_nonsense_is_dropped() {
        let bad = |m: Message| assert_eq!(open(&seal(&m)), None, "{m:?}");
        let herd = |f: &dyn Fn(&mut Shot)| {
            let mut s = crowd(2);
            f(&mut s);
            bad(Message::Herd { shot: s });
        };
        herd(&|s| s.beasts[1].id = s.beasts[0].id);
        herd(&|s| s.beasts[0].id = BEASTS as u8);
        herd(&|s| s.beasts[0].kind = 8);
        herd(&|s| s.beasts[0].at[0] = i16::MIN);
        herd(&|s| s.beasts[0].eye = 5);
        herd(&|s| s.beasts[0].trust[2] = 16);
        herd(&|s| s.beasts[0].hp = 101);
        herd(&|s| s.folk[1].food = 101);
        for v in [f32::NAN, f32::INFINITY, 1e9] {
            let at = Vec3::new(0.0, 0.0, v);
            bad(Message::Larder { rev: 1, foods: vec![Food { id: 1, dish: Dish::Berry, kind: NOBODY, at, turn: 0.0, left: 1 }] });
            bad(Message::Plea { who: 1, plea: Plea::Hit { beast: 1, at, push: Vec3::ZERO, power: 0.1, bite: false } });
            bad(Message::Plea { who: 1, plea: Plea::Hit { beast: 1, at: Vec3::ZERO, push: at, power: 0.1, bite: false } });
            bad(Message::Plea { who: 1, plea: Plea::Fed { what: 1, much: v } });
            bad(Message::Deed { deed: Deed::Struck { who: 1, by: 12, at, push: Vec3::ZERO, power: 0.1 } });
            bad(Message::Deed { deed: Deed::Swing { who: 11, n: 1, bite: true, aim: [v, 0.0] } });
        }
        bad(Message::Plea { who: 4, plea: Plea::Roar });
        bad(Message::Plea { who: 1, plea: Plea::Old { kind: 8, own: [0; 2] } });
        bad(Message::Deed { deed: Deed::Cry { who: 7, what: 1 } });
        bad(Message::Deed { deed: Deed::Gift { slot: 0, gift: Gift::Bone, kind: 8 } });
    }

    #[test]
    fn messages_come_back_the_same() {
        for m in all() {
            assert_eq!(open(&seal(&m)), Some(Opened::Fine(m)));
        }
    }

    #[test]
    fn broken_messages_are_dropped() {
        for m in all() {
            let good = seal(&m);
            for i in 0..good.len() {
                let _ = open(&good[..i]);
                for x in [0u8, 1, 127, 128, 255] {
                    let mut b = good.clone();
                    b[i] = x;
                    let _ = open(&b);
                }
            }
        }
        assert_eq!(open(&seal(&Message::Welcome { you: 200 })), None);
        assert_eq!(open(&seal(&Message::Body { who: 0, rev: 1, body: vec![1, 2, 3] })), None);
        assert_eq!(open(&seal(&Message::Cry { who: 1, what: CRIES })), None);
        assert_eq!(open(&seal(&Message::Rise { who: 1, ms: 1, kind: RISES })), None);
        assert_eq!(open(&seal(&Message::Rise { who: 4, ms: 1, kind: 0 })), None);
        assert_eq!(open(&seal(&Message::Sky { hour: 2400, kind: 0, runs: true })), None);
        assert_eq!(open(&seal(&Message::Sky { hour: 0, kind: 3, runs: true })), None);
        assert_eq!(open(&seal(&Message::Hold { who: 1, what: 3 })), None);
        assert_eq!(open(&seal(&Message::Hold { who: 1, what: 7 })), None);
        assert_eq!(open(&seal(&Message::Play { what: 3, who: 0, left: 0, score: [0; 4] })), None);
        assert_eq!(open(&seal(&Message::Play { what: 1, who: 4, left: 0, score: [0; 4] })), None);
        assert_eq!(open(&seal(&Message::Ran { who: 0, run: 16, time: 5 })), None);
        for v in [f32::NAN, f32::INFINITY, 1e9] {
            assert_eq!(open(&seal(&Message::Ball { who: 1, at: [v, 0.0, 0.0], vel: [0.0; 3], hits: 0, pass: 0, goals: 0, gate: 0 })), None);
            assert_eq!(open(&seal(&Message::Ball { who: 1, at: [0.0; 3], vel: [0.0, v, 0.0], hits: 0, pass: 0, goals: 0, gate: 0 })), None);
            assert_eq!(open(&seal(&Message::Move { who: 1, ms: 1, at: [0.0, v, 0.0], yaw: 0.0, vel: [0.0; 3], how: How::Ground })), None);
            assert_eq!(open(&seal(&Message::Move { who: 1, ms: 1, at: [0.0; 3], yaw: v, vel: [0.0; 3], how: How::Ground })), None);
        }
        for push in [f32::NAN, f32::INFINITY, 40.0] {
            assert_eq!(open(&seal(&Message::Hit { who: 1, ms: 1, whom: 0, at: [0.0; 3], push: [push, 0.0, 0.0], power: 10 })), None);
        }
        assert_eq!(open(&seal(&Message::Hit { who: 1, ms: 1, whom: 1, at: [0.0; 3], push: [0.0; 3], power: 10 })), None);
        assert_eq!(open(&[0; 20_000]), None);
    }

    #[test]
    fn other_versions_are_noticed() {
        let mut b = seal(&Message::Seek);
        b[4] = 99;
        assert_eq!(open(&b), Some(Opened::OtherVersion(99)));
    }
}
