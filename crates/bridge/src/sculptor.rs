//! Одно существо для Godot: описание, лепка, история и показ. Пока тело тянут, готовая сетка
//! переезжает на него костями (`creature::fit`), изменившиеся части строятся отдельно, а точное тело
//! целиком считается в рабочем потоке, когда рука остановилась.
use crate::pack::Surface;
use crate::layer::{Kind, Layer, SHAPE, Whose, moved, posed, turned};
use creature::creature::{Creature, Owner, flip};
use creature::design::{Family, Group, count, design};
use creature::fit::{Frames, Hold, Sewn};
use creature::glam::{Affine3A, Vec2, Vec3};
use creature::plan::{Cover, End, Pattern, Piece};
use creature::rig::{BONES, Bind, Rest};
use creature::stick::{Change, Joint, Spot, fresh_tag};
use creature::{Genome, Studio, mesh::{Cache, Cling}, zoo};
use godot::classes::RenderingServer;
use godot::prelude::*;
use motion::{Drive, Walker};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};

/// Насколько часть в руке сама тянется к телу: около тридцати точек экрана.
const REACH: f32 = 0.02;
/// Сколько секунд покоя ждать, прежде чем строить точное тело: посреди жеста и после него.
const HELD: f32 = 0.35;
const LET: f32 = 0.06;
/// Часть приехала на новое место и стоит: пора подогнать её кромку.
const STILL: f32 = 0.09;

fn out(p: Vec3) -> Vector3 {
    Vector3::new(p.x, p.y, p.z)
}

fn inn(p: Vector3) -> Vec3 {
    Vec3::new(p.x, p.y, p.z)
}

enum Job {
    /// Весь зверь, наспех или начисто. Номер: чтобы бросить, когда попросят другого.
    Whole(Genome, bool, u64),
    Some(Genome, Vec<u16>, f32, Cling),
}

/// Готовое тело или `None`, если работу бросили.
struct Done {
    whole: bool,
    /// Номер заказа на всё тело.
    id: u64,
    layer: Option<Layer>,
}

fn pool(whole: bool) -> &'static rayon::ThreadPool {
    // свои потоки: пара ядер остаётся кадру, и мышь не ждёт, пока достроится шерсть. У частей под рукой
    // потоки тоже свои, чтобы не стоять в очереди за целым зверем
    static POOLS: [OnceLock<rayon::ThreadPool>; 2] = [OnceLock::new(), OnceLock::new()];
    POOLS[usize::from(whole)].get_or_init(|| {
        let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
        rayon::ThreadPoolBuilder::new().num_threads((cores * 3 / 4).clamp(1, cores.saturating_sub(1).max(1))).build().expect("потоки")
    })
}

fn worker(jobs: Receiver<Job>, done: Sender<Done>, wanted: Arc<AtomicU64>) {
    let mut cache = [Cache::default(), Cache::default()];
    while let Ok(job) = jobs.recv() {
        // если накопилось, берём самое свежее
        let job = jobs.try_iter().last().unwrap_or(job);
        let t = std::time::Instant::now();
        let d = pool(matches!(job, Job::Whole(..))).install(|| match job {
            Job::Whole(g, draft, id) => {
                let stop = || wanted.load(Ordering::Relaxed) != id;
                Done { whole: true, id, layer: Layer::whole(&g, draft, &mut cache[usize::from(draft)], &stop) }
            }
            Job::Some(g, tags, per, cling) => Done { whole: false, id: 0, layer: Layer::some(&g, &tags, per, cling, creature::mesh::NEVER) },
        });
        if std::env::var_os("OSTOV_JOBS").is_some() {
            godot_print!(">> работа целиком={} готово={} за {:.0} мс, в начале {:?}", d.whole, d.layer.is_some(), t.elapsed().as_secs_f32() * 1e3, t);
        }
        if done.send(d).is_err() {
            return;
        }
    }
}

/// Тело дикого зверя: сетки и то, что считается с формы, чтобы главному потоку не пришлось.
struct Brood {
    genome: Genome,
    layer: Layer,
    shape: Creature,
    frames: Frames,
}

/// Готовый зверь под номером, см. `Sculptor::preset`.
fn ready_made(i: i64) -> Genome {
    match i {
        3 => zoo::blob(),
        4..=8 => creature::wild::more()[i as usize - 4].clone(),
        9 => creature::wild::flyer().clone(),
        10..=12 => creature::wild::dressed()[i as usize - 10].clone(),
        13..=18 => zoo::freaks()[i as usize - 13].clone(),
        20..=27 => creature::species::species(i as usize - 20).clone(),
        40..=47 => creature::species::cub(i as usize - 40).clone(),
        _ => zoo::all()[i.rem_euclid(3) as usize].clone(),
    }
}

/// Тела диких зверей строит один поток на всю игру, по одному: спешить некуда, а кадру нужны ядра.
fn brood(preset: i64) -> Receiver<Brood> {
    static QUEUE: OnceLock<Mutex<Sender<(i64, Sender<Brood>)>>> = OnceLock::new();
    let queue = QUEUE.get_or_init(|| {
        let (jobs, inbox) = channel::<(i64, Sender<Brood>)>();
        std::thread::Builder::new().name("стадо".into()).spawn(move || {
            let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
            let pool = rayon::ThreadPoolBuilder::new().num_threads((cores / 2).max(1)).build().expect("потоки");
            while let Ok((i, to)) = inbox.recv() {
                let made = pool.install(|| {
                    // и сами описания считаются здесь: в первый раз это долго
                    let mut g = ready_made(i);
                    g.name();
                    let shape = Creature::like(&g, SHAPE, None);
                    Brood { frames: shape.frames(), shape, layer: Layer::wild(&g), genome: g }
                });
                // зверя могли убрать, пока он строился
                let _ = to.send(made);
            }
        }).expect("поток");
        Mutex::new(jobs)
    });
    let (to, from) = channel();
    let _ = queue.lock().unwrap().send((preset, to));
    from
}

/// Потоки одного тела. Появляются с первой работой: диким зверям они не нужны никогда.
struct Crew {
    whole: Sender<Job>,
    some: Sender<Job>,
    done: Receiver<Done>,
}

impl Crew {
    fn new(wanted: &Arc<AtomicU64>) -> Crew {
        let (outbox, done) = channel();
        let run = |name: &str| {
            let (jobs, inbox) = channel();
            let (outbox, wanted) = (outbox.clone(), wanted.clone());
            std::thread::Builder::new().name(name.into()).spawn(move || worker(inbox, outbox, wanted)).expect("поток");
            jobs
        };
        Crew { whole: run("тело"), some: run("части"), done }
    }
}

/// Что под мышью: место в покое и в нынешней позе.
struct Struck {
    rest: Vec3,
    pos: Vec3,
    normal: Vec3,
    whose: Whose,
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
    /// Бирки её самой и всего, что на ней сидит.
    family: Vec<u16>,
    /// Новую часть строим заранее, пока её ещё несут от лотка.
    sample: Option<Genome>,
    grown: f32,
    /// Обычно с парой на другой стороне или ровно посередине.
    pairs: bool,
    now: Option<usize>,
    /// На левой ли стороне её сейчас держат: после посадки ручки должны быть там же.
    left: bool,
}

/// Тело, которое сейчас показано: по нему ходят кости, ручки и мышь.
#[derive(Clone)]
struct Shown {
    genome: Genome,
    shape: Rc<Creature>,
    frames: Rc<Frames>,
}

impl Shown {
    fn new(g: &Genome, old: Option<&Creature>) -> Shown {
        let shape = Creature::like(g, SHAPE, old);
        Shown { genome: g.clone(), frames: Rc::new(shape.frames()), shape: Rc::new(shape) }
    }
}

/// Одно тело: описание, лепка, история и сетка из рабочего потока.
#[derive(GodotClass)]
#[class(base = RefCounted)]
struct Sculptor {
    studio: Studio,
    crew: Option<Crew>,
    /// Заказанное тело дикого зверя.
    brood: Option<Receiver<Brood>>,
    /// Живёт на чужой готовой сетке: свою строить не надо, пока его не начали лепить.
    twin: bool,
    /// Номер последнего заказа на всё тело: остальные брошены.
    wanted: Arc<AtomicU64>,
    /// Тело, которое сейчас строится целиком.
    building: Option<(Genome, bool)>,
    busy_some: bool,
    /// 0: зверь целиком, 1: части, которые изменились с тех пор.
    layers: [Option<Arc<Layer>>; 2],
    coming: [Option<Arc<Layer>>; 2],
    holds: [Vec<Hold>; 2],
    /// Бирки частей, которым нужен свой слой: изменились или вот-вот изменятся.
    dirty: Vec<u16>,
    /// Те из них, что уже не такие, как на теле. Только они и видны отдельно: пока часть просто взяли,
    /// показывать её вторым слоем поверх такой же незачем.
    moved: Vec<u16>,
    now: Shown,
    /// Зверь уже совсем другой: прежнего не гнём, а ждём нового.
    frozen: bool,
    quiet: f32,
    /// Форма прежняя, поменялась только краска.
    wet_paint: Cell<bool>,
    walker: Walker,
    carry: Option<Carry>,
    /// За эту часть взялись: она заранее живёт отдельным слоем, чтобы с первого же движения не тянуть кожу тела.
    held: u16,
    /// Насколько кожа туловища растянута против той формы, для которой её строили.
    strain: f32,
    gaze: Vec2,
    /// Форма тела в начале жеста.
    start: RefCell<Option<Shown>>,
}

