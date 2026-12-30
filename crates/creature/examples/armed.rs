//! Звери с руками где попало для проверки удара: кладёт их в /tmp/zver10 и дальше, робот берёт их как who=b10.
use creature::plan::Piece;
use creature::{Genome, zoo};
use glam::Vec3;
fn main() {
    let arm = |g: Genome, look: u8, u: f32, dir: Vec3, size: f32, twin: bool| g.with_piece(Piece { u, dir, size, twin, ..Piece::new(look) }, 5);
    let (chest, back, side) = (Vec3::new(0.9, -0.4, 0.0), Vec3::new(0.45, 0.9, 0.0), Vec3::new(1.0, 0.1, 0.0));
    let all = [
        arm(zoo::hunter(), 31, 3.0, chest, 1.0, true),
        arm(zoo::hunter(), 32, 3.0, chest, 1.6, true),
        arm(zoo::strider(), 31, 3.0, chest, 1.8, true),
        arm(zoo::hunter(), 31, 3.5, back, 1.4, true),
        arm(arm(zoo::strider(), 31, 3.0, chest, 1.2, true), 32, 4.2, side, 1.2, true),
        arm(zoo::hunter(), 32, 3.0, chest, 2.2, false),
        arm(zoo::strider(), 33, 5.5, side, 1.0, true),
        arm(zoo::hunter(), 31, 1.0, side, 0.8, true),
    ];
    for (i, mut g) in all.into_iter().enumerate() {
        g.fix(5);
        std::fs::write(format!("/tmp/zver{}", 10 + i), g.to_bytes()).unwrap();
    }
}
