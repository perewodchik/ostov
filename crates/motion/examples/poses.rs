//! Лента поз без Godot и видеокарты: серое тело, земля и время. Для быстрой проверки глазами.
//!   cargo run -p motion --profile quick --example poses -- выход.ppm p0,p2 lie 0.3,0.6,1.5 [side|front|top] [наклон]
use creature::glam::{Quat, Vec3};
use creature::rig::Rest;
use creature::{Creature, Genome, Mesh, wild, zoo};
use motion::{Ask, Drive, Walker};

const DT: f32 = 1.0 / 60.0;
const W: usize = 400;
const H: usize = 250;

fn who(s: &str) -> Genome {
    let n: usize = s[1..].parse().unwrap();
    let mut g = match (&s[..1], n) {
        ("k", _) => creature::species::species(n).clone(),
        ("c", _) => creature::species::cub(n).clone(),
        ("s", _) => Genome::surprise(n as u64),
        ("w", _) => Genome::wild(n as u64),
        (_, 3) => zoo::blob(),
        (_, 4..=8) => wild::more()[n - 4].clone(),
        (_, 9) => wild::flyer().clone(),
        (_, 10..=12) => wild::dressed()[n - 10].clone(),
        _ => zoo::all()[n % 3].clone(),
    };
    g.fix(5);
    g
}

