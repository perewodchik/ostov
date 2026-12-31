//! Складывает точки сразу в тот вид, в каком их ждёт видеокарта. Делается в рабочем потоке:
//! главному остаётся отдать готовый кусок, и кадр от этого не дёргается.
use creature::glam::Vec3;
use creature::rig::Bind;

/// Больше точек в куске не бывает: тогда номера помещаются в два байта, а кусок уходит за пару миллисекунд.
pub const MOST: usize = 65_000;

const VERTEX: u64 = 1;
const NORMAL: u64 = 1 << 1;
const TANGENT: u64 = 1 << 2;
const COLOR: u64 = 1 << 3;
const UV: u64 = 1 << 4;
const UV2: u64 = 1 << 5;
const BONES: u64 = 1 << 10;
const WEIGHTS: u64 = 1 << 11;
const INDEX: u64 = 1 << 12;
const HALF4: u64 = 3;
const FLOAT4: u64 = 7;
const VERSION: u64 = 1 << 35;

const fn custom(slot: u64, kind: u64) -> u64 {
    1 << (6 + slot) | kind << (13 + 3 * slot)
}

const BASE: u64 = VERSION | VERTEX | NORMAL | TANGENT | COLOR | BONES | WEIGHTS | INDEX;
pub const SKIN: u64 = BASE | custom(0, FLOAT4) | custom(1, HALF4) | custom(2, HALF4);
pub const HARD: u64 = BASE | UV | UV2;
pub const FUR: u64 = BASE | custom(0, HALF4) | custom(1, HALF4) | custom(2, HALF4);

/// Земля: без костей и касательных.
pub const SOIL: u64 = VERSION | VERTEX | NORMAL | COLOR | UV | UV2 | INDEX;

/// Кусок земли в виде для видеокарты.
pub fn soil(t: &world::land::Terrain) -> Surface {
    let (lo, hi) = t.pos.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
    let mut s = Surface { format: SOIL, count: t.pos.len(), lo, hi, ..Default::default() };
    s.vertex.reserve(t.pos.len() * 16);
    s.attribute.reserve(t.pos.len() * 20);
    for p in &t.pos {
        p.to_array().iter().for_each(|v| s.vertex.extend(v.to_le_bytes()));
    }
    for n in &t.normal {
        oct(*n).iter().for_each(|v| s.vertex.extend(v.to_le_bytes()));
    }
    for i in 0..t.pos.len() {
        s.attribute.extend(t.cover[i].map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8));
        [t.kind[i].x, t.kind[i].y, t.way[i].x, t.way[i].y].iter().for_each(|v| s.attribute.extend(v.to_le_bytes()));
    }
    s.index = t.index.iter().flat_map(|i| (*i as u16).to_le_bytes()).collect();
    s
}

/// Готовый кусок сетки.
#[derive(Default)]
pub struct Surface {
    pub format: u64,
    pub count: usize,
    pub vertex: Vec<u8>,
    pub attribute: Vec<u8>,
    pub skin: Vec<u8>,
    pub index: Vec<u8>,
    pub lo: Vec3,
    pub hi: Vec3,
}

fn unorm(v: f32) -> u16 {
    (v.clamp(0.0, 1.0) * 65535.0) as u16
}

/// Направление двумя числами: шар развёрнут в квадрат.
fn oct(v: Vec3) -> [u16; 2] {
    let v = v / (v.x.abs() + v.y.abs() + v.z.abs()).max(1e-9);
    let s = |a: f32| if a >= 0.0 { 1.0 } else { -1.0 };
    let (x, y) = if v.z >= 0.0 { (v.x, v.y) } else { ((1.0 - v.y.abs()) * s(v.x), (1.0 - v.x.abs()) * s(v.y)) };
    [unorm(x * 0.5 + 0.5), unorm(y * 0.5 + 0.5)]
}

fn half(v: f32) -> u16 {
    let b = v.to_bits();
    let sign = (b >> 16 & 0x8000) as u16;
    let e = (b >> 23 & 0xff) as i32 - 112;
    if e <= 0 { sign } else if e >= 31 { sign | 0x7bff } else { sign | (((e as u32) << 10) + ((b >> 13) & 0x3ff) + (b >> 12 & 1)) as u16 }
}

pub struct Packer {
    s: Surface,
    normals: Vec<u8>,
}

impl Packer {
    pub fn new(format: u64, count: usize, lo: Vec3, hi: Vec3) -> Packer {
        Packer { s: Surface { format, lo, hi: hi.max(lo + 1e-4), vertex: Vec::with_capacity(count * 20), attribute: Vec::with_capacity(count * 40), skin: Vec::with_capacity(count * 16), ..Default::default() }, normals: Vec::with_capacity(count * 8) }
    }

    pub fn point(&mut self, p: Vec3, n: Vec3, b: &Bind) {
        let s = &mut self.s;
        s.count += 1;
        let push = |out: &mut Vec<u8>, v: &[u16]| v.iter().for_each(|k| out.extend(k.to_le_bytes()));
        p.to_array().iter().for_each(|v| s.vertex.extend(v.to_le_bytes()));
        push(&mut self.normals, &oct(n));
        // касательная никому не нужна, но место под неё движок ждёт
        push(&mut self.normals, &[32767, 49151]);
        push(&mut s.skin, &b.bone.map(|k| k as u16));
        push(&mut s.skin, &b.share.map(unorm));
    }

    pub fn color(&mut self, c: [f32; 4]) {
        self.s.attribute.extend(c.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8));
    }

    pub fn float(&mut self, v: &[f32]) {
        v.iter().for_each(|v| self.s.attribute.extend(v.to_le_bytes()));
    }

    pub fn half(&mut self, v: &[f32]) {
        v.iter().for_each(|v| self.s.attribute.extend(half(*v).to_le_bytes()));
    }

    pub fn tri(&mut self, t: [u16; 3]) {
        t.iter().for_each(|v| self.s.index.extend(v.to_le_bytes()));
    }

    pub fn done(mut self) -> Surface {
        self.s.vertex.append(&mut self.normals);
        self.s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halves_match_the_standard() {
        for (v, h) in [(0.0, 0u16), (1.0, 0x3c00), (-2.0, 0xc000), (0.5, 0x3800), (0.1, 0x2e66), (1000.0, 0x63d0), (0.99997, 0x3c00)] {
            assert_eq!(half(v), h, "{v}");
        }
    }
}
