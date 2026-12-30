//! Мастерская: глина, дерево и кисть. Звуки тихие и короткие, их слышно сотни раз за вечер.
use crate::Sound;
use crate::kit::*;
use std::f32::consts::PI;

/// Деревянная пластинка, как у калимбы или маримбы: нота, октавы над ней и стук.
fn bar(w: &mut Wave, d: &mut Dice, at: f32, f: f32, fall: f32, amp: f32) {
    for (k, long, much) in [(1.0, 1.0, 1.0), (3.93, 0.30, 0.20), (9.2, 0.10, 0.07)] {
        if f * k < 12_000.0 {
            ring(w, at, f * k, fall * long, amp * much, 1.0, 0.0);
        }
    }
    burst(w, d, at, 500.0, 3200.0, 0.0010, 0.005, amp * 0.22);
}

/// Мягкая глина: влажный шум, который то прилипает, то срывается.
fn clay(w: &mut Wave, d: &mut Dice, at: f32, long: f32, from: f32, to: f32, amp: f32) {
    let beat = d.within(38.0, 52.0);
    let lag = d.within(0.0, 6.28);
    swell(w, d, at, long, |t| {
        let k = t / long;
        let c = from * (to / from).powf(k);
        let stick = 0.62 + 0.38 * (lag + t * beat * (1.0 + 0.5 * k) * 6.28).sin();
        (c * 0.45, c * 1.7, amp * (k * PI).sin().powf(1.3) * stick)
    });
}

/// Навёл мышь: едва слышное касание ногтем.
fn hover(d: &mut Dice) -> Wave {
    let mut w = vec![];
    ring(&mut w, 0.0, d.about(1650.0, 0.05), 0.0045, 0.8, 1.0, 0.0);
    ring(&mut w, 0.0, d.about(2900.0, 0.05), 0.0025, 0.3, 1.0, 0.0);
    burst(&mut w, d, 0.0, 900.0, 4000.0, 0.001, 0.002, 0.2);
    w
}

/// Нажал: стук по дощечке.
fn tap(d: &mut Dice) -> Wave {
    let mut w = vec![];
    for (f, fall, amp) in [(430.0, 0.022, 1.0), (1010.0, 0.012, 0.42), (1870.0, 0.007, 0.2)] {
        ring(&mut w, 0.0, d.about(f, 0.04), fall, amp, 0.98, 0.0);
    }
    burst(&mut w, d, 0.0, 300.0, 3000.0, 0.0010, 0.005, 0.5);
    w
}

/// Взял часть: она отлипла с тихим чмоком и пошла вверх.
fn take(d: &mut Dice) -> Wave {
    let mut w = vec![];
    clay(&mut w, d, 0.0, 0.055, 420.0, 900.0, 0.5);
    let f = d.about(330.0, 0.08);
    let from = len(0.028);
    let mut p = 0.0f32;
    let mut s = vec![0.0; len(0.13)];
    for (i, x) in s.iter_mut().enumerate() {
        let t = i as f32 / RATE;
        p += 2.0 * PI * f * (1.0 + 1.25 * smooth(0.0, 0.07, t)) / RATE;
        *x = p.sin() * smooth(0.0, 0.006, t) * (-t / 0.028).exp();
    }
    s.splice(0..0, std::iter::repeat_n(0.0, from));
    mix(&mut w, &s, 0.0, 0.8);
    w
}

/// Прилепил: глина чавкнула, и отозвалась нота. Ноты в разных звуках складываются в лад.
fn stick(d: &mut Dice, note: f32) -> Wave {
    let mut w = vec![];
    clay(&mut w, d, 0.0, 0.10, 1000.0, 330.0, 1.1);
    burst(&mut w, d, 0.0, 90.0, 500.0, 0.004, 0.022, 0.9);
    ring(&mut w, 0.0, 132.0, 0.030, 0.55, 0.75, 0.0);
    bar(&mut w, d, 0.045, note, 0.17, 0.42);
    w
}

/// Оторвал часть от тела: то же задом наперёд, с хлопком в конце.
fn pluck(d: &mut Dice) -> Wave {
    let mut w = vec![];
    clay(&mut w, d, 0.0, 0.085, 360.0, 1150.0, 0.8);
    ring(&mut w, 0.074, d.about(520.0, 0.08), 0.016, 0.8, 1.55, 0.0);
    burst(&mut w, d, 0.074, 500.0, 2800.0, 0.0012, 0.007, 0.5);
    w
}

/// Выбросил: комочек рассыпался.
fn toss(d: &mut Dice) -> Wave {
    let mut w = vec![];
    swell(&mut w, d, 0.0, 0.26, |t| (260.0, 2400.0 * (-t * 7.0).exp() + 420.0, 0.75 * smooth(0.0, 0.018, t) * (-t / 0.065).exp()));
    ring(&mut w, 0.0, d.about(300.0, 0.06), 0.045, 0.4, 0.45, 0.0);
    for _ in 0..26 {
        let t = 0.03 + 0.20 * d.unit();
        ring(&mut w, t, d.about(1500.0, 0.45), 0.0025, 0.16 * d.unit().powi(2) * (1.0 - t * 3.0), 1.0, d.within(0.0, 6.28));
    }
    w
}

