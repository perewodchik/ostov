//! Рождение: зверь толкается в яйце, скорлупа трескается и рассыпается, под ним шуршит солома,
//! а потом он встаёт и отряхивается.
//!
//! Скорлупа толстая и известковая, поэтому глухая: осколок стучит, как черепок, но почти не звенит.
use crate::Sound;
use crate::kit::*;

/// Насколько долго звенит скорлупа: столько колебаний до затухания. У стекла сотни, у неё пара десятков.
const DULL: f32 = 7.0;

/// Осколок обо что-то твёрдое. `f`: его низшая нота, чем осколок больше, тем она ниже.
fn shard(w: &mut Wave, d: &mut Dice, at: f32, f: f32, amp: f32) {
    // ноты изогнутой пластинки не складываются в аккорд, поэтому слышен стук, а не звон
    for (k, much) in [(1.0, 1.0), (1.73, 0.75), (2.61, 0.55), (4.1, 0.32)] {
        let g = f * k * d.about(1.0, 0.07);
        if g < 13_000.0 {
            ring(w, at, g, DULL / g * d.within(0.7, 1.3), amp * much * d.within(0.6, 1.0), 0.99, d.within(0.0, 2.0));
        }
    }
    burst(w, d, at, f * 1.2, (f * 6.0).min(12_000.0), 0.0004, 0.9 / f + 0.0006, amp * 1.1);
}

/// Надлом: один крошечный скачок трещины, сухой щелчок без высоты.
fn snap(w: &mut Wave, d: &mut Dice, at: f32, amp: f32) {
    let f = d.about(2700.0, 0.42).clamp(900.0, 7500.0);
    let fall = d.within(0.0005, 0.0016);
    burst(w, d, at, f * 0.55, (f * 2.6).min(13_000.0), 0.0004, fall, amp * 1.5);
    ring(w, at, f, 4.0 / f, amp * 0.45, 0.98, d.within(0.0, 6.28));
}

/// Сухая соломинка трётся о другую.
fn stalk(w: &mut Wave, d: &mut Dice, at: f32, amp: f32) {
    let (long, f, slide) = (d.within(0.012, 0.060), d.about(3700.0, 0.38), d.within(0.75, 1.3));
    swell(w, d, at, long, |t| {
        let k = t / long;
        let c = f * (1.0 + (slide - 1.0) * k);
        (c * 0.62, (c * 1.6).min(12_000.0), amp * (k * std::f32::consts::PI).sin().powi(2))
    });
}

/// Толчок изнутри: мягкое тело ударило в стенку, яйцо глухо отозвалось пустотой, посыпались крошки.
fn knock(d: &mut Dice) -> Wave {
    let mut w = vec![];
    let k = d.about(1.0, 0.07);
    // тело упирается не разом: сначала плечо, потом остальное
    for (at, much) in [(0.0, 1.0), (d.within(0.045, 0.080), d.within(0.25, 0.45))] {
        burst(&mut w, d, at, 90.0, 520.0, 0.004, 0.024, 1.1 * much);
        for (f, fall, amp) in [(84.0, 0.044, 0.50), (188.0, 0.050, 0.66), (307.0, 0.040, 0.52), (468.0, 0.026, 0.30)] {
            ring(&mut w, at, f * k * d.about(1.0, 0.03), fall, amp * much, 0.90, 0.0);
        }
        // стенка толстая, наружу проходит только низ щелчка
        burst(&mut w, d, at, 500.0, 1500.0, 0.0015, 0.006, 0.22 * much);
    }
    for _ in 0..30 {
        let t = 0.006 + 0.17 * d.unit().powf(1.5);
        let (f, amp) = (d.about(3300.0, 0.40).min(9000.0), 0.34 * d.unit().powi(2) * (1.0 - 4.0 * t).max(0.15));
        burst(&mut w, d, t, f * 0.6, f * 1.8, 0.0004, 0.0016, amp);
    }
    w
}

