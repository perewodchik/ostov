//! Существо: описание, пределы, лепка, объём и сетка. Чистый Rust, без Godot.
//!
//! Оси: +Z вперёд (к голове), +Y вверх, X вбок. Тело зеркально, поэтому
//! позвоночник целиком лежит в плоскости X = 0.
pub mod creature;
pub mod design;
pub mod edit;
pub mod fit;
pub mod flesh;
pub mod form;
pub mod fur;
pub mod genome;
pub mod limbs;
pub mod lump;
pub mod mesh;
pub mod old;
pub mod plan;
pub mod plume;
pub mod rig;
pub mod skull;
pub mod species;
pub mod stick;
pub mod studio;
pub mod surprise;
pub mod web;
pub mod wild;
pub mod zoo;

pub use creature::Creature;
pub use flesh::Flesh;
pub use genome::{Genome, Node};
pub use glam;
pub use mesh::Mesh;
pub use studio::Studio;
