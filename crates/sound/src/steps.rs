//! Шаги, прыжки, удары и брызги.
//!
//! Шаг складывается из двух звуков: поверхности (песок, трава, камень, вода) и веса, глухого удара
//! тела о землю. Игра играет их вместе и сама решает, сколько в шаге веса и какой он высоты.
use crate::Sound;
use crate::kit::*;

/// Сколько разных шагов у каждой поверхности: одинаковые подряд ухо замечает сразу.
pub const TAKES: u64 = 6;

/// Сухой песок: лапа проминает его, потом отталкивается. Слышны не удары, а песчинки.
fn sand(d: &mut Dice) -> Wave {
    let mut w = vec![];
    let push = d.within(0.105, 0.145);
    let soft = |t: f32| hump(t, 0.030, 0.020) + 0.62 * hump(t, push, 0.036);
    swell(&mut w, d, 0.0, 0.26, |t| (520.0, 3400.0 - 5200.0 * t, 0.55 * soft(t)));
    swell(&mut w, d, 0.0, 0.26, |t| (2600.0, 8200.0, 0.13 * soft(t - 0.006)));
    for _ in 0..620 {
        let t = d.within(0.0, 0.24);
        if d.unit() < soft(t) {
            let f = d.about(2300.0, 0.55).min(9000.0);
            let amp = 0.05 * d.unit().powi(4) + 0.012;
            ring(&mut w, t, f, d.within(0.0006, 0.0022), amp * 3.0, 1.0, d.within(0.0, 6.28));
        }
    }
    burst(&mut w, d, 0.004, 90.0, 420.0, 0.010, 0.030, 0.55);
    w
}

/// Сырой песок у кромки: ниже, плотнее, чуть чавкает, когда лапа выходит.
fn wet(d: &mut Dice) -> Wave {
    let mut w = vec![];
    let out = d.within(0.11, 0.15);
    swell(&mut w, d, 0.0, 0.24, |t| (260.0, 1900.0, 0.75 * hump(t, 0.022, 0.014) + 0.34 * hump(t, out, 0.026)));
    burst(&mut w, d, 0.003, 80.0, 360.0, 0.006, 0.028, 0.8);
    for _ in 0..16 {
        let t = out + d.within(-0.03, 0.055);
        bubble(&mut w, t, d.about(0.0024, 0.45).clamp(0.0010, 0.006), d.within(0.02, 0.10), 0.12);
    }
    for _ in 0..90 {
        let t = 0.012 + 0.03 * d.unit() + if d.unit() < 0.4 { out - 0.02 } else { 0.0 };
        ring(&mut w, t, d.about(1700.0, 0.5), 0.0015, 0.05 * d.unit().powi(2), 1.0, d.within(0.0, 6.28));
    }
    w
}

/// Трава: стебли трутся о лапу по одному, под ними мягкая земля.
fn grass(d: &mut Dice) -> Wave {
    let mut w = vec![];
    for i in 0..22 {
        let late = i % 3 == 0;
        let at = if late { d.within(0.09, 0.20) } else { d.within(0.0, 0.075) };
        let (long, f, amp) = (d.within(0.014, 0.055), d.about(3900.0, 0.38), d.within(0.05, 0.26) * if late { 0.6 } else { 1.0 });
        let slide = d.within(0.75, 1.3);
        swell(&mut w, d, at, long, |t| {
            let k = t / long;
            let c = f * (1.0 + (slide - 1.0) * k);
            (c * 0.66, (c * 1.5).min(11_000.0), amp * (k * std::f32::consts::PI).sin().powi(2))
        });
    }
    for _ in 0..7 {
        // надломился стебель
        let (t, f) = (d.within(0.005, 0.15), d.about(2600.0, 0.4));
        ring(&mut w, t, f, 0.0016, d.within(0.03, 0.14), 1.0, d.within(0.0, 6.28));
    }
    burst(&mut w, d, 0.002, 90.0, 520.0, 0.009, 0.026, 0.62);
    w
}