/// Трещина бежит рывками: то сыплет щелчками, то на миг упрётся. Тихих щелчков много, громких единицы,
/// и ровного счёта в них нет, иначе вышла бы трещотка.
fn crack(d: &mut Dice, long: f32) -> Wave {
    let mut w = vec![];
    let mut t = 0.002;
    let mut much: f32 = 0.9;
    let mut rush = 1.0; // насколько резво бежит прямо сейчас
    while t < long {
        snap(&mut w, d, t, much);
        if much > 0.28 {
            // толстая стенка отдаёт глухим стуком, иначе слышна только корочка
            for (f, amp) in [(520.0, 0.17), (1080.0, 0.24), (1830.0, 0.22)] {
                let f = d.about(f, 0.22);
                ring(&mut w, t, f, 3.6 / f, amp * much, 0.95, 0.0);
            }
            burst(&mut w, d, t, 420.0, 2200.0, 0.0005, 0.004, 0.50 * much);
            rush = d.within(1.0, 1.8);
        }
        rush = (rush * d.within(0.86, 1.02)).max(0.28);
        t += (-(1.0 - d.unit()).ln() * 0.0034 / rush).clamp(0.0007, 0.026);
        much = (0.085 * (1.0 - d.unit()).powf(-0.75)).min(0.80) * (1.0 - 0.35 * t / long);
    }
    w
}

/// Осколок упал в гнездо: сперва в солому и песок, а если рядом лежит другой, то и о него.
fn land(w: &mut Wave, d: &mut Dice, at: f32, f: f32, amp: f32) {
    let big = (900.0 / f).min(1.6);
    burst(w, d, at, 130.0, 620.0, 0.003, 0.012 + 0.008 * big, 0.50 * amp * big);
    burst(w, d, at, 900.0, 5200.0, 0.0015, 0.008, 0.28 * amp);
    for _ in 0..2 + (3.0 * big) as usize {
        let t = at + d.within(0.0, 0.05);
        stalk(w, d, t, 0.16 * amp);
    }
    if d.unit() < 0.75 {
        // стукнул о соседа и ещё подпрыгнул, каждый раз ближе и тише
        let (mut t, mut gap, mut much) = (at + d.within(0.0, 0.006), d.within(0.030, 0.065), 1.0);
        for _ in 0..1 + (d.unit() * 3.0) as usize {
            let g = d.about(f, 0.05);
            shard(w, d, t, g, amp * much);
            t += gap;
            gap *= d.within(0.50, 0.70);
            much *= d.within(0.35, 0.60);
        }
    }
}

/// Скорлупа развалилась: громкий треск, стенки поехали, осколки сыплются в гнездо.
/// Крупные падают первыми, мелочь стекает по ним ещё долго.
fn fall_apart(d: &mut Dice) -> Wave {
    let mut w = vec![];
    let first = crack(d, 0.17);
    mix(&mut w, &first, 0.0, 1.35);
    burst(&mut w, d, 0.0, 180.0, 1500.0, 0.0010, 0.022, 1.0);
    for (f, fall) in [(118.0, 0.050), (214.0, 0.034)] {
        ring(&mut w, 0.0, d.about(f, 0.07), fall, 0.18, 0.75, 0.0);
    }
    for i in 0..5 {
        let (t, f) = (0.13 + 0.075 * i as f32 + d.within(0.0, 0.05), d.about(620.0, 0.22));
        let amp = d.within(0.36, 0.52) * (1.0 - 0.08 * i as f32);
        land(&mut w, d, t, f, amp);
    }
    for _ in 0..16 {
        let t = 0.12 + 0.72 * d.unit().powf(1.2);
        let (f, amp) = (d.about(1350.0, 0.26), d.within(0.16, 0.36) * (1.25 - t));
        land(&mut w, d, t, f, amp);
    }
    for _ in 0..56 {
        let t = 0.10 + 1.00 * d.unit().powf(1.15);
        let (f, amp) = (d.about(2900.0, 0.32).min(7500.0), 0.26 * d.unit().powi(2) * (1.30 - t));
        shard(&mut w, d, t, f, amp);
    }
    // крошка и песок под ней
    for _ in 0..260 {
        let t = 0.06 + 1.05 * d.unit().powf(1.2);
        ring(&mut w, t, d.about(3600.0, 0.5).min(10_000.0), 0.0012, 0.055 * d.unit().powi(3) * (1.25 - t), 1.0, d.within(0.0, 6.28));
    }
    w
}

