use creature::glam::{Vec2, Vec3};
use creature::fur::{Fur, grow};
use creature::plan::{Cover, End, Pattern, Pose, Pupil};
use creature::{Creature, Genome, Mesh, Studio, mesh::cell_for, zoo};
use creature::form::Hard;
use godot::classes::mesh::ArrayType;
use godot::prelude::*;
use std::cell::{Cell, RefCell};
use std::sync::Once;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

/// Сколько ждать тишины, прежде чем строить точную сетку.
const PAUSE: Duration = Duration::from_millis(90);
/// Пучков шерсти на зверя.
const TUFTS: usize = 150_000;

fn out(p: Vec3) -> Vector3 {
    Vector3::new(p.x, p.y, p.z)
}

fn inn(p: Vector3) -> Vec3 {
    Vec3::new(p.x, p.y, p.z)
}

fn blank() -> VarArray {
    let mut a = VarArray::new();
    a.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
    a
}

fn put(a: &mut VarArray, slot: ArrayType, v: Variant) {
    a.set(slot.ord() as usize, &v);
}

struct Built {
    mesh: Mesh,
    hard: Hard,
    fur: Fur,
    eyes: [(Vec3, f32, Vec3, Vec3); 2],
    kilos: f32,
    draft: bool,
    genome: Genome,
}

/// Строит тела в своём потоке. Берёт только самое свежее: пока считалось одно,
/// рука могла уйти на десять шагов вперёд.
type Job = (Genome, Pose);

fn worker(jobs: Receiver<Job>, done: Sender<Built>) {
    static POOL: Once = Once::new();
    POOL.call_once(|| {
        let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
        // одно ядро остаётся кадру; если пул уже есть, годится и он
        let _ = rayon::ThreadPoolBuilder::new().num_threads(cores.saturating_sub(1).max(1)).build_global();
    });
    let build = |(g, pose): &Job, draft: bool| {
        let cell = cell_for(g.length(), draft);
        let c = Creature::new(g, *pose, cell);
        let mesh = Mesh::build(&c, cell, draft);
        let fur = if g.hide.cover == Cover::Fur { grow(&mesh, g.hide.grain, if draft { TUFTS / 3 } else { TUFTS }) } else { Fur::default() };
        let eyes = c.eyes();
        Built { kilos: mesh.volume() * 1000.0, mesh, hard: c.hard, fur, eyes, draft, genome: g.clone() }
    };
    let mut wait: Option<Job> = None;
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
    jobs: Sender<Job>,
    pose: Pose,
    done: Receiver<Built>,
    shown: Option<Built>,
    kilos: f32,
    /// Последнее тело, отданное строителю.
    sent: RefCell<Option<Genome>>,
    /// Форма прежняя, поменялась только краска.
    wet_paint: Cell<bool>,
}

#[godot_api]
impl IRefCounted for Sculptor {
    fn init(_: Base<RefCounted>) -> Self {
        let (jobs, inbox) = channel();
        let (outbox, done) = channel();
        std::thread::Builder::new().name("тело".into()).spawn(move || worker(inbox, outbox)).expect("поток");
        let studio = Studio::default();
        let s = Sculptor { studio, jobs, pose: Pose { head_turn: 0.30, tail_sway: 0.45, step: 0.09 }, done, shown: None, kilos: 0.0, sent: RefCell::new(None), wet_paint: Cell::new(false) };
        s.rebuild();
        s
    }
}

impl Sculptor {
    /// Перекрашенному телу новая сетка не нужна.
    fn repaint_or_rebuild(&self) {
        let same = self.sent.borrow().as_ref().is_some_and(|g| g.same_shape(self.studio.genome()));
        if same { self.wet_paint.set(true) } else { self.rebuild() }
    }

    fn rebuild(&self) {
        *self.sent.borrow_mut() = Some(self.studio.genome().clone());
        let _ = self.jobs.send((self.studio.genome().clone(), self.pose));
    }

