//! The plaza: where the game opens (the `world` scene), and where the player finds the game and
//! the engine's tools as places instead of a menu. `rooms/_plaza.toml` holds what stands there
//! (floor, water, exhibits, lamps, characters, the evening light): the hub is built from it
//! like a room, so changing the plaza is changing that file. This module holds the stations: a
//! spot in front of an exhibit where the player stands, and a key the window acts on when the
//! player uses it (interact, or a click or a tap on its prompt). The rift into Shardfall opens
//! by walking into it. The simulation only says which station the player is at
//! (`HudFrame::plaza`); what a key opens is the window's business (studios, panels, other
//! scenes), and its name and prompt are lines (`plaza.<key>`).
//!
//! The layout: the rift stands in its pool in the middle, up a causeway from where the player
//! starts, with the two other heroes of Shardfall on either side of it, to go in as; the trials and the map of the rooms flank the causeway; the studios are west, the
//! looks, the starter game and tuning east, the guide and the languages north. Every station
//! faces south, toward the camera's usual side.

use glam::{Quat, Vec2, Vec3};

use crate::color::Color;
use crate::shape::{Look, Shape, Sway};
use crate::statics::Decor;

/// The plaza's file, beside the rooms.
pub const FILE: &str = "_plaza";
/// Where the player starts: at the foot of the causeway, facing the rift.
pub const START: Vec3 = Vec3::new(0.0, 0.0, 9.6);

/// One station on the plaza.
#[derive(Clone, Copy, Debug)]
pub struct Station {
    /// What the window opens: `shardfall`, a hero's (`plays`), `trials`, `rooms`, `animation`, `object`, `creature`,
    /// `starter`, `looks`, `tuning`, `guide` or `language`. Its lines are `plaza.<key>` (the
    /// name) and `plaza.<key>.use` (what using it does).
    pub key: &'static str,
    /// The middle of its exhibit, on the floor.
    pub at: Vec3,
    /// How far south of `at` the player stands to use it (m).
    pub front: f32,
    /// How far from that spot the player can be and still use it (m).
    pub reach: f32,
    /// How tall it stands: the name floats just above.
    pub height: f32,
    /// Its colour (sRGB hex): its name, its card and the mark on the floor.
    pub color: &'static str,
}

impl Station {
    /// Where the player stands to use it.
    pub fn stand(&self) -> Vec3 {
        self.at + Vec3::Z * self.front
    }

    /// Where its name floats: over its top, clear of the exhibit.
    pub fn tag(&self) -> Vec3 {
        self.at + Vec3::Y * (self.height + 0.35)
    }
}

const fn station_at(key: &'static str, x: f32, z: f32, front: f32, reach: f32, height: f32, color: &'static str) -> Station {
    Station { key, at: Vec3::new(x, 0.0, z), front, reach, height, color }
}

/// Every station, the game first.
pub const STATIONS: &[Station] = &[
    station_at("shardfall", 0.0, -1.0, 2.0, 1.7, 5.3, "#8fd0ff"),
    station_at("kestrel", -3.5, 6.4, 1.3, 1.0, 1.9, "#ff8f6a"),
    station_at("ysolde", 3.5, 6.4, 1.3, 1.0, 2.1, "#8fa4ff"),
    station_at("trials", 5.4, 8.6, 1.5, 1.3, 1.9, "#ffcf5c"),
    station_at("rooms", -5.4, 8.6, 1.5, 1.3, 1.3, "#ff9a6a"),
    station_at("animation", -10.4, 6.6, 2.9, 1.3, 2.3, "#7fc4ff"),
    station_at("creature", -8.9, -7.0, 2.9, 1.2, 1.6, "#86dc9a"),
    station_at("object", -10.4, -11.0, 1.5, 0.85, 1.5, "#f0c45c"),
    station_at("looks", 10.4, 7.2, 1.7, 1.3, 1.9, "#ff9ad2"),
    station_at("starter", 10.4, -6.6, 1.5, 1.3, 2.0, "#c89cff"),
    station_at("tuning", 10.4, -10.9, 1.5, 1.2, 1.3, "#a6e6ff"),
    station_at("guide", -4.9, -10.2, 1.4, 1.2, 1.4, "#ffd9a0"),
    station_at("language", 4.9, -10.2, 1.4, 1.2, 1.5, "#a8e6d2"),
];

/// The station by its key.
pub fn station(key: &str) -> Option<&'static Station> {
    STATIONS.iter().find(|s| s.key == key)
}

/// The playable character one goes into the game as at this station (`game/heroes.toml`), when it is theirs.
pub fn plays(key: &str) -> Option<&'static str> {
    ["kestrel", "ysolde"].into_iter().find(|k| *k == key)
}