/// Камень: короткий шлепок подушечки и песок, который остался на лапе.
fn stone(d: &mut Dice) -> Wave {
    let mut w = vec![];
    burst(&mut w, d, 0.0, 170.0, 1500.0, 0.0012, 0.011, 1.0);
    burst(&mut w, d, 0.001, 1200.0, 5200.0, 0.0008, 0.006, 0.60);
    ring(&mut w, 0.0, d.about(235.0, 0.10), 0.012, 0.24, 0.85, 0.0);
    let turn = d.within(0.055, 0.095);
    swell(&mut w, d, 0.0, 0.17, |t| (900.0, 4200.0, 0.10 * hump(t, turn, 0.026)));
    for _ in 0..26 {
        let t = if d.unit() < 0.4 { d.within(0.0, 0.02) } else { turn + 0.026 * d.bell() * 0.7 };
        ring(&mut w, t.max(0.0), d.about(3400.0, 0.4), d.within(0.0008, 0.002), 0.12 * d.unit().powi(2), 1.0, d.within(0.0, 6.28));
    }
    w
}

/// Копыто по твёрдому: пустой рог стучит, как деревянный.
fn hoof(d: &mut Dice) -> Wave {
    let mut w = vec![];
    let k = d.about(1.0, 0.07);
    // край копыта касается чуть раньше остального
    for (at, much) in [(0.0, 0.55), (d.within(0.009, 0.019), 1.0)] {
        for (f, fall, amp) in [(690.0, 0.017, 0.8), (1180.0, 0.012, 0.6), (1930.0, 0.007, 0.35), (3250.0, 0.004, 0.22)] {
            ring(&mut w, at, f * k * d.about(1.0, 0.03), fall, amp * much, 0.97, d.within(0.0, 1.0));
        }
        burst(&mut w, d, at, 1500.0, 6500.0, 0.0006, 0.0025, 0.5 * much);
        burst(&mut w, d, at, 120.0, 500.0, 0.001, 0.014, 0.5 * much);
    }
    w
}

/// Когти по твёрдому: несколько сухих щелчков почти разом.
fn claws(d: &mut Dice) -> Wave {
    let mut w = vec![];
    let mut at = 0.0;
    for i in 0..4 {
        let much = 1.0 - 0.17 * i as f32;
        for (f, fall, amp) in [(2700.0, 0.0034, 0.5), (4350.0, 0.0022, 0.42), (6900.0, 0.0012, 0.25)] {
            ring(&mut w, at, d.about(f, 0.10), fall, amp * much, 1.0, d.within(0.0, 1.0));
        }
        burst(&mut w, d, at, 1800.0, 8000.0, 0.0004, 0.0016, 0.45 * much);
        at += d.within(0.006, 0.021);
    }
    w
}

/// Глухой удар тела о землю. Чем зверь тяжелее, тем громче и ниже его играет игра.
fn weight(d: &mut Dice) -> Wave {
    let mut w = vec![];
    ring(&mut w, 0.0, d.about(86.0, 0.06), 0.046, 1.0, 0.62, 0.0);
    ring(&mut w, 0.0, d.about(150.0, 0.06), 0.024, 0.42, 0.72, 0.0);
    burst(&mut w, d, 0.0, 60.0, 420.0, 0.003, 0.030, 1.3);
    w
}

/// Вода: удар, воздух, который она захватила, и капли, что падают обратно. `much` от 0,2 до 1.
fn water(d: &mut Dice, much: f32) -> Wave {
    let mut w = vec![];
    let long = 0.10 + 0.55 * much;
    burst(&mut w, d, 0.0, 240.0, 2600.0, 0.004 + 0.006 * much, 0.030 + 0.050 * much, 0.85);
    burst(&mut w, d, 0.008, 1500.0, 7800.0, 0.010, 0.050 + 0.13 * much, 0.62);
    if much > 0.5 {
        // в яму от тела вода падает обратно
        burst(&mut w, d, 0.13, 300.0, 3400.0, 0.045, 0.11, 0.55);
        ring(&mut w, 0.02, 104.0, 0.05, 0.34, 1.35, 0.0);
    }
    for _ in 0..(40.0 + 190.0 * much) as usize {
        let t = 0.012 + long * d.unit().powf(1.7);
        let r = d.about(0.0026 + 0.0008 * much, 0.55).clamp(0.0009, 0.011);
        bubble(&mut w, t, r, d.within(0.03, 0.22) * (r / 0.004).powf(0.35) * (1.0 - 0.6 * (t / (long + 0.02))), d.within(0.02, 0.16));
    }
    for _ in 0..(14.0 + 90.0 * much) as usize {
        let t = 0.09 + (long + 0.25) * d.unit();
        bubble(&mut w, t, d.about(0.00125, 0.32).clamp(0.0007, 0.003), d.within(0.015, 0.085) * (1.0 - 0.7 * t / (long + 0.4)), 0.10);
    }
    w
}

