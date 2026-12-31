//! Дикая жизнь берега: звери, их ум, здоровье, еда и гнёзда. Всё считается у хозяина игры, без Godot;
//! остальные получают готовый снимок ([`Shot`]) и случаи ([`Deed`]), а сами шлют просьбы ([`Plea`]).
mod act;
mod folk;
mod ground;
mod herd;
pub mod kinds;
mod mind;
mod pals;
pub mod props;
mod ride;
mod spy;
mod steer;
pub mod wild;

pub use kinds::{KINDS, Kind, kind, likes};
pub use folk::feeds;
pub use ground::nests;
pub use ride::carries;
pub use wild::Wild;

pub use glam;

use glam::Vec3;
use serde::{Deserialize, Serialize};

/// Сколько зверей бывает разом: номер вместе с десятью игроками занимает байт.
pub const BEASTS: usize = 120;
/// Сколько из них попадает в снимок для одного игрока, чтобы он влез в одну посылку, и на каком расстоянии.
pub const NEAR: usize = 48;
pub const FAR: f32 = 130.0;
pub const FOODS: usize = 160;
pub const PLAYERS: usize = 4;
/// Номер, который значит «никто».
pub const NOBODY: u8 = 255;

/// Что зверь делает прямо сейчас: по этому на экране выбирается поза.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Act {
    #[default]
    Stand,
    Walk,
    /// Ест с земли или с куста: голова опущена.
    Graze,
    Drink,
    /// Лежит с закрытыми глазами.
    Sleep,
    /// Лежит, но не спит.
    Rest,
    /// Замер и смотрит на того, кто в `eye`.
    Alert,
    /// Подходит посмотреть.
    Curious,
    Flee,
    /// Пугает: стоит боком, рычит, топает, но ещё не бьёт.
    Threat,
    Fight,
    /// Идёт за своим другом-игроком.
    Follow,
    Play,
    /// Ест тушу.
    Feast,
    /// Без сил, лежит на боку. Скоро станет тушей или очнётся, см. [`Seen::hp`].
    Down,
    /// Крадётся к добыче.
    Stalk,
    /// Детёныш потерялся: стоит и зовёт.
    Lost,
    /// Везёт верхом друга-игрока, номер в [`Seen::eye`]. Где он, решает седок.
    Ridden,
}

pub const ACTS: u8 = 18;

/// Один зверь в снимке. Мелкие числа: снимок уходит десять раз в секунду.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Seen {
    pub id: u8,
    /// Вид, номер в [`KINDS`].
    pub kind: u8,
    pub cub: bool,
    /// Сантиметры. Высоту каждый берёт из земли сам.
    pub at: [i16; 2],
    /// Поворот, 256 долей круга.
    pub yaw: u8,
    /// Скорость по земле, десятые доли м/с.
    pub vel: [i8; 2],
    pub act: Act,
    /// На кого смотрит: игрок 0..3, зверь 10 + id, [`NOBODY`].
    pub eye: u8,
    /// Злость и страх, по 0..15.
    pub anger: u8,
    pub fear: u8,
    /// Здоровье, 0..100.
    pub hp: u8,
    /// Доверие к каждому игроку, 0..15. Пятнадцать: друг.
    pub trust: [u8; PLAYERS],
    /// Кто он такой: по этому числу у всех игроков одни и те же рост, оттенок и имя, см. [`size`].
    pub own: [u8; 2],
}

/// Здоровье и сытость игрока, 0..100. Считает хозяин.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Vital {
    pub hp: u8,
    pub food: u8,
    /// Без сил: ждёт, пока очнётся у своего гнезда.
    pub down: bool,
    /// Что несёт с собой для угощения: номер вида еды плюс один, 0 пусто.
    pub holds: u8,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Shot {
    /// Часы хозяина, мс.
    pub ms: u32,
    pub beasts: Vec<Seen>,
    pub folk: [Vital; PLAYERS],
}

/// Вид еды.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Dish {
    /// Ягоды на кусте.
    Berry,
    /// Упавший плод.
    Fruit,
    /// Ракушка у воды: нужен крепкий рот.
    Shell,
    /// Туша: мясо.
    Meat,
    /// Кость или иная находка: её не едят, а изучают.
    Bone,
}

pub const DISHES: u8 = 5;

/// Лежит на берегу и ждёт, пока съедят. Список у всех один, меняется редко.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Food {
    pub id: u8,
    pub dish: Dish,
    /// Чья туша или кость: вид зверя. Иначе [`NOBODY`].
    pub kind: u8,
    pub at: Vec3,
    pub turn: f32,
    /// Сколько порций осталось. Ноль: куст пустой, отрастёт.
    pub left: u8,
}

