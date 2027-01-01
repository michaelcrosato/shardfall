//! The camera and the look of the place the player is in: one answer for the window and for an
//! agent's captures, so that what an agent looks at is what a player sees.
//!
//! Each is put on over the player's own settings and comes off again as they leave: Shardfall's
//! camera and the light of its places (`arpg::place_look`), then the room's or the open place's
//! own (`[camera]` and `[view]` of its file, turned with it), then what pads change of the look.

use std::collections::BTreeMap;
use std::sync::Arc;

use pav_core::arpg::world::Mood;
use pav_core::frame::RoomInfo;
use pav_core::params::{self, ParamValue};
use pav_core::room::RoomDef;
use pav_core::{RenderFrame, Sim};

use crate::build::room_view_map;
use crate::{CameraParams, ViewSettings};

/// How Shardfall is seen: close enough to read a hero from a sofa, far enough that what shoots
/// is in the picture.
pub const GAME_CAMERA: CameraParams =
    CameraParams { tilt: 54.0, yaw: 0.0, distance: 18.0, fov: 40.0, ortho: false, follow_lag: 0.06, height_offset: 0.8 };

/// What decides it, of a frame or of a simulation.
pub struct Here<'a> {
    /// Shardfall's place, and a level's mood.
    pub game: Option<(pav_core::arpg::Place, Option<&'a Mood>)>,
    pub scenery: Option<RoomInfo>,
    /// What pads change of the look, and a number that changes with it.
    pub pads: &'a BTreeMap<String, ParamValue>,
    pub serial: u64,
}

impl<'a> Here<'a> {
    pub fn of(f: &'a RenderFrame) -> Self {
        let game = f.game.as_ref().map(|g| (g.place, g.level.as_ref().map(|l| &l.mood)));
        Self { game, scenery: f.scenery.clone(), pads: &f.hud.view, serial: f.hud.view_serial }
    }

    pub fn in_sim(sim: &'a Sim) -> Self {
        let s = &sim.state;
        let game = s.game.as_ref().map(|g| (g.place, g.level.as_ref().map(|l| &l.mood)));
        Self { game, scenery: s.world.scenery(), pads: &s.courses.view, serial: s.courses.view_serial }
    }
}

/// What is another than before.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Changes {
    /// Anything at all: `Place::update` has something to do.
    pub any: bool,
    /// The camera.
    pub camera: bool,
    /// The place (not only what a pad changes in it).
    pub place: bool,
}

struct Now {
    game: Option<pav_core::arpg::Place>,
    mood: Option<Mood>,
    /// (Held, so that another definition is never at its address.)
    scenery: Option<(Arc<RoomDef>, u8)>,
    serial: u64,
}

/// Where the player's camera and look are now, and their own underneath.
#[derive(Default)]
pub struct Place {
    now: Option<Now>,
    /// The camera outside Shardfall, while inside.
    outside: Option<CameraParams>,
    /// The camera and the look under the place's own.
    camera: Option<CameraParams>,
    view: Option<ViewSettings>,
}

impl Place {
    /// What `update` would change.
    pub fn changes(&self, here: &Here) -> Changes {
        let Some(now) = &self.now else { return Changes { any: true, camera: true, place: true } };
        let scenery = match (&now.scenery, &here.scenery) {
            (Some((def, q)), Some(r)) => !Arc::ptr_eq(def, &r.def) || *q != r.quarters,
            (None, None) => false,
            _ => true,
        };
        let camera = scenery || now.game.is_some() != here.game.is_some();
        let place = camera || now.game != here.game.map(|g| g.0) || now.mood.as_ref() != here.game.and_then(|g| g.1);
        Changes { any: place || now.serial != here.serial, camera, place }
    }

    /// In Shardfall, as of the last update.
    pub fn in_game(&self) -> bool {
        self.now.as_ref().is_some_and(|n| n.game.is_some())
    }