#[godot_api]
impl IRefCounted for Sculptor {
    fn init(_: Base<RefCounted>) -> Self {
        thread_local!(static FIRST: Shown = Shown::new(Studio::default().genome(), None));
        let studio = Studio::default();
        // первое тело у всех одно, и считать его каждому заново незачем
        let now = FIRST.with(Shown::clone);
        Sculptor {
            studio, crew: None, brood: None, twin: false, wanted: Arc::new(AtomicU64::new(0)), building: None, busy_some: false, layers: [None, None], coming: [None, None], holds: [vec![], vec![]], dirty: vec![], moved: vec![],
            now, frozen: true, quiet: 1.0, wet_paint: Cell::new(true), walker: Walker::new(Rest::default()), carry: None, held: 0, strain: 0.0, gaze: Vec2::ZERO, start: RefCell::new(None),
        }
    }
}

impl Sculptor {
    fn bones(&self) -> &[Affine3A] {
        &self.walker.bones
    }

    fn crew(&mut self) -> &Crew {
        let wanted = &self.wanted;
        self.crew.get_or_insert_with(|| Crew::new(wanted))
    }

    fn after(&mut self, changed: bool) -> bool {
        if changed {
            self.changed();
        }
        changed
    }

    fn change(&mut self, f: impl FnOnce(&Genome) -> Genome) -> bool {
        let c = self.studio.change(f);
        self.after(c)
    }

    /// Тело стало другим: сетка, которая есть, сразу переезжает на него.
    fn changed(&mut self) {
        self.wet_paint.set(true);
        self.twin = false;
        self.quiet = 0.0;
        // то, что строилось для прежнего тела, больше не нужно
        let want = self.carry.as_ref().map_or(self.studio.genome(), |c| &c.bare);
        // а если кожа уже сильно растянута, сгодится и то, что было мгновение назад
        if !self.stretched() && self.building.as_ref().is_some_and(|(g, _)| !g.same_shape(want)) {
            self.wanted.fetch_add(1, Ordering::Relaxed);
            self.building = None;
        }
        // вернулись к тому же телу, что уже показано: новой сетки не будет, ждать её нечего
        if self.frozen && self.layers[0].as_ref().is_some_and(|l| l.genome.same_shape(self.studio.genome())) {
            self.frozen = false;
        }
        self.settle();
    }

    /// Тянут так далеко, что прежняя сетка не годится, хотя рука ещё не остановилась.
    fn stretched(&self) -> bool {
        self.strain > 1.0 && self.studio.busy() && !self.frozen
    }

    /// Зверя подменили целиком: гнуть старую сетку под нового незачем.
    fn swapped(&mut self) {
        self.frozen = self.layers[0].is_some();
        // что уже построено или строится для прежнего зверя, новому не надевают
        self.coming = [None, None];
        self.changed();
        if self.frozen {
            self.wanted.fetch_add(1, Ordering::Relaxed);
            self.building = None;
        }
    }

    /// Приводит показ к нынешнему описанию.
    fn settle(&mut self) {
        let g = self.studio.genome();
        if self.frozen && self.layers[0].is_some() {
            return;
        }
        if self.now.genome != *g || self.now.shape.tags.iter().zip(&g.pieces).any(|(a, b)| *a != b.tag.0) {
            self.now = Shown::new(g, Some(&self.now.shape));
        }
        self.dirty.clear();
        self.moved.clear();
        if let Some(b) = &self.layers[0] {
            for (i, p) in g.pieces.iter().enumerate() {
                let on = |all: &[u16]| p.on > 0 && all.contains(&g.pieces[p.on as usize - 1].tag.0);
                if on(&self.moved) || g.changed(i, &b.genome) != Change::Same {
                    self.moved.push(p.tag.0);
                }
                if on(&self.dirty) || p.tag.0 == self.held || self.moved.contains(&p.tag.0) {
                    self.dirty.push(p.tag.0);
                }
            }
        }
        if let Some(c) = &self.carry {
            for all in [&mut self.dirty, &mut self.moved] {
                all.extend(c.family.iter().filter(|t| !all.contains(t)).copied().collect::<Vec<_>>());
            }
        }
        if self.dirty.is_empty() {
            self.layers[1] = None;
        }
        let mut rest = Rest::new(g, &self.now.shape);
        if let Some(b) = &self.layers[0] {
            (rest.kilos, rest.heart, rest.nose) = (b.rest.kilos, b.rest.heart, b.rest.nose);
        }
        self.walker.adopt(rest);
        for k in 0..2 {
            self.holds[k] = self.layers[k].as_ref().map_or(vec![], |l| self.worn_by(k, l, &[]));
        }
        self.strain = self.layers[0].as_ref().map_or(0.0, |l| Creature::strain(&self.holds[0], &l.frames));
    }

    /// Надевает слой `k` на нынешнее тело. Каждую часть рисует только один слой. `family` не рисует никто.
    fn worn_by(&self, k: usize, l: &Layer, family: &[u16]) -> Vec<Hold> {
        let (now, moved) = (&self.now, &self.moved);
        let apart = self.layers[1].as_ref().map_or(&[][..], |l| &l.tags);
        if k == 0 {
            now.shape.fit(&now.frames, &l.frames, Sewn::Whole, &|t| family.contains(&t) || moved.contains(&t) && apart.contains(&t))
        } else if l.cling == Cling::Sewn {
            // кромка держится и за соседей: их кости остаются на месте, хотя самих соседей в этом слое нет
            now.shape.fit(&now.frames, &l.frames, Sewn::Rim, &|t| family.contains(&t) || l.tags.contains(&t) && !moved.contains(&t))
        } else {
            now.shape.fit(&now.frames, &l.frames, Sewn::No, &|t| family.contains(&t) || !moved.contains(&t))
        }
    }

    /// Как сейчас держать за тело части, которые строятся отдельно.
    fn cling(&self, here: &[u16]) -> Cling {
        let (g, base) = (self.studio.genome(), self.layers[0].as_ref());
        // у ноги кромка широкая: пока её несут, построенная для прошлого места торчала бы пластиной
        let long = here.iter().any(|t| g.piece(*t).is_some_and(|i| g.pieces[i].limb.is_some()));
        let light = if long { Cling::Air } else { Cling::Laid };
        match &self.carry {
            Some(c) if c.now.is_none() => Cling::Air,
            Some(_) => if self.quiet > STILL { Cling::Laid } else { light },
            // просто взяли: чаще всего её сейчас понесут
            None if here.iter().all(|t| !self.moved.contains(t)) => light,
            None if base.is_some_and(|b| here.iter().all(|t| g.piece(*t).is_some_and(|i| g.stays(i, &b.genome)))) => Cling::Sewn,
            None => Cling::Laid,
        }
    }

    fn order_whole(&mut self) {
        // пока часть в руке, готовим тело без неё: под ней должна быть целая кожа, а не заплата
        let g = self.carry.as_ref().map_or(self.studio.genome(), |c| &c.bare);
        let old = self.layers[0].as_ref();
        if let Some(b) = old.filter(|b| !b.draft)
            && b.genome.same_shape(g)
            && !self.frozen
        {
            return;
        }
        // впервые или подменили: сначала быстрая сетка, потом точная
        let draft = (self.frozen || self.stretched() && self.strain > 2.5) && !old.is_some_and(|b| b.draft && b.genome.same_shape(g));
        if self.building.as_ref().is_some_and(|b| b.1 == draft && b.0.same_shape(g)) || self.coming[0].is_some() || self.stretched() && self.building.is_some() {
            return;
        }
        // длину меха видно только на новом мехе, поэтому её не откладываем
        let coat = old.is_some_and(|b| b.genome.nodes == g.nodes && b.genome.pieces == g.pieces);
        let wait = if self.frozen { 0.0 } else if self.carry.is_some() { if self.layers[1].is_none() { f32::MAX } else { 0.0 } } else if self.studio.busy() && !coat && !self.stretched() { HELD } else if self.stretched() { 0.0 } else { LET };
        if self.quiet < wait {
            return;
        }
        let id = self.wanted.fetch_add(1, Ordering::Relaxed) + 1;
        self.building = Some((g.clone(), draft));
        let job = Job::Whole(g.clone(), draft, id);
        let _ = self.crew().whole.send(job);
    }

