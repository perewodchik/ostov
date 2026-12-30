//! Существо: описание, пределы, лепка, объём и сетка. Чистый Rust, без Godot.
//!
//! Оси: +Z вперёд (к голове), +Y вверх, X вбок. Тело зеркально, поэтому
//! позвоночник целиком лежит в плоскости X = 0.
pub mod edit;
pub mod flesh;
pub mod genome;
pub mod mesh;
pub mod studio;
pub mod surprise;

pub use flesh::Flesh;
pub use genome::{Genome, Node};
pub use glam;
pub use mesh::Mesh;
pub use studio::Studio;