/// Лапа рассекает воздух. `slow`: насколько это размашисто. Самое громкое место в начале:
/// от взмаха до попадания в игре проходит всего 50-80 мс, и шлепок не должен обгонять свист.
fn swing(d: &mut Dice, slow: f32) -> Wave {
    let mut w = vec![];
    let long = 0.24 + 0.14 * slow;
    let mid = 0.050 + 0.022 * slow;
    let top = d.about(1500.0 - 650.0 * slow, 0.10);
    let arc = move |t: f32| if t < mid { hump(t, mid, mid * 0.48) } else { hump(t, mid, 0.050 + 0.040 * slow) };
    swell(&mut w, d, 0.0, long, |t| {
        let e = arc(t);
        let c = 260.0 + top * e;
        (c * 0.62, c * 1.55, e * (0.6 + 0.4 * e) * (0.75 + 0.25 * (t * 190.0).sin()))
    });
    swell(&mut w, d, 0.0, long, |t| (2200.0, 6500.0, 0.10 * arc(t).powi(2)));
    w
}

/// Удар по телу: шлепок кожи и глухая грудь под ней.
fn flesh(d: &mut Dice) -> Wave {
    let mut w = vec![];
    burst(&mut w, d, 0.0, 520.0, 4600.0, 0.0009, 0.017, 1.6);
    burst(&mut w, d, 0.002, 150.0, 1100.0, 0.002, 0.034, 1.0);
    for (f, fall, amp) in [(98.0, 0.045, 0.42), (168.0, 0.032, 0.36), (255.0, 0.022, 0.26)] {
        ring(&mut w, 0.001, d.about(f, 0.06), fall, amp, 0.70, 0.0);
    }
    w
}

/// Удар по камню: сухой треск, короткий звон и крошка.
fn rock(d: &mut Dice) -> Wave {
    let mut w = vec![];
    burst(&mut w, d, 0.0, 700.0, 7000.0, 0.0005, 0.006, 1.0);
    burst(&mut w, d, 0.0, 110.0, 700.0, 0.001, 0.022, 0.8);
    for (f, fall, amp) in [(410.0, 0.020, 0.5), (1020.0, 0.017, 0.40), (1710.0, 0.012, 0.32), (2890.0, 0.008, 0.24)] {
        ring(&mut w, 0.0, d.about(f, 0.09), fall, amp, 0.98, d.within(0.0, 2.0));
    }
    let mut t = 0.05;
    for _ in 0..13 {
        let (f, amp) = (d.about(3100.0, 0.35), 0.16 * d.unit() * (1.0 - t));
        ring(&mut w, t, f, 0.003, amp.max(0.0), 1.0, 0.0);
        burst(&mut w, d, t, 1800.0, 6500.0, 0.0005, 0.003, amp.max(0.0) * 0.8);
        t += d.within(0.008, 0.052);
    }
    w
}

/// Удар по стволу: плотное дерево с коротким гулом.
fn wood(d: &mut Dice) -> Wave {
    let mut w = vec![];
    burst(&mut w, d, 0.0, 300.0, 3000.0, 0.0008, 0.008, 0.8);
    for (f, fall, amp) in [(176.0, 0.060, 0.9), (395.0, 0.040, 0.6), (720.0, 0.024, 0.4), (1290.0, 0.013, 0.25)] {
        ring(&mut w, 0.0, d.about(f, 0.07), fall, amp, 0.96, 0.0);
    }
    // наверху вздрогнули листья
    for _ in 0..34 {
        let (at, long) = (0.05 + 0.34 * d.unit().powf(1.4), d.within(0.012, 0.045));
        let (f, amp) = (d.about(3900.0, 0.3), d.within(0.02, 0.10) * (1.0 - at * 1.6));
        swell(&mut w, d, at, long, |t| (f * 0.6, f * 1.6, amp * (t / long * std::f32::consts::PI).sin().powi(2)));
    }
    w
}

