//! Берег: прибой, плеск у кромки, ветер в траве и пальмах, и те, кто живёт вдали.
//! Всё, что звучит без конца, замкнуто в кольцо: звуки с конца перетекают в начало.
use crate::Sound;
use crate::kit::*;
use std::f32::consts::{PI, TAU};

/// Два уха: общее для обоих и своё для каждого, чтобы море было шире экрана.
fn both(own: f32, mut make: impl FnMut(u64) -> Wave) -> [Wave; 2] {
    let (l, r, m) = (make(1), make(2), make(3));
    let k = 1.0 / (1.0 + own * own).sqrt();
    let blend = |a: &Wave| a.iter().zip(&m).map(|(a, m)| (a * own + m) * k).collect();
    [blend(&l), blend(&r)]
}

/// Одна волна лагуны: подошла, обрушилась невысоким гребнем, раскатилась по песку и ушла назад.
fn wave(seed: u64, ear: u64, size: f32) -> Wave {
    let mut form = Dice::new(seed);
    let come = form.within(1.5, 2.2);
    let roll = form.within(0.9, 1.4);
    let wash = form.within(2.2, 3.2);
    let bright = form.within(0.85, 1.15);
    let secs = come + roll + wash + 2.4;
    let mut d = Dice::new(seed * 8 + ear);
    let mut w = vec![];
    // тяжёлая вода подступает
    swell(&mut w, &mut d, 0.0, secs, |t| (55.0, 300.0 + 160.0 * smooth(0.0, come, t), 0.95 * size * smooth(0.0, come, t) * (1.0 - smooth(come + 0.2, come + roll + 1.4, t))));
    // гребень: шум быстро светлеет и темнеет
    swell(&mut w, &mut d, 0.0, secs, |t| {
        let e = smooth(come - 0.55, come + 0.25, t) * (1.0 - smooth(come + 0.35, come + roll + 1.0, t));
        (230.0, (900.0 + 2600.0 * e) * bright, 0.62 * size * e)
    });
    // пена по песку: шипит и тает
    let top = come + 0.75;
    swell(&mut w, &mut d, 0.0, secs, |t| {
        let e = smooth(come + 0.05, top + 0.35, t) * (-(t - top - 0.35).max(0.0) / (wash * 0.42)).exp() * (1.0 - smooth(secs - 1.0, secs - 0.02, t));
        ((1500.0 + 500.0 * (t - top).max(0.0)), 7800.0 * bright, 0.21 * size * e)
    });
    // лопаются пузырьки, чем позже, тем реже
    for _ in 0..(300.0 * size) as usize {
        let t = top + wash * d.unit().powf(1.5);
        bubble(&mut w, t, d.about(0.0016, 0.45).clamp(0.0007, 0.006), 0.045 * d.unit().powi(2) * size, 0.05);
    }
    // обратный сток шуршит ракушкой и песком
    let back = top + wash * 0.55;
    swell(&mut w, &mut d, 0.0, secs, |t| (420.0, 2300.0, 0.10 * size * hump(t, back + 0.5, 0.75) * (1.0 - smooth(secs - 0.9, secs - 0.02, t))));
    w
}

/// Прибой на `secs` секунд. Волны идут с разными промежутками, каждая третья или четвёртая крупнее.
fn surf(seed: u64, secs: f32) -> [Wave; 2] {
    let mut list = vec![];
    let mut d = Dice::new(seed);
    let mut t = 0.4;
    while t < secs - 3.2 {
        let big = list.len() % 4 == 1;
        let pan = d.within(-0.45, 0.45);
        list.push((t, d.within(0.42, 0.72) + if big { 0.33 } else { 0.0 }, pan, seed * 1000 + list.len() as u64));
        t += d.within(4.3, 6.6);
    }
    let mut out = [vec![0.0; len(secs)], vec![0.0; len(secs)]];
    for (at, size, pan, seed) in list {
        let ears = both(0.8, |ear| wave(seed, ear, size));
        for (k, w) in ears.iter().enumerate() {
            let side = if k == 0 { -pan } else { pan };
            wrap(&mut out[k], w, at, (1.0 + side * 0.7) * 0.8);
        }
    }
    // между волнами море не молчит
    let bed = both(1.4, |ear| {
        let mut d = Dice::new(seed * 77 + ear);
        let mut p = Pink::default();
        let (mut a, mut b) = (Sieve::default(), Sieve::default());
        close((0..len(secs + 3.0)).map(|_| b.pass(a.pass(p.next(&mut d), 1100.0, 0.6).low, 90.0, 0.6).high * 0.17).collect(), 3.0)
    });
    for (o, b) in out.iter_mut().zip(&bed) {
        for (x, y) in o.iter_mut().zip(b) {
            *x += y;
        }
    }
    out
}

