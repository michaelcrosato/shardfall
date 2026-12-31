//! What is heard all the time: every place its music, and more of it in a fight.

use pav_core::arpg::combat::Rarity;
use pav_core::{InputFrame, Sim};

#[test]
fn every_place_has_its_music_and_a_fight_brings_more_of_it() {
    let track = |scene: &str| Sim::new(scene, 3).unwrap().frame().ambience.music;
    assert_eq!(track("world").as_deref(), Some("plaza"));
    assert_eq!(track("town").as_deref(), Some("town"));
    assert_eq!(track("trials").as_deref(), Some("trials"));
    let themes: std::collections::BTreeSet<String> = (1..=12).filter_map(|n| track(&format!("level/{n}"))).collect();
    assert!(themes.len() >= 3, "the descent changes its tune: {themes:?}");

    let mut sim = Sim::new("arena", 3).unwrap();
    sim.step(&InputFrame::default());
    let calm = sim.frame().ambience.intensity;
    let feet = sim.feet(sim.state.player.unwrap()).unwrap();
    for k in 0..6 {
        let at = feet + glam::Vec3::new(4.0 + k as f32, 0.0, 3.0);
        sim.spawn_monster("ghoul", 5, Rarity::Normal, at, 9);
    }
    (0..90).for_each(|_| sim.step(&InputFrame::default()));
    let fight = sim.frame().ambience.intensity;
    assert!(fight > calm + 0.3, "{calm} -> {fight}");
}
