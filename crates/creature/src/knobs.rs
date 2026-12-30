//! Ручки редактора: каждое число описания, которое можно крутить, доля от 0 до 1.
//! Имена вида `head.ear` или `limb1.thick`. Пределы здесь уже, чем в описании:
//! ползунок целиком должен давать живого зверя.
use crate::genome::{Genome, LIMBS};
use crate::plan::*;

/// Меньше этого пары ног сливаются в одну.
const APART: f32 = 1.1;

struct Knob<'a> {
    v: &'a mut f32,
    lo: f32,
    hi: f32,
    /// Мелкое крутится точнее крупного.
    pow: f32,
}

impl Genome {
    fn knob_at(&mut self, key: &str) -> Option<Knob<'_>> {
        let (part, name) = key.split_once('.')?;
        let k = |v, lo, hi, pow| Some(Knob { v, lo, hi, pow });
        if let Some(i) = part.strip_prefix("limb") {
            let last = self.nodes.len() as f32 - 1.0;
            let l = self.limbs.get_mut(i.parse::<usize>().ok()?)?;
            return match name {
                "at" => k(&mut l.at, 0.8, last - 1.0, 1.0),
                "thick" => k(&mut l.thick, 0.035, 0.36, 1.7),
                "thin" => k(&mut l.thin, 0.015, 0.12, 1.7),
                "len" => k(&mut l.len, 0.25, 1.6, 1.5),
                "upper" => k(&mut l.upper, 0.38, 0.62, 1.0),
                "meta" => k(&mut l.meta, 0.08, 0.40, 1.0),
                "heel" => k(&mut l.heel, 0.05, 1.0, 1.0),
                "straight" => k(&mut l.straight, 0.70, 0.98, 1.0),
                "sprawl" => k(&mut l.sprawl, 0.0, 1.0, 1.0),
                "foot" => k(&mut l.foot, 0.06, 0.42, 1.6),
                "claw" => k(&mut l.claw, 0.0, 0.7, 1.0),
                _ => None,
            };
        }
        let (h, s) = (&mut self.head, &mut self.hide);
        match key {
            "body.tone" => k(&mut self.tone, 0.0, 1.0, 1.0),
            "head.size" => k(&mut h.size, 0.18, 0.95, 1.4),
            "head.pitch" => k(&mut h.pitch, -0.9, 0.5, 1.0),
            "head.wide" => k(&mut h.wide, 0.70, 1.5, 1.0),
            "head.muzzle" => k(&mut h.muzzle, 0.07, 0.23, 1.0),
            // меньше доля до глаза, длиннее морда
            "head.snout" => k(&mut h.eye_at, 0.56, 0.28, 1.0),
            "head.eye" => k(&mut h.eye, 0.035, 0.145, 1.0),
            "head.eye_side" => k(&mut h.eye_side, 0.15, 1.0, 1.0),
            "head.brow" => k(&mut h.brow, 0.0, 1.4, 1.0),
            "head.jaw" => k(&mut h.jaw, 0.0, 1.1, 1.0),
            "head.gape" => k(&mut h.gape, 0.0, 0.6, 1.0),
            "head.teeth" => k(&mut h.teeth, 0.0, 1.8, 1.0),
            "head.ear" => k(&mut h.ear, 0.0, 1.2, 1.0),
            "head.ear_low" => k(&mut h.ear_low, 0.0, 1.0, 1.0),
            "head.ear_wide" => k(&mut h.ear_wide, 0.25, 0.8, 1.0),
            "head.horn" => k(&mut h.horn, 0.0, 1.4, 1.0),
            "head.horn_curl" => k(&mut h.horn_curl, -3.2, 3.2, 1.0),
            "hide.scale" => k(&mut s.scale, 0.06, 0.55, 1.5),
            "hide.contrast" => k(&mut s.contrast, 0.0, 1.0, 1.0),
            "hide.gloss" => k(&mut s.gloss, 0.0, 1.0, 1.0),
            "hide.crest" => k(&mut s.crest, 0.0, 0.32, 1.0),
            "hide.grain" => {
                let (lo, hi) = grain(s.cover);
                k(&mut s.grain, lo, hi, 1.4)
            }
            _ => None,
        }
    }

    pub fn knob(&self, key: &str) -> Option<f32> {
        let mut g = self.clone();
        let k = g.knob_at(key)?;
        Some(((*k.v - k.lo) / (k.hi - k.lo)).clamp(0.0, 1.0).powf(1.0 / k.pow))
    }

    pub fn with_knob(&self, key: &str, v: f32) -> Genome {
        let mut g = self.clone();
        if !v.is_finite() {
            return g;
        }
        if let Some(k) = g.knob_at(key) {
            *k.v = k.lo + (k.hi - k.lo) * v.clamp(0.0, 1.0).powf(k.pow);
        }
        if let Some(i) = key.strip_prefix("limb").and_then(|k| k.strip_suffix(".at")).and_then(|i| i.parse().ok()) {
            g.part_limbs(i);
        }
        g.fix(self.nodes.len() / 2);
        g
    }

    /// Пара `i` не заходит на соседние: упирается в них.
    fn part_limbs(&mut self, i: usize) {
        let Some(me) = self.limbs.get(i).map(|l| l.at) else { return };
        let last = self.nodes.len() as f32 - 1.0;
        let taken: Vec<f32> = self.limbs.iter().enumerate().filter(|(k, _)| *k != i).map(|(_, l)| l.at).collect();
        let free = |v: f32| (0.8..=last - 1.0).contains(&v) && taken.iter().all(|t| (t - v).abs() > APART - 0.01);
        if !free(me) {
            let near = taken.iter().flat_map(|t| [t - APART, t + APART]).filter(|v| free(*v)).min_by(|a, b| (a - me).abs().total_cmp(&(b - me).abs()));
            self.limbs[i].at = near.unwrap_or(me);
        }
    }

    pub fn choice(&self, key: &str) -> i64 {
        let limb = |k: &str| k.strip_prefix("limb").and_then(|i| self.limbs.get(i.parse::<usize>().ok()?));
        match key {
            "head.pupil" => self.head.pupil as i64,
            "hide.cover" => self.hide.cover as i64,
            "hide.pattern" => self.hide.pattern as i64,
            _ => match key.split_once('.') {
                Some((k, "end")) => limb(k).map_or(-1, |l| l.end as i64),
                Some((k, "hind")) => limb(k).map_or(-1, |l| l.hind as i64),
                Some((k, "toes")) => limb(k).map_or(-1, |l| l.toes as i64),
                _ => -1,
            },
        }
    }

    pub fn with_choice(&self, key: &str, i: i64) -> Genome {
        let mut g = self.clone();
        match key {
            "head.pupil" => g.head.pupil = [Pupil::Round, Pupil::Slit, Pupil::Bar][i.clamp(0, 2) as usize],
            "hide.pattern" => g.hide.pattern = [Pattern::Plain, Pattern::Stripes, Pattern::Spots, Pattern::Net][i.clamp(0, 3) as usize],
            "hide.cover" => {
                let c = [Cover::Skin, Cover::Scales, Cover::Fur][i.clamp(0, 2) as usize];
                if c != g.hide.cover {
                    g.hide.cover = c;
                    g.hide.grain = match c { Cover::Skin => 0.012, Cover::Scales => 0.020, Cover::Fur => 0.048 };
                }
            }
            _ => {
                let Some((k, name)) = key.split_once('.') else { return g };
                let Some(n) = k.strip_prefix("limb").and_then(|i| i.parse::<usize>().ok()).filter(|n| *n < g.limbs.len()) else { return g };
                match name {
                    "toes" => g.limbs[n].toes = i.clamp(1, 5) as u8,
                    "hind" => g.limbs[n].hind = i == 1,
                    "end" => g.set_end(n, [End::Paw, End::Hoof, End::Hand][i.clamp(0, 2) as usize]),
                    _ => {}
                }
            }
        }
        g.fix(self.nodes.len() / 2);
        g
    }

    /// Стоять на чём-то надо: последняя пара ног руками не становится и не пропадает.
    pub fn last_leg(&self, n: usize) -> bool {
        self.limbs.iter().enumerate().all(|(i, l)| i == n || l.end == End::Hand)
    }

    fn set_end(&mut self, n: usize, end: End) {
        if end == self.limbs[n].end || (end == End::Hand && self.last_leg(n)) {
            return;
        }
        let size = self.shoulder(self.limbs[n].at);
        let l = &mut self.limbs[n];
        let foot = l.foot;
        l.end = end;
        match end {
            End::Hoof => (l.heel, l.foot, l.meta, l.straight) = (0.92, (foot * 0.6).max(0.07), 0.28, 0.93),
            End::Paw => (l.heel, l.foot, l.meta, l.straight) = (0.48, size * 0.20, if l.hind { 0.27 } else { 0.15 }, 0.88),
            End::Hand => {
                (l.len, l.foot, l.straight, l.upper) = (size * 0.62, size * 0.14, 0.86, 0.50);
                (l.toes, l.hind) = (l.toes.max(4), false);
            }
        }
    }

    /// Высота спины у места `at`: от неё считаются размеры новой ноги.
    fn shoulder(&self, at: f32) -> f32 {
        let i = (at as usize).min(self.nodes.len() - 2);
        let y = |n: &crate::Node| n.at.y + n.sag;
        (y(&self.nodes[i]) + (y(&self.nodes[i + 1]) - y(&self.nodes[i])) * (at - i as f32)).clamp(0.3, 2.2)
    }

    /// Ставит новую пару туда, где просторнее. Руки растут у плеч.
    pub fn with_limb(&self, end: End) -> Genome {
        let mut g = self.clone();
        if g.limbs.len() >= LIMBS {
            return g;
        }
        let (c, h) = (g.chest as f32, g.hip as f32);
        let spots: &[f32] = if end == End::Hand { &[c, c - 1.2, c + 1.2, h] } else { &[h, c, (c + h) * 0.5, c + 1.2, h - 1.2, h + 1.2] };
        let room = |v: f32| g.limbs.iter().map(|l| (l.at - v).abs()).fold(9.0, f32::min);
        let at = spots.iter().copied().find(|v| room(*v) > APART).unwrap_or(spots[0]);
        let size = g.shoulder(at);
        let i = (at.round() as usize).min(g.nodes.len() - 1);
        let hind = end != End::Hand && at > (c + h) * 0.5;
        let thick = (g.nodes[i].radius() * if hind { 0.85 } else { 0.62 }).clamp(0.045, 0.3);
        g.limbs.push(Limb {
            at, end: End::Paw, hind, thick, thin: (size * 0.04).clamp(0.016, 0.1), len: 0.5, upper: 0.48, meta: if hind { 0.27 } else { 0.15 },
            heel: 0.48, straight: 0.88, sprawl: 0.05, toes: 4, foot: size * 0.20, claw: 0.25,
        });
        let n = g.limbs.len() - 1;
        if end != End::Paw {
            g.set_end(n, end);
        }
        g.part_limbs(n);
        g.fix(self.nodes.len() / 2);
        g
    }

    pub fn without_limb(&self, n: usize) -> Genome {
        let mut g = self.clone();
        if n < g.limbs.len() && !(g.limbs[n].end != End::Hand && g.last_leg(n)) {
            g.limbs.remove(n);
        }
        g
    }

    pub fn paint(&mut self, key: &str) -> Option<&mut [u8; 3]> {
        Some(match key {
            "hide.back" => &mut self.hide.back,
            "hide.belly" => &mut self.hide.belly,
            "hide.accent" => &mut self.hide.accent,
            "hide.mark" => &mut self.hide.mark,
            "head.iris" => &mut self.head.iris,
            _ => return None,
        })
    }

    pub fn with_palette(&self, i: usize) -> Genome {
        let mut g = self.clone();
        let k = &mut g.hide;
        [k.back, k.belly, k.accent, k.mark] = crate::zoo::PALETTES[i % crate::zoo::PALETTES.len()];
        g
    }

    /// Та же ли это форма: одинаковую не надо строить заново, хватит перекрасить.
    pub fn same_shape(&self, o: &Genome) -> bool {
        let bare = |g: &Genome| {
            let mut g = g.clone();
            let h = &mut g.hide;
            [h.back, h.belly, h.accent, h.mark] = [[0; 3]; 4];
            (h.pattern, h.scale, h.contrast, h.gloss) = (Pattern::Plain, 0.0, 0.0, 0.0);
            if h.cover != Cover::Fur {
                h.grain = 0.0;
            }
            (g.head.iris, g.head.pupil) = ([0; 3], Pupil::Round);
            g
        };
        bare(self) == bare(o)
    }
}

