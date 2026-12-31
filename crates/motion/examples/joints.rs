//! Ноги с двумя и тремя суставами, растянутые как попало: где и когда кость поворачивается слишком резко.
//! cargo run --release -p motion --example joints 0 6   (наборы зёрен от и до, предел в тестах 1.1 рад за кадр)
use creature::creature::Body;
use creature::glam::{Affine3A, Quat, Vec3};
use creature::rig::{LIMB, PER_LIMB, Rest};
use creature::stick::Joint;
use creature::surprise::Dice;
use creature::{Creature, Genome, wild, zoo};
use motion::{Drive, Walker};

const DT: f32 = 1.0 / 60.0;

fn jointed(g: &Genome, count: usize, seed: u64) -> Genome {
    let (mut g, mut d) = (g.clone(), Dice::new(seed));
    for i in 0..g.pieces.len() {
        if g.pieces[i].limb.is_none() { continue; }
        g = Creature::new(&g, 0.03).jointed(&g, i, count);
        for k in 0..count - 1 {
            let c = Creature::new(&g, 0.03);
            let Body::Limb(r) = &c.grown[i].body else { continue };
            let by = Vec3::new(d.range(-0.08, 0.20), d.range(-0.12, 0.12), d.range(-0.22, 0.22)) * r.hip.distance(r.ankle);
            g = c.bend(&g, i, Joint::Mid(k as u8), r.mids[k] + by);
        }
    }
    g.fix(5);
    g
}

fn worst(g: &Genome) -> (f32, String) {
    let c = Creature::new(g, 0.02);
    let (kilos, heart, nose) = creature::Mesh::build(&c, 0.05, true).weigh(&c);
    let mut w = Walker::new(Rest { kilos, heart, nose, ..Rest::new(g, &c) });
    let (walk, jog, dash) = w.speeds();
    let mut d = Drive::default();
    let hill = |p: Vec3| 0.12 * (p.x * 0.7).sin() + 0.16 * (p.z * 0.5).cos();
    let mut worst = (0.0f32, String::new());
    for (speed, turn) in [(0.0, 0.0), (walk, 0.6), (jog, -1.0), (dash, 0.0), (jog, 1.4), (0.0, 0.0)] {
        let mut last: Option<Vec<Affine3A>> = None;
        for k in 0..120 {
            d.yaw += turn * DT;
            let now = d.vel.length() + (speed - d.vel.length()).clamp(-20.0 * DT, 14.0 * DT);
            d.vel = Quat::from_rotation_y(d.yaw) * Vec3::Z * now;
            d.pos += d.vel * DT;
            d.pos.y = hill(d.pos);
            let ground: Vec<f32> = w.probes(&d).into_iter().map(hill).collect();
            w.step(DT, &d, &ground);
            if let Some(old) = &last {
                for (i, l) in w.rest.limbs.iter().enumerate().filter(|(_, l)| l.stand) {
                    let base = LIMB + i * PER_LIMB;
                    for j in (0..4 + l.extra as usize).filter(|j| *j != 2) {
                        let q = |m: &[Affine3A]| Quat::from_mat3a(&m[base + j].matrix3);
                        let t = q(&w.bones).angle_between(q(old));
                        if t > worst.0 {
                            let far = |m: &[Affine3A]| m[base].transform_point3(l.hip).distance(m[base + 1].transform_point3(l.ankle)) / l.hip.distance(l.ankle);
                            worst = (t, format!("скорость {speed:.1} кадр {k} нога {i} кость {j} суставов {} бедро {:.2}; до щиколотки в долях покоя было {:.3} стало {:.3}", l.extra + 1, w.hip_height(), far(old), far(&w.bones)));
                        }
                    }
                }
            }
            last = Some(w.bones.clone());
        }
    }
    worst
}

fn main() {
    let v: Vec<u64> = std::env::args().skip(1).map(|a| a.parse().unwrap()).collect();
    let list: Vec<(String, Genome)> = (v[0]..v[1]).flat_map(|s| zoo::all().iter().chain(wild::more()).enumerate().map(move |(i, g)| (format!("набор {s} зверь {i}"), jointed(g, 2 + (i + s as usize) % 2, 77 + i as u64 + 1000 * s))).collect::<Vec<_>>()).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let all = std::sync::Mutex::new(vec![]);
    std::thread::scope(|t| {
        for _ in 0..8 {
            t.spawn(|| while let Some((name, g)) = list.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                let w = worst(g);
                all.lock().unwrap().push((w.0, format!("{name}: {:.2} {}", w.0, w.1)));
            });
        }
    });
    let mut all = all.into_inner().unwrap();
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("зверей {}, резче 1.1: {}", all.len(), all.iter().filter(|a| a.0 > 1.1).count());
    all.iter().take(12).for_each(|a| println!("{}", a.1));
}