/// Плеск у самой кромки: мелкая вода булькает между камешками.
fn lap(secs: f32) -> Wave {
    let mut out = vec![0.0; len(secs)];
    let mut d = Dice::new(4242);
    let mut t = 0.0;
    while t < secs - 0.3 {
        let much = d.within(0.25, 1.0);
        let mut w = vec![];
        let long = d.within(0.35, 0.95);
        swell(&mut w, &mut d, 0.0, long, |t| (320.0, 1700.0, 0.12 * much * (t / long * PI).sin().powi(2)));
        for _ in 0..(16.0 * much) as usize {
            // пузыри идут стайками
            let at = long * (0.15 + 0.8 * d.unit());
            let r = d.about(0.0046, 0.55).clamp(0.0014, 0.013);
            for k in 0..1 + (d.unit() * 4.0) as usize {
                let next = at + k as f32 * d.within(0.018, 0.05);
                bubble(&mut w, next, r * d.about(1.0, 0.12), 0.16 * much * d.unit() * (r / 0.004).powf(0.5), d.within(0.05, 0.22));
            }
        }
        wrap(&mut out, &w, t, 1.0);
        t += d.within(0.28, 1.15);
    }
    out
}

/// Кольцевой медленный порыв: за круг проходит целое число раз и сходится сам с собой.
fn gust(t: f32, secs: f32, lag: f32) -> f32 {
    let u = t / secs * TAU;
    let v = 0.5 + 0.23 * (3.0 * u + lag).sin() + 0.17 * (5.0 * u + 1.7 * lag + 1.0).sin() + 0.12 * (8.0 * u + 2.3 * lag + 4.0).sin();
    v.clamp(0.0, 1.0)
}

/// Ветер: низкий гул, шелест травы и сухие пальмовые листья на порывах.
fn wind(secs: f32) -> [Wave; 2] {
    both(1.1, |ear| {
        let mut d = Dice::new(900 + ear);
        let mut p = Pink::default();
        let lag = 0.35 * ear as f32;
        let (mut a, mut b, mut c, mut e) = (Sieve::default(), Sieve::default(), Sieve::default(), Sieve::default());
        let over = 3.0;
        let mut rustle = 0.0f32;
        let mut out = close((0..len(secs + over)).map(|i| {
            let t = i as f32 / RATE;
            let g = gust(t % secs, secs, lag);
            let x = p.next(&mut d);
            let hum = a.pass(x, 170.0 + 330.0 * g, 0.9).mid * (0.10 + 0.42 * g * g);
            // шелест рвётся на клочки: листья трутся неровно
            rustle += (d.unit().powi(6) * 2.6 - rustle) * 0.004;
            let leaf = c.pass(b.pass(d.hiss(), 2300.0 + 900.0 * g, 0.7).high, 7600.0, 0.7).low;
            let grass = e.pass(d.hiss(), 1500.0, 0.8).mid;
            hum + leaf * 0.060 * (0.12 + 0.88 * g.powi(2)) * (0.35 + 1.6 * rustle) + grass * 0.020 * (0.2 + 0.8 * g)
        }).collect(), over);
        // пальмы пощёлкивают листом о лист
        let mut t = 0.0;
        while t < secs {
            let g = gust(t, secs, lag);
            if d.unit() < g * g {
                let mut w = vec![];
                let f = d.about(2100.0, 0.35);
                let amp = 0.030 * d.unit();
                burst(&mut w, &mut d, 0.0, f * 0.7, f * 2.2, 0.002, 0.010, amp);
                wrap(&mut out, &w, t, 1.0);
            }
            t += d.within(0.03, 0.22);
        }
        out
    })
}

