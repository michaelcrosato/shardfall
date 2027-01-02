//! Several places in one game: the cellar under the house, the shop, the scenes of a story. Each
//! is a room file of its own, with its camera, light, sound and settings, and the game goes from
//! one to another with one call. Only the one everybody is in is built, simulated and drawn; the
//! others keep what happened in them (what moved, what was taken, who was felled) until somebody
//! comes back.
//!
//! What a game spawns belongs to the place it was spawned in, and sleeps with it. (Another level,
//! where nothing of the old one matters any more, is `Sim::play_scene`.)

use std::sync::Arc;

use glam::Vec3;

use crate::history::Act;
use crate::level::Placement;
use crate::room::RoomDef;
use crate::sim::Sim;
use crate::statics::RegionKey;
use crate::world::RoomSlot;

/// Clear ground between two places, so that no light, sound or fog of one reaches the other (m).
const APART: f32 = 80.0;

impl Sim {
    /// Adds a place to the level, from its room file (`RoomDef::parse(&level_text(..))`). It is
    /// built when somebody first goes there (`enter_set`). For a game's `build`.
    pub fn add_set(&mut self, key: &str, def: RoomDef) {
        let w = &mut self.state.world;
        let east = w.rooms.iter().map(|r| r.max.x).fold(0.0, f32::max);
        let mut place = Placement::new(def.layout.origin, 0);
        place.origin.x = east + APART;
        let (cols, rows) = def.layout.extent();
        let (min, max) = place.aabb(Vec3::new(0.0, -1.0, 0.0), Vec3::new(cols as f32, def.height.max(2.0), rows as f32));
        let (start, inward) = (place.point(def.local_start()), -def.entrance.facing.dir());
        w.rooms.push(RoomSlot {
            id: w.rooms.len() as u16,
            key: key.to_string(),
            def: Arc::new(def),
            place,
            min,
            max,
            inside: start,
            outside: start - inward * 4.0,
            inward,
            built: false,
        });
        // What was put into the level so far belongs to it, as all that comes now will.
        let home = self.home_region();
        let ids: Vec<_> = self.state.entities.iter().filter(|e| e.region.is_none() && !self.plays(e.id)).map(|e| e.id).collect();
        for id in ids {
            if let Some(e) = self.state.entities.get_mut(id) {
                e.region = home;
            }
        }
    }

    /// The place the game is in now, by its key (the level's own is the one it was built with).
    pub fn set(&self) -> &str {
        let w = &self.state.world;
        w.current_room.and_then(|i| w.rooms.get(i as usize)).map_or("", |r| r.key.as_str())
    }

    /// Everybody goes to the place `key`, to the marker `at` in it ("": its `player` marker, or its
    /// entrance), where they also start again from now on. The place left sleeps as it is. False
    /// (and nothing happens) when there is no such place.
    pub fn enter_set(&mut self, key: &str, at: &str) -> bool {
        let Some(to) = self.state.world.rooms.iter().position(|r| r.key == key) else {
            log::error!("enter_set: no place \"{key}\" (add_set it in the game's build)");
            return false;
        };
        self.note(|| Act::Enter(key.into(), at.into()));
        // (One act, with all it does.)
        let inside = std::mem::replace(&mut self.inside, true);
        let (to, from) = (to as u16, self.state.world.current_room);
        // Out of what they ride, first: it stays where it is, and sleeps with its place.
        for p in self.players() {
            if let Some(vid) = self.state.entities.get(p.id).and_then(|e| e.character.as_ref()).and_then(|c| c.riding) {
                self.exit_vehicle(p.id, vid);
            }
        }
        self.part_from_carriers();
        if from != Some(to) {
            if let Some(from) = from {
                let saved = std::mem::take(&mut self.state.world.saved_params);
                crate::world::apply_params(&mut self.config, &saved);
                self.state.projectiles = Default::default();
                self.sleep_region(RegionKey::Room(from), None);
            }
            if self.state.world.rooms[to as usize].built {
                let st = &mut self.state;
                st.statics.activate(&mut st.physics, RegionKey::Room(to));
                self.wake_entities(RegionKey::Room(to));
            } else {
                // (What it holds belongs to it from the start: `home_region`.)
                self.state.world.current_room = Some(to);
                self.build_room(to);
            }
            let def = self.state.world.rooms[to as usize].def.clone();
            self.state.world.current_room = Some(to);
            self.state.world.saved_params = crate::world::enter_overrides(&mut self.config, &def);
            self.courses_on_room_change(Some(to));
        }
        let slot = &self.state.world.rooms[to as usize];
        let named = |name: &str| crate::scenes::markers(self, name).first().copied();
        let feet = match at {
            "" => named("player").unwrap_or(slot.inside),
            at => named(at).unwrap_or_else(|| {
                log::error!("enter_set: \"{key}\" has no marker \"{at}\"");
                slot.inside
            }),
        };
        let inward = slot.inward;
        self.state.spawn = feet;
        self.state.focus = feet;
        for (n, p) in self.players().into_iter().enumerate() {
            let beside = Vec3::new([0.0, 1.1, -1.1, 0.0][n % 4], 0.0, [0.0, 0.0, 0.0, 1.1][n % 4]);
            self.set_position(p.id, feet + beside);
            self.face(p.id, inward);
        }
        // (What they carry came with them, and belongs here now.)
        let home = self.home_region();
        for item in self.state.carried.keys().copied().collect::<Vec<_>>() {
            if let Some(e) = self.state.entities.get_mut(item) {
                e.region = home;
            }
        }
        self.hold_carried();
        self.inside = inside;
        // (The place's settings are its own: nobody tuned them.)
        self.seen = self.seen.is_some().then(|| self.config.clone());
        true
    }

    /// The region what is spawned without one belongs to: the place the game is in, when it has
    /// several (a level alone, and the pavilion, keep such things as long as the scene lasts).
    pub(crate) fn home_region(&self) -> Option<RegionKey> {
        let w = &self.state.world;
        if w.enabled || w.rooms.len() < 2 { None } else { w.current_room.map(RegionKey::Room) }
    }
}
