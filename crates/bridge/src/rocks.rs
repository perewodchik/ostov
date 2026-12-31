use creature::glam::Vec3;
use godot::classes::mesh::ArrayType;
use godot::prelude::*;
use world::land::{self, Kind};
use world::{flora, landmarks, map, plants};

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
    land::KINDS[(i.max(0) as usize).min(land::KINDS.len() - 1)]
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

    /// Все твёрдые куски стволов в мире: низ, верх, толщина, по 7 чисел.
    #[func]
    fn trunks() -> PackedFloat32Array {
        [Kind::Tree, Kind::TreeFern].into_iter().flat_map(|k| land::trunks(k, &land::plant(k))).flat_map(|(a, b, r)| [a.x, a.y, a.z, b.x, b.y, b.z, r]).collect()
    }

    /// То же у леса, мангров и поваленных стволов.
    #[func]
    fn wood() -> PackedFloat32Array {
        [Kind::Kapok, Kind::Slim, Kind::Gnarl, Kind::Log, Kind::Mangrove].into_iter().flat_map(|k| capsules(land::trunks(k, &land::plant(k))).to_vec()).collect()
    }

    /// Дерево-великан, начало сетки у его подошвы. Подробность как у растений.
    #[func]
    fn giant(level: i64) -> VarArray {
        grown(&flora::giant(level.clamp(0, 2) as usize))
    }

    /// Твёрдое у великана, в осях мира, по 7 чисел.
    #[func]
    fn giant_solid() -> PackedFloat32Array {
        capsules(flora::giant_solid())
    }

    /// Плодовые кусты: по 16 чисел, как у копии растения. Номер куста это его место в списке, он у всех один.
    #[func]
    fn bushes() -> PackedFloat32Array {
        flora::woods().of(Kind::Berry).flat_map(|p| placed(p, 0.0)).collect()
    }

    /// Где на кусте висят плоды, в его осях, от нижних к верхним.
    #[func]
    fn fruit_spots() -> PackedVector3Array {
        flora::fruit_spots().iter().map(|p| Vector3::new(p.x, p.y, p.z)).collect()
    }

    /// Плод: 0 рыжий с куста, 1 кокос.
    #[func]
    fn fruit(sort: i64) -> VarArray {
        grown(&flora::fruit(sort))
    }

    /// Все растения вида в мире: 12 чисел места и 4 своих на каждую копию. Для кустов и деревьев, у травы их миллионы.
    #[func]
    fn plant(i: i64) -> PackedFloat32Array {
        land::plant(kind(i)).iter().flat_map(|p| placed(p, 0.0)).collect()
    }

    /// Горы вокруг мира одной крупной сеткой.
    #[func]
    fn rim() -> VarArray {
        ground(&land::rim())
    }

    /// Середина куска земли.
    #[func]
    fn patch_middle(cx: i32, cz: i32) -> Vector2 {
        let p = land::patch_middle(cx, cz);
        Vector2::new(p.x, p.y)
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

    /// Сетка одного растения, вид по порядку из `land::KINDS`. `level`: 0 вблизи, 1 подальше, 2 совсем вдали.
    #[func]
    fn plant_mesh(i: i64, level: i64) -> VarArray {
        if let Some(g) = flora::mesh(kind(i), level.clamp(0, 2) as usize) {
            return grown(&g);
        }
        let rough = level > 0;
        let l = match kind(i) {
            Kind::Tree if level > 1 => plants::far_palm(false),
            Kind::TreeFern if level > 1 => plants::far_palm(true),
            Kind::Meadow => plants::meadow(rough),
            Kind::Sedge => plants::sedge(rough),
            Kind::Flower => plants::flower(rough),
            Kind::Fern => plants::fern(rough),
            Kind::Tree => plants::tree(rough),
            Kind::TreeFern => plants::tree_fern(rough),
            _ => plants::tall(rough),
        };
        arrays(&l.pos, &l.normal, Some(l.uv.iter().map(|u| Vector2::new(u[0], u[1])).collect()), &l.index)
    }

    /// Начать готовить приметы в своих потоках, чтобы потом не ждать.
    #[func]
    fn begin_marks() {
        landmarks::begin();
    }

    /// Твёрдые приметы долины: [имя, вид вблизи, вид издалека, на что встают лапы, выпуклые глыбы, капсулы по 7 чисел, сетка для тени].
    #[func]
    fn marks() -> VarArray {
        let cloud = |v: &Vec<Vec3>| v.iter().map(|p| Vector3::new(p.x, p.y, p.z)).collect::<PackedVector3Array>().to_variant();
        landmarks::marks()
            .iter()
            .map(|m| {
                let lumps: VarArray = m.lumps.iter().map(cloud).collect();
                let pills: PackedFloat32Array = m.pills.iter().flat_map(|(a, b, r)| [a.x, a.y, a.z, b.x, b.y, b.z, *r]).collect();
                varray![m.name, &form(&m.near), &form(&m.far), &form(&m.floor), &lumps, &pills, &form(&m.shade)].to_variant()
            })
            .collect()
    }

    /// Слой водопада.
    #[func]
    fn fall(layer: i64) -> VarArray {
        form(&landmarks::fall(layer.max(0) as usize))
    }

    /// Ручей наверху, от источников к водопаду.
    #[func]
    fn brook() -> VarArray {
        form(&landmarks::brook())
    }

    /// Горячие лужи, последним гейзер: [борт, вода, середина воды].
    #[func]
    fn pools() -> VarArray {
        (0..=landmarks::POOLS.len())
            .map(|i| {
                let (rim, water, at) = landmarks::pool(i);
                varray![&form(&rim), &form(&water), Vector3::new(at.x, at.y, at.z)].to_variant()
            })
            .collect()
    }
}

