//! Перепонка крыла: натянута от длинного пальца и руки до бока, как у птеродактиля. Это тонкий лист, а не мясо,
//! поэтому он строится отдельно от кожи: передний край держится за кости руки, задний за хребет, и крыло складывается само.
use crate::creature::{Creature, Solid};
use crate::form::{Hard, smooth};
use crate::limbs::Rig;
use crate::plan::End;
use crate::rig::Bind;
use glam::Vec3;

/// Клеток вдоль размаха и поперёк.
const SPAN: usize = 30;
const CHORD: usize = 9;
/// Вид твёрдой детали у перепонки.
pub const WEB: f32 = 4.0;

impl Hard {
    /// Треугольники всего, у чего есть объём: лист перепонки, перо и панцирь без дна в счёт не идут.
    pub fn solid(&self) -> Vec<u32> {
        self.index.chunks(3).filter(|t| { let k = self.kind[t[0] as usize]; k != crate::skull::BARE && k != crate::plume::SPINE && k < 2.1 || (2.6..3.1).contains(&k) }).flatten().copied().collect()
    }
}

impl Creature {
    /// Докуда вдоль хребта тянется перепонка: от плеча до таза, но не короче одного позвонка.
    fn web_ends(&self, u: f32, hip: f32) -> (f32, f32) {
        let last = self.torso.last_node();
        (u, (hip + 0.3).max(u + 1.2).min(last - 0.4).max(u))
    }

    /// Лист для правой стороны и за что держится каждая его точка. `hip`: позвонок таза.
    pub(crate) fn web(&self, s: &Solid, r: &Rig, hip: f32, on_body: bool) -> (Hard, Vec<Bind>) {
        let n = s.limb.unwrap_or(0);
        let (u0, u1) = self.web_ends(self.grown[s.piece].at, hip);
        // бок, к которому пришит край
        let flank = |v: f32| -> (Vec3, Bind) {
            if !on_body {
                return (r.hip - Vec3::Z * 0.35 * r.hip.distance(r.ankle) * v, Bind::limb(n, 0));
            }
            let u = u0 + (u1 - u0) * v;
            let (p, normal) = self.surface(0, u, Vec3::new(1.0, 0.15 - 0.35 * v, 0.0).normalize(), 0.0);
            (p - normal * 0.012, Bind::spine(u))
        };
        // передний край идёт по костям, от места, где рука выходит из тела
        let bones: Vec<Vec3> = [r.hip, r.knee].into_iter().chain(r.middle().iter().copied()).chain([r.ankle, r.ball, r.toe]).collect();
        let long: f32 = bones.windows(2).map(|w| w[0].distance(w[1])).sum();
        let spar = |s: f32| -> Vec3 {
            let mut left = s * long;
            for w in bones.windows(2) {
                let l = w[0].distance(w[1]);
                if left <= l { return w[0].lerp(w[1], left / l.max(1e-4)); }
                left -= l;
            }
            r.toe
        };
        // где на передней кромке кисть: от неё расходятся пальцы и маховые перья
        let wrist = 1.0 - (r.ankle.distance(r.ball) + r.ball.distance(r.toe)) / long.max(1e-4);
        if r.limb.end == End::Plume {
            let start = (0.35 * r.hip.distance(flank(0.0).0) / long).min(0.2);
            let (h, roots) = crate::plume::wing_feathers(&spar, start, wrist, long, Vec3::X);
            let bind = roots.iter().map(|p| r.hold(n, *p)).collect();
            return (h, bind);
        }
        let (from, tail) = (flank(0.0), flank(1.0));
        let start = (0.8 * r.hip.distance(from.0) / long).min(0.3);
        // задний край вогнутый: натянутая кожа тянет его внутрь
        let mid = tail.0.lerp(r.toe, 0.46).lerp(spar(0.55), 0.30);
        let edge = |t: f32| tail.0 * (1.0 - t) * (1.0 - t) + mid * 2.0 * t * (1.0 - t) + r.toe * t * t;
        // у дракона край вырезан между пальцами
        const FINGERS: f32 = 3.0;
        let dragon = r.limb.end == End::Dragon;
        let cut = |t: f32| if dragon { 0.26 * (std::f32::consts::PI * (t * (FINGERS + 1.0)).fract()).sin().powf(0.8) } else { 0.0 };
        // точка листа и за что она держится: `t` от тела к кончику, `v` от руки к заднему краю
        let sheet = |t: f32, v: f32| -> (Vec3, Bind) {
            let v = v * (1.0 - cut(t));
            let lead = if t == 0.0 { from.0 } else { spar(start + (1.0 - start) * t) };
            let hold = r.hold(n, spar(start + (1.0 - start) * t));
            let back = tail.1.mix(Bind::limb(n, 3), smooth(0.0, 1.0, t.powf(0.8)));
            // лист между четырьмя краями: рука, задний край, бок и кончик пальца
            let side = flank(v);
            let flat = from.0.lerp(tail.0, v);
            let mut p = lead.lerp(edge(t), v) + (side.0 - flat) * (1.0 - t);
            // чуть выгнута вверх, как парус
            p.y += 0.055 * (std::f32::consts::PI * v).sin() * (std::f32::consts::PI * t).sin() * long * 0.5;
            (p, hold.mix(back, smooth(0.0, 1.0, v)).mix(side.1, (1.0 - t).powi(3)))
        };
        let mut h = Hard::default();
        let mut bind = vec![];
        let span = if dragon { 48 } else { SPAN };
        for i in 0..=span {
            // у тела складок и сгибов больше
            let t = (i as f32 / span as f32).powf(if dragon { 1.0 } else { 1.15 });
            for j in 0..=CHORD {
                let v = j as f32 / CHORD as f32;
                let (p, b) = sheet(t, v);
                h.pos.push(p);
                h.uv.push([v, t]);
                h.kind.push(WEB);
                h.seed.push((r.hip.z * 7.3 + r.hip.y * 3.1).fract().abs());
                bind.push(b);
            }
        }
        let w = CHORD as u32 + 1;
        for i in 0..span as u32 {
            for j in 0..CHORD as u32 {
                let q = i * w + j;
                h.index.extend([q, q + w, q + 1, q + 1, q + w, q + w + 1]);
            }
        }
        h.normal = vec![Vec3::ZERO; h.pos.len()];
        for t in h.index.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|k| h.pos[k as usize]);
            let f = (b - a).cross(c - a);
            for k in t { h.normal[*k as usize] += f; }
        }
        h.normal.iter_mut().for_each(|n| *n = n.normalize_or(Vec3::Y));
        if dragon {
            // костяные пальцы от кисти к зубцам края
            let from = ((wrist - start) / (1.0 - start)).clamp(0.05, 0.9);
            for k in 1..=FINGERS as usize {
                let to = k as f32 / (FINGERS + 1.0);
                let line: Vec<(Vec3, Bind)> = (0..=6).map(|i| { let f = i as f32 / 6.0; sheet(from + (to - from) * f, f) }).collect();
                let thick = (0.010 * long).max(0.008);
                let had = h.pos.len();
                h.tube(&line.iter().map(|p| p.0).collect::<Vec<_>>(), &(0..=6).map(|i| thick * (1.0 - 0.11 * i as f32)).collect::<Vec<_>>(), Vec3::Y, 0.9, 0.0);
                bind.extend(h.uv[had..].iter().map(|uv| {
                    let x = (uv[0] * 6.0).min(5.999);
                    line[x as usize].1.mix(line[x as usize + 1].1, x.fract())
                }));
            }
        }
        (h, bind)
    }
}
