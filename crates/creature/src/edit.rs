//! Лепка. Каждое действие считается от тела, каким оно было в начале жеста,
//! поэтому вернуть мышь на место значит вернуть и тело.
use crate::genome::{Genome, NODES, Node, RADIUS, SEGMENT};
use glam::Vec2;

/// Насколько действие задевает соседние позвонки.
fn share(i: usize, at: f32, width: f32) -> f32 {
    (-((i as f32 - at) / width).powi(2)).exp()
}

impl Genome {
    /// Тянет позвонок к точке. Возвращает его новый номер: у концов тела позвонки
    /// появляются и исчезают сами, когда шею или хвост вытягивают или вдавливают.
    pub fn drag(&self, i: usize, to: Vec2) -> (Genome, usize) {
        let mut g = self.clone();
        let last = g.nodes.len() - 1;
        let i = i.min(last);
        let d = to - g.nodes[i].at;
        if !d.is_finite() {
            return (g, i);
        }
        let end = i == 0 || i == last;
        for (k, n) in g.nodes.iter_mut().enumerate() {
            n.at += d * if k == i { 1.0 } else if end { 0.0 } else { share(k, i as f32, 1.6) };
        }
        let mut now = i;
        if end {
            now = g.regrow(i == 0);
        }
        // Опорой служит тот пояс, который дальше от руки: таз держит, пока тянут шею.
        let (c, h) = (g.chest as usize, g.hip as usize);
        let anchor = if now.abs_diff(c) > now.abs_diff(h) { c } else { h };
        g.fix(anchor);
        (g, now)
    }

    fn regrow(&mut self, front: bool) -> usize {
        // голова всегда в конце списка: так правила для шеи и хвоста одни и те же
        let flip = |g: &mut Genome| {
            g.nodes.reverse();
            let last = g.nodes.len() as u8 - 1;
            (g.chest, g.hip) = (last - g.hip, last - g.chest);
            for p in g.pieces.iter_mut().filter(|p| p.on == 0) {
                // перевёрнуто и само тело, поэтому «вперёд» тоже меняет знак
                (p.u, p.dir.z) = (last as f32 - p.u, -p.dir.z);
            }
        };
        if front {
            flip(self);
        }
        let long = 0.62 * SEGMENT.end();
        loop {
            let n = self.nodes.len();
            let (a, b) = (self.nodes[n - 2], self.nodes[n - 1]);
            let gap = a.at.distance(b.at);
            if n > *NODES.start() && self.hip as usize + 2 < n && self.swallowed() {
                self.nodes.remove(n - 2);
                self.shift_tip(n as f32 - 2.0, -1.0);
            } else if gap > long && n < *NODES.end() {
                // новый позвонок продолжает старый, а кончик остаётся кончиком
                let t = (long * 0.8 / gap).min(0.5);
                let mix = |x: f32, y: f32| x + (y - x) * t;
                let one = Node {
                    at: a.at.lerp(b.at, t),
                    half_w: mix(a.half_w, b.half_w),
                    half_h: mix(a.half_h, b.half_h),
                    sag: mix(a.sag, b.sag),
                };
                self.nodes.insert(n - 1, one);
                self.shift_tip(n as f32 - 2.0, 1.0);
            } else {
                break;
            }
        }
        if front {
            flip(self);
            return 0;
        }
        self.nodes.len() - 1
    }

    /// Что сидит за позвонком `from`, остаётся у кончика, когда позвонков стало больше или меньше.
    fn shift_tip(&mut self, from: f32, by: f32) {
        for p in self.pieces.iter_mut().filter(|p| p.on == 0 && p.u > from) {
            p.u = (p.u + by).max(from - 1.0);
        }
    }

    /// Кончик вдавили за предпоследний позвонок: тот больше не нужен.
    fn swallowed(&self) -> bool {
        let n = self.nodes.len();
        let (p, a, b) = (self.nodes[n - 3].at, self.nodes[n - 2].at, self.nodes[n - 1].at);
        let way = (a - p).normalize_or_zero();
        (b - a).dot(way) < 0.3 * SEGMENT.start() && b.distance(a) < 4.0 * p.distance(a)
    }

    /// Тянет саму поверхность: спину вверх, живот вниз, бок в сторону.
    /// `up`: +1 спина, -1 живот; `rise` вдоль нормали хребта, `side` наружу вбок, м.
    pub fn pull(&self, at: f32, up: f32, rise: f32, side: f32) -> Genome {
        let mut g = self.clone();
        let up = up.clamp(-1.0, 1.0);
        for (k, n) in g.nodes.iter_mut().enumerate() {
            let f = share(k, at, 0.9);
            let (mut top, mut low) = (n.sag + n.half_h, n.sag - n.half_h);
            if up > 0.0 { top += rise * up * f } else { low -= rise * up * f }
            let least = RADIUS.start().min(n.half_h);
            if top - low < 2.0 * least {
                if up > 0.0 { top = low + 2.0 * least } else { low = top - 2.0 * least }
            }
            n.half_h = (top - low) * 0.5;
            n.sag = (top + low) * 0.5;
            n.half_w += side * (1.0 - up * up) * f;
        }
        g.fix(at.round().max(0.0) as usize);
        g
    }

    /// Колесо: толще или тоньше.
    pub fn swell(&self, at: f32, steps: f32) -> Genome {
        self.scale(at, |f| (1.0 + 0.09f32).powf(steps * f), |f| (1.0 + 0.09f32).powf(steps * f))
    }

    /// Shift + колесо: выше и уже или ниже и шире, объём почти тот же.
    pub fn flatten(&self, at: f32, steps: f32) -> Genome {
        self.scale(at, |f| (1.0 + 0.07f32).powf(-steps * f), |f| (1.0 + 0.07f32).powf(steps * f))
    }

    fn scale(&self, at: f32, w: impl Fn(f32) -> f32, h: impl Fn(f32) -> f32) -> Genome {
        let mut g = self.clone();
        for (k, n) in g.nodes.iter_mut().enumerate() {
            let f = share(k, at, 1.0);
            n.half_w *= w(f);
            n.half_h *= h(f);
            n.sag *= h(f);
        }
        g.fix(at.round().max(0.0) as usize);
        g
    }

    pub fn with_tone(&self, tone: f32) -> Genome {
        let mut g = self.clone();
        if tone.is_finite() {
            g.tone = tone;
        }
        g.fix(self.nodes.len() / 2);
        g
    }
}
