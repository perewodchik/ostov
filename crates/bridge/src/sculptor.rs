use creature::glam::{Vec2, Vec3};
use creature::{Flesh, Genome, Mesh, Studio, mesh::cell_for};
use godot::classes::mesh::ArrayType;
use godot::prelude::*;
use std::sync::Once;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

/// Сколько ждать тишины, прежде чем строить точную сетку.
const PAUSE: Duration = Duration::from_millis(90);

fn out(p: Vec3) -> Vector3 {
    Vector3::new(p.x, p.y, p.z)
}

fn inn(p: Vector3) -> Vec3 {
    Vec3::new(p.x, p.y, p.z)
}

struct Built {
    mesh: Mesh,
    draft: bool,
    genome: Genome,
}

/// Строит тела в своём потоке. Берёт только самое свежее: пока считалось одно,
/// рука могла уйти на десять шагов вперёд.
fn worker(jobs: Receiver<Genome>, done: Sender<Built>) {
    static POOL: Once = Once::new();
    POOL.call_once(|| {
        let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
        // одно ядро остаётся кадру; если пул уже есть, годится и он
        let _ = rayon::ThreadPoolBuilder::new().num_threads(cores.saturating_sub(1).max(1)).build_global();
    });
    let build = |g: &Genome, draft: bool| {
        let cell = cell_for(g.length(), draft);
        Built { mesh: Mesh::build(&Flesh::new(g, cell), cell), draft, genome: g.clone() }
    };
    let mut wait: Option<Genome> = None;
    loop {
        let next = match &wait {
            None => jobs.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(_) => jobs.recv_timeout(PAUSE),
        };
        let draft = next.is_ok();
        let genome = match next {
            Ok(g) => jobs.try_iter().last().unwrap_or(g),
            Err(RecvTimeoutError::Timeout) => wait.take().unwrap(),
            Err(RecvTimeoutError::Disconnected) => return,
        };
        if done.send(build(&genome, draft)).is_err() {
            return;
        }
        if draft {
            wait = Some(genome);
        }
    }
}

/// Одно тело: описание, лепка, история и сетка из рабочего потока.
#[derive(GodotClass)]
#[class(base = RefCounted)]
struct Sculptor {
    studio: Studio,
    jobs: Sender<Genome>,
    done: Receiver<Built>,
    shown: Option<Built>,
    kilos: f32,
}

#[godot_api]
impl IRefCounted for Sculptor {
    fn init(_: Base<RefCounted>) -> Self {
        let (jobs, inbox) = channel();
        let (outbox, done) = channel();
        std::thread::Builder::new().name("тело".into()).spawn(move || worker(inbox, outbox)).expect("поток");
        let studio = Studio::default();
        let s = Sculptor { studio, jobs, done, shown: None, kilos: 0.0 };
        s.rebuild();
        s
    }
}

impl Sculptor {
    fn rebuild(&self) {
        let _ = self.jobs.send(self.studio.genome().clone());
    }

    fn after(&self, changed: bool) -> bool {
        if changed {
            self.rebuild();
        }
        changed
    }
}

#[godot_api]
impl Sculptor {
    #[func]
    fn bytes(&self) -> PackedByteArray {
        PackedByteArray::from(self.studio.genome().to_bytes().as_slice())
    }

    /// Ставит тело, присланное другим игроком.
    #[func]
    fn show(&mut self, bytes: PackedByteArray) -> bool {
        let Some(g) = Genome::from_bytes(bytes.as_slice()) else { return false };
        if &g != self.studio.genome() {
            self.studio.show(g);
            self.rebuild();
        }
        true
    }

    #[func]
    fn grab(&mut self) {
        self.studio.grab();
    }

    #[func]
    fn release(&mut self) {
        self.studio.release();
    }

    /// Тянет позвонок `i` начала жеста. Возвращает его номер сейчас.
    #[func]
    fn drag(&mut self, i: i64, to: Vector3) -> i64 {
        let (now, changed) = self.studio.drag(i.max(0) as usize, Vec2::new(to.z, to.y));
        self.after(changed);
        now as i64
    }

    #[func]
    fn pull(&mut self, at: f32, up: f32, rise: f32, side: f32) -> bool {
        let c = self.studio.change(|g| g.pull(at, up, rise, side));
        self.after(c)
    }

    #[func]
    fn swell(&mut self, at: f32, steps: f32) -> bool {
        let c = self.studio.change(|g| g.swell(at, steps));
        self.after(c)
    }

    #[func]
    fn flatten(&mut self, at: f32, steps: f32) -> bool {
        let c = self.studio.change(|g| g.flatten(at, steps));
        self.after(c)
    }

