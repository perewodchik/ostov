//! Долгая жизнь без картинки: никто не застрял, не утонул, не пропал, а игрок может дружить и драться.
use glam::{Vec2, Vec3};
use life::kinds::{KLYKACH, LOPUH, SHNYR, SKOK, VALUN};
use life::*;
use std::collections::{HashMap, HashSet};

const DT: f32 = 0.05;

fn solids() -> Vec<(Vec2, f32)> {
    let mut v: Vec<(Vec2, f32)> = world::land::stones().iter().filter(|s| s.1.x >= 0.45).map(|(p, s, ..)| (Vec2::new(p.x, p.z), s.x.max(s.z) * 0.5)).collect();
    let trunks: Vec<_> = [world::land::Kind::Tree, world::land::Kind::TreeFern].into_iter().flat_map(|k| world::land::trunks(k, &world::land::plant(k))).collect();
    v.extend(trunks.iter().filter(|(a, ..)| a.y < world::land::height(Vec2::new(a.x, a.z)) + 1.0).map(|(a, _, r)| (Vec2::new(a.x, a.z), *r)));
    v
}

fn man(at: Vec3, vel: Vec3) -> Folk {
    Folk { on: true, at, yaw: vel.x.atan2(vel.z), vel, flying: false, kilos: 90.0, high: 1.2, wide: 0.22, mouth: 4, sharp: 0.3 }
}

fn spot(b: &Seen) -> Vec3 {
    Vec3::new(b.at[0] as f32 * 0.01, 0.0, b.at[1] as f32 * 0.01)
}

struct Seenit {
    acts: HashSet<Act>,
    near: Vec<usize>,
}

/// Гоняет мир и на каждом шагу сверяет, что он в порядке.
fn watch(w: &mut Wild, minutes: f32, from: f32, solid: &[(Vec2, f32)], mut play: impl FnMut(&mut Wild, f32, &Shot) -> [Folk; PLAYERS]) -> Seenit {
    let mut out = Seenit { acts: HashSet::new(), near: vec![] };
    let mut moved: HashMap<u8, (u8, Vec3, f32)> = HashMap::new();
    let mut shot = w.shot(None);
    let mut last: HashMap<u8, Vec3> = HashMap::new();
    for i in 0..(minutes * 60.0 / DT) as usize {
        let t = i as f32 * DT;
        let folk = play(w, t, &shot);
        w.step(DT, &folk, from + t / 50.0, 0.0);
        shot = w.shot(None);
        assert!(shot.beasts.len() <= BEASTS);
        for b in &shot.beasts {
            out.acts.insert(b.act);
            let p = spot(b);
            // за шаг далеко не прыгает: иначе на экране он бы дёрнулся
            if let Some(q) = last.get(&b.id) {
                assert!(q.distance(p) < 0.85, "{} {} прыгнул на {:.2} м, {:?}", kind(b.kind).name, b.id, q.distance(p), b.act);
            }
        }
        last = shot.beasts.iter().map(|b| (b.id, spot(b))).collect();
        if i % 20 != 0 {
            continue;
        }
        out.near.push(shot.beasts.iter().filter(|b| spot(b).length() < 60.0).count());
        for b in &shot.beasts {
            let p = spot(b);
            let q = Vec2::new(p.x, p.z);
            let k = kind(b.kind);
            assert!(world::land::edge(q) > 0.0, "{} за краем мира", k.name);
            let deep = world::land::WATER - world::land::height(q);
            assert!(deep < k.wade + 0.25, "{} на глубине {deep:.2}, {:?}", k.name, b.act);
            let small = if b.cub { 0.42 } else { 1.0 };
            for (c, r) in solid {
                let into = r + (k.reach * small * 0.5).max(0.14) - c.distance(q);
                assert!(into < 0.15, "{} в твёрдом на {into:.2} м, {:?}", k.name, b.act);
            }
            // никто не стоит столбом
            let e = moved.entry(b.id).or_insert((b.kind, p, t));
            if e.0 != b.kind || e.1.distance(p) > 1.0 || matches!(b.act, Act::Sleep | Act::Rest | Act::Down | Act::Feast | Act::Lost) {
                *e = (b.kind, p, t);
            }
            assert!(t - e.2 < 240.0, "{} {} четыре минуты на месте, {:?} {}", k.name, b.id, b.act, w.spy(b.id));
        }
    }
    out
}

