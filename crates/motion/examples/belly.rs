//! На сколько брюхо не достаёт до земли, когда зверь лежит: по настоящей коже, стоя и на ходу.
use creature::glam::{Affine3A, Quat, Vec3};
use creature::rig::Rest;
use creature::{Creature, Mesh, zoo};
use motion::{Drive, Walker};
fn main() {
    for (i, g) in zoo::freaks().iter().enumerate() {
        let c = Creature::new(g, 0.02);
        let m = Mesh::build(&c, 0.03, false);
        let (kilos, heart, nose) = m.weigh(&c);
        for (name, slope) in [("ровно", 0.0f32), ("в гору", 0.27), ("под гору", -0.27)] {
            let mut w = Walker::new(Rest { kilos, heart, nose, ..Rest::new(g, &c) });
            let hill = |p: Vec3| p.z * slope;
            let mut d = Drive::default();
            let mut out = vec![];
            for k in 0..240 {
                let v = if k > 100 { w.speeds().1 } else { 0.0 };
                d.vel = Vec3::Z * v;
                d.pos += d.vel / 60.0;
                d.pos.y = hill(d.pos);
                let gr: Vec<f32> = w.probes(&d).into_iter().map(hill).collect();
                w.step(1.0 / 60.0, &d, &gr);
                if k == 99 || k == 180 || k == 200 || k == 220 {
                    // самая низкая точка кожи туловища над землёй, по трём кускам: перёд, середина, зад и хвост
                    let mut low = [9.0f32; 4];
                    for (p, s) in m.pos.iter().zip(&m.skin) {
                        let b = s.bind;
                        if (0..4).any(|j| b.share[j] > 0.3 && b.bone[j] as usize >= creature::rig::LIMB) { continue }
                        let mut q = Vec3::ZERO;
                        for j in 0..4 { let o: Affine3A = w.bones[b.bone[j] as usize]; q += o.transform_point3(*p) * b.share[j]; }
                        let y = d.pos.y + q.y - hill(d.pos + Quat::from_rotation_y(d.yaw) * q);
                        let n = if p.z > w.rest.nodes[w.rest.chest as usize].z { 0 } else if p.z > w.rest.nodes[w.rest.hip as usize].z { 1 } else if p.z > w.rest.nodes.last().unwrap().z * 0.6 { 2 } else { 3 };
                        low[n] = low[n].min(y);
                    }
                    out.push(low.map(|v| (v * 100.0).round() as i32));
                }
            }
            println!("b{i} {name}: перёд, середина, зад, хвост, см: стоя {:?} на ходу {:?}", out[0], &out[1..]);
        }
    }
}
