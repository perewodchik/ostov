//! Одно существо для Godot: описание, лепка, история, сетка из рабочего потока и скелет.
use creature::creature::{Creature, EyeBall, Owner, flip};
use creature::design::{Family, Group, count, design};
use creature::form::Hard;
use creature::fur::{Fur, grow};
use creature::glam::{Affine3A, Vec2, Vec3};
use creature::plan::{Cover, End, Pattern, Piece};
use creature::rig::{BONES, Bind, Rest};
use creature::stick::{Joint, Spot};
use creature::{Genome, Mesh, Studio, mesh::{Cache, cell_for}, zoo};
use godot::classes::Skeleton3D;
use godot::classes::mesh::ArrayType;
use godot::prelude::*;
use motion::{Drive, Walker};
use rayon::prelude::*;
use std::cell::{Cell, RefCell};
use std::sync::{Arc, OnceLock};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

/// Сколько ждать тишины, прежде чем строить точную сетку.
const PAUSE: Duration = Duration::from_millis(90);
/// Пучков шерсти на зверя.
const TUFTS: usize = 150_000;
/// Насколько часть в руке сама тянется к телу: около тридцати точек экрана.
const REACH: f32 = 0.02;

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
    hard_bind: Vec<Bind>,
    hard_owner: Vec<Owner>,
    fur: Fur,
    eyes: Vec<EyeBall>,
    rest: Rest,
    draft: bool,
    genome: Genome,
}

fn build(g: &Genome, draft: bool, furry: bool, cache: &mut Cache) -> Built {
    let cell = cell_for(g.length(), draft);
    let c = Creature::new(g, cell);
    let mesh = Mesh::rebuild(&c, cell, draft, cache);
    let fur = if furry && g.hide.cover == Cover::Fur { grow(&mesh, g.hide.grain, if draft { TUFTS / 3 } else { TUFTS }) } else { Fur::default() };
    let rest = Rest { kilos: mesh.volume() * 1000.0, ..Rest::new(g, &c) };
    Built { mesh, eyes: c.eyes(), rest, hard: c.hard, hard_bind: c.hard_bind, hard_owner: c.hard_owner, fur, draft, genome: g.clone() }
}

/// Строит тела в своём потоке. Берёт только самое свежее: пока считалось одно,
/// рука могла уйти на десять шагов вперёд.
fn worker(jobs: Receiver<Genome>, done: Sender<Built>) {
    // свои потоки: одно ядро остаётся кадру, и мышь не ждёт, пока достроится шерсть
    static POOL: OnceLock<rayon::ThreadPool> = OnceLock::new();
    let pool = POOL.get_or_init(|| {
        let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
        rayon::ThreadPoolBuilder::new().num_threads(cores.saturating_sub(1).max(1)).build().expect("потоки")
    });
    let mut cache = [Cache::default(), Cache::default()];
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
        if done.send(pool.install(|| build(&genome, draft, true, &mut cache[usize::from(draft)]))).is_err() {
            return;
        }
        if draft {
            wait = Some(genome);
        }
    }
}

/// Что под мышью.
struct Struck {
    /// Место в покое и в нынешней позе.
    rest: Vec3,
    pos: Vec3,
    normal: Vec3,
    owner: Owner,
}

/// Часть, которую сейчас несут.
struct Carry {
    piece: Piece,
    /// Номер в теле до того, как её взяли. У новой его нет.
    from: Option<usize>,
    /// Тело без неё: на него она и садится.
    bare: Genome,
    shape: Creature,
    /// Номера частей голого тела в прежнем.
    back: Vec<usize>,
    canvas: Option<Arc<Built>>,
    waiting: Option<Receiver<Built>>,
    /// Последний луч: если отпустили раньше, чем холст готов, доделаем по нему.
    ray: Option<(Vec3, Vec3, bool)>,
    grown: f32,
    /// Обычно с парой на другой стороне или ровно посередине.
    pairs: bool,
    now: Option<usize>,
}

/// Одно тело: описание, лепка, история и сетка из рабочего потока.
#[derive(GodotClass)]
#[class(base = RefCounted)]
struct Sculptor {
    studio: Studio,
    jobs: Sender<Genome>,
    done: Receiver<Built>,
    shown: Option<Arc<Built>>,
    /// Последнее тело, отданное строителю.
    sent: RefCell<Option<Genome>>,
    /// Строитель ещё не прислал точную сетку последнего тела.
    building: Cell<bool>,
    /// Форма прежняя, поменялась только краска.
    wet_paint: Cell<bool>,
    walker: Walker,
    carry: Option<Carry>,
    gaze: Vec2,
    /// Форма нынешнего тела в покое: для ручек и мест.
    shape: RefCell<Option<(Genome, std::rc::Rc<Creature>)>>,
}

#[godot_api]
impl IRefCounted for Sculptor {
    fn init(_: Base<RefCounted>) -> Self {
        let (jobs, inbox) = channel();
        let (outbox, done) = channel();
        std::thread::Builder::new().name("тело".into()).spawn(move || worker(inbox, outbox)).expect("поток");
        let s = Sculptor {
            studio: Studio::default(), jobs, done, shown: None, sent: RefCell::new(None), building: Cell::new(false), wet_paint: Cell::new(false), walker: Walker::new(Rest::default()), carry: None,
            gaze: Vec2::ZERO, shape: RefCell::new(None),
        };
        s.rebuild();
        s
    }
}

fn moved(bones: &[Affine3A], b: &Bind, p: Vec3) -> Vec3 {
    let mut q = Vec3::ZERO;
    for i in 0..4 {
        if b.share[i] > 0.0 {
            q += bones[b.bone[i] as usize].transform_point3(p) * b.share[i];
        }
    }
    q
}

