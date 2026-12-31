//! Карта долины картинкой: cargo run --release -p world --example map -- /tmp/map.ppm [x z ширина]
use glam::Vec2;
use world::{land, map};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let f = |i: usize, d: f32| a.get(i).and_then(|v| v.parse().ok()).unwrap_or(d);
    let (mid, wide) = (Vec2::new(f(1, map::MIDDLE.x), f(2, map::MIDDLE.y)), f(3, map::REACH * 2.1));
    let t = std::time::Instant::now();
    land::height(Vec2::ZERO);
    eprintln!("высоты за {:?}", t.elapsed());
    let n = 900;
    let stones = land::stones();
    let trees: Vec<_> = [land::Kind::Tree, land::Kind::TreeFern, land::Kind::Kapok, land::Kind::Slim, land::Kind::Gnarl, land::Kind::Mangrove].map(land::plant).into_iter().flatten().collect();
    eprintln!("камней {}, деревьев {}, за {:?}", stones.len(), trees.len(), t.elapsed());
    let mut img = vec![0u8; n * n * 3];
    for j in 0..n {
        for i in 0..n {
            let p = mid + (Vec2::new(i as f32, j as f32) / n as f32 - 0.5) * wide;
            let h = land::height(p);
            let c = land::cover(p);
            let g = land::grass_on(p, &c);
            let mut v = [0.80, 0.72, 0.55];
            let mut mix = |to: [f32; 3], k: f32| (0..3).for_each(|q| v[q] += (to[q] - v[q]) * k);
            mix([0.35, 0.25, 0.15], c.forest * 0.7);
            mix([0.45, 0.36, 0.28], c.mud);
            mix([0.45, 0.45, 0.48], c.rock);
            mix([0.95, 0.75, 0.3], c.mineral);
            mix([0.72, 0.30, 0.16], c.clay);
            mix([0.30, 0.50, 0.18], g);
            mix([0.70, 0.55, 0.35], c.trail);
            let s = land::steep(p);
            mix([0.25, 0.22, 0.22], ((s - 0.18) * 4.0).clamp(0.0, 1.0));
            if h < land::WATER { mix([0.1, 0.35, 0.55], (0.35 + (land::WATER - h)).min(0.95)) }
            let e = wide / n as f32;
            let lit = 0.75 + 0.6 * ((land::height(p + Vec2::new(-e, -e)) - h) / e * -0.6).clamp(-0.8, 0.8);
            let dim = if land::edge(p) < 0.0 { 0.5 } else { 1.0 };
            for q in 0..3 { img[(i + j * n) * 3 + q] = (v[q] * lit * dim * 255.0).clamp(0.0, 255.0) as u8 }
        }
    }
    let mut dot = |x: f32, z: f32, r: f32, c: [u8; 3]| {
        let q = ((Vec2::new(x, z) - mid) / wide + 0.5) * n as f32;
        let k = (r / wide * n as f32).max(0.7);
        for j in (q.y - k) as i32..=(q.y + k) as i32 {
            for i in (q.x - k) as i32..=(q.x + k) as i32 {
                if (0..n as i32).contains(&i) && (0..n as i32).contains(&j) && (i as f32 - q.x).hypot(j as f32 - q.y) <= k {
                    let o = (i as usize + j as usize * n) * 3;
                    img[o..o + 3].copy_from_slice(&c);
                }
            }
        }
    };
    for (c, s, ..) in &stones { dot(c.x, c.z, s.x * 0.5, [120, 120, 130]) }
    for t in &trees { dot(t.at.x, t.at.z, 1.0, [20, 70, 25]) }
    for t in land::plant(land::Kind::Berry) { dot(t.at.x, t.at.z, 1.0, [235, 110, 20]) }
    let mut out = format!("P6 {n} {n} 255\n").into_bytes();
    out.extend(img);
    std::fs::write(&a[0], out).unwrap();
}
