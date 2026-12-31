//! Сообщения домашней сети. Всё, что пришло снаружи, проходит через [`open`]:
//! она либо отдаёт проверенное сообщение, либо ничего.
use creature::Genome;
use serde::{Deserialize, Serialize};

/// Меняется, когда старая и новая сборки перестают понимать друг друга.
pub const PROTOCOL: u16 = 9;
pub const PLAYERS: u8 = 4;
/// Сильнее чужой удар никого не толкнёт, м/с.
pub const SHOVE: f32 = 12.0;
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
}

/// Сколько разных криков бывает.
pub const CRIES: u8 = 8;

/// На столе редактора, бежит по земле, в прыжке или летит.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum How {
    Desk,
    Ground,
    Air,
    Fly,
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
            Message::Blow { who, .. } | Message::Bite { who, .. } => *who < PLAYERS,
            Message::Hit { who, whom, at, push, power, .. } => *who < PLAYERS && *whom < PLAYERS && who != whom && *power <= 100 && at.iter().all(|v| v.abs() < 300.0) && push.iter().all(|v| v.abs() <= SHOVE),
        };
    ok.then_some(Opened::Fine(m))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Vec<Message> {
        vec![
            Message::Seek,
            Message::Here { name: "ПК в зале".into(), players: 2 },
            Message::Welcome { you: 3 },
            Message::Body { who: 1, rev: 70_000, body: Genome::surprise(5).to_bytes() },
            Message::Bye { who: 2 },
            Message::Move { who: 1, ms: 123_456, at: [1.0, -0.2, 7.5], yaw: -2.0, vel: [0.0, 3.0, 6.0], how: How::Air },
            Message::Cry { who: 3, what: 2 },
            Message::Blow { who: 1, ms: 123_460, n: 250, aim: [-90, 40] },
            Message::Hit { who: 1, ms: 123_700, whom: 0, at: [1.0, 0.6, 8.0], push: [0.5, 1.0, 4.0], power: 64 },
            Message::Bite { who: 2, ms: 123_800, n: 3, aim: [20, -128] },
            Message::Sky { hour: 2399, kind: 2, runs: true },
            Message::Hold { who: 1, what: 5 },
        ]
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
        assert_eq!(open(&seal(&Message::Sky { hour: 2400, kind: 0, runs: true })), None);
        assert_eq!(open(&seal(&Message::Sky { hour: 0, kind: 3, runs: true })), None);
        assert_eq!(open(&seal(&Message::Hold { who: 1, what: 3 })), None);
        assert_eq!(open(&seal(&Message::Hold { who: 1, what: 7 })), None);
        for v in [f32::NAN, f32::INFINITY, 1e9] {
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