    #[func]
    fn set_tone(&mut self, tone: f32) -> bool {
        let c = self.studio.change(|g| g.with_tone(tone));
        self.after(c)
    }

    #[func]
    fn tone(&self) -> f32 {
        self.studio.genome().tone
    }

    #[func]
    fn surprise(&mut self, seed: i64) -> bool {
        self.studio.release();
        let c = self.studio.change(|_| Genome::surprise(seed as u64));
        self.after(c)
    }

    #[func]
    fn start_over(&mut self) -> bool {
        self.studio.release();
        let c = self.studio.change(|_| Genome::starter());
        self.after(c)
    }

    #[func]
    fn undo(&mut self) -> bool {
        let c = self.studio.undo();
        self.after(c)
    }

    #[func]
    fn redo(&mut self) -> bool {
        let c = self.studio.redo();
        self.after(c)
    }

    #[func]
    fn can_undo(&self) -> bool {
        self.studio.can().0
    }

    #[func]
    fn can_redo(&self) -> bool {
        self.studio.can().1
    }

    #[func]
    fn nodes(&self) -> PackedVector3Array {
        self.studio.genome().nodes.iter().map(|n| Vector3::new(0.0, n.at.y, n.at.x)).collect()
    }

    /// Полуширина, полувысота и сдвиг сечения у каждого позвонка.
    #[func]
    fn sections(&self) -> PackedVector3Array {
        self.studio.genome().nodes.iter().map(|n| Vector3::new(n.half_w, n.half_h, n.sag)).collect()
    }

    /// Плечи и таз: сюда входят опорные стержни.
    #[func]
    fn supports(&self) -> PackedVector3Array {
        let g = self.studio.genome();
        let f = Flesh::new(g, 0.01);
        [g.chest, g.hip].iter().map(|i| out(f.belly(*i as usize))).collect()
    }

    /// Куда на теле попал луч. Пусто, если мимо.
    #[func]
    fn hit(&self, from: Vector3, dir: Vector3) -> VarDictionary {
        let mut d = VarDictionary::new();
        if let Some(s) = self.studio.hit(inn(from), inn(dir)) {
            d.set("node", s.node);
            d.set("up", s.up);
            d.set("pos", out(s.pos));
            d.set("normal", out(s.normal));
        }
        d
    }

    /// Готовая сетка, если рабочий поток закончил новую. Иначе пустой массив.
    #[func]
    fn take_mesh(&mut self) -> VarArray {
        let mut a = VarArray::new();
        let Some(b) = self.done.try_iter().last() else { return a };
        a.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
        let pos: PackedVector3Array = b.mesh.pos.iter().map(|p| out(*p)).collect();
        let normal: PackedVector3Array = b.mesh.normal.iter().map(|p| out(*p)).collect();
        let color: PackedColorArray = b.mesh.open.iter().map(|o| Color::from_rgb(*o, *o, *o)).collect();
        let index: PackedInt32Array = b.mesh.index.iter().map(|i| *i as i32).collect();
        a.set(ArrayType::VERTEX.ord() as usize, &pos.to_variant());
        a.set(ArrayType::NORMAL.ord() as usize, &normal.to_variant());
        a.set(ArrayType::COLOR.ord() as usize, &color.to_variant());
        a.set(ArrayType::INDEX.ord() as usize, &index.to_variant());
        self.kilos = b.mesh.volume() * 1000.0;
        self.shown = Some(b);
        a
    }

    /// Показана ли точная сетка нынешнего тела, а не черновик.
    #[func]
    fn settled(&self) -> bool {
        self.shown.as_ref().is_some_and(|b| !b.draft && &b.genome == self.studio.genome())
    }

    /// Длина и высота в метрах, масса в килограммах.
    #[func]
    fn measures(&self) -> Vector3 {
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for n in &self.studio.genome().nodes {
            lo = lo.min(n.at.y + n.sag - n.half_h);
            hi = hi.max(n.at.y + n.sag + n.half_h);
        }
        Vector3::new(self.studio.genome().length(), hi - lo, self.kilos)
    }

    /// Отпечаток показанной сетки: совпал у двух игроков, значит, они видят одно и то же.
    #[func]
    fn print(&self) -> i64 {
        let Some(b) = &self.shown else { return 0 };
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for v in b.mesh.pos.iter().flat_map(|p| p.to_array()) {
            h = (h ^ ((v * 1000.0).round() as i32 as u32 as u64)).wrapping_mul(0x100_0000_01b3);
        }
        (h >> 1) as i64
    }
}
