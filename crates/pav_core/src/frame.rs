//! What the simulation publishes for rendering each tick. Cheap to clone (static geometry is
//! shared through `Arc`s).

use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};

use crate::entity::EntityId;
use crate::puppet::{PuppetDef, PuppetState};
use crate::shape::Visual;
use crate::statics::StaticWorld;

/// Animation state of a character, drawn as a puppet.
#[derive(Clone, Debug)]
pub struct PuppetFrame {
    pub state: PuppetState,
    /// Distance from the entity position (capsule centre) down to the feet.
    pub feet_offset: f32,
    /// Own look (NPCs); None = `RenderFrame::puppet_def`.
    pub def: Option<std::sync::Arc<PuppetDef>>,
    /// Creature feet and swinging chains.
    pub rig: Option<crate::rig::RigView>,
    /// Colour wash (hit flash, frozen, burning...) and its strength.
    pub tint: Option<([f32; 3], f32)>,
    /// Leaning as a whole about its feet: a rider, with the vehicle it sits in.
    pub lean: Option<Quat>,
}

#[derive(Clone, Debug)]
pub struct RenderObject {
    pub id: EntityId,
    pub pos: Vec3,
    pub rot: Quat,
    pub visual: Visual,
    /// Immutable parts belonging to this one object ID.
    pub prop: Option<crate::prop_instance::PropFrame>,
    pub puppet: Option<PuppetFrame>,
    /// Blink/highlight driver: bomb fuse seconds left, or < 0 for none.
    pub pulse: f32,
    /// Deformable body: particle positions and how to draw them.
    pub soft: Option<SoftView>,
    /// Car / helicopter parts (wheels, rotors).
    pub vehicle: Option<crate::vehicle::VehicleView>,
    /// A guard's vision cone.
    pub cone: Option<crate::stealth::ConeView>,
    /// Fixed scenery (no character, never moves, not a game actor): view filters treat it
    /// as part of the environment rather than the characters and objects.
    pub scenery: bool,
}

#[derive(Clone, Debug)]
pub struct SoftView {
    pub points: Vec<Vec3>,
    /// Surface triangles (cubes, balls, cloth); empty for ropes.
    pub surface: std::sync::Arc<Vec<[u32; 3]>>,
    /// Rope segments.
    pub segments: std::sync::Arc<Vec<[u32; 2]>>,
    /// Rope thickness.
    pub radius: f32,
    /// Sheets are seen from both sides.
    pub two_sided: bool,
}

/// Things that happened during a tick, for sound and effects.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SimEvent {
    Spawned {
        id: EntityId,
        pos: Vec3,
    },
    Impact {
        pos: Vec3,
        strength: f32,
    },
    Jump {
        pos: Vec3,
    },
    Land {
        pos: Vec3,
        speed: f32,
    },
    Explosion {
        pos: Vec3,
        radius: f32,
    },
    Step {
        pos: Vec3,
    },
    Throw {
        pos: Vec3,
    },
    EnterRoom {
        room: u16,
    },
    ExitRoom {
        room: u16,
    },
    Hit {
        pos: Vec3,
        strength: f32,
        /// The character struck, when it is one.
        #[serde(default)]
        target: Option<EntityId>,
    },
    Respawn {
        pos: Vec3,
    },
    CourseStart {
        pos: Vec3,
    },
    CourseFinish {
        pos: Vec3,
        time: f32,
        new_best: bool,
    },
    Gate {
        pos: Vec3,
        ok: bool,
    },
    Checkpoint {
        pos: Vec3,
    },
    Splash {
        pos: Vec3,
    },
    Pad {
        pos: Vec3,
    },
    /// A blaster shot, an enemy hit, an enemy destroyed.
    Shot {
        pos: Vec3,
    },
    Damage {
        pos: Vec3,
    },
    Destroyed {
        pos: Vec3,
        size: f32,
    },
    /// A guard raised the alarm.
    Spotted {
        pos: Vec3,
    },
    Grab {
        pos: Vec3,
    },
    Roll {
        pos: Vec3,
    },
    /// A tile starts crumbling / breaks.
    Crack {
        pos: Vec3,
    },
    Break {
        pos: Vec3,
    },
    Bounce {
        pos: Vec3,
    },
    /// Shardfall: a weapon swing, a hit landing (power = damage, element index), a kill, a
    /// slam, a spell cast, an explosion, gold, a potion, a block, a level-up.
    Swing {
        pos: Vec3,
        heavy: bool,
    },
    Strike {
        pos: Vec3,
        /// The damage as it would be on the first level, where a blow does about 7.
        power: f32,
        element: u8,
        crit: bool,
    },
    Slain {
        pos: Vec3,
        size: f32,
    },
    Slam {
        pos: Vec3,
        radius: f32,
    },
    Spell {
        pos: Vec3,
        element: u8,
    },
    Blast {
        pos: Vec3,
        element: u8,
    },
    Coin {
        pos: Vec3,
    },
    Potion {
        pos: Vec3,
    },
    Block {
        pos: Vec3,
    },
    LevelUp {
        pos: Vec3,
    },
    /// An item dropped (rarity 0 normal .. 3 unique) or was picked up.
    Loot {
        pos: Vec3,
        rarity: u8,
    },
    Pickup {
        pos: Vec3,
        rarity: u8,
    },
    /// Arrived somewhere else (Shardfall place code).
    Travel {
        place: u32,
    },
    /// A sound by its name (sound/sounds.toml, or a game's own), at `pos` or everywhere alike.
    Sound {
        name: std::borrow::Cow<'static, str>,
        pos: Option<Vec3>,
        gain: f32,
        pitch: f32,
    },
    /// A flash and sparks in a colour of a game's own (`SimEvent::burst`).
    Burst {
        pos: Vec3,
        color: crate::color::Color,
        size: f32,
    },
    /// Somebody says a line (`SimEvent::speak`): a murmur in their voice, a sound with a layer of `wave = "voice"`.
    Speak {
        voice: std::borrow::Cow<'static, str>,
        text: String,
        pos: Option<Vec3>,
    },
}

