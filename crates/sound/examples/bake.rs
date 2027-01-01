//! Складывает звуки в папку: `cargo run --release -p sound --example bake -- game/sounds`.
use sound::kit::{RATE, Wave, loud, peak};
use std::{fs, io::Write, path::Path};

fn wav(path: &Path, sides: &[Wave]) {
    let n = sides[0].len();
    let ch = sides.len() as u32;
    let bytes = n as u32 * ch * 2;
    let rate = RATE as u32;
    let mut o = Vec::with_capacity(44 + bytes as usize);
    o.extend(b"RIFF");
    o.extend((36 + bytes).to_le_bytes());
    o.extend(b"WAVEfmt ");
    o.extend(16u32.to_le_bytes());
    o.extend(1u16.to_le_bytes());
    o.extend((ch as u16).to_le_bytes());
    o.extend(rate.to_le_bytes());
    o.extend((rate * ch * 2).to_le_bytes());
    o.extend((ch as u16 * 2).to_le_bytes());
    o.extend(16u16.to_le_bytes());
    o.extend(b"data");
    o.extend(bytes.to_le_bytes());
    for i in 0..n {
        for s in sides {
            o.extend(((s[i] * 32767.0).round().clamp(-32767.0, 32767.0) as i16).to_le_bytes());
        }
    }
    fs::File::create(path).unwrap().write_all(&o).unwrap();
}

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = args.next().expect("куда складывать");
    let dir = Path::new(&dir);
    fs::create_dir_all(dir).unwrap();
    for s in sound::all() {
        let p = dir.join(format!("{}{}.wav", s.name, if s.ring { "_ring" } else { "" }));
        wav(&p, &s.sides);
        println!("{:14} {:6.2} с  громкость {:.3}  пик {:.2}", s.name, s.sides[0].len() as f32 / RATE, loud(&s.sides[0]), peak(&s.sides[0]));
    }
}
