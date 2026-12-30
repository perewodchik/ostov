use body_core::*;
use std::time::Instant;

fn main() {
    let g = sample();
    let bytes = postcard::to_allocvec(&g).unwrap();
    assert_eq!(postcard::from_bytes::<Genome>(&bytes).unwrap(), g);
    println!("описание существа: {} байт, костей: {}", bytes.len(), build_bones(&g).len());
    for voxel in [0.04, 0.025, 0.015, 0.010] {
        let mut t = vec![];
        let mut m = MeshOut::default();
        for _ in 0..15 {
            let s = Instant::now();
            m = mesh(&build_bones(&g), voxel);
            t.push(s.elapsed().as_secs_f32() * 1000.0);
        }
        t.sort_by(f32::total_cmp);
        println!(
            "ячейка {:>4.1} см: {:>6} вершин, {:>6} треугольников, медиана {:>6.1} мс, хуже всего {:>6.1} мс, открытых рёбер {}",
            voxel * 100.0, m.pos.len(), m.idx.len() / 3, t[7], t[14], open_edges(&m)
        );
    }
}
