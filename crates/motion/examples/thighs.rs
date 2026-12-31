//! Проходят ли ноги друг сквозь друга и не скачет ли двуногий на бегу.
//! cargo run --release -p motion --example thighs [зверь.zver ...]
//! Для каждого хода: зазор между кожей левой и правой ноги, см (минус: одна в другой), насколько бедро уходит в туловище
//! глубже, чем в покое, доля шагов, где левая и правая оторвались почти разом, доля кадров в воздухе и качка корпуса в долях высоты бедра.
use creature::glam::{Affine3A, Quat, Vec3};
use creature::rig::{LIMB, PER_LIMB, Rest};
use creature::{Creature, Genome, Mesh, wild, zoo};
use motion::{Drive, Walker};

const DT: f32 = 1.0 / 60.0;

/// Кожа одной ноги: точка покоя и кость, за которую она держится почти целиком.
type Skin = Vec<(Vec3, usize)>;

/// Кусок ноги: кость и радиус по длине, снятый с самой сетки.
struct Tube { bone: usize, a: Vec3, b: Vec3, r: [f32; 6] }

fn along(a: Vec3, b: Vec3, p: Vec3) -> (f32, f32) {
    let t = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-9)).clamp(0.0, 1.0);
    (t, p.distance(a.lerp(b, t)))
}

fn main() {
    let mut list: Vec<(String, Genome)> = zoo::all().iter().chain(wild::more()).enumerate().map(|(i, g)| (format!("зверь {i}"), g.clone())).collect();
    for a in std::env::args().skip(1) {
        list.push((a.rsplit(['/', '\\']).next().unwrap().into(), Genome::from_bytes(&std::fs::read(&a).unwrap()).expect("не зверь")));
    }
    let out: Vec<String> = std::thread::scope(|s| list.iter().map(|(n, g)| s.spawn(move || look(n, g))).collect::<Vec<_>>().into_iter().map(|t| t.join().unwrap()).collect());
    out.iter().for_each(|o| print!("{o}"));
}