/// The scene a station leads to (the others open a panel or a studio of the window's). Into the
/// game a saved hero arrives in town; a new one goes straight down into the first level.
pub fn leads_to(key: &str, saved: bool) -> Option<&'static str> {
    Some(match key {
        "shardfall" | "kestrel" | "ysolde" if saved => "town",
        "shardfall" | "kestrel" | "ysolde" => "level/1",
        "trials" => "trials",
        "starter" => "starter",
        _ => return None,
    })
}

/// The station whose spot the feet are on (the nearest, if spots ever overlap).
pub fn near(feet: Vec3) -> Option<usize> {
    if feet.y.abs() > 1.5 {
        return None;
    }
    let p = Vec2::new(feet.x, feet.z);
    STATIONS
        .iter()
        .enumerate()
        .map(|(i, s)| (i, p.distance(Vec2::new(s.stand().x, s.stand().z)), s.reach))
        .filter(|(_, d, reach)| d <= reach)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _, _)| i)
}

/// Whether the feet are in the rift itself: walking into it is going through.
pub fn in_rift(feet: Vec3) -> bool {
    let at = STATIONS[0].at;
    (feet.x - at.x).abs() < 1.55 && (feet.z - at.z).abs() < 0.45 && feet.y > -0.3 && feet.y < 2.5
}

/// Where a player arriving from somewhere else stands: on the station's spot, facing it.
pub fn arrival(key: &str) -> Option<(Vec3, Vec3)> {
    station(key).map(|s| (s.stand() + Vec3::Z * 0.6, -Vec3::Z))
}

/// The marks on the floor where the player stands to use a station (the rift needs none: its
/// causeway leads there).
pub fn marks() -> impl Iterator<Item = Decor> {
    STATIONS.iter().skip(1).map(|s| Decor {
        shape: Shape::Cylinder { half_height: 0.012, radius: s.reach * 0.62 },
        pos: s.stand() + Vec3::Y * 0.014,
        rot: Quat::IDENTITY,
        color: Color::hex(s.color).scale(0.3),
        look: Look::Rift,
        emissive: 0.0,
        solid: false,
        collider: None,
        sway: Sway::None,
        material: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::room::RoomDef;

    /// The files the pavilion and the game are built from place only what every build carries.
    #[test]
    fn built_in_places_read_and_place_what_every_build_carries() {
        for key in [FILE, "_emberwatch", "_trials"] {
            let def = RoomDef::parse(crate::room::embedded(key).unwrap()).unwrap_or_else(|e| panic!("{key}: {e}"));
            for o in def.objects.iter().filter(|o| o.asset.is_some()) {
                let asset = o.asset.as_deref().unwrap();
                assert!(asset.starts_with("LIB/core/") || asset.starts_with("BUILTIN/"), "{key}: {asset}");
                o.placed().unwrap_or_else(|e| panic!("{key}: {e}"));
            }
        }
    }

    #[test]
    fn the_file_reads_and_every_station_has_its_exhibit() {
        let def = RoomDef::parse(crate::room::embedded(FILE).unwrap()).unwrap();
        let origin = def.layout.origin;
        let (w, h) = def.layout.extent();
        assert_eq!((w, h), (28, 28));
        assert_eq!(origin, Vec3::new(-crate::world::PLAZA_HALF, 0.0, -crate::world::PLAZA_HALF));
        for s in STATIONS {
            let near = |p: Vec3| Vec2::new(p.x + origin.x - s.at.x, p.z + origin.z - s.at.z).length() < 1.6;
            assert!(
                def.objects.iter().any(|o| near(o.pos)) || def.npcs.iter().any(|n| near(n.pos)),
                "nothing stands at {}",
                s.key
            );
        }
    }

    #[test]
    fn stations_stand_clear_of_each_other_and_the_walls() {
        for s in STATIONS {
            assert!(s.at.x.abs() + 1.0 < crate::world::PLAZA_HALF - 0.8, "{} is in the wall", s.key);
            assert!(s.stand().z.abs() + s.reach < crate::world::PLAZA_HALF - 0.6, "{}'s spot is in the wall", s.key);
        }
        for (i, a) in STATIONS.iter().enumerate() {
            for b in &STATIONS[i + 1..] {
                let d = Vec2::new(a.stand().x - b.stand().x, a.stand().z - b.stand().z).length();
                assert!(d > a.reach + b.reach, "{} and {} share ground", a.key, b.key);
            }
        }
    }

    #[test]
    fn standing_on_a_spot_finds_its_station_and_the_rift_takes_who_walks_in() {
        for (i, s) in STATIONS.iter().enumerate() {
            assert_eq!(near(s.stand()), Some(i), "{}", s.key);
            assert_eq!(near(s.stand() + Vec3::X * (s.reach + 0.1)), None, "{}", s.key);
            assert!(!in_rift(s.stand()), "{}", s.key);
        }
        assert_eq!(near(START), None, "the start is no station");
        let (feet, facing) = arrival("shardfall").unwrap();
        assert_eq!(near(feet), Some(0));
        assert!(facing.z < 0.0 && !in_rift(feet));
        assert!(in_rift(STATIONS[0].at));
    }
}