#[test]
fn a_day_without_people() {
    let solid = solids();
    let mut acts = HashSet::new();
    let mut hunted = 0;
    for seed in [1, 2] {
        let mut w = Wild::new(seed);
        let start = w.shot(None).beasts.len();
        let s = watch(&mut w, 21.0, 10.0, &solid, |_, _, _| Default::default());
        let end = w.shot(None).beasts;
        println!("зерно {seed}: было {start}, стало {}, добыто {}, погонь {}", end.len(), w.tally[0], w.tally[4]);
        assert!(end.len() * 10 > start * 7 && end.len() * 10 < start * 14);
        for k in 0..8u8 {
            assert!(end.iter().any(|b| b.kind == k), "{} пропал", kind(k).name);
        }
        assert!(s.near.iter().all(|n| *n >= 6), "рядом с началом пусто: {:?}", s.near.iter().min());
        hunted += w.tally[4];
        acts.extend(s.acts);
    }
    assert!(hunted > 4, "никто не охотился");
    for a in [Act::Stand, Act::Walk, Act::Graze, Act::Drink, Act::Sleep, Act::Rest, Act::Alert, Act::Flee, Act::Threat, Act::Fight, Act::Play, Act::Stalk] {
        assert!(acts.contains(&a), "не увидели {a:?}");
    }
}

#[test]
fn calm_and_wild_guests() {
    let solid = solids();
    // двое спокойно гуляют, двое носятся и бьют всех подряд
    let mut w = Wild::new(3);
    let s = watch(&mut w, 12.0, 10.0, &solid, |w, t, shot| {
        let mut f: [Folk; PLAYERS] = Default::default();
        for (i, g) in f.iter_mut().enumerate() {
            let fast = i >= 2;
            let v = if fast { 5.5 } else { 0.9 };
            let r = 12.0 + 6.0 * i as f32;
            let a = t * v / r + i as f32;
            *g = man(Vec3::new(a.sin(), 0.0, a.cos()) * r, Vec3::new(a.cos(), 0.0, -a.sin()) * v);
            if fast {
                if let Some(b) = shot.beasts.iter().find(|b| spot(b).distance(g.at) < 2.0) {
                    w.plea(i as u8, &Plea::Hit { beast: b.id, at: spot(b), push: g.vel * 0.5, power: 0.5, bite: i == 3 });
                }
            }
        }
        f
    });
    assert!(s.acts.contains(&Act::Curious), "никто не подошёл познакомиться");
    assert!(s.acts.contains(&Act::Down));
    let v = w.shot(None).folk[0];
    println!("гость после двенадцати минут: {v:?}");
    assert!(v.food <= 30, "сытость не убывает: {v:?}");
}

