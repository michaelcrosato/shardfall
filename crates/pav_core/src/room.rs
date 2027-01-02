//! Rooms: showcase spaces described by data files in `rooms/` (TOML). A room is a tile layout
//! plus metadata (info card, primary device, movement model, camera defaults, parameter
//! overrides) and free-placed objects. Room files hot-reload; new ones need no rebuild.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use glam::Vec3;
use serde::{Deserialize, Serialize};

use crate::character::MovementModel;
use crate::choice_enum;
use crate::entity::{Behavior, BodyKind, Hazard};
use crate::joints::JointKind;
use crate::level::{LabelDef, Layout};
use crate::params::ParamValue;
use crate::shape::{Look, Shape};
use crate::softbody::SoftDef;
use crate::statics::Facing;

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/rooms.rs"));
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Device {
    #[default]
    KeyboardMouse,
    Gamepad,
}

/// The door cell (inside the room, on its edge) and the direction out of the room.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entrance {
    pub at: [i32; 2],
    pub facing: Facing,
}

impl Default for Entrance {
    /// None given (`is_none`).
    fn default() -> Self {
        Self { at: [-1, -1], facing: Facing::South }
    }
}

impl Entrance {
    pub fn is_none(&self) -> bool {
        self.at == [-1, -1]
    }
}

/// An object placed freely in the room (position in layout space: x = column, z = row).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObjectDef {
    #[serde(default)]
    pub name: String,
    #[serde(default = "box_shape")]
    pub shape: Shape,
    /// Reusable procedural prop. Its named parts replace shape/color/look for rendering.
    #[serde(default)]
    pub asset: Option<String>,
    #[serde(default = "one")]
    pub scale: f32,
    /// A prop's variant: its chance, jitter and pick (0: as authored).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub seed: u32,
    /// A prop's palette: colours for the theme roles its parts name (`$wall` = "#5a6b7c").
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub roles: BTreeMap<String, String>,
    /// A family's knob values (`params = { height = 70 }`), over the preset `asset` names
    /// (`LIB/core/fence:low`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub params: crate::props::Params,
    /// `asset_edit` patch ops applied to this copy only (`patch = [{ op = "scale", by = 0.5 }]`):
    /// a one-off variant such as a defect on show. Publish a variant that rooms reuse instead.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub patch: Vec<serde_json::Value>,
    pub pos: Vec3,
    /// Rotation about the vertical axis (degrees).
    #[serde(default)]
    pub yaw: f32,
    /// Tilt about the object's X axis and Z axis (degrees): ramps, seesaws.
    #[serde(default)]
    pub pitch: f32,
    #[serde(default)]
    pub roll: f32,
    #[serde(default = "gray")]
    pub color: String,
    #[serde(default = "dynamic")]
    pub body: BodyKind,
    #[serde(default)]
    pub look: Look,
    #[serde(default)]
    pub emissive: f32,
    #[serde(default)]
    pub behavior: Behavior,
    #[serde(default)]
    pub hazard: Option<Hazard>,
    #[serde(default = "one")]
    pub density: f32,
    #[serde(default = "half")]
    pub friction: f32,
    #[serde(default)]
    pub restitution: f32,
    /// Air drag (linear and angular damping, 0 = none).
    #[serde(default)]
    pub damping: f32,
    /// A deformable body instead of a rigid one (jelly, ball, cloth, rope).
    #[serde(default)]
    pub soft: Option<SoftDef>,
    /// Visual-only effects: a point light, a particle emitter, a screen distortion.
    #[serde(default)]
    pub light: Option<crate::fxdef::LightDef>,
    #[serde(default)]
    pub particles: Option<crate::fxdef::EmitterDef>,
    #[serde(default)]
    pub distortion: Option<crate::fxdef::DistortDef>,
    /// A drivable vehicle (`shape`, `body` and colour come from the vehicle instead); `pos` is
    /// where its wheels / skids stand.
    #[serde(default)]
    pub vehicle: Option<crate::vehicle::VehicleDef>,
    /// Shootable (enemies, bosses): hp, score, signal, finish, bar, sway, phases.
    #[serde(default)]
    pub health: Option<crate::entity::HealthDef>,
    /// Moves in the wind (drawing only): "leaves" for canopies and banners, "grass" for tufts.
    #[serde(default)]
    pub sway: crate::shape::Sway,
}