/// Пасть захлопнулась: мягкий хлопок губ, стук зубов чуть вразнобой и пустота рта за ними.
fn jaws(d: &mut Dice) -> Wave {
    let mut w = vec![];
    // перед щелчком воздух выходит из пасти
    swell(&mut w, d, 0.0, 0.05, |t| (300.0, 1500.0, 0.20 * hump(t, 0.036, 0.012)));
    let at = 0.040;
    burst(&mut w, d, at, 260.0, 2400.0, 0.0008, 0.012, 1.0);
    for i in 0..6 {
        let (t, much) = (at + d.within(0.0, 0.010), 0.7 - 0.08 * i as f32);
        for (f, fall, amp) in [(1450.0, 0.0050, 0.55), (2650.0, 0.0032, 0.42), (4700.0, 0.0016, 0.24)] {
            ring(&mut w, t, d.about(f, 0.12), fall, amp * much, 0.98, d.within(0.0, 1.0));
        }
    }
    for (f, fall, amp) in [(310.0, 0.020, 0.7), (620.0, 0.014, 0.45), (150.0, 0.026, 0.4)] {
        ring(&mut w, at, d.about(f, 0.08), fall, amp, 0.82, 0.0);
    }
    w
}

/// Клюв клацнул: две сухие роговые створки, звонко и коротко, второй стук тише.
fn beak(d: &mut Dice) -> Wave {
    let mut w = vec![];
    let k = d.about(1.0, 0.08);
    for (at, much) in [(0.0, 1.0), (d.within(0.026, 0.040), 0.42)] {
        for (f, fall, amp) in [(980.0, 0.010, 0.55), (1870.0, 0.0085, 0.80), (3120.0, 0.0050, 0.50), (5200.0, 0.0024, 0.28)] {
            ring(&mut w, at, f * k * d.about(1.0, 0.03), fall, amp * much, 0.985, d.within(0.0, 1.0));
        }
        burst(&mut w, d, at, 1900.0, 8500.0, 0.0004, 0.0018, 0.65 * much);
    }
    w
}

/// Хобот шлёпнул: мокрая тяжёлая плеть, щелчок кончика и мясистый хлопок.
fn trunk(d: &mut Dice) -> Wave {
    let mut w = vec![];
    burst(&mut w, d, 0.0, 700.0, 6200.0, 0.0006, 0.010, 1.0);
    burst(&mut w, d, 0.004, 180.0, 1300.0, 0.002, 0.045, 1.3);
    for (f, fall, amp) in [(122.0, 0.050, 0.5), (236.0, 0.034, 0.42)] {
        ring(&mut w, 0.002, d.about(f, 0.07), fall, amp, 0.66, 0.0);
    }
    let end = d.within(0.055, 0.075);
    burst(&mut w, d, end, 500.0, 3200.0, 0.002, 0.014, 0.35);
    w
}

/// Мах кожаного крыла: тяжёлый воздух, а в конце перепонка натянулась и хлопнула.
fn wing_skin(d: &mut Dice) -> Wave {
    let mut w = vec![];
    let mid = d.within(0.095, 0.115);
    let arc = move |t: f32| if t < mid { hump(t, mid, mid * 0.45) } else { hump(t, mid, 0.085) };
    swell(&mut w, d, 0.0, 0.42, |t| (90.0, 380.0 + 620.0 * arc(t), arc(t) * (0.85 + 0.15 * (t * 120.0).sin())));
    let snap = mid + d.within(0.030, 0.045);
    burst(&mut w, d, snap, 320.0, 1900.0, 0.003, 0.016, 0.55);
    ring(&mut w, snap, d.about(135.0, 0.10), 0.026, 0.16, 0.72, 0.0);
    // край перепонки ещё дрожит
    let buzz = d.within(36.0, 46.0);
    swell(&mut w, d, snap, 0.16, |t| (500.0, 1500.0, 0.22 * (1.0 - t / 0.16) * (0.5 + 0.5 * (t * buzz * 6.28).sin()).powi(2)));
    w
}

/// Мах крыла с перьями: мягкий выдох, по которому пробегает шорох отдельных перьев. Хлопка нет.
fn wing_feather(d: &mut Dice) -> Wave {
    let mut w = vec![];
    let mid = d.within(0.105, 0.130);
    let arc = move |t: f32| if t < mid { hump(t, mid, mid * 0.50) } else { hump(t, mid, 0.105) };
    swell(&mut w, d, 0.0, 0.46, |t| (170.0, 700.0 + 700.0 * arc(t), 0.75 * arc(t)));
    for i in 0..11 {
        let (at, long) = (mid - 0.055 + 0.013 * i as f32 + d.within(-0.004, 0.004), d.within(0.022, 0.050));
        let (f, amp) = (d.about(3000.0 - 90.0 * i as f32, 0.12), d.within(0.10, 0.26));
        swell(&mut w, d, at.max(0.0), long, |t| (f * 0.6, f * 1.5, amp * (t / long * std::f32::consts::PI).sin().powi(2)));
    }
    w
}