/// Игрок с ягодами и терпением за две минуты заводит друга.
#[test]
fn a_feeder_makes_a_friend() {
    let mut w = Wild::new(5);
    let mut at = Vec3::ZERO;
    let mut done = None;
    let mut asked: Option<(u8, Sign, f32)> = None;
    let mut gifts = vec![];
    let mut target = None;
    for i in 0..(200.0 / DT) as usize {
        let t = i as f32 * DT;
        let s = w.shot(None);
        let id = *target.get_or_insert_with(|| s.beasts.iter().filter(|b| b.kind == 0 && !b.cub).min_by(|a, b| spot(a).length().total_cmp(&spot(b).length())).unwrap().id);
        let b = s.beasts.iter().find(|b| b.id == id).unwrap();
        let holds = s.folk[0].holds > 0;
        // с пустыми руками к кусту, с ягодой тихо к зверю
        let goal = if holds { spot(b) } else {
            w.foods().1.iter().filter(|f| f.dish == Dish::Berry && f.left > 0).min_by(|p, q| p.at.distance(at).total_cmp(&q.at.distance(at))).map_or(spot(b), |f| f.at)
        }.with_y(0.0);
        let far = goal.distance(at);
        let near = if holds { 1.5 } else { 1.2 };
        let v = if far > near { (goal - at).normalize() * if holds && far < 14.0 { 1.3 } else if holds { 2.8 } else { 5.0 } } else { Vec3::ZERO };
        at += v * DT;
        w.step(DT, &[man(at, v), Folk::default(), Folk::default(), Folk::default()], 10.0 + t / 50.0, 0.0);
        for d in w.deeds() {
            match d {
                Deed::Sign { who, sign } if who >= 10 => asked = Some((who - 10, sign, t)),
                Deed::Gift { gift, kind, .. } => gifts.push((gift, kind)),
                _ => {}
            }
        }
        if let Some((who, sign, when)) = asked
            && t > when + 1.0
        {
            let _ = who;
            w.plea(0, &Plea::Sign { sign });
            asked = None;
        }
        if far < near + 0.4 && i % 10 == 0 {
            if holds {
                w.plea(0, &Plea::Give { beast: id });
            } else if let Some(f) = w.foods().1.iter().find(|f| f.dish == Dish::Berry && f.left > 0 && f.at.with_y(0.0).distance(at) < 1.8) {
                let f = f.id;
                w.plea(0, &Plea::Take { food: f });
            }
        }
        if gifts.iter().any(|g| g.0 == Gift::Friend) {
            done = Some(t);
            break;
        }
    }
    println!("друг за {done:?} с, подарки {gifts:?}");
    assert!(done.is_some_and(|t| t < 120.0), "{done:?}");
    // друг идёт следом: даже если по дороге подрался или испугался, возвращается
    let mut pal = f32::MAX;
    for i in 0..(60.0 / DT) as usize {
        let a = i as f32 * DT * 0.12;
        let v = Vec3::new(a.cos(), 0.0, -a.sin()) * 2.5;
        let r = Vec3::new(a.sin(), 0.0, a.cos()) * 14.0;
        let to = r - at;
        at += to.clamp_length_max(3.0 * DT);
        w.step(DT, &[man(at, if to.length() > 1.0 { to.normalize() * 3.0 } else { v }), Folk::default(), Folk::default(), Folk::default()], 12.0, 0.0);
        if i as f32 * DT > 25.0 {
            pal = w.shot(None).beasts.iter().filter(|b| b.trust[0] == 15).map(|b| spot(b).distance(at)).fold(pal, f32::min);
        }
    }
    assert!(pal < 7.0, "друг отстал на {pal}");
}

/// Полез к Клыкачу: проиграл, очнулся, зверь отстал.
#[test]
fn a_fighter_loses_to_the_big_one() {
    let mut w = Wild::new(6);
    let (mut fell, mut woke, mut fell_at) = (0, 0, 0.0);
    let mut at = w.shot(None).beasts.iter().find(|b| b.kind == 5).map(spot).unwrap() + Vec3::X * 6.0;
    for i in 0..(120.0 / DT) as usize {
        let t = i as f32 * DT;
        let s = w.shot(None);
        let Some(b) = s.beasts.iter().find(|b| b.kind == 5) else { break };
        let to = (spot(b) - at).with_y(0.0);
        let v = if to.length() > 1.6 && !s.folk[0].down { to.normalize() * 4.0 } else { Vec3::ZERO };
        at += v * DT;
        w.step(DT, &[man(at, v), Folk::default(), Folk::default(), Folk::default()], 13.0 + t / 50.0, 0.0);
        if i % 16 == 0 {
            w.plea(0, &Plea::Hit { beast: b.id, at: spot(b), push: Vec3::X, power: 0.35, bite: false });
        }
        for d in w.deeds() {
            match d {
                Deed::Fell { who: 0, .. } => (fell, fell_at) = (fell + 1, t),
                Deed::Woke { slot: 0 } => {
                    woke += 1;
                    assert!((t - fell_at - 4.0).abs() < 0.3);
                    assert_eq!(w.shot(None).folk[0].hp, 60);
                }
                _ => {}
            }
        }
        if woke > 0 {
            break;
        }
    }
    assert!(fell == 1 && woke == 1, "упал {fell}, очнулся {woke}");
}