impl ObjectDef {
    /// What a message calls it: its name, or what it is and where.
    pub fn called(&self) -> String {
        match (&self.name[..], &self.asset) {
            ("", Some(a)) => format!("the object without a name ({a}, at {:?})", self.pos.to_array()),
            ("", None) => format!("the object without a name (at {:?})", self.pos.to_array()),
            (name, _) => format!("object '{name}'"),
        }
    }

    /// Rotation in the room's own frame.
    pub fn local_rot(&self) -> glam::Quat {
        glam::Quat::from_euler(glam::EulerRot::YXZ, self.yaw.to_radians(), self.pitch.to_radians(), self.roll.to_radians())
    }

    /// A prop's library name, its definition with `patch` applied, and its knob values. Errors:
    /// not a prop, an asset this build lacks, bad knob values or a patch that does not apply.
    pub fn placed(&self) -> Result<(String, std::sync::Arc<crate::props::PropDef>, crate::props::Params), String> {
        let asset = self.asset.as_deref().ok_or_else(|| format!("{} places no asset", self.called()))?;
        let (name, definition, params) = crate::props::resolve_placed(asset, &self.params)?;
        let definition = crate::props::patched(&definition, &self.patch).map_err(|e| format!("{}: {e}", self.called()))?;
        Ok((name, definition, params))
    }
}

fn box_shape() -> Shape {
    Shape::Box { half: Vec3::splat(0.5) }
}
fn is_zero(seed: &u32) -> bool {
    *seed == 0
}

fn one() -> f32 {
    1.0
}
fn half() -> f32 {
    0.5
}

/// A joint between two named objects (or an object and the world), anchored at `at`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JointDef {
    pub a: String,
    /// The other object; empty = fixed to the world.
    #[serde(default)]
    pub b: String,
    /// Anchor point in layout space (x = column, y = height, z = row).
    pub at: Vec3,
    /// Anchor on `b` (or the world) when it differs from `at`: a spring that starts stretched.
    #[serde(default)]
    pub at_b: Option<Vec3>,
    pub joint: JointKind,
}

choice_enum! {
    #[derive(Default)]
    pub enum ChainStyle {
        /// Capsule links joined end to end.
        #[default]
        Chain => "chain",
        /// Planks hinged edge to edge: a walkable rope bridge.
        Bridge => "bridge",
    }
}

/// A generated chain or rope bridge between two points (layout space).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ChainDef {
    pub from: Vec3,
    pub to: Vec3,
    pub style: ChainStyle,
    pub links: u32,
    /// Chain link radius / plank thickness (m).
    pub radius: f32,
    /// Bridge width (m).
    pub width: f32,
    /// Extra slack: the chain hangs this fraction of its span lower in the middle.
    pub sag: f32,
    pub color: String,
    pub density: f32,
    /// Air drag on the links (calms bouncing bridges).
    pub damping: f32,
    /// Ends fixed to the world (default: the start always, the end for bridges) ...
    pub fix_from: bool,
    pub fix_to: Option<bool>,
    /// ... or tied to named objects.
    pub attach_from: String,
    pub attach_to: String,
}

impl Default for ChainDef {
    fn default() -> Self {
        Self {
            from: Vec3::ZERO,
            to: Vec3::new(0.0, -3.0, 0.0),
            style: ChainStyle::Chain,
            links: 10,
            radius: 0.07,
            width: 1.4,
            sag: 0.0,
            color: "#8a8f99".into(),
            // Wood/steel-ish: light links make joints unstable under a character's weight.
            density: 400.0,
            damping: 0.3,
            fix_from: true,
            fix_to: None,
            attach_from: String::new(),
            attach_to: String::new(),
        }
    }
}

fn walked() -> bool {
    true
}

fn gray() -> String {
    "#b0b0b0".into()
}
fn dynamic() -> BodyKind {
    BodyKind::Dynamic
}
fn room_height() -> f32 {
    8.0
}

fn misc() -> String {
    "misc".into()
}

