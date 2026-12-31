use creature::glam::Vec3;
use godot::classes::mesh::ArrayType;
use godot::prelude::*;
use world::land::{self, Kind};
use world::{map, plants};

fn arrays(pos: &[Vec3], normal: &[Vec3], uv: Option<Vec<Vector2>>, index: &[u32]) -> VarArray {
    let v = |p: &Vec3| Vector3::new(p.x, p.y, p.z);
    let mut a = VarArray::new();
    a.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
    a.set(ArrayType::VERTEX.ord() as usize, &pos.iter().map(v).collect::<PackedVector3Array>().to_variant());
    a.set(ArrayType::NORMAL.ord() as usize, &normal.iter().map(v).collect::<PackedVector3Array>().to_variant());
    if let Some(uv) = uv {
        a.set(ArrayType::TEX_UV.ord() as usize, &uv.into_iter().collect::<PackedVector2Array>().to_variant());
    }
    a.set(ArrayType::INDEX.ord() as usize, &index.iter().map(|i| *i as i32).collect::<PackedInt32Array>().to_variant());
    a
}

fn kind(i: i64) -> Kind {
    [Kind::Meadow, Kind::Sedge, Kind::Flower, Kind::Fern, Kind::Tree, Kind::TreeFern][i.clamp(0, 5) as usize]
}

/// Земля, камни и растения массивами для Godot.
#[derive(GodotClass)]
#[class(no_init, base = Object)]
struct Land;

#[godot_api]
impl Land {
    #[func]
    fn rock(seed: i64, size: Vector3, detail: i64) -> VarArray {
        let r = world::rock(seed as u32, Vec3::new(size.x, size.y, size.z), false, detail.clamp(4, 200) as usize);
        arrays(&r.pos, &r.normal, None, &r.index)
    }

    /// Камни: место, размер, поворот, зерно.
    #[func]
    fn stones() -> VarArray {
        land::stones()
            .into_iter()
            .map(|(p, s, turn, seed)| {
                varray![Vector3::new(p.x, p.y, p.z), Vector3::new(s.x, s.y, s.z), turn, seed as i64].to_variant()
            })
            .collect()
    }

    /// Твёрдые куски стволов: низ, верх, толщина, по 7 чисел.
    #[func]
    fn trunks() -> PackedFloat32Array {
        land::trunks().into_iter().flat_map(|(a, b, r)| [a.x, a.y, a.z, b.x, b.y, b.z, r]).collect()
    }

    #[func]
    fn terrain(n: i64) -> VarArray {
        let t = land::terrain(n.clamp(16, 600) as usize);
        arrays(&t.pos, &t.normal, Some(t.kind.iter().map(|k| Vector2::new(k.x, k.y)).collect()), &t.index)
    }

    #[func]
    fn place(i: i64) -> Vector3 {
        let p = land::PLACES[i.clamp(0, 3) as usize];
        Vector3::new(p.x, land::height(p), p.y)
    }

    #[func]
    fn height(x: f32, z: f32) -> f32 {
        land::height(creature::glam::Vec2::new(x, z))
    }

    /// То же, но быстро и на глаз, с ошибкой в сантиметр: для диких зверей.
    #[func]
    fn about(x: f32, z: f32) -> f32 {
        land::about(creature::glam::Vec2::new(x, z))
    }

    /// Сколько метров до края мира: внутри плюс.
    #[func]
    fn edge(x: f32, z: f32) -> f32 {
        land::edge(creature::glam::Vec2::new(x, z))
    }

    /// Густота травы: 0 голый песок, 1 луг.
    #[func]
    fn grass(x: f32, z: f32) -> f32 {
        land::grass(creature::glam::Vec2::new(x, z))
    }

    /// Места на карте: имя -> [середина на земле, радиус]. Кроме мест тут «дерево», «арка», «низ водопада» и «край водопада».
    #[func]
    fn sites() -> VarDictionary {
        let at = |p: creature::glam::Vec2| Vector3::new(p.x, land::height(p), p.y);
        let mut d = VarDictionary::new();
        for s in &map::SITES {
            d.set(s.name, &varray![at(s.at), s.round]);
        }
        for (name, p) in [("дерево", map::GIANT), ("арка", map::ARCH), ("низ водопада", map::FALL_FOOT), ("край водопада", map::FALL_LIP)] {
            d.set(name, &varray![at(p), 0.0]);
        }
        d
    }

    /// Середина мира (x, z) и докуда по нему можно ходить (y).
    #[func]
    fn bounds() -> Vector3 {
        Vector3::new(map::MIDDLE.x, map::REACH, map::MIDDLE.y)
    }

    #[func]
    fn water() -> f32 {
        land::WATER
    }

    /// Сетка одного растения: 0 трава, 1 осока, 2 цветок, 3 папоротник, 4 пальма, 5 древовидный папоротник.
    #[func]
    fn plant_mesh(i: i64, rough: bool) -> VarArray {
        let l = match kind(i) {
            Kind::Meadow => plants::meadow(rough),
            Kind::Sedge => plants::sedge(rough),
            Kind::Flower => plants::flower(rough),
            Kind::Fern => plants::fern(rough),
            Kind::Tree => plants::tree(rough),
            Kind::TreeFern => plants::tree_fern(rough),
        };
        arrays(&l.pos, &l.normal, Some(l.uv.iter().map(|u| Vector2::new(u[0], u[1])).collect()), &l.index)
    }

    /// Посадка для MultiMesh: 12 чисел места и 4 своих на каждую копию.
    #[func]
    fn plant(i: i64) -> PackedFloat32Array {
        land::plant(kind(i))
            .iter()
            .flat_map(|p| {
                let (s, c) = p.turn.sin_cos();
                let k = p.size;
                [c * k, 0.0, s * k, p.at.x, 0.0, k, 0.0, p.at.y, -s * k, 0.0, c * k, p.at.z, p.seed, k, 0.0, 0.0]
            })
            .collect()
    }
}
