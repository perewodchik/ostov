//! Почему звери идут: `cargo run --profile quick --example why -p life номер вида`
use life::*;
use std::collections::BTreeMap;
fn main() {
    let k: u8 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(0);
    let mut w = Wild::new(1);
    let folk = [Folk::default(); PLAYERS];
    let mut n: BTreeMap<String, u32> = BTreeMap::new();
    for i in 0..24000 {
        let t = i as f32 * 0.05;
        w.step(0.05, &folk, 10.0 + t / 50.0, 0.0);
        if i % 20 == 0 {
            for b in w.shot(None).beasts.iter().filter(|b| b.kind == k) {
                let s = w.spy(b.id);
                let mut p = s.split(" | ");
                let task = p.nth(1).unwrap_or("").split(['(', ' ']).next().unwrap().to_string();
                let mode = p.next().unwrap_or("").split(' ').nth(1).unwrap_or("").to_string();
                *n.entry(format!("{:?} / {task} / {mode} / {}", b.act, s.split("хочет ").nth(1).unwrap().split(' ').next().unwrap())).or_default() += 1;
            }
        }
    }
    let all: u32 = n.values().sum();
    let mut v: Vec<_> = n.into_iter().collect();
    v.sort_by_key(|a| std::cmp::Reverse(a.1));
    for (s, c) in v.iter().take(22) {
        println!("{:5.1} % {s}", *c as f32 / all as f32 * 100.0);
    }
}
