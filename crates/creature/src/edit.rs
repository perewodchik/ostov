//! Лепка. Каждое действие считается от тела, каким оно было в начале жеста,
//! поэтому вернуть мышь на место значит вернуть и тело.
use crate::flesh::Curve;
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

    /// Можно ли добавить (`add`) или убрать позвонок: их от 4 до 16, а отрезки между ними не короче и не длиннее своих пределов.
    pub fn can_vertebra(&self, add: bool) -> bool {
        let (n, long) = (self.nodes.len(), self.length());
        if add { n < *NODES.end() && long > n as f32 * (SEGMENT.start() + 0.003) } else { n > *NODES.start() && long < (n - 2) as f32 * (SEGMENT.end() - 0.005) }
    }

    /// Новый позвонок рядом с `i`, посреди более длинного соседнего отрезка. Тело остаётся каким было. Отдаёт и номер нового.
    pub fn with_vertebra(&self, i: usize) -> (Genome, usize) {
        let last = self.nodes.len() - 1;
        let i = i.min(last);
        if !self.can_vertebra(true) {
            return (self.clone(), i);
        }
        let gap = |k: usize| self.nodes[k].at.distance(self.nodes[k + 1].at);
        let k = if i == last || i > 0 && gap(i - 1) > gap(i) { i - 1 } else { i };
        let mut at: Vec<f32> = (0..=last).map(|k| k as f32).collect();
        at.insert(k + 1, k as f32 + 0.5);
        (self.respaced(at, k + 1), k + 1)
    }

    /// Без позвонка `i`. Кончики головы и хвоста не уходят: вместо крайнего уходит его сосед. Отдаёт и номер ближайшего.
    pub fn without_vertebra(&self, i: usize) -> (Genome, usize) {
        let last = self.nodes.len() - 1;
        let i = i.min(last);
        if !self.can_vertebra(false) {
            return (self.clone(), i);
        }
        let mut at: Vec<f32> = (0..=last).map(|k| k as f32).collect();
        at.remove(i.clamp(1, last - 1));
        let near = if i == last { last - 1 } else { i.saturating_sub(1) };
        (self.respaced(at, near), near)
    }

    /// То же тело, но позвонки стоят в местах `at`, записанных в старых номерах. Всё, что сидит на теле, там и остаётся.
    fn respaced(&self, mut at: Vec<f32>, near: usize) -> Genome {
        let curve = Curve::new(self);
        let last = self.nodes.len() - 1;
        let split = |u: f32| { let i = (u.max(0.0) as usize).min(last - 1); (i, (u - i as f32).clamp(0.0, 1.0)) };
        let node = |u: f32| {
            let (i, t) = split(u);
            if t < 1e-4 || t > 1.0 - 1e-4 {
                return self.nodes[i + usize::from(t > 0.5)];
            }
            let (c, size) = curve.at(i, t);
            let sag = self.nodes[i].sag + (self.nodes[i + 1].sag - self.nodes[i].sag) * t;
            Node { at: c - Vec2::Y * sag, half_w: size.x, half_h: size.y, sag }
        };
        let place = |u: f32| { let (i, t) = split(u); curve.marks[i] + (curve.marks[i + 1] - curve.marks[i]) * t };
        let back = |s: f32| { let i = curve.marks.partition_point(|m| *m <= s).clamp(1, last); i as f32 - 1.0 + ((s - curve.marks[i - 1]) / (curve.marks[i] - curve.marks[i - 1])).clamp(0.0, 1.0) };
        // слишком короткий или длинный отрезок занимает место у соседей или отдаёт им: сдвигаются только позвонки, не тело
        for _ in 0..60 {
            let gaps: Vec<(f32, f32)> = at.windows(2).map(|w| (place(w[1]) - place(w[0]), node(w[0]).at.distance(node(w[1]).at))).collect();
            let (lo, hi) = (SEGMENT.start() + 0.0005, SEGMENT.end() - 0.0005);
            if gaps.iter().all(|(_, d)| (lo - 2e-4..=hi + 2e-4).contains(d)) {
                break;
            }
            let mut want: Vec<f32> = gaps.iter().map(|(s, d)| s * d.clamp(lo, hi) / d.max(1e-3)).collect();
            // разницу добирают те, кому есть куда
            let more = curve.marks[last] - want.iter().sum::<f32>();
            let room: Vec<f32> = gaps.iter().map(|(_, d)| if more > 0.0 { (hi - d).max(0.0) } else { (d - lo).max(0.0) }).collect();
            let all = room.iter().sum::<f32>().max(1e-6);
            want.iter_mut().zip(&room).for_each(|(w, r)| *w += more * r / all);
            let whole = curve.marks[last] / want.iter().sum::<f32>();
            let mut s = 0.0;
            for k in 1..at.len() - 1 {
                s += want[k - 1] * whole;
                at[k] = back(s);
            }
        }
        let mut g = self.clone();
        g.nodes = at.iter().map(|u| node(*u)).collect();
        let close = |u: f32| (0..at.len()).min_by(|a, b| (at[*a] - u).abs().total_cmp(&(at[*b] - u).abs())).unwrap() as u8;
        (g.chest, g.hip) = (close(self.chest as f32), close(self.hip as f32));
        // новая кривая чуть отличается от старой, поэтому место ищется по самой точке, а не по номеру
        let fresh = Curve::new(&g);
        for p in g.pieces.iter_mut().filter(|p| p.on == 0) {
            let k = at.partition_point(|a| *a <= p.u).clamp(1, at.len() - 1);
            let guess = k as f32 - 1.0 + ((p.u - at[k - 1]) / (at[k] - at[k - 1]).max(1e-6)).clamp(0.0, 1.0);
            let (i, t) = split(p.u);
            let was = curve.at(i, t).0;
            let far = |u: f32| { let i = (u as usize).min(at.len() - 2); fresh.at(i, u - i as f32).0.distance(was) };
            if far(guess) > 1e-4 {
                let end = at.len() as f32 - 1.0;
                p.u = (-40..=40).map(|j| (guess + j as f32 * 0.0125).clamp(0.0, end)).min_by(|a, b| far(*a).total_cmp(&far(*b))).unwrap();
            } else {
                p.u = guess;
            }
        }
        // опорой служит пояс, который дальше
        let (c, h) = (g.chest as usize, g.hip as usize);
        g.fix(if near.abs_diff(c) > near.abs_diff(h) { c } else { h });
        g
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
