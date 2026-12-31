use creature::glam::Vec3;
use godot::classes::RenderingServer;
use godot::prelude::*;
use world::critters::{Beast, Critters, Scene};

/// Мелкая живность: Godot говорит, кто рядом и что за погода, обратно получает звуки и вопросы о твёрдом.
/// Копии уходят прямо в видеокарту: по одной MultiMesh на вид.
#[derive(GodotClass)]
#[class(base = RefCounted)]
struct Swarm {
    life: Critters,
    to: Vec<Rid>,
}

fn v(p: Vector3) -> Vec3 {
    Vec3::new(p.x, p.y, p.z)
}

fn g(p: Vec3) -> Vector3 {
    Vector3::new(p.x, p.y, p.z)
}

#[godot_api]
impl IRefCounted for Swarm {
    fn init(_: Base<RefCounted>) -> Self {
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |t| t.subsec_nanos());
        Self { life: Critters::new(seed), to: vec![] }
    }
}

#[godot_api]
impl Swarm {
    /// Одна и та же жизнь каждый раз: для проверок и съёмки.
    #[func]
    fn sow(&mut self, seed: i64) {
        self.life = Critters::new(seed as u32);
    }

    /// Сколько копий каждого вида бывает разом.
    #[func]
    fn sizes(&self) -> PackedInt32Array {
        self.life.herds.iter().map(|h| (h.look.len() / world::critters::EACH) as i32).collect()
    }

    /// Куда слать копии: MultiMesh каждого вида по порядку.
    #[func]
    fn feed(&mut self, to: Array<Rid>) {
        self.to = to.iter_shared().collect();
    }

    /// `beasts`: по два вектора на зверя: место, потом (рост, скорость, 0). `noise`: (x, y, z, сколько метров слышно).
    #[func]
    fn step(&mut self, dt: f32, eye: Vector3, look: Vector3, beasts: PackedVector3Array, noise: PackedVector4Array, sky: Vector3) {
        let beasts: Vec<Beast> = beasts.as_slice().chunks_exact(2).map(|b| Beast { at: v(b[0]), high: b[1].x, pace: b[1].y }).collect();
        let noise: Vec<(Vec3, f32)> = noise.as_slice().iter().map(|n| (Vec3::new(n.x, n.y, n.z), n.w)).collect();
        let was: Vec<usize> = self.life.herds.iter().map(|h| h.count).collect();
        self.life.step(dt, &Scene { eye: v(eye), look: v(look), beasts: &beasts, noise: &noise, dark: sky.x, rain: sky.y, share: sky.z });
        let mut rs = RenderingServer::singleton();
        for ((h, rid), was) in self.life.herds.iter().zip(&self.to).zip(was) {
            // кого нет и не было, того и не шлём
            if h.count + was > 0 {
                rs.multimesh_set_buffer(*rid, &PackedFloat32Array::from(h.look.as_slice()));
            }
            if h.count != was {
                rs.multimesh_set_visible_instances(*rid, h.count as i32);
            }
        }
    }

    /// Что стало слышно за шаг: (x, y, z, вид + сила * 0.99). Виды по порядку Say.
    #[func]
    fn said(&self) -> PackedVector4Array {
        self.life.said.iter().map(|(what, at, power)| Vector4::new(at.x, at.y, at.z, *what as i32 as f32 + power.clamp(0.0, 1.0) * 0.99)).collect()
    }

    /// Где хотят сесть: (x, y, z, кто).
    #[func]
    fn asks(&self) -> PackedVector4Array {
        self.life.asks.iter().map(|a| Vector4::new(a.at.x, a.at.y, a.at.z, a.who as f32)).collect()
    }

    #[func]
    fn answer(&mut self, who: i64, y: f32, good: bool) {
        self.life.answer(who as usize, y, good);
    }

    /// Где кто: (x, y, z, вид), а у сидящих и вылезших вид с минусом минус один.
    #[func]
    fn census(&self) -> PackedVector4Array {
        self.life.census().into_iter().map(|(k, at, on)| Vector4::new(at.x, at.y, at.z, if on { -(k as i32 as f32) - 1.0 } else { k as i32 as f32 })).collect()
    }

    /// Ближайшая к точке птица этого вида, кто сейчас подаст голос.
    #[func]
    fn singer(&self, near: Vector3, kind: i64) -> Vector3 {
        let all = self.life.census();
        all.iter().filter(|c| c.0 as i64 == kind).map(|c| c.1).min_by(|a, b| a.distance(v(near)).total_cmp(&b.distance(v(near)))).map_or(Vector3::INF, g)
    }
}