    fn after(&self, changed: bool) -> bool {
        if changed {
            self.repaint_or_rebuild();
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
            self.repaint_or_rebuild();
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

    /// Середины правой передней и правой задней кисти или стопы.
    #[func]
    fn ends(&self) -> PackedVector3Array {
        let c = Creature::new(self.studio.genome(), self.pose, 0.02);
        [false, true].iter().filter_map(|h| c.rigs.iter().find(|r| r.limb.hind == *h).map(|r| out(r.end.0))).collect()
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

    /// Голова или пара конечностей под мышью: 0 голова, 1.. пары, -1 мимо или туловище ближе.
    #[func]
    fn part(&self, from: Vector3, dir: Vector3) -> i64 {
        let c = Creature::new(self.studio.genome(), self.pose, 0.02);
        let Some((i, t)) = c.pick(inn(from), inn(dir)) else { return -1 };
        let torso = self.studio.hit(inn(from), inn(dir)).map_or(f32::MAX, |s| (s.pos - inn(from)).length());
        if t < torso - 0.012 { i as i64 } else { -1 }
    }

    /// Ломаные для карандаша: голова (затылок, глаз, нос) или обе конечности пары.
    #[func]
    fn outline(&self, part: i64) -> VarArray {
        let c = Creature::new(self.studio.genome(), self.pose, 0.02);
        let mut a = VarArray::new();
        if part == 0 {
            let s = &c.skull;
            let line = [s.o, s.o + s.f * s.l * 0.5 + s.u * s.l * 0.05, s.o + s.f * s.l];
            a.push(&line.map(|p| out(c.posed(p, Vec3::Y, 0.0).0)).into_iter().collect::<PackedVector3Array>().to_variant());
        }
        for r in c.rigs.iter().skip((part.max(1) as usize - 1) * 2).take(if part > 0 { 2 } else { 0 }) {
            a.push(&[r.hip, r.knee, r.ankle, r.ball].map(out).into_iter().collect::<PackedVector3Array>().to_variant());
        }
        a
    }

    #[func]
    fn knob(&self, key: GString) -> f32 {
        self.studio.genome().knob(&key.to_string()).unwrap_or(0.0)
    }

    #[func]
    fn turn(&mut self, key: GString, v: f32) -> bool {
        let k = key.to_string();
        let c = self.studio.change(|g| g.with_knob(&k, v));
        self.after(c)
    }

    /// Крутит ручку от того, какой она была в начале жеста.
    #[func]
    fn nudge(&mut self, key: GString, by: f32) -> bool {
        let k = key.to_string();
        let c = self.studio.change(|g| g.with_knob(&k, g.knob(&k).unwrap_or(0.0) + by));
        self.after(c)
    }

    #[func]
    fn choice(&self, key: GString) -> i64 {
        self.studio.genome().choice(&key.to_string())
    }

    #[func]
    fn choose(&mut self, key: GString, i: i64) -> bool {
        let k = key.to_string();
        let c = self.studio.change(|g| g.with_choice(&k, i));
        self.after(c)
    }

    #[func]
    fn color(&self, key: GString) -> Color {
        let v = self.studio.genome().clone().paint(&key.to_string()).copied().unwrap_or_default();
        Color::from_rgba8(v[0], v[1], v[2], 255)
    }

    #[func]
    fn paint(&mut self, key: GString, to: Color) -> bool {
        let k = key.to_string();
        let c = self.studio.change(|g| {
            let mut g = g.clone();
            if let Some(v) = g.paint(&k) {
                *v = [to.r8(), to.g8(), to.b8()];
            }
            g
        });
        self.after(c)
    }

    /// Готовые сочетания красок: по четыре цвета на каждое.
    #[func]
    fn palettes() -> PackedColorArray {
        zoo::PALETTES.iter().flatten().map(|v| Color::from_rgba8(v[0], v[1], v[2], 255)).collect()
    }

    #[func]
    fn palette(&mut self, i: i64) -> bool {
        let c = self.studio.change(|g| g.with_palette(i.max(0) as usize));
        self.after(c)
    }

    /// Чем кончается каждая пара: 0 лапа, 1 копыто, 2 кисть.
    #[func]
    fn limbs(&self) -> PackedInt32Array {
        self.studio.genome().limbs.iter().map(|l| l.end as i32).collect()
    }

    #[func]
    fn add_limb(&mut self, end: i64) -> bool {
        let end = [End::Paw, End::Hoof, End::Hand][end.clamp(0, 2) as usize];
        let c = self.studio.change(|g| g.with_limb(end));
        self.after(c)
    }

    #[func]
    fn drop_limb(&mut self, i: i64) -> bool {
        let c = self.studio.change(|g| g.without_limb(i.max(0) as usize));
        self.after(c)
    }

    /// Последняя пара ног: её не убрать и в руки не превратить.
    #[func]
    fn last_leg(&self, i: i64) -> bool {
        self.studio.genome().last_leg(i.max(0) as usize)
    }

    /// Правда один раз после перекраски без новой сетки.
    #[func]
    fn repainted(&self) -> bool {
        self.wet_paint.take()
    }

    /// Готовый зверь, если рабочий поток закончил нового: кожа, твёрдое, шерсть и глаза.
    #[func]
    fn take_mesh(&mut self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some(b) = self.done.try_iter().last() else { return d };
        let (m, h, f) = (&b.mesh, &b.hard, &b.fur);
        let four = |v: &mut dyn Iterator<Item = [f32; 4]>| -> PackedFloat32Array { v.flatten().collect() };
        let paint = |i: usize| {
            let k = &m.skin[i];
            Color::from_rgba(m.open[i], k.belly.clamp(0.0, 1.0), k.distal.clamp(0.0, 1.0), k.bare.clamp(0.0, 1.0))
        };
        let more = |i: usize| {
            let k = &m.skin[i];
            [k.s, k.wet, k.thin, k.flesh]
        };

        let mut a = blank();
        put(&mut a, ArrayType::VERTEX, m.pos.iter().map(|p| out(*p)).collect::<PackedVector3Array>().to_variant());
        put(&mut a, ArrayType::NORMAL, m.normal.iter().map(|p| out(*p)).collect::<PackedVector3Array>().to_variant());
        put(&mut a, ArrayType::COLOR, (0..m.pos.len()).map(paint).collect::<PackedColorArray>().to_variant());
        put(&mut a, ArrayType::CUSTOM0, four(&mut (0..m.pos.len()).map(|i| [m.rest[i].x, m.rest[i].y, m.rest[i].z, m.skin[i].part])).to_variant());
        put(&mut a, ArrayType::CUSTOM1, four(&mut (0..m.pos.len()).map(|i| { let v = m.skin[i].flow; [v.x, v.y, v.z, m.skin[i].fur] })).to_variant());
        put(&mut a, ArrayType::CUSTOM2, four(&mut (0..m.pos.len()).map(more)).to_variant());
        put(&mut a, ArrayType::INDEX, m.index.iter().map(|i| *i as i32).collect::<PackedInt32Array>().to_variant());
        d.set("skin", &a);

        if !h.pos.is_empty() {
            let mut a = blank();
            put(&mut a, ArrayType::VERTEX, h.pos.iter().map(|p| out(*p)).collect::<PackedVector3Array>().to_variant());
            put(&mut a, ArrayType::NORMAL, h.normal.iter().map(|p| out(*p)).collect::<PackedVector3Array>().to_variant());
            put(&mut a, ArrayType::TEX_UV, h.uv.iter().map(|u| Vector2::new(u[0], u[1])).collect::<PackedVector2Array>().to_variant());
            put(&mut a, ArrayType::COLOR, h.kind.iter().map(|k| Color::from_rgb(k * 0.5, 0.0, 0.0)).collect::<PackedColorArray>().to_variant());
            put(&mut a, ArrayType::INDEX, h.index.iter().map(|i| *i as i32).collect::<PackedInt32Array>().to_variant());
            d.set("hard", &a);
        }
        if !f.pos.is_empty() {
            let mut a = blank();
            put(&mut a, ArrayType::VERTEX, f.pos.iter().map(|p| out(*p)).collect::<PackedVector3Array>().to_variant());
            put(&mut a, ArrayType::NORMAL, f.normal.iter().map(|p| out(*p)).collect::<PackedVector3Array>().to_variant());
            put(&mut a, ArrayType::TEX_UV, f.uv.iter().map(|u| Vector2::new(u[0], u[1])).collect::<PackedVector2Array>().to_variant());
            put(&mut a, ArrayType::COLOR, f.at.iter().map(|i| paint(*i as usize)).collect::<PackedColorArray>().to_variant());
            put(&mut a, ArrayType::CUSTOM0, four(&mut f.root.iter().zip(&f.at).map(|(r, i)| [r.x, r.y, r.z, m.skin[*i as usize].part])).to_variant());
            put(&mut a, ArrayType::CUSTOM2, four(&mut f.at.iter().map(|i| more(*i as usize))).to_variant());
            put(&mut a, ArrayType::INDEX, f.index.iter().map(|i| *i as i32).collect::<PackedInt32Array>().to_variant());
            d.set("fur", &a);
        }
        let mut eyes = VarArray::new();
        for (c, r, look, up) in b.eyes {
            let z = look;
            let x = up.cross(z).normalize();
            let basis = Basis::from_cols(out(x * r), out(z.cross(x) * r), out(z * r));
            eyes.push(&Transform3D::new(basis, out(c)).to_variant());
        }
        d.set("eyes", &eyes);
        self.kilos = b.kilos;
        self.shown = Some(b);
        d
    }

    /// Окрас и покров для шейдеров.
    #[func]
    fn hide(&self) -> VarDictionary {
        let g = self.studio.genome();
        let h = &g.hide;
        let c = |v: [u8; 3]| Color::from_rgba8(v[0], v[1], v[2], 255);
        let mut d = VarDictionary::new();
        d.set("back", c(h.back));
        d.set("belly", c(h.belly));
        d.set("accent", c(h.accent));
        d.set("mark", c(h.mark));
        d.set("cover", match h.cover { Cover::Skin => 0, Cover::Scales => 1, Cover::Fur => 2 });
        d.set("pattern", match h.pattern { Pattern::Plain => 0, Pattern::Stripes => 1, Pattern::Spots => 2, Pattern::Net => 3 });
        d.set("scale", h.scale);
        d.set("contrast", h.contrast);
        d.set("grain", h.grain);
        d.set("gloss", h.gloss);
        d.set("body_length", g.length());
        d.set("iris", c(g.head.iris));
        d.set("pupil", match g.head.pupil { Pupil::Round => 0, Pupil::Slit => 1, Pupil::Bar => 2 });
        d
    }

    /// Ставит готового зверя: 0 пушистый, 1 чешуйчатый, 2 голенастый.
    #[func]
    fn preset(&mut self, i: i64) -> bool {
        self.studio.release();
        let c = self.studio.change(|_| {
            let mut g = zoo::all()[i.rem_euclid(3) as usize].clone();
            g.fix(5);
            g
        });
        self.after(c)
    }

    #[func]
    fn set_pose(&mut self, head_turn: f32, tail_sway: f32, step: f32) {
        self.pose = Pose { head_turn, tail_sway, step };
        self.rebuild();
    }

    /// Показана ли точная сетка нынешнего тела, а не черновик.
    #[func]
    fn settled(&self) -> bool {
        self.shown.as_ref().is_some_and(|b| !b.draft && b.genome.same_shape(self.studio.genome()))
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
