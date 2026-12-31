//! Звуки игры. Записей нет: всё считается из простой физики, как и сами звери.
//! Песок шуршит тысячами песчинок, вода звенит пузырями, голос идёт через горло нужной длины.
//!
//! Готовые звуки складывает в `game/sounds` пример `bake`. Голос у каждого зверя свой,
//! поэтому его считает сама игра, когда зверь меняется.
pub mod desk;
pub mod kit;
pub mod nest;
pub mod shore;
pub mod steps;
pub mod voice;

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
