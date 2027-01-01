//! Крылья: сложены вдоль боков на земле, раскрыты и машут в полёте. Мах идёт волной от плеча к кончику пальца,
//! на подъёме крыло чуть складывается, вниз идёт раскрытым: так летает всё, у чего крыло из руки.
use crate::{Cut, Drive, Walker, follow};
use creature::form::smooth;
use creature::glam::{Affine3A, Mat3, Quat, Vec3};
use creature::plan::End;
use creature::rig::{LIMB, PER_LIMB, RestLimb};

#[derive(Clone, Copy, Debug)]
pub struct Flight {
    /// Летит ли: решает тот, кто ведёт зверя.
    pub on: bool,
    /// 0 крылья сложены, 1 раскрыты.
    pub spread: f32,
    /// Насколько сильно машет.
    pub effort: f32,
    /// Место в махе, рад, и сколько махов вниз уже сделано.
    pub beat: f32,
    pub beats: u32,
    /// Плавное включение позы полёта.
    pub much: f32,
    /// Тянет ли ноги вниз за добычей и насколько уже вытянул.
    pub reach: bool,
    pub grip: f32,
}

impl Default for Flight {
    fn default() -> Flight {
        Flight { on: false, spread: 0.0, effort: 0.0, beat: 0.0, beats: 0, much: 0.0, reach: false, grip: 0.0 }
    }
}

/// Размах одного крыла.
fn span(l: &RestLimb) -> f32 {
    l.long() + l.ankle.distance(l.ball) + l.ball.distance(l.toe)
}

impl Walker {
    /// Площадь крыльев, м².
    pub fn sail(&self) -> f32 {
        let hip = self.rest.nodes.get(self.rest.hip as usize).map_or(0.0, |n| n.z);
        self.rest.limbs.iter().filter(|l| l.wing()).map(|l| span(l) * 0.62 * (l.hip.z - hip).abs().clamp(0.25 * span(l), 1.6)).sum()
    }

    /// Насколько крылья годятся для этого веса: 0 крыльев нет, 1 поднимается легко. Совсем малые дают только планировать.
    pub fn lift(&self) -> f32 {
        let sail = self.sail();
        if sail < 0.05 { 0.0 } else { (1.35 - self.rest.kilos / sail / 170.0).clamp(0.12, 1.0) }
    }

    /// Где лапы, которыми хватают: середина между ними, в осях зверя. У безногого ничего.
    pub fn talons(&self) -> Option<Vec3> {
        let all: Vec<Vec3> = (0..self.rest.limbs.len()).filter(|i| self.rest.limbs[*i].stand).map(|i| self.sole(i).0).collect();
        (!all.is_empty()).then(|| all.iter().sum::<Vec3>() / all.len() as f32)
    }