#[test]
fn nonsense_is_ignored() {
    let mut w = Wild::new(7);
    let far = man(Vec3::new(-3.0, 0.0, 0.0), Vec3::ZERO);
    w.step(DT, &[far, Folk::default(), Folk::default(), Folk::default()], 10.0, 0.0);
    w.deeds();
    let nan = Vec3::splat(f32::NAN);
    for id in 0..=255u8 {
        for p in [Plea::Hit { beast: id, at: nan, push: nan, power: f32::NAN, bite: true }, Plea::Hit { beast: id, at: Vec3::ZERO, push: Vec3::X * 1e9, power: 9.0, bite: true }, Plea::Eat { food: id }, Plea::Take { food: id }, Plea::Give { beast: id }, Plea::Fed { what: id, much: f32::INFINITY }] {
            for slot in [0, 1, 3, 9, 255] {
                w.plea(slot, &p);
            }
        }
    }
    assert!(w.deeds().iter().all(|d| !matches!(d, Deed::Struck { .. } | Deed::Ate { .. })), "ударил или съел издалека");
    w.step(DT, &[Folk { at: nan, vel: nan, yaw: f32::NAN, ..far }; PLAYERS], 10.0, 0.0);
    assert!(w.shot(None).beasts.len() > 20);
}

#[test]
fn the_shot_fits_a_packet() {
    let mut w = Wild::new(8);
    let mut most = 0;
    for i in 0..4000 {
        w.step(DT, &[man(Vec3::new(20.0, 0.0, 0.0), Vec3::ZERO), Folk::default(), Folk::default(), Folk::default()], 10.0 + i as f32 * 0.001, 0.0);
        let s = w.shot(Some(0));
        assert!(s.beasts.len() <= NEAR);
        most = most.max(postcard::to_allocvec(&s).unwrap().len());
    }
    println!("снимок до {most} байт");
    assert!(most < 1300);
    assert!(postcard::to_allocvec(&w.foods().1).unwrap().len() < 5000);
}

#[test]
fn nests_are_the_same_for_everyone_and_reachable() {
    let n = nests();
    for k in 0..8u8 {
        assert!(n.iter().any(|n| n.kind == k), "у вида {} нет дома", kind(k).name);
    }
    for k in [0, 1, 3, 6, 7] {
        assert!(n.iter().any(|n| n.kind == k && n.at.with_y(0.0).length() < 45.0), "{} далеко от начала", kind(k).name);
    }
    for a in &n {
        assert!(world::land::PLACES.iter().all(|c| c.distance(Vec2::new(a.at.x, a.at.z)) > 7.0));
        if kind(a.kind).meat && a.kind != 7 {
            assert!(a.at.with_y(0.0).length() > 30.0);
        }
    }
}

/// Стая Шнырей против того, кто стоит столбом: падает не сразу. А тот, кто бьёт когтями, одного Шныря одолеет.
#[test]
fn a_brawl_is_not_an_execution() {
    for (seed, many, power, least) in [(11, 3, 0.0, 8.0), (12, 3, 0.0, 8.0), (13, 1, 0.45, 0.0), (14, 1, 0.45, 0.0)] {
        let mut w = Wild::new(seed);
        let mut at = w.shot(None).beasts.iter().find(|b| b.kind == 4 && !b.cub).map(spot).unwrap() + Vec3::X * 2.5;
        let pack: Vec<u8> = w.shot(None).beasts.iter().filter(|b| b.kind == 4 && !b.cub && spot(b).distance(at) < 30.0).take(many).map(|b| b.id).collect();
        for _ in 0..80 { w.step(DT, &[man(at, Vec3::ZERO), Folk::default(), Folk::default(), Folk::default()], 13.0, 0.0); }
        w.set_on(0, &pack);
        let (mut first, mut fell, mut won) = (None, None, None);
        for i in 0..(60.0 / DT) as usize {
            let t = i as f32 * DT;
            let s = w.shot(None);
            let near = s.beasts.iter().filter(|b| pack.contains(&b.id) && b.act != Act::Down).min_by(|a, b| spot(a).distance(at).total_cmp(&spot(b).distance(at)));
            if let Some(b) = near.filter(|_| power > 0.0) {
                let to = (spot(b) - at).with_y(0.0);
                at += to.normalize_or(Vec3::X) * (to.length() - 1.3).clamp(0.0, 3.5 * DT);
                if i % 14 == 0 && to.length() < 2.0 { w.plea(0, &Plea::Hit { beast: b.id, at: spot(b), push: to.normalize_or(Vec3::X) * 3.0, power, bite: false }); }
            }
            if power == 0.0 { w.set_on(0, &pack); }
            w.step(DT, &[man(at, Vec3::ZERO), Folk::default(), Folk::default(), Folk::default()], 13.0, 0.0);
            for d in w.deeds() {
                match d {
                    Deed::Struck { who: 0, .. } => { first.get_or_insert(t); }
                    Deed::Fell { who: 0, .. } => { fell.get_or_insert(t); }
                    _ => {}
                }
            }
            let left = w.shot(None).beasts.iter().filter(|b| pack.contains(&b.id) && !matches!(b.act, Act::Down | Act::Flee)).count();
            if power > 0.0 && left == 0 { won.get_or_insert(t); }
            if fell.is_some() || won.is_some() { break }
        }
        let hp = w.shot(None).folk[0].hp;
        println!("зерно {seed}: Шнырей {}, сила {power}: первый удар {first:?}, упал {fell:?}, победил {won:?}, здоровья {hp}", pack.len());
        if power > 0.0 { assert!(won.is_some() && hp > 30, "один Шнырь не по зубам"); }
        else { assert!(fell.zip(first).is_none_or(|(a, b)| a - b >= least), "стая валит слишком быстро"); }
    }
}