    fn order_some(&mut self) {
        let Some(base) = &self.layers[0] else { return };
        if self.dirty.is_empty() || self.busy_some || self.coming[1].is_some() || self.frozen {
            return;
        }
        let mut g = self.studio.genome();
        if let Some(c) = &self.carry
            && c.now.is_none()
        {
            // часть ещё не на теле: примеряем её на то место, куда она чаще всего и просится
            let Some(s) = &c.sample else { return };
            g = s;
        }
        let here: Vec<u16> = self.dirty.iter().filter(|t| g.piece(**t).is_some()).copied().collect();
        let old = self.layers[1].as_ref();
        let need = here.iter().map(|t| match old {
            Some(l) if l.tags.contains(t) => g.changed(g.piece(*t).unwrap(), &l.genome),
            _ => Change::Reshaped,
        }).max().unwrap_or(Change::Same);
        // нога на новом месте другой длины, её подгоняем на ходу; мелочь едет сама, а кромку поправим, когда встанет
        let long = here.iter().any(|t| g.pieces[g.piece(*t).unwrap()].limb.is_some());
        let drift = old.is_some_and(|l| l.genome != *g);
        let cling = self.cling(&here);
        // пришитую кромку переезд порвал бы, а у той, что только прилетела, её ещё нет: такие меняем сразу
        let other = old.is_some_and(|l| l.cling != cling) && (need != Change::Same || cling != Cling::Air && self.quiet > STILL && !self.moved.is_empty());
        // пришитую поворачивают на месте: кожа между ней и телом каждый раз другая
        let sewn = cling == Cling::Sewn && need == Change::Moved;
        if need == Change::Reshaped || other || sewn || need == Change::Moved && long || (need == Change::Moved || drift) && self.quiet > STILL && self.carry.as_ref().is_none_or(|c| c.now.is_some()) {
            self.busy_some = true;
            let job = Job::Some(g.clone(), here, base.per, cling);
            let _ = self.crew().some.send(job);
        }
    }

    /// Луч по показанному: что под ним, со всеми изгибами позы. `family` будто снята с тела.
    fn strike(&self, o: Vec3, d: Vec3, family: &[u16], loose: f32) -> Option<Struck> {
        let mut best: Option<(f32, Struck)> = None;
        let mut all = vec![];
        for (k, l) in self.layers.iter().enumerate() {
            let Some(l) = l else { continue };
            if self.holds[k].is_empty() || k == 1 && !self.apart() {
                continue;
            }
            let own;
            let hold = if family.is_empty() { &self.holds[k] } else {
                own = self.worn_by(k, l, family);
                &own
            };
            let bones = posed(hold, self.bones());
            let ok = |w: Whose| k == 0 || !family.contains(&w.tag);
            for (net, both) in [(&l.skin, false), (&l.hard, true)] {
                if let Some((t, i, u, v)) = net.strike(&bones, o, d, &ok, both)
                    && best.as_ref().is_none_or(|b| t < b.0)
                {
                    let w = [1.0 - u - v, u, v];
                    let near = i[(0..3).max_by(|a, b| w[*a].total_cmp(&w[*b])).unwrap()];
                    let rest = (0..3).fold(Vec3::ZERO, |s, k| s + still(hold, &net.bind[i[k]], net.pos[i[k]]) * w[k]);
                    let normal = if both { -d } else { turned(&bones, &net.bind[near], net.normal[near]).normalize_or(-d) };
                    best = Some((t, Struck { rest, pos: o + d * t, normal, whose: net.whose[near] }));
                }
            }
            all.push((l, bones, hold.to_vec(), k));
        }
        for e in self.now.shape.eyes() {
            let tag = self.now.shape.tags[e.owner.part as usize - 1];
            if family.contains(&tag) {
                continue;
            }
            let c = moved(self.bones(), &e.bind, e.c);
            let along = (c - o).dot(d);
            let miss = (c - o - d * along).length();
            if miss < e.r {
                let t = along - (e.r * e.r - miss * miss).sqrt();
                if best.as_ref().is_none_or(|b| t < b.0 + e.r * 0.3) {
                    best = Some((t, Struck { rest: e.c + e.look * e.r, pos: o + d * t, normal: (o + d * t - c).normalize_or(-d), whose: Whose { tag, flip: e.owner.flip } }));
                }
            }
        }
        if best.is_none() && loose > 0.0 {
            // мимо тонкой лапы можно слегка промахнуться и всё равно попасть
            let mut least = loose;
            for (l, bones, hold, k) in &all {
                if let Some((miss, i)) = l.skin.graze(bones, o, d, &|w| *k == 0 || !family.contains(&w.tag), least) {
                    least = miss;
                    let n = &l.skin;
                    best = Some((0.0, Struck { rest: still(hold, &n.bind[i], n.pos[i]), pos: moved(bones, &n.bind[i], n.pos[i]), normal: turned(bones, &n.bind[i], n.normal[i]).normalize_or(-d), whose: n.whose[i] }));
                }
            }
        }
        best.map(|b| b.1)
    }

    /// Чья это точка в теле `g`. Если части там нет, то чья она под ней.
    fn owner_in(&self, g: &Genome, w: Whose) -> Owner {
        let mut tag = w.tag;
        for _ in 0..creature::genome::PIECES {
            if tag == 0 {
                break;
            }
            if let Some(i) = g.piece(tag) {
                return Owner { part: i as u8 + 1, flip: w.flip };
            }
            let host = |g: &Genome| g.piece(tag).map(|i| g.pieces[i].on).map(|on| if on == 0 { 0 } else { g.pieces[on as usize - 1].tag.0 });
            tag = self.layers[0].as_ref().and_then(|l| host(&l.genome)).or_else(|| host(self.studio.genome())).unwrap_or(0);
        }
        Owner::default()
    }

    fn pick_up(&mut self, mut piece: Piece, from: Option<usize>, copy: bool) {
        self.studio.grab();
        let full = self.studio.genome().clone();
        let gone = match from {
            Some(i) if !copy => full.family_of(i),
            _ => vec![false; full.pieces.len()],
        };
        let new = from.is_none() || copy;
        if new {
            piece.tag = fresh_tag();
        }
        let bare = if gone.iter().any(|g| *g) { full.without(from.unwrap()) } else { full.clone() };
        let back = (0..full.pieces.len()).filter(|k| !gone[*k]).collect();
        let family = if new { vec![piece.tag.0] } else { (0..full.pieces.len()).filter(|k| gone[*k]).map(|k| full.pieces[k].tag.0).collect() };
        let sample = new.then(|| {
            let (u, dir) = match Self::design_group(piece.look as i64) {
                0..=3 => (0.4, Vec3::new(0.75, 0.55, 0.3)),
                4 => (full.hip as f32, Vec3::new(0.9, -0.3, 0.0)),
                _ => (full.chest as f32, Vec3::new(0.9, 0.3, 0.0)),
            };
            let size = if copy { piece.size } else { full.natural_size(piece.look, 0, u) };
            full.with_piece(Piece { on: 0, u, dir: dir.normalize(), out: 0.0, twin: true, size, ..piece }, full.nodes.len() / 2)
        });
        let shape = Creature::like(&bare, SHAPE, Some(&self.now.shape));
        let from = from.filter(|_| !copy);
        self.carry = Some(Carry { piece, from, bare, shape, back, family, sample, grown: 1.0, pairs: new && !copy || piece.twin || piece.dir.x.abs() < 1e-3, now: from, left: false });
        self.quiet = 0.0;
        self.settle();
    }

    fn solid_of(&self, c: &Creature, part: usize, flipped: bool) -> Option<Bind> {
        c.solids.iter().find(|s| s.piece == part && s.flip == flipped).or_else(|| c.solids.iter().find(|s| s.piece == part)).map(|s| if s.limb.is_some() { s.bind } else { s.own })
    }

    /// Форма тела в начале жеста: от неё считаются сустав и наклон.
    fn start_shape(&self) -> Rc<Creature> {
        let g = self.studio.start();
        let mut s = self.start.borrow_mut();
        if s.as_ref().is_none_or(|s| s.genome != *g) {
            *s = Some(Shown::new(g, Some(&self.now.shape)));
        }
        s.as_ref().unwrap().shape.clone()
    }

    fn part_tag(&self, i: i64) -> u16 {
        self.studio.genome().pieces.get(i.max(0) as usize).map_or(0, |p| p.tag.0)
    }
}

