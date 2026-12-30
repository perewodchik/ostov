//! Вес и равновесие: что тело, слепленное игроком, может и чего не может.
use crate::{GRAVITY, Walker};
use creature::form::smooth;
use creature::rig::{Rest, RestLimb};

/// Как тело стоит под своим весом. Считается один раз на тело.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stance {
    /// На сколько стопы сдвинуты вперёд, чтобы встать под центр тяжести.
    pub under: f32,
    /// Куда клонится то, что стопами не поправить: вперёд плюс, назад минус, рад.
    pub tip: f32,
    /// Крен на тяжёлый бок.
    pub list: f32,
    /// 0 стоит, 1 лежит на брюхе: опоры под центром тяжести нет или ноги его не держат.
    pub fall: f32,
    /// На сколько осело туловище, м.
    pub drop: f32,
    /// Сила ног на свой вес: 1 у обычного зверя.
    pub power: f32,
}

impl Default for Stance {
    fn default() -> Stance {
        Stance { under: 0.0, tip: 0.0, list: 0.0, fall: 0.0, drop: 0.0, power: 1.0 }
    }
}

impl Stance {
    pub fn of(r: &Rest) -> Stance {
        let legs: Vec<&RestLimb> = r.limbs.iter().filter(|l| l.stand).collect();
        let mut s = Stance::default();
        if r.kilos <= 0.0 || r.nodes.is_empty() {
            return s;
        }
        // просвет под брюхом: самое низкое место между грудью и крестцом
        let core = r.chest as usize..=r.hip as usize;
        let low = r.nodes[core.clone()].iter().zip(&r.girth[core]).map(|(n, g)| n.y - g.y * 1.08).fold(f32::MAX, f32::min).max(0.0);
        if legs.is_empty() {
            return Stance { fall: 1.0, drop: low, power: 0.25, ..s };
        }
        let h = (legs.iter().map(|l| l.hip.y).sum::<f32>() / legs.len() as f32).max(0.15);
        let area: f32 = legs.iter().map(|l| l.thick * l.thick).sum();
        s.power = (area / (r.kilos / 1000.0).powf(2.0 / 3.0) * 10.0 / 1.5).clamp(0.02, 1.8);
        let (back, front) = legs.iter().fold((f32::MAX, f32::MIN), |a, l| (a.0.min(l.ball.z - 0.6 * l.ball.distance(l.toe)), a.1.max(l.toe.z)));
        let edge = (0.3 * (front - back)).min(0.10);
        let ahead = (r.heart.z - (front - edge)).max(0.0) - (back + edge - r.heart.z).max(0.0);
        s.under = ahead.clamp(-0.36 * h, 0.36 * h);
        let rest = ahead - s.under;
        let wide = legs.iter().map(|l| l.ball.x.abs()).fold(0.0, f32::max);
        let aside = r.heart.x.signum() * (r.heart.x.abs() - 0.2 * wide).max(0.0);
        s.list = (aside / (wide + 0.10) * 0.30).clamp(-0.30, 0.30);
        let topple = smooth(0.0, 0.22, rest.abs() / h).max(smooth(wide + 0.02, wide + 0.16, r.heart.x.abs()));
        let weak = smooth(0.16, 0.05, s.power);
        s.fall = topple.max(weak);
        // падает той стороной, что тяжелее: нос или хвост опускается до земли, но не в неё
        s.drop = low * (0.60 * topple).max(weak);
        let mid = (r.nodes[r.chest as usize] + r.nodes[r.hip as usize]) * 0.5;
        let end = if rest >= 0.0 { r.nodes[0] } else { *r.nodes.last().unwrap() };
        let long = (end.z - mid.z).abs().max(0.2);
        let room = ((end.y - 0.12 - s.drop) / long).clamp(0.0, 0.6);
        s.tip = rest.signum() * (1.6 * rest.abs() / h).min(0.40 * low / (r.nodes[r.chest as usize].z - mid.z).abs().max(0.15)).min(room) * f32::from(rest.abs() > 1e-3);
        s
    }
}


impl Walker {
    /// Спокойный шаг, бег и рывок, м/с. Длинноногий и сильный быстрее, лежачий ползёт, но ползёт всегда.
    pub fn speeds(&self) -> (f32, f32, f32) {
        let s = &self.stance;
        let u = (GRAVITY * self.hip_height()).sqrt() * s.power.powf(0.22).min(1.12) * (1.0 - 0.72 * s.fall);
        let k = self.lithe();
        ((0.45 * u).max(0.40 + 0.35 * k), (1.45 * u).max(1.0 + 1.1 * k), (2.3 * u).max(1.7 + 1.4 * k))
    }

    /// 1 у безногого и длинного, как змея: он не волочит брюхо, а скользит волной. У комка без ног 0.
    fn lithe(&self) -> f32 {
        let r = &self.rest;
        if r.girth.is_empty() || r.limbs.iter().any(|l| l.stand) {
            return 0.0;
        }
        let long: f32 = r.nodes.windows(2).map(|w| w[0].distance(w[1])).sum();
        let wide = 2.0 * r.girth.iter().map(|g| g.x).sum::<f32>() / r.girth.len() as f32;
        smooth(4.0, 12.0, long / wide.max(0.01))
    }

    /// Скорость прыжка вверх.
    pub fn leap(&self) -> f32 {
        let weight = 1.0 - 0.7 * smooth(250.0, 1100.0, self.rest.kilos);
        let weight = weight * self.stance.power.powf(0.6).min(1.25) * (1.0 - 0.9 * self.stance.fall);
        (2.0 * GRAVITY * (0.55 * self.hip_height() + 0.25) * weight).sqrt()
    }

    /// Разгон и поворот против обычного зверя: тяжёлый и слабый раскачивается дольше. В воде вес держит вода, но и отталкиваться труднее.
    pub fn nimble(&self, sunk: f32) -> (f32, f32) {
        let wet = 1.0 - 0.45 * sunk.clamp(0.0, 1.0);
        let light = (150.0 / self.rest.kilos.clamp(15.0, 3000.0)).powf(0.2);
        let hold = 1.0 - 0.6 * self.stance.fall * (1.0 - 0.75 * self.lithe());
        ((light * self.stance.power.powf(0.3) * hold * wet).clamp(0.30, 1.4), (light * hold * wet).clamp(0.45, 1.3))
    }

    /// Доля скорости на склоне. `grade`: метров вверх на метр пути. В гору тяжёлому и слабому труднее, под гору все чуть быстрее, а с кручи осторожнее.
    pub fn climb(&self, grade: f32) -> f32 {
        let load = (self.rest.kilos.clamp(30.0, 2000.0) / 150.0).powf(0.25) / self.stance.power.clamp(0.3, 1.8).powf(0.5);
        if grade > 0.0 { (1.0 / (1.0 + 1.05 * load * grade)).max(0.50) } else { 1.0 + 0.45 * (-grade).min(0.30) - 0.9 * (-grade - 0.45).clamp(0.0, 0.5) }
    }

    /// Доля скорости в воде: широкому вода мешает больше. `sunk`: 1, когда скрылась спина.
    pub fn wade(&self, sunk: f32) -> f32 {
        let wide = (self.rest.half_w / 0.22).clamp(0.6, 2.0).powf(0.4);
        (1.0 - 0.62 * wide * smooth(0.0, 0.8, sunk)).max(0.30)
    }
}
