//! Сам мир зверей: шаг времени у хозяина. Кто что решает, лежит в `mind`, стаи в `herd`, ходьба в `steer`,
//! драка и раны в `act`, игроки и их просьбы в `folk`.
use crate::folk::Person;
use crate::ground::{Ground, ground, relic_kind};
use crate::herd::Herd;
use crate::kinds::*;
use crate::*;
use glam::Vec2;
use std::f32::consts::TAU;

/// За сколько секунд детёныш вырастает.
pub const GROW: f32 = 600.0;
/// Сколько лежит туша, пока от неё не останутся кости, с.
const ROT: f32 = 240.0;

/// Случайные числа: у одного зерна мир всегда один и тот же.
#[derive(Clone, Copy)]
pub(crate) struct Dice(pub u64);

impl Dice {
    pub fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
    pub fn odds(&mut self, p: f32) -> bool {
        self.f() < p
    }
    pub fn below(&mut self, n: usize) -> usize {
        ((self.f() * n as f32) as usize).min(n.saturating_sub(1))
    }
    pub fn round(&mut self, r: f32) -> Vec2 {
        Vec2::from_angle(self.f() * TAU) * r * self.f().sqrt()
    }
}

/// Чем занят сам, пока ничего не случилось.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Task {
    Free,
    /// Щиплет траву на своём пятачке.
    Patch(Vec2),
    /// Поднял голову и огляделся.
    Look(f32),
    Drink(Vec2),
    Nap(Vec2, bool),
    /// Идёт к еде с этим номером и ест её.
    Eat(u8),
    /// Знакомится с игроком.
    Meet(u8),
    /// Друг откапывает подарок: где, что и когда выкопает (ноль, пока не дошёл).
    Dig(Vec2, Dish, f32),
    /// Замер и смотрит на игрока или зверя.
    Freeze(u8),
    Romp(Vec2),
}

/// Куда идёт прямо сейчас.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Want {
    pub to: Vec2,
    pub pace: f32,
    /// Дошёл, когда ближе этого.
    pub near: f32,
    pub face: Option<Vec2>,
    pub act: Act,
    pub eye: u8,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Beast {
    pub id: u8,
    pub kind: u8,
    pub cub: bool,
    pub age: f32,
    pub herd: usize,
    pub mother: Option<u8>,
    /// Кто он такой, см. [`size`].
    pub own: [u8; 2],
    /// Сколько ещё он будет ждать, что его отведут к своим, с. Ноль: не терялся.
    pub lost: f32,
    /// За каким игроком идёт потерявшийся.
    pub lead: Option<u8>,
    /// Через сколько секунд друг снова что-нибудь найдёт.
    pub dig_in: f32,
    /// Свой нрав: у каждого чуть другой.
    pub bold: f32,

    pub at: Vec2,
    pub yaw: f32,
    pub spin: f32,
    pub speed: f32,
    pub push: Vec2,
    pub want: Want,
    /// Куда повернул, обходя препятствия.
    pub way: f32,
    pub steer_in: f32,
    pub think_in: f32,
    pub stuck: f32,
    pub mark: Vec2,
    pub detour: (f32, f32),

    pub act: Act,
    pub eye: u8,
    pub anger: f32,
    pub fear: f32,
    pub hp: f32,
    pub hunger: f32,
    pub thirst: f32,
    /// Откуда страшно и кто это.
    pub scare: Vec2,
    pub scarer: u8,
    pub flee: bool,
    /// Сколько ещё гонится или убегает без передышки.
    pub wind: f32,

    pub task: Task,
    pub task_t: f32,
    /// Не глазеть и не знакомиться ещё столько секунд.
    pub shy: f32,
    pub trust: [f32; PLAYERS],
    pub grudge: [f32; PLAYERS],
    pub calm_t: [f32; PLAYERS],
    pub friend: Option<u8>,
    /// Кого везёт, сел ли он уже и сколько его ещё ждать, с.
    pub rider: Option<(u8, bool, f32)>,
    /// Какой жест показал и сколько секунд ждёт ответа.
    pub asked: Option<(Sign, u8, f32)>,
    pub sign_in: f32,
    pub cry_in: f32,

    pub foe: Option<u8>,
    pub foe_t: f32,
    /// Пугает, прежде чем бить.
    pub warn: f32,
    /// Охотится, а не защищается: тогда убивает.
    pub hunt: bool,
    pub swing_in: f32,
    /// Рука уже пошла: когда дойдёт, до кого, сила.
    pub blow: Option<(f32, u8, f32)>,
    pub blows: u8,
    /// Сколько раз ударил в этой драке и сколько ещё не лезет в новую.
    pub hits: u8,
    pub sated: f32,

    pub down: f32,
    pub downed_by: u8,
    pub beaten: f32,
    /// Чужак, который уходит насовсем.
    pub leaving: bool,
}