fn turned(bones: &[Affine3A], b: &Bind, v: Vec3) -> Vec3 {
    let mut q = Vec3::ZERO;
    for i in 0..4 {
        if b.share[i] > 0.0 {
            q += bones[b.bone[i] as usize].transform_vector3(v) * b.share[i];
        }
    }
    q
}

fn ray_tri(o: Vec3, d: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Option<(f32, f32, f32)> {
    let (e1, e2) = (b - a, c - a);
    let h = d.cross(e2);
    let k = e1.dot(h);
    if k.abs() < 1e-12 {
        return None;
    }
    let s = o - a;
    let u = s.dot(h) / k;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = d.dot(q) / k;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = e2.dot(q) / k;
    (t > 0.0).then_some((t, u, v))
}

/// Куда попал луч в показанную сетку, со всеми изгибами позы. `skip`: части, которых будто нет.
/// `loose`: на сколько радиан луч может промахнуться мимо тонкой лапы и всё равно попасть.
fn strike(b: &Built, bones: &[Affine3A], o: Vec3, d: Vec3, skip: &[bool], loose: f32) -> Option<Struck> {
    let hidden = |w: Owner| w.part > 0 && skip.get(w.part as usize - 1).copied().unwrap_or(false);
    let m = &b.mesh;
    let pos: Vec<Vec3> = m.pos.par_iter().zip(&m.skin).map(|(p, k)| moved(bones, &k.bind, *p)).collect();
    let skin = m
        .index
        .par_chunks(3)
        .filter_map(|t| {
            let t = [t[0] as usize, t[1] as usize, t[2] as usize];
            // изнанка не в счёт: сквозь тело не лепят
            if hidden(m.skin[t[0]].owner) || t.iter().all(|i| m.normal[*i].dot(d) > 0.15) {
                return None;
            }
            ray_tri(o, d, pos[t[0]], pos[t[1]], pos[t[2]]).map(|h| (h, t))
        })
        .min_by(|a, b| a.0.0.total_cmp(&b.0.0));
    let mut best = skin.map(|((t, u, v), i)| {
        let w = 1.0 - u - v;
        let near = if w > u.max(v) { i[0] } else if u > v { i[1] } else { i[2] };
        (t, Struck {
            rest: m.pos[i[0]] * w + m.pos[i[1]] * u + m.pos[i[2]] * v,
            pos: o + d * t,
            normal: turned(bones, &m.skin[near].bind, m.normal[near]).normalize_or(Vec3::Y),
            owner: m.skin[near].owner,
        })
    });
    let h = &b.hard;
    for t in h.index.chunks(3) {
        let i = [t[0] as usize, t[1] as usize, t[2] as usize];
        if hidden(b.hard_owner[i[0]]) {
            continue;
        }
        let q = i.map(|k| moved(bones, &b.hard_bind[k], h.pos[k]));
        if let Some((t, ..)) = ray_tri(o, d, q[0], q[1], q[2])
            && best.as_ref().is_none_or(|b| t < b.0)
        {
            best = Some((t, Struck { rest: h.pos[i[0]], pos: o + d * t, normal: -d, owner: b.hard_owner[i[0]] }));
        }
    }
    for e in &b.eyes {
        let c = moved(bones, &e.bind, e.c);
        let along = (c - o).dot(d);
        let miss = (c - o - d * along).length();
        if miss < e.r && !hidden(e.owner) {
            let t = along - (e.r * e.r - miss * miss).sqrt();
            if best.as_ref().is_none_or(|b| t < b.0 + e.r * 0.3) {
                best = Some((t, Struck { rest: e.c + e.look * e.r, pos: o + d * t, normal: (o + d * t - c).normalize_or(-d), owner: e.owner }));
            }
        }
    }
    if best.is_none() && loose > 0.0 {
        let near = (0..pos.len())
            .into_par_iter()
            .filter(|i| !hidden(m.skin[*i].owner))
            .filter_map(|i| {
                let v = pos[i] - o;
                let along = v.dot(d);
                let miss = (v - d * along).length() / along.max(0.05);
                (along > 0.0 && miss < loose).then_some((miss, i))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        return near.map(|(_, i)| Struck { rest: m.pos[i], pos: pos[i], normal: turned(bones, &m.skin[i].bind, m.normal[i]).normalize_or(Vec3::Y), owner: m.skin[i].owner });
    }
    best.map(|b| b.1)
}

impl Sculptor {
    fn pose(&self, skeleton: &mut Gd<Skeleton3D>) {
        for (i, b) in self.walker.bones.iter().enumerate() {
            let (x, y, z) = (b.matrix3.x_axis, b.matrix3.y_axis, b.matrix3.z_axis);
            let c = |v: creature::glam::Vec3A| Vector3::new(v.x, v.y, v.z);
            skeleton.set_bone_pose(i as i32, Transform3D::new(Basis::from_cols(c(x), c(y), c(z)), c(b.translation)));
        }
    }

    /// Перекрашенному телу новая сетка не нужна.
    fn repaint_or_rebuild(&self) {
        let same = self.sent.borrow().as_ref().is_some_and(|g| g.same_shape(self.studio.genome()));
        if same { self.wet_paint.set(true) } else { self.rebuild() }
    }

    fn rebuild(&self) {
        *self.sent.borrow_mut() = Some(self.studio.genome().clone());
        self.wet_paint.set(true);
        self.building.set(true);
        let _ = self.jobs.send(self.studio.genome().clone());
    }

    fn after(&self, changed: bool) -> bool {
        if changed {
            self.repaint_or_rebuild();
        }
        changed
    }

    fn change(&mut self, f: impl FnOnce(&Genome) -> Genome) -> bool {
        let c = self.studio.change(f);
        self.after(c)
    }

    fn shape(&self) -> std::rc::Rc<Creature> {
        let g = self.studio.genome();
        let mut s = self.shape.borrow_mut();
        if s.as_ref().is_none_or(|s| &s.0 != g) {
            *s = Some((g.clone(), std::rc::Rc::new(Creature::new(g, 0.02))));
        }
        s.as_ref().unwrap().1.clone()
    }

    fn bones(&self) -> &[Affine3A] {
        &self.walker.bones
    }

    fn pick_up(&mut self, piece: Piece, from: Option<usize>, copy: bool) {
        self.studio.grab();
        let full = self.studio.genome().clone();
        let gone = match from {
            Some(i) if !copy => full.family_of(i),
            _ => vec![false; full.pieces.len()],
        };
        let bare = if gone.iter().any(|g| *g) { full.without(from.unwrap()) } else { full.clone() };
        let back = (0..full.pieces.len()).filter(|k| !gone[*k]).collect();
        // целимся в тело без этой части: иначе она закрывала бы место под собой
        let canvas = self.shown.clone().filter(|b| b.genome.same_shape(&bare));
        let waiting = canvas.is_none().then(|| {
            let (tx, rx) = channel();
            let g = bare.clone();
            rayon::spawn(move || {
                let _ = tx.send(build(&g, true, false, &mut Cache::default()));
            });
            rx
        });
        let shape = Creature::new(&bare, 0.02);
        self.carry = Some(Carry { piece, from: from.filter(|_| !copy), bare, shape, back, canvas, waiting, ray: None, grown: 1.0, pairs: from.is_none() || piece.twin || piece.dir.x.abs() < 1e-3, now: from.filter(|_| !copy) });
    }

    fn solid_of(&self, c: &Creature, part: usize, flipped: bool) -> Option<Bind> {
        c.solids.iter().find(|s| s.piece == part && s.flip == flipped).or_else(|| c.solids.iter().find(|s| s.piece == part)).map(|s| s.bind)
    }
}

#[godot_api]
impl Sculptor {
    #[func]
    fn bytes(&self) -> PackedByteArray {
        PackedByteArray::from(self.studio.genome().to_bytes().as_slice())
    }

    /// Ставит тело, присланное другим игроком или прочитанное из файла.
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

    // --- туловище

    /// Тянет позвонок `i` начала жеста. Возвращает его номер сейчас.
    #[func]
    fn drag(&mut self, i: i64, to: Vector3) -> i64 {
        let (now, changed) = self.studio.drag(i.max(0) as usize, Vec2::new(to.z, to.y));
        self.after(changed);
        now as i64
    }

    #[func]
    fn pull(&mut self, at: f32, up: f32, rise: f32, side: f32) -> bool {
        self.change(|g| g.pull(at, up, rise, side))
    }

    #[func]
    fn swell(&mut self, at: f32, steps: f32) -> bool {
        self.change(|g| g.swell(at, steps))
    }

    #[func]
    fn flatten(&mut self, at: f32, steps: f32) -> bool {
        self.change(|g| g.flatten(at, steps))
    }

    #[func]
    fn set_tone(&mut self, tone: f32) -> bool {
        self.change(|g| g.with_tone(tone))
    }

    #[func]
    fn tone(&self) -> f32 {
        self.studio.genome().tone
    }

    #[func]
    fn surprise(&mut self, seed: i64) -> bool {
        self.studio.release();
        self.change(|_| Genome::surprise(seed as u64))
    }

    #[func]
    fn start_over(&mut self) -> bool {
        self.studio.release();
        self.change(|_| Genome::starter())
    }

    /// Ставит готового зверя: 0 пушистый, 1 чешуйчатый, 2 голенастый, 3 голый комочек.
    #[func]
    fn preset(&mut self, i: i64) -> bool {
        self.studio.release();
        self.change(|_| if i == 3 { zoo::blob() } else { zoo::all()[i.rem_euclid(3) as usize].clone() })
    }

    #[func]
    fn undo(&mut self) -> bool {
        self.carry = None;
        let c = self.studio.undo();
        self.after(c)
    }

    #[func]
    fn redo(&mut self) -> bool {
        self.carry = None;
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

    /// Позвонки в нынешней позе.
    #[func]
    fn nodes(&self) -> PackedVector3Array {
        self.studio.genome().nodes.iter().enumerate().map(|(i, n)| out(self.bones()[i].transform_point3(Vec3::new(0.0, n.at.y, n.at.x)))).collect()
    }

    /// Позвонки в покое: их и двигают.
    #[func]
    fn rest_nodes(&self) -> PackedVector3Array {
        self.studio.genome().nodes.iter().map(|n| Vector3::new(0.0, n.at.y, n.at.x)).collect()
    }

    /// Полуширина, полувысота и сдвиг сечения у каждого позвонка.
    #[func]
    fn sections(&self) -> PackedVector3Array {
        self.studio.genome().nodes.iter().map(|n| Vector3::new(n.half_w, n.half_h, n.sag)).collect()
    }

    // --- части

    /// Что под лучом. Пусто, если мимо.
    #[func]
    fn pick(&self, from: Vector3, dir: Vector3) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some(b) = &self.shown else { return d };
        let Some(s) = strike(b, self.bones(), inn(from), inn(dir).normalize_or(Vec3::Z), &[], 0.005) else { return d };
        // пока строится новое тело, показано прежнее: номера частей могли сдвинуться
        let known = b.genome.pieces.len() == self.studio.genome().pieces.len();
        d.set("part", if known { s.owner.part as i64 - 1 } else { -1 });
        d.set("flip", s.owner.flip);
        d.set("pos", out(s.pos));
        d.set("normal", out(s.normal));
        if s.owner.part == 0 {
            let c = self.shape();
            let (u, v, _) = c.place(0, s.rest);
            d.set("node", u);
            d.set("up", v.y.clamp(-1.0, 1.0));
        }
        d
    }

    #[func]
    fn parts(&self) -> i64 {
        self.studio.genome().pieces.len() as i64
    }

    /// Номер облика части.
    #[func]
    fn part_look(&self, i: i64) -> i64 {
        self.studio.genome().pieces.get(i as usize).map_or(-1, |p| p.look as i64)
    }

    #[func]
    fn room_for(&self, look: i64) -> bool {
        self.studio.genome().room_for(look as u8)
    }

    /// Берёт с лотка новую часть.
    #[func]
    fn carry_new(&mut self, look: i64) {
        self.pick_up(Piece::new(look as u8), None, false);
    }

    /// Берёт часть, которая уже на теле. `copy`: оставляет её на месте и берёт такую же.
    #[func]
    fn carry_part(&mut self, i: i64, copy: bool) {
        if let Some(p) = self.studio.genome().pieces.get(i as usize).copied() {
            self.pick_up(p, Some(i as usize), copy);
        }
    }

    #[func]
    fn carry_grow(&mut self, by: f32) {
        if let Some(c) = &mut self.carry {
            c.grown = (c.grown * by).clamp(0.25, 4.0);
        }
    }

    /// Несёт часть к месту под лучом. `other`: наоборот, с парой или без. Правда, если она на теле.
    #[func]
    fn carry_to(&mut self, from: Vector3, dir: Vector3, other: bool) -> bool {
        let Some(mut c) = self.carry.take() else { return false };
        let both = c.pairs != other;
        if let Some(rx) = &c.waiting
            && let Ok(b) = rx.try_recv()
        {
            (c.canvas, c.waiting) = (Some(Arc::new(b)), None);
        }
        let (o, d) = (inn(from), inn(dir).normalize_or(Vec3::Z));
        c.ray = Some((o, d, other));
        let full = self.studio.start().clone();
        let Some(canvas) = c.canvas.clone() else {
            let on = c.now.is_some();
            self.carry = Some(c);
            return on;
        };
        let hit = strike(&canvas, self.bones(), o, d, &[], REACH);
        let grown = c.grown;
        let on_body = hit.is_some();
        c.now = None;
        let next = match hit {
            None => c.bare.clone(),
            Some(h) => {
                let mut s: Spot = c.shape.spot(&c.bare, h.rest, h.owner, both);
                // рот у переднего конца тела садится ровно на него и смотрит вперёд
                if both && s.on == 0 && s.u < 0.9 && Self::design_group(c.piece.look as i64) == 1 {
                    s = Spot { u: 0.0, dir: Vec3::new(0.0, s.dir.y.clamp(-0.5, 0.5) * 0.5, 1.0).normalize(), out: 0.0, centred: true, ..s };
                }
                let twin = both && !s.centred;
                match c.from {
                    Some(i) => {
                        // едет вместе со всем, что на ней сидит
                        let on = if s.on == 0 { 0 } else { c.back[s.on as usize - 1] as u8 + 1 };
                        let (g, at) = full.moved(i, Spot { on, ..s }, twin);
                        c.now = Some(at);
                        if grown == 1.0 { g } else { g.scaled(at, grown) }
                    }
                    None => {
                        let size = if c.piece.size > c.piece.design().min { c.piece.size } else { c.bare.natural_size(c.piece.look, s.on, s.u) };
                        let p = Piece { on: s.on, u: s.u, dir: s.dir, out: s.out, twin, size, ..c.piece };
                        let g = c.bare.with_piece(p, c.bare.nodes.len() / 2);
                        c.now = (g.pieces.len() > c.bare.pieces.len()).then(|| g.pieces.len() - 1);
                        match c.now {
                            Some(at) if grown != 1.0 => g.scaled(at, grown),
                            _ => g,
                        }
                    }
                }
            }
        };
        self.carry = Some(c);
        self.change(|_| next);
        on_body
    }

    /// Отпускает часть там, где она сейчас. Возвращает её номер или -1, если её выбросили.
    #[func]
    fn carry_end(&mut self) -> i64 {
        if let Some(c) = &mut self.carry
            && let (Some(rx), Some((o, d, other))) = (&c.waiting, c.ray)
            && let Ok(b) = rx.recv()
        {
            (c.canvas, c.waiting) = (Some(Arc::new(b)), None);
            self.carry_to(out(o), out(d), other);
        }
        let now = self.carry.take().and_then(|c| c.now);
        self.studio.release();
        if now.is_some() {
            self.walker.poke(0.5);
        }
        now.map_or(-1, |n| n as i64)
    }

    #[func]
    fn carrying(&self) -> bool {
        self.carry.is_some()
    }

    /// Номер части, которую несут, пока она на теле.
    #[func]
    fn carried(&self) -> i64 {
        self.carry.as_ref().and_then(|c| c.now).map_or(-1, |n| n as i64)
    }

    /// Всё, за что можно взяться у части: место, кончик, верх, размах и суставы, в нынешней позе.
    #[func]
    fn handles(&self, i: i64, flipped: bool) -> VarDictionary {
        let mut d = VarDictionary::new();
        let g = self.studio.genome();
        let c = self.shape();
        let i = i.max(0) as usize;
        let (Some(p), Some(k)) = (g.pieces.get(i), c.grown.get(i)) else { return d };
        let flipped = if k.flips.contains(&flipped) { flipped } else { k.flips[0] };
        let Some(bind) = self.solid_of(&c, i, flipped) else { return d };
        let bones = self.bones();
        let at = |q: Vec3, b: &Bind| out(moved(bones, b, flip(q, flipped)));
        let s = &k.seat;
        d.set("at", at(s.p, &bind));
        d.set("axis", out(turned(bones, &bind, flip(s.axis, flipped))));
        d.set("up", out(turned(bones, &bind, flip(s.up, flipped))));
        d.set("side", out(turned(bones, &bind, flip(s.side, flipped))));
        use creature::creature::Body;
        let (reach, wide) = match &k.body {
            Body::Jaws(h) => (h.l * 0.86, h.l * 0.34),
            Body::Lump(l) => match p.design().family {
                Family::Eye { .. } => (p.size * 2.4, p.size * 1.9),
                Family::Row { .. } => (p.size * 1.3, p.size * 0.9),
                _ => (p.size * 1.05, (l.reach * 0.55).max(p.size * 0.35)),
            },
            Body::Limb(r) => (r.limb.foot, r.limb.thick * 1.3),
        };
        d.set("reach", reach);
        d.set("wide", wide);
        let mut joints = PackedVector3Array::new();
        if let Body::Limb(r) = &k.body {
            let n = c.solids.iter().find(|s| s.piece == i && s.flip == flipped).and_then(|s| s.limb).unwrap_or(0);
            for (q, b) in [(r.hip, bind), (r.knee, Bind::limb(n, 1)), (r.ankle, Bind::limb(n, 1)), (if r.limb.stand { r.ball } else { r.toe }, Bind::limb(n, 2))] {
                joints.push(at(q, &b));
            }
            d.set("stand", r.limb.stand);
        }
        d.set("joints", &joints);
        d.set("flip", flipped);
        d
    }

    /// Тянет сустав: 1 колено, 2 щиколотка или запястье, 3 стопа. `by`: насколько от начала жеста.
    #[func]
    fn bend(&mut self, i: i64, flipped: bool, joint: i64, by: Vector3) -> bool {
        let start = self.studio.start().clone();
        let c = Creature::new(&start, 0.03);
        let Some(creature::creature::Body::Limb(r)) = c.grown.get(i as usize).map(|k| &k.body) else { return false };
        let (from, j) = match joint {
            1 => (r.knee, Joint::Knee),
            2 => (r.ankle, Joint::Ankle),
            _ => (if r.limb.stand { r.ball } else { r.ankle }, Joint::Foot),
        };
        let by = flip(inn(by), flipped);
        // стопу тянут вниз: ноги длиннее, и всё тело выше
        let rise = if r.limb.stand && j == Joint::Foot { -by.y } else { 0.0 };
        let next = c.bend(&start, i as usize, j, from + by);
        self.change(|_| if rise == 0.0 { next } else { next.lifted(rise) })
    }

    /// Поворачивает часть кончиком к точке `to` (в нынешней позе) и растягивает до неё.
    #[func]
    fn aim(&mut self, i: i64, flipped: bool, to: Vector3, grow: f32) -> bool {
        let start = self.studio.start().clone();
        let c = Creature::new(&start, 0.03);
        let i = i.max(0) as usize;
        let (Some(k), Some(bind)) = (c.grown.get(i), self.solid_of(&c, i, flipped)) else { return false };
        // из позы в покой: кость под частью одна, обратный ход точный
        let back = self.bones()[bind.bone[0] as usize].inverse().transform_point3(inn(to));
        let to = flip(back, flipped);
        let lean = if to.distance(k.seat.p) > 1e-3 { c.aim(&start, i, to) } else { start.pieces[i].lean };
        self.change(|_| start.tweak(i, |p| p.lean = lean).scaled(i, grow.clamp(0.2, 5.0)))
    }

    #[func]
    fn spin(&mut self, i: i64, by: f32) -> bool {
        self.change(|g| g.tweak(i.max(0) as usize, |p| p.spin = (p.spin + by + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI))
    }

    #[func]
    fn scale_part(&mut self, i: i64, by: f32) -> bool {
        self.change(|g| g.scaled(i.max(0) as usize, by))
    }

    /// Толщина одного места ноги: 0 у тела, 1 у щиколотки, 2 стопа.
    #[func]
    fn thicken(&mut self, i: i64, at: i64, by: f32) -> bool {
        self.change(|g| {
            g.tweak(i.max(0) as usize, |p| {
                if let Some(l) = &mut p.limb {
                    *match at { 0 => &mut l.thick, 1 => &mut l.thin, _ => &mut l.foot } *= by;
                }
            })
        })
    }

    #[func]
    fn remove_part(&mut self, i: i64) -> bool {
        self.change(|g| g.without(i.max(0) as usize))
    }

    /// Кладёт стопу или кисть с лотка на конец конечности.
    #[func]
    fn put_end(&mut self, i: i64, look: i64) -> bool {
        let c = self.change(|g| g.with_end(i.max(0) as usize, look as u8));
        if c {
            self.walker.poke(0.4);
        }
        c
    }

    /// Примеряет стопу или кисть, пока её несут. `i` меньше нуля: снимает примерку.
    #[func]
    fn try_end(&mut self, i: i64, look: i64) -> bool {
        self.change(|g| if i < 0 { g.clone() } else { g.with_end(i as usize, look as u8) })
    }

    /// Возвращает тело к началу жеста: примерка не понравилась.
    #[func]
    fn revert(&mut self) {
        self.carry = None;
        self.change(|g| g.clone());
        self.studio.release();
    }

    /// Ближайшая к лучу конечность: её номер или -1.
    #[func]
    fn limb_near(&self, from: Vector3, dir: Vector3) -> i64 {
        let c = self.shape();
        let (o, d) = (inn(from), inn(dir).normalize_or(Vec3::Z));
        let mut best = (0.32f32, -1);
        for s in &c.solids {
            if let creature::creature::Body::Limb(r) = &c.grown[s.piece].body {
                let p = flip(r.ankle.lerp(r.ball, 0.6), s.flip);
                let miss = (p - o - d * (p - o).dot(d)).length() - r.limb.foot;
                if miss < best.0 {
                    best = (miss, s.piece as i64);
                }
            }
        }
        best.1
    }

    #[func]
    fn tune(&self, i: i64, k: i64) -> f32 {
        self.studio.genome().pieces.get(i as usize).map_or(0.5, |p| p.tune[k.clamp(0, 3) as usize])
    }

    #[func]
    fn set_tune(&mut self, i: i64, k: i64, v: f32) -> bool {
        self.change(|g| g.tweak(i.max(0) as usize, |p| p.tune[k.clamp(0, 3) as usize] = v.clamp(0.0, 1.0)))
    }

    #[func]
    fn toes(&self, i: i64) -> i64 {
        self.studio.genome().pieces.get(i as usize).and_then(|p| p.limb).map_or(0, |l| l.toes as i64)
    }

    #[func]
    fn set_toes(&mut self, i: i64, n: i64) -> bool {
        self.change(|g| g.tweak(i.max(0) as usize, |p| { if let Some(l) = &mut p.limb { l.toes = n.clamp(1, 5) as u8 } }))
    }

    #[func]
    fn tint(&self, i: i64) -> Color {
        let t = self.studio.genome().pieces.get(i as usize).map_or([0; 3], |p| p.tint);
        Color::from_rgba8(t[0], t[1], t[2], 255)
    }

    #[func]
    fn set_tint(&mut self, i: i64, c: Color) -> bool {
        self.change(|g| g.tweak(i.max(0) as usize, |p| p.tint = [c.r8(), c.g8(), c.b8()]))
    }

    // --- лоток

    #[func]
    fn designs() -> i64 {
        count() as i64
    }

    /// Раздел лотка: 0 глаза, 1 рты, 2 уши, 3 рога, 4 ноги, 5 руки, 6 стопы и кисти, 7 шипы, 8 плавники и хвосты.
    #[func]
    fn design_group(look: i64) -> i64 {
        design(look as u8).map_or(-1, |d| match d.group {
            Group::Eyes => 0, Group::Mouths => 1, Group::Ears => 2, Group::Horns => 3, Group::Legs => 4, Group::Arms => 5, Group::Ends => 6, Group::Spikes => 7, Group::Fins => 8,
        })
    }

    /// Ставит комочек с одной частью: с него снимают картинку для лотка.
    #[func]
    fn sample(&mut self, look: i64) {
        if look < 0 {
            self.studio.show(zoo::blob());
            return self.rebuild();
        }
        let mut b = zoo::blob();
        if Self::design_group(look) == 7 {
            // ряду нужна спина подлиннее
            b.nodes.iter_mut().for_each(|n| (n.at.x, n.half_w, n.half_h) = (n.at.x * 1.9, n.half_w * 0.62, n.half_h * 0.62));
        }
        let (u, dir) = match Self::design_group(look) {
            0 => (1.2, Vec3::new(1.0, 0.25, 0.0)),
            1 => (0.0, Vec3::Z),
            2 | 3 => (1.0, Vec3::new(0.55, 0.85, 0.0)),
            7 => (1.5, Vec3::Y),
            8 if look == 43 => (1.5, Vec3::new(0.95, 0.25, 0.0)),
            8 => (3.0, Vec3::NEG_Z),
            _ => (1.5, Vec3::new(0.95, -0.3, 0.0)),
        };
        let dir = dir.normalize();
        let k = look as u8;
        let g = if Self::design_group(look) == 6 {
            b.with_piece(Piece { u, dir, twin: false, ..Piece::new(25) }, 1).with_end(0, k)
        } else {
            let p = Piece { u, dir, size: b.natural_size(k, 0, u), twin: false, ..Piece::new(k) };
            b.with_piece(if Self::design_group(look) == 7 { Piece { tune: [0.88, 0.5, 0.5, 0.5], size: p.size * 1.5, ..p } } else { p }, 1)
        };
        self.studio.show(g);
        self.rebuild();
    }

    // --- краски

    /// Красит или меняет покров. `what`: cover, pattern, palette, back, belly, accent, mark.
    #[func]
    fn dye(&mut self, what: GString, i: i64, c: Color) -> bool {
        let what = what.to_string();
        let rgb = [c.r8(), c.g8(), c.b8()];
        self.change(|g| {
            let mut g = match what.as_str() {
                "cover" => return g.with_cover([Cover::Skin, Cover::Scales, Cover::Fur][i.clamp(0, 2) as usize]),
                "pattern" => return g.with_pattern([Pattern::Plain, Pattern::Stripes, Pattern::Spots, Pattern::Net][i.clamp(0, 3) as usize]),
                "palette" => return g.with_palette(i.max(0) as usize),
                _ => g.clone(),
            };
            match what.as_str() {
                "back" => g.hide.back = rgb,
                "belly" => g.hide.belly = rgb,
                "accent" => g.hide.accent = rgb,
                "mark" => g.hide.mark = rgb,
                _ => {}
            }
            g
        })
    }

    /// Тонкости покрова: 0 длина шерсти или размер чешуи, 1 размер рисунка, 2 блеск, 3 грива.
    #[func]
    fn coat_tune(&self, k: i64) -> f32 {
        let h = &self.studio.genome().hide;
        let (lo, hi) = coat_range(h.cover, k);
        ((*match k { 0 => &h.grain, 1 => &h.scale, 2 => &h.gloss, _ => &h.mane } - lo) / (hi - lo)).clamp(0.0, 1.0)
    }

    #[func]
    fn set_coat_tune(&mut self, k: i64, v: f32) -> bool {
        self.change(|g| {
            let mut g = g.clone();
            let (lo, hi) = coat_range(g.hide.cover, k);
            *match k { 0 => &mut g.hide.grain, 1 => &mut g.hide.scale, 2 => &mut g.hide.gloss, _ => &mut g.hide.mane } = lo + (hi - lo) * v.clamp(0.0, 1.0);
            g
        })
    }

    /// Готовые сочетания красок: спина, живот, яркое, рисунок на каждое.
    #[func]
    fn palettes() -> PackedColorArray {
        zoo::PALETTES.iter().flatten().map(|v| Color::from_rgba8(v[0], v[1], v[2], 255)).collect()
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
        d.set("cover", h.cover as i64);
        d.set("pattern", h.pattern as i64);
        d.set("scale", h.scale);
        d.set("contrast", h.contrast);
        d.set("grain", h.grain);
        d.set("gloss", h.gloss);
        d.set("body_length", g.length());
        d
    }

    /// Правда один раз после перекраски без новой сетки.
    #[func]
    fn repainted(&self) -> bool {
        self.wet_paint.take()
    }

    // --- показ

    /// Готовый зверь, если рабочий поток закончил нового: кожа, твёрдое и шерсть, всё с весами костей.
    #[func]
    fn take_mesh(&mut self) -> VarDictionary {
        let mut d = VarDictionary::new();
        let Some(b) = self.done.try_iter().last() else { return d };
        let (m, h, f) = (&b.mesh, &b.hard, &b.fur);
        let four = |v: &mut dyn Iterator<Item = [f32; 4]>| -> PackedFloat32Array { v.flatten().collect() };
        let hold = |a: &mut VarArray, v: &mut dyn Iterator<Item = &Bind>| {
            let (mut bones, mut shares) = (vec![], vec![]);
            for b in v {
                bones.extend(b.bone.map(|k| k as i32));
                shares.extend(b.share);
            }
            put(a, ArrayType::BONES, PackedInt32Array::from(bones.as_slice()).to_variant());
            put(a, ArrayType::WEIGHTS, PackedFloat32Array::from(shares.as_slice()).to_variant());
        };
        let paint = |i: usize| {
            let k = &m.skin[i];
            Color::from_rgba(m.open[i], k.belly.clamp(0.0, 1.0), k.distal.clamp(0.0, 1.0), k.bare.clamp(0.0, 1.0))
        };
        let more = |i: usize| {
            let k = &m.skin[i];
            [k.s, k.wet, k.thin, k.flesh]
        };
        let points = |v: &[Vec3]| v.iter().map(|p| out(*p)).collect::<PackedVector3Array>().to_variant();
        let index = |v: &[u32]| v.iter().map(|i| *i as i32).collect::<PackedInt32Array>().to_variant();

        let mut a = blank();
        put(&mut a, ArrayType::VERTEX, points(&m.pos));
        put(&mut a, ArrayType::NORMAL, points(&m.normal));
        put(&mut a, ArrayType::COLOR, (0..m.pos.len()).map(paint).collect::<PackedColorArray>().to_variant());
        put(&mut a, ArrayType::CUSTOM0, four(&mut (0..m.pos.len()).map(|i| [m.pos[i].x, m.pos[i].y, m.pos[i].z, m.skin[i].part])).to_variant());
        put(&mut a, ArrayType::CUSTOM1, four(&mut m.normal.iter().map(|v| [v.x, v.y, v.z, 0.0])).to_variant());
        put(&mut a, ArrayType::CUSTOM2, four(&mut (0..m.pos.len()).map(more)).to_variant());
        put(&mut a, ArrayType::TEX_UV2, m.skin.iter().map(|k| Vector2::new(k.owner.part as f32, 0.0)).collect::<PackedVector2Array>().to_variant());
        put(&mut a, ArrayType::INDEX, index(&m.index));
        hold(&mut a, &mut m.skin.iter().map(|k| &k.bind));
        d.set("skin", &a);

        if !h.pos.is_empty() {
            let mut a = blank();
            put(&mut a, ArrayType::VERTEX, points(&h.pos));
            put(&mut a, ArrayType::NORMAL, points(&h.normal));
            put(&mut a, ArrayType::TEX_UV, h.uv.iter().map(|u| Vector2::new(u[0], u[1])).collect::<PackedVector2Array>().to_variant());
            put(&mut a, ArrayType::COLOR, h.kind.iter().zip(&h.seed).map(|(k, s)| Color::from_rgb(k * 0.25, *s, 0.0)).collect::<PackedColorArray>().to_variant());
            put(&mut a, ArrayType::TEX_UV2, b.hard_owner.iter().map(|o| Vector2::new(o.part as f32, 0.0)).collect::<PackedVector2Array>().to_variant());
            put(&mut a, ArrayType::INDEX, index(&h.index));
            hold(&mut a, &mut b.hard_bind.iter());
            d.set("hard", &a);
        }
        if !f.pos.is_empty() {
            let mut a = blank();
            put(&mut a, ArrayType::VERTEX, points(&f.pos));
            put(&mut a, ArrayType::NORMAL, points(&f.normal));
            put(&mut a, ArrayType::TEX_UV, f.uv.iter().map(|u| Vector2::new(u[0], u[1])).collect::<PackedVector2Array>().to_variant());
            put(&mut a, ArrayType::COLOR, f.at.iter().map(|i| paint(*i as usize)).collect::<PackedColorArray>().to_variant());
            put(&mut a, ArrayType::CUSTOM0, four(&mut f.root.iter().zip(&f.at).map(|(r, i)| [r.x, r.y, r.z, m.skin[*i as usize].part])).to_variant());
            put(&mut a, ArrayType::CUSTOM2, four(&mut f.at.iter().map(|i| more(*i as usize))).to_variant());
            put(&mut a, ArrayType::TEX_UV2, f.at.iter().map(|i| Vector2::new(m.skin[*i as usize].owner.part as f32, 0.0)).collect::<PackedVector2Array>().to_variant());
            put(&mut a, ArrayType::INDEX, index(&f.index));
            hold(&mut a, &mut f.at.iter().map(|i| &m.skin[*i as usize].bind));
            d.set("fur", &a);
        }
        d.set("draft", b.draft);
        if !b.draft && self.sent.borrow().as_ref() == Some(&b.genome) {
            self.building.set(false);
        }
        self.walker.adopt(b.rest.clone());
        self.shown = Some(Arc::new(b));
        d
    }

    /// Шаг походки: ставит кости скелету. `ground`: высота земли под точками из `probes`.
    #[func]
    #[allow(clippy::too_many_arguments)]
    fn stride(&mut self, dt: f32, pos: Vector3, yaw: f32, vel: Vector3, air: bool, desk: bool, ground: PackedFloat32Array, mut skeleton: Gd<Skeleton3D>) {
        let d = Drive { pos: inn(pos), yaw, vel: inn(vel), air, look: self.gaze, desk, calm: false };
        self.walker.step(dt, &d, ground.as_slice());
        self.pose(&mut skeleton);
    }

    /// Живёт на столе редактора: дышит, водит хвостом, смотрит. `calm`: его держат руками.
    #[func]
    fn idle(&mut self, dt: f32, calm: bool, mut skeleton: Gd<Skeleton3D>) {
        self.walker.step(dt, &Drive { look: self.gaze, desk: true, calm, ..Default::default() }, &[]);
        self.pose(&mut skeleton);
    }

    #[func]
    fn bone_count() -> i64 {
        BONES as i64
    }

    /// Шаг, бег и рывок в м/с и прыжок вверх: всё из длины ног и веса.
    #[func]
    fn paces(&self) -> Vector4 {
        let (a, b, c) = self.walker.speeds();
        Vector4::new(a, b, c, self.walker.leap())
    }

    /// Полуширина тела, высота бедра и высота спины.
    #[func]
    fn frame(&self) -> Vector3 {
        let r = &self.walker.rest;
        let back = r.nodes.get(r.chest as usize).map_or(1.0, |n| n.y + r.half_h);
        Vector3::new(r.half_w.max(0.1), self.walker.hip_height(), back)
    }

    /// Стопы для теней и следов: место в осях зверя, поворот, радиус и высота над землёй, вид отпечатка, по 7 чисел.
    #[func]
    fn soles(&self) -> PackedFloat32Array {
        let r = &self.walker.rest;
        r.limbs.iter().enumerate().filter(|(_, l)| l.stand).flat_map(|(i, l)| {
            let (p, lift, yaw) = self.walker.step_mark(i);
            let mark = match l.end {
                End::Paw | End::Hand => 0.0,
                End::Hoof => 1.0,
                End::Bird | End::Claw => 2.0,
                End::Pad | End::Point => 3.0,
            };
            [p.x, p.y - lift, p.z, yaw, l.ball.distance(l.toe).max(0.03), lift, mark]
        }).collect()
    }

    #[func]
    fn probes(&self, pos: Vector3, yaw: f32, vel: Vector3) -> PackedVector3Array {
        self.walker.probes(&Drive { pos: inn(pos), yaw, vel: inn(vel), ..Default::default() }).into_iter().map(out).collect()
    }

    /// Куда смотреть: точка в осях зверя. Голова поворачивается, глаза доводят.
    #[func]
    fn look_at(&mut self, to: Vector3) {
        let Some(b) = &self.shown else { return };
        let from = b.rest.nodes.first().copied().unwrap_or(Vec3::Y);
        let d = inn(to) - from;
        let side = d.x.atan2(d.z.max(0.15 * d.length()));
        self.gaze = Vec2::new(side.clamp(-0.85, 0.85) * 0.75, (d.y.atan2(Vec2::new(d.x, d.z).length())).clamp(-0.5, 0.6) * 0.5);
    }

    /// Глаза для MultiMesh: место, цвет радужки и зрачок. `to`: на что смотрят, в осях зверя.
    #[func]
    fn eyes(&self, to: Vector3) -> PackedFloat32Array {
        let Some(b) = &self.shown else { return PackedFloat32Array::new() };
        let g = self.studio.genome();
        let mut v: Vec<f32> = Vec::with_capacity(b.eyes.len() * 16);
        for e in &b.eyes {
            let c = moved(self.bones(), &e.bind, e.c);
            let look = turned(self.bones(), &e.bind, e.look).normalize_or(Vec3::Z);
            let up = turned(self.bones(), &e.bind, e.up);
            // зрачок ходит за целью, но не уходит под веко
            let want = (inn(to) - c).normalize_or(look);
            let off = want - look * want.dot(look);
            let z = (look + off.clamp_length_max(1.0) * if want.dot(look) > -0.2 { 0.34 } else { 0.0 }).normalize_or(look);
            let x = up.cross(z).normalize_or(z.any_orthonormal_vector());
            let y = z.cross(x);
            let tint = g.pieces.get(e.owner.part as usize - 1).filter(|_| g.pieces.len() == b.genome.pieces.len()).map_or(e.tint, |p| p.tint);
            let (x, y, z) = (x * e.r, y * e.r, z * e.r);
            v.extend([x.x, y.x, z.x, c.x, x.y, y.y, z.y, c.y, x.z, y.z, z.z, c.z]);
            v.extend(tint.map(|t| t as f32 / 255.0));
            v.push(e.pupil as i32 as f32);
        }
        PackedFloat32Array::from(v.as_slice())
    }

    /// Показана ли точная сетка нынешнего тела, а не черновик.
    #[func]
    fn settled(&self) -> bool {
        !self.building.get() && self.shown.as_ref().is_some_and(|b| !b.draft && b.genome.same_shape(self.studio.genome()))
    }

    /// Длина и высота в метрах, масса в килограммах.
    #[func]
    fn measures(&self) -> Vector3 {
        let hi = self.studio.genome().nodes.iter().map(|n| n.at.y + n.sag + n.half_h).fold(0.0, f32::max);
        Vector3::new(self.studio.genome().length(), hi, self.shown.as_ref().map_or(0.0, |b| b.rest.kilos))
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

fn coat_range(c: Cover, k: i64) -> (f32, f32) {
    match (k, c) {
        (0, Cover::Skin) => (0.006, 0.030),
        (0, Cover::Scales) => (0.010, 0.048),
        (0, Cover::Fur) => (0.012, 0.115),
        (1, _) => (0.06, 0.55),
        (2, _) => (0.0, 1.0),
        _ => (0.0, 0.20),
    }
}
