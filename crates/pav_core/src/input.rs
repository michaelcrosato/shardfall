//! Device-independent input for one simulation tick. The host (window, agent, replay) fills
//! it; the simulation never sees devices. Directions are already in world space.

use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

/// What is held and pressed (`InputFrame::down`, `just`), a bit each: in a game on the hook, by these keys and by
/// these of a DualSense (Xbox's in the same places). A touch screen has those its game names.
pub mod buttons {
    /// Space, Cross.
    pub const JUMP: u32 = 1 << 0;
    /// C or Ctrl, Circle.
    pub const CROUCH: u32 = 1 << 1;
    /// E, the D-pad's right.
    pub const INTERACT: u32 = 1 << 2;
    /// F, Square or R2.
    pub const USE: u32 = 1 << 3;
    /// Shift, L2.
    pub const FOCUS: u32 = 1 << 4;
    pub const SPRINT: u32 = 1 << 5;
    /// The mouse's left button (a pad shoots with `USE`: take either).
    pub const PRIMARY: u32 = 1 << 6;
    pub const SECONDARY: u32 = 1 << 7;
    /// Z, Triangle.
    pub const CRAWL: u32 = 1 << 8;
    /// Shardfall: skill slots 3-6 (slots 1-2 are PRIMARY / SECONDARY), dodge and potion.
    pub const SKILL3: u32 = 1 << 9;
    pub const SKILL4: u32 = 1 << 10;
    pub const SKILL5: u32 = 1 << 11;
    pub const SKILL6: u32 = 1 << 12;
    pub const DODGE: u32 = 1 << 13;
    pub const POTION: u32 = 1 << 14;

    pub const NAMES: &[(&str, u32)] = &[
        ("jump", JUMP),
        ("crouch", CROUCH),
        ("interact", INTERACT),
        ("use", USE),
        ("focus", FOCUS),
        ("sprint", SPRINT),
        ("primary", PRIMARY),
        ("secondary", SECONDARY),
        ("crawl", CRAWL),
        ("skill3", SKILL3),
        ("skill4", SKILL4),
        ("skill5", SKILL5),
        ("skill6", SKILL6),
        ("dodge", DODGE),
        ("potion", POTION),
    ];

    pub fn from_name(n: &str) -> Option<u32> {
        NAMES.iter().find(|(k, _)| k.eq_ignore_ascii_case(n)).map(|(_, v)| *v)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct InputFrame {
    /// Desired movement on the ground plane: x = world +X, y = world +Z. Length <= 1.
    pub move_dir: Vec2,
    /// Vertical intent for climbing/flying/swimming (-1..1).
    #[serde(default)]
    pub vertical: f32,
    /// World-space aim point (mouse on the ground plane, or stick projection).
    #[serde(default)]
    pub aim: Option<Vec3>,
    /// Buttons held this tick.
    #[serde(default)]
    pub held: u32,
    /// Buttons that went down since the previous tick (never lost, even for short taps).
    #[serde(default)]
    pub pressed: u32,
    /// A menu action this tick (Shardfall: equip, sell, travel...), queued one per tick.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cmd: Option<crate::arpg::GameCmd>,
    /// The devices as they are, for a game that wants more than a walker's input.
    #[serde(default, skip_serializing_if = "Raw::idle")]
    pub raw: Raw,
}

/// The devices as they are: the same on a pad, keys and mouse, or a touch screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Raw {
    /// The left stick or the move keys as pushed: x right, y up (`move_dir` is the same turned
    /// by the camera).
    pub left: Vec2,
    pub right: Vec2,
    /// L2 and R2 (0..1).
    pub triggers: Vec2,
    /// How far the view was turned since the last tick (radians, x right, y up): the mouse, in
    /// a game whose screen has `mouse_look`, or the right stick.
    pub look: Vec2,
    /// The pointer on the screen: -1..1, x right, y up.
    pub pointer: Vec2,
    /// Esc or Options was pressed, in a game whose screen has `own_menu`.
    pub menu: bool,
    /// The row of the game's own menu that was taken (1 the first; 0 none), and which way a row
    /// with a value was turned (-1 or 1; 0 taken).
    pub choice: u8,
    pub turn: i8,
    /// The button of the game's own screen that was taken (`screen::Button::id`; 0 none), and the one the
    /// pointer or the pad is on.
    pub taken: u16,
    pub over: u16,
}

impl Raw {
    pub fn idle(&self) -> bool {
        *self == Raw::default()
    }
}

impl InputFrame {
    /// The same with one zero. Numbers have two, and they are equal to each other: a stick's that is rounded away to the
    /// left or up is -0, what comes over a network or out of a file is +0, and a hero who walks up by the one and the
    /// other looks to -180 and +180 degrees, and dodges differently from there on.
    pub fn plain(&self) -> Self {
        let v = |v: Vec2| v + Vec2::ZERO;
        let raw = Raw {
            left: v(self.raw.left),
            right: v(self.raw.right),
            triggers: v(self.raw.triggers),
            look: v(self.raw.look),
            pointer: v(self.raw.pointer),
            ..self.raw
        };
        let (move_dir, aim) = (v(self.move_dir), self.aim.map(|a| a + Vec3::ZERO));
        Self { move_dir, vertical: self.vertical + 0.0, aim, raw, ..*self }
    }