/// Новичок у лагуны: первые три минуты его никто не бьёт, а познакомиться подходят.
#[test]
fn a_newcomer_is_welcome() {
    for seed in 1..=6 {
        let mut w = Wild::new(seed);
        let (mut at, mut yaw, mut met, mut near, mut sign, mut warned) = (Vec3::ZERO, seed as f32, None, 99.0f32, 0, 0);
        for i in 0..(180.0 / DT) as usize {
            let t = i as f32 * DT;
            // побежал, постоял, прошёлся: как ходит тот, кто ещё только пробует клавиши
            let v = match (t / 6.0) as u32 % 5 { 0 => 3.6, 1 | 3 => 0.0, 2 => 1.4, _ => 1.0 };
            yaw += 0.35 * DT * (t * 0.13 + seed as f32).sin();
            if at.length() > 26.0 { yaw = (-at.x).atan2(-at.z); }
            let vel = Vec3::new(yaw.sin(), 0.0, yaw.cos()) * v;
            let to = at + vel * DT;
            if world::land::height(Vec2::new(to.x, to.z)) > world::land::WATER { at = to } else { yaw += 2.0 * DT }
            w.step(DT, &[man(at, vel), Folk::default(), Folk::default(), Folk::default()], 10.0 + t / 50.0, 0.0);
            for d in w.deeds() {
                match d {
                    Deed::Struck { who: 0, .. } => panic!("зерно {seed}: новичка ударили на {t:.0} с"),
                    Deed::Sign { who, .. } if who >= 10 => sign += 1,
                    _ => {}
                }
            }
            for b in &w.shot(None).beasts {
                if b.act == Act::Curious && b.eye == 0 { met.get_or_insert(t); near = near.min(spot(b).distance(at)); }
                warned += u32::from(b.act == Act::Threat && b.eye == 0);
            }
        }
        let me = w.shot(None).folk[0];
        println!("зерно {seed}: подошёл на {met:?} с, ближе всего {near:.1} м, знаков {sign}, пугали {:.1} с, сытость {}", warned as f32 * DT, me.food);
        assert!(met.is_some_and(|t| t < 120.0) && me.hp == 100 && me.food > 45);
    }
}

/// Старые друзья приходят к своему гнезду, не больше трёх, и только когда игрок дома.
#[test]
fn old_friends_come_home() {
    let mut w = Wild::new(8);
    let home = world::land::PLACES[1];
    let mine = |w: &Wild| w.shot(None).beasts.iter().filter(|b| b.trust[1] == 15).count();
    let step = |w: &mut Wild, at: glam::Vec2, secs: f32| for _ in 0..(secs / DT) as usize {
        w.step(DT, &[Folk::default(), man(Vec3::new(at.x, 0.0, at.y), Vec3::ZERO), Folk::default(), Folk::default()], 10.0, 0.0);
    };
    step(&mut w, home + glam::Vec2::X * 40.0, 0.2);
    w.plea(1, &Plea::Old { kind: 0, own: [77, 5] });
    assert_eq!(mine(&w), 0, "вдали от гнезда друзей не встречают");
    step(&mut w, home, 0.2);
    w.plea(1, &Plea::Old { kind: 200, own: [0; 2] });
    for kind in [0, 5, 7, 3] {
        w.plea(1, &Plea::Old { kind, own: [1; 2] });
    }
    assert_eq!(mine(&w), 3, "друзей не больше трёх");
    assert!(w.deeds().iter().all(|d| !matches!(d, Deed::Gift { .. })), "за старого друга подарка второй раз нет");
    step(&mut w, home, 40.0);
    assert_eq!(mine(&w), 3, "друзья разбежались");
    w.left(1);
    assert_eq!(mine(&w), 0);
}