    /// Puts the camera and the look of the place on, when it is another than the last time.
    pub fn update(&mut self, here: &Here, camera: &mut CameraParams, view: &mut ViewSettings) -> Changes {
        let changes = self.changes(here);
        if !changes.any {
            return changes;
        }
        let quarters = here.scenery.as_ref().map_or(0, |r| r.quarters);
        if changes.camera {
            if let Some(own) = self.camera.take() {
                *camera = own;
            }
            match (self.in_game(), here.game.is_some()) {
                (false, true) => self.outside = Some(std::mem::replace(camera, GAME_CAMERA)),
                (true, false) => *camera = self.outside.take().unwrap_or_default(),
                _ => {}
            }
            if let Some(r) = here.scenery.as_ref().filter(|r| !r.def.camera.is_empty()) {
                self.camera = Some(camera.clone());
                for u in params::apply_map(camera, &turned(&r.def.camera, quarters)) {
                    log::warn!("[camera]: {}", params::refused(camera, &u));
                }
            }
        }
        if let Some(own) = self.view.take() {
            *view = own;
        }
        let file = here.scenery.as_ref().map(|r| room_view_map(&r.def.view, quarters)).unwrap_or_default();
        if here.game.is_some() || !file.is_empty() || !here.pads.is_empty() {
            self.view = Some(view.clone());
        }
        if let Some((place, mood)) = here.game {
            crate::arpg::place_look(place, mood, view);
        }
        for u in view.apply(&file).into_iter().chain(view.apply(&room_view_map(here.pads, quarters))) {
            log::warn!("[view]: {}", params::refused(view, &u));
        }
        self.now = Some(Now {
            game: here.game.map(|g| g.0),
            mood: here.game.and_then(|g| g.1).cloned(),
            scenery: here.scenery.as_ref().map(|r| (r.def.clone(), r.quarters)),
            serial: here.serial,
        });
        changes
    }
}

/// The settings of a level's `[camera]` and `[view]` that don't exist or can't take their value.
pub fn refused(def: &pav_core::room::RoomDef) -> Vec<String> {
    let (mut camera, mut view) = (CameraParams::default(), ViewSettings::default());
    let of_camera = params::apply_map(&mut camera, &def.camera);
    let of_view = view.apply(&def.view);
    let camera = of_camera.iter().map(|u| format!("[camera]: {}", params::refused(&mut camera, u)));
    camera.chain(of_view.iter().map(|u| format!("[view]: {}", params::refused(&mut view, u)))).collect()
}

/// A room's camera, which is authored for the room's own orientation: it turns with it.
fn turned(camera: &BTreeMap<String, ParamValue>, quarters: u8) -> BTreeMap<String, ParamValue> {
    let mut c = camera.clone();
    let yaw = c.get("yaw").and_then(|v| v.as_f64()).unwrap_or(0.0) + quarters as f64 * 90.0;
    c.insert("yaw".into(), ParamValue::Float((yaw + 540.0).rem_euclid(360.0) - 180.0));
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(place: &mut Place, scene: &str, camera: &mut CameraParams, view: &mut ViewSettings) {
        let frame = Sim::new(scene, 1).unwrap().frame();
        place.update(&Here::of(&frame), camera, view);
    }

    #[test]
    fn a_trial_is_seen_from_its_own_camera_wherever_one_comes_from() {
        let fresh = |way: &[&str]| {
            let (mut p, mut c, mut v) = (Place::default(), CameraParams::default(), ViewSettings::default());
            way.iter().for_each(|s| at(&mut p, s, &mut c, &mut v));
            (c, v)
        };
        let (camera, view) = fresh(&["trial/spike-run"]);
        assert_eq!(camera.distance, 23.0, "the stage's own, to show where to go");
        for way in [["world", "trial/spike-run"], ["town", "trial/spike-run"], ["trial/pack", "trial/spike-run"]] {
            let (c, v) = fresh(&way);
            assert_eq!(c, camera, "{way:?}");
            assert_eq!(v.sky, view.sky, "{way:?}");
            assert_eq!(v.light.ambient, view.light.ambient, "{way:?}");
        }
        let dusk = pav_core::room::builtin("_emberwatch").0.view["sky"].clone();
        for way in [&["town"][..], &["world", "town"], &["level/2", "town"]] {
            assert_eq!(ParamValue::Text(fresh(way).1.sky), dusk, "{way:?}");
        }
        assert_eq!(fresh(&["town", "level/1"]).0, GAME_CAMERA);
    }

    #[test]
    fn a_players_own_settings_come_back_as_they_leave() {
        let (mut p, mut v) = (Place::default(), ViewSettings::default());
        let mut c = CameraParams { distance: 21.0, ..Default::default() };
        v.bloom = 0.123;
        let own = (c.clone(), serde_json::to_value(&v).unwrap());
        for scene in ["town", "level/3", "trials", "empty"] {
            at(&mut p, scene, &mut c, &mut v);
        }
        assert_eq!((c, serde_json::to_value(&v).unwrap()), own);
    }
}
