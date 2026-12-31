//! Где чьи гнёзда: cargo run --release -p life --example homes
fn main() {
    for n in life::nests() {
        println!("вид {} ({:.0}, {:.0}) от начала {:.0} м", n.kind, n.at.x, n.at.z, n.at.length());
    }
}