impl Beast {
    pub fn kin(&self) -> &'static Kind {
        kind(self.kind)
    }
    pub fn small(&self) -> f32 {
        size(self.own) * if self.cub { 0.42 + 0.38 * (self.age / GROW).min(1.0) } else { 1.0 }
    }
    pub fn reach(&self) -> f32 {
        self.kin().reach * self.small()
    }
    /// Радиус, которым он упирается в твёрдое.
    pub fn girth(&self) -> f32 {
        (self.reach() * 0.5).max(0.14)
    }
    pub fn kilos(&self) -> f32 {
        self.kin().kilos * self.small().powi(3)
    }
    pub fn full_hp(&self) -> f32 {
        self.kin().hp * if self.cub { 0.4 } else { 1.0 }
    }
    pub fn pace(&self, i: usize) -> f32 {
        self.kin().pace[i] * if self.cub { 0.69 } else { 1.0 }
    }
    pub fn wade(&self) -> f32 {
        self.kin().wade * self.small()
    }
    pub fn dir(&self) -> Vec2 {
        Vec2::new(self.yaw.sin(), self.yaw.cos())
    }
    pub fn vel(&self) -> Vec2 {
        self.dir() * self.speed + self.push
    }
    pub fn code(&self) -> u8 {
        beast_code(self.id)
    }
    /// Доверие от 0 до 1.
    pub fn tr(&self, slot: usize) -> f32 {
        (self.trust[slot] / 15.0).clamp(0.0, 1.0)
    }
    pub fn stand(&mut self, act: Act, face: Option<Vec2>, eye: u8) {
        self.want = Want { to: self.at, pace: 0.0, near: 0.5, face, act, eye };
    }
    pub fn go(&mut self, to: Vec2, pace: f32, near: f32, act: Act) {
        self.want = Want { to, pace, near, face: None, act, eye: NOBODY };
    }
}

pub(crate) fn yaw_to(d: Vec2) -> f32 {
    d.x.atan2(d.y)
}

pub(crate) fn wrap(a: f32) -> f32 {
    (a + TAU * 0.5).rem_euclid(TAU) - TAU * 0.5
}

/// Кто это: место, скорость, полудлина, вес.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Body {
    pub at: Vec2,
    pub vel: Vec2,
    pub reach: f32,
    pub kilos: f32,
    pub high: f32,
}

/// Что лежит на берегу и сколько ему осталось.
pub(crate) struct Stock {
    pub list: Vec<Food>,
    /// Для каждой еды: через сколько секунд отрастёт порция или сгниёт туша.
    pub time: Vec<f32>,
    pub rev: u32,
    /// Съеденное появится снова в другом месте: через сколько и что.
    pub later: Vec<(f32, Dish)>,
}

/// Всё живое на берегу. Живёт у хозяина игры или у того, кто играет один.
pub struct Wild {
    pub(crate) g: &'static Ground,
    pub(crate) rng: Dice,
    pub(crate) time: f32,
    pub(crate) hour: f32,
    pub(crate) rain: f32,
    pub(crate) beasts: Vec<Beast>,
    pub(crate) herds: Vec<Herd>,
    pub(crate) folk: [Person; PLAYERS],
    pub(crate) stock: Stock,
    pub(crate) deeds: Vec<Deed>,
    /// Когда номер освободился: сразу его не занимаем, чтобы на экране один зверь не превратился в другого.
    freed: Vec<f32>,
    pub(crate) gifts: Vec<(u8, Gift, u8)>,
    /// Когда потеряется следующий детёныш.
    pub(crate) stray_in: f32,
    /// Для проверок: сколько раз хищники добыли зверя, сколько родилось, пришло, ушло и сколько было погонь.
    pub tally: [u32; 5],
}

