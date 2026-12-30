use godot::classes::mesh::ArrayType;
use godot::prelude::*;

#[derive(GodotClass)]
#[class(no_init, base = Object)]
struct Rocks;

#[godot_api]
impl Rocks {
    /// Массивы сетки для ArrayMesh.
    #[func]
    fn build(seed: i64, size: Vector3, stand: bool, detail: i64) -> VarArray {
        let size = creature::glam::Vec3::new(size.x, size.y, size.z);
        let r = world::rock(seed as u32, size, stand, detail.clamp(4, 200) as usize);
        let v = |p: &creature::glam::Vec3| Vector3::new(p.x, p.y, p.z);
        let mut a = VarArray::new();
        a.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
        a.set(ArrayType::VERTEX.ord() as usize, &r.pos.iter().map(v).collect::<PackedVector3Array>().to_variant());
        a.set(ArrayType::NORMAL.ord() as usize, &r.normal.iter().map(v).collect::<PackedVector3Array>().to_variant());
        a.set(ArrayType::INDEX.ord() as usize, &r.index.iter().map(|i| *i as i32).collect::<PackedInt32Array>().to_variant());
        a
    }
}
