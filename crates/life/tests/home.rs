//! Гнёзда игроков: ровно, сухо, просторно, вода и еда рядом, хищники далеко.
use glam::Vec2;
use life::glam;
use life::kinds::{KLYKACH, SHNYR, VALUN};
use world::land::{self, PLACES, WATER};

#[test]
fn a_newborn_wakes_in_a_good_place() {
    let bushes: Vec<Vec2> = world::flora::orchard().iter().map(|b| Vec2::new(b.at.x, b.at.z)).collect();
    let stones: Vec<(Vec2, f32)> = land::stones().iter().filter(|s| s.1.y > 0.35).map(|s| (Vec2::new(s.0.x, s.0.z), s.1.x.max(s.1.z) * 0.5)).collect();
    let trunks: Vec<Vec2> = [land::Kind::Tree, land::Kind::TreeFern].into_iter().flat_map(|k| land::trunks(k, &land::plant(k))).map(|t| Vec2::new(t.0.x, t.0.z)).collect();
    for (i, c) in PLACES.into_iter().enumerate() {
        let h = land::height(c);
        let round = |r: f32| (0..24).map(move |k| c + Vec2::from_angle(k as f32 * 0.2618) * r);
        let tilt = round(1.6).map(|p| (land::height(p) - h).abs()).fold(0.0, f32::max);
        let water = (1..80).map(|k| k as f32 * 0.5).find(|r| round(*r).any(|p| land::height(p) < WATER)).unwrap_or(99.0);
        let bush = bushes.iter().map(|b| b.distance(c)).fold(99.0, f32::min);
        let stone = stones.iter().map(|(p, r)| p.distance(c) - r).fold(99.0, f32::min);
        let trunk = trunks.iter().map(|p| p.distance(c)).fold(99.0, f32::min);
        let foe = life::nests().iter().filter(|n| [KLYKACH, SHNYR, VALUN].contains(&n.kind)).map(|n| Vec2::new(n.at.x, n.at.z).distance(c)).fold(999.0, f32::min);
        println!("гнездо {i}: над водой {:.2} м, перепад {tilt:.2}, вода {water}, куст {bush:.1}, камень {stone:.1}, ствол {trunk:.1}, хищники {foe:.0}", h - WATER);
        assert!(h - WATER > 0.25 && tilt < 0.30, "гнездо {i}: сыро или косо");
        assert!((2.5..20.0).contains(&water), "гнездо {i}: вода {water} м");
        assert!(bush < 22.0, "гнездо {i}: до ягод {bush} м");
        // самый длинный зверь поворачивается, никого не задев
        assert!(stone > 2.2 && trunk > 3.5, "гнездо {i}: тесно, камень {stone}, ствол {trunk}");
        assert!(foe > 30.0, "гнездо {i}: хищник в {foe} м");
        assert!(PLACES.iter().filter(|o| **o != c).all(|o| o.distance(c) > 4.0), "гнездо {i}: сосед на голове");
    }
}