/// A station guide (`[learn]` in a room file). Plain words; explain jargon the first time
/// (or list it in `terms`, the field guide explains it).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Learn {
    /// What you are looking at, in a few sentences.
    pub what: String,
    /// How it works, step by step.
    pub how: Vec<String>,
    /// Where games use it: "Title: text" (name real games where it is well known).
    pub uses: Vec<String>,
    /// Phrases to ask for it ("normal-mapped 2D lights with soft shadows").
    pub ask: Vec<String>,
    /// What it costs and what makes it cost more.
    pub cost: String,
    /// Settings that drive it (paths as in `pav params`, e.g. "view.bloom" or
    /// "movement.jump_height"): live controls on the guide.
    pub knobs: Vec<String>,
    /// The key code, quoted from the engine.
    pub code: Vec<CodeSnippet>,
    /// Field guide words this station uses (`pav guide` / the in-game field guide).
    pub terms: Vec<String>,
}

impl Learn {
    pub fn is_empty(&self) -> bool {
        *self == Learn::default()
    }
}

impl RoomDef {
    /// The room's pads in legend order: label and note.
    pub fn pads(&self) -> Vec<(&str, &str)> {
        self.layout
            .legend
            .values()
            .filter_map(|t| t.zone.as_ref())
            .filter(|z| z.kind == crate::zones::ZoneKind::Pad && !z.label.is_empty())
            .map(|z| (z.label.as_str(), z.note.as_str()))
            .collect()
    }
}

/// A piece of engine code on a station guide.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CodeSnippet {
    pub title: String,
    /// Where it lives (repository path), e.g. "crates/pav_render/src/shaders/post.wgsl".
    pub file: String,
    /// "wgsl" or "rust".
    pub lang: String,
    pub src: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoomDef {
    #[serde(default)]
    pub name: String,
    /// Info card: what the room demonstrates.
    #[serde(default)]
    pub about: String,
    /// Info card: things to try.
    #[serde(default, rename = "try")]
    pub try_list: Vec<String>,
    /// Pavilion wing (movement, physics, animation, vfx, aesthetic, genre, misc).
    #[serde(default = "misc")]
    pub wing: String,
    /// Order inside the wing.
    #[serde(default)]
    pub order: i32,
    /// The device the room is designed for.
    #[serde(default)]
    pub primary_device: Device,
    /// The movement model the room is designed for (applied while inside).
    #[serde(default)]
    pub movement_model: Option<MovementModel>,
    /// Camera defaults while inside (camera.* parameter names without the prefix).
    #[serde(default, deserialize_with = "crate::params::tables")]
    pub camera: BTreeMap<String, ParamValue>,
    /// Simulation parameter overrides while inside (full paths, e.g. "movement.jump_height"; a table of
    /// its own, `[params.movement]`, says the same).
    #[serde(default, deserialize_with = "crate::params::tables")]
    pub params: BTreeMap<String, ParamValue>,
    /// View setting overrides while inside (`pav params prefix=view`, without the `view.`):
    /// e.g. "light.sun_intensity" = 0.1, bloom = 0.8, sky = "#101830". (Or `[view.light]` with
    /// sun_intensity = 0.1.)
    #[serde(default, deserialize_with = "crate::params::tables")]
    pub view: BTreeMap<String, ParamValue>,
    /// What is heard here: `music` (a track of sound/music.toml, or the game's own), its
    /// `intensity` (0..1), and the room's `echo` and `wet` (0..1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<crate::frame::Ambience>,
    /// Room-specific control guide lines: [action, keys].
    #[serde(default)]
    pub controls: Vec<[String; 2]>,
    /// Keyboard remapping while inside: action -> physical key names, e.g.
    /// `jump = ["KeyW"]`. Actions: move_up, move_down, move_left, move_right, jump, crouch,
    /// crawl, use, focus, interact. Key names follow the physical layout (KeyA, Digit1,
    /// Space, ShiftLeft, ArrowUp, ...).
    #[serde(default)]
    pub keys: BTreeMap<String, Vec<String>>,
    /// Free-form settings for a game built on `crate::games` whose level this is (its rules'
    /// numbers): the game's `build` reads them.
    #[serde(default, skip_serializing_if = "toml::Table::is_empty")]
    pub game: toml::Table,
    /// HUD overlays opened while inside: "feel" (feel metrics).
    #[serde(default)]
    pub overlays: Vec<String>,
    /// The station guide: what you are looking at, how it works, where games use it and how
    /// to ask for it (H in the game; the `room` tool prints it).
    #[serde(default)]
    pub learn: Learn,
    /// Whether somebody walks here. `false` in a game where the player points and takes (a battle seen from
    /// above, a board): no character, and the camera stands over the `player` marker, or the level's middle.
    #[serde(default = "walked", skip_serializing_if = "Clone::clone")]
    pub player: bool,
    /// Height of the room's volume (m): above it (plus a margin) you count as outside, which
    /// cancels its courses. Raise it for rooms you fly in.
    #[serde(default = "room_height")]
    pub height: f32,
    /// The way in from the corridor. A game's level does without: it begins at its `player` marker.
    #[serde(default, skip_serializing_if = "Entrance::is_none")]
    pub entrance: Entrance,
    pub layout: Layout,
    /// Free-placed text (positions in layout space).
    #[serde(default, rename = "label")]
    pub labels: Vec<LabelDef>,
    #[serde(default, rename = "joint")]
    pub joints: Vec<JointDef>,
    #[serde(default, rename = "chain")]
    pub chains: Vec<ChainDef>,
    #[serde(default, rename = "npc")]
    pub npcs: Vec<NpcDef>,
    #[serde(default, rename = "object")]
    pub objects: Vec<ObjectDef>,
}