fn form(f: &landmarks::Form) -> VarArray {
    let mut a = arrays(&f.pos, &f.normal, Some(f.uv.iter().map(|u| Vector2::new(u.x, u.y)).collect()), &f.index);
    a.set(ArrayType::COLOR.ord() as usize, &f.tint.iter().map(|c| Color::from_rgba(c[0], c[1], c[2], c[3])).collect::<PackedColorArray>().to_variant());
    a
}

fn grown(g: &flora::Grown) -> VarArray {
    let mut a = arrays(&g.pos, &g.normal, Some(g.uv.iter().map(|u| Vector2::new(u[0], u[1])).collect()), &g.index);
    a.set(ArrayType::COLOR.ord() as usize, &g.tint.iter().map(|c| Color::from_rgba(c[0], c[1], c[2], c[3])).collect::<PackedColorArray>().to_variant());
    a
}

fn capsules(v: Vec<(Vec3, Vec3, f32)>) -> PackedFloat32Array {
    v.into_iter().flat_map(|(a, b, r)| [a.x, a.y, a.z, b.x, b.y, b.z, r]).collect()
}

fn ground(t: &land::Terrain) -> VarArray {
    let two = |v: &[creature::glam::Vec2]| v.iter().map(|k| Vector2::new(k.x, k.y)).collect::<PackedVector2Array>();
    let mut a = arrays(&t.pos, &t.normal, Some(vec![]), &t.index);
    a.set(ArrayType::TEX_UV.ord() as usize, &two(&t.kind).to_variant());
    a.set(ArrayType::TEX_UV2.ord() as usize, &two(&t.way).to_variant());
    a.set(ArrayType::COLOR.ord() as usize, &t.cover.iter().map(|c| Color::from_rgba(c[0], c[1], c[2], c[3])).collect::<PackedColorArray>().to_variant());
    a
}

/// Копия растения для MultiMesh: 12 чисел места и 4 своих.
fn placed(p: &land::Plant, rank: f32) -> [f32; 16] {
    let (s, c) = p.turn.sin_cos();
    let k = p.size;
    [c * k, 0.0, s * k, p.at.x, 0.0, k, 0.0, p.at.y, -s * k, 0.0, c * k, p.at.z, p.seed, k, rank, 0.0]
}

/// Что попросить у садовника.
#[derive(Clone, Copy, PartialEq)]
enum Job {
    /// Растения вида в квадрате.
    Bed(i32, i32, i32, f32),
    /// Земля: кусок и подробность.
    Soil(i32, i32, i32),
}

enum Done {
    /// 12 чисел места и 4 своих: случайное число, рост, очередь. Кто дальше в очереди, того вдали не рисуют.
    Bed(Vec<f32>, Vec<f32>),
    Soil(Box<land::Terrain>),
    Hard(Vec<f32>),
}

type Queue = std::sync::Arc<(std::sync::Mutex<std::collections::VecDeque<Job>>, std::sync::Condvar)>;

