//! Дневник одного зверя: `cargo run --profile quick --example spy -p life номер час секунд [шаг]`
use life::*;
fn main() {
    let a = |i: usize, d: f32| std::env::args().nth(i).and_then(|a| a.parse().ok()).unwrap_or(d);
    let (id, from, long, every) = (a(1, 0.0) as u8, a(2, 10.0), a(3, 60.0), a(4, 1.0));
    let mut w = Wild::new(1);
    let folk = [Folk::default(); PLAYERS];
    let start = (from - 10.0) * 50.0;
    let mut t = 0.0;
    while t < start + long {
        w.step(0.05, &folk, 10.0 + t / 50.0, 0.0);
        t += 0.05;
        if t > start && (t / every) as i32 != ((t - 0.05) / every) as i32 {
            println!("{t:6.1} {}", w.spy(id));
        }
    }
}