    pub(crate) fn wing_beat(&mut self, dt: f32, d: &Drive) {
        let grab = self.flight.reach && d.air && !d.desk;
        follow(&mut self.flight.grip, f32::from(grab), if grab { 9.0 } else { 6.0 }, dt);
        let dash = self.speeds().2;
        let wide = self.rest.limbs.iter().filter(|l| l.wing()).map(span).fold(0.0, f32::max);
        if wide == 0.0 {
            self.flight = Flight { reach: self.flight.reach, grip: self.flight.grip, ..Flight::default() };
            return;
        }
        let f = &mut self.flight;
        let fly = f.on && !d.desk;
        let flat = d.vel.with_y(0.0).length();
        follow(&mut f.much, f32::from(fly), if fly { 6.0 } else { 9.0 }, dt);
        // вверх и на месте машет вовсю, под горку только правит
        let work = if fly { (0.12 + 0.88 * smooth(-1.2, 2.2, d.vel.y)).max(0.75 * smooth(5.0, 1.5, flat)) } else { 0.0 };
        let dive = smooth(-4.0, -8.0, d.vel.y);
        follow(&mut f.effort, work * (1.0 - dive), 4.0, dt);
        // на земле раскрывает их, только когда пугает, поёт или бежит со всех ног
        let show = (0.80 * self.mien.bristle()).max(0.55 * self.mien.singing()).max(0.35 * smooth(0.62, 0.95, flat / dash.max(0.1)));
        let open = if d.desk { 1.0 } else if fly { 1.0 - 0.55 * dive } else if d.air { 0.55 } else { show * (1.0 - self.mien.legs()) };
        let rate = if d.desk { 20.0 } else if open > f.spread { 9.0 } else { 6.0 };
        follow(&mut f.spread, open, rate, dt);
        // большое крыло машет реже
        let rate = (2.1 / wide.max(0.3).sqrt()).clamp(1.0, 3.2) * (0.55 + 0.45 * f.effort);
        let was = f.beat;
        f.beat += dt * rate * std::f32::consts::TAU * if fly { 1.0 } else { 0.0 };
        if was < std::f32::consts::FRAC_PI_2 && f.beat >= std::f32::consts::FRAC_PI_2 && f.effort > 0.25 {
            f.beats = f.beats.wrapping_add(1);
        }
        if f.beat >= std::f32::consts::TAU { f.beat -= std::f32::consts::TAU }
    }

