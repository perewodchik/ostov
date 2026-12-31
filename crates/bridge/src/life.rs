//! Дикая жизнь для Godot. Хозяин шагает [`::life::Wild`], а снимок, еда и случаи у него и у гостя
//! приходят в одном и том же виде, поэтому показу всё равно, чей это мир.
use godot::prelude::*;
use ::life::glam::Vec3;
use ::life::{Act, Deed, Dish, Folk, Food, Gift, KINDS, PLAYERS, Plea, Shot, Sign, Wild};
use wire::{Message, SHOVE, seal};

/// Чисел на одного игрока в `step` и на одного зверя в снимке.
const FOLK: usize = 14;
const HEAD: usize = 1 + PLAYERS * 4;

fn out(p: Vec3) -> Vector3 {
    Vector3::new(p.x, p.y, p.z)
}

fn inn(p: Vector3) -> Vec3 {
    Vec3::new(p.x, p.y, p.z)
}

fn pack(m: Message) -> PackedByteArray {
    PackedByteArray::from(seal(&m).as_slice())
}

/// Снимок одним рядом чисел: часы, мс; на каждого из четырёх игроков здоровье, сытость, без сил ли, что несёт;
/// потом по 20 на зверя: номер, вид, детёныш ли, x, z, поворот, скорость x и z, дело, на кого смотрит, злость, страх, здоровье, доверие к четверым, рост и два числа, по которым у него свой оттенок и имя.
pub fn flat(s: &Shot) -> PackedFloat32Array {
    let mut v: Vec<f32> = Vec::with_capacity(HEAD + s.beasts.len() * 20);
    // часы могут не влезть в f32 без потерь, поэтому они ещё и отдельным полем
    v.push(s.ms as f32);
    for f in &s.folk {
        v.extend([f.hp as f32, f.food as f32, f32::from(f.down), f.holds as f32]);
    }
    for b in &s.beasts {
        v.extend([
            b.id as f32, b.kind as f32, f32::from(b.cub), b.at[0] as f32 * 0.01, b.at[1] as f32 * 0.01, b.yaw as f32 / 256.0 * std::f32::consts::TAU,
            b.vel[0] as f32 * 0.1, b.vel[1] as f32 * 0.1, (b.act as u8) as f32, b.eye as f32, b.anger as f32 / 15.0, b.fear as f32 / 15.0, b.hp as f32,
        ]);
        v.extend(b.trust.map(|t| t as f32));
        v.extend([::life::size(b.own), b.own[0] as f32, b.own[1] as f32]);
    }
    PackedFloat32Array::from(v.as_slice())
}

pub fn larder(foods: &[Food]) -> VarArray {
    foods
        .iter()
        .map(|f| {
            let mut d = VarDictionary::new();
            d.set("id", f.id as i64);
            d.set("dish", f.dish as i64);
            d.set("kind", f.kind as i64);
            d.set("at", out(f.at));
            d.set("turn", f.turn);
            d.set("left", f.left as i64);
            d.to_variant()
        })
        .collect()
}

pub fn deed(e: &Deed) -> VarDictionary {
    let mut d = VarDictionary::new();
    let mut name = |s: &str| d.set("deed", s);
    match *e {
        Deed::Cry { who, what } => {
            name("cry");
            d.set("who", who as i64);
            d.set("what", what as i64);
        }
        Deed::Swing { who, n, bite, aim } => {
            name("swing");
            d.set("who", who as i64);
            d.set("n", n as i64);
            d.set("bite", bite);
            d.set("aim", Vector2::new(aim[0], aim[1]));
        }
        Deed::Struck { who, by, at, push, power } => {
            name("struck");
            d.set("who", who as i64);
            d.set("by", by as i64);
            d.set("at", out(at));
            d.set("push", out(push));
            d.set("power", power);
        }
        Deed::Sign { who, sign } => {
            name("sign");
            d.set("who", who as i64);
            d.set("sign", sign as i64);
        }
        Deed::Ate { who, food, dish } => {
            name("ate");
            d.set("who", who as i64);
            d.set("food", food as i64);
            d.set("dish", dish as i64);
        }
        Deed::Trust { beast, slot, now, up } => {
            name("trust");
            d.set("beast", beast as i64);
            d.set("slot", slot as i64);
            d.set("now", now as i64);
            d.set("up", up);
        }
        Deed::Fell { who, by } => {
            name("fell");
            d.set("who", who as i64);
            d.set("by", by as i64);
        }
        Deed::Woke { slot } => {
            name("woke");
            d.set("slot", slot as i64);
        }
        Deed::Born { beast } => {
            name("born");
            d.set("beast", beast as i64);
        }
        Deed::Dug { beast, slot, dish } => {
            name("dug");
            d.set("beast", beast as i64);
            d.set("slot", slot as i64);
            d.set("dish", dish as i64);
        }
        Deed::Stray { beast, slot, nest, how } => {
            name("stray");
            d.set("beast", beast as i64);
            d.set("slot", slot as i64);
            d.set("nest", nest as i64);
            d.set("how", how as i64);
        }
        Deed::Gift { slot, gift, kind } => {
            name("gift");
            d.set("slot", slot as i64);
            d.set("gift", gift as i64);
            d.set("kind", kind as i64);
        }
    }
    d
}

