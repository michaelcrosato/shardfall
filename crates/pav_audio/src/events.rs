//! Which sound a simulation event makes: a name in the bank, how loud and how high.

use glam::Vec3;
use pav_core::SimEvent;

use crate::mixer::Play;

/// Where the ears are: position and the camera's right vector (for panning).
#[derive(Clone, Copy, Debug)]
pub struct Listener {
    pub pos: Vec3,
    pub right: Vec3,
}

impl Default for Listener {
    fn default() -> Self {
        Self { pos: Vec3::ZERO, right: Vec3::X }
    }
}

const ELEMENTS: [&str; 5] = ["", ".fire", ".cold", ".lightning", ".poison"];

fn of(kind: &str, element: u8) -> String {
    format!("{kind}{}", ELEMENTS.get(element as usize).unwrap_or(&""))
}

/// The sounds of an event: name, gain and pitch.
pub fn sounds_for(ev: &SimEvent) -> Vec<(String, f32, f32)> {
    let one = |name: &str, gain: f32, pitch: f32| vec![(name.to_string(), gain, pitch)];
    match ev {
        SimEvent::Sound { name, gain, pitch, .. } => one(name, *gain, *pitch),
        SimEvent::Speak { voice, .. } => one(voice, 1.0, 1.0),
        SimEvent::Jump { .. } => one("jump", 1.0, 1.0),
        SimEvent::Land { speed, .. } => one("land", (speed / 14.0).clamp(0.15, 1.0), 1.0),
        SimEvent::Step { .. } => one("step", 1.0, 1.0),
        SimEvent::Throw { .. } => one("throw", 1.0, 1.0),
        SimEvent::Roll { .. } => one("roll", 1.0, 1.0),
        SimEvent::Grab { .. } => one("grab", 1.0, 1.0),
        SimEvent::Splash { .. } => one("splash", 1.0, 1.0),
        SimEvent::Bounce { .. } => one("bounce", 1.0, 1.0),
        SimEvent::Respawn { .. } => one("respawn", 1.0, 1.0),
        SimEvent::Explosion { radius, .. } => {
            let v = (radius / 1.35).clamp(0.5, 2.0);
            one("explosion", v.sqrt(), 1.15 / v.powf(0.35))
        }
        SimEvent::Impact { strength, .. } => one("impact", (strength / 6.0).clamp(0.0, 1.0), 1.0),
        SimEvent::Hit { strength, .. } => one("hit", (strength / 8.0).clamp(0.4, 1.2), 1.0),
        SimEvent::Damage { .. } => one("damage", 1.0, 1.0),
        SimEvent::Crack { .. } => one("crack", 1.0, 1.0),
        SimEvent::Break { .. } => one("break", 1.0, 1.0),
        SimEvent::Destroyed { size, .. } => {
            let v = size.clamp(0.4, 2.0);
            one("destroyed", v.sqrt(), 1.0 / v.powf(0.3))
        }
        SimEvent::Shot { .. } => one("shot", 1.0, 1.0),
        SimEvent::Spotted { .. } => one("spotted", 1.0, 1.0),
        SimEvent::Pad { .. } => one("pad", 1.0, 1.0),
        SimEvent::EnterRoom { .. } => one("room", 1.0, 1.0),
        SimEvent::Checkpoint { .. } => one("checkpoint", 1.0, 1.0),
        SimEvent::Gate { ok, .. } => one(if *ok { "gate.ok" } else { "gate.miss" }, 1.0, 1.0),
        SimEvent::CourseStart { .. } => one("course.start", 1.0, 1.0),
        SimEvent::CourseFinish { new_best, .. } => one(if *new_best { "course.best" } else { "course.finish" }, 1.0, 1.0),
        SimEvent::Swing { heavy, .. } => one(if *heavy { "swing.heavy" } else { "swing" }, 1.0, 1.0),
        SimEvent::Strike { power, element, crit, .. } => {
            let v = (power.sqrt() / 4.0).clamp(0.4, 1.1);
            let mut out = one(&of("strike", *element), v, 1.12 - 0.15 * v);
            if *crit {
                out.push(("crit".into(), 1.0, 1.0));
            }
            out
        }
        SimEvent::Slain { size, .. } => {
            let k = size.clamp(0.3, 1.6);
            one("slain", k.sqrt(), 1.25 / k.powf(0.7))
        }
        SimEvent::Slam { radius, .. } => {
            let k = (radius / 2.5).clamp(0.6, 1.5);
            one("slam", k.sqrt(), 1.0 / k.powf(0.4))
        }
        SimEvent::Spell { element, .. } => one(&of("spell", *element), 1.0, 1.0),
        SimEvent::Blast { element, .. } => one(&of("blast", *element), 1.0, 1.0),
        SimEvent::Coin { .. } => one("coin", 1.0, 1.0),
        // Drops chime by rarity: rares ring, uniques ring a chord.
        SimEvent::Loot { rarity, .. } => {
            one(["loot", "loot.magic", "loot.rare", "loot.unique"][(*rarity as usize).min(3)], 1.0, 1.0)
        }
        SimEvent::Pickup { .. } => one("pickup", 1.0, 1.0),
        SimEvent::Potion { .. } => one("potion", 1.0, 1.0),
        SimEvent::Block { .. } => one("block", 1.0, 1.0),
        SimEvent::LevelUp { .. } => one("level_up", 1.0, 1.0),
        // (A game of `pav_core::games` that starts anew makes its own.)
        SimEvent::Travel { place: u32::MAX } => Vec::new(),
        SimEvent::Travel { .. } => one("travel", 1.0, 1.0),
        SimEvent::Spawned { .. } | SimEvent::ExitRoom { .. } | SimEvent::Burst { .. } => Vec::new(),
    }
}