impl Wild {
    pub fn new(seed: u32) -> Wild {
        let g = ground();
        let mut w = Wild {
            g,
            rng: Dice(seed as u64 * 0x9E37_79B9 + 0x1234_5678_9ABC),
            time: 0.0,
            hour: 10.0,
            rain: 0.0,
            beasts: vec![],
            herds: vec![],
            folk: [Person::default(); PLAYERS],
            stock: Stock { list: vec![], time: vec![], rev: 1, later: vec![] },
            deeds: vec![],
            freed: vec![-1e9; BEASTS],
            gifts: vec![],
            stray_in: 75.0,
            tally: [0; 5],
        };
        for _ in 0..8 {
            w.rng.f();
        }
        for (i, l) in g.lairs.iter().enumerate() {
            let k = kind(l.nest.kind);
            let home = Vec2::new(l.nest.at.x, l.nest.at.z);
            let mut h = Herd::new(l.nest.kind, home, w.rng.range(30.0, 70.0));
            h.spot = w.spot_for(&h, 0.6);
            let spot = h.spot;
            w.herds.push(h);
            let mut first = None;
            for n in 0..k.many + k.cubs {
                let cub = n >= k.many;
                let young = w.rng.range(0.0, GROW * 0.7);
                let at = w.clear_near(spot, 2.0 + k.reach * 4.0, k.wade * 0.5, k.reach);
                let id = w.join(i, at, cub);
                if let Some(b) = id.and_then(|id| w.beasts.iter_mut().find(|b| b.id == id)) {
                    b.mother = if cub { first } else { None };
                    b.age = if cub { young } else { GROW * 2.0 };
                }
                first = first.or(id);
            }
        }
        for i in 0..g.bushes.len() {
            let turn = w.rng.f() * TAU;
            w.lay(Dish::Berry, NOBODY, g.bushes[i], turn, 4, 0.0);
        }
        for (i, p) in g.relics.iter().enumerate() {
            let turn = w.rng.f() * TAU;
            w.lay(Dish::Bone, relic_kind(i), *p, turn, 1, 0.0);
        }
        for (dish, many) in [(Dish::Fruit, (g.trees.len() / 6).clamp(4, 26)), (Dish::Shell, (g.shore.len() / 8).clamp(4, 24))] {
            for _ in 0..many {
                w.scatter(dish);
            }
        }
        w
    }

    /// Новый зверь в стае. Пусто, если мест больше нет.
    pub(crate) fn join(&mut self, herd: usize, at: Vec2, cub: bool) -> Option<u8> {
        let id = (0..BEASTS as u8).find(|i| self.time - self.freed[*i as usize] > 20.0 && self.beasts.iter().all(|b| b.id != *i))?;
        let k = self.herds[herd].kind;
        let r = &mut self.rng;
        let yaw = r.f() * TAU - TAU * 0.5;
        let mut b = Beast {
            id, kind: k, cub, age: if cub { 0.0 } else { GROW * 2.0 }, herd, mother: None, own: [r.below(256) as u8, r.below(256) as u8], lost: 0.0, lead: None, dig_in: r.range(35.0, 70.0), bold: r.range(0.8, 1.25), at, yaw, spin: 0.0, speed: 0.0, push: Vec2::ZERO,
            want: Want { to: at, pace: 0.0, near: 0.5, face: None, act: Act::Stand, eye: NOBODY }, way: yaw, steer_in: 0.0, think_in: r.f() * 0.4, stuck: 0.0, mark: at, detour: (0.0, 0.0),
            act: Act::Stand, eye: NOBODY, anger: 0.0, fear: 0.0, hp: 0.0, hunger: r.range(0.1, 0.55), thirst: r.range(0.0, 0.6), scare: at, scarer: NOBODY, flee: false, wind: 9.0,
            task: Task::Free, task_t: r.range(0.0, 3.0), shy: r.range(0.0, 8.0), trust: [0.0; PLAYERS], grudge: [0.0; PLAYERS], calm_t: [0.0; PLAYERS], friend: None, rider: None, asked: None, sign_in: 3.0, cry_in: 0.0,
            foe: None, foe_t: 0.0, warn: 0.0, hunt: false, swing_in: 0.0, blow: None, blows: 0, hits: 0, sated: 0.0, down: 0.0, downed_by: NOBODY, beaten: 0.0, leaving: false,
        };
        b.hp = b.full_hp();
        self.beasts.push(b);
        Some(id)
    }

