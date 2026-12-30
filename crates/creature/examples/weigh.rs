//! Масса, центр тяжести и опора у зверей из набора: по ним выбраны пороги равновесия.
use creature::rig::Rest;
use creature::{Creature, Genome, Mesh, zoo};
fn main() {
    let mut all: Vec<(String, Genome)> = zoo::all().iter().enumerate().map(|(i, g)| (format!("p{i}"), g.clone())).collect();
    for i in 0..4 {
        if let Some(g) = std::fs::read(format!("/tmp/zver{i}")).ok().and_then(|b| creature::Genome::from_bytes(&b)) {
            all.push((format!("b{i}"), g));
        }
    }
    all.extend((0..24).map(|i| (format!("s{i}"), Genome::surprise(i))));
    for (n, g) in all {
        let c = Creature::new(&g, 0.02);
        let m = Mesh::build(&c, 0.03, false);
        let (kilos, heart) = m.weigh(&c);
        let r = Rest::new(&g, &c);
        let legs: Vec<_> = r.limbs.iter().filter(|l| l.stand).collect();
        let (lo, hi) = legs.iter().fold((9.0f32, -9.0f32), |a, l| (a.0.min(l.ball.z - 0.6 * l.ball.distance(l.toe)), a.1.max(l.toe.z)));
        let wide = legs.iter().map(|l| l.ball.x.abs()).fold(0.0, f32::max);
        let area: f32 = legs.iter().map(|l| l.thick * l.thick).sum();
        let h = legs.iter().map(|l| l.hip.y).sum::<f32>() / legs.len().max(1) as f32;
        println!("{n:4} {kilos:6.0} кг  центр z {:5.2} y {:4.2} x {:5.2}  опора {lo:5.2}..{hi:5.2} ширина {wide:4.2}  ног {} бедро {h:4.2} сила {:5.2}", heart.z, heart.y, heart.x, legs.len(), area / (kilos / 1000.0).powf(2.0 / 3.0) * 10.0);
    }
}
