//! Кладёт нелепых зверей в /tmp/zver0..5: их показывает робот, who=b0..b5.
fn main() {
    for (i, g) in creature::zoo::freaks().iter().enumerate() {
        std::fs::write(format!("/tmp/zver{i}"), g.to_bytes()).unwrap();
    }
}