    /// Свободное место рядом с `p`: сухо, пусто, можно стоять.
    pub(crate) fn clear_near(&mut self, p: Vec2, r: f32, wade: f32, room: f32) -> Vec2 {
        for i in 0..60 {
            let q = p + self.rng.round(r * (1.0 + i as f32 * 0.04));
            if self.g.firm(q, wade) && self.g.free(q, room.min(2.5)) && self.beasts.iter().all(|b| b.at.distance(q) > b.girth() + room * 0.6) {
                return q;
            }
        }
        crate::ground::spiral(p, 0.8, 4000).find(|q| self.g.firm(*q, wade) && self.g.free(*q, room.min(2.5))).unwrap_or(p)
    }

    pub(crate) fn index(&self, id: u8) -> Option<usize> {
        self.beasts.iter().position(|b| b.id == id)
    }

    pub(crate) fn body(&self, code: u8) -> Option<Body> {
        if (code as usize) < PLAYERS {
            let p = &self.folk[code as usize];
            return (p.here() && p.down <= 0.0).then(|| Body { at: p.at, vel: p.vel, reach: p.f.wide.max(0.2) + 0.15, kilos: p.f.kilos.max(5.0), high: p.f.high });
        }
        let b = self.beasts.get(self.index(code.checked_sub(10)?)?)?;
        Some(Body { at: b.at, vel: b.vel(), reach: b.reach(), kilos: b.kilos(), high: b.kin().high * b.small() })
    }

    /// Шаг, обычно 1/20 с. `hour` 0..24, `rain` 0..1.
    pub fn step(&mut self, dt: f32, folk: &[Folk; PLAYERS], hour: f32, rain: f32) {
        let dt = dt.clamp(0.0, 0.2);
        self.time += dt;
        self.hour = hour.rem_euclid(24.0);
        self.rain = rain;
        self.people(dt, folk);
        self.herds_step(dt);
        self.strays(dt);
        let mut i = 0;
        while i < self.beasts.len() {
            let id = self.beasts[i].id;
            self.live(i, dt);
            // погибший уступил место в списке другому: тот ещё не ходил
            i += usize::from(self.beasts.get(i).is_some_and(|b| b.id == id));
        }
        self.apart();
        self.partings();
        self.larder(dt);
        if self.deeds.len() > 400 {
            self.deeds.drain(..200);
        }
    }

    fn live(&mut self, i: usize, dt: f32) {
        let mut b = self.beasts[i];
        b.age += dt;
        if b.cub && b.age > GROW {
            // вырос: здоровья прибавилось вместе с телом
            let part = b.hp / b.full_hp();
            b.cub = false;
            b.mother = None;
            b.hp = part * b.full_hp();
        }
        if b.down > 0.0 {
            b.down -= dt;
            b.want.act = Act::Down;
            b.act = Act::Down;
            b.speed = 0.0;
            b.push *= (-3.0 * dt).exp();
            let to = b.at + b.push * dt;
            b.at = self.settle_at(&b, to);
            self.beasts[i] = b;
            if b.down <= 0.0 {
                self.rise_or_die(i);
            }
            return;
        }
        let asleep = b.act == Act::Sleep;
        let busy = b.speed / b.pace(2);
        b.hunger = (b.hunger + dt * if asleep { 0.0004 } else { 0.0018 + 0.0025 * busy }).min(1.0);
        b.thirst = (b.thirst + dt * if asleep { 0.0004 } else { 0.0015 + 0.002 * busy }).min(1.0);
        b.wind = (b.wind + dt * if busy > 0.7 { -1.0 } else { 0.6 }).clamp(0.0, 9.0);
        for t in [&mut b.shy, &mut b.cry_in, &mut b.swing_in, &mut b.sign_in, &mut b.task_t, &mut b.foe_t, &mut b.sated, &mut b.dig_in] {
            *t = (*t - dt).max(-1.0);
        }
        for s in 0..PLAYERS {
            b.grudge[s] = (b.grudge[s] - dt / 150.0).max(0.0);
        }
        b.beaten = (b.beaten - dt / 30.0).max(0.0);
        b.fear = (b.fear - dt * 0.16).max(0.0);
        b.anger = (b.anger - dt * 0.12).max(0.0);
        if b.foe.is_none() && b.fear < 0.3 {
            b.hp = (b.hp + dt * b.full_hp() * if asleep { 0.012 } else { 0.006 }).min(b.full_hp());
        }
        if let Some((sign, slot, t)) = b.asked {
            b.asked = (t > dt).then_some((sign, slot, t - dt));
        }
        self.beasts[i] = b;
        if b.rider.is_some() {
            return self.carry(i, dt);
        }
        self.beasts[i].think_in -= dt;
        if self.beasts[i].think_in <= 0.0 {
            // кто спешит, думает чаще
            let hot = b.foe.is_some() || b.flee || b.friend.is_some();
            let every = if hot { 0.12 } else { 0.30 } + self.rng.range(0.0, 0.06);
            self.beasts[i].think_in = every;
            self.think(i, every);
        }
        self.blow_step(i, dt);
        self.walk(i, dt);
    }