    /// Walks a character from where it stands toward a point, at a share of its top speed (0..1), and stands
    /// still there: what a game's `pre` returns for somebody it drives.
    pub fn toward(feet: Vec3, to: Vec3, pace: f32) -> Self {
        let way = Vec2::new(to.x - feet.x, to.z - feet.z);
        // (Slower over the last steps, or it would walk past and back.)
        let move_dir = way.normalize_or_zero() * pace.min(way.length() * 2.0).clamp(0.0, 1.0);
        Self { move_dir: if way.length() < 0.05 { Vec2::ZERO } else { move_dir }, ..Default::default() }
    }

    /// Forgets what happens once: a tick has had it.
    pub fn spend(&mut self) {
        self.pressed = 0;
        self.cmd = None;
        self.raw.look = Vec2::ZERO;
        (self.raw.menu, self.raw.choice, self.raw.turn, self.raw.taken) = (false, 0, 0, 0);
    }
    /// This one, with what was pressed in `before` as well, which no tick has had yet: where frames
    /// come faster than ticks, a press in one of them isn't lost to the next.
    pub fn after(mut self, before: &InputFrame) -> Self {
        self.as_meant_by(before);
        self.pressed |= before.pressed;
        self.cmd = self.cmd.or(before.cmd);
        self.raw.look += before.raw.look;
        self.raw.menu |= before.raw.menu;
        if self.raw.choice == 0 {
            (self.raw.choice, self.raw.turn) = (before.raw.choice, before.raw.turn);
        }
        if self.raw.taken == 0 {
            self.raw.taken = before.raw.taken;
        }
        self
    }
    /// What was pressed in `before`, and no tick has had yet, is done the way they were going and aiming then: a dodge goes
    /// there, though the stick has gone on since. (A press of its own goes by its own.)
    pub fn as_meant_by(&mut self, before: &InputFrame) {
        if before.pressed != 0 && self.pressed == 0 {
            (self.move_dir, self.vertical, self.raw.left) = (before.move_dir, before.vertical, before.raw.left);
            self.aim = before.aim.or(self.aim);
        }
    }
    /// Whether a button is held (`input.down(buttons::USE)`).
    pub fn down(&self, b: u32) -> bool {
        self.held & b != 0
    }
    /// Whether a button was pressed this tick.
    pub fn just(&self, b: u32) -> bool {
        self.pressed & b != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two pictures before a tick: the dodge of the first goes where the stick was then, and the stick's new way is the next tick's.
    #[test]
    fn a_press_waits_for_its_tick_with_the_way_it_was_meant() {
        let east = InputFrame {
            move_dir: Vec2::X,
            pressed: buttons::DODGE,
            held: buttons::DODGE,
            aim: Some(Vec3::X),
            ..Default::default()
        };
        let south = InputFrame { move_dir: Vec2::Y, aim: Some(Vec3::Z), ..Default::default() };
        let mut now = south.after(&east);
        assert_eq!((now.move_dir, now.pressed, now.aim), (Vec2::X, buttons::DODGE, Some(Vec3::X)));
        now.spend();
        let next = south.after(&now);
        assert_eq!((next.move_dir, next.pressed, next.aim), (Vec2::Y, 0, Some(Vec3::Z)));
        // One of its own goes by its own.
        let slash = InputFrame { pressed: buttons::PRIMARY, ..south };
        assert_eq!(slash.after(&east).move_dir, Vec2::Y);
    }
}