/// Тяжёлое тело ворочается в гнезде: солома шуршит волнами, под ней изредка ломаются веточки.
fn straw(d: &mut Dice, long: f32) -> Wave {
    let mut w = vec![];
    let turn = long * d.within(0.50, 0.62);
    let wide = long * 0.17;
    let (a, b) = (long * 0.24, d.within(0.6, 0.9));
    let stir = move |t: f32| hump(t, a, wide) + b * hump(t, turn + 0.05, wide * 1.1);
    for _ in 0..(long * 300.0) as usize {
        let t = d.within(0.0, long - 0.05);
        let amp = d.within(0.03, 0.20) * stir(t + 0.02);
        if amp > 0.004 {
            stalk(&mut w, d, t, amp);
        }
    }
    // общий шорох вороха и тело, что его мнёт
    swell(&mut w, d, 0.0, long, |t| (1100.0, 5200.0, 0.075 * stir(t)));
    swell(&mut w, d, 0.0, long, |t| (110.0, 480.0, 0.20 * stir(t)));
    for _ in 0..5 + (d.unit() * 4.0) as usize {
        // веточка: два-три сухих щелчка почти разом
        let mut t = if d.unit() < 0.5 { a } else { turn } + wide * d.bell();
        let amp = d.within(0.08, 0.26);
        for _ in 0..2 + (d.unit() * 2.0) as usize {
            let f = d.about(1900.0, 0.35);
            ring(&mut w, t.clamp(0.0, long - 0.05), f, 0.0022, amp, 1.0, d.within(0.0, 6.28));
            burst(&mut w, d, t.clamp(0.0, long - 0.05), f * 0.7, f * 2.6, 0.0004, 0.0014, amp);
            t += d.within(0.004, 0.018);
        }
    }
    w
}

/// Отряхивается: шкуру бросает то влево, то вправо, и каждый раз она хлопает по бокам.
/// Начинает часто, к концу выдыхается. Вокруг летит пыль и капли.
fn shake(d: &mut Dice) -> Wave {
    let mut w = vec![];
    let mut at: f32 = 0.030;
    let many = 7;
    for i in 0..many {
        let k = i as f32 / (many - 1) as f32;
        // разгоняется за два маха, потом затихает
        let much = [0.55, 0.9, 1.0][i.min(2)] * (1.0 - 0.80 * k.powf(1.4)) * d.within(0.88, 1.0);
        let side = if i % 2 == 0 { 1.0 } else { 0.86 };
        // воздух перед хлопком
        swell(&mut w, d, at - 0.030, 0.095, |t| {
            let e = hump(t, 0.032, 0.024);
            (160.0, 500.0 + 900.0 * e * side, 0.55 * much * e)
        });
        burst(&mut w, d, at, 420.0 * side, 3300.0 * side, 0.0022, 0.013, 0.95 * much);
        burst(&mut w, d, at + 0.003, 190.0, 1100.0, 0.004, 0.020, 0.70 * much);
        ring(&mut w, at + 0.002, d.about(128.0 * side, 0.06), 0.018, 0.10 * much, 0.72, 0.0);
        // складка дошлёпывает следом
        let (late, amp) = (at + d.within(0.022, 0.036), 0.34 * much * d.within(0.6, 1.0));
        burst(&mut w, d, late, 600.0, 3800.0, 0.0015, 0.007, amp);
        for _ in 0..(26.0 * much) as usize {
            let t = at + 0.12 * d.unit();
            ring(&mut w, t, d.about(3700.0, 0.42).min(9500.0), d.within(0.0008, 0.0018), 0.10 * much * d.unit().powi(2), 1.0, d.within(0.0, 6.28));
        }
        at += 1.0 / (9.0 - 2.0 * k) * d.within(0.96, 1.04);
    }
    w
}

pub fn all() -> Vec<Sound> {
    let mut out = vec![];
    let mut add = |name: &str, takes: u64, want: f32, f: &dyn Fn(&mut Dice, usize) -> Wave| {
        for i in 0..takes {
            let mut d = Dice::new(900_000 + name.bytes().fold(7u64, |a, b| a * 31 + b as u64) * 16 + i);
            out.push(Sound::one(format!("{name}_{i}"), finish(f(&mut d, i as usize), want)));
        }
    };
    add("shell_knock", 3, 0.110, &|d, _| knock(d));
    add("shell_crack", 4, 0.150, &|d, i| crack(d, [0.14, 0.21, 0.29, 0.37][i]));
    add("shell_burst", 2, 0.190, &|d, _| fall_apart(d));
    add("straw", 3, 0.070, &|d, i| straw(d, [0.55, 0.70, 0.88][i]));
    add("shake", 2, 0.130, &|d, _| shake(d));
    out
}
