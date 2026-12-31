//! Нога или рука, у которой между бедром и щиколоткой больше одного сустава.
//!
//! Двум костям хватает теоремы косинусов, а у трёх и четырёх положений бесконечно много. Поэтому вся цепочка
//! складывается одним числом: каждый сустав сгибается от своего покоя в свою же сторону. Одно расстояние от бедра
//! до щиколотки, одна поза: решение не помнит прошлого кадра, не дрожит и не перекидывает колено на другую сторону.
use creature::glam::{Affine3A, Mat3, Quat, Vec3};
use creature::plan::EXTRA;
use creature::rig::RestLimb;

/// Звеньев от бедра до щиколотки.
const MOST: usize = 2 + EXTRA;
/// Круче этого сустав не складывается, рад.
const SHUT: f32 = 2.9;

/// Точки цепочки в покое и вокруг чего гнётся каждый сустав.
struct Links {
    n: usize,
    at: [Vec3; MOST + 1],
    axis: [Vec3; MOST],
    /// Сгиб в покое: ноль у прямого.
    turn: [f32; MOST],
    /// Насколько сгиб этого сустава укорачивает ногу, от 0 до 1: складывается прежде всего тот, что дальше от прямой.
    /// Ноль у выгнутого навстречу колену: сгибаясь, он ногу только удлинил бы, поэтому держит свой угол.
    much: [f32; MOST],
}

impl Links {
    fn new(l: &RestLimb, hinge: Vec3) -> Links {
        let n = 2 + l.extra as usize;
        let mut at = [l.ankle; MOST + 1];
        (at[0], at[1]) = (l.hip, l.knee);
        at[2..n].copy_from_slice(l.middle());
        let (mut axis, mut turn) = ([hinge; MOST], [0.0; MOST]);
        for i in 1..n {
            // все суставы гнутся вокруг одной оси. Вынос вбок при этом остаётся каким был, а щиколотка из плоскости не уходит,
            // поэтому сложенная нога не закручивается
            let flat = |v: Vec3| v - hinge * v.dot(hinge);
            let (a, b) = (flat(at[i] - at[i - 1]), flat(at[i + 1] - at[i]));
            let own = (-hinge.dot(a.cross(b))).atan2(a.dot(b));
            // почти прямой сустав гнётся туда же, куда вся нога: своей стороны у него ещё нет
            let side = if own < -0.06 { -1.0 } else { 1.0 };
            (axis[i], turn[i]) = (-hinge * side, own * side);
        }
        let way = (at[n] - at[0]).normalize_or(Vec3::NEG_Y);
        let mut much = [0.0; MOST];
        (1..n).for_each(|i| much[i] = (-axis[i].cross(at[n] - at[i]).dot(way)).max(0.0));
        let most = much.iter().copied().fold(1e-4, f32::max);
        much = much.map(|m| (m / most).sqrt());
        // у прямой ноги дальше всех не стоит никто: гнётся средний
        if most < 0.02 * at[0].distance(at[n]) {
            much[1] = 1.0;
        }
        Links { n, at, axis, turn, much }
    }

    /// Повороты звеньев при сгибе `k`: 0 вытянута, 1 как в покое, 2 сложена до предела.
    fn turns(&self, k: f32) -> [Quat; MOST] {
        let mut q = [Quat::IDENTITY; MOST];
        if k < 1.0 {
            // вытягиваясь, каждое звено поворачивается к прямой: тогда уходит и вынос вбок, и нога достаёт на всю длину
            let way = (self.at[self.n] - self.at[0]).normalize_or(Vec3::NEG_Y);
            for i in 0..self.n {
                let d = (self.at[i + 1] - self.at[i]).normalize_or(way);
                q[i] = Quat::IDENTITY.slerp(Quat::from_rotation_arc(d, way), 1.0 - k);
            }
            return q;
        }
        for i in 1..self.n {
            let (t, w) = (self.turn[i], self.much[i]);
            // все суставы доходят до предела вместе. Упрись один раньше, остальные доворачивались бы рывком
            let to = t + (k - 1.0) * w * (SHUT - t).max(0.0);
            q[i] = q[i - 1] * Quat::from_axis_angle(self.axis[i], to - t);
        }
        q
    }

    /// Щиколотка от бедра.
    fn end(&self, q: &[Quat; MOST]) -> Vec3 {
        (0..self.n).map(|i| q[i] * (self.at[i + 1] - self.at[i])).sum()
    }

    /// Сгиб, при котором от бедра до щиколотки ровно `far`. Если так близко не сложиться, самый тесный.
    fn bend(&self, far: f32) -> f32 {
        let long = |k: f32| self.end(&self.turns(k)).length();
        let (mut lo, mut hi) = (0.0f32, 1.0f32);
        let mut was = long(1.0);
        if was > far {
            // дальше покоя идём шагами до первого подходящего места: за самым тесным цепочка снова развернулась бы
            loop {
                (lo, hi) = (hi, (hi + 0.1).min(2.0));
                let now = long(hi);
                if now <= far {
                    break;
                }
                if now >= was || hi >= 2.0 {
                    return if now < was { hi } else { lo };
                }
                was = now;
            }
        }
        for _ in 0..18 {
            let mid = (lo + hi) * 0.5;
            if long(mid) > far { lo = mid } else { hi = mid }
        }
        (lo + hi) * 0.5
    }
}

/// Кости в порядке номеров: верх, голень, лишние звенья. `hinge` и `pin`: ось сгиба всей ноги в покое и сейчас.
/// Отдаёт и щиколотку: она в `ankle`, если туда вообще можно достать.
pub fn pose(l: &RestLimb, hinge: Vec3, hip: Vec3, ankle: Vec3, pin: Vec3) -> ([Affine3A; MOST], Vec3) {
    let c = Links::new(l, hinge);
    let q = c.turns(c.bend(hip.distance(ankle)));
    let face = |y: Vec3, x: Vec3| {
        let y = y.normalize_or(Vec3::NEG_Y);
        let x = (x - y * x.dot(y)).normalize_or(y.any_orthonormal_vector());
        Mat3::from_cols(x, y, x.cross(y))
    };
    let turn = Quat::from_mat3(&(face(ankle - hip, pin) * face(c.end(&q), hinge).transpose()));
    let mut out = [Affine3A::IDENTITY; MOST];
    let mut at = hip;
    for i in 0..c.n {
        let r = turn * q[i];
        // порядок костей не тот, что у звеньев: голень всегда вторая
        out[if i == 0 { 0 } else if i + 1 == c.n { 1 } else { i + 1 }] = Affine3A::from_rotation_translation(r, at - r * c.at[i]);
        at += r * (c.at[i + 1] - c.at[i]);
    }
    (out, at)
}

/// Самое тесное расстояние от бедра до щиколотки.
pub fn tight(l: &RestLimb, hinge: Vec3) -> f32 {
    let c = Links::new(l, hinge);
    c.end(&c.turns(c.bend(0.0))).length()
}