    /// Туши гниют, кусты отрастают, съеденное вырастает в другом месте.
    fn larder(&mut self, dt: f32) {
        let mut gone = false;
        for i in 0..self.stock.list.len() {
            let f = &mut self.stock.list[i];
            let t = &mut self.stock.time[i];
            match f.dish {
                Dish::Berry if f.left < 4 => {
                    *t -= dt;
                    if *t <= 0.0 {
                        // совсем пустой куст ждёт дольше, а потом зреет разом
                        f.left = if f.left == 0 { 3 } else { f.left + 1 };
                        *t = 70.0;
                        self.stock.rev += 1;
                    }
                }
                Dish::Meat => {
                    *t -= dt;
                    if *t <= 0.0 || f.left == 0 {
                        f.dish = Dish::Bone;
                        f.left = 1;
                        *t = 420.0;
                        self.stock.rev += 1;
                    }
                }
                Dish::Bone if *t > 0.0 => {
                    *t -= dt;
                    if *t <= 0.0 {
                        f.left = 0;
                    }
                }
                _ => {}
            }
            gone |= f.left == 0 && f.dish != Dish::Berry;
        }
        if gone {
            let mut i = 0;
            while i < self.stock.list.len() {
                let f = self.stock.list[i];
                if f.left == 0 && f.dish != Dish::Berry {
                    self.stock.list.swap_remove(i);
                    let left = self.stock.time.swap_remove(i);
                    if f.dish != Dish::Bone && left > 0.0 {
                        // это был подарок друга: само такое не растёт
                    } else if f.dish != Dish::Bone {
                        let wait = self.rng.range(70.0, 170.0);
                        self.stock.later.push((wait, f.dish));
                    } else if self.stock.list.iter().filter(|f| f.dish == Dish::Bone).count() < self.g.relics.len() {
                        self.stock.later.push((300.0, Dish::Bone));
                    }
                } else {
                    i += 1;
                }
            }
            self.stock.rev += 1;
        }
        let mut ripe = vec![];
        self.stock.later.retain_mut(|(t, d)| {
            *t -= dt;
            if *t <= 0.0 {
                ripe.push(*d);
            }
            *t > 0.0
        });
        for d in ripe {
            self.scatter(d);
        }
    }

    /// Кладёт плод под дерево, ракушку к воде, кость на старое место.
    fn scatter(&mut self, dish: Dish) {
        let g = self.g;
        for _ in 0..30 {
            // половина рядом с началом: там и бегают
            let from = match dish {
                Dish::Fruit => &g.trees,
                Dish::Shell => &g.shore,
                _ => &g.relics,
            };
            if from.is_empty() {
                return;
            }
            let p = from[self.rng.below(from.len())];
            let keep = p.distance(land_start()) < 70.0 || self.rng.odds(0.45);
            let q = match dish {
                Dish::Fruit => p + Vec2::from_angle(self.rng.f() * TAU) * self.rng.range(0.8, 2.2),
                Dish::Shell => p - g.down(p) * self.rng.range(0.5, 2.6),
                _ => p,
            };
            let dry = -g.deep(q);
            let fits = match dish { Dish::Shell => (-0.12..0.25).contains(&dry), _ => dry > 0.05 };
            if keep && fits && g.free(q, 0.15) && world::land::edge(q) > 2.0 && self.stock.list.iter().all(|f| Vec2::new(f.at.x, f.at.z).distance(q) > 1.6) {
                let turn = self.rng.f() * TAU;
                let k = if dish == Dish::Bone { relic_kind(self.rng.below(8)) } else { NOBODY };
                self.lay(dish, k, q, turn, 1, 0.0);
                return;
            }
        }
        self.stock.later.push((40.0, dish));
    }

    pub(crate) fn lay(&mut self, dish: Dish, kind: u8, at: Vec2, turn: f32, left: u8, time: f32) {
        if self.stock.list.len() >= FOODS {
            return;
        }
        if let Some(id) = (0..=254u8).find(|i| self.stock.list.iter().all(|f| f.id != *i)) {
            self.stock.list.push(Food { id, dish, kind, at: self.g.lift(at), turn, left });
            self.stock.time.push(time);
            self.stock.rev += 1;
        }
    }