/// Место точки на нынешнем теле в покое.
fn still(hold: &[Hold], b: &Bind, p: Vec3) -> Vec3 {
    (0..4).filter(|i| b.share[*i] > 0.0).fold(Vec3::ZERO, |s, i| s + hold[b.bone[i] as usize].map.transform_point3(p) * b.share[i])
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
            let old = self.studio.genome().clone();
            self.studio.show(g);
            let g = self.studio.genome();
            // тот же зверь, только подправленный, или уже другой
            let kin = g.pieces.iter().filter(|p| old.piece(p.tag.0).is_some()).count();
            if kin * 2 < g.pieces.len().max(old.pieces.len()) || g.nodes.len().abs_diff(old.nodes.len()) > 3 { self.swapped() } else { self.changed() }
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
    fn can_vertebra(&self, add: bool) -> bool {
        self.studio.genome().can_vertebra(add)
    }

    /// Добавляет позвонок рядом с `i` или убирает его. Возвращает номер нового или ближайшего.
    #[func]
    fn change_vertebra(&mut self, i: i64, add: bool) -> i64 {
        let (now, changed) = self.studio.vertebra(i.max(0) as usize, add);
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
        let c = self.studio.change(|_| Genome::wild(seed as u64));
        self.swapped();
        c
    }

    #[func]
    fn start_over(&mut self) -> bool {
        self.studio.release();
        let c = self.studio.change(|_| Genome::starter());
        self.swapped();
        c
    }

    /// Ставит готового зверя: 0 пушистый, 1 чешуйчатый, 2 голенастый, 3 голый комочек, 4..8 многоног, толстокожий, бегун, прыгун, змей, 9 птеродактиль, 10 жар-птица, 11 гривастый, 12 панцирник, 20..27 дикие виды из `species`, 40..47 их детёныши.
    #[func]
    fn preset(&mut self, i: i64) -> bool {
        self.studio.release();
        let c = self.studio.change(|_| ready_made(i));
        self.swapped();
        c
    }

    /// Открывает сохранённого зверя как обычную правку: прежний вернётся по «Отменить».
    #[func]
    fn bring(&mut self, bytes: PackedByteArray) -> bool {
        let Some(g) = Genome::from_bytes(bytes.as_slice()) else { return false };
        self.studio.release();
        let c = self.studio.change(|_| g.clone());
        self.swapped();
        c
    }

    #[func]
    fn undo(&mut self) -> bool {
        self.step_back(|s| s.undo())
    }

    #[func]
    fn redo(&mut self) -> bool {
        self.step_back(|s| s.redo())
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
        let Some(s) = self.strike(inn(from), inn(dir).normalize_or(Vec3::Z), &[], 0.005) else { return d };
        let o = self.owner_in(self.studio.genome(), s.whose);
        d.set("part", o.part as i64 - 1);
        d.set("flip", o.flip);
        d.set("pos", out(s.pos));
        d.set("normal", out(s.normal));
        if o.part == 0 {
            let (u, v, _) = self.now.shape.place(0, s.rest);
            d.set("node", u);
            d.set("up", v.y.clamp(-1.0, 1.0));
        }
        d
    }

    /// Бирка части: по ней её узнают шейдеры.
    #[func]
    fn tag_of(&self, i: i64) -> i64 {
        if i < 0 { -1 } else { self.part_tag(i) as i64 }
    }

    /// Коробка вокруг всех частей без самого туловища: для картинок лотка.
    #[func]
    fn parts_box(&self) -> Aabb {
        let Some(l) = &self.layers[0] else { return Aabb::default() };
        let all = [&l.skin, &l.hard].into_iter().flat_map(|n| n.index.iter().map(|i| *i as usize).filter(|i| n.whose[*i].tag > 0).map(|i| n.pos[i]));
        let (lo, hi) = all.fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(p), b.max(p)));
        if lo.x > hi.x { Aabb::default() } else { Aabb::from_position_end(out(lo), out(hi)) }
    }

    /// Докуда части тянутся в сторону `way`, в осях зверя: чтобы поставить деталь на полку, а не повесить над ней.
    #[func]
    fn reach_to(&self, way: Vector3, trim: Vector4) -> f32 {
        let Some(l) = &self.layers[0] else { return 0.0 };
        let d = inn(way);
        let cut = Vec3::new(trim.x, trim.y, trim.z);
        let eyes = self.now.shape.eyes().iter().map(|e| e.c.dot(d) + e.r).fold(f32::MIN, f32::max);
        [&l.skin, &l.hard].into_iter().flat_map(|n| n.index.iter().map(|i| *i as usize).filter(|i| n.whose[*i].tag > 0 && n.pos[*i].dot(cut) >= trim.w).map(|i| n.pos[i].dot(d))).fold(eyes, f32::max)
    }

    /// Цела ли показанная сетка: всё ли считается, нет ли растянутых треугольников и оторванных частей.
    /// Пусто, если цела, иначе слово о худшем. Только для проверок: перебирает все точки.
    #[func]
    fn health(&self) -> GString {
        let mut worst = (0.0f32, String::new());
        let mut blame = |much: f32, what: String| {
            if much > worst.0 {
                worst = (much, what);
            }
        };
        for (k, l) in self.layers.iter().enumerate() {
            let k0 = k;
            let Some(l) = l else { continue };
            if self.holds[k].is_empty() || k == 1 && !self.apart() {
                continue;
            }
            let bones = posed(&self.holds[k], self.bones());
            for (name, n) in [("кожа", &l.skin), ("рог", &l.hard)] {
                let at: Vec<Vec3> = n.pos.iter().zip(&n.bind).map(|(p, b)| moved(&bones, b, *p)).collect();
                for t in n.index.chunks(3) {
                    let [a, b, c] = [0, 1, 2].map(|i| t[i] as usize);
                    let long = at[a].distance(at[b]).max(at[b].distance(at[c])).max(at[c].distance(at[a]));
                    // край убранной части затягивает дыру под собой, это не разрыв
                    let shut = [a, b, c].iter().any(|i| (0..4).any(|k| n.bind[*i].share[k] > 0.0 && self.holds[k0].get(n.bind[*i].bone[k] as usize).is_some_and(Hold::shut)));
                    let much = if shut { 0.45 } else { 0.10 };
                    let was = n.pos[a].distance(n.pos[b]).max(n.pos[b].distance(n.pos[c])).max(n.pos[c].distance(n.pos[a]));
                    if !long.is_finite() {
                        blame(1e9, format!("{name} слоя {k}: не число, часть {}", n.whose[a].tag));
                    } else if long > if [a, b, c].iter().all(|i| n.whose[*i].tag == 0) { was * 12.0 } else { 0.0 } && long > much + was * 4.0 {
                        blame(long, format!("{name} слоя {k}: треугольник {long:.2} м вместо {was:.3}, {} | {}", kinds(&n.whose, &n.bind, [a, b, c]), [a, b, c].map(|i| format!("{}{} {:?} {:.2?}", n.whose[i].tag, if n.whose[i].flip { "л" } else { "" }, n.pos[i].to_array(), &n.bind[i])).join(" ; ")));
                    }
                }
                // конечность не дальше от своего корня, чем её длина
                for s in &self.now.shape.solids {
                    let Some(limb) = s.limb else { continue };
                    let tag = self.now.shape.tags[s.piece];
                    let r = &self.walker.rest.limbs[limb];
                    let long = r.long() + r.ankle.distance(r.ball).max(0.0) + r.ball.distance(r.toe);
                    let hip = self.bones()[creature::rig::LIMB + limb * creature::rig::PER_LIMB].transform_point3(r.hip);
                    let far = at.iter().zip(&n.whose).zip(&n.bind).filter(|((_, w), b)| w.tag == tag && w.flip == s.flip && !self.holds[k0].get(b.bone[0] as usize).is_some_and(Hold::shut)).map(|((p, _), _)| p.distance(hip)).fold(0.0, f32::max);
                    if far > long * 1.35 + 0.18 {
                        let i = (0..at.len()).filter(|i| n.whose[*i].tag == tag && n.whose[*i].flip == s.flip).max_by(|a, b| at[*a].distance(hip).total_cmp(&at[*b].distance(hip))).unwrap();
                        blame(far, format!("{name} слоя {k}: конечность {tag} ушла на {far:.2} м при длине {long:.2}, стоит {} на {:?} бедро {:.2?} точка {:.2?} была {:.2?} {:?} мера {:?} номер {limb}, бирки {:?}", r.stand, r.host, hip.to_array(), at[i].to_array(), n.pos[i].to_array(), n.bind[i], self.holds[k][n.bind[i].bone[0] as usize], self.now.shape.solids.iter().map(|s| (self.now.shape.tags[s.piece], s.flip, s.limb)).collect::<Vec<_>>()));
                    }
                }
            }
        }
        for (i, b) in self.bones().iter().enumerate() {
            if !b.is_finite() {
                blame(1e9, format!("кость {i}: не число"));
            }
        }
        if worst.0 > 0.0 {
            if worst.1.contains("нога") {
                for s in &self.now.shape.solids {
                    let (Some(n), creature::creature::Body::Limb(r)) = (s.limb, &self.now.shape.grown[s.piece].body) else { continue };
                    if worst.1.contains(&format!("нога{n}.")) {
                        let h: Vec<_> = (0..4).map(|k| { let b = self.bones()[creature::rig::LIMB + n * creature::rig::PER_LIMB + k]; b.transform_point3([r.hip, r.knee, r.ankle, r.ball][k] * Vec3::new(if s.flip { -1.0 } else { 1.0 }, 1.0, 1.0)).to_array() }).collect();
                        worst.1 += &format!(" <нога{n} бирка {} толщина {:.2} {:.2} стопа {:.2}: {:.2?} сейчас {h:.2?}>", self.now.shape.tags[s.piece], r.limb.thick, r.limb.thin, r.limb.foot, [r.hip, r.knee, r.ankle, r.ball, r.toe].map(|p| p.to_array()));
                    }
                }
            }
            if worst.1.contains("мелочь") {
                for (k, l) in self.walker.rest.loose.iter().enumerate() {
                    let (o, b) = (self.bones()[l.own], self.bones()[creature::rig::LOOSE + k]);
                    worst.1 += &format!(" <{} {} корень {:.2?} кончик {:.2?} стройность {:.2}: своя {:.2?} мягкая {:.2?}>", l.tag, l.side, l.root.to_array(), l.tip.to_array(), l.slim, o.transform_point3(l.tip).to_array(), b.transform_point3(l.tip).to_array());
                }
            }
            worst.1 += &format!(" [грязные {:?}, слой 1 {:?}, тот же {}, тянет {:.2}, жду {} {} {}, замер {}, рука {}]", self.dirty, self.layers[1].as_ref().map(|l| l.tags.clone()), self.layers[1].as_ref().is_some_and(|l| l.genome == *self.studio.genome()), self.strain, self.busy_some, self.building.is_some(), self.studio.busy(), self.frozen, self.carry.is_some());
        }
        GString::from(worst.1.as_str())
    }

    /// Докуда всё тело тянется в сторону `way`, в осях зверя.
    #[func]
    fn span_to(&self, way: Vector3) -> f32 {
        let d = inn(way);
        self.layers[0].as_ref().map_or(0.0, |l| l.skin.pos.iter().map(|p| p.dot(d)).fold(0.0, f32::max))
    }

    /// Треугольников в самих деталях: кожа и твёрдое. По ним видно, сколько стоят живые полки.
    #[func]
    fn part_weight(&self) -> i64 {
        let Some(l) = &self.layers[0] else { return 0 };
        [&l.skin, &l.hard].into_iter().map(|n| n.index.chunks(3).filter(|t| n.whose[t[0] as usize].tag > 0).count() as i64).sum()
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

    /// Взялись за часть `i` или отпустили её, если меньше нуля.
    #[func]
    fn hold(&mut self, i: i64) {
        let tag = self.studio.genome().pieces.get(i as usize).filter(|_| i >= 0).map_or(0, |p| p.tag.0);
        if tag != self.held {
            self.held = tag;
            self.settle();
        }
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
        if self.frozen {
            return false;
        }
        let Some(mut c) = self.carry.take() else { return false };
        let both = c.pairs != other;
        let (o, d) = (inn(from), inn(dir).normalize_or(Vec3::Z));
        let full = self.studio.start().clone();
        // целимся в тело без этой части: иначе она закрывала бы место под собой
        let hit = self.strike(o, d, &c.family, REACH);
        let grown = c.grown;
        let on_body = hit.is_some();
        c.now = None;
        let next = match hit {
            None => c.bare.clone(),
            Some(h) => {
                c.left = h.rest.x < 0.0;
                let mut s: Spot = c.shape.spot_for(&c.bare, &c.piece, h.rest, self.owner_in(&c.bare, h.whose), both);
                // рот у самого кончика тела садится ровно на него и смотрит вперёд, в любом другом месте куда поднесли
                if both && c.piece.design().group == Group::Mouths && c.shape.at_tip(&c.bare, &s, h.rest) {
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
                        c.now = g.piece(p.tag.0);
                        match c.now {
                            Some(at) if grown != 1.0 => g.scaled(at, grown),
                            _ => g,
                        }
                    }
                }
            }
        };
        let same = c.now == self.carry.as_ref().and_then(|c| c.now);
        self.carry = Some(c);
        if !self.change(|_| next) && !same {
            self.settle();
        }
        on_body
    }

    /// Отпускает часть там, где она сейчас. Возвращает её номер или -1, если её выбросили.
    #[func]
    fn carry_end(&mut self) -> i64 {
        let now = self.carry.take().and_then(|c| c.now);
        self.studio.release();
        self.quiet = 0.0;
        self.settle();
        if now.is_some() {
            self.walker.poke(0.5);
        }
        now.map_or(-1, |n| n as i64)
    }

    /// На левой ли стороне сейчас часть, которую несут.
    #[func]
    fn carry_left(&self) -> bool {
        self.carry.as_ref().is_some_and(|c| c.left)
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
        let g = &self.now.genome;
        let c = &self.now.shape;
        let i = i.max(0) as usize;
        let (Some(p), Some(k)) = (g.pieces.get(i), c.grown.get(i)) else { return d };
        let flipped = if k.flips.contains(&flipped) { flipped } else { k.flips[0] };
        let Some(bind) = self.solid_of(c, i, flipped) else { return d };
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
            // бедро, колено, лишние суставы, щиколотка, стопа
            joints.push(at(r.hip, &bind));
            for (k, q) in [r.knee].iter().chain(r.middle()).enumerate() {
                joints.push(at(*q, &Bind::limb(n, r.bone(k + 1))));
            }
            joints.push(at(r.ankle, &Bind::limb(n, 1)));
            joints.push(at(if r.limb.stand { r.ball } else { r.toe }, &Bind::limb(n, 2)));
            d.set("stand", r.limb.stand);
        }
        d.set("joints", &joints);
        d.set("flip", flipped);
        d
    }

    /// Тянет сустав: 1 колено, дальше лишние, если есть, щиколотка или запястье и стопа. `by`: насколько от начала жеста.
    #[func]
    fn bend(&mut self, i: i64, flipped: bool, joint: i64, by: Vector3) -> bool {
        let start = self.studio.start().clone();
        let c = self.start_shape();
        let Some(creature::creature::Body::Limb(r)) = c.grown.get(i as usize).map(|k| &k.body) else { return false };
        let extra = r.middle().len() as i64;
        let (from, j) = match joint {
            1 => (r.knee, Joint::Knee),
            k if k > 1 && k < 2 + extra => (r.mids[k as usize - 2], Joint::Mid(k as u8 - 2)),
            k if k == 2 + extra => (r.ankle, Joint::Ankle),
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
        let c = self.start_shape();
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

    /// Толщина одного места ноги: 0 у тела, дальше лишние суставы, если есть, щиколотка и стопа.
    #[func]
    fn thicken(&mut self, i: i64, at: i64, by: f32) -> bool {
        self.change(|g| {
            g.tweak(i.max(0) as usize, |p| {
                if let Some(l) = &mut p.limb {
                    let extra = l.extra as i64;
                    *match at { 0 => &mut l.thick, k if k > 0 && k <= extra => &mut l.mids[k as usize - 1].fat, k if k == 1 + extra => &mut l.thin, _ => &mut l.foot } *= by;
                }
            })
        })
    }

    /// Сколько суставов между телом и щиколоткой. Ноль: это не нога и не рука.
    #[func]
    fn joints(&self, i: i64) -> i64 {
        self.studio.genome().joints(i.max(0) as usize) as i64
    }

    #[func]
    fn most_joints() -> i64 {
        *creature::stick::JOINTS.end() as i64
    }

    /// Добавляет или убирает суставы: остальные стоят, где стояли.
    #[func]
    fn set_joints(&mut self, i: i64, count: i64) -> bool {
        let (c, start) = (self.start_shape(), self.studio.start().clone());
        self.change(|_| c.jointed(&start, i.max(0) as usize, count.max(1) as usize))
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
        self.settle();
    }

    /// Ближайшая к лучу конечность: её номер или -1.
    #[func]
    fn limb_near(&self, from: Vector3, dir: Vector3) -> i64 {
        let c = &self.now.shape;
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

    /// Раздел лотка: 0 глаза, 1 рты, 2 уши, 3 рога, 4 ноги, 5 руки, 6 стопы и кисти, 7 шипы и панцири, 8 плавники и хвосты, 9 перья и гривы.
    #[func]
    fn design_group(look: i64) -> i64 {
        design(look as u8).map_or(-1, |d| match d.group {
            Group::Eyes => 0, Group::Mouths => 1, Group::Ears => 2, Group::Horns => 3, Group::Legs => 4, Group::Arms => 5, Group::Ends => 6, Group::Spikes => 7, Group::Fins => 8, Group::Plumes => 9,
        })
    }

    /// Ставит комочек с одной частью: с него снимают картинку для лотка.
    #[func]
    fn sample(&mut self, look: i64) {
        if look < 0 {
            self.studio.show(zoo::blob());
            return self.swapped();
        }
        let mut b = zoo::blob();
        if [48, 49, 50, 51].contains(&look) || Self::design_group(look) == 7 {
            // ряду нужна спина подлиннее
            b.nodes.iter_mut().for_each(|n| (n.at.x, n.half_w, n.half_h) = (n.at.x * 1.9, n.half_w * 0.62, n.half_h * 0.62));
        }
        let natural = |u| b.natural_size(look as u8, 0, u);
        let arm = natural(1.5) * 2.0;
        if Self::design_group(look) == 5 {
            // рука сгибается вперёд вдоль бока: в толстом комочке утонули бы пальцы
            b.nodes.iter_mut().for_each(|n| (n.half_w, n.half_h) = (n.half_w * 0.30, n.half_h * 0.30));
        }
        let (u, dir) = match Self::design_group(look) {
            9 if look == 52 || look == 67 => (1.0, Vec3::new(0.0, 1.0, 0.0)),
            9 => (1.5, Vec3::Y),
            0 => (1.2, Vec3::new(1.0, 0.25, 0.0)),
            1 => (0.0, Vec3::Z),
            2 | 3 => (1.0, Vec3::new(0.55, 0.85, 0.0)),
            5 => (0.25, Vec3::new(0.95, -0.3, 0.0)),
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
            let p = match Self::design_group(look) {
                7 if look >= 53 => Piece { tune: [1.0, 0.6, 0.5, 0.5], size: p.size * 1.2, ..p },
                9 if look < 50 => Piece { tune: [0.88, 0.5, 0.5, 0.5], ..p },
                7 => Piece { tune: [0.88, 0.5, 0.5, 0.5], size: p.size * 1.5, ..p },
                5 => Piece { size: arm, ..p },
                4 => Piece { size: p.size * 1.3, ..p },
                _ => p,
            };
            b.with_piece(p, 1)
        };
        self.studio.show(g);
        self.swapped();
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
                "palette" => {
                    let i = i.max(0) as usize;
                    // после готовых наборов идут окрасы диких видов
                    let Some(k) = i.checked_sub(zoo::PALETTES.len()).filter(|k| *k < creature::species::SPECIES) else { return g.with_palette(i) };
                    let (mut g, h) = (g.clone(), creature::species::species(k).hide);
                    (g.hide.back, g.hide.belly, g.hide.accent, g.hide.mark) = (h.back, h.belly, h.accent, h.mark);
                    return g;
                }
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

    /// Готовые сочетания красок: спина, живот, яркое, рисунок на каждое. Последние восемь сняты с диких видов.
    #[func]
    fn palettes() -> PackedColorArray {
        let wild = (0..creature::species::SPECIES).map(|i| creature::species::species(i).hide).map(|h| [h.back, h.belly, h.accent, h.mark]);
        zoo::PALETTES.iter().copied().chain(wild).flatten().map(|v| Color::from_rgba8(v[0], v[1], v[2], 255)).collect()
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
        // узор держится той сетки, что показана, поэтому и длина её
        d.set("body_length", self.layers[0].as_ref().map_or(g.length(), |l| l.genome.length()));
        d
    }

    /// Правда один раз после перекраски без новой сетки.
    #[func]
    fn repainted(&self) -> bool {
        self.wet_paint.take()
    }

    // --- показ

    /// Такт показа: забирает готовое у рабочих потоков и заказывает новое. Звать раз в кадр.
    #[func]
    fn tick(&mut self, dt: f32) {
        self.quiet += dt;
        if self.twin {
            return;
        }
        while let Some(d) = self.crew.as_ref().and_then(|c| c.done.try_recv().ok()) {
            if d.whole {
                // брошенная работа отчитывается уже после того, как заказана новая: та ещё идёт,
                // и заказать её второй раз значит бросить и её, и так без конца
                if d.id == self.wanted.load(Ordering::Relaxed) {
                    self.building = None;
                } else if self.frozen {
                    // тело прежнего зверя новому не подойдёт
                    continue;
                }
            } else {
                self.busy_some = false;
                if self.frozen {
                    continue;
                }
            }
            if let Some(l) = d.layer {
                self.coming[usize::from(!d.whole)] = Some(Arc::new(l));
            }
        }
        self.order_whole();
        self.order_some();
    }

    /// Следующий кусок сетки для видеокарты: по одному за раз, чтобы кадр не дёргался. Пусто, если нести нечего.
    #[func]
    fn next_piece(&mut self) -> VarDictionary {
        let mut d = VarDictionary::new();
        if self.twin {
            return d;
        }
        // изменившиеся части важнее: на них сейчас смотрят
        for k in [1, 0] {
            let Some(l) = &self.coming[k] else { continue };
            let (next, left, first) = {
                let mut r = l.ready.lock().unwrap();
                let all = r.len();
                (r.pop(), r.len(), all == l.lots)
            };
            // начало нового слоя: недонесённые куски прежнего больше не нужны
            d.set("first", first);
            d.set("layer", k as i64);
            d.set("last", left == 0);
            d.set("box", Aabb::from_position_end(out(l.lo), out(l.hi)));
            if let Some((kind, s)) = next {
                d.set("kind", match kind { Kind::Skin => 0, Kind::Hard => 1, Kind::Fur => 2 });
                d.set("surface", &surface(&s));
            }
            return d;
        }
        d
    }

    /// Все куски слоя на месте: теперь показан он.
    #[func]
    fn worn(&mut self, layer: i64) {
        let k = layer.clamp(0, 1) as usize;
        self.layers[k] = self.coming[k].take();
        if k == 0 {
            self.frozen = false;
            self.wet_paint.set(true);
        }
        self.settle();
    }

    /// Нужен ли сейчас слой изменившихся частей.
    #[func]
    fn apart(&self) -> bool {
        self.layers[1].as_ref().is_some_and(|l| l.tags.iter().any(|t| self.moved.contains(t)))
    }

    /// Заказывает тело для диких зверей, номер как у `preset`: подробную сетку, среднюю и дальнюю разом. Куски отдаёт `litter`.
    #[func]
    fn breed(&mut self, preset: i64) {
        self.brood = Some(brood(preset));
        self.twin = true;
    }

    /// Следующий кусок заказанного тела: `kind` как у `next_piece`, `level` 0 вблизи, 1 средний, 2 дальний, `last`.
    /// Пусто, если ещё не построено или уже всё отдано. С первым куском тело готово к `twin_of`.
    #[func]
    fn litter(&mut self) -> VarDictionary {
        let mut d = VarDictionary::new();
        if let Some(b) = self.brood.as_ref().and_then(|b| b.try_recv().ok()) {
            self.brood = None;
            // не `show`: тот переименовал бы части под прежнее тело, и сетка перестала бы их узнавать
            self.studio.change(|_| b.genome.clone());
            (self.layers, self.twin) = ([Some(Arc::new(b.layer)), None], true);
            self.now = Shown { genome: b.genome, shape: Rc::new(b.shape), frames: Rc::new(b.frames) };
            self.frozen = false;
            self.settle();
        }
        let Some(l) = &self.layers[0] else { return d };
        // сперва простые: зверя уже можно показать вдали
        let (next, left) = {
            let (mut far, mut near) = (l.coarse.lock().unwrap(), l.ready.lock().unwrap());
            let next = far.pop().or_else(|| near.pop().map(|(k, s)| (0, k, s)));
            (next, far.len() + near.len())
        };
        let Some((level, kind, s)) = next else { return d };
        d.set("level", level as i64);
        d.set("kind", match kind { Kind::Skin => 0, Kind::Hard => 1, Kind::Fur => 2 });
        d.set("last", left == 0);
        d.set("box", Aabb::from_position_end(out(l.lo), out(l.hi)));
        d.set("surface", &surface(&s));
        d
    }

    /// Становится близнецом: сетка, форма и рамки общие, а ходит сам по себе, не в ногу. Сам себе близнецом быть не может. `false`, если у того тела ещё нет.
    #[func]
    fn twin_of(&mut self, other: Gd<Sculptor>) -> bool {
        let o = other.bind();
        let Some(l) = &o.layers[0] else { return false };
        if o.frozen {
            return false;
        }
        self.studio = Studio::default();
        self.studio.change(|_| l.genome.clone());
        self.layers = [Some(l.clone()), None];
        (self.coming, self.dirty, self.moved, self.carry, self.building, self.held) = ([None, None], vec![], vec![], None, None, 0);
        self.now = o.now.clone();
        self.holds = [o.holds[0].clone(), vec![]];
        self.strain = 0.0;
        (self.frozen, self.twin) = (false, true);
        self.wet_paint.set(true);
        let mut w = Walker::new(o.walker.rest.clone());
        static BORN: AtomicU64 = AtomicU64::new(0);
        w.stagger((BORN.fetch_add(1, Ordering::Relaxed) % 1000) as f32 * 0.618_034);
        self.walker = w;
        true
    }

    /// Шаг дикого зверя одним вызовом: землю под лапами берёт из карты высот, без лучей.
    #[func]
    fn stride_wild(&mut self, dt: f32, pos: Vector3, yaw: f32, vel: Vector3, air: bool, skeletons: Array<Rid>) {
        let d = Drive { pos: inn(pos), yaw, vel: inn(vel), air, look: self.gaze, desk: false, calm: false };
        let ground = self.lie_of_land(&d);
        self.walker.step(dt, &d, &ground);
        self.pose(skeletons);
    }

    /// Земля под точками `probes` из карты высот. Где под точкой может быть камень, там к высоте прибавлено 10000: туда нужен луч.
    #[func]
    fn lie(&self, pos: Vector3, yaw: f32, vel: Vector3) -> PackedFloat32Array {
        let d = Drive { pos: inn(pos), yaw, vel: inn(vel), ..Default::default() };
        // камни стоят на месте всегда: круги вокруг них считаем один раз
        static ROUND: OnceLock<Vec<(Vec2, f32)>> = OnceLock::new();
        let all = ROUND.get_or_init(|| world::land::stones().into_iter().map(|(p, size, ..)| (Vec2::new(p.x, p.z), size.x.max(size.z) * 0.62 + 0.03)).collect());
        let mid = Vec2::new(pos.x, pos.z);
        let here: Vec<_> = all.iter().filter(|(c, r)| c.distance_squared(mid) < (r + 4.0).powi(2)).collect();
        let near = |p: &Vec3| here.iter().any(|(c, r)| c.distance_squared(Vec2::new(p.x, p.z)) < r * r);
        self.lie_of_land(&d).into_iter().zip(self.walker.probes(&d)).map(|(y, p)| if near(&p) { y + 10_000.0 } else { y }).collect()
    }

    /// Его давно не считали или переставили: лапы встают под него, и пара шагов уже сделана.
    #[func]
    fn rouse(&mut self, pos: Vector3, yaw: f32, vel: Vector3) {
        self.walker.wake();
        for k in (1..=4).rev() {
            let (pos, vel) = (inn(pos), inn(vel));
            let d = Drive { pos: pos - vel * 0.08 * k as f32, yaw, vel, look: self.gaze, ..Default::default() };
            let ground = self.lie_of_land(&d);
            self.walker.step(0.08, &d, &ground);
        }
    }

    fn pose(&self, skeletons: Array<Rid>) {
        // прямо серверу: узел скелета раскладывает кость на поворот и размер и теряет перекос
        let mut server = RenderingServer::singleton();
        for (k, hold) in self.holds.iter().enumerate() {
            let (Some(l), Some(s)) = (&self.layers[k], skeletons.get(k)) else { continue };
            let used = creature::rig::OWN + l.rest.owns.len().min(creature::rig::OWNS);
            for (i, h) in hold.iter().enumerate().take(used) {
                // близнец не гнётся под чужую сетку: лишних костей ему не ставим
                if self.twin && l.used.binary_search(&(i as u8)).is_err() {
                    continue;
                }
                let b = h.pose(self.bones());
                let c = |v: creature::glam::Vec3A| Vector3::new(v.x, v.y, v.z);
                server.skeleton_bone_set_transform(s, i as i32, Transform3D::new(Basis::from_cols(c(b.matrix3.x_axis), c(b.matrix3.y_axis), c(b.matrix3.z_axis)), c(b.translation)));
            }
        }
    }

    /// Шаг походки: ставит кости скелетам обоих слоёв. `ground`: высота земли под точками из `probes`.
    #[func]
    #[allow(clippy::too_many_arguments)]
    fn stride(&mut self, dt: f32, pos: Vector3, yaw: f32, vel: Vector3, air: bool, ground: PackedFloat32Array, skeletons: Array<Rid>) {
        let d = Drive { pos: inn(pos), yaw, vel: inn(vel), air, look: self.gaze, desk: false, calm: false };
        self.walker.step(dt, &d, ground.as_slice());
        self.pose(skeletons);
    }

    /// Живёт на столе редактора: дышит, водит хвостом, смотрит. `calm`: его держат руками.
    #[func]
    fn idle(&mut self, dt: f32, calm: bool, skeletons: Array<Rid>) {
        self.walker.step(dt, &Drive { look: self.gaze, desk: true, calm, ..Default::default() }, &[]);
        self.pose(skeletons);
    }

    /// Подаёт голос: рот открыт, пока звучит.
    #[func]
    fn say(&mut self, much: f32, secs: f32) {
        self.walker.say(much, secs);
    }

    /// Злость и страх от 0 до 1: скалится, прижимает уши. Глаза берут сглаженное из `mood`.
    #[func]
    fn feel(&mut self, anger: f32, fear: f32) {
        self.walker.feel(anger, fear);
    }

    /// Долгая поза, всё от 0 до 1 и приходит плавно: рот на высоте `stoop_y` над землёй, лежит, без сознания, крадётся, пугает.
    #[func]
    fn set_pose(&mut self, stoop: f32, stoop_y: f32, lie: f32, limp: f32, crouch: f32, bristle: f32) {
        self.walker.ask = motion::Ask { stoop, stoop_y, lie, limp, crouch, bristle, ..self.walker.ask };
    }

    /// Сидит верхом на спине такой полуширины и в стольких метрах от земли. Отрицательная ширина: уже нет.
    #[func]
    fn set_saddle(&mut self, wide: f32, drop: f32) {
        self.walker.saddle = (wide >= 0.0).then_some((wide, drop));
    }

    /// Нагибается без усердия: не задирает зад, а берёт траву там, куда достал.
    #[func]
    fn set_easy(&mut self, much: f32) {
        self.walker.ask.easy = much;
    }

    /// Жуёт, а нагнувшись, ещё и рвёт траву.
    #[func]
    fn set_chew(&mut self, much: f32) {
        self.walker.ask.chew = much;
    }

    /// Спит: глаза закрыты, дышит глубоко, у лежачего голова на земле. Лечь просят отдельно, в `set_pose`.
    #[func]
    fn set_sleep(&mut self, much: f32) {
        self.walker.ask.sleep = much;
    }

    /// Жест: 0 песня, 1 поклон, 2 прыжок от радости, 3 отряхнуться, 4 голову набок, 5 топнуть.
    #[func]
    fn gesture(&mut self, kind: i64) {
        self.walker.gesture(u8::try_from(kind).unwrap_or(u8::MAX));
    }

    #[func]
    fn gesturing(&self) -> bool {
        self.walker.gesturing()
    }

    /// Насколько закрыты глаза: спит или без сознания.
    #[func]
    fn drowse(&self) -> f32 {
        self.walker.drowse()
    }

    #[func]
    fn mood(&self) -> Vector2 {
        let m = self.walker.mood();
        Vector2::new(m.x, m.y)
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

    /// Разгон и поворотливость против обычного зверя, и доля скорости: `grade` подъём дороги, `sunk` сколько его под водой.
    #[func]
    fn heft(&self, grade: f32, sunk: f32) -> Vector3 {
        let (a, b) = self.walker.nimble(sunk);
        Vector3::new(a, b, self.walker.climb(grade) * self.walker.wade(sunk))
    }

    /// Как стоит под своим весом: сдвиг стоп, наклон, крен, насколько лежит.
    #[func]
    fn stance(&self) -> Vector4 {
        let s = self.walker.stance;
        Vector4::new(s.under, s.tip, s.list, s.fall)
    }

    /// Твёрдое тело: капсулы в осях зверя, начало, конец и радиус, по 7 чисел.
    #[func]
    fn hull(&self) -> PackedFloat32Array {
        self.walker.hull().into_iter().flat_map(|(a, b, r)| [a.x, a.y, a.z, b.x, b.y, b.z, r]).collect()
    }

    /// Камень какой высоты зверь пропускает под собой, м.
    /// Насколько крылья поднимают этот вес: 0 крыльев нет, 1 летит легко.
    #[func]
    fn wings(&self) -> f32 {
        self.walker.lift()
    }

    #[func]
    fn set_flying(&mut self, on: bool) {
        self.walker.flight.on = on;
    }

    /// Тянет лапы вниз, за добычей.
    #[func]
    fn set_reach(&mut self, on: bool) {
        self.walker.flight.reach = on;
    }

    /// Середина между лапами в осях зверя. Без ног NAN.
    #[func]
    fn talons(&self) -> Vector3 {
        self.walker.talons().map_or(Vector3::new(f32::NAN, f32::NAN, f32::NAN), |p| Vector3::new(p.x, p.y, p.z))
    }

    /// Сколько махов вниз сделано: по ним звук.
    #[func]
    fn flaps(&self) -> i64 {
        self.walker.flight.beats as i64
    }

    #[func]
    fn clear(&self) -> f32 {
        self.walker.clear()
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
                End::Paw | End::Hand | End::Wing | End::Plume | End::Dragon | End::Web => 0.0,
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

    /// Бьёт: `n` который по счёту удар, `aim` куда, вбок от своего носа, рад, и на какой высоте над стопами, м (NAN без цели). Отдаёт, через сколько секунд можно снова.
    #[func]
    fn hit_out(&mut self, n: i64, aim: Vector2) -> f32 {
        self.walker.strike(n as u8, Vec2::new(aim.x, aim.y))
    }

    /// Кусает или клюёт: `n` и `aim` как у `hit_out`. Отдаёт, через сколько секунд можно снова.
    #[func]
    fn bite_out(&mut self, n: i64, aim: Vector2) -> f32 {
        self.walker.bite(n as u8, Vec2::new(aim.x, aim.y))
    }

    /// Есть ли руки: тогда удар всегда рукой.
    #[func]
    fn has_arms(&self) -> bool {
        self.walker.rest.limbs.iter().any(|l| l.arm())
    }

    /// Чем кусает: 3 клюв, 4 пасть, 5 хобот, 6 рта впереди нет.
    #[func]
    fn mouth(&self) -> i64 {
        use creature::rig::Chew;
        self.walker.rest.maw.map_or(6, |m| match m.chew {
            Chew::Beak => 3,
            Chew::Jaws => 4,
            Chew::Trunk => 5,
        })
    }

    /// Чем бьёт сейчас: 0 рука или лапа, 1 обе сверху, 2 хвост, 3 клюв, 4 пасть, 5 хобот, 6 только фыркнул, 7 крыло. Минус один: ничем.
    #[func]
    fn blow(&self) -> i64 {
        use motion::strike::Way;
        if !self.walker.blow.on { return -1 }
        match self.walker.blow.way {
            Way::Swipe | Way::Back => 0,
            Way::Slam => 1,
            Way::Tail => 2,
            Way::Wing => 7,
            Way::Peck => 3,
            Way::Snap => 4,
            Way::Whip => 5,
            Way::Huff => 6,
        }
    }

    /// Докуда вперёд от середины тела достаёт удар по цели на высоте `y` (NAN: всё равно), м.
    #[func]
    fn reach_out(&self, y: f32) -> f32 {
        motion::strike::reach(&self.walker.rest, y)
    }

    /// То же для укуса.
    #[func]
    fn bite_reach(&self, y: f32) -> f32 {
        motion::strike::bite_reach(&self.walker.rest, y)
    }

    /// Сила удара от 0 до 1.
    #[func]
    fn punch(&self) -> f32 {
        self.walker.punch()
    }

    /// Путь кулаков за кадр, по 12 чисел: конечность (минус один у головы), плечо, откуда, куда, радиус, дошёл ли до земли.
    #[func]
    fn cuts(&self) -> PackedFloat32Array {
        self.walker.cuts.iter().flat_map(|c| {
            let (a, b, t) = (c.root, c.from, c.to);
            [c.limb.map_or(-1.0, |i| i as f32), a.x, a.y, a.z, b.x, b.y, b.z, t.x, t.y, t.z, c.r, f32::from(c.low)]
        }).collect()
    }

    /// Рука упёрлась `early` секунд назад, на `hold` секунд всё застывает.
    #[func]
    fn bounce(&mut self, limb: i64, early: f32, hold: f32) {
        self.walker.bounce(usize::try_from(limb).ok(), early.max(0.0), hold.clamp(0.0, 0.2));
    }

    /// Получил удар: куда толкнуло, в осях зверя, и сила.
    #[func]
    fn jolt(&mut self, way: Vector3, power: f32) {
        self.walker.jolt(inn(way), power);
    }

    /// Расстояние от точки до зверя, как он сейчас стоит, и направление от него наружу. Всё в осях зверя.
    #[func]
    fn touch(&self, p: Vector3) -> Vector4 {
        let (far, n) = self.walker.touch(inn(p));
        Vector4::new(n.x, n.y, n.z, far)
    }

    /// Куда смотреть: точка в осях зверя. Голова поворачивается, глаза доводят.
    #[func]
    fn look_at(&mut self, to: Vector3) {
        let from = self.walker.rest.nodes.first().copied().unwrap_or(Vec3::Y);
        let d = inn(to) - from;
        let side = d.x.atan2(d.z.max(0.15 * d.length()));
        self.gaze = Vec2::new(side.clamp(-0.85, 0.85) * 0.75, (d.y.atan2(Vec2::new(d.x, d.z).length())).clamp(-0.5, 0.6) * 0.5);
    }

    /// Глаза для MultiMesh: место, цвет радужки и зрачок. `to`: на что смотрят, в осях зверя.
    #[func]
    fn eyes(&self, to: Vector3) -> PackedFloat32Array {
        if self.layers[0].is_none() {
            return PackedFloat32Array::new();
        }
        let eyes = self.now.shape.eyes();
        let mut v: Vec<f32> = Vec::with_capacity(eyes.len() * 16);
        for e in &eyes {
            let c = moved(self.bones(), &e.bind, e.c);
            let look = turned(self.bones(), &e.bind, e.look).normalize_or(Vec3::Z);
            let up = turned(self.bones(), &e.bind, e.up);
            // зрачок ходит за целью, но не уходит под веко
            let want = (inn(to) - c).normalize_or(look);
            let off = want - look * want.dot(look);
            let z = (look + off.clamp_length_max(1.0) * if want.dot(look) > -0.2 { 0.34 } else { 0.0 }).normalize_or(look);
            let x = up.cross(z).normalize_or(z.any_orthonormal_vector());
            let y = z.cross(x);
            let tint = self.now.genome.pieces.get(e.owner.part as usize - 1).map_or(e.tint, |p| p.tint);
            let (x, y, z) = (x * e.r, y * e.r, z * e.r);
            v.extend([x.x, y.x, z.x, c.x, x.y, y.y, z.y, c.y, x.z, y.z, z.z, c.z]);
            v.extend(tint.map(|t| t as f32 / 255.0));
            // с какой стороны у глаза переносица: по ней косо садится сердитое веко
            let inner = if e.c.x.abs() < 1e-3 { 0.0 } else if e.c.x > 0.0 { 1.0 } else { 2.0 };
            v.push(e.pupil as i32 as f32 + 4.0 * inner);
        }
        PackedFloat32Array::from(v.as_slice())
    }

    /// Зверя только что подменили, а нового тела ещё нет: лепить пока не на чем.
    #[func]
    fn waking(&self) -> bool {
        self.frozen
    }

    /// Показана ли точная сетка нынешнего тела, а не черновик.
    #[func]
    fn settled(&self) -> bool {
        !self.frozen
            && self.building.is_none()
            && self.coming.iter().all(Option::is_none)
            && (self.layers[1].is_none() || self.held != 0 && self.carry.is_none() && self.layers[0].as_ref().is_some_and(|l| l.genome.same_shape(self.studio.genome())))
            && self.layers[0].as_ref().is_some_and(|b| !b.draft && b.genome.same_shape(self.studio.genome()))
    }

    /// Длина и высота в метрах, масса в килограммах.
    #[func]
    fn measures(&self) -> Vector3 {
        let hi = self.studio.genome().nodes.iter().map(|n| n.at.y + n.sag + n.half_h).fold(0.0, f32::max);
        Vector3::new(self.studio.genome().length(), hi, self.walker.rest.kilos)
    }

    /// Отпечаток показанной сетки: совпал у двух игроков, значит, они видят одно и то же.
    #[func]
    fn print(&self) -> i64 {
        let Some(b) = &self.layers[0] else { return 0 };
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for v in b.skin.pos.iter().flat_map(|p| p.to_array()) {
            h = (h ^ ((v * 1000.0).round() as i32 as u32 as u64)).wrapping_mul(0x100_0000_01b3);
        }
        (h >> 1) as i64
    }
}

impl Sculptor {
    /// Высота земли под точками походки, как у `CreatureView._ground`, только без камней.
    fn lie_of_land(&self, d: &Drive) -> Vec<f32> {
        let step = (self.walker.clear() + 0.1).max(0.5);
        self.walker.probes(d).into_iter().map(|p| {
            let far = Vec2::new(p.x - d.pos.x, p.z - d.pos.z).length();
            world::land::height(Vec2::new(p.x, p.z)).clamp(d.pos.y - 0.6 - far, d.pos.y + step + far)
        }).collect()
    }

    fn step_back(&mut self, f: impl FnOnce(&mut Studio) -> bool) -> bool {
        self.carry = None;
        let old = self.studio.genome().clone();
        if !f(&mut self.studio) {
            return false;
        }
        let g = self.studio.genome();
        let kin = g.pieces.iter().filter(|p| old.piece(p.tag.0).is_some()).count();
        if kin == 0 && !g.pieces.is_empty() && !old.pieces.is_empty() { self.swapped() } else { self.changed() }
        true
    }
}

/// Кусок сетки в том виде, в каком его берёт `mesh_add_surface`.
pub fn surface(s: &Surface) -> VarDictionary {
    let mut v = VarDictionary::new();
    v.set("primitive", 3);
    v.set("format", s.format as i64);
    v.set("vertex_data", &PackedByteArray::from(s.vertex.as_slice()));
    v.set("vertex_count", s.count as i64);
    v.set("attribute_data", &PackedByteArray::from(s.attribute.as_slice()));
    v.set("skin_data", &PackedByteArray::from(s.skin.as_slice()));
    v.set("index_data", &PackedByteArray::from(s.index.as_slice()));
    v.set("index_count", (s.index.len() / 2) as i64);
    v.set("aabb", Aabb::from_position_end(out(s.lo), out(s.hi)));
    v.set("uv_scale", Vector4::ZERO);
    v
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

/// Что с чем срослось: для проверки сетки.
fn kinds(who: &[Whose], bind: &[Bind], t: [usize; 3]) -> String {
    use creature::rig::{LIMB, LOOSE, PER_LIMB};
    let mut all: Vec<String> = t.iter().map(|i| {
        let b = bind[*i].bone[0] as usize;
        match b {
            0..LIMB => "тело".into(),
            LIMB..LOOSE => format!("нога{}.{}", (b - LIMB) / PER_LIMB, (b - LIMB) % PER_LIMB),
            _ => "мелочь".into(),
        }
    }).collect();
    all.sort();
    all.dedup();
    let one = who[t[0]] == who[t[1]] && who[t[1]] == who[t[2]];
    format!("{}{}", all.join("+"), if one { "" } else { " чужие" })
}
