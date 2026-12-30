//! Насколько позвонок слушается руки: просим сдвиг на 25 см и смотрим, сколько вышло.
use creature::{Genome, glam::Vec2};

fn main() {
    let g = Genome::starter();
    for (name, d) in [("вверх", Vec2::Y), ("вниз", Vec2::NEG_Y), ("вперёд", Vec2::X), ("назад", Vec2::NEG_X)] {
        let row: Vec<String> = (0..g.nodes.len())
            .map(|i| {
                let (h, k) = g.drag(i, g.nodes[i].at + d * 0.25);
                format!("{:3.0}", (h.nodes[k].at - g.nodes[i].at).dot(d) * 100.0)
            })
            .collect();
        println!("{name:>7}: {}", row.join(" "));
    }
}
