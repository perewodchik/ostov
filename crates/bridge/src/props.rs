//! Сетки еды, костей и гнёзд для Godot. Считаются в своих потоках.
use crate::rocks::ground;
use ::life::props::{self, Shape};
use godot::classes::mesh::ArrayType;
use godot::prelude::*;

fn arrays(s: &Shape) -> VarArray {
    let mut a = VarArray::new();
    a.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
    let three = |v: &[creature::glam::Vec3]| v.iter().map(|p| Vector3::new(p.x, p.y, p.z)).collect::<PackedVector3Array>();
    let two = |v: &[[f32; 2]]| v.iter().map(|p| Vector2::new(p[0], p[1])).collect::<PackedVector2Array>();
    a.set(ArrayType::VERTEX.ord() as usize, &three(&s.pos).to_variant());
    a.set(ArrayType::NORMAL.ord() as usize, &three(&s.normal).to_variant());
    a.set(ArrayType::TEX_UV.ord() as usize, &two(&s.uv).to_variant());
    a.set(ArrayType::TEX_UV2.ord() as usize, &two(&s.what).to_variant());
    a.set(ArrayType::COLOR.ord() as usize, &s.color.iter().map(|c| Color::from_rgba(c[0], c[1], c[2], c[3])).collect::<PackedColorArray>().to_variant());
    a.set(ArrayType::INDEX.ord() as usize, &s.index.iter().map(|i| *i as i32).collect::<PackedInt32Array>().to_variant());
    a
}

/// Осколки яйца для игры: по словарю на каждый, см. `props::Shard`.
fn shards(all: &[props::Shard]) -> VarArray {
    let v = |p: creature::glam::Vec3| Vector3::new(p.x, p.y, p.z);
    all.iter().map(|s| {
        let mut d = VarDictionary::new();
        d.set("mid", v(s.mid));
        d.set("out", v(s.out));
        d.set("bowl", v(s.down[0]));
        d.set("dome", v(s.down[1]));
        d.set("when", s.when);
        d.set("size", s.size);
        d.set("hull", &s.hull.iter().map(|p| v(*p)).collect::<PackedVector3Array>());
        d.to_variant()
    }).collect()
}

/// Что вылепить: вид вещи, два её номера и простая ли нужна.
type Job = (i64, String, usize, usize, bool);
type Made = (i64, Shape, Option<world::land::Terrain>, Vec<props::Shard>);

fn make((id, what, a, b, rough): Job) -> Made {
    let kind = a.min(7) as u8;
    let bed = |b: props::Bed| (id, b.things, Some(b.soil), vec![]);
    let one = match what.as_str() {
        "fruit" => props::fruit(a as u32, rough),
        "shell" => props::shell(a as u32, rough),
        "bone" => props::relic(kind, rough),
        "carcass" => props::carcass(kind, rough),
        "flesh" => props::flesh(kind, b, rough),
        "sprig" => props::sprig(),
        "morsel" => props::morsel(rough),
        "cradle" => props::cradle(a as u32, rough),
        "egg" => {
            let e = props::egg(a as u32, rough);
            return (id, e.shape, None, e.shards);
        }
        "home" => return bed(props::home(a, rough)),
        "nest" => match ::life::nests().get(a) {
            Some(n) => return bed(props::nest(n, rough)),
            None => Shape::default(),
        },
        _ => Shape::default(),
    };
    (id, one, None, vec![])
}

/// Лепит вещи на берегу в своих потоках: плоды, ракушки, кости, туши и гнёзда. Игра забирает готовое.
#[derive(GodotClass)]
#[class(no_init, base = RefCounted)]
struct Props {
    done: std::sync::mpsc::Receiver<Made>,
    left: i64,
}

#[godot_api]
impl Props {
    /// Начинает работу. Каждая вещь: [номер, вид, первое число, второе, простая ли].
    /// Виды: fruit, shell, bone и carcass (зверь), flesh (зверь, порция), sprig, morsel, nest, home, egg и cradle (зерно).
    #[func]
    fn begin(jobs: VarArray) -> Gd<Props> {
        let all: Vec<Job> = jobs
            .iter_shared()
            .map(|j| {
                let j = j.to::<VarArray>();
                let n = |k: usize| j.at(k).to::<i64>();
                (n(0), j.at(1).to::<GString>().to_string(), n(2).max(0) as usize, n(3).max(0) as usize, j.at(4).to::<bool>())
            })
            .collect();
        let left = all.len() as i64;
        let (send, done) = std::sync::mpsc::channel();
        let todo = std::sync::Arc::new(std::sync::Mutex::new(all.into_iter()));
        for _ in 0..2 {
            let (todo, send) = (todo.clone(), send.clone());
            std::thread::spawn(move || {
                loop {
                    let job = todo.lock().unwrap().next();
                    let Some(job) = job else { return };
                    if send.send(make(job)).is_err() {
                        return;
                    }
                }
            });
        }
        Gd::from_object(Props { done, left })
    }

    /// Сколько ещё не отдано.
    #[func]
    fn left(&self) -> i64 {
        self.left
    }

    /// Готовая вещь: [номер, сетка], у гнезда ещё [земля под ним], у яйца ещё [осколки]. Пусто, если ничего не готово.
    #[func]
    fn take(&mut self) -> VarArray {
        let Ok((id, shape, soil, broken)) = self.done.try_recv() else { return VarArray::new() };
        self.left -= 1;
        match soil {
            Some(t) => varray![id, &arrays(&shape), &ground(&t)],
            None if !broken.is_empty() => varray![id, &arrays(&shape), &shards(&broken)],
            None => varray![id, &arrays(&shape)],
        }
    }

    /// Насколько венок гнезда игрока выше земли в этом месте, м. Вне гнёзд 0.
    #[func]
    fn straw(x: f32, z: f32) -> f32 {
        props::straw(creature::glam::Vec2::new(x, z))
    }

    /// Сколько порций мяса у взрослого.
    #[func]
    fn portions(kind: i64) -> i64 {
        props::portions(kind.clamp(0, 7) as u8) as i64
    }
}