pub fn ask(pose: &str) -> Ask {
    let z = Ask::default();
    match pose {
        "stoop" => Ask { stoop: 1.0, chew: 1.0, ..z },
        "graze" => Ask { stoop: 1.0, chew: 1.0, easy: 1.0, ..z },
        "bush" => Ask { stoop: 1.0, stoop_y: 0.7, ..z },
        "lie" => Ask { lie: 1.0, ..z },
        "sleep" => Ask { lie: 1.0, sleep: 1.0, ..z },
        "limp" => Ask { limp: 1.0, ..z },
        "crouch" => Ask { crouch: 1.0, ..z },
        "bristle" => Ask { bristle: 1.0, ..z },
        _ => z,
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let view = a.get(4).map_or("side", |s| s.as_str());
    let slope: f32 = a.get(5).map_or(0.0, |s| s.parse().unwrap());
    let times: Vec<f32> = a[3].split(',').map(|t| t.parse().unwrap()).collect();
    let mut rows: Vec<Vec<u8>> = vec![];
    for name in a[1].split(',') {
        let g = who(name);
        let c = Creature::new(&g, 0.02);
        let m = Mesh::build(&c, 0.022, true);
        let (kilos, heart, nose) = m.weigh(&c);
        let r = Rest { kilos, heart, nose, ..Rest::new(&g, &c) };
        let size = r.nodes[0].z.max(r.nose) - r.nodes.last().unwrap().z;
        let top = r.nodes.iter().map(|n| n.y).fold(0.0, f32::max);
        let scale = (W as f32 / (size * 1.05 + 0.3)).min(H as f32 / (top * 1.05 + 0.3 + if view == "top" { size * 0.5 } else { 0.0 }));
        let mid = (r.nose + r.nodes.last().unwrap().z) * 0.5;
        for pose in a[2].split(',') {
            let hill = |p: Vec3| p.z * slope + p.x * slope * 0.6;
            let mut w = Walker::new(r.clone());
            let speed = if pose == "crouch" { 0.5 * w.speeds().0 } else { 0.0 };
            let mut d = Drive::default();
            let step = |w: &mut Walker, d: &mut Drive| {
                d.vel = Vec3::Z * speed;
                d.pos += d.vel * DT;
                d.pos.y = hill(d.pos);
                let ground: Vec<f32> = w.probes(d).into_iter().map(hill).collect();
                w.step(DT, d, &ground);
            };
            for _ in 0..60 { step(&mut w, &mut d); }
            w.ask = ask(pose);
            if let Some(k) = pose.strip_prefix("gesture") { w.gesture(k.parse().unwrap()); }
            let mut t = 0.0;
            let mut strip: Vec<Vec<u8>> = vec![];
            for to in &times {
                while t < *to { step(&mut w, &mut d); t += DT; }
                let turn = match view { "front" => 0.35f32, "back" => 2.6, _ => 1.15 };
                let pitch = if view == "top" { 1.1f32 } else { 0.12 };
                let q = Quat::from_rotation_x(pitch) * Quat::from_rotation_y(turn);
                // экран: вправо, вверх, к камере
                let put = |p: Vec3| { let v = q * (p - Vec3::Z * mid); (W as f32 * 0.5 + v.x * scale, H as f32 * if view == "top" { 0.55 } else { 0.86 } - v.y * scale, v.z) };
                let mut img = vec![[205u8, 214, 222]; W * H];
                let mut deep = vec![f32::MIN; W * H];
                let mut tri = |v: [Vec3; 3], color: Option<[f32; 3]>| {
                    let s = v.map(put);
                    let n = (v[1] - v[0]).cross(v[2] - v[0]).normalize_or(Vec3::Y);
                    let n = if (q * n).z < 0.0 { -n } else { n };
                    let light = 0.35 + 0.65 * (q * n).dot(Vec3::new(-0.35, 0.75, 0.6).normalize()).max(0.0);
                    let area = (s[1].0 - s[0].0) * (s[2].1 - s[0].1) - (s[2].0 - s[0].0) * (s[1].1 - s[0].1);
                    if area.abs() < 1e-6 { return; }
                    let (x0, x1) = (s.iter().map(|p| p.0).fold(f32::MAX, f32::min).max(0.0) as usize, (s.iter().map(|p| p.0).fold(0.0, f32::max) as usize + 1).min(W));
                    let (y0, y1) = (s.iter().map(|p| p.1).fold(f32::MAX, f32::min).max(0.0) as usize, (s.iter().map(|p| p.1).fold(0.0, f32::max) as usize + 1).min(H));
                    for y in y0..y1 { for x in x0..x1 {
                        let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                        let e = |a: (f32, f32, f32), b: (f32, f32, f32)| ((b.0 - a.0) * (py - a.1) - (b.1 - a.1) * (px - a.0)) / area;
                        let (a, b, c) = (e(s[1], s[2]), e(s[2], s[0]), e(s[0], s[1]));
                        if a < 0.0 || b < 0.0 || c < 0.0 { continue; }
                        let z = a * s[0].2 + b * s[1].2 + c * s[2].2;
                        if z > deep[y * W + x] {
                            deep[y * W + x] = z;
                            let k = color.unwrap_or([0.80, 0.62, 0.45]);
                            img[y * W + x] = [0, 1, 2].map(|i| (255.0 * k[i] * light) as u8);
                        }
                    }}
                };
                let y = |p: Vec3| p.with_y(hill(d.pos + p) - d.pos.y);
                for i in -8..8 { for j in -8..8 {
                    let p = |a: i32, b: i32| y(Vec3::new(a as f32 * 0.5, 0.0, b as f32 * 0.5 + mid));
                    let k = if (i + j) % 2 == 0 { [0.52, 0.62, 0.45] } else { [0.60, 0.70, 0.52] };
                    tri([p(i, j), p(i, j + 1), p(i + 1, j)], Some(k));
                    tri([p(i + 1, j), p(i, j + 1), p(i + 1, j + 1)], Some(k));
                }}
                let pos: Vec<Vec3> = m.pos.iter().zip(&m.skin).map(|(p, s)| (0..4).filter(|k| s.bind.share[*k] > 0.0).map(|k| w.bones[s.bind.bone[k] as usize].transform_point3(*p) * s.bind.share[k]).sum()).collect();
                for t in m.index.chunks(3) {
                    tri([0, 1, 2].map(|k| pos[t[k] as usize]), None);
                }
                strip.push(img.into_iter().flatten().collect());
            }
            let mut row = vec![];
            for y in 0..H { for s in &strip { row.extend_from_slice(&s[y * W * 3..(y + 1) * W * 3]); } }
            rows.push(row);
        }
    }
    let mut out = format!("P6\n{} {}\n255\n", W * times.len(), H * rows.len()).into_bytes();
    rows.into_iter().for_each(|r| out.extend(r));
    std::fs::write(&a[0], out).unwrap();
}