/// Гнездо вида. Где они стоят, выходит из земли, поэтому у всех одинаково и по сети не ходит.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nest {
    pub kind: u8,
    pub at: Vec3,
    pub turn: f32,
    /// Радиус чаши, м.
    pub r: f32,
    pub eggs: u8,
}

/// Случай, о котором всем надо узнать наверняка. `who` и `by`: игрок 0..3 или зверь 10 + id.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Deed {
    /// Подал голос: номера те же, что в Sounds, см. [`cry`].
    Cry { who: u8, what: u8 },
    /// Начал удар или укус. `aim`: вбок от носа, рад, и высота цели, м (NAN без цели).
    Swing { who: u8, n: u8, bite: bool, aim: [f32; 2] },
    /// Получил удар: место, толчок в м/с, сила 0..1.
    Struck { who: u8, by: u8, at: Vec3, push: Vec3, power: f32 },
    /// Жест, см. [`Sign`].
    Sign { who: u8, sign: Sign },
    /// Съел порцию.
    Ate { who: u8, food: u8, dish: Dish },
    /// Доверие зверя к игроку изменилось: `now` 0..15.
    Trust { beast: u8, slot: u8, now: u8, up: bool },
    /// Свалился без сил.
    Fell { who: u8, by: u8 },
    /// Игрок очнулся у гнезда.
    Woke { slot: u8 },
    /// Вылупился детёныш.
    Born { beast: u8 },
    /// Друг откопал еду или кость и зовёт посмотреть.
    Dug { beast: u8, slot: u8, dish: Dish },
    /// Потерявшийся детёныш: пошёл за игроком, отстал или вернулся к своим. `nest`: чьё гнездо, номер в [`nests`].
    Stray { beast: u8, slot: u8, nest: u8, how: Stray },
    /// Игрок нашёл или заслужил: см. [`Gift`].
    Gift { slot: u8, gift: Gift, kind: u8 },
}

/// Что с потерявшимся детёнышем.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Stray {
    Led,
    Left,
    Home,
}

/// Жесты, которыми знакомятся.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Sign {
    /// Спеть.
    Song,
    /// Поклониться.
    Bow,
    /// Подпрыгнуть.
    Hop,
}

/// За что вид открывает своё.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Gift {
    /// Подружился со зверем этого вида.
    Friend,
    /// Победил зверя этого вида.
    Beaten,
    /// Изучил кость.
    Bone,
}

/// Просьба игрока хозяину. Хозяин верит только тому, что возможно: рядом ли, есть ли чем.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Plea {
    /// Ударил или укусил зверя.
    Hit { beast: u8, at: Vec3, push: Vec3, power: f32, bite: bool },
    Eat { food: u8 },
    /// Взял с собой порцию.
    Take { food: u8 },
    /// Угостил тем, что несёт.
    Give { beast: u8 },
    /// Положил на землю.
    Drop,
    /// Съел то, что нёс, или что поймал сам (рыба, краб): вид: 0 растение, 1 мясо, 2 рыба, 3 ракушка; доля 0..1.
    Fed { what: u8, much: f32 },
    Sign { sign: Sign },
    /// Зарычал.
    Roar,
    /// Позвал своих.
    Call,
    /// Привёл с собой друга из прошлой игры: он ждёт у гнезда игрока.
    Old { kind: u8, own: [u8; 2] },
    /// Садится верхом на большого друга.
    Ride { beast: u8 },
    /// Слезает.
    Off,
    /// Велит зверю под собой ударить того, кто впереди.
    Bid,
}

/// Что хозяин знает об игроке в этот миг.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Folk {
    /// На берегу он или за столом редактора.
    pub on: bool,
    pub at: Vec3,
    pub yaw: f32,
    pub vel: Vec3,
    pub flying: bool,
    pub kilos: f32,
    /// Высота спины и полуширина тела, м.
    pub high: f32,
    pub wide: f32,
    /// Рот: 3 клюв, 4 пасть, 5 хобот, 6 нет.
    pub mouth: u8,
    /// Острота зубов и когтей 0..1: от неё сила укуса и мясоедство.
    pub sharp: f32,
}

/// Голоса, под теми же номерами, что в `game/scripts/sounds.gd`.
pub mod cry {
    pub const MURMUR: u8 = 0;
    pub const GLAD: u8 = 1;
    pub const ROAR: u8 = 2;
    pub const PAIN: u8 = 5;
    pub const CALL: u8 = 6;
    pub const SNARL: u8 = 7;
    pub const FEAR: u8 = 8;
    pub const GROWL: u8 = 9;
}

/// Во сколько раз этот зверь крупнее обычного для своего вида.
pub fn size(own: [u8; 2]) -> f32 {
    0.93 + 0.14 * own[0] as f32 / 255.0
}

/// Номер зверя в [`Deed`] и [`Seen::eye`].
pub fn beast_code(id: u8) -> u8 {
    id + 10
}