/// Друг, пока стоишь рядом, откапывает подарки, и они настоящие.
#[test]
fn a_friend_digs_up_presents() {
    let mut w = Wild::new(4);
    let home = world::land::PLACES[0];
    let mut me = man(Vec3::new(home.x, 0.0, home.y), Vec3::ZERO);
    let mut folk: [Folk; PLAYERS] = Default::default();
    folk[0] = me;
    w.step(DT, &folk, 10.0, 0.0);
    for kind in [LOPUH, SKOK, SHNYR] {
        w.plea(0, &Plea::Old { kind, own: [kind * 20, 9] });
    }
    let friends: Vec<_> = w.shot(None).beasts.into_iter().filter(|b| b.trust[0] == 15).collect();
    assert_eq!(friends.len(), 3);
    assert!(friends.iter().any(|b| b.kind == SKOK && b.own == [SKOK * 20, 9]), "вернулся не тот");
    let mut dug = vec![];
    for i in 0..(400.0 / DT) as usize {
        // раз в минуту переходит на другое место
        let leg = (i as f32 * DT / 60.0) as i32;
        let walk = i as f32 * DT % 60.0 < 4.0;
        me.vel = if walk { Vec3::new(if leg % 2 == 0 { 1.0 } else { -1.0 }, 0.0, 0.0) } else { Vec3::ZERO };
        me.at += me.vel * DT;
        folk[0] = me;
        w.step(DT, &folk, 10.0, 0.0);
        for d in w.deeds() {
            if let Deed::Dug { dish, slot: 0, .. } = d {
                let food = w.foods().1.iter().rfind(|f| f.dish == dish && Vec2::new(f.at.x - me.at.x, f.at.z - me.at.z).length() < 9.0);
                assert!(food.is_some(), "{dish:?} не лежит рядом");
                assert!(dish != Dish::Berry);
                dug.push(dish);
            }
        }
    }
    println!("подарки: {dug:?}");
    assert!((3..30).contains(&dug.len()), "{dug:?}");
}

/// Детёныш теряется, идёт за тем, кто подошёл спокойно, и стая это помнит.
#[test]
fn a_lost_cub_is_led_home() {
    let (mut led, mut home) = (0, 0);
    for seed in 5..9 {
        let mut w = Wild::new(seed);
        let start = world::land::PLACES[0];
        let mut me = man(Vec3::new(start.x, 0.0, start.y), Vec3::ZERO);
        let mut goal: Option<Vec2> = None;
        let mut before = 0;
        for i in 0..(700.0 / DT) as usize {
            let shot = w.shot(None);
            let at = Vec2::new(me.at.x, me.at.z);
            let to = goal.or_else(|| shot.beasts.iter().find(|b| b.act == Act::Lost).map(|b| { let p = spot(b); Vec2::new(p.x, p.z) }));
            // у препятствий обходит как умеет: немного виляя
            let v = to.filter(|t| t.distance(at) > 2.0).map_or(Vec2::ZERO, |t| Vec2::from_angle((i as f32 * DT * 0.7).sin() * 0.5).rotate((t - at).normalize()) * 1.5);
            me.vel = Vec3::new(v.x, 0.0, v.y);
            me.at += me.vel * DT;
            me.yaw = v.x.atan2(v.y);
            let mut folk: [Folk; PLAYERS] = Default::default();
            folk[0] = me;
            w.step(DT, &folk, 10.0, 0.0);
            for d in w.deeds() {
                if let Deed::Stray { nest, how, .. } = d {
                    let n = nests()[nest as usize];
                    match how {
                        Stray::Led => {
                            led += 1;
                            goal = Some(Vec2::new(n.at.x, n.at.z));
                            before = w.shot(None).beasts.iter().filter(|b| b.kind == n.kind).map(|b| b.trust[0] as u32).sum();
                        }
                        Stray::Left => goal = None,
                        Stray::Home => {
                            home += 1;
                            goal = None;
                            let now: u32 = w.shot(None).beasts.iter().filter(|b| b.kind == n.kind).map(|b| b.trust[0] as u32).sum();
                            assert!(now > before + 5, "стая не заметила: было {before}, стало {now}");
                        }
                    }
                }
            }
        }
    }
    println!("повёл {led}, привёл {home}");
    assert!(led >= 4 && home >= 3, "повёл {led}, привёл {home}");
}

