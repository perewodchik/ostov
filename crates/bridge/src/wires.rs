use godot::prelude::*;
use wire::{How, Message, Opened, open, seal};

fn pack(m: Message) -> PackedByteArray {
    PackedByteArray::from(seal(&m).as_slice())
}

/// Прицел в двух байтах.
fn short(aim: Vector2) -> [i8; 2] {
    [(aim.x * 100.0).clamp(-127.0, 127.0) as i8, if aim.y.is_nan() { -128 } else { (aim.y / 0.03).clamp(-127.0, 127.0) as i8 }]
}

fn long(aim: [i8; 2]) -> Vector2 {
    Vector2::new(aim[0] as f32 * 0.01, if aim[1] == -128 { f32::NAN } else { aim[1] as f32 * 0.03 })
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

    /// `how`: 0 на столе, 1 по земле, 2 в прыжке, 3 летит, 4 спит на берегу, пока его лепят.
    #[func]
    fn step(who: i64, ms: i64, at: Vector3, yaw: f32, vel: Vector3, how: i64) -> PackedByteArray {
        let how = [How::Desk, How::Ground, How::Air, How::Fly, How::Abed][how.clamp(0, 4) as usize];
        pack(Message::Move { who: who as u8, ms: ms as u32, at: at.to_array(), yaw, vel: vel.to_array(), how })
    }

    /// `aim`: куда, вбок от носа, рад, и на какой высоте цель, м (NAN без цели).
    #[func]
    fn blow(who: i64, ms: i64, n: i64, aim: Vector2) -> PackedByteArray {
        pack(Message::Blow { who: who as u8, ms: ms as u32, n: n as u8, aim: short(aim) })
    }

    /// Укус: всё то же, что у удара.
    #[func]
    fn bite(who: i64, ms: i64, n: i64, aim: Vector2) -> PackedByteArray {
        pack(Message::Bite { who: who as u8, ms: ms as u32, n: n as u8, aim: short(aim) })
    }

    #[func]
    fn hit(who: i64, ms: i64, whom: i64, at: Vector3, push: Vector3, power: f32) -> PackedByteArray {
        let push = push.limit_length(Some(wire::SHOVE));
        pack(Message::Hit { who: who as u8, ms: ms as u32, whom: whom as u8, at: at.to_array(), push: push.to_array(), power: (power * 100.0).clamp(0.0, 100.0) as u8 })
    }

    /// Зверь подал голос.
    #[func]
    fn cry(who: i64, what: i64) -> PackedByteArray {
        pack(Message::Cry { who: who as u8, what: what as u8 })
    }

    /// Появился на берегу, см. `Message::Rise`.
    #[func]
    fn rise(who: i64, ms: i64, kind: i64) -> PackedByteArray {
        pack(Message::Rise { who: who as u8, ms: ms as u32, kind: kind as u8 })
    }

    /// Мяч, см. `Message::Ball`.
    #[func]
    fn ball(who: i64, at: Vector3, vel: Vector3, hits: i64, pass: i64, goals: i64, gate: i64) -> PackedByteArray {
        let vel = vel.limit_length(Some(wire::KICK * 0.99));
        pack(Message::Ball { who: who as u8, at: at.to_array(), vel: vel.to_array(), hits: hits.clamp(0, 9999) as u16, pass: pass.clamp(0, 99) as u8, goals: goals.clamp(0, 60_000) as u16, gate: gate as u8 })
    }

    /// Общая игра, см. `Message::Play`. Время и счёт в секундах, `who` меньше нуля: никто.
    #[func]
    fn play(what: i64, who: i64, left: f32, score: PackedFloat32Array) -> PackedByteArray {
        let tenth = |v: f32| (v * 10.0).clamp(0.0, 3000.0) as u16;
        let score = std::array::from_fn(|i| score.get(i).map_or(0, tenth));
        pack(Message::Play { what: what as u8, who: u8::try_from(who).unwrap_or(life::NOBODY), left: tenth(left), score })
    }

    /// Прошёл забег за `time` секунд.
    #[func]
    fn ran(who: i64, run: i64, time: f32) -> PackedByteArray {
        pack(Message::Ran { who: who as u8, run: run as u8, time: (time * 10.0).clamp(1.0, 60_000.0) as u16 })
    }

    /// Время и погода от хозяина.
    #[func]
    fn sky(hour: f32, kind: i64, runs: bool) -> PackedByteArray {
        pack(Message::Sky { hour: (hour.rem_euclid(24.0) * 100.0) as u16 % 2400, kind: kind as u8, runs })
    }

    /// Что у зверя в лапах.
    #[func]
    fn hold(who: i64, what: i64) -> PackedByteArray {
        pack(Message::Hold { who: who as u8, what: what as u8 })
    }

    /// Просьба хозяину о зверях: словарь с полем `plea`, см. `crate::life::unplea`. Непонятная даёт пустые байты.
    #[func]
    fn plea(who: i64, p: VarDictionary) -> PackedByteArray {
        crate::life::unplea(&p).map_or_else(PackedByteArray::new, |plea| pack(Message::Plea { who: who as u8, plea }))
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
                Message::Blow { who, ms, n, aim } => {
                    d.set("kind", "blow");
                    d.set("who", who as i64);
                    d.set("ms", ms as i64);
                    d.set("n", n as i64);
                    d.set("aim", long(aim));
                }
                Message::Bite { who, ms, n, aim } => {
                    d.set("kind", "bite");
                    d.set("who", who as i64);
                    d.set("ms", ms as i64);
                    d.set("n", n as i64);
                    d.set("aim", long(aim));
                }
                Message::Hit { who, ms, whom, at, push, power } => {
                    d.set("kind", "hit");
                    d.set("who", who as i64);
                    d.set("ms", ms as i64);
                    d.set("whom", whom as i64);
                    d.set("at", Vector3::from_array(at));
                    d.set("push", Vector3::from_array(push));
                    d.set("power", power as f32 * 0.01);
                }
                Message::Cry { who, what } => {
                    d.set("kind", "cry");
                    d.set("who", who as i64);
                    d.set("what", what as i64);
                }
                Message::Rise { who, ms, kind } => {
                    d.set("kind", "rise");
                    d.set("who", who as i64);
                    d.set("ms", ms as i64);
                    d.set("rise", kind as i64);
                }
                Message::Sky { hour, kind, runs } => {
                    d.set("kind", "sky");
                    d.set("hour", hour as f32 * 0.01);
                    d.set("sky", kind as i64);
                    d.set("runs", runs);
                }
                Message::Ball { who, at, vel, hits, pass, goals, gate } => {
                    d.set("kind", "ball");
                    d.set("who", who as i64);
                    d.set("at", Vector3::from_array(at));
                    d.set("vel", Vector3::from_array(vel));
                    d.set("hits", hits as i64);
                    d.set("pass", pass as i64);
                    d.set("goals", goals as i64);
                    d.set("gate", gate as i64);
                }
                Message::Play { what, who, left, score } => {
                    d.set("kind", "play");
                    d.set("what", what as i64);
                    d.set("who", if who == life::NOBODY { -1 } else { who as i64 });
                    d.set("left", left as f32 * 0.1);
                    d.set("score", &PackedFloat32Array::from(score.map(|s| s as f32 * 0.1).as_slice()));
                }
                Message::Ran { who, run, time } => {
                    d.set("kind", "ran");
                    d.set("who", who as i64);
                    d.set("run", run as i64);
                    d.set("time", time as f32 * 0.1);
                }
                Message::Hold { who, what } => {
                    d.set("kind", "hold");
                    d.set("who", who as i64);
                    d.set("what", what as i64);
                }
                Message::Herd { shot } => {
                    d.set("kind", "herd");
                    d.set("ms", shot.ms as i64);
                    d.set("seen", &crate::life::flat(&shot));
                }
                Message::Larder { rev, foods } => {
                    d.set("kind", "larder");
                    d.set("rev", rev as i64);
                    d.set("foods", &crate::life::larder(&foods));
                }
                Message::Deed { deed } => {
                    d.set("kind", "deed");
                    d.set("deed", &crate::life::deed(&deed));
                }
                Message::Plea { who, plea } => {
                    d.set("kind", "plea");
                    d.set("who", who as i64);
                    d.set("plea", &crate::life::plea(&plea));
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