/// A non-player character or creature (layout space).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NpcDef {
    #[serde(default)]
    pub name: String,
    /// Body plan preset: biped | spider | lizard | beetle | blob.
    #[serde(default)]
    pub kind: crate::puppet::BodyPlan,
    /// Feet position (layout space).
    pub pos: Vec3,
    /// Facing (degrees about Y, 0 = +Z / south).
    #[serde(default)]
    pub yaw: f32,
    #[serde(default)]
    pub ai: crate::ai::AiDef,
    /// Fraction of full speed (0..1).
    #[serde(default = "half_speed")]
    pub speed: f32,
    /// Seconds between hops (0 = never).
    #[serde(default)]
    pub hop: f32,
    /// Puppet settings over the preset (any puppet field: colours, proportions, look...).
    #[serde(default)]
    pub look: toml::Table,
    /// Looks and moves like this playable character of Shardfall (`game/heroes.toml`), `look` over that.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub hero: String,
    /// A performance: motion clips (`SET/Clip`, see the `clips` tool) and then moves
    /// (anim/moves.toml), played one after another for ever.
    #[serde(default)]
    pub clips: Vec<String>,
    #[serde(default)]
    pub moves: Vec<String>,
    /// Seconds each looping clip plays before the next (default 5).
    #[serde(default)]
    pub hold: f32,
    /// Clips mirrored left to right, or played on the upper body only (the legs keep walking).
    #[serde(default)]
    pub mirror: bool,
    #[serde(default)]
    pub upper: bool,
    /// Speed of the performance (1 = as captured).
    #[serde(default)]
    pub tempo: f32,
    /// Sits on the room object of this name through its prop's `sit` socket: placed in front of
    /// the socket, facing the way the seat faces, so its first clip's pelvis lands on the seat
    /// (`pos` and `yaw` are ignored). Give it a sitting clip, and the seat `body = "none"`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub seat: String,
}

fn half_speed() -> f32 {
    0.5
}

