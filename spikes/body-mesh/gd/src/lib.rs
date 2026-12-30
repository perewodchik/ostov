//! Мост в Godot для пробника: отдаёт готовую сетку и скелет.
use body_core::{glam::Vec3, *};
use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::{ArrayMesh, Skeleton3D, Skin};
use godot::prelude::*;

struct Ext;
#[gdextension]
unsafe impl ExtensionLibrary for Ext {}

fn v(p: Vec3) -> Vector3 {
    Vector3::new(p.x, p.y, p.z)
}

#[derive(GodotClass)]
#[class(init, base = Skeleton3D)]
struct BodySpike {
    base: Base<Skeleton3D>,
}

#[godot_api]
impl BodySpike {
    /// Строит кости в себе и возвращает сетку с весами.
    #[func]
    fn build(&mut self, voxel: f32) -> Gd<ArrayMesh> {
        let bones = build_bones(&sample());
        let m = mesh(&bones, voxel);
        for (i, b) in bones.iter().enumerate() {
            let origin = if b.parent >= 0 { b.a - bones[b.parent as usize].a } else { b.a };
            let mut sk = self.base_mut();
            sk.add_bone(&format!("b{i}"));
            sk.set_bone_parent(i as i32, b.parent);
            sk.set_bone_rest(i as i32, Transform3D::new(Basis::IDENTITY, v(origin)));
        }
        self.base_mut().reset_bone_poses();
        let pos: PackedVector3Array = m.pos.iter().map(|p| v(*p)).collect();
        let nrm: PackedVector3Array = m.nrm.iter().map(|p| v(*p)).collect();
        let idx: PackedInt32Array = m.idx.iter().map(|i| *i as i32).collect();
        let bi: PackedInt32Array = m.bones.iter().flatten().map(|i| *i as i32).collect();
        let bw: PackedFloat32Array = m.weights.iter().flatten().copied().collect();
        let mut arr = VarArray::new();
        arr.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
        arr.set(ArrayType::VERTEX.ord() as usize, &pos.to_variant());
        arr.set(ArrayType::NORMAL.ord() as usize, &nrm.to_variant());
        arr.set(ArrayType::INDEX.ord() as usize, &idx.to_variant());
        arr.set(ArrayType::BONES.ord() as usize, &bi.to_variant());
        arr.set(ArrayType::WEIGHTS.ord() as usize, &bw.to_variant());
        let mut mesh = ArrayMesh::new_gd();
        mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arr);
        mesh
    }

    #[func]
    fn genome_bytes() -> PackedByteArray {
        PackedByteArray::from(to_bytes(&sample()).as_slice())
    }

    /// Сколько вершин получится по присланному описанию; -1, если оно негодное.
    #[func]
    fn vertices_from(bytes: PackedByteArray) -> i64 {
        match from_bytes(bytes.as_slice()) {
            Some(g) => mesh(&build_bones(&g), 0.025).pos.len() as i64,
            None => -1,
        }
    }

    #[func]
    fn make_skin(&mut self) -> Gd<Skin> {
        self.base_mut().create_skin_from_rest_transforms().expect("skin")
    }
}