/// Насекомые в траве: далёкий мерцающий хор, без одной назойливой ноты.
fn insects(secs: f32) -> [Wave; 2] {
    let n = len(secs);
    let mut out = [vec![0.0; n], vec![0.0; n]];
    let mut d = Dice::new(31337);
    for _ in 0..26 {
        let f = d.about(4300.0, 0.16);
        // целое число качаний и трелей на круг: кольцо сходится точно
        let whole = |hz: f32| (hz * secs).round() / secs;
        let (f, rate, slow) = (whole(f), whole(d.within(17.0, 31.0)), d.within(2.0, 5.0).round());
        let (a, b, lag, pan, amp) = (d.within(0.0, TAU), d.within(0.0, TAU), d.within(0.0, TAU), d.unit(), d.within(0.4, 1.0));
        for i in 0..n {
            let t = i as f32 / RATE;
            let k = i as f64 / RATE as f64;
            let sing = smooth(0.15, 0.75, 0.5 + 0.5 * (t / secs * TAU * slow + lag).sin());
            if sing <= 0.0 {
                continue;
            }
            let trill = (0.5 + 0.5 * ((k * rate as f64).fract() as f32 * TAU + b).sin()).powi(3);
            let x = ((k * f as f64).fract() as f32 * TAU + a).sin() * trill * sing * amp;
            out[0][i] += x * (1.0 - pan).sqrt();
            out[1][i] += x * pan.sqrt();
        }
    }
    out
}

/// Голос маленького дальнего жителя: свист, который гнётся по точкам (время, герцы, сила).
struct Note<'a> {
    at: f32,
    long: f32,
    pitch: &'a [(f32, f32)],
    /// Дрожь: сколько раз в секунду и на какую долю высоты.
    trill: (f32, f32),
    amp: f32,
}

fn whistle(w: &mut Wave, d: &mut Dice, n: Note) {
    let mut p = 0.0f32;
    let mut s = Sieve::default();
    let body: Wave = (0..len(n.long)).map(|i| {
        let t = i as f32 / RATE;
        let k = t / n.long;
        let f = path(n.pitch, k) * (1.0 + n.trill.1 * (t * n.trill.0 * TAU).sin());
        p += TAU * f / RATE;
        let e = smooth(0.0, 0.12, k) * (1.0 - smooth(0.70, 1.0, k)) * (1.0 - 0.35 * n.trill.1.min(0.1) * 10.0 * (0.5 + 0.5 * (t * n.trill.0 * TAU + 1.2).sin()));
        let air = s.pass(d.hiss(), f, 6.0).mid;
        (p.sin() + 0.16 * (2.0 * p).sin() + 0.05 * (3.0 * p).sin() + 0.10 * air) * e * n.amp
    }).collect();
    mix(w, &body, n.at, 1.0);
}

/// Даль: звук отразился от скал и вернулся тише и глуше.
fn afar(w: Wave) -> Wave {
    let mut out = w.clone();
    let mut d = Dice::new(5);
    for (at, much, f) in [(0.031, 0.30, 3800.0), (0.067, 0.22, 3000.0), (0.118, 0.17, 2500.0), (0.190, 0.13, 2000.0), (0.290, 0.09, 1600.0), (0.430, 0.055, 1300.0)] {
        let mut s = Sieve::default();
        let dull: Wave = w.iter().map(|x| s.pass(*x, f, 0.6).low).collect();
        mix(&mut out, &dull, at * d.within(0.95, 1.05), much);
    }
    out
}

fn dwellers() -> Vec<Wave> {
    let mut d = Dice::new(808);
    let mut all = vec![];
    // двойной вопрос: низко и вверх
    let mut w = vec![];
    whistle(&mut w, &mut d, Note { at: 0.0, long: 0.20, pitch: &[(0.0, 1450.0), (0.5, 1620.0), (1.0, 1520.0)], trill: (0.0, 0.0), amp: 0.7 });
    whistle(&mut w, &mut d, Note { at: 0.27, long: 0.36, pitch: &[(0.0, 1560.0), (0.45, 1750.0), (1.0, 2350.0)], trill: (0.0, 0.0), amp: 1.0 });
    all.push(w);
    // сыплет вниз по ступенькам
    let mut w = vec![];
    for i in 0..7 {
        let f = 3300.0 * 0.90f32.powi(i);
        whistle(&mut w, &mut d, Note { at: i as f32 * (0.105 + 0.006 * i as f32), long: 0.075, pitch: &[(0.0, f * 1.12), (1.0, f * 0.90)], trill: (0.0, 0.0), amp: 1.0 - 0.09 * i as f32 });
    }
    all.push(w);
    // долгая трель
    let mut w = vec![];
    whistle(&mut w, &mut d, Note { at: 0.0, long: 0.85, pitch: &[(0.0, 2450.0), (0.3, 2700.0), (1.0, 2300.0)], trill: (23.0, 0.055), amp: 0.9 });
    all.push(w);
    // глухое воркование
    let mut w = vec![];
    for (at, long, f) in [(0.0, 0.16, 430.0), (0.24, 0.42, 505.0), (0.78, 0.24, 440.0), (1.12, 0.24, 430.0)] {
        whistle(&mut w, &mut d, Note { at, long, pitch: &[(0.0, f * 0.93), (0.35, f * 1.04), (1.0, f * 0.95)], trill: (0.0, 0.0), amp: 1.0 });
    }
    all.push(w);
    // чистая длинная нота с изломом
    let mut w = vec![];
    whistle(&mut w, &mut d, Note { at: 0.0, long: 0.95, pitch: &[(0.0, 1850.0), (0.55, 1880.0), (0.66, 2480.0), (1.0, 2420.0)], trill: (5.5, 0.006), amp: 0.9 });
    all.push(w);
    // перекличка на двух высотах
    let mut w = vec![];
    for i in 0..4 {
        let f = if i % 2 == 0 { 2100.0 } else { 2800.0 };
        whistle(&mut w, &mut d, Note { at: i as f32 * 0.19, long: 0.12, pitch: &[(0.0, f * 0.90), (0.4, f * 1.06), (1.0, f * 0.98)], trill: (0.0, 0.0), amp: 0.9 });
    }
    all.push(w);
    all.into_iter().map(afar).collect()
}