/// Просьба словарём: `plea` это имя, остальное её поля.
pub fn plea(p: &Plea) -> VarDictionary {
    let mut d = VarDictionary::new();
    let mut name = |s: &str| d.set("plea", s);
    match *p {
        Plea::Hit { beast, at, push, power, bite } => {
            name("hit");
            d.set("beast", beast as i64);
            d.set("at", out(at));
            d.set("push", out(push));
            d.set("power", power);
            d.set("bite", bite);
        }
        Plea::Eat { food } => {
            name("eat");
            d.set("food", food as i64);
        }
        Plea::Take { food } => {
            name("take");
            d.set("food", food as i64);
        }
        Plea::Give { beast } => {
            name("give");
            d.set("beast", beast as i64);
        }
        Plea::Drop => name("drop"),
        Plea::Off => name("off"),
        Plea::Bid => name("bid"),
        Plea::Ride { beast } => {
            name("ride");
            d.set("beast", beast as i64);
        }
        Plea::Fed { what, much } => {
            name("fed");
            d.set("what", what as i64);
            d.set("much", much);
        }
        Plea::Sign { sign } => {
            name("sign");
            d.set("sign", sign as i64);
        }
        Plea::Roar => name("roar"),
        Plea::Call => name("call"),
        Plea::Old { kind, own } => {
            name("old");
            d.set("kind", kind as i64);
            d.set("own", own[0] as i64);
            d.set("own2", own[1] as i64);
        }
    }
    d
}

pub fn unplea(d: &VarDictionary) -> Option<Plea> {
    let n = |k: &str| d.get(k).and_then(|v| v.try_to::<i64>().ok()).and_then(|v| u8::try_from(v).ok());
    let v = |k: &str| d.get(k).and_then(|v| v.try_to::<Vector3>().ok()).map(inn);
    let f = |k: &str| d.get(k).and_then(|v| v.try_to::<f64>().ok()).map(|v| (v as f32).clamp(0.0, 1.0));
    Some(match d.get("plea")?.try_to::<GString>().ok()?.to_string().as_str() {
        "hit" => Plea::Hit { beast: n("beast")?, at: v("at")?, push: v("push")?.clamp_length_max(SHOVE), power: f("power")?, bite: d.get("bite").is_some_and(|b| b.booleanize()) },
        "eat" => Plea::Eat { food: n("food")? },
        "take" => Plea::Take { food: n("food")? },
        "give" => Plea::Give { beast: n("beast")? },
        "drop" => Plea::Drop,
        "ride" => Plea::Ride { beast: n("beast")? },
        "off" => Plea::Off,
        "bid" => Plea::Bid,
        "fed" => Plea::Fed { what: n("what")?.min(3), much: f("much")? },
        "sign" => Plea::Sign { sign: [Sign::Song, Sign::Bow, Sign::Hop][n("sign")?.min(2) as usize] },
        "roar" => Plea::Roar,
        "call" => Plea::Call,
        "old" => Plea::Old { kind: n("kind")?, own: [n("own")?, n("own2")?] },
        _ => return None,
    })
}

/// Мир зверей у хозяина игры или у того, кто играет один.
#[derive(GodotClass)]
#[class(base = RefCounted)]
struct Fauna {
    wild: Option<Wild>,
    /// Берег обмеряется секунду-другую, поэтому мир рождается в стороне от кадров.
    birth: Option<std::thread::JoinHandle<Wild>>,
}

#[godot_api]
impl IRefCounted for Fauna {
    fn init(_: Base<RefCounted>) -> Self {
        Fauna { wild: None, birth: Some(std::thread::spawn(|| Wild::new(1))) }
    }
}

#[godot_api]
impl Fauna {
    /// Готов ли мир. Пока нет, остальное молчит и ничего не меняет.
    #[func]
    fn ready(&mut self) -> bool {
        if self.wild.is_none() && self.birth.as_ref().is_some_and(|b| b.is_finished()) {
            self.wild = self.birth.take().and_then(|b| b.join().ok());
        }
        self.wild.is_some()
    }

    /// Шаг. `folk`: по 14 чисел на игрока: на берегу ли, x, y, z, поворот, скорость x, y, z, летит ли, вес, высота спины, полуширина, рот, острота.
    #[func]
    fn step(&mut self, dt: f32, folk: PackedFloat32Array, hour: f32, rain: f32) {
        let mut all = [Folk::default(); PLAYERS];
        for (f, c) in all.iter_mut().zip(folk.as_slice().chunks_exact(FOLK)) {
            if c.iter().any(|v| !v.is_finite()) {
                continue;
            }
            *f = Folk {
                on: c[0] > 0.5, at: Vec3::new(c[1], c[2], c[3]), yaw: c[4], vel: Vec3::new(c[5], c[6], c[7]), flying: c[8] > 0.5,
                kilos: c[9], high: c[10], wide: c[11], mouth: c[12] as u8, sharp: c[13].clamp(0.0, 1.0),
            };
        }
        if let Some(w) = &mut self.wild {
            w.step(dt, &all, hour, rain);
        }
    }

