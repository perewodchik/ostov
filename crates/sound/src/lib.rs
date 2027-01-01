//! Звуки, которых не нашлось среди записей: глина, скорлупа, кнопки, когти по камню.
//! Готовые складывает в `game/sounds` скрипт `tools/sounds.sh`; голоса, шаги, вода и погода
//! записаны вживую, их режет `tools/found.py`.
pub mod desk;
pub mod kit;
pub mod nest;
pub mod shore;
pub mod steps;

use kit::Wave;

/// Готовый звук: имя файла, один канал или два, играет ли по кругу.
pub struct Sound {
    pub name: String,
    pub sides: Vec<Wave>,
    pub ring: bool,
}

impl Sound {
    pub(crate) fn one(name: impl Into<String>, w: Wave) -> Sound {
        Sound { name: name.into(), sides: vec![w], ring: false }
    }
}

/// Всё, что лежит в игре файлами.
pub fn all() -> Vec<Sound> {
    let mut v = steps::all();
    v.extend(desk::all());
    v.extend(shore::all());
    v.extend(nest::all());
    v
}