/// Кольцу концы не гладим, только ставим громкость.
pub(crate) fn level(mut sides: Vec<Wave>, want: f32) -> Vec<Wave> {
    // среднее, а не самое громкое: кольцо слышно всё время
    let hear = sides.iter().map(|w| w.iter().map(|x| x * x).sum::<f32>() / w.len() as f32).sum::<f32>() / sides.len() as f32;
    let k = want / hear.sqrt().max(1e-6);
    for w in &mut sides {
        for x in w.iter_mut() {
            *x *= k;
        }
        tame(w, 0.89);
    }
    sides
}

/// Дождь: ровный шорох дальних капель, а рядом слышна каждая. Капля по листу щёлкает, по луже булькает.
fn rain(secs: f32) -> [Wave; 2] {
    both(1.2, |ear| {
        let mut d = Dice::new(1500 + ear);
        let mut p = Pink::default();
        let (mut a, mut b, mut c) = (Sieve::default(), Sieve::default(), Sieve::default());
        let over = 3.0;
        let mut out = close((0..len(secs + over)).map(|i| {
            let g = gust(i as f32 / RATE % secs, secs, 0.4 * ear as f32);
            let hush = b.pass(a.pass(d.hiss(), 1700.0, 0.6).high, 7200.0, 0.6).low;
            let low = c.pass(p.next(&mut d), 420.0, 0.7).mid;
            (hush * 0.050 + low * 0.09) * (0.75 + 0.35 * g)
        }).collect(), over);
        let mut t = 0.0;
        while t < secs {
            let mut w = vec![];
            if d.unit() < 0.3 {
                let r = d.about(0.0022, 0.4).clamp(0.0012, 0.004);
                bubble(&mut w, 0.0, r, 0.05 * d.unit(), 0.1);
            } else {
                let (f, amp) = (d.about(3200.0, 0.5), 0.075 * d.unit().powi(2));
                burst(&mut w, &mut d, 0.0, f * 0.6, f * 1.8, 0.0006, 0.004, amp);
            }
            wrap(&mut out, &w, t, 1.0);
            t += d.within(0.002, 0.028);
        }
        out
    })
}

/// Воздух в ушах на лету: ровный напор, который рвётся на клочки. Чем быстрее летит зверь, тем выше его играют.
fn air(secs: f32) -> [Wave; 2] {
    both(1.6, |ear| {
        let mut d = Dice::new(1700 + ear);
        let mut p = Pink::default();
        let (mut a, mut b, mut c) = (Sieve::default(), Sieve::default(), Sieve::default());
        let mut torn = 0.0f32;
        close((0..len(secs + 1.5)).map(|i| {
            let g = gust(i as f32 / RATE % secs, secs, 0.9 * ear as f32);
            torn += (d.unit().powi(3) * 2.4 - torn) * 0.0016;
            let x = p.next(&mut d);
            let push = b.pass(a.pass(x, 130.0, 0.7).high, 520.0 + 380.0 * g, 0.7).low;
            let hiss = c.pass(d.hiss(), 1900.0 + 900.0 * g, 0.6).mid;
            push * (0.35 + 0.9 * torn) + hiss * 0.028 * (0.3 + g)
        }).collect(), 1.5)
    })
}