impl SimEvent {
    /// A sound or a puff that whoever stands at `feet` makes by moving and acting: one who is
    /// played ahead of a shared world made it already when they did it.
    pub fn of_mover(&self, feet: Vec3) -> bool {
        match self {
            SimEvent::Step { pos } | SimEvent::Roll { pos } | SimEvent::Jump { pos } => pos.distance(feet) < 1.2,
            SimEvent::Land { pos, .. } | SimEvent::Swing { pos, .. } => pos.distance(feet) < 1.6,
            _ => false,
        }
    }

    /// Plays the sound `name` at `pos`.
    pub fn sound(name: &'static str, pos: Vec3) -> Self {
        Self::Sound { name: name.into(), pos: Some(pos), gain: 1.0, pitch: 1.0 }
    }

    /// A flash and sparks at `pos` in a colour of your own, about `size` metres wide, with a light as strong: a shot
    /// that lands (0.3), a tower that goes up (1.5). Nothing is heard: push a sound of yours with it.
    pub fn burst(pos: Vec3, color: &str, size: f32) -> Self {
        Self::Burst { pos, color: crate::color::Color::hex(color), size }
    }

    /// Says `text` at `pos` in `voice` (`voice.man`, `voice.woman`, `voice.child`, `voice.ogre`, or a sound of your
    /// own with a layer of `wave = "voice"`): a murmur with the rhythm and melody of the line, no words one makes
    /// out, in any language. Show the words yourself (`Screen::label`, `Sim::say`).
    pub fn speak(voice: &'static str, text: impl Into<String>, pos: Vec3) -> Self {
        Self::Speak { voice: voice.into(), text: text.into(), pos: Some(pos) }
    }
}

/// What is heard all the time: the music and the room around it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Ambience {
    /// A track of sound/music.toml, or of the game's own.
    pub music: Option<String>,
    /// 0 calm .. 1 the thick of it: parts of the track come and go by it.
    pub intensity: f32,
    /// The room: how long it echoes (0 a closet .. 1 a cathedral) and how loud (0..1).
    pub echo: f32,
    pub wet: f32,
}

impl Default for Ambience {
    fn default() -> Self {
        Self { music: None, intensity: 0.0, echo: 0.4, wet: 0.5 }
    }
}

/// The room the player is in, for the HUD (info card, control guide, camera defaults).
#[derive(Clone, Debug)]
pub struct RoomInfo {
    pub id: u16,
    pub key: String,
    pub def: std::sync::Arc<crate::room::RoomDef>,
    /// Quarter turns (clockwise from above) the room was rotated by when placed.
    pub quarters: u8,
}

/// A projectile as drawn (velocity lets the view interpolate).
#[derive(Clone, Copy, Debug)]
pub struct ProjectileView {
    pub pos: Vec3,
    pub vel: Vec3,
    pub radius: f32,
    pub color: crate::color::Color,
}

