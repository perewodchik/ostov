//! Сходятся ли тела диких видов с тем, что о них написано в `life::kinds`, и стоят ли они на ногах.
//! Таблица: cargo test -p motion --profile quick --test species -- --nocapture
use creature::rig::Rest;
use creature::{Creature, Genome, Mesh, species};
use life::kinds::KINDS;
use motion::{Drive, Walker};

struct Size { kilos: f32, back: f32, half: f32, w: Walker }

fn measure(g: &Genome) -> Size {
    let c = Creature::new(g, 0.02);
    let m = Mesh::build(&c, 0.018, true);
    let (kilos, heart, nose) = m.weigh(&c);
    let w = Walker::new(Rest { kilos, heart, nose, ..Rest::new(g, &c) });
    let r = &w.rest;
    // спина у панцирника это верх панциря; рога и перья в рост не идут
    let shell = c.hard.pos.iter().zip(&c.hard.kind).filter(|(_, k)| (2.1..2.5).contains(*k)).map(|(p, _)| p.y).fold(0.0, f32::max);
    let back = (r.chest as usize..=r.hip as usize).map(|i| r.nodes[i].y + r.girth[i].y).fold(shell, f32::max);
    let half = (nose - r.nodes[r.hip as usize].z + r.girth[r.hip as usize].y) * 0.5;
    Size { kilos, back, half, w }
}

#[test]
fn bodies_match_kinds() {
    for (i, k) in KINDS.iter().enumerate() {
        for (who, g) in [(k.name.to_string(), species::species(i)), (format!("{} мал.", k.name), species::cub(i))] {
            let s = measure(g);
            let (walk, trot, run) = s.w.speeds();
            println!("{who:14} шаг {walk:4.2} бег {trot:4.2} рывок {run:4.2} м/с  бедро {:4.2}  спина {:4.2} м  вес {:5.1} кг  полудлина {:4.2} м", s.w.hip_height(), s.back, s.kilos, s.half);
            let t = &s.w.stance;
            assert!(t.fall < 0.05 && t.tip.abs() < 0.05 && t.list.abs() < 0.02, "{who} не держится на ногах: {t:?}");
            if who == k.name {
                let near = |a: f32, b: f32, by: f32| (a / b - 1.0).abs() < by;
                assert!(near(s.kilos, k.kilos, 0.08) && near(s.back, k.high, 0.08) && near(s.half, k.reach, 0.18), "{who}: записано {} кг, {} м, полудлина {}", k.kilos, k.high, k.reach);
                assert!(k.pace[0] <= walk && k.pace[1] <= trot && k.pace[2] <= run * if k.name == "Скок" { 1.4 } else { 1.0 }, "{who}: записан быстрее, чем умеет");
            }
        }
    }
}

/// На каждом ходу корпус не проваливается и не разлетается.
#[test]
fn they_run() {
    for i in 0..species::SPECIES {
        for g in [species::species(i), species::cub(i)] {
            let mut w = measure(g).w;
            let v = w.speeds();
            for speed in [v.0, v.1, v.2] {
                let mut d = Drive::default();
                w = Walker::new(w.rest.clone());
                let hip = w.rest.hip as usize;
                let stand = w.rest.nodes[hip].y;
                let mut low = f32::MAX;
                for k in 0..240 {
                    d.vel = creature::glam::Vec3::Z * (d.vel.z + 12.0 / 60.0).min(speed);
                    d.pos += d.vel / 60.0;
                    let ground = vec![0.0; w.probes(&d).len()];
                    w.step(1.0 / 60.0, &d, &ground);
                    let p = w.bones[hip].transform_point3(w.rest.nodes[hip]);
                    assert!(p.is_finite() && p.y < 1.6 * stand + 0.2, "{i}: таз улетел на {p}");
                    if k > 60 { low = low.min(p.y) }
                }
                assert!(low > 0.55 * stand, "{i}: на {speed:.1} м/с проседает до {low:.2} из {stand:.2}");
            }
        }
    }
}