    /// Откусили порцию.
    pub(crate) fn bitten(&mut self, id: u8) {
        if let Some(i) = self.stock.list.iter().position(|f| f.id == id) {
            let f = &mut self.stock.list[i];
            f.left = f.left.saturating_sub(1);
            if f.dish == Dish::Berry && self.stock.time[i] <= 0.0 || f.dish == Dish::Berry && f.left == 0 {
                self.stock.time[i] = if f.left == 0 { 150.0 } else { 70.0 };
            }
            self.stock.rev += 1;
        }
    }

    /// Зверь стал тушей.
    pub(crate) fn carcass(&mut self, i: usize) {
        let b = self.beasts[i];
        let left = (b.kilos() / 12.0).clamp(2.0, 14.0) as u8;
        self.lay(Dish::Meat, b.kind, b.at, b.yaw, left, ROT);
        self.remove(i);
    }

    pub(crate) fn remove(&mut self, i: usize) {
        let id = self.beasts[i].id;
        self.freed[id as usize] = self.time;
        self.beasts.swap_remove(i);
        for b in &mut self.beasts {
            if b.mother == Some(id) {
                b.mother = None;
            }
            if b.foe == Some(beast_code(id)) {
                b.foe = None;
                b.hunt = false;
            }
        }
        for h in &mut self.herds {
            if h.prey == Some(id) {
                h.prey = None;
            }
        }
    }

    /// Ближайший игрок на берегу.
    pub(crate) fn nearest_folk(&self, p: Vec2) -> f32 {
        self.folk.iter().filter(|f| f.here()).map(|f| f.at.distance(p)).fold(f32::MAX, f32::min)
    }

    pub(crate) fn cry(&mut self, i: usize, what: u8, rest: f32) {
        let b = &mut self.beasts[i];
        if b.cry_in <= 0.0 {
            b.cry_in = rest;
            let who = b.code();
            self.deeds.push(Deed::Cry { who, what });
        }
    }

    fn seen(&self, b: &Beast) -> Seen {
        let v = b.vel();
        let n = |v: f32| (v.clamp(0.0, 1.0) * 15.0).round() as u8;
        Seen {
            id: b.id,
            kind: b.kind,
            cub: b.cub,
            at: [(b.at.x * 100.0).round() as i16, (b.at.y * 100.0).round() as i16],
            yaw: (b.yaw / TAU * 256.0).round().rem_euclid(256.0) as u8,
            vel: [(v.x * 10.0).round().clamp(-127.0, 127.0) as i8, (v.y * 10.0).round().clamp(-127.0, 127.0) as i8],
            act: b.act,
            eye: b.eye,
            anger: n(b.anger),
            fear: n(b.fear),
            hp: (b.hp / b.full_hp() * 100.0).ceil().clamp(0.0, 100.0) as u8,
            trust: b.trust.map(|t| t.clamp(0.0, 15.0) as u8),
            own: b.own,
        }
    }

    /// Снимок для игрока `slot`: только те, кого он может увидеть. Без номера: все звери.
    pub fn shot(&self, slot: Option<u8>) -> Shot {
        let beasts = match slot.map(|s| &self.folk[(s as usize).min(PLAYERS - 1)]) {
            None => self.beasts.iter().map(|b| self.seen(b)).collect(),
            Some(p) => {
                let mut near: Vec<(f32, &Beast)> = self.beasts.iter().map(|b| (b.at.distance_squared(p.at), b)).filter(|(d, _)| *d < FAR * FAR).collect();
                near.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
                near.iter().take(NEAR).map(|(_, b)| self.seen(b)).collect()
            }
        };
        Shot { ms: (self.time * 1000.0) as u32, beasts, folk: self.folk.map(|p| p.vital()) }
    }

    /// Еда на берегу и номер списка: он растёт с каждой переменой.
    pub fn foods(&self) -> (u32, &[Food]) {
        (self.stock.rev, &self.stock.list)
    }

    /// Что случилось с прошлого раза.
    pub fn deeds(&mut self) -> Vec<Deed> {
        std::mem::take(&mut self.deeds)
    }
}

pub(crate) fn land_start() -> Vec2 {
    world::land::PLACES[0]
}