/// Ночь: сверчки. Каждый стрекочет своей короткой строчкой и своим темпом, между ними слышна тишина.
fn night(secs: f32) -> [Wave; 2] {
    let mut out = [vec![0.0; len(secs)], vec![0.0; len(secs)]];
    let mut d = Dice::new(2323);
    for _ in 0..11 {
        let f = d.about(3900.0, 0.13);
        let (pulses, gap, amp, pan) = (2 + (d.unit() * 3.0) as usize, d.within(0.026, 0.036), d.within(0.15, 1.0).powi(2), d.unit());
        let mut chirp = vec![0.0; len(gap * pulses as f32 + 0.01)];
        for k in 0..pulses {
            let from = len(gap * k as f32);
            let n = len(gap * 0.72);
            for i in 0..n {
                let x = i as f32 / n as f32;
                let t = i as f32 / RATE;
                chirp[from + i] += (TAU * f * (1.0 - 0.02 * x) * t).sin() * (x * PI).sin().powi(2) * (0.6 + 0.4 * k as f32 / pulses as f32);
            }
        }
        // поёт, потом молчит, потом опять поёт
        let (beat, turn, lag) = (d.within(0.38, 0.95), d.within(1.0, 3.0).round(), d.within(0.0, TAU));
        let mut t = d.within(0.0, beat);
        while t < secs - 0.01 {
            let sing = smooth(0.25, 0.55, 0.5 + 0.5 * (t / secs * TAU * turn + lag).sin());
            if sing > 0.02 {
                let much = amp * sing * d.within(0.85, 1.0);
                wrap(&mut out[0], &chirp, t, much * (1.0 - pan).sqrt());
                wrap(&mut out[1], &chirp, t, much * pan.sqrt());
            }
            t += beat * d.within(0.97, 1.03);
        }
    }
    // сама темнота еле слышно дышит, иначе между строчками было бы пусто
    let bed = both(1.5, |ear| {
        let mut d = Dice::new(2400 + ear);
        let mut p = Pink::default();
        let mut a = Sieve::default();
        close((0..len(secs + 2.0)).map(|_| a.pass(p.next(&mut d), 700.0, 0.6).mid * 0.055).collect(), 2.0)
    });
    for (o, b) in out.iter_mut().zip(&bed) {
        for (x, y) in o.iter_mut().zip(b) {
            *x += y;
        }
    }
    out
}

/// Кто подаёт голос в темноте.
fn sleepless() -> Vec<Wave> {
    let mut d = Dice::new(909);
    let mut all = vec![];
    // ухает: коротко, коротко, длинно
    let mut w = vec![];
    for (at, long, f) in [(0.0, 0.17, 395.0), (0.30, 0.15, 400.0), (0.66, 0.58, 385.0)] {
        whistle(&mut w, &mut d, Note { at, long, pitch: &[(0.0, f * 0.90), (0.25, f * 1.03), (1.0, f * 0.92)], trill: (0.0, 0.0), amp: 1.0 });
    }
    all.push(w);
    // одна чистая капля голоса, и ещё раз
    let mut w = vec![];
    for at in [0.0, 1.05] {
        whistle(&mut w, &mut d, Note { at, long: 0.24, pitch: &[(0.0, 1180.0), (0.3, 1290.0), (1.0, 1225.0)], trill: (0.0, 0.0), amp: 1.0 - 0.25 * at });
    }
    all.push(w);
    // лягушка у воды: сухие толчки, каждый звенит в горле
    for (n, pace, f, seed) in [(9, 0.050, 760.0, 1u64), (15, 0.034, 1150.0, 2)] {
        let mut d = Dice::new(910 + seed);
        let mut w = vec![];
        for call in 0..2 {
            for i in 0..n {
                let k = i as f32 / n as f32;
                let at = call as f32 * (n as f32 * pace + 0.28) + i as f32 * pace;
                let amp = (0.3 + 0.7 * smooth(0.0, 0.5, k)) * (1.0 - 0.25 * call as f32);
                ring(&mut w, at, f * (0.92 + 0.14 * k) * d.about(1.0, 0.02), 0.0085, amp, 0.96, 0.0);
                ring(&mut w, at, f * 2.1 * d.about(1.0, 0.02), 0.0050, amp * 0.4, 0.96, 0.0);
            }
        }
        all.push(w);
    }
    // долгий вой через залив: вверх, постоял и сполз
    let mut w = vec![];
    whistle(&mut w, &mut d, Note { at: 0.0, long: 1.55, pitch: &[(0.0, 560.0), (0.22, 800.0), (0.60, 815.0), (1.0, 600.0)], trill: (4.6, 0.010), amp: 1.0 });
    all.push(w);
    all.into_iter().map(afar).collect()
}

