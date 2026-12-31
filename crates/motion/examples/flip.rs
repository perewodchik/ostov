//! Где у зверя нога поворачивается слишком резко: номер готового или зерно дикого.
use creature::glam::{Affine3A, Quat, Vec3};
use creature::rig::{LIMB, PER_LIMB, Rest};
use creature::{Creature, Genome, wild};
use motion::{Drive, Walker};
fn main() {
    const DT: f32 = 1.0 / 60.0;
    for a in std::env::args().skip(1) {
        let mut g = match a.strip_prefix('p') {
            Some("9") => wild::flyer().clone(),
            Some(i) => wild::more()[i.parse::<usize>().unwrap() - 4].clone(),
            None => Genome::wild(a.parse().unwrap()),
        };
        g.fix(5);
        let c = Creature::new(&g, 0.02);
        let (kilos, heart, nose) = creature::Mesh::build(&c, 0.05, true).weigh(&c);
        let mut w = Walker::new(Rest { kilos, heart, nose, ..Rest::new(&g, &c) });
        let (walk, jog, dash) = w.speeds();
        println!("{a}: шаг {walk:.2} бег {jog:.2} рывок {dash:.2} бедро {:.2}", w.hip_height());
        let mut d = Drive::default();
        let hill = |p: Vec3| 0.12 * (p.x * 0.7).sin() + 0.16 * (p.z * 0.5).cos();
        for (speed, turn) in [(0.0, 0.0), (walk, 0.6), (jog, -1.0), (dash, 0.0), (jog, 1.4), (0.0, 0.0)] {
            let mut last: Option<Vec<Affine3A>> = None;
            let mut worst = (0.0f32, String::new());
            for k in 0..120 {
                d.yaw += turn * DT;
                let now = d.vel.length() + (speed - d.vel.length()).clamp(-20.0 * DT, 14.0 * DT);
                d.vel = Quat::from_rotation_y(d.yaw) * Vec3::Z * now;
                d.pos += d.vel * DT;
                d.pos.y = hill(d.pos);
                let ground: Vec<f32> = w.probes(&d).into_iter().map(hill).collect();
                w.step(DT, &d, &ground);
                if let Some(old) = &last {
                    for (i, l) in w.rest.limbs.iter().enumerate() {
                        for j in 0..3 {
                            let b = LIMB + i * PER_LIMB + j;
                            let t = Quat::from_mat3a(&w.bones[b].matrix3).angle_between(Quat::from_mat3a(&old[b].matrix3));
                            if t > worst.0 {
                                let at = |m: &[Affine3A]| [m[b - j].transform_point3(l.hip), m[b - j].transform_point3(l.knee), m[b - j + 1].transform_point3(l.ankle), m[b - j + 2].transform_point3(l.ball)];
                                worst = (t, format!("кадр {k} нога {i} кость {j}\n    было  {:.2?}\n    стало {:.2?}", at(old), at(&w.bones)));
                            }
                        }
                    }
                }
                last = Some(w.bones.clone());
            }
            println!("  {speed:.1} поворот {turn}: {:.2} {}", worst.0, if worst.0 > 0.8 { worst.1 } else { String::new() });
        }
    }
}