/// Where an event is heard from (None: everywhere alike).
pub fn event_pos(ev: &SimEvent) -> Option<Vec3> {
    match ev {
        SimEvent::Sound { pos, .. } | SimEvent::Speak { pos, .. } => *pos,
        SimEvent::Jump { pos }
        | SimEvent::Land { pos, .. }
        | SimEvent::Step { pos }
        | SimEvent::Throw { pos }
        | SimEvent::Explosion { pos, .. }
        | SimEvent::Impact { pos, .. }
        | SimEvent::Hit { pos, .. }
        | SimEvent::Splash { pos }
        | SimEvent::Grab { pos }
        | SimEvent::Roll { pos }
        | SimEvent::Break { pos }
        | SimEvent::Crack { pos }
        | SimEvent::Bounce { pos }
        | SimEvent::Shot { pos }
        | SimEvent::Damage { pos }
        | SimEvent::Destroyed { pos, .. }
        | SimEvent::Swing { pos, .. }
        | SimEvent::Strike { pos, .. }
        | SimEvent::Slain { pos, .. }
        | SimEvent::Slam { pos, .. }
        | SimEvent::Blast { pos, .. }
        | SimEvent::Spell { pos, .. }
        | SimEvent::Coin { pos }
        | SimEvent::Loot { pos, .. }
        | SimEvent::Pickup { pos, .. }
        | SimEvent::Block { pos } => Some(*pos),
        _ => None,
    }
}

/// A footstep carries this far (m). Everything else fades with the distance until nobody hears it.
const STEPS_CARRY: f32 = 16.0;
/// What is fainter than this share of itself is not played: the mixer has so many voices.
const FAINT: f32 = 0.05;

/// The playings an event asks for, by where the listener is.
pub fn plays(ev: &SimEvent, l: &Listener) -> Vec<(String, Play)> {
    let (pan, near) = match event_pos(ev) {
        Some(p) => {
            let d = p - l.pos;
            let far = matches!(ev, SimEvent::Step { .. }) && d.length() > STEPS_CARRY;
            let near = if far { 0.0 } else { 1.0 / (1.0 + (d.length() / 14.0).powi(2)) };
            ((d.dot(l.right) / 12.0).clamp(-0.85, 0.85), near)
        }
        None => (0.0, 1.0),
    };
    if near < FAINT {
        return Vec::new();
    }
    sounds_for(ev).into_iter().map(|(n, gain, pitch)| (n, Play { gain: gain * near, pitch, pan, delay: 0.0 })).collect()
}
