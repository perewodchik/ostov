//! Ушей у проверки нет, поэтому она меряет то, что ухо заметило бы сразу:
//! хруст, щелчки, сдвиг, разную громкость и шов в кольце.
use sound::kit::{RATE, len, loud, peak};

fn clean(name: &str, w: &[f32]) {
    assert!(w.iter().all(|x| x.is_finite()), "{name}: не число");
    assert!(peak(w) <= 0.9, "{name}: хрустит, пик {}", peak(w));
    assert!(peak(w) > 0.05, "{name}: почти не слышно");
    let shift = w.iter().sum::<f32>() / w.len() as f32;
    assert!(shift.abs() < 0.004, "{name}: сдвиг {shift}");
}

#[test]
fn files_are_clean_and_even() {
    let all = sound::all();
    assert!(all.len() > 150, "звуков всего {}", all.len());
    for s in &all {
        for w in &s.sides {
            clean(&s.name, w);
            if !s.ring {
                assert!(w[0].abs() < 0.02 && w[w.len() - 1].abs() < 0.002, "{}: щелчок с краю {} {}", s.name, w[0], w[w.len() - 1]);
                assert!(w.len() < len(if s.name.starts_with("thunder") { 6.5 } else { 3.0 }), "{}: слишком длинный", s.name);
            }
        }
    }
    // разные шаги по одной земле звучат одинаково громко, но не одинаково
    for a in all.iter().filter(|s| !s.ring) {
        let Some((what, _)) = a.name.rsplit_once('_') else { continue };
        for b in all.iter().filter(|b| b.name.rsplit_once('_').is_some_and(|n| n.0 == what) && b.name != a.name && !["far", "dark"].contains(&what)) {
            assert!(a.sides[0] != b.sides[0], "{} и {} один и тот же звук", a.name, b.name);
            let k = loud(&a.sides[0]) / loud(&b.sides[0]);
            assert!((0.8..1.25).contains(&k), "{} и {}: громкость расходится в {k}", a.name, b.name);
        }
    }
}

/// Сколько раз в секунду волна проходит через ноль: грубая мера того, звонкий звук или глухой.
fn bright(w: &[f32]) -> f32 {
    w.windows(2).filter(|p| (p[0] < 0.0) != (p[1] < 0.0)).count() as f32 / 2.0 / (w.len() as f32 / RATE)
}

#[test]
fn birth_sounds_keep_their_shape() {
    let all = sound::all();
    let of = |what: &str| all.iter().filter(|s| s.name.starts_with(what)).map(|s| &s.sides[0]).collect::<Vec<_>>();
    for (what, takes, from, to) in [("shell_knock", 3, 0.2, 0.5), ("shell_crack", 4, 0.13, 0.45), ("shell_burst", 2, 0.8, 1.3), ("straw", 3, 0.45, 0.95), ("shake", 2, 0.75, 1.05)] {
        let list = of(what);
        assert_eq!(list.len(), takes, "{what}");
        for w in list {
            let long = w.len() as f32 / RATE;
            assert!((from..to).contains(&long), "{what}: {long} с");
        }
    }
    // толчок изнутри глухой, трещина сухая и звонкая
    for (a, b) in of("shell_knock").iter().zip(of("shell_crack")) {
        assert!(bright(b) > bright(a) * 2.5, "трещина {} против толчка {}", bright(b), bright(a));
    }
    // шкура хлопает 7-9 раз в секунду: ищем шаг, с которым огибающая повторяет себя
    for w in of("shake") {
        let step = len(0.004);
        let e: Vec<f32> = w.chunks(step).map(|c| c.iter().map(|x| x.abs()).sum::<f32>() / step as f32).collect();
        let like = |lag: usize| {
            let (a, b) = (&e[..e.len() - lag], &e[lag..]);
            a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>() / (a.iter().map(|x| x * x).sum::<f32>() * b.iter().map(|x| x * x).sum::<f32>()).sqrt()
        };
        let best = (15..60).max_by(|a, b| like(*a).total_cmp(&like(*b))).unwrap();
        let beat = 1.0 / (best as f32 * 0.004);
        assert!((7.0..9.2).contains(&beat), "отряхивается {beat} раз в секунду");
    }
}

#[test]
fn rings_have_no_seam() {
    for s in sound::all().iter().filter(|s| s.ring) {
        for w in &s.sides {
            let n = w.len();
            let jump = |i: usize| (w[(i + 1) % n] - w[i]).abs();
            let usual = (0..n).step_by(7).map(jump).fold(0.0, f32::max);
            assert!(jump(n - 1) <= usual, "{}: щелчок на стыке", s.name);
            // громкость вокруг стыка меняется не резче, чем в остальных местах
            let part = len(0.25);
            let power: Vec<f32> = w.chunks(part).filter(|c| c.len() == part).map(|c| (c.iter().map(|x| x * x).sum::<f32>() / part as f32).sqrt()).collect();
            let turn = |a: f32, b: f32| (a / b).max(b / a);
            let most = power.windows(2).map(|p| turn(p[0], p[1])).fold(1.0, f32::max);
            assert!(turn(power[0], power[power.len() - 1]) <= most * 1.05, "{}: на стыке громкость прыгает", s.name);
        }
    }
}