/// Рыба бьётся в лапах: несколько мокрых шлепков всё слабее и брызги.
fn flop(d: &mut Dice) -> Wave {
    let mut w = vec![];
    let mut at = 0.0;
    for i in 0..3 + (d.unit() * 3.0) as usize {
        let much = 0.80f32.powi(i as i32) * d.within(0.8, 1.0);
        burst(&mut w, d, at, 650.0, 5200.0, 0.0008, 0.009, much);
        burst(&mut w, d, at + 0.002, 240.0, 1200.0, 0.002, 0.020, 0.8 * much);
        ring(&mut w, at, d.about(270.0, 0.10), 0.018, 0.35 * much, 0.75, 0.0);
        for _ in 0..5 {
            let (t, r) = (at + d.within(0.01, 0.06), d.about(0.0018, 0.4).clamp(0.0009, 0.004));
            bubble(&mut w, t, r, 0.16 * much * d.unit(), 0.12);
        }
        at += d.within(0.055, 0.095);
    }
    w
}

/// Ест: прожевал с хрустом мелких костей и проглотил.
fn eat(d: &mut Dice) -> Wave {
    let mut w = vec![];
    let mut at = 0.0;
    for bite in 0..3 {
        let much = 1.0 - 0.18 * bite as f32;
        burst(&mut w, d, at, 260.0, 1500.0, 0.004, 0.026, 0.55 * much);
        for _ in 0..12 {
            let t = at + 0.075 * d.unit();
            let (f, amp) = (d.about(1900.0, 0.40).min(7000.0), 0.42 * much * d.unit().powi(2));
            burst(&mut w, d, t, f * 0.6, f * 1.7, 0.0005, 0.004, amp);
        }
        // чавкнул
        let long = d.within(0.05, 0.07);
        swell(&mut w, d, at + 0.10, long, |t| (420.0 + 9000.0 * t, 1500.0 + 14_000.0 * t, 0.16 * much * (t / long * std::f32::consts::PI).sin()));
        at += d.within(0.20, 0.25);
    }
    // глоток: два низких пузыря, второй выше
    let g = at + 0.05;
    ring(&mut w, g, d.about(190.0, 0.08), 0.026, 0.26, 1.7, 0.0);
    ring(&mut w, g + 0.085, d.about(290.0, 0.08), 0.020, 0.20, 1.5, 0.0);
    burst(&mut w, d, g + 0.02, 300.0, 1100.0, 0.008, 0.022, 0.18);
    w
}

/// Брюхо едет по песку: шорох без шагов, то плотнее, то легче.
fn drag_sand(secs: f32) -> Wave {
    let mut d = Dice::new(6101);
    let (mut a, mut b, mut c) = (Sieve::default(), Sieve::default(), Sieve::default());
    let mut rub = 0.0f32;
    let mut w = close((0..len(secs + 0.6)).map(|_| {
        rub += (d.unit().powi(4) * 3.0 - rub) * 0.0009;
        let x = d.hiss();
        let low = c.pass(x, 260.0, 0.7).low;
        let sand = b.pass(a.pass(x, 620.0, 0.7).high, 3900.0, 0.6).low;
        (sand * 0.55 + low * 0.9) * (0.45 + rub)
    }).collect(), 0.6);
    for _ in 0..(secs * 420.0) as usize {
        let mut g = vec![];
        ring(&mut g, 0.0, d.about(2500.0, 0.5).min(9000.0), d.within(0.0006, 0.002), 0.16 * d.unit().powi(4) + 0.01, 1.0, d.within(0.0, 6.28));
        let t = d.within(0.0, secs);
        wrap(&mut w, &g, t, 1.0);
    }
    w
}

