use godot::prelude::*;
use wire::{How, Message, Opened, open, seal};

fn pack(m: Message) -> PackedByteArray {
    PackedByteArray::from(seal(&m).as_slice())
}

/// Сообщения домашней сети для GDScript.
#[derive(GodotClass)]
#[class(no_init, base = Object)]
struct Wire;

#[godot_api]
impl Wire {
    #[func]
    fn seek() -> PackedByteArray {
        pack(Message::Seek)
    }

    #[func]
    fn here(name: GString, players: i64) -> PackedByteArray {
        let name = name.to_string().chars().take(40).collect();
        pack(Message::Here { name, players: players.clamp(0, 4) as u8 })
    }

    #[func]
    fn welcome(you: i64) -> PackedByteArray {
        pack(Message::Welcome { you: you as u8 })
    }

    #[func]
    fn body(who: i64, rev: i64, body: PackedByteArray) -> PackedByteArray {
        pack(Message::Body { who: who as u8, rev: rev as u32, body: body.to_vec() })
    }

    #[func]
    fn bye(who: i64) -> PackedByteArray {
        pack(Message::Bye { who: who as u8 })
    }

    /// `how`: 0 на столе, 1 по земле, 2 в прыжке.
    #[func]
    fn step(who: i64, ms: i64, at: Vector3, yaw: f32, vel: Vector3, how: i64) -> PackedByteArray {
        let how = [How::Desk, How::Ground, How::Air][how.clamp(0, 2) as usize];
        pack(Message::Move { who: who as u8, ms: ms as u32, at: at.to_array(), yaw, vel: vel.to_array(), how })
    }

    /// Зверь подал голос.
    #[func]
    fn cry(who: i64, what: i64) -> PackedByteArray {
        pack(Message::Cry { who: who as u8, what: what as u8 })
    }

    /// Проверенное сообщение словарём. Мусор даёт пустой словарь.
    #[func]
    fn open(bytes: PackedByteArray) -> VarDictionary {
        let mut d = VarDictionary::new();
        match open(bytes.as_slice()) {
            None => {}
            Some(Opened::OtherVersion(v)) => {
                d.set("kind", "other_version");
                d.set("version", v as i64);
            }
            Some(Opened::Fine(m)) => match m {
                Message::Seek => d.set("kind", "seek"),
                Message::Here { name, players } => {
                    d.set("kind", "here");
                    d.set("name", &GString::from(name.as_str()));
                    d.set("players", players as i64);
                }
                Message::Welcome { you } => {
                    d.set("kind", "welcome");
                    d.set("you", you as i64);
                }
                Message::Body { who, rev, body } => {
                    d.set("kind", "body");
                    d.set("who", who as i64);
                    d.set("rev", rev as i64);
                    d.set("body", &PackedByteArray::from(body.as_slice()));
                }
                Message::Move { who, ms, at, yaw, vel, how } => {
                    d.set("kind", "move");
                    d.set("who", who as i64);
                    d.set("ms", ms as i64);
                    d.set("at", Vector3::from_array(at));
                    d.set("yaw", yaw);
                    d.set("vel", Vector3::from_array(vel));
                    d.set("how", how as i64);
                }
                Message::Cry { who, what } => {
                    d.set("kind", "cry");
                    d.set("who", who as i64);
                    d.set("what", what as i64);
                }
                Message::Bye { who } => {
                    d.set("kind", "bye");
                    d.set("who", who as i64);
                }
            },
        }
        d
    }
}
