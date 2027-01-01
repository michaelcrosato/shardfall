//! A game's own camera: through somebody's eyes they aren't seen, only their shadow, a house keeps its roof, and
//! what is in hand goes along.

use glam::Vec3;
use pav_core::games::Screen;
use pav_core::games::screen::Camera;
use pav_core::{InputFrame, Sim};
use pav_render::scene::flags;
use pav_render::{Scene, SdfInstance};
use pav_view::{CameraRig, ViewBuilder, ViewSettings};

fn scene(camera: impl Fn(Vec3) -> Camera, hold: bool) -> (Scene, u32) {
    let mut sim = Sim::new("starter", 1).unwrap();
    sim.run(5, &InputFrame::default());
    let me = sim.state.player.unwrap();
    let c = camera(sim.feet(me).unwrap());
    let mut frame = sim.frame();
    let mut screen = Screen { camera: Some(c), ..Default::default() };
    if hold {
        screen.hold("LIB/core/sword", Vec3::new(0.3, -0.2, 0.6), Vec3::ZERO);
    }
    frame.hud.screen = Some(screen.into());
    let mut rig = CameraRig::new(Default::default());
    rig.own = Some(c);
    rig.snap(frame.focus);
    let scene = ViewBuilder::new().build(&frame, &frame, 1.0, &rig, 16.0 / 9.0, &ViewSettings::default(), frame.focus);
    (scene, me.0 + 2)
}

#[test]
fn nobody_sees_themselves_through_their_own_eyes() {
    let eyes = |feet: Vec3| Camera::look(feet + Vec3::Y * 1.6, 0.4, 0.0);
    let (s, me) = scene(eyes, false);
    let (mine, others): (Vec<&SdfInstance>, Vec<&SdfInstance>) = s.sdfs.iter().partition(|x| x.group == me);
    assert!(mine.len() > 5 && mine.iter().all(|x| x.flags & flags::ONLY_SHADOW != 0), "a shadow alone");
    assert!(others.iter().all(|x| x.flags & flags::ONLY_SHADOW == 0), "everybody else is seen");
    assert!(!s.cutaway.height_cut && !s.cutaway.fade && s.cutaway.front_cut == 0.0, "walls and roofs stay");
    assert!(s.sun.shadow_center.distance(s.camera.eye) < 9.0 && s.fog.center == s.sun.shadow_center);

    // Over the shoulder they are seen, and a wall between is seen through.
    let (s, me) = scene(|feet| Camera::new(feet + Vec3::new(0.6, 2.0, 3.0), feet + Vec3::new(0.3, 1.4, -4.0)), false);
    assert!(s.sdfs.iter().filter(|x| x.group == me).all(|x| x.flags & flags::ONLY_SHADOW == 0));
    assert!(s.cutaway.fade && !s.cutaway.height_cut && s.cutaway.front_cut == 0.0);
    // From high above, the walls open and the shadows are where it looks.
    let (s, _) = scene(|feet| Camera::new(feet + Vec3::new(0.0, 14.0, 9.0), feet), false);
    assert!(s.cutaway.height_cut);
    assert!(s.sun.shadow_center.y.abs() < 1.5, "{}", s.sun.shadow_center);
}

#[test]
fn what_is_held_goes_with_the_camera() {
    let count = |s: &Scene| (s.meshes.len(), s.sdfs.len());
    for yaw in [0.0, 1.7] {
        let eyes = |feet: Vec3| Camera::look(feet + Vec3::Y * 1.6, yaw, 0.2);
        let (without, with) = (count(&scene(eyes, false).0), scene(eyes, true).0);
        let (eye, ahead) = (with.camera.eye, with.camera.forward);
        let right = ahead.cross(Vec3::Y).normalize();
        let meshes = with.meshes[without.0..].iter().map(|m| m.transform.w_axis.truncate());
        let held: Vec<Vec3> = meshes.chain(with.sdfs[without.1..].iter().map(|s| s.a)).map(|p| p - eye).collect();
        assert!(held.len() > 2, "{} parts", held.len());
        // Near and small (a wall is further off than its tip), on the right, ahead.
        for at in held {
            assert!(at.length() < 0.35 && at.dot(ahead) > 0.05 && at.dot(right) > 0.0, "{at}");
        }
    }
}