/// Брюхо раздвигает траву.
fn drag_grass(secs: f32) -> Wave {
    let mut d = Dice::new(6102);
    let mut w = vec![0.0; len(secs)];
    for _ in 0..(secs * 62.0) as usize {
        let mut g = vec![];
        let (long, f, amp) = (d.within(0.03, 0.14), d.about(3500.0, 0.36), d.within(0.05, 0.24));
        swell(&mut g, &mut d, 0.0, long, |t| (f * 0.62, (f * 1.5).min(11_000.0), amp * (t / long * std::f32::consts::PI).sin().powi(2)));
        let t = d.within(0.0, secs);
        wrap(&mut w, &g, t, 1.0);
    }
    let mut c = Sieve::default();
    let earth = close((0..len(secs + 0.6)).map(|_| c.pass(d.hiss(), 330.0, 0.7).low * 0.35).collect(), 0.6);
    wrap(&mut w, &earth, 0.0, 1.0);
    w
}

/// Тело идёт в воде: она плещет о бока и журчит за ним.
fn wade(secs: f32) -> Wave {
    let mut d = Dice::new(6103);
    let mut w = vec![0.0; len(secs)];
    let mut at = 0.0;
    while at < secs - 0.2 {
        let (long, much) = (d.within(0.35, 0.8), d.within(0.5, 1.0));
        let mut g = vec![];
        swell(&mut g, &mut d, 0.0, long, |t| {
            let e = (t / long * std::f32::consts::PI).sin().powi(2);
            (230.0, 900.0 + 1500.0 * e, 0.5 * much * e)
        });
        for _ in 0..(34.0 * much) as usize {
            let (t, r) = (long * d.within(0.1, 1.0), d.about(0.0030, 0.5).clamp(0.0011, 0.010));
            bubble(&mut g, t, r, 0.16 * much * d.unit(), d.within(0.04, 0.18));
        }
        wrap(&mut w, &g, at, 1.0);
        at += d.within(0.16, 0.42);
    }
    w
}

pub fn all() -> Vec<Sound> {
    let mut out = vec![];
    for (name, w, want) in [("drag_sand", drag_sand(5.0), 0.075), ("drag_grass", drag_grass(6.0), 0.070), ("wade", wade(7.0), 0.080)] {
        out.push(Sound { name: name.into(), sides: crate::shore::level(vec![w], want), ring: true });
    }
    type Make = fn(&mut Dice) -> Wave;
    let list: [(&str, Make, u64, f32); 22] = [
        ("step_sand", sand, TAKES, 0.115),
        ("step_wet", wet, TAKES, 0.12),
        ("step_grass", grass, TAKES, 0.105),
        ("step_stone", stone, TAKES, 0.12),
        ("step_hoof", hoof, 5, 0.12),
        ("step_claws", claws, 5, 0.075),
        ("step_water", |d| water(d, 0.18), TAKES, 0.13),
        ("weight", weight, 4, 0.10),
        ("splash", |d| water(d, 1.0), 3, 0.20),
        ("swing", |d| swing(d, 0.2), 3, 0.11),
        ("swing_big", |d| swing(d, 1.0), 3, 0.13),
        ("hit_body", flesh, 4, 0.21),
        ("hit_stone", rock, 4, 0.19),
        ("hit_wood", wood, 3, 0.19),
        // удар по земле: тот же песок, но с размаху
        ("hit_ground", |d| {
            let mut w = sand(d);
            let thud = weight(d);
            mix(&mut w, &thud, 0.0, 0.45);
            for _ in 0..240 {
                let t = 0.07 + 0.30 * d.unit().powf(1.4);
                ring(&mut w, t, d.about(3000.0, 0.45).min(9000.0), 0.0014, 0.05 * d.unit().powi(3) * (1.0 - t * 2.0), 1.0, d.within(0.0, 6.28));
            }
            w
        }, 3, 0.18),
        // новое дописывайте в конец: от места в списке зависит случай, и прежние файлы изменились бы
        ("bite_jaws", jaws, 4, 0.19),
        ("bite_beak", beak, 4, 0.17),
        ("bite_trunk", trunk, 3, 0.19),
        ("wing_skin", wing_skin, 4, 0.13),
        ("wing_feather", wing_feather, 4, 0.115),
        ("flop", flop, 4, 0.13),
        ("eat", eat, 3, 0.13),
    ];
    for (k, (name, make, takes, want)) in list.into_iter().enumerate() {
        for i in 0..takes {
            let mut d = Dice::new(1000 * (k as u64 + 1) + i);
            out.push(Sound::one(format!("{name}_{i}"), finish(make(&mut d), want)));
        }
    }
    out
}
