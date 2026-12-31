//! Быстрый взгляд на вещи без игры: форма, свет и краска вершин, без узоров шейдера.
//! cargo run --profile quick -p life --example things -- /tmp/things.ppm bone4 bone5 meat0 nest0
use glam::{Mat4, Vec3};
use life::props::{self, Shape};

fn shape(name: &str) -> Shape {
    let cut = name.find(|c: char| c.is_ascii_digit()).unwrap_or(name.len());
    let k: usize = name[cut..].trim_end_matches('r').parse().unwrap_or(0);
    let rough = name.ends_with('r');
    match &name[..cut] {
        "bone" => props::relic(k as u8, rough),
        "meat" => {
            let mut s = props::carcass(k as u8, rough);
            (0..props::portions(k as u8)).for_each(|i| s.add(&props::flesh(k as u8, i, rough)));
            s
        }
        "ribs" => props::carcass(k as u8, rough),
        "nest" => {
            let n = life::nests().into_iter().find(|n| n.kind == k as u8).unwrap();
            props::nest(&n, rough).things
        }
        "home" => props::home(k, rough).things,
        "bush" => {
            let mut s = props::bush(k as u32, rough);
            s.color.iter_mut().zip(&s.what).for_each(|(c, w)| *c = if w[0] < 0.5 { [0.06, 0.13, 0.03, 1.0] } else { [0.14, 0.1, 0.07, 1.0] });
            s
        }
        "fruit" => props::fruit(k as u32, rough),
        "shell" => props::shell(k as u32, rough),
        _ => props::morsel(rough),
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    const N: usize = 480;
    let wide = a.len() - 1;
    let cols = wide.min(4);
    let rows = wide.div_ceil(4);
    let mut img = vec![[0.55f32, 0.48, 0.38]; N * cols * N * rows];
    for (i, name) in a[1..].iter().enumerate() {
        let s = shape(name);
        println!("{name}: треугольников {}", s.index.len() / 3);
        let (lo, hi) = s.pos.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
        let mid = (lo + hi) * 0.5;
        let r = (hi - lo).length() * 0.5;
        let eye = mid + Vec3::new(0.65, 0.60, 0.80).normalize() * r * 2.7;
        let m = Mat4::perspective_rh(0.75, 1.0, 0.01, 50.0) * Mat4::look_at_rh(eye, mid, Vec3::Y);
        let sun = Vec3::new(-0.75, 0.72, 0.80).normalize();
        let mut depth = vec![1f32; N * N];
        for t in s.index.chunks(3) {
            let k = [t[0] as usize, t[1] as usize, t[2] as usize];
            let p = k.map(|k| m.project_point3(s.pos[k])).map(|q| Vec3::new((q.x * 0.5 + 0.5) * N as f32, (0.5 - q.y * 0.5) * N as f32, q.z));
            let area = (p[1] - p[0]).truncate().perp_dot((p[2] - p[0]).truncate());
            if area.abs() < 1e-9 {
                continue;
            }
            let front = area > 0.0;
            let min = p[0].min(p[1]).min(p[2]).max(Vec3::ZERO);
            let max = p[0].max(p[1]).max(p[2]);
            for y in min.y as usize..=(max.y as usize).min(N - 1) {
                for x in min.x as usize..=(max.x as usize).min(N - 1) {
                    let q = glam::Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let e = |a: usize, b: usize| (p[b].truncate() - p[a].truncate()).perp_dot(q - p[a].truncate()) / area;
                    let w = [e(1, 2), e(2, 0), e(0, 1)];
                    if w.iter().any(|w| *w < 0.0) {
                        continue;
                    }
                    let z = w[0] * p[0].z + w[1] * p[1].z + w[2] * p[2].z;
                    if z >= depth[y * N + x] || z < 0.0 {
                        continue;
                    }
                    depth[y * N + x] = z;
                    let n = (s.normal[k[0]] * w[0] + s.normal[k[1]] * w[1] + s.normal[k[2]] * w[2]).normalize_or(Vec3::Y);
                    let n = if front { n } else { -n };
                    let lit = 0.35 + 0.25 * n.y + 2.0 * n.dot(sun).max(0.0);
                    let open = if s.what[k[0]][0] < 1.5 { s.color[k[0]][3] * w[0] + s.color[k[1]][3] * w[1] + s.color[k[2]][3] * w[2] } else { 1.0 };
                    let c = std::array::from_fn(|j| (s.color[k[0]][j] * w[0] + s.color[k[1]][j] * w[1] + s.color[k[2]][j] * w[2]) * lit * (0.35 + 0.65 * open));
                    img[(i / 4 * N + y) * N * cols + i % 4 * N + x] = c;
                }
            }
        }
    }
    let mut out = format!("P6 {} {} 255\n", N * cols, N * rows).into_bytes();
    out.extend(img.iter().flatten().map(|c| ((c / (c + 0.45) * 1.35).clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8));
    std::fs::write(&a[0], out).unwrap();
}
