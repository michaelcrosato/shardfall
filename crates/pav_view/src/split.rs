//! Split screen (`pav_core::games::Screen::split`): friends at one machine each see the game through a camera of
//! their own, in a part of the window. The first player's picture is made as ever; here are the others',
//! from the frames that come beside theirs (`RenderFrame::beside`).

use std::collections::BTreeMap;

use pav_core::RenderFrame;
use pav_core::games::screen::Camera;
use pav_render::Scene;
use pav_render::renderer::{Part, parts};

use crate::build::{ViewBuilder, ViewSettings};
use crate::camera::CameraRig;

/// The cameras of everybody but the first player, by seat.
#[derive(Default)]
pub struct Beside {
    rigs: BTreeMap<u32, CameraRig>,
}

/// A game's own camera between two ticks.
pub fn own_camera(prev: &RenderFrame, curr: &RenderFrame, alpha: f32) -> Option<Camera> {
    let own = |f: &RenderFrame| f.hud.screen.as_ref().and_then(|s| s.camera);
    own(curr).map(|c| own(prev).map_or(c, |p| p.toward(&c, alpha)))
}

/// Everybody's part of a window of that size, the first player's first.
pub fn of(frame: &RenderFrame, size: (u32, u32)) -> Vec<Part> {
    parts(1 + frame.beside.len(), size)
}

fn aspect(p: Part) -> f32 {
    p[2] as f32 / p[3].max(1) as f32
}

/// How the frame before showed this seat's world.
fn was<'a>(prev: &'a RenderFrame, seat: u32, now: &'a RenderFrame) -> &'a RenderFrame {
    prev.beside.iter().find(|b| b.0 == seat).map_or(now, |b| &b.1)
}

impl Beside {
    /// The cameras this frame: the game's own for each, or one that follows them as the `first` player's follows that
    /// one. Without `dt` they are there at once.
    pub fn follow(&mut self, first: &CameraRig, prev: &RenderFrame, curr: &RenderFrame, alpha: f32, dt: Option<f32>) {
        self.rigs.retain(|seat, _| curr.beside.iter().any(|b| b.0 == *seat));
        for (seat, now) in &curr.beside {
            let was = was(prev, *seat, now);
            let focus = was.focus.lerp(now.focus, alpha);
            let rig = self.rigs.entry(*seat).or_insert_with(|| {
                let mut rig = first.clone();
                rig.snap(focus);
                rig
            });
            (rig.params, rig.max_reach) = (first.params.clone(), first.max_reach);
            match dt {
                Some(dt) => rig.update(focus, dt),
                None => rig.snap(focus),
            }
            rig.own = own_camera(was, now, alpha);
        }
    }

    /// This seat's camera, where they have a picture of their own.
    pub fn rig(&self, seat: u32) -> Option<&CameraRig> {
        self.rigs.get(&seat)
    }

    /// Their pictures, as `follow` has the cameras, each with its part of the window. (After the first player's is
    /// built: the particles born this frame are in that one.)
    pub fn build(
        &self,
        builder: &mut ViewBuilder,
        prev: &RenderFrame,
        curr: &RenderFrame,
        alpha: f32,
        size: (u32, u32),
        settings: &ViewSettings,
    ) -> Vec<(Scene, Part)> {
        let theirs = curr.beside.iter().zip(of(curr, size).into_iter().skip(1));
        theirs
            .filter_map(|((seat, now), part)| {
                let (was, rig) = (was(prev, *seat, now), self.rig(*seat)?);
                let focus = was.focus.lerp(now.focus, alpha);
                Some((builder.build(was, now, alpha, rig, aspect(part), settings, focus), part))
            })
            .collect()
    }

    /// What turns the world into each of their pictures (for the HUD), in the order of `RenderFrame::beside`.
    pub fn views(&self, curr: &RenderFrame, size: (u32, u32)) -> Vec<(glam::Mat4, Part)> {
        let theirs = curr.beside.iter().zip(of(curr, size).into_iter().skip(1));
        theirs.filter_map(|((seat, _), part)| Some((self.rig(*seat)?.view_proj(aspect(part)), part))).collect()
    }
}
