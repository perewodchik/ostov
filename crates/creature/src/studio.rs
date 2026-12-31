//! Мастерская: тело на столе, жест под рукой, отмена и повтор.
use crate::Genome;
use glam::Vec2;

const HISTORY: usize = 200;

pub struct Studio {
    now: Genome,
    /// Тело в начале жеста. Пока жест идёт, в историю ничего не попадает.
    before: Option<Genome>,
    undo: Vec<Genome>,
    redo: Vec<Genome>,
}

impl Default for Studio {
    fn default() -> Self {
        Studio { now: { let mut g = Genome::starter(); g.name(); g }, before: None, undo: vec![], redo: vec![] }
    }
}

impl Studio {
    pub fn genome(&self) -> &Genome {
        &self.now
    }

    /// Тело, от которого считается идущий жест.
    pub fn start(&self) -> &Genome {
        self.before.as_ref().unwrap_or(&self.now)
    }

    pub fn grab(&mut self) {
        self.release();
        self.before = Some(self.now.clone());
    }

    /// Меняет тело, считая от начала жеста. Вне жеста это сразу отдельный шаг истории.
    pub fn change(&mut self, f: impl FnOnce(&Genome) -> Genome) -> bool {
        let mut next = f(self.start());
        if next == self.now {
            return false;
        }
        if self.before.is_none() {
            self.push(self.now.clone());
        }
        next.name();
        self.now = next;
        true
    }

    pub fn release(&mut self) {
        if let Some(g) = self.before.take()
            && g != self.now
        {
            self.push(g);
        }
    }

    fn push(&mut self, g: Genome) {
        self.undo.push(g);
        self.redo.clear();
        if self.undo.len() > HISTORY {
            self.undo.remove(0);
        }
    }

    pub fn undo(&mut self) -> bool {
        self.release();
        let Some(g) = self.undo.pop() else { return false };
        self.redo.push(std::mem::replace(&mut self.now, g));
        true
    }

    pub fn redo(&mut self) -> bool {
        self.release();
        let Some(g) = self.redo.pop() else { return false };
        self.undo.push(std::mem::replace(&mut self.now, g));
        true
    }

    pub fn can(&self) -> (bool, bool) {
        (!self.undo.is_empty(), !self.redo.is_empty())
    }

    /// Идёт ли жест.
    pub fn busy(&self) -> bool {
        self.before.is_some()
    }

    /// Чужое тело: без истории, лепит его другой игрок.
    pub fn show(&mut self, mut g: Genome) {
        g.name_like(&self.now);
        *self = Studio { now: g, before: None, undo: vec![], redo: vec![] };
    }

    pub fn drag(&mut self, i: usize, to: Vec2) -> (usize, bool) {
        let mut now = i;
        let changed = self.change(|g| {
            let (g, k) = g.drag(i, to);
            now = k;
            g
        });
        (now, changed)
    }

    /// Добавляет позвонок рядом с `i` или убирает его. Номер нового или ближайшего.
    pub fn vertebra(&mut self, i: usize, add: bool) -> (usize, bool) {
        let mut now = i;
        let changed = self.change(|g| {
            let (g, k) = if add { g.with_vertebra(i) } else { g.without_vertebra(i) };
            now = k;
            g
        });
        (now, changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_gesture_is_one_undo_step() {
        let mut s = Studio::default();
        let start = s.genome().clone();
        s.grab();
        for i in 1..20 {
            s.change(|g| g.pull(4.0, 1.0, i as f32 * 0.01, 0.0));
        }
        s.release();
        let after = s.genome().clone();
        assert_ne!(after, start);
        assert!(s.undo() && s.genome() == &start && !s.undo());
        assert!(s.redo() && s.genome() == &after && !s.redo());
    }

    #[test]
    fn a_new_change_forgets_the_redo() {
        let mut s = Studio::default();
        s.change(|g| g.swell(4.0, 3.0));
        s.undo();
        s.change(|g| g.swell(4.0, -3.0));
        assert_eq!(s.can(), (true, false));
        s.grab();
        s.release();
        assert_eq!(s.can(), (true, false), "пустой жест не занимает историю");
    }
}