    #[func]
    fn plea(&mut self, slot: i64, p: VarDictionary) {
        if let (Some(p), Some(w)) = (unplea(&p), &mut self.wild) {
            w.plea(slot.clamp(0, 3) as u8, &p);
        }
    }

    /// Игрок ушёл из игры: его друзья и здоровье следующему не достанутся.
    #[func]
    fn left(&mut self, slot: i64) {
        if let Some(w) = &mut self.wild {
            w.left(slot.clamp(0, 3) as u8);
        }
    }

    /// Для проверок: `stray` теряется детёныш, `dig` друзья находят подарок, `kill` зверь с этим номером станет тушей (меньше нуля: никто).
    #[func]
    fn urge(&mut self, stray: bool, dig: bool, kill: i64) {
        if let Some(w) = &mut self.wild {
            w.urge(stray, dig, u8::try_from(kill).ok());
        }
    }

    /// Сколько сытости даёт порция такому рту: 0 не по зубам.
    #[func]
    fn feeds(mouth: i64, sharp: f32, dish: i64) -> f32 {
        let dish = [Dish::Berry, Dish::Fruit, Dish::Shell, Dish::Meat, Dish::Bone][dish.clamp(0, 4) as usize];
        ::life::feeds(mouth as u8, sharp, dish)
    }

    /// Снимок для игрока, готовый к отправке.
    #[func]
    fn shot(&self, slot: i64) -> PackedByteArray {
        self.wild.as_ref().map_or_else(PackedByteArray::new, |w| pack(Message::Herd { shot: w.shot(Some(slot.clamp(0, 3) as u8)) }))
    }

    /// Он же числами, для себя: см. [`flat`]. Меньше нуля: все звери разом, для проверок.
    #[func]
    fn seen(&self, slot: i64) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some(w) = &self.wild else { return d };
        let s = w.shot(u8::try_from(slot).ok().filter(|s| *s < 4));
        d.set("ms", s.ms as i64);
        d.set("seen", &flat(&s));
        d
    }

    #[func]
    fn rev(&self) -> i64 {
        self.wild.as_ref().map_or(0, |w| w.foods().0 as i64)
    }

    #[func]
    fn foods(&self) -> VarArray {
        larder(self.wild.as_ref().map_or(&[], |w| w.foods().1))
    }

    /// Список еды, готовый к отправке.
    #[func]
    fn larder(&self) -> PackedByteArray {
        let Some((rev, foods)) = self.wild.as_ref().map(|w| w.foods()) else { return PackedByteArray::new() };
        pack(Message::Larder { rev, foods: foods.to_vec() })
    }

    /// Что случилось с прошлого раза. В поле `raw` то же, готовое к отправке.
    #[func]
    fn deeds(&mut self) -> VarArray {
        self.wild
            .iter_mut()
            .flat_map(|w| w.deeds())
            .map(|e| {
                // толчок сильнее положенного гость бы выбросил целиком
                let e = match e {
                    Deed::Struck { who, by, at, push, power } => Deed::Struck { who, by, at, push: push.clamp_length_max(SHOVE), power: power.clamp(0.0, 1.0) },
                    e => e,
                };
                let mut d = deed(&e);
                d.set("raw", &pack(Message::Deed { deed: e }));
                d.to_variant()
            })
            .collect()
    }

    /// Виды по порядку: имя, вес, высота, полудлина, мясоед ли.
    #[func]
    fn kinds() -> VarArray {
        KINDS
            .iter()
            .map(|k| {
                let mut d = VarDictionary::new();
                d.set("name", k.name);
                d.set("kilos", k.kilos);
                d.set("high", k.high);
                d.set("reach", k.reach);
                d.set("meat", k.meat);
                d.set("grass", k.grass);
                d.to_variant()
            })
            .collect()
    }

    /// Гнёзда: вид, место, поворот, радиус, яиц.
    #[func]
    fn nests() -> VarArray {
        ::life::nests()
            .iter()
            .map(|n| {
                let mut d = VarDictionary::new();
                d.set("kind", n.kind as i64);
                d.set("at", out(n.at));
                d.set("turn", n.turn);
                d.set("r", n.r);
                d.set("eggs", n.eggs as i64);
                d.to_variant()
            })
            .collect()
    }
}

// номера, на которые опирается life.gd
const _: () = assert!(Act::Ridden as u8 == 17 && ::life::Stray::Home as u8 == 2 && Dish::Bone as u8 == 4 && Gift::Bone as u8 == 2 && Sign::Hop as u8 == 2);