/// Далёкий гром: первый удар дошёл глухо, а дальше он катится по горам и возвращается с разных сторон.
fn thunder(d: &mut Dice, near: f32) -> Wave {
    let secs = d.within(4.6, 5.8);
    let mut w = vec![];
    // раскаты: сначала густо, потом реже, тише и глуше
    let mut rolls = vec![(0.18, 0.12, 1.0)];
    let mut t = 0.35;
    while t < secs - 1.3 {
        let k = t / secs;
        rolls.push((t, d.within(0.10, 0.34), d.within(0.30, 1.0) * (1.0 - k).powf(1.3)));
        t += d.within(0.16, 0.52);
    }
    let power = move |t: f32| rolls.iter().map(|(at, wide, much)| much * hump(t, *at, if t < *at { wide * 0.45 } else { wide * 1.3 })).sum::<f32>().min(1.6);
    let end = move |t: f32| 1.0 - smooth(secs - 1.6, secs - 0.05, t);
    swell(&mut w, d, 0.0, secs, |t| (38.0, 210.0 - 90.0 * t / secs, 1.5 * power(t) * end(t)));
    swell(&mut w, d, 0.0, secs, |t| (120.0, 260.0 + (300.0 + 700.0 * near) * power(t) * (-t * 0.8).exp(), 0.50 * power(t) * end(t)));
    if near > 0.5 {
        // ближняя молния ещё и трещит
        for _ in 0..16 {
            let at = 0.06 + 0.24 * d.unit().powf(1.4);
            let (f, amp) = (d.about(900.0, 0.4), 0.5 * d.unit() * near);
            burst(&mut w, d, at, f * 0.5, f * 2.0, 0.001, 0.016, amp);
        }
    }
    w
}

/// Дождь кончился, а с листьев ещё капает: то в лужу, то на песок, то с листа на лист.
fn drip(d: &mut Dice, on: u64) -> Wave {
    let mut w = vec![];
    if on % 2 == 0 {
        let r = d.about(0.0030, 0.25);
        burst(&mut w, d, 0.0, 1800.0, 6500.0, 0.0004, 0.0025, 0.35);
        bubble(&mut w, 0.012, r, 1.0, 0.16);
        bubble(&mut w, 0.055, r * 0.62, 0.35, 0.20);
    } else {
        let f = d.about(1500.0, 0.2);
        burst(&mut w, d, 0.0, f * 0.5, f * 2.6, 0.0005, 0.006, 1.0);
        ring(&mut w, 0.0, f * 0.55, 0.010, 0.5, 0.85, 0.0);
        burst(&mut w, d, 0.045, f, f * 3.0, 0.0005, 0.003, 0.25);
    }
    w
}

pub fn all() -> Vec<Sound> {
    let ring = |name: &str, sides: Vec<Wave>, want: f32| Sound { name: name.into(), sides: level(sides, want), ring: true };
    let mut v = vec![
        ring("surf", surf(11, 47.0).into(), 0.085),
        ring("wind", wind(37.0).into(), 0.050),
        ring("insects", insects(23.0).into(), 0.030),
        ring("rain", rain(29.0).into(), 0.060),
        ring("lap", vec![lap(19.0)], 0.060),
        ring("air", air(13.0).into(), 0.060),
        ring("night", night(31.0).into(), 0.030),
    ];
    v.extend(dwellers().into_iter().enumerate().map(|(i, w)| Sound::one(format!("far_{i}"), finish(w, 0.10))));
    v.extend(sleepless().into_iter().enumerate().map(|(i, w)| Sound::one(format!("dark_{i}"), finish(w, 0.10))));
    v.extend((0..4u64).map(|i| Sound::one(format!("thunder_{i}"), finish(thunder(&mut Dice::new(7100 + i), i as f32 / 3.0), 0.13))));
    v.extend((0..6u64).map(|i| Sound::one(format!("drip_{i}"), finish(drip(&mut Dice::new(7200 + i), i), 0.06))));
    v
}
