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

/// Что вылепить: вид вещи, два её номера и простая ли нужна.
type Job = (i64, String, usize, usize, bool);
type Made = (i64, Shape, Option<world::land::Terrain>);

fn make((id, what, a, b, rough): Job) -> Made {
    let kind = a.min(7) as u8;
    let bed = |b: props::Bed| (id, b.things, Some(b.soil));
    let one = match what.as_str() {
        "bush" => props::bush(a as u32, rough),
        "berries" => props::berries(a as u32, b, rough),
        "fruit" => props::fruit(a as u32, rough),
        "shell" => props::shell(a as u32, rough),
        "bone" => props::relic(kind, rough),
        "carcass" => props::carcass(kind, rough),
        "flesh" => props::flesh(kind, b, rough),
        "sprig" => props::sprig(),
        "morsel" => props::morsel(rough),
        "home" => return bed(props::home(a, rough)),
        "nest" => match ::life::nests().get(a) {
            Some(n) => return bed(props::nest(n, rough)),
            None => Shape::default(),
        },
        _ => Shape::default(),
    };
    (id, one, None)
}

/// Лепит вещи на берегу в своих потоках: кусты, плоды, ракушки, кости, туши и гнёзда. Игра забирает готовое.
#[derive(GodotClass)]
#[class(no_init, base = RefCounted)]
struct Props {
    done: std::sync::mpsc::Receiver<Made>,
    left: i64,
}

#[godot_api]
impl Props {
    /// Начинает работу. Каждая вещь: [номер, вид, первое число, второе, простая ли].
    /// Виды: bush, berries (куст, гроздь), fruit, shell, bone и carcass (зверь), flesh (зверь, порция), sprig, morsel, nest, home.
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

    /// Готовая вещь: [номер, сетка], а у гнезда ещё [земля под ним]. Пусто, если ничего не готово.
    #[func]
    fn take(&mut self) -> VarArray {
        let Ok((id, shape, soil)) = self.done.try_recv() else { return VarArray::new() };
        self.left -= 1;
        match soil {
            Some(t) => varray![id, &arrays(&shape), &ground(&t)],
            None => varray![id, &arrays(&shape)],
        }
    }

    /// Сколько гроздей на кусте.
    #[func]
    fn clusters() -> i64 {
        props::CLUSTERS as i64
    }

    /// Сколько порций мяса у взрослого.
    #[func]
    fn portions(kind: i64) -> i64 {
        props::portions(kind.clamp(0, 7) as u8) as i64
    }
}