/// Game state the HUD shows.
#[derive(Clone, Debug, Default)]
pub struct HudFrame {
    pub course: Option<crate::course::CourseHud>,
    pub last_result: Option<crate::course::CourseResult>,
    /// Short message and the tick it was posted.
    pub message: Option<(String, u64)>,
    pub feel: crate::feel::FeelReport,
    /// Camera cue from pads / camera zones, and a counter that changes with it.
    pub cue: Option<std::sync::Arc<crate::zones::CameraCue>>,
    pub cue_serial: u64,
    /// Player hit flash (seconds of invulnerability left).
    pub invuln: f32,
    pub model: String,
    pub physics: PhysicsStats,
    /// View settings from pads (applied on top of the room's), and a counter that changes.
    pub view: std::collections::BTreeMap<String, crate::params::ParamValue>,
    pub view_serial: u64,
    /// Boss health bar: name and remaining fraction.
    pub boss: Option<(String, f32)>,
    /// Something shootable stands within a shooter's reach of the player (`Sim::foe_near`).
    pub foe_near: bool,
    /// The last pad with a note the player stepped on: label, note, tick.
    pub pad_note: Option<(String, String, u64)>,
    /// The `games` game being played, by its key.
    pub play: Option<&'static str>,
    /// Its HUD lines (`Game::hud`).
    pub lines: Vec<String>,
    /// Its prompts (`Game::prompts`): an action (`pav_ui::controls`) and what it
    /// does; the window draws the device's own glyphs for each.
    pub prompts: Vec<(String, String)>,
    /// Its own HUD, menu, camera and mouse (`Game::screen`), and how well it goes
    /// (`Game::score`).
    pub screen: Option<std::sync::Arc<crate::games::Screen>>,
    pub score: Option<(f64, String)>,
    /// That game is won or lost.
    pub over: bool,
    /// The pavilion's plaza (`crate::plaza`), while the player is on it.
    pub plaza: Option<PlazaHud>,
    /// The car the player drives (`crate::vehicle`): its gear for the HUD.
    pub drive: Option<DriveHud>,
}

/// The car at the player's wheel, as the HUD shows it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DriveHud {
    /// The automatic gearbox's gear: -1 reverse, 1-5 forward.
    pub gear: i8,
    /// How far through the gear's band of speeds the car is, 0..1 (1: where it shifts up).
    pub rpm: f32,
}

/// The plaza's stations as the window shows them: their names over them, and the prompt of
/// the one the player stands at.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlazaHud {
    /// The station whose spot the player is on: an index into `plaza::STATIONS`.
    pub near: Option<usize>,
    /// The player's feet.
    pub feet: Vec3,
    /// The player has walked into the rift: through it to Shardfall.
    pub through: bool,
}

/// Physics counters for the stats overlay.
#[derive(Clone, Copy, Debug, Default)]
pub struct PhysicsStats {
    pub dynamic: usize,
    pub sleeping: usize,
    pub colliders: usize,
    pub joints: usize,
    pub soft_bodies: usize,
    pub particles: usize,
    pub contacts: usize,
    pub projectiles: usize,
}

#[derive(Clone, Debug)]
pub struct RenderFrame {
    pub tick: u64,
    pub time: f64,
    pub dt: f32,
    /// Last accepted live edit included in this frame. View interpolation must not mix it
    /// with an older revision before the application acknowledges drawing the ticket.
    pub live_edit_ticket: u64,
    pub objects: Vec<RenderObject>,
    pub statics: StaticWorld,
    /// Suggested camera focus (the player, or the scene centre).
    pub focus: Vec3,
    /// True when `focus` is a player character (enables cutaway/fade helpers).
    pub focus_is_player: bool,
    pub player: Option<EntityId>,
    /// Everyone's seat and character, where several play.
    pub seats: Vec<(u32, EntityId)>,
    /// Which place this is: copies of a game in the same one have the same number (a player's
    /// ghost is drawn only there).
    pub place: u32,
    pub puppet_def: PuppetDef,
    /// The room the player is in.
    pub room: Option<RoomInfo>,
    /// The room file whose camera and view hold here: `room`, else the plaza's
    /// (`World::scenery`).
    pub scenery: Option<RoomInfo>,
    /// The simulation's configuration (shared; changes when rooms override parameters).
    pub config: std::sync::Arc<crate::sim::SimConfig>,
    pub events: Vec<SimEvent>,
    pub projectiles: Vec<ProjectileView>,
    pub ambience: Ambience,
    pub hud: HudFrame,
    /// Shardfall state for the view and HUD (None outside the game).
    pub game: Option<std::sync::Arc<crate::arpg::GameFrame>>,
    /// Agent-readable playback controls for the animation stage.
    pub animation_preview: Option<crate::animation_preview::PreviewInfo>,
    pub studio_mode: crate::prop_preview::StudioMode,
    pub prop_preview: Option<crate::prop_preview::PropPreviewInfo>,
    pub creature_preview: Option<crate::creature_preview::CreaturePreviewInfo>,
    /// The generated native stage subject, separate from simulation entity geometry.
    pub creature: Option<crate::creature_preview::CreatureFrame>,
    /// Split screen (`games::Screen::split`): the same moment as each of the others at this machine sees it,
    /// with their seat. Their pictures go beside this one.
    pub beside: Vec<(u32, RenderFrame)>,
}
