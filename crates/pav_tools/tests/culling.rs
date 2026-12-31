//! What is out of the picture is not drawn, and the picture doesn't show it: frames drawn whole
//! and culled are the same, shadows of things outside included. Needs a GPU or lavapipe.

use pav_tools::Session;

const SIZE: (u32, u32) = (480, 270);

fn frame(s: &mut Session, all: bool) -> Vec<u8> {
    let gpu = s.gpu().unwrap();
    gpu.renderer.draw_all = all;
    gpu.builder.draw_all = all;
    // (Particles keep time from frame to frame: two pictures of one moment leave them out.)
    s.view.particles = false;
    s.clear_view_effects();
    let gpu = s.gpu().unwrap();
    gpu.builder.draw_all = all;
    s.render(SIZE.0, SIZE.1).unwrap()
}

/// The share of pixels that differ by more than a rounding step.
fn differing(a: &[u8], b: &[u8]) -> f32 {
    let off = a.chunks(4).zip(b.chunks(4)).filter(|(p, q)| p.iter().zip(*q).any(|(x, y)| x.abs_diff(*y) > 3)).count();
    off as f32 / (a.len() / 4) as f32
}

#[test]
fn culled_frames_look_the_same() {
    for (scene, seed) in [("town", 1), ("level/1", 1), ("level/6", 3), ("level/12", 1), ("world", 1), ("lights", 1), ("tower", 1)]
    {
        let mut s = Session::new(scene, seed).unwrap();
        s.step(90);
        for (yaw, tilt) in [(0.0, None), (125.0, None), (240.0, Some(24.0))] {
            s.camera.params.yaw = yaw;
            if let Some(t) = tilt {
                s.camera.params.tilt = t;
            }
            let whole = frame(&mut s, true);
            let lights = s.gpu().unwrap().renderer.stats.lights;
            let culled = frame(&mut s, false);
            let stats = s.gpu().unwrap().renderer.stats;
            // (Past 64 lights the whole frame has to leave some out, seen or not.)
            if lights < 64 {
                let d = differing(&whole, &culled);
                assert!(d < 0.0005, "{scene} at yaw {yaw}: {:.3}% of pixels differ", d * 100.0);
            }
            assert!(stats.culled > 0, "{scene}: nothing left out");
        }
    }
}

/// A shadow-casting light's faces are drawn again only when something in them moved, and the
/// picture is the one a fresh renderer draws.
#[test]
fn still_shadows_are_kept() {
    let mut s = Session::new("lights", 1).unwrap();
    s.step(30);
    s.view.particles = false;
    s.render(SIZE.0, SIZE.1).unwrap();
    let first = s.gpu().unwrap().renderer.stats.shadow_passes;
    let kept = s.render(SIZE.0, SIZE.1).unwrap();
    let again = s.gpu().unwrap().renderer.stats.shadow_passes;
    assert!(first > 1, "the room has shadow-casting lights");
    assert!(again < first, "the same moment drawn twice: {again} passes after {first}");
    s.gpu = None;
    let fresh = s.render(SIZE.0, SIZE.1).unwrap();
    assert!(differing(&kept, &fresh) < 0.0005);
}

/// Particles belong to the scene that made them: loading another leaves none in its pictures.
#[test]
fn particles_stay_in_their_scene() {
    let load = |s: &mut Session, scene: &str| {
        let args = serde_json::json!({ "scene": scene });
        pav_tools::tools::call(s, "load", args.as_object().unwrap()).unwrap();
    };
    let picture = |first: Option<&str>| {
        let mut s = Session::new("empty", 1).unwrap();
        if let Some(scene) = first {
            load(&mut s, scene);
            for _ in 0..8 {
                s.step(15);
                s.render(SIZE.0, SIZE.1).unwrap();
            }
        }
        load(&mut s, "materials");
        s.step(30);
        s.render(SIZE.0, SIZE.1).unwrap()
    };
    assert!(differing(&picture(Some("bloom")), &picture(None)) < 0.0005);
}