    /// Кости крыла `i`. `trunk`: поворот туловища у плеча, `hip`: где плечо сейчас, `floor`: земля под ним, всё в осях зверя.
    pub(crate) fn wing(&mut self, i: usize, l: &RestLimb, trunk: Quat, hip: Vec3, floor: f32, d: &Drive) {
        let base = LIMB + i * PER_LIMB;
        let (f, s) = (self.flight, l.side);
        // крылом бьёт: раскрывает его, заносит назад и хлещет вперёд
        let (hit, ahead_by, lift_by, cuts) = self.blow.flap(s);
        let fold = (1.0 - f.spread) * (1.0 - hit);
        let amp = 0.05 + 0.54 * f.effort;
        let wave = |late: f32| (f.beat - late).sin() * f.much;
        // на подъёме локоть подбирается
        let tuck = 0.26 * f.effort * f.much * (f.beat - 0.3).cos().max(0.0);
        let idle = 0.02 * (self.time * 1.3).sin();
        // перепонка складывается гармошкой над спиной, а перья ложатся вдоль бока внахлёст: крыло повёрнуто ребром вниз,
        // предплечье и кисть укорочены, будто подобраны под перья, и все перья глядят назад
        let plume = l.end == End::Plume;
        // кто валяется на боку, у того крыло просто сложено плашмя
        let flat = if plume { self.mien.limp() } else { 1.0 };
        let mix = |a: [f32; 3], b: [f32; 3]| [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * flat);
        let (drop, bend) = if plume { ([-1.58, 0.0, 0.0], [0.60, -0.28, 0.40]) } else { ([0.0; 3], [0.0; 3]) };
        let (drop, bend) = (mix(drop, [-0.42, -0.25, 0.62]), mix(bend, [1.12, -2.05, 2.45]));
        let short = [0.62, 0.72, 0.45].map(|k| 1.0 - k * fold * (1.0 - flat));
        let up = [
            f.much * 0.12 + amp * wave(0.0) + idle + drop[0] * fold + lift_by * hit,
            0.55 * amp * wave(0.75) + drop[1] * fold,
            0.75 * amp * wave(1.45) + drop[2] * fold,
        ];
        let back = [bend[0] * fold + 0.9 * tuck, bend[1] * fold - 1.7 * tuck, bend[2] * fold + 1.4 * tuck];
        // туловище лежит с задранной грудью или нагнулось к траве, а сложенные перья держатся ровнее него
        let ahead = (trunk * Vec3::Z).with_y(0.0).normalize_or(Vec3::Z);
        let trunk = trunk.slerp(Quat::from_rotation_y(ahead.x.atan2(ahead.z)), fold * (1.0 - flat) * (0.40 + 0.55 * self.mien.down()));
        let hug = Quat::from_rotation_y(s * (0.36 * fold * (1.0 - flat) - ahead_by * hit));
        // кость, сжатая вдоль размаха
        let near = |k: usize, v: Vec3| v * Vec3::new(short[k], 1.0, 1.0);
        let set = |k: usize, at: Vec3, q: Quat, to: Vec3| {
            let m = Mat3::from_quat(q) * Mat3::from_diagonal(Vec3::new(short[k], 1.0, 1.0));
            Affine3A::from_mat3_translation(m, to - m * at)
        };
        // мах вниз идёт с опущенной передней кромкой: он толкает вперёд
        let pitch = 0.20 * amp * f.much * -(f.beat).cos();
        let pose = |rise: f32| -> ([Affine3A; PER_LIMB], Vec3) {
            let turn = |k: usize| {
                let (u, b): (f32, f32) = (up[..=k].iter().sum::<f32>() + rise, back[..=k].iter().sum());
                trunk * hug * Quat::from_rotation_z(s * u) * Quat::from_rotation_y(s * b) * Quat::from_rotation_x(pitch * (k + 1) as f32 * 0.5)
            };
            let (q0, q1, q3) = (turn(0), turn(1), turn(2));
            let q2 = q1.slerp(q3, 0.18 + 0.75 * fold);
            let knee = hip + q0 * near(0, l.knee - l.hip);
            // лишние суставы предплечья в полёте подхватывают волну, а сложенное крыло держат прямым
            let joints = l.joints();
            let parts = joints.len() - 1;
            let mut bones = [Affine3A::IDENTITY; PER_LIMB];
            let mut ankle = knee;
            for k in 0..parts {
                let (_, bone, at) = joints[k];
                let q = q1.slerp(q3, 0.35 * (1.0 - fold) * k as f32 / parts as f32);
                bones[bone] = set(1, at, q, ankle);
                ankle += q * near(1, joints[k + 1].2 - at);
            }
            let ball = ankle + q2 * near(2, l.ball - l.ankle);
            (bones[0], bones[2], bones[3]) = (set(0, l.hip, q0, hip), set(2, l.ankle, q2, ankle), set(2, l.ball, q3, ball));
            // костей, которых у этого крыла нет, никто не держится, но стоят они вместе с ним
            for k in 4 + l.extra as usize..PER_LIMB {
                bones[k] = bones[1];
            }
            (bones, ball + q3 * near(2, l.toe - l.ball))
        };
        let (mut b, tip) = pose(0.0);
        let low = |b: &[Affine3A; PER_LIMB], tip: Vec3| [tip, b[3].transform_point3(l.ball), b[2].transform_point3(l.ankle), b[0].transform_point3(l.knee)].iter().map(|p| p.y).fold(f32::MAX, f32::min) - 0.04;
        // кончик пальца не чертит по земле
        if low(&b, tip) < floor {
            let (mut lo, mut hi) = (0.0f32, 1.3f32);
            for _ in 0..8 {
                let t = (lo + hi) * 0.5;
                let (c, p) = pose(t);
                if low(&c, p) < floor { lo = t } else { hi = t }
            }
            b = pose(hi).0;
        }
        self.bones[base..base + PER_LIMB].copy_from_slice(&b);
        // хлещет последняя треть крыла
        let world = |p: Vec3| d.pos + Quat::from_rotation_y(d.yaw) * p;
        let tip = world(b[3].transform_point3(l.ball.lerp(l.toe, 0.5)));
        let was = std::mem::replace(&mut self.fists[i], if hit > 0.0 { tip } else { Vec3::NAN });
        if cuts && was.is_finite() {
            self.cuts.push(Cut { limb: Some(i), root: world(hip), from: was, to: tip, r: 0.07 + 0.10 * span(l), low: false });
        }
    }
}