fn grain(c: Cover) -> (f32, f32) {
    match c {
        Cover::Skin => (0.006, 0.030),
        Cover::Scales => (0.010, 0.048),
        Cover::Fur => (0.012, 0.115),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surprise::Dice;

    pub const KEYS: [&str; 24] = [
        "body.tone", "head.size", "head.pitch", "head.wide", "head.muzzle", "head.snout", "head.eye", "head.eye_side", "head.brow", "head.jaw", "head.gape",
        "head.teeth", "head.ear", "head.ear_low", "head.ear_wide", "head.horn", "head.horn_curl", "hide.scale", "hide.contrast", "hide.gloss", "hide.crest",
        "hide.grain", "limb0.at", "limb1.thick",
    ];

    #[test]
    fn a_knob_reads_back_what_it_was_set_to() {
        for g in crate::zoo::all() {
            for key in KEYS {
                for v in [0.0, 0.3, 1.0] {
                    let n = g.with_knob(key, v);
                    assert!(n.valid(), "{key}");
                    if key != "limb0.at" {
                        let got = n.knob(key).unwrap();
                        assert!((got - v).abs() < 0.03, "{key}: {v} -> {got}");
                    }
                }
            }
        }
    }

    #[test]
    fn there_is_always_something_to_stand_on() {
        for seed in 0..300 {
            let mut d = Dice::new(seed);
            let mut g = Genome::surprise(seed);
            for _ in 0..30 {
                let n = d.pick(4);
                g = match d.pick(4) {
                    0 => g.with_limb([End::Paw, End::Hoof, End::Hand][d.pick(3)]),
                    1 => g.without_limb(n),
                    2 => g.with_choice(&format!("limb{n}.end"), d.pick(3) as i64),
                    _ => g.with_knob(&format!("limb{n}.at"), d.range(0.0, 1.0)),
                };
                assert!(g.valid() && g.limbs.len() <= LIMBS);
                assert!(g.limbs.iter().any(|l| l.end != End::Hand), "зерно {seed}: не на чем стоять");
            }
        }
    }

    #[test]
    fn colours_do_not_change_the_shape() {
        let g = Genome::starter();
        assert!(g.same_shape(&g.with_palette(4)) && g.same_shape(&g.with_choice("hide.pattern", 2)));
        assert!(!g.same_shape(&g.with_choice("hide.cover", 2)) && !g.same_shape(&g.with_knob("head.ear", 0.8)));
    }
}