impl NpcDef {
    /// The performance (`clips`, `moves`), resolved; None when there is none.
    pub fn perform(&self) -> Result<Option<crate::ai::Perform>, String> {
        if self.clips.is_empty() && self.moves.is_empty() {
            return Ok(None);
        }
        let lib = crate::clips::library();
        let clips = self
            .clips
            .iter()
            .map(|c| lib.find(c).ok_or_else(|| format!("npc '{}': no clip '{c}' (the clips tool lists them)", self.name)))
            .collect::<Result<Vec<_>, _>>()?;
        let moves = self
            .moves
            .iter()
            .map(|m| {
                crate::moves::MoveId::named(m)
                    .filter(|m| m.index() != 0)
                    .map(|m| m.index())
                    .ok_or_else(|| format!("npc '{}': no move '{m}' (anim/moves.toml)", self.name))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut flags = 0;
        if self.mirror {
            flags |= crate::clips::MIRROR;
        }
        if self.upper {
            flags |= crate::clips::UPPER;
        }
        Ok(Some(crate::ai::Perform::new(clips, moves, flags, if self.hold > 0.0 { self.hold } else { 5.0 }, self.tempo)))
    }

    /// The preset for `kind` with `look` applied.
    pub fn puppet(&self) -> Result<crate::puppet::PuppetDef, String> {
        let preset = if self.hero.is_empty() {
            crate::puppet::PuppetDef::preset(self.kind)
        } else {
            let d = crate::arpg::data::data();
            let hero = d.character(&self.hero);
            hero.ok_or_else(|| format!("npc '{}': no hero '{}' (game/heroes.toml)", self.name, self.hero))?.puppet.clone()
        };
        if self.look.is_empty() {
            return Ok(preset);
        }
        let mut table = toml::Table::try_from(&preset).map_err(|e| e.to_string())?;
        for (k, v) in &self.look {
            if !crate::puppet::PuppetDef::is_look_setting(&table, k) {
                return Err(format!("npc '{}': unknown look setting '{k}'", self.name));
            }
            table.insert(k.clone(), v.clone());
        }
        toml::Value::Table(table).try_into().map_err(|e: toml::de::Error| format!("npc '{}': {e}", self.name))
    }
}

impl RoomDef {
    pub fn parse(text: &str) -> Result<RoomDef, String> {
        let mut def: RoomDef = toml::from_str(text).map_err(|e| explain(text, &e))?;
        // A library prop stands still unless the file says otherwise; other objects fall.
        if def.objects.iter().any(|o| o.asset.is_some() && o.body == BodyKind::Dynamic) {
            let raw: toml::Table = toml::from_str(text).map_err(|e| e.to_string())?;
            let raws = raw.get("object").and_then(|o| o.as_array()).into_iter().flatten();
            for (o, raw) in def.objects.iter_mut().zip(raws) {
                if o.asset.is_some() && raw.get("body").is_none() {
                    o.body = if o.behavior == Behavior::None { BodyKind::Fixed } else { BodyKind::None };
                }
            }
        }
        def.validate()?;
        Ok(def)
    }

    /// Checks things the parser cannot (unknown legend characters, entrance on the map...).
    pub fn validate(&self) -> Result<(), String> {
        for (n, object) in self.objects.iter().enumerate() {
            if let Some(asset) = &object.asset {
                let what = format!("object {} ({asset})", n + 1);
                crate::props::canonical_placed(asset).map_err(|e| format!("{what}: {e}"))?;
                crate::prop_instance::validate_roles(&object.roles).map_err(|e| format!("{what}: {e}"))?;
                crate::prop_instance::validate_scale(object.scale)?;
                crate::prop_instance::validate_pose(object.pos, object.local_rot())?;
                if !matches!(object.body, BodyKind::Fixed | BodyKind::None) {
                    return Err(format!("{what}: a library prop's body is \"fixed\" or \"none\""));
                }
                if object.soft.is_some() || object.vehicle.is_some() {
                    return Err(format!("{what}: soft bodies and vehicles are not for library props"));
                }
                if object.behavior != Behavior::None && object.body != BodyKind::None {
                    return Err(format!("{what}: a prop that moves needs body = \"none\""));
                }
            }
        }
        for n in &self.npcs {
            let p = n.puppet()?;
            for (field, clip) in [("idle_clip", &p.idle_clip), ("walk_clip", &p.walk_clip)] {
                if !clip.is_empty() && crate::clips::find(clip).is_none() {
                    return Err(format!("npc '{}': no clip '{clip}' for {field} (the clips tool lists them)", n.name));
                }
            }
            n.perform()?;
            if !p.weapon.asset.is_empty() {
                let parts = crate::props::resolve_parts(&p.weapon.asset, 0).map_err(|e| format!("npc '{}': {e}", n.name))?;
                if !parts.sockets.contains_key("grip") {
                    return Err(format!("npc '{}': {} has no grip socket to hold it by", n.name, p.weapon.asset));
                }
            }
            self.seat_spot(n)?;
        }
        let (w, h) = self.layout.extent();
        if w == 0 || h == 0 {
            return Err("layout has no map rows".into());
        }
        let [c, r] = self.entrance.at;
        if self.entrance.is_none() {
            let begins = self.layout.legend.values().any(|t| t.marker.as_deref() == Some("player"));
            if self.player && !begins {
                return Err("where does one begin? Give a character of the map `marker = \"player\"` in its legend (a room of \
                     the halls has `entrance = { at = [5, 9], facing = \"south\" }`, a gap in its outer wall)"
                    .into());
            }
        } else if c < 0 || r < 0 || c >= w || r >= h {
            return Err(format!("entrance {:?} is outside the {w}x{h} map", self.entrance.at));
        }
        let mut missing = Vec::new();
        for l in &self.layout.layers {
            for ch in l.map.chars() {
                if ch != ' ' && ch != '\n' && ch != '\r' && ch != '.' && !self.layout.legend.contains_key(&ch.to_string()) {
                    if !missing.contains(&ch) {
                        missing.push(ch);
                    }
                }
            }
        }
        if !missing.is_empty() {
            return Err(format!("map characters without a legend entry: {missing:?}"));
        }
        for l in &self.labels {
            if l.pos.is_none() {
                return Err(format!("label '{}' needs pos = [x, y, z]", l.text));
            }
        }
        for (k, t) in &self.layout.legend {
            if let Some(z) = &t.zone {
                if z.y1 <= z.y0 {
                    return Err(format!("legend '{k}': zone y1 must be above y0"));
                }
            }
        }
        Ok(())
    }

    /// Where a seated performer's feet go (layout space) and which way it faces (degrees), from
    /// the `sit` socket of the object it sits on; None when it has no `seat`.
    pub fn seat_spot(&self, n: &NpcDef) -> Result<Option<(Vec3, f32)>, String> {
        if n.seat.is_empty() {
            return Ok(None);
        }
        let fail = |what: String| format!("npc '{}': seat '{}' {what}", n.name, n.seat);
        let o = self.objects.iter().find(|o| o.name == n.seat).ok_or_else(|| fail("is not an object of this room".into()))?;
        let (_, def, params) = o.placed().map_err(&fail)?;
        let parts = def.variant_with(&params, o.seed);
        let socket = parts.sockets.get("sit").ok_or_else(|| fail(format!("({}) has no sit socket", def.doc.name)))?;
        let rot = o.local_rot();
        let at = o.pos + rot * (socket.pos * o.scale);
        let front = rot * socket.rot * Vec3::Z;
        let front = Vec3::new(front.x, 0.0, front.z).normalize_or(Vec3::Z);
        // The first clip's pelvis sits this far ahead of the feet (sitting clips: behind them).
        let ahead = n
            .clips
            .first()
            .and_then(|name| crate::clips::find(name))
            .and_then(|id| crate::clips::with(id, |clip| clip.key_at(0.0).hips[0]))
            .unwrap_or(0.0);
        let hip = crate::clips::hip_height(&n.puppet()?);
        let feet = at - front * (ahead / 100.0 * hip);
        Ok(Some((Vec3::new(feet.x, o.pos.y, feet.z), front.x.atan2(front.z).to_degrees())))
    }

    /// Player start for a standalone room: the "player" marker, else just inside the entrance.
    pub fn local_start(&self) -> Vec3 {
        if self.entrance.is_none() {
            let (w, h) = self.layout.extent();
            return Vec3::new(w as f32 * 0.5, 0.0, h as f32 * 0.5);
        }
        let [c, r] = self.entrance.at;
        Vec3::new(c as f32 + 0.5, 0.0, r as f32 + 0.5) - self.entrance.facing.dir() * 1.5
    }
}

/// What is wrong with a level's text, and how the template has the field it is about.
fn explain(text: &str, e: &toml::de::Error) -> String {
    let line = e.span().and_then(|s| text.get(..s.start)).map(|before| {
        let from = before.rfind('\n').map_or(0, |i| i + 1);
        text[from..].lines().next().unwrap_or("")
    });
    let mut words = e.message().split('`').skip(1).step_by(2);
    if let (true, Some(wrong)) = (e.message().starts_with("unknown field"), words.next()) {
        // (Its own list of what there is runs to forty names: the nearest comes first.)
        let hint = crate::issue::unknown("field", wrong, words);
        let at = e.span().map_or(1, |s| text[..s.start.min(text.len())].lines().count().max(1));
        return format!("line {at}: {hint}");
    }
    let named = e.message().split('`').nth(1).filter(|_| e.message().starts_with("missing field"));
    let of_line = line.and_then(|l| l.split_once('=')).map(|(k, _)| k.trim());
    let template = crate::games::repo_file("rooms/_template.toml").unwrap_or_default();
    let says = |key: &str| {
        let says = |l: &&str| l.trim_start_matches('#').trim_start().split_once('=').is_some_and(|(k, _)| k.trim() == key);
        template.lines().find(says)
    };
    // (`shape = { half = [1, 1, 1] }` lacks a `type`: what the template says of a shape tells.)
    match [named, of_line].into_iter().flatten().filter(|k| !k.is_empty()).find_map(says) {
        Some(l) => format!("{e}rooms/_template.toml has: {}", l.trim_start_matches('#').trim()),
        None => e.to_string(),
    }
}

/// A room file's text and where it came from.
#[derive(Clone, Debug)]
pub struct RoomSource {
    pub key: String,
    pub text: String,
    pub path: Option<PathBuf>,
}

/// The directory room files are read (and hot-reloaded) from, if any: `PAV_ROOMS`, then
/// `./rooms`, then `rooms/` next to the executable.
pub fn rooms_dir() -> Option<PathBuf> {
    if let Ok(d) = std::env::var("PAV_ROOMS") {
        return Some(PathBuf::from(d));
    }
    let cwd = PathBuf::from("rooms");
    if cwd.is_dir() {
        return Some(cwd);
    }
    let exe = std::env::current_exe().ok()?.parent()?.join("rooms");
    exe.is_dir().then_some(exe)
}

/// Embedded room files, overridden/extended by files in `dir`. Names starting with '_' are
/// templates and are skipped.
pub fn load_sources(dir: Option<&Path>) -> Vec<RoomSource> {
    let mut out: Vec<RoomSource> =
        embedded::EMBEDDED.iter().map(|(k, t)| RoomSource { key: k.to_string(), text: t.to_string(), path: None }).collect();
    if let Some(dir) = dir {
        if let Ok(rd) = std::fs::read_dir(dir) {
            let mut files: Vec<PathBuf> =
                rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "toml")).collect();
            files.sort();
            for p in files {
                let key = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                let Ok(text) = std::fs::read_to_string(&p) else { continue };
                match out.iter_mut().find(|r| r.key == key) {
                    Some(r) => {
                        r.text = text;
                        r.path = Some(p);
                    }
                    None => out.push(RoomSource { key, text, path: Some(p) }),
                }
            }
        }
    }
    out.retain(|r| !r.key.starts_with('_'));
    out
}

