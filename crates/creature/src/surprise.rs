//! «Удиви меня»: сначала образ жизни, потом пропорции под него.
use crate::genome::{Genome, Node};
use glam::Vec2;

/// Маленький повторяемый генератор: одно зерно даёт одно и то же тело у всех.
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Dice {
        Dice(seed)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * ((self.next() >> 40) as f32 / (1u64 << 24) as f32)
    }

    pub fn pick(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// Пропорции в долях длины туловища (от плеч до таза).
struct Build {
    trunk: (f32, f32),
    girth: (f32, f32),
    neck: (f32, f32),
    neck_up: (f32, f32),
    tail: (f32, f32),
    tail_up: (f32, f32),
    tail_root: (f32, f32),
    head: (f32, f32),
    hump: (f32, f32),
    tall: (f32, f32),
    tone: (f32, f32),
}

const BUILDS: [Build; 4] = [
    // пасётся: бочка, шея вниз или вперёд, лёгкий хвост
    Build { trunk: (0.55, 1.05), girth: (0.36, 0.50), neck: (0.6, 1.0), neck_up: (-0.2, 0.9), tail: (0.5, 0.9), tail_up: (-0.9, -0.3), tail_root: (0.28, 0.42), head: (0.36, 0.50), hump: (0.0, 0.25), tall: (1.05, 1.4), tone: (0.35, 0.9) },
    // ловит из засады: длинный, низкий, тяжёлый хвост
    Build { trunk: (0.6, 1.1), girth: (0.20, 0.30), neck: (0.35, 0.6), neck_up: (-0.1, 0.4), tail: (1.2, 1.9), tail_up: (-0.35, 0.1), tail_root: (0.6, 0.8), head: (0.55, 0.75), hump: (-0.05, 0.1), tall: (0.75, 1.05), tone: (0.2, 0.6) },
    // роется: короткий, плотный, горб над плечами
    Build { trunk: (0.4, 0.75), girth: (0.42, 0.56), neck: (0.35, 0.55), neck_up: (-0.5, 0.2), tail: (0.25, 0.6), tail_up: (-0.8, 0.2), tail_root: (0.25, 0.45), head: (0.50, 0.68), hump: (0.15, 0.45), tall: (0.9, 1.25), tone: (0.45, 1.0) },
    // бродит по мелководью: лёгкое тело на длинной шее
    Build { trunk: (0.45, 0.8), girth: (0.26, 0.38), neck: (1.3, 2.1), neck_up: (0.6, 1.25), tail: (0.6, 1.4), tail_up: (-0.5, 0.5), tail_root: (0.35, 0.5), head: (0.28, 0.40), hump: (0.0, 0.12), tall: (1.0, 1.25), tone: (0.05, 0.5) },
];

impl Genome {
    pub fn surprise(seed: u64) -> Genome {
        let mut d = Dice::new(seed);
        let b = &BUILDS[d.pick(BUILDS.len())];
        let mut roll = |r: (f32, f32)| d.range(r.0, r.1);
        let trunk = roll(b.trunk);
        let girth = trunk * roll(b.girth);
        let tall = roll(b.tall);
        let hump = girth * roll(b.hump);
        let chest = girth * roll((0.95, 1.12));
        let hips = girth * roll((0.78, 1.0));
        let belly = girth * roll((0.92, 1.12));
        let sag = -girth * roll((0.0, 0.14));
        let (neck, neck_up) = (trunk * roll(b.neck), roll(b.neck_up));
        let (tail, tail_up) = (trunk * roll(b.tail), roll(b.tail_up));
        let root = hips * roll(b.tail_root);
        let head = chest * roll(b.head);
        let slope = roll((-0.12, 0.12));
        let curl = roll((-0.35, 0.35));
        let tone = roll(b.tone);
        let bridge = roll((0.0, 0.10)) * trunk;

        let node = |at: Vec2, r: f32, tall: f32, sag: f32| Node { at, half_w: r / tall.sqrt(), half_h: r * tall.sqrt(), sag };
        // туловище
        let mut trunk_nodes = vec![
            node(Vec2::new(trunk * 0.5, 0.0), chest, tall, hump),
            node(Vec2::new(trunk * 0.18, bridge), belly, tall, sag + hump * 0.4),
            node(Vec2::new(-trunk * 0.17, bridge + slope * trunk * 0.5), belly * 0.96, tall, sag),
            node(Vec2::new(-trunk * 0.5, slope * trunk), hips, tall, 0.0),
        ];
        // шея и голова: угол плавно выпрямляется к голове
        let steps = ((neck / 0.24).round() as usize).clamp(2, 5);
        let mut front = vec![];
        let mut p = trunk_nodes[0].at;
        let throat = head * 0.78;
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let a = neck_up * (0.55 + 0.65 * (t * std::f32::consts::PI).sin()) - 0.35 * t * t;
            p += Vec2::new(a.cos(), a.sin()) * neck / steps as f32;
            let r = if i == steps { head } else { (chest * 0.72 + (throat - chest * 0.72) * t.powf(0.7)).max(throat) };
            front.push(node(p, r, 1.0 + 0.15 * (1.0 - t), 0.0));
        }
        // морда: ещё один короткий отрезок вперёд и чуть вниз
        let a = -0.25 + neck_up * 0.12;
        front.push(node(p + Vec2::new(a.cos(), a.sin()) * (head * 2.1).max(0.10), head * 0.54, 0.88, -head * 0.12));
        front.reverse();
        let shoulder = front.len();
        front.append(&mut trunk_nodes);
        let hip = front.len() - 1;
        // хвост
        let left = 16 - front.len();
        let steps = ((tail / 0.26).round() as usize).clamp(2, left.max(2));
        let mut p = front[hip].at;
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let a = tail_up * (0.6 + 0.4 * t) + curl * t;
            p += Vec2::new(-a.cos(), a.sin()) * tail / steps as f32;
            let r = root * (1.0 - t).powf(0.85) + 0.022;
            front.push(node(p, r, 1.08, 0.0));
        }
        let rise = girth * 1.25 + trunk * d.range(0.45, 0.8);
        for n in &mut front {
            n.at.y += rise;
        }
        let mut g = Genome { nodes: front, chest: shoulder as u8, hip: hip as u8, tone };
        g.fix((shoulder + hip) / 2);
        g
    }
}
