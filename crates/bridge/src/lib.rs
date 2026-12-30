//! Мост в Godot. Здесь нет правил игры: только перевод чисел и рабочий поток.
mod layer;
mod pack;
mod sculptor;
mod voices;
mod rocks;
mod wires;

use godot::prelude::*;

struct Ostov;

#[gdextension]
unsafe impl ExtensionLibrary for Ostov {}