fn look(name: &str, g: &Genome) -> String {
    let c = Creature::new(g, 0.02);
    let m = Mesh::build(&c, 0.025, true);
    let (kilos, heart, nose) = m.weigh(&c);
    let w = Walker::new(Rest { kilos, heart, nose, ..Rest::new(g, &c) });
    let legs: Vec<usize> = (0..w.rest.limbs.len()).filter(|i| w.rest.limbs[*i].stand).collect();
    let mut parts: Vec<(Skin, Vec<Tube>)> = vec![];
    for &i in &legs {
        let (l, base) = (&w.rest.limbs[i], LIMB + i * PER_LIMB);
        let skin: Skin = m.pos.iter().zip(&m.skin).filter_map(|(p, s)| (0..4).find(|k| s.bind.share[*k] > 0.8 && (base..base + PER_LIMB).contains(&(s.bind.bone[*k] as usize))).map(|k| (*p, s.bind.bone[k] as usize))).collect();
        let low = l.middle().first().copied().unwrap_or(l.ankle);
        let tubes = [(base, l.hip, l.knee), (base + 1, l.knee, low), (base + 2, l.ankle, l.ball)].into_iter().map(|(bone, a, b)| {
            let mut all: [Vec<f32>; 6] = Default::default();
            for (p, _) in skin.iter().filter(|s| s.1 == bone) {
                let (t, d) = along(a, b, *p);
                all[((t * 6.0) as usize).min(5)].push(d);
            }
            Tube { bone, a, b, r: all.map(|mut v| { v.sort_by(f32::total_cmp); v.get(v.len() / 4).copied().unwrap_or(0.0) }) }
        }).collect();
        parts.push((skin, tubes));
    }
    let gap = |bones: &[Affine3A], a: usize, b: usize| -> f32 {
        let mut least = 1.0f32;
        for (p, bone) in parts[a].0.iter().step_by(3) {
            let at = bones[*bone].transform_point3(*p);
            for t in &parts[b].1 {
                let (k, d) = along(bones[t.bone].transform_point3(t.a), bones[t.bone].transform_point3(t.b), at);
                let r = t.r[((k * 6.0) as usize).min(5)];
                if r > 0.0 { least = least.min(d - r) }
            }
        }
        least
    };
    // бедро против туловища: точка кожи бедра там, где тело было бы в покое
    let belly = |bones: &[Affine3A], a: usize| -> f32 {
        let l = &w.rest.limbs[legs[a]];
        let back = bones[l.at.round() as usize].inverse();
        parts[a].0.iter().step_by(5).filter(|s| s.1 == LIMB + legs[a] * PER_LIMB).map(|(p, bone)| {
            let was = c.torso.field(*p);
            if was < 0.0 { return 0.0 }
            -c.torso.field(back.transform_point3(bones[*bone].transform_point3(*p)))
        }).fold(0.0, f32::max)
    };
    let pairs: Vec<(usize, usize)> = (0..legs.len()).flat_map(|a| (0..legs.len()).map(move |b| (a, b))).filter(|(a, b)| {
        let (x, y) = (&w.rest.limbs[legs[*a]], &w.rest.limbs[legs[*b]]);
        a != b && x.side != y.side && x.piece == y.piece
    }).collect();
    let still = vec![Affine3A::IDENTITY; w.bones.len().max(256)];
    let calm = pairs.iter().map(|(a, b)| gap(&still, *a, *b)).fold(1.0, f32::min);
    let mut text = format!("{name}: ног {}, точек {:?}, бедро {:.2}, зазор в покое {:.1}\n", legs.len(), parts.iter().map(|p| p.0.len()).collect::<Vec<_>>(), w.hip_height(), calm * 100.0);
    if legs.is_empty() { return text }
    let mut w = Walker::new(w.rest.clone());
    let (walk, jog, dash) = w.speeds();
    let hill = |p: Vec3| 0.12 * (p.x * 0.7).sin() + 0.16 * (p.z * 0.5).cos();
    let mix = 0.5 * (jog + dash);
    for (how, speed, turn, rough) in [("шаг", walk, 0.0, false), ("бег", jog, 0.0, false), ("бег по кочкам", jog, 0.0, true), ("бег кругом", jog, 1.8, true), ("между", mix, 0.0, true), ("рывок", dash, 0.0, false), ("рывок по кочкам", dash, 0.0, true), ("рывок кругом", dash, 1.8, true)] {
        let mut d = Drive::default();
        w = Walker::new(w.rest.clone());
        let (mut least, mut inside, mut both, mut n, mut low, mut high) = (1.0f32, 0.0f32, 0, 0, f32::MAX, f32::MIN);
        let (mut offs, mut steps, mut together): (Vec<Vec<usize>>, usize, usize) = (vec![vec![]; legs.len()], 0, 0);
        let mut was = vec![true; legs.len()];
        for k in 0..600 {
            d.yaw += turn * DT;
            let now = d.vel.length() + (speed - d.vel.length()).clamp(-20.0 * DT, 14.0 * DT);
            d.vel = Quat::from_rotation_y(d.yaw) * Vec3::Z * now;
            d.pos += d.vel * DT;
            let land = |p: Vec3| if rough { hill(p) } else { 0.0 };
            d.pos.y = land(d.pos);
            let ground: Vec<f32> = w.probes(&d).into_iter().map(land).collect();
            w.step(DT, &d, &ground);
            if k < 60 { continue }
            let down: Vec<bool> = legs.iter().map(|i| w.sole(*i).1).collect();
            for (j, x) in down.iter().enumerate() { if was[j] && !x { offs[j].push(k) } }
            was = down.clone();
            n += 1;
            both += usize::from(down.iter().all(|x| !x));
            if k % 2 == 0 {
                least = pairs.iter().map(|(a, b)| gap(&w.bones, *a, *b)).fold(least, f32::min);
                inside = (0..legs.len()).map(|a| belly(&w.bones, a)).fold(inside, f32::max);
            }
            let y = w.bones[w.rest.hip as usize].transform_point3(w.rest.nodes[w.rest.hip as usize]).y;
            (low, high) = (low.min(y), high.max(y));
        }
        for (a, b) in pairs.iter().filter(|(a, b)| a < b) {
            for t in offs[*a].windows(2) {
                for x in offs[*b].iter().filter(|x| t[0] <= **x && **x < t[1]) {
                    let f = (x - t[0]) as f32 / (t[1] - t[0]) as f32;
                    steps += 1;
                    together += usize::from(!(0.25..=0.75).contains(&f));
                }
            }
        }
        text += &format!("  {how:<16} {speed:.1} м/с: зазор {:5.1}  в теле {:4.1}  разом {together}/{steps}  шагов {:?}  в воздухе {}%  качка {:.3}\n", least * 100.0, inside * 100.0, offs.iter().map(|o| o.len()).collect::<Vec<_>>(), both * 100 / n, (high - low) / w.hip_height());
    }
    text
}