/// Верхом на большом друге: он под седоком, бьёт по слову, а мелкий друг не повезёт.
#[test]
fn a_big_friend_carries_me() {
    let mut w = Wild::new(4);
    let home = world::land::PLACES[0];
    let mut me = man(Vec3::new(home.x, 0.0, home.y), Vec3::ZERO);
    let step = |w: &mut Wild, me: &Folk| { let mut f: [Folk; PLAYERS] = Default::default(); f[0] = *me; w.step(DT, &f, 10.0, 0.0); };
    step(&mut w, &me);
    for kind in [KLYKACH, SKOK] {
        w.plea(0, &Plea::Old { kind, own: [40, 9] });
    }
    let find = |w: &Wild, kind: u8| w.shot(None).beasts.into_iter().find(|b| b.kind == kind && b.trust[0] == 15).unwrap();
    let ridden = |w: &Wild| w.shot(None).beasts.into_iter().find(|b| b.act == Act::Ridden);
    let small = find(&w, SKOK);
    w.plea(0, &Plea::Ride { beast: small.id });
    let wild = w.shot(None).beasts.into_iter().find(|b| b.kind == VALUN).unwrap();
    w.plea(0, &Plea::Ride { beast: wild.id });
    step(&mut w, &me);
    assert!(ridden(&w).is_none(), "повёз тот, кто не должен");
    // подошёл вплотную
    for _ in 0..200 {
        let b = find(&w, KLYKACH);
        let to = spot(&b) - me.at;
        let far = Vec2::new(to.x, to.z).length();
        if far < 2.0 { break }
        me.vel = Vec3::new(to.x, 0.0, to.z) / far * 1.5;
        me.at += me.vel * DT;
        step(&mut w, &me);
    }
    let big = find(&w, KLYKACH);
    w.plea(0, &Plea::Ride { beast: big.id });
    step(&mut w, &me);
    assert_eq!(ridden(&w).map(|b| (b.id, b.eye)), Some((big.id, 0)));
    // сел: дальше зверь там же, где седок
    me.at = spot(&ridden(&w).unwrap());
    let prey = w.shot(None).beasts.into_iter().filter(|b| b.kind == LOPUH && !b.cub).min_by(|a, b| spot(a).distance(me.at).total_cmp(&spot(b).distance(me.at))).unwrap().id;
    let (mut struck, mut fell, mut gift) = (0, false, false);
    for _ in 0..(90.0 / DT) as usize {
        let Some(o) = w.shot(None).beasts.into_iter().find(|b| b.id == prey) else { break };
        let to = spot(&o) - me.at;
        let far = Vec2::new(to.x, to.z).length();
        me.yaw = to.x.atan2(to.z);
        me.vel = if far > 1.3 { Vec3::new(to.x, 0.0, to.z) / far * 6.5 } else { Vec3::ZERO };
        me.at += me.vel * DT;
        w.plea(0, &Plea::Bid);
        step(&mut w, &me);
        let r = ridden(&w).expect("ссадил на ходу");
        assert!(spot(&r).distance(Vec3::new(me.at.x, spot(&r).y, me.at.z)) < 0.05, "зверь отстал от седока");
        for d in w.deeds() {
            match d {
                Deed::Struck { who, by, .. } if who == 10 + prey && by == 10 + big.id => struck += 1,
                Deed::Fell { who, .. } if who == 10 + prey => fell = true,
                Deed::Gift { slot: 0, gift: Gift::Beaten, kind: LOPUH } => gift = true,
                _ => {}
            }
        }
    }
    println!("ударил {struck} раз, добыл: {fell}, засчитано: {gift}");
    assert!(struck > 0 && fell && gift);
    w.plea(0, &Plea::Off);
    step(&mut w, &me);
    assert!(ridden(&w).is_none());
    // седок ушёл лепить: зверь свободен
    w.plea(0, &Plea::Ride { beast: big.id });
    step(&mut w, &me);
    assert!(ridden(&w).is_some());
    me.on = false;
    step(&mut w, &me);
    assert!(ridden(&w).is_none());
}