/// Тянет тело: глина поскрипывает под пальцами.
fn pull(d: &mut Dice) -> Wave {
    let mut w = vec![];
    let (a, b) = (d.about(420.0, 0.22), d.about(560.0, 0.22));
    clay(&mut w, d, 0.0, 0.13, a, b, 1.0);
    for _ in 0..9 {
        let t = 0.015 + 0.10 * d.unit();
        bubble(&mut w, t, d.about(0.0042, 0.3), 0.08 * d.unit(), 0.05);
    }
    w
}

/// Повернул на щелчок: зубчик.
fn notch(d: &mut Dice) -> Wave {
    let mut w = vec![];
    ring(&mut w, 0.0, d.about(1240.0, 0.03), 0.006, 0.9, 1.0, 0.0);
    ring(&mut w, 0.0, d.about(2150.0, 0.03), 0.003, 0.4, 1.0, 0.0);
    burst(&mut w, d, 0.0, 700.0, 3500.0, 0.0008, 0.002, 0.4);
    w
}

/// Мазок кистью.
fn brush(d: &mut Dice) -> Wave {
    let mut w = vec![];
    let long = d.within(0.17, 0.23);
    let top = d.about(3100.0, 0.12);
    swell(&mut w, d, 0.0, long, |t| {
        let k = t / long;
        (top * (0.42 + 0.25 * k), top * (1.0 + 0.7 * k), 0.8 * smooth(0.0, 0.22, k) * (1.0 - k).powf(0.8) * (1.0 + 0.35 * (t * 430.0).sin()))
    });
    w
}

/// Случайный зверь: горсть костяшек.
fn rattle(d: &mut Dice) -> Wave {
    let mut w = vec![];
    let mut t = 0.0;
    for i in 0..8 {
        let much = 0.5 + 0.5 * d.unit();
        for (f, fall, amp) in [(980.0, 0.011, 1.0), (2260.0, 0.006, 0.45)] {
            ring(&mut w, t, d.about(f, 0.14), fall, amp * much, 1.0, 0.0);
        }
        burst(&mut w, d, t, 900.0, 5000.0, 0.0006, 0.003, 0.4 * much);
        t += d.within(0.024, 0.045) + 0.010 * i as f32;
    }
    w
}

/// Дуновение: сменилось место, стол или берег. `up`: выходим на волю.
fn breath(d: &mut Dice, up: bool) -> Wave {
    let mut w = vec![];
    swell(&mut w, d, 0.0, 0.62, |t| {
        let k = if up { t / 0.62 } else { 1.0 - t / 0.62 };
        let c = 380.0 + 1700.0 * k * k;
        (c * 0.45, c * 1.5, 0.6 * hump(t, 0.27, 0.15))
    });
    let notes: [f32; 2] = if up { [293.66, 440.0] } else { [440.0, 293.66] };
    bar(&mut w, d, 0.02, notes[0], 0.22, 0.30);
    bar(&mut w, d, 0.15, notes[1], 0.30, 0.34);
    w
}

fn tune(d: &mut Dice, notes: &[f32], gap: f32, fall: f32) -> Wave {
    let mut w = vec![];
    for (i, f) in notes.iter().enumerate() {
        let at = i as f32 * gap + d.within(0.0, 0.006);
        bar(&mut w, d, at, *f, fall, 0.8);
    }
    w
}

/// Ре, ми, фа-диез, ля, си: в этом ладу любые две ноты дружат.
pub const NOTES: [f32; 5] = [293.66, 329.63, 369.99, 440.0, 493.88];

pub fn all() -> Vec<Sound> {
    let mut out = vec![];
    let mut add = |name: &str, takes: u64, want: f32, f: &dyn Fn(&mut Dice, usize) -> Wave| {
        for i in 0..takes {
            let mut d = Dice::new(500_000 + name.bytes().fold(7u64, |a, b| a * 31 + b as u64) * 16 + i);
            out.push(Sound::one(if takes > 1 { format!("{name}_{i}") } else { name.into() }, finish(f(&mut d, i as usize), want)));
        }
    };
    add("ui_hover", 3, 0.022, &|d, _| hover(d));
    add("ui_tap", 3, 0.075, &|d, _| tap(d));
    add("clay_take", 3, 0.080, &|d, _| take(d));
    add("clay_stick", 5, 0.110, &|d, i| stick(d, NOTES[i]));
    add("clay_pluck", 3, 0.085, &|d, _| pluck(d));
    add("clay_toss", 3, 0.080, &|d, _| toss(d));
    add("clay_pull", 6, 0.055, &|d, _| pull(d));
    add("ui_notch", 3, 0.045, &|d, _| notch(d));
    add("brush", 3, 0.060, &|d, _| brush(d));
    add("rattle", 2, 0.090, &|d, _| rattle(d));
    add("undo", 1, 0.075, &|d, _| tune(d, &[440.0, 329.63], 0.075, 0.10));
    add("redo", 1, 0.075, &|d, _| tune(d, &[329.63, 440.0], 0.075, 0.10));
    add("go_out", 1, 0.090, &|d, _| breath(d, true));
    add("go_home", 1, 0.090, &|d, _| breath(d, false));
    add("friend_in", 1, 0.100, &|d, _| tune(d, &[293.66, 440.0, 587.33], 0.13, 0.34));
    add("friend_out", 1, 0.085, &|d, _| tune(d, &[440.0, 293.66], 0.16, 0.34));
    out
}