/// Готовит куски мира в своих потоках: игра только забирает готовое.
#[derive(GodotClass)]
#[class(base = RefCounted)]
struct Gardener {
    todo: Queue,
    done: std::sync::mpsc::Receiver<(Job, Done)>,
    waiting: i64,
}

fn work(job: Job) -> Done {
    match job {
        Job::Bed(k, cx, cz, side) => {
            let k = kind(k as i64);
            let mut all = land::plant_in(k, cx, cz, side);
            let rank = |p: &land::Plant| (p.seed * 7919.0).fract();
            all.sort_by(|a, b| rank(a).total_cmp(&rank(b)));
            let hard = land::trunks(k, &all).into_iter().flat_map(|(a, b, r)| [a.x, a.y, a.z, b.x, b.y, b.z, r]).collect();
            let look = all.iter().flat_map(|p| placed(p, rank(p))).collect();
            Done::Bed(look, hard)
        }
        Job::Soil(cx, cz, level) if level < 0 => Done::Hard(land::solid(cx, cz)),
        Job::Soil(cx, cz, level) => Done::Soil(Box::new(land::patch(cx, cz, level as usize))),
    }
}

#[godot_api]
impl IRefCounted for Gardener {
    fn init(_: Base<RefCounted>) -> Self {
        let todo = Queue::default();
        let (send, done) = std::sync::mpsc::channel();
        // одному ядру рисовать, остальным можно копать, но не всем сразу
        let crew = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 4);
        for _ in 0..crew {
            let (todo, send) = (todo.clone(), send.clone());
            std::thread::spawn(move || loop {
                let job = {
                    let mut q = todo.0.lock().unwrap();
                    loop {
                        // хозяин ушёл: очередь держим только мы, помощники
                        match q.pop_front() {
                            Some(j) => break j,
                            None => q = todo.1.wait(q).unwrap(),
                        }
                    }
                };
                if job == Job::Soil(0, 0, i32::MAX) || send.send((job, work(job))).is_err() {
                    return;
                }
            });
        }
        Self { todo, done, waiting: 0 }
    }
}

impl Drop for Gardener {
    fn drop(&mut self) {
        let mut q = self.todo.0.lock().unwrap();
        q.clear();
        q.extend([Job::Soil(0, 0, i32::MAX); 4]);
        self.todo.1.notify_all();
    }
}

impl Gardener {
    fn push(&mut self, job: Job) {
        self.waiting += 1;
        self.todo.0.lock().unwrap().push_back(job);
        self.todo.1.notify_one();
    }

    fn pack(job: Job, done: Done) -> VarArray {
        let floats = |v: Vec<f32>| PackedFloat32Array::from(v.as_slice());
        match (job, done) {
            (Job::Bed(k, cx, cz, _), Done::Bed(look, hard)) => varray![k, cx, cz, &floats(look), &floats(hard)],
            (Job::Soil(cx, cz, level), Done::Soil(t)) => varray![-1, cx, cz, level, &ground(&t)],
            (Job::Soil(cx, cz, _), Done::Hard(v)) => varray![-2, cx, cz, &floats(v)],
            _ => varray![],
        }
    }
}

#[godot_api]
impl Gardener {
    /// Растения вида `k` в квадрате (cx, cz) со стороной `side`.
    #[func]
    fn bed(&mut self, k: i32, cx: i32, cz: i32, side: f32) {
        self.push(Job::Bed(k, cx, cz, side));
    }

    /// Кусок земли: 0 самый подробный, 3 самый простой, -1 высоты для столкновений.
    #[func]
    fn soil(&mut self, cx: i32, cz: i32, level: i32) {
        self.push(Job::Soil(cx, cz, level));
    }

    /// Сколько ещё не отдано.
    #[func]
    fn left(&self) -> i64 {
        self.waiting
    }

    /// Готовый кусок: растения [вид, cx, cz, посадка, стволы], земля [-1, cx, cz, подробность, сетка] или [-2, cx, cz, высоты]. Пусто, если ещё не готово.
    #[func]
    fn take(&mut self, wait: bool) -> VarArray {
        let got = if wait { self.done.recv_timeout(std::time::Duration::from_secs(20)).ok() } else { self.done.try_recv().ok() };
        match got {
            Some((job, done)) => {
                self.waiting -= 1;
                Self::pack(job, done)
            }
            None => VarArray::new(),
        }
    }
}