/// Parses sources; returns the good rooms and (key, error) for the bad ones.
pub fn parse_all(sources: &[RoomSource]) -> (Vec<(String, RoomDef)>, Vec<(String, String)>) {
    let mut ok = Vec::new();
    let mut bad = Vec::new();
    for s in sources {
        match RoomDef::parse(&s.text) {
            Ok(d) if d.entrance.is_none() && !s.key.starts_with('_') => bad.push((
                s.key.clone(),
                "no entrance: a room of the halls needs the gap in its wall, `entrance = { at = [5, 9], facing = \"south\" }`"
                    .into(),
            )),
            Ok(d) => ok.push((s.key.clone(), d)),
            Err(e) => bad.push((s.key.clone(), e)),
        }
    }
    (ok, bad)
}

/// A place the engine or the game itself is built from (`_plaza`, `_emberwatch`): from the rooms
/// folder when there is one, else as built in. A file that does not read keeps the built-in one,
/// with the error.
pub fn builtin(key: &str) -> (std::sync::Arc<RoomDef>, Option<String>) {
    let built_in = || {
        let text = embedded(key).unwrap_or_else(|| panic!("rooms/{key}.toml is not embedded"));
        std::sync::Arc::new(RoomDef::parse(text).unwrap_or_else(|e| panic!("rooms/{key}.toml: {e}")))
    };
    let disk = rooms_dir().and_then(|d| std::fs::read_to_string(d.join(format!("{key}.toml"))).ok());
    match disk.map(|text| RoomDef::parse(&text)) {
        Some(Ok(def)) => (std::sync::Arc::new(def), None),
        Some(Err(e)) => (built_in(), Some(format!("{key}: {e}"))),
        None => (built_in(), None),
    }
}

/// A room file as built in, by its key (`_plaza` too).
pub fn embedded(key: &str) -> Option<&'static str> {
    embedded::EMBEDDED.iter().find(|(k, _)| *k == key).map(|(_, t)| *t)
}

pub fn embedded_keys() -> Vec<&'static str> {
    embedded::EMBEDDED.iter().map(|(k, _)| *k).collect()
}
