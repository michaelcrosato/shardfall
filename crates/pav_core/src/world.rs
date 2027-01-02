//! The world: a pavilion hub at the centre (plaza + four corridors), rooms placed along the
//! corridors, and an infinite procedural wilderness around it. Everything streams around
//! interest points (the player, plus any extra points agents add), never around the camera.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use glam::{Quat, Vec2, Vec3};
use rapier::prelude::*;
use serde::{Deserialize, Serialize};

use crate::color::Color;
use crate::entity::{BodyKind, Entity, EntityId, Spawn};
use crate::frame::SimEvent;
use crate::level::Placement;
use crate::params::{self, ParamValue, Tunable};
use crate::physics::entity_tag;
use crate::room::RoomDef;
use crate::shape::{Look, Shape, Sway, Visual};
use crate::sim::{Sim, SimConfig};
use crate::statics::{Block, CHUNK_SIZE, Decor, Facing, RegionKey, chunk_ivec};
use crate::terrain::{Footprint, TerrainGen};

pub const PLAZA_HALF: f32 = 14.0;
pub const CORRIDOR_HALF: f32 = 3.0;
const ROOM_GAP: f32 = 3.0;
/// Rooms and the hub stay active within this distance of an interest point (m).
const ROOM_RADIUS: f32 = 40.0;
/// Soft bodies never sleep (every particle is worked out every tick), so a room of them wakes
/// only once someone is near its walls.
const SOFT_ROOM_RADIUS: f32 = 14.0;

/// Corridor directions: east, north, west, south.
const DIRS: [Facing; 4] = [Facing::East, Facing::North, Facing::West, Facing::South];

/// Which corridor a wing lives on.
pub fn wing_direction(wing: &str) -> Facing {
    match wing {
        "movement" | "aesthetic" => Facing::East,
        "physics" | "genre" => Facing::North,
        "animation" => Facing::West,
        _ => Facing::South,
    }
}

/// The sign name of a wing.
pub fn wing_title(wing: &str) -> &str {
    match wing {
        "movement" => "Movement & Feel Lab",
        "physics" => "Physics Lab",
        "animation" => "Animation Lab",
        "vfx" => "Visual Effects",
        "aesthetic" => "Styles & Filters",
        "genre" => "Genre Wing",
        "misc" => "Workshop",
        other => other,
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RoomSlot {
    pub id: u16,
    pub key: String,
    pub def: Arc<RoomDef>,
    pub place: Placement,
    pub min: Vec3,
    pub max: Vec3,
    /// Just inside the door / just outside it in the corridor (feet positions).
    pub inside: Vec3,
    pub outside: Vec3,
    /// Direction from outside to inside.
    pub inward: Vec3,
    pub built: bool,
}

impl RoomSlot {
    pub fn contains(&self, p: Vec3) -> bool {
        p.x >= self.min.x
            && p.x <= self.max.x
            && p.z >= self.min.z
            && p.z <= self.max.z
            && p.y > self.min.y - 2.0
            && p.y < self.max.y + 4.0
    }
    pub fn distance(&self, p: Vec3) -> f32 {
        let d = (self.min - p).max(p - self.max).max(Vec3::ZERO);
        Vec2::new(d.x, d.z).length()
    }
}

/// A sleeping entity (its region is dormant).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DormantEntity {
    pub entity: Entity,
    pub linvel: Vec3,
    pub angvel: Vec3,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct World {
    /// False for small test scenes (no hub, no terrain, no streaming).
    pub enabled: bool,
    pub rooms: Vec<RoomSlot>,
    pub hub_min: Vec3,
    pub hub_max: Vec3,
    pub hub_built: bool,
    pub footprint: Vec<(Vec2, Vec2)>,
    /// Corridor ends (feet positions) leading out into the wilderness.
    pub exits: Vec<Vec3>,
    /// The scene's own place file, whose view and camera hold wherever no room's do: the
    /// pavilion's plaza (`crate::plaza`, what the hub is built from), a trial's stage.
    #[serde(default)]
    pub open: Option<Arc<RoomDef>>,
    pub current_room: Option<u16>,
    /// Values replaced by the current room's overrides (restored on exit).
    pub saved_params: BTreeMap<String, ParamValue>,
    /// Extra streaming interest points (agents).
    pub interest: Vec<Vec3>,
    pub dormant_entities: BTreeMap<RegionKey, Vec<DormantEntity>>,
    /// Terrain chunks that already spawned their loose props.
    pub props_spawned: BTreeSet<(i32, i32)>,
    /// Problems from loading room files.
    pub errors: Vec<String>,
}

impl World {
    pub fn room(&self, key: &str) -> Option<&RoomSlot> {
        self.rooms.iter().find(|r| r.key == key)
    }
    /// The room file whose `[camera]` and `[view]` hold where the player is: their room's, else
    /// the scene's own (the plaza's, in the open air of the whole pavilion, wilderness included).
    pub fn scenery(&self) -> Option<crate::frame::RoomInfo> {
        match self.current_room.and_then(|i| self.rooms.get(i as usize)) {
            Some(r) => {
                Some(crate::frame::RoomInfo { id: r.id, key: r.key.clone(), def: r.def.clone(), quarters: r.place.quarters })
            }
            None => self.open.clone().map(|def| crate::frame::RoomInfo { id: u16::MAX, key: "open".into(), def, quarters: 0 }),
        }
    }
    pub fn footprint(&self) -> Footprint {
        Footprint { rects: self.footprint.clone() }
    }
}

/// Lays out the pavilion: places every room along its wing's corridor.
pub fn layout_pavilion(defs: &[(String, RoomDef)]) -> World {
    let mut w = World { enabled: true, ..Default::default() };
    let mut sorted: Vec<&(String, RoomDef)> = defs.iter().collect();
    let wing_rank =
        |w: &str| ["movement", "physics", "animation", "vfx", "aesthetic", "genre"].iter().position(|x| *x == w).unwrap_or(9);
    sorted.sort_by(|a, b| (wing_rank(&a.1.wing), a.1.order, &a.0).cmp(&(wing_rank(&b.1.wing), b.1.order, &b.0)));
    // cursor[direction][side] = distance along the corridor already used
    let mut cursor = [[ROOM_GAP; 2]; 4];
    for (key, def) in sorted {
        let di = DIRS.iter().position(|d| *d == wing_direction(&def.wing)).unwrap_or(3);
        let d = DIRS[di].dir();
        let side = if cursor[di][0] <= cursor[di][1] { 0 } else { 1 };
        // Normal pointing from the corridor into the room's side.
        let n = if side == 0 { Vec3::new(-d.z, 0.0, d.x) } else { Vec3::new(d.z, 0.0, -d.x) };
        // Rotate so the entrance faces the corridor (-n).
        let want = [Facing::North, Facing::East, Facing::South, Facing::West]
            .into_iter()
            .find(|f| f.dir().abs_diff_eq(-n, 1e-4))
            .unwrap_or(Facing::South);
        let q = (0..4u8).find(|q| def.entrance.facing.rotated(*q) == want).unwrap_or(0);
        let (cols, rows) = def.layout.extent();
        let rot = Placement::new(Vec3::ZERO, q);
        let (lo, hi) = rot.aabb(Vec3::ZERO, Vec3::new(cols as f32, 0.0, rows as f32));
        let span_d = (hi - lo).dot(d.abs());
        // The door should sit at the room's edge facing the corridor, roughly centred is not
        // required: we align the room's near edge with the corridor wall.
        let corners = [lo, hi, Vec3::new(lo.x, 0.0, hi.z), Vec3::new(hi.x, 0.0, lo.z)];
        let min_d = corners.iter().map(|c| c.dot(d)).fold(f32::MAX, f32::min);
        let min_n = corners.iter().map(|c| c.dot(n)).fold(f32::MAX, f32::min);
        let at = |cur: f32| {
            let origin = d * (PLAZA_HALF + cur - min_d) + n * (CORRIDOR_HALF - min_n);
            let place = Placement::new(origin, q);
            let (wmin, wmax) = place.aabb(Vec3::new(0.0, -1.0, 0.0), Vec3::new(cols as f32, def.height.max(2.0), rows as f32));
            (place, wmin, wmax)
        };
        // Rooms of neighbouring wings reach into the same corners near the plaza: slide this one
        // along its corridor until it overlaps nothing already placed.
        let clash = |a: Vec3, b: Vec3, w: &World| {
            w.rooms.iter().any(|r| a.x < r.max.x + 1.0 && b.x > r.min.x - 1.0 && a.z < r.max.z + 1.0 && b.z > r.min.z - 1.0)
        };
        let (mut place, mut wmin, mut wmax) = at(cursor[di][side]);
        while clash(wmin, wmax, &w) {
            cursor[di][side] += 2.0;
            (place, wmin, wmax) = at(cursor[di][side]);
        }
        let [ec, er] = def.entrance.at;
        let door = place.point(Vec3::new(ec as f32 + 0.5, 0.0, er as f32 + 0.5));
        let inward = n;
        w.rooms.push(RoomSlot {
            id: w.rooms.len() as u16,
            key: key.clone(),
            def: Arc::new(def.clone()),
            place,
            min: wmin,
            max: wmax,
            inside: door + inward * 1.6,
            outside: door - inward * 2.5,
            inward,
            built: false,
        });
        cursor[di][side] += span_d + ROOM_GAP;
    }
    // Hub bounds: plaza plus corridors long enough for their rooms.
    let mut lo = Vec3::new(-PLAZA_HALF, -1.0, -PLAZA_HALF);
    let mut hi = Vec3::new(PLAZA_HALF, 6.0, PLAZA_HALF);
    w.footprint.push((Vec2::splat(-PLAZA_HALF), Vec2::splat(PLAZA_HALF)));
    for (di, f) in DIRS.iter().enumerate() {
        let d = f.dir();
        let len = PLAZA_HALF + cursor[di][0].max(cursor[di][1]) + 6.0;
        let side = Vec3::new(-d.z, 0.0, d.x) * CORRIDOR_HALF;
        let a = d * PLAZA_HALF - side;
        let b = d * len + side;
        let (cmin, cmax) = (a.min(b), a.max(b));
        lo = lo.min(cmin);
        hi = hi.max(cmax + Vec3::Y * 6.0);
        w.footprint.push((Vec2::new(cmin.x, cmin.z), Vec2::new(cmax.x, cmax.z)));
        w.exits.push(d * (len + 1.5));
    }
    for r in &w.rooms {
        w.footprint.push((Vec2::new(r.min.x - 0.5, r.min.z - 0.5), Vec2::new(r.max.x + 0.5, r.max.z + 0.5)));
    }
    w.hub_min = lo;
    w.hub_max = hi;
    w
}

/// Corridor length along direction index (from the layout's exits).
fn corridor_len(w: &World, di: usize) -> f32 {
    w.exits[di].length() - 1.5
}

fn hub_blocks(w: &World) -> (Vec<Block>, Vec<Decor>) {
    let mut blocks = Vec::new();
    let mut decor = Vec::new();
    let wall = Color::hex("#cbb596");
    let coping = Color::hex("#8d7a66");
    // Plaza perimeter: low walls with openings for the corridors.
    for f in DIRS {
        let d = f.dir();
        let side = Vec3::new(-d.z, 0.0, d.x);
        for s in [-1.0f32, 1.0] {
            // From the corridor opening to the plaza corner.
            let a = d * PLAZA_HALF + side * s * (CORRIDOR_HALF + 0.0);
            let b = d * (PLAZA_HALF - 0.6) + side * s * PLAZA_HALF;
            let (lo, hi) = (a.min(b), a.max(b));
            blocks.push(Block::new(lo, hi + Vec3::Y * 0.9, wall).with_material("MAT/brick_wall"));
            let over = Vec3::new(0.08, 0.0, 0.08);
            blocks.push(Block::new(lo - over + Vec3::Y * 0.9, hi + over + Vec3::Y * 1.02, coping).with_material("MAT/wall_cap"));
        }
    }
    // Corridors: floor, low side walls with door gaps, lamps.
    let floor = Color::hex("#a3917f");
    for (di, f) in DIRS.iter().enumerate() {
        let d = f.dir();
        let side = Vec3::new(-d.z, 0.0, d.x);
        let len = corridor_len(w, di);
        let a = d * PLAZA_HALF - side * CORRIDOR_HALF;
        let b = d * len + side * CORRIDOR_HALF;
        blocks.push(Block::new(a.min(b) - Vec3::Y * 0.5, a.max(b), floor).with_material("MAT/cobblestone"));
        for s in [-1.0f32, 1.0] {
            // Door gaps on this side (positions along d).
            let mut gaps: Vec<f32> = w
                .rooms
                .iter()
                .filter(|r| (r.inward - side * s).length() < 1e-3 && (r.outside - Vec3::ZERO).dot(d) > PLAZA_HALF - 1.0)
                .map(|r| r.outside.dot(d))
                .filter(|g| {
                    // only rooms on this corridor
                    *g > PLAZA_HALF - 1.0 && *g < len + 1.0
                })
                .collect();
            gaps.retain(|g| {
                w.rooms.iter().any(|r| (r.outside.dot(d) - g).abs() < 1e-3 && r.outside.dot(side).abs() < CORRIDOR_HALF + 3.0)
            });
            gaps.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let mut start = PLAZA_HALF;
            let mut segs = Vec::new();
            for g in gaps {
                segs.push((start, g - 1.6));
                start = g + 1.6;
            }
            segs.push((start, len));
            for (s0, s1) in segs {
                if s1 - s0 < 0.3 {
                    continue;
                }
                let p0 = d * s0 + side * s * CORRIDOR_HALF;
                let p1 = d * s1 + side * s * (CORRIDOR_HALF - 0.4);
                blocks.push(Block::new(p0.min(p1), p0.max(p1) + Vec3::Y * 0.8, wall).with_material("MAT/brick_wall"));
            }
        }
        let mut x = PLAZA_HALF + 4.0;
        while x < len {
            for s in [-1.0f32, 1.0] {
                let p = d * x + side * s * (CORRIDOR_HALF - 0.2);
                decor.push(Decor {
                    shape: Shape::Cylinder { half_height: 1.1, radius: 0.07 },
                    pos: p + Vec3::Y * 1.1,
                    rot: Quat::IDENTITY,
                    color: Color::hex("#5b5f66"),
                    look: Look::Cel,
                    emissive: 0.0,
                    solid: true,
                    collider: None,
                    sway: Sway::None,
                    material: None,
                });
                decor.push(Decor {
                    shape: Shape::Sphere { radius: 0.16 },
                    pos: p + Vec3::Y * 2.3,
                    rot: Quat::IDENTITY,
                    color: Color::hex("#ffe7b0"),
                    look: Look::Unlit,
                    emissive: 1.0,
                    solid: false,
                    collider: None,
                    sway: Sway::None,
                    material: None,
                });
            }
            x += 10.0;
        }
    }
    (blocks, decor)
}

/// The signs naming each corridor's wings (nearest first, one per line): one board per corridor
/// on two posts beside its mouth, facing south, where the camera usually is, and leaning back so
/// the names read from above.
fn wing_signs(w: &World) -> Vec<(Vec<Decor>, crate::zones::Label)> {
    const LEAN: f32 = 28.0;
    const DEPTH: f32 = 0.09;
    const FOOT: f32 = 0.75;
    let mut out = Vec::new();
    for f in DIRS {
        let mut wings: Vec<&str> = Vec::new();
        for r in &w.rooms {
            if wing_direction(&r.def.wing) == f && !wings.contains(&r.def.wing.as_str()) {
                wings.push(&r.def.wing);
            }
        }
        if wings.is_empty() {
            continue;
        }
        // An arrow says which way: the board stands beside the corridor, not in it.
        let arrow = match f {
            Facing::North => "↑",
            Facing::South => "↓",
            Facing::East => "→",
            Facing::West => "←",
        };
        let titles: Vec<String> = wings.iter().map(|w| format!("{arrow} {}", wing_title(w))).collect();
        let longest = titles.iter().map(|t| t.chars().count()).max().unwrap_or(1) as f32;
        let lines = titles.len() as f32;
        // About 0.55 em per letter in the text font, a margin either side.
        let size = 0.32f32.min(2.6 / (0.55 * longest));
        let half = Vec3::new(0.55 * longest * size * 0.5 + 0.2, (lines * 1.15 * size + 0.24) * 0.5, DEPTH * 0.5);
        let x = CORRIDOR_HALF + 0.35 + half.x;
        let edge = PLAZA_HALF - 0.95;
        let foot = match f {
            Facing::North => Vec3::new(-x, 0.0, -edge),
            Facing::South => Vec3::new(x, 0.0, edge),
            Facing::East => Vec3::new(PLAZA_HALF - 0.7 - half.x, 0.0, -CORRIDOR_HALF - 0.5),
            Facing::West => Vec3::new(half.x + 0.7 - PLAZA_HALF, 0.0, -CORRIDOR_HALF - 0.5),
        };
        // The text's frame, as the view lays out a leaning wall label facing south.
        let (s, c) = LEAN.to_radians().sin_cos();
        let (up, front) = (Vec3::new(0.0, c, -s), Vec3::new(0.0, s, c));
        let middle = foot + Vec3::Y * FOOT + up * half.y;
        let wood = |shape: Shape, pos: Vec3, rot: Quat, color: &str, solid: bool| Decor {
            shape,
            pos,
            rot,
            color: Color::hex(color),
            look: Look::Cel,
            emissive: 0.0,
            solid,
            collider: None,
            sway: Sway::None,
            material: Some("MAT/oak_planks".into()),
        };
        let tilt = Quat::from_mat3(&glam::Mat3::from_cols(Vec3::X, up, front));
        let mut parts = vec![wood(Shape::Box { half }, middle - front * half.z, tilt, "#5a4330", false)];
        for k in [-1.0f32, 1.0] {
            let post = Vec3::new(0.06, (FOOT + 0.12) * 0.5, 0.06);
            let at = foot + Vec3::new(k * (half.x - 0.22), post.y, -0.06);
            parts.push(wood(Shape::Box { half: post }, at, Quat::IDENTITY, "#4a3625", true));
        }
        let label = crate::zones::Label {
            text: titles.join("\n"),
            pos: middle + front * 0.015,
            size,
            color: Color::hex("#f7ead0"),
            mode: crate::zones::LabelMode::Wall,
            facing: Facing::South,
            lean: LEAN,
        };
        out.push((parts, label));
    }
    out
}

impl Sim {
    /// Sets up the full world (hub, rooms, wilderness) and spawns the player on the plaza.
    pub fn build_world(&mut self, defs: Vec<(String, RoomDef)>, errors: Vec<(String, String)>) {
        let mut w = layout_pavilion(&defs);
        w.errors = errors.into_iter().map(|(k, e)| format!("{k}: {e}")).collect();
        self.state.world = w;
        self.load_plaza();
        self.state.spawn = crate::plaza::START;
        self.spawn_player();
        self.state.focus = self.state.spawn;
        self.update_streaming(usize::MAX);
    }

    /// Reads the plaza's file for the hub to be built from.
    fn load_plaza(&mut self) {
        let (def, error) = crate::room::builtin(crate::plaza::FILE);
        self.state.world.open = Some(def);
        if let Some(error) = error {
            log::warn!("{error}");
            self.state.world.errors.push(error);
        }
    }

    /// Builds a room's content into its region (layout + objects).
    pub fn build_room(&mut self, id: u16) {
        let Some(slot) = self.state.world.rooms.get(id as usize).cloned() else { return };
        self.furnish(&slot.key, &slot.def, &slot.place, RegionKey::Room(id));
        self.state.world.rooms[id as usize].built = true;
    }

    /// Builds what a room file holds (its layout, objects, joints, chains, characters and
    /// labels) into `region`, placed by `place`.
    pub fn furnish(&mut self, key: &str, def: &RoomDef, place: &Placement, region: RegionKey) {
        let built = def.layout.build_at(self, place, Some(region));
        for warn in built.warnings {
            log::warn!("room {key}: {warn}");
        }
        let mut named: BTreeMap<String, EntityId> = BTreeMap::new();
        for o in &def.objects {
            if o.asset.is_some() {
                let placed = o
                    .placed()
                    .and_then(|(name, definition, params)| {
                        crate::prop_instance::PropInstance::new(&name, definition, o.scale, o.body == BodyKind::Fixed)?
                            .with_seed(o.seed)
                            .with_patch(&o.patch)
                            .with_params(&params)
                    })
                    .and_then(|copy| copy.with_roles(o.roles.clone()))
                    .and_then(|copy| self.place_prop(copy, place.point(o.pos), place.quat() * o.local_rot(), Some(region)));
                match placed {
                    Ok(id) => {
                        let e = self.state.entities.get_mut(id).unwrap();
                        // A prop moves and carries effects like any other object.
                        e.behavior = o.behavior.clone();
                        if let Some(v) = &mut e.visual {
                            v.light = o.light.clone().map(Box::new).or(v.light.take());
                            v.particles = o.particles.clone().map(Box::new).or(v.particles.take());
                            v.distortion = o.distortion.clone().map(Box::new).or(v.distortion.take());
                        }
                        if !o.name.is_empty() {
                            e.name = o.name.clone();
                            named.entry(o.name.clone()).or_insert(id);
                        }
                    }
                    Err(error) => {
                        let error = format!("room {}: {error}", key);
                        log::warn!("{error}");
                        self.state.world.errors.push(error);
                    }
                }
                continue;
            }
            if let Some(vd) = &o.vehicle {
                let name = if o.name.is_empty() { "vehicle" } else { &o.name };
                let mut vd = vd.clone();
                vd.route.iter_mut().for_each(|p| *p = place.point(*p));
                let id = self.spawn_vehicle(name, vd, place.point(o.pos), place.quat() * o.local_rot(), Some(region));
                if !o.name.is_empty() {
                    named.entry(o.name.clone()).or_insert(id);
                }
                continue;
            }
            let mut v = Visual::new(o.shape, Color::hex(&o.color));
            v.look = o.look;
            v.emissive = o.emissive;
            v.light = o.light.clone().map(Box::new);
            v.particles = o.particles.clone().map(Box::new);
            v.distortion = o.distortion.clone().map(Box::new);
            v.sway = o.sway;
            let rot = place.quat() * o.local_rot();
            let mut sp = Spawn::new(if o.name.is_empty() { "object" } else { &o.name }, place.point(o.pos))
                .visual(v)
                .body(o.body)
                .rot(rot)
                .behavior(o.behavior.clone())
                .density(o.density)
                .friction(o.friction)
                .restitution(o.restitution)
                .damping(o.damping);
            sp.region = Some(region);
            sp.hazard = o.hazard.clone();
            sp.soft = o.soft.clone();
            let pos0 = sp.pos;
            let id = self.spawn(sp);
            if let (Some(h), Some(e)) = (&o.health, self.state.entities.get_mut(id)) {
                e.health = Some(Box::new(crate::entity::Health::new(h.clone(), pos0, rot * Vec3::X)));
            }
            if !o.name.is_empty() {
                named.entry(o.name.clone()).or_insert(id);
            }
        }
        self.tie_soft_bodies(&named);
        for j in &def.joints {
            let Some(&a) = named.get(&j.a) else {
                log::warn!("room {}: joint object '{}' not found", key, j.a);
                continue;
            };
            let b = if j.b.is_empty() { None } else { named.get(&j.b).copied() };
            if !j.b.is_empty() && b.is_none() {
                log::warn!("room {}: joint object '{}' not found", key, j.b);
                continue;
            }
            let mut kind = j.joint.clone();
            match &mut kind {
                crate::joints::JointKind::Hinge { axis, .. } | crate::joints::JointKind::Slider { axis, .. } => {
                    *axis = place.rotate(*axis)
                }
                _ => {}
            }
            let pose = |id: EntityId| self.state.entities.get(id).map(|e| (e.pos, e.rot));
            let Some(pa) = pose(a) else { continue };
            let pb = b.and_then(|b| pose(b).map(|(p, q)| (b, p, q)));
            let at_b = place.point(j.at_b.unwrap_or(j.at));
            let link = crate::joints::JointLink::between(kind, place.point(j.at), at_b, pa, pb);
            self.add_joint(a, link);
        }
        for c in &def.chains {
            self.build_chain(c, place, region, &named);
        }
        for n in &def.npcs {
            let puppet = match n.puppet() {
                Ok(d) => d,
                Err(e) => {
                    log::warn!("room {}: {e}", key);
                    continue;
                }
            };
            // A seated performer stands where its seat's `sit` socket puts it.
            let (pos, yaw) = def.seat_spot(n).ok().flatten().unwrap_or((n.pos, n.yaw));
            let feet = place.point(pos);
            let dir = place.rotate(Vec3::new(yaw.to_radians().sin(), 0.0, yaw.to_radians().cos()));
            let facing = dir.x.atan2(dir.z);
            let points = match &n.ai {
                crate::ai::AiDef::Patrol { points, .. } | crate::ai::AiDef::Guard { points, .. } => {
                    points.iter().map(|p| place.point(Vec3::new(p[0], n.pos.y, p[1]))).collect()
                }
                _ => Vec::new(),
            };
            let mut ai = crate::ai::Ai::new(n.ai.clone(), feet, points, n.speed, n.hop, facing);
            match n.perform() {
                Ok(p) => ai.perform = p,
                Err(e) => log::warn!("room {}: {e}", key),
            }
            let name = if n.name.is_empty() { "npc" } else { &n.name };
            self.spawn_npc(name, feet, facing, puppet, Some(ai), Some(region));
        }
        for l in &def.labels {
            if let Some(p) = l.pos {
                let label = l.to_label(place, p);
                self.state.statics.add_label_to(region, label);
            }
        }
    }

    /// Ties soft bodies with `attach` to the named object's body.
    fn tie_soft_bodies(&mut self, named: &BTreeMap<String, EntityId>) {
        let ties: Vec<(EntityId, String)> = self
            .state
            .entities
            .iter()
            .filter_map(|e| e.soft.as_ref().filter(|s| !s.def.attach.is_empty()).map(|s| (e.id, s.def.attach.clone())))
            .filter(|(_, n)| named.contains_key(n))
            .collect();
        for (id, name) in ties {
            let Some(&target) = named.get(&name) else { continue };
            if let Some(s) = self.state.entities.get_mut(id).and_then(|e| e.soft.as_mut()) {
                s.tied_to = Some(target);
            }
            self.retie_soft(id);
        }
    }

    /// Attaches a soft body's tie particles to the entity it is tied to.
    fn retie_soft(&mut self, id: EntityId) {
        let Some(part) = self.state.entities.get(id).and_then(|e| e.soft.clone()) else { return };
        let Some(body) = part.tied_to.and_then(|t| self.state.entities.get(t)).and_then(|e| e.body) else { return };
        let ph = &mut self.state.physics;
        if let Some(sb) = part.handle.and_then(|h| ph.soft_bodies.get_mut(h)) {
            for &i in &part.attach_particles {
                sb.attach_particle(i as usize, body, &ph.bodies);
            }
        }
    }

    /// A chain of capsule links, or a rope bridge of hinged planks, between two points.
    fn build_chain(
        &mut self,
        c: &crate::room::ChainDef,
        place: &Placement,
        region: RegionKey,
        named: &BTreeMap<String, EntityId>,
    ) {
        use crate::joints::{JointKind, JointLink};
        use crate::room::ChainStyle;
        let (from, to) = (place.point(c.from), place.point(c.to));
        let n = c.links.max(1) as usize;
        let span = (to - from).length();
        let dip = c.sag * span;
        let point = |t: f32| from.lerp(to, t) - Vec3::Y * 4.0 * dip * t * (1.0 - t);
        let pts: Vec<Vec3> = (0..=n).map(|i| point(i as f32 / n as f32)).collect();
        let color = Color::hex(&c.color);
        let bridge = c.style == ChainStyle::Bridge;
        // Lateral direction for bridges (horizontal, across the span).
        let along = (to - from).normalize_or(Vec3::X);
        let side = Vec3::Y.cross(along).normalize_or(Vec3::Z) * (c.width * 0.5);
        let mut ids: Vec<EntityId> = Vec::with_capacity(n);
        for i in 0..n {
            let (a, b) = (pts[i], pts[i + 1]);
            let dir = (b - a).normalize_or(along);
            let len = (b - a).length();
            let mid = (a + b) * 0.5;
            let (shape, rot, name) = if bridge {
                let rot = Quat::from_mat3(&glam::Mat3::from_cols(
                    dir,
                    dir.cross(side.normalize()).normalize() * -1.0,
                    side.normalize(),
                ))
                .normalize();
                (Shape::Box { half: Vec3::new(len * 0.46, c.radius * 0.5, c.width * 0.5) }, rot, "~plank")
            } else {
                let rot = Quat::from_rotation_arc(Vec3::Y, dir);
                (Shape::Capsule { half_height: (len * 0.5 - c.radius).max(0.01), radius: c.radius }, rot, "~link")
            };
            let mut sp = Spawn::new(name, mid)
                .visual(Visual::new(shape, color))
                .body(BodyKind::Dynamic)
                .rot(rot)
                .density(c.density)
                .damping(c.damping);
            sp.region = Some(region);
            ids.push(self.spawn(sp));
        }
        let pose = |s: &Sim, id: EntityId| s.state.entities.get(id).map(|e| (e.pos, e.rot)).unwrap_or_default();
        // Anchors: one in the middle for chains, two (left/right edges) for bridges.
        let anchors = |p: Vec3| if bridge { vec![p - side, p + side] } else { vec![p] };
        for i in 0..n.saturating_sub(1) {
            let (a, b) = (ids[i], ids[i + 1]);
            for p in anchors(pts[i + 1]) {
                let link = JointLink::at(JointKind::Ball, p, pose(self, a), Some((b, pose(self, b).0, pose(self, b).1)));
                self.add_joint(a, link);
            }
        }
        let fix_to = c.fix_to.unwrap_or(bridge);
        let ends = [(ids[0], pts[0], c.fix_from, &c.attach_from), (ids[n - 1], pts[n], fix_to, &c.attach_to)];
        for (id, p, fix, attach) in ends {
            let other = named.get(attach.as_str()).copied();
            if other.is_none() && !fix {
                continue;
            }
            for q in anchors(p) {
                let pb = other.map(|o| (o, pose(self, o).0, pose(self, o).1));
                let link = JointLink::at(JointKind::Ball, q, pose(self, id), pb);
                self.add_joint(id, link);
            }
        }
    }

    /// Removes a room's content (statics and its entities, active or dormant).
    fn clear_room(&mut self, id: u16) {
        let region = RegionKey::Room(id);
        let st = &mut self.state;
        st.statics.remove_region(&mut st.physics, region);
        st.world.dormant_entities.remove(&region);
        let ids: Vec<EntityId> = st.entities.iter().filter(|e| e.region == Some(region)).map(|e| e.id).collect();
        for id in ids {
            self.despawn(id);
        }
        if let Some(r) = self.state.world.rooms.get_mut(id as usize) {
            r.built = false;
        }
    }

    /// Rebuilds a room from its definition (the player is moved inside the entrance if they
    /// were in it).
    pub fn reset_room(&mut self, id: u16) {
        if !self.state.world.enabled {
            let _ = self.reset();
            return;
        }
        self.clear_room(id);
        self.build_room(id);
        if self.state.world.current_room == Some(id) {
            if let Some(slot) = self.state.world.rooms.get(id as usize) {
                let (p, inward) = (slot.inside, slot.inward);
                if let Some(pid) = self.state.player {
                    self.set_position(pid, p);
                    self.face(pid, inward);
                }
            }
        }
    }

    /// Replaces a room's definition (hot reload) and rebuilds it.
    pub fn replace_room(&mut self, key: &str, def: RoomDef) -> bool {
        let Some(id) = self.state.world.rooms.iter().position(|r| r.key == key) else { return false };
        let old = self.state.world.rooms[id].clone();
        let (oc, or) = old.def.layout.extent();
        let (nc, nr) = def.layout.extent();
        if (oc, or) != (nc, nr) || old.def.entrance != def.entrance || old.def.wing != def.wing {
            // Footprint changed: lay the whole pavilion out again.
            let defs: Vec<(String, RoomDef)> = self
                .state
                .world
                .rooms
                .iter()
                .map(|r| (r.key.clone(), if r.key == key { def.clone() } else { (*r.def).clone() }))
                .collect();
            self.rebuild_pavilion(defs);
            return true;
        }
        self.state.world.rooms[id].def = Arc::new(def);
        let was_built = old.built;
        self.clear_room(id as u16);
        if was_built {
            self.build_room(id as u16);
        }
        true
    }

    /// Lays out the pavilion again (rooms added/removed/resized). Terrain near it regenerates.
    pub fn rebuild_pavilion(&mut self, defs: Vec<(String, RoomDef)>) {
        let player_room =
            self.state.world.current_room.and_then(|i| self.state.world.rooms.get(i as usize)).map(|r| (r.key.clone(), r.place));
        for id in 0..self.state.world.rooms.len() as u16 {
            self.clear_room(id);
        }
        // The hub is built again with the new layout, its stations' glowing pieces too.
        let hub: Vec<EntityId> = self.state.entities.iter().filter(|e| e.region == Some(RegionKey::Hub)).map(|e| e.id).collect();
        for id in hub {
            self.despawn(id);
        }
        let st = &mut self.state;
        st.statics.remove_region(&mut st.physics, RegionKey::Hub);
        // Terrain around the old and new footprint is regenerated.
        let keys: Vec<RegionKey> = st
            .statics
            .chunks
            .keys()
            .chain(st.statics.dormant.keys())
            .copied()
            .filter(|k| matches!(k, RegionKey::Chunk(..)))
            .collect();
        for k in keys {
            st.statics.remove_region(&mut st.physics, k);
        }
        let mut w = layout_pavilion(&defs);
        w.errors = std::mem::take(&mut st.world.errors);
        w.dormant_entities = std::mem::take(&mut st.world.dormant_entities);
        w.dormant_entities.retain(|k, _| matches!(k, RegionKey::Chunk(..)));
        w.props_spawned = std::mem::take(&mut st.world.props_spawned);
        w.interest = std::mem::take(&mut st.world.interest);
        st.world = w;
        self.load_plaza();
        // Keep the player in the same spot of their room if it moved.
        if let (Some((key, old)), Some(pid)) = (player_room, self.state.player) {
            if let Some(new) = self.state.world.room(&key).map(|r| r.place) {
                if let Some(e) = self.state.entities.get(pid) {
                    let h = e.character.as_ref().map(|c| c.height() * 0.5).unwrap_or(0.0);
                    let local = old.quat().inverse() * (e.pos - Vec3::Y * h - old.origin);
                    let p = new.point(local);
                    self.set_position(pid, p);
                }
            }
        }
        self.state.world.current_room = None;
        self.update_streaming(usize::MAX);
    }

    pub fn face(&mut self, id: EntityId, dir: Vec3) {
        if let Some(ch) = self.state.entities.get_mut(id).and_then(|e| e.character.as_mut()) {
            ch.facing = dir.x.atan2(dir.z);
            ch.anim.facing = ch.facing;
        }
    }

    /// Puts the player at `feet` facing `facing`, loading what is there first: streaming
    /// follows the player, so a far place (the hub seen from the wilderness) is asleep until
    /// it is named as an interest point.
    pub fn arrive_at(&mut self, feet: Vec3, facing: Vec3) -> bool {
        let Some(pid) = self.state.player else { return false };
        self.state.focus = feet;
        self.state.world.interest.push(feet);
        self.update_streaming(usize::MAX);
        self.state.world.interest.pop();
        self.set_position(pid, feet);
        self.face(pid, facing);
        true
    }

    /// Teleports the player just inside a room's entrance.
    pub fn teleport_to_room(&mut self, key: &str) -> bool {
        let Some(slot) = self.state.world.room(key).cloned() else { return false };
        let Some(pid) = self.state.player else { return false };
        self.state.focus = slot.inside;
        self.state.world.interest.push(slot.inside);
        self.update_streaming(usize::MAX);
        self.state.world.interest.pop();
        self.set_position(pid, slot.inside);
        self.face(pid, slot.inward);
        true
    }

    /// Teleports the player to the plaza (or just outside the current room's door).
    pub fn leave_room(&mut self) -> bool {
        let Some(pid) = self.state.player else { return false };
        let (p, dir) = match self.state.world.current_room.and_then(|i| self.state.world.rooms.get(i as usize)) {
            Some(r) => (r.outside, -r.inward),
            None => (crate::plaza::START, -Vec3::Z),
        };
        self.set_position(pid, p);
        self.face(pid, dir);
        true
    }

    /// Loads/wakes regions near interest points and puts far ones to sleep. `budget` limits
    /// expensive operations (generation/activation) per call.
    pub fn update_streaming(&mut self, budget: usize) {
        if !self.state.world.enabled {
            return;
        }
        let mut points: Vec<Vec3> = self.state.world.interest.clone();
        if let Some(p) = self.player() {
            points.push(p.pos);
        }
        if points.is_empty() {
            points.push(self.state.focus);
        }
        let mut budget = budget;
        let tp = self.config.terrain.clone();

        // Hub.
        let w = &self.state.world;
        let hub_near = points.iter().any(|p| {
            let d = (w.hub_min - *p).max(*p - w.hub_max).max(Vec3::ZERO);
            Vec2::new(d.x, d.z).length() < ROOM_RADIUS
        });
        if hub_near && !self.state.statics.is_active(RegionKey::Hub) {
            let st = &mut self.state;
            if st.statics.activate(&mut st.physics, RegionKey::Hub) {
                self.wake_entities(RegionKey::Hub);
            } else {
                let (blocks, mut decor) = hub_blocks(&st.world);
                decor.extend(crate::plaza::marks());
                for b in blocks {
                    st.statics.add_to(&mut st.physics, RegionKey::Hub, b);
                }
                for d in decor {
                    st.statics.add_decor(&mut st.physics, RegionKey::Hub, d);
                }
                // Signs beside each corridor mouth naming its wings.
                for (parts, label) in wing_signs(&st.world) {
                    for part in parts {
                        st.statics.add_decor(&mut st.physics, RegionKey::Hub, part);
                    }
                    st.statics.add_label_to(RegionKey::Hub, label);
                }
                // Room names on the corridor floor in front of each door.
                for r in &st.world.rooms {
                    let name = if r.def.name.is_empty() { r.key.clone() } else { r.def.name.clone() };
                    st.statics.add_label_to(
                        RegionKey::Hub,
                        crate::zones::Label {
                            text: name,
                            pos: r.outside + r.inward * 0.6 + Vec3::Y * 0.03,
                            size: 0.55,
                            color: Color::hex("#ffe9c4"),
                            mode: crate::zones::LabelMode::Floor,
                            facing: Facing::South,
                            lean: 0.0,
                        },
                    );
                }
                // The plaza itself, from its file.
                if let Some(def) = self.state.world.open.clone() {
                    self.furnish(crate::plaza::FILE, &def, &Placement::new(def.layout.origin, 0), RegionKey::Hub);
                }
            }
            self.state.world.hub_built = true;
        } else if !hub_near && self.state.statics.is_active(RegionKey::Hub) {
            self.sleep_region(RegionKey::Hub, None);
        }

        // Rooms.
        for id in 0..self.state.world.rooms.len() as u16 {
            let slot = &self.state.world.rooms[id as usize];
            let near = points.iter().map(|p| slot.distance(*p)).fold(f32::MAX, f32::min);
            let key = RegionKey::Room(id);
            let active = self.state.statics.is_active(key);
            let soft = slot.def.objects.iter().any(|o| o.soft.is_some());
            let (wake, sleep) = if soft { (SOFT_ROOM_RADIUS, SOFT_ROOM_RADIUS + 8.0) } else { (ROOM_RADIUS, ROOM_RADIUS + 16.0) };
            if near < wake && !active {
                if !slot.built {
                    self.build_room(id);
                } else {
                    let st = &mut self.state;
                    st.statics.activate(&mut st.physics, key);
                    self.wake_entities(key);
                }
            } else if near > sleep && active {
                self.sleep_region(key, None);
            }
        }

        // Terrain chunks.
        let foot = self.state.world.footprint();
        let mut wanted: BTreeSet<(i32, i32)> = BTreeSet::new();
        for p in &points {
            let c = chunk_ivec(*p);
            for dx in -tp.load_radius..=tp.load_radius {
                for dz in -tp.load_radius..=tp.load_radius {
                    wanted.insert((c.x + dx, c.y + dz));
                }
            }
        }
        // Nearest first.
        let mut order: Vec<(i32, i32)> = wanted.iter().copied().collect();
        let p0 = points[0];
        order.sort_by_key(|(x, z)| {
            let c = Vec3::new((*x as f32 + 0.5) * CHUNK_SIZE, 0.0, (*z as f32 + 0.5) * CHUNK_SIZE);
            (c.distance_squared(p0) * 10.0) as i64
        });
        for (x, z) in order {
            let key = RegionKey::Chunk(x, z);
            if self.state.statics.is_active(key) {
                continue;
            }
            if budget == 0 {
                break;
            }
            budget -= 1;
            let st = &mut self.state;
            if st.statics.activate(&mut st.physics, key) {
                self.wake_entities(key);
                continue;
            }
            let tg = TerrainGen { seed: self.state.seed, p: &tp, footprint: &foot };
            let patch = tg.generate(x, z);
            let decor = tg.decor(x, z);
            let props = if self.state.world.props_spawned.insert((x, z)) { tg.props(x, z) } else { Vec::new() };
            let st = &mut self.state;
            st.statics.set_terrain(&mut st.physics, key, Arc::new(patch));
            for d in decor {
                st.statics.add_decor(&mut st.physics, key, d);
            }
            for p in props {
                let rng = &mut self.state.rng;
                let crate_like = rng.below(2) == 0;
                let (shape, color) = if crate_like {
                    (Shape::Box { half: Vec3::splat(0.35) }, Color::hex("#c98a4b"))
                } else {
                    (Shape::Cylinder { half_height: 0.45, radius: 0.32 }, Color::hex("#a65d3f"))
                };
                let mut sp = Spawn::new("wild_prop", p + Vec3::Y * shape.half_extents().y)
                    .visual(Visual::new(shape, color))
                    .body(BodyKind::Dynamic);
                sp.region = Some(key);
                self.spawn(sp);
            }
        }
        let far: Vec<RegionKey> = self
            .state
            .statics
            .chunks
            .keys()
            .copied()
            .filter(|k| match k {
                RegionKey::Chunk(x, z) => points.iter().all(|p| {
                    let c = chunk_ivec(*p);
                    (x - c.x).abs() > tp.unload_radius || (z - c.y).abs() > tp.unload_radius
                }),
                _ => false,
            })
            .collect();
        for k in far {
            if let RegionKey::Chunk(x, z) = k {
                let lo = Vec3::new(x as f32 * CHUNK_SIZE, -100.0, z as f32 * CHUNK_SIZE);
                self.sleep_region(k, Some((lo, lo + Vec3::new(CHUNK_SIZE, 300.0, CHUNK_SIZE))));
            }
        }
    }

    /// Puts a region to sleep: statics go dormant, its entities are stored. For terrain chunks
    /// the entities inside `area` (any loose prop) are stored with it.
    pub(crate) fn sleep_region(&mut self, key: RegionKey, area: Option<(Vec3, Vec3)>) {
        // (A game's places hold whoever it put in them; in the pavilion a character without a
        // mind of its own is somebody's.)
        let sets = self.home_region().is_some();
        let ids: Vec<EntityId> = self
            .state
            .entities
            .iter()
            .filter(|e| {
                !self.plays(e.id) && (sets || e.character.is_none() || e.ai.is_some()) && e.bomb.is_none() && e.lifetime.is_none()
            })
            // A vehicle someone is driving goes where its driver goes. (In a game's places the players
            // have got out, and whoever else drives sleeps with it.)
            .filter(|e| sets || e.vehicle.as_ref().is_none_or(|v| v.driver.is_none()))
            // (Nor does what somebody has with them stay behind.)
            .filter(|e| !self.state.carried.get(&e.id).is_some_and(|c| self.plays(c.by)))
            .filter(|e| match area {
                Some((lo, hi)) => {
                    let p = e.pos;
                    let inside = p.x >= lo.x && p.x < hi.x && p.z >= lo.z && p.z < hi.z;
                    inside && !matches!(e.region, Some(RegionKey::Room(_)) | Some(RegionKey::Hub))
                }
                None => e.region == Some(key),
            })
            .map(|e| e.id)
            .collect();
        let mut stored = Vec::new();
        for id in ids {
            let Some(mut e) = self.state.entities.map.remove(&id) else { continue };
            let (mut linvel, mut angvel) = (Vec3::ZERO, Vec3::ZERO);
            if let Some(h) = e.body.take() {
                if let Some(b) = self.state.physics.bodies.get(h) {
                    linvel = b.linvel();
                    angvel = b.angvel();
                }
                self.state.physics.remove_body(h);
            }
            if let Some(part) = &mut e.soft {
                if let Some(h) = part.handle.take() {
                    if let Some(sb) = self.state.physics.soft_bodies.get(h) {
                        part.saved = sb.particle_positions().zip(sb.particle_velocities()).collect();
                    }
                    self.state.physics.remove_soft(h);
                }
            }
            e.region = Some(key);
            stored.push(DormantEntity { entity: e, linvel, angvel });
        }
        let st = &mut self.state;
        let modified = st.statics.chunks.get(&key).is_some_and(|c| c.modified);
        if matches!(key, RegionKey::Chunk(..)) && stored.is_empty() && !modified && !st.world.dormant_entities.contains_key(&key)
        {
            // Untouched terrain: drop it, it regenerates from the seed.
            st.statics.remove_region(&mut st.physics, key);
        } else {
            st.statics.deactivate(&mut st.physics, key);
            if !stored.is_empty() {
                st.world.dormant_entities.entry(key).or_default().extend(stored);
            }
        }
    }

    /// Restores a region's stored entities.
    pub(crate) fn wake_entities(&mut self, key: RegionKey) {
        let Some(list) = self.state.world.dormant_entities.remove(&key) else { return };
        let woken: Vec<EntityId> = list.iter().map(|d| d.entity.id).collect();
        for d in list {
            let mut e = d.entity;
            if let Some(part) = e.soft.take() {
                let mut fresh = self.state.physics.insert_soft(&part.def, e.pos, e.rot);
                if let Some(sb) = fresh.handle.and_then(|h| self.state.physics.soft_bodies.get_mut(h)) {
                    for (i, (p, v)) in part.saved.iter().enumerate().take(sb.num_particles()) {
                        sb.set_particle_position(i, *p);
                        sb.set_particle_velocity(i, *v);
                    }
                    let tag = entity_tag(e.id.0);
                    if let Some(b) = self.state.physics.bodies.get(sb.root_body()) {
                        for c in b.colliders().to_vec() {
                            if let Some(col) = self.state.physics.colliders.get_mut(c) {
                                col.user_data = tag;
                            }
                        }
                    }
                }
                fresh.saved.clear();
                fresh.tied_to = part.tied_to;
                e.soft = Some(fresh);
            }
            if let Some(ch) = &mut e.character {
                // Characters (NPCs) get their capsule back.
                ch.vel = Vec3::ZERO;
                let posture = ch.posture;
                let (id, pos) = (e.id, e.pos);
                e.body = Some(self.character_body(id, pos, posture));
            } else if let Some(prop) = &e.prop {
                // Recreate the same compound parts, never the conservative root proxy.
                if let Some(collider) = prop.collider() {
                    let m = e.material;
                    let body = RigidBodyBuilder::fixed().pose(Pose::from_parts(e.pos, e.rot));
                    let collider = collider
                        .density(m.density as Real)
                        .friction(m.friction as Real)
                        .restitution(m.restitution as Real)
                        .user_data(entity_tag(e.id.0));
                    e.body = Some(self.state.physics.insert(body, collider).0);
                }
            } else if e.body_kind != BodyKind::None {
                let shape = e.visual.as_ref().map(|v| v.shape).unwrap_or(Shape::Sphere { radius: 0.25 });
                let builder = match e.body_kind {
                    BodyKind::Fixed => RigidBodyBuilder::fixed(),
                    BodyKind::Kinematic => RigidBodyBuilder::kinematic_velocity_based(),
                    _ => RigidBodyBuilder::dynamic(),
                }
                .pose(Pose::from_parts(e.pos, e.rot))
                .linvel(d.linvel)
                .angvel(d.angvel)
                .linear_damping(e.material.damping as Real)
                .angular_damping(e.material.damping as Real);
                let m = e.material;
                let collider = shape
                    .collider()
                    .density(m.density as Real)
                    .friction(m.friction as Real)
                    .restitution(m.restitution as Real)
                    .user_data(entity_tag(e.id.0));
                let (b, _) = self.state.physics.insert(builder, collider);
                e.body = Some(b);
                if let Some(v) = &mut e.vehicle {
                    v.fit(&mut self.state.physics, b);
                }
            }
            self.state.entities.map.insert(e.id, e);
        }
        self.restore_joints(&woken);
        for id in &woken {
            self.retie_soft(*id);
        }
    }

    /// Tracks which room the player is in; applies/restores room overrides; emits events.
    pub(crate) fn update_room_tracking(&mut self, events: &mut Vec<SimEvent>) {
        if !self.state.world.enabled {
            return;
        }
        let Some(p) = self.player().map(|e| e.pos) else { return };
        let now = self.state.world.rooms.iter().find(|r| r.contains(p)).map(|r| r.id);
        let prev = self.state.world.current_room;
        if now == prev {
            return;
        }
        if let Some(id) = prev {
            let saved = std::mem::take(&mut self.state.world.saved_params);
            apply_params(&mut self.config, &saved);
            events.push(SimEvent::ExitRoom { room: id });
        }
        if let Some(id) = now {
            let slot = &self.state.world.rooms[id as usize];
            let (def, quarters) = (slot.def.clone(), slot.place.quarters);
            self.state.world.saved_params = enter_overrides_rotated(&mut self.config, &def, quarters);
            events.push(SimEvent::EnterRoom { room: id });
        }
        self.state.world.current_room = now;
        self.courses_on_room_change(now);
    }
}

/// Wraps the config so parameter paths (movement.model, ...) can be set.
pub struct ConfigRoot<'a>(pub &'a mut SimConfig);

impl Tunable for ConfigRoot<'_> {
    fn visit(&mut self, v: &mut dyn params::ParamVisitor) {
        self.0.visit_groups(v);
    }
}

pub(crate) fn apply_params(cfg: &mut SimConfig, values: &BTreeMap<String, ParamValue>) {
    params::apply_map(&mut ConfigRoot(cfg), values);
}

/// Applies a room's overrides and returns the previous values.
pub fn enter_overrides(cfg: &mut SimConfig, def: &RoomDef) -> BTreeMap<String, ParamValue> {
    enter_overrides_rotated(cfg, def, 0)
}

/// Same, for a room placed with `quarters` turns (axis locks follow the room).
pub fn enter_overrides_rotated(cfg: &mut SimConfig, def: &RoomDef, quarters: u8) -> BTreeMap<String, ParamValue> {
    let mut wanted = def.params.clone();
    crate::course::rotate_axis_params(&mut wanted, quarters);
    if let Some(m) = def.movement_model {
        wanted.insert("movement.model".into(), ParamValue::Text(params::ChoiceParam::name(m).to_string()));
    }
    let mut saved = BTreeMap::new();
    let mut root = ConfigRoot(cfg);
    for k in wanted.keys() {
        if let Some(v) = params::get(&mut root, k) {
            saved.insert(k.clone(), v);
        }
    }
    let unknown = params::apply_map(&mut root, &wanted);
    for u in unknown {
        log::warn!("room '{}', [params]: {}", def.name, params::refused(&mut root, &u));
    }
    saved
}

/// Result of a world raycast.
#[derive(Clone, Copy, Debug)]
pub struct RayHit {
    pub point: Vec3,
    pub normal: Vec3,
    pub entity: Option<EntityId>,
}

impl Sim {
    /// A camera over a character's shoulder: `back` metres behind its head and `side` to the right of it, nearer
    /// where a wall is in the way, looking along `yaw` and `pitch` (radians, as `Camera::look`). Where it aims:
    /// `sim.raycast(c.eye, c.ahead(), 60.0, None)`.
    pub fn over_shoulder(&self, id: EntityId, yaw: f32, pitch: f32, back: f32, side: f32) -> crate::games::screen::Camera {
        use crate::games::screen::Camera;
        let tall = self.state.entities.get(id).and_then(|e| e.character.as_ref()).map_or(1.8, |c| c.height());
        let head = self.feet(id).unwrap_or_default() + Vec3::Y * (tall - 0.2);
        let ahead = Camera::look(head, yaw, pitch).ahead();
        let walls = QueryFilter::default().exclude_sensors().groups(crate::physics::WALLS);
        let out = |from: Vec3, way: Vec3, far: f32| {
            let hit = self.state.physics.query_filtered(walls).cast_ray(&Ray::new(from, way), far + 0.2, true);
            from + way * hit.map_or(far, |(_, t)| (t - 0.2).clamp(0.0, far))
        };
        let beside = out(head, Vec3::new(yaw.cos(), 0.0, yaw.sin()) * side.signum(), side.abs());
        let eye = out(beside, -ahead, back);
        Camera { fov: 65.0, ..Camera::new(eye, eye + ahead * (back + 6.0)) }
    }

    /// Where a body has room, as near to `feet` as there is a place: standing free of walls, on a floor, and seen
    /// from `from` (so not behind one). `from` itself where nothing else is.
    pub fn room_beside(&self, from: Vec3, feet: Vec3) -> Vec3 {
        let walls = QueryFilter::default().exclude_sensors().groups(crate::physics::WALLS);
        let qp = self.state.physics.query_filtered(walls);
        let body = SharedShape::capsule_y(0.5, crate::character::RADIUS);
        let fits = |p: Vec3| {
            let middle = p + Vec3::Y * (0.5 + crate::character::RADIUS + 0.1);
            let way = p - from;
            let seen = way.length() < 1e-3
                || qp.cast_ray(&Ray::new(from + Vec3::Y * 0.9, way.normalize()), way.length(), true).is_none();
            seen && qp.intersect_shape(Pose::from_translation(middle), body.as_ref()).next().is_none()
                && qp.cast_ray(&Ray::new(middle, Vec3::NEG_Y), 2.2, true).is_some()
        };
        let round = (0..5).flat_map(|k| (0..8).map(move |i| (k as f32 * 0.5, i as f32 * std::f32::consts::FRAC_PI_4)));
        let places = round.map(|(r, a)| feet + Vec3::new(a.cos(), 0.0, a.sin()) * r);
        places.into_iter().find(|p| fits(*p)).unwrap_or(from)
    }

    /// Casts a ray against everything except the player (and `exclude`).
    pub fn raycast(&self, origin: Vec3, dir: Vec3, max: f32, exclude: Option<EntityId>) -> Option<RayHit> {
        let mut filter = QueryFilter::default().exclude_sensors();
        let skip: Vec<RigidBodyHandle> = [self.state.player, exclude]
            .into_iter()
            .flatten()
            .filter_map(|id| self.state.entities.get(id).and_then(|e| e.body))
            .collect();
        if let Some(b) = skip.first() {
            filter = filter.exclude_rigid_body(*b);
        }
        let pred = |_: ColliderHandle, c: &Collider| !skip.iter().any(|b| c.parent() == Some(*b));
        let filter = filter.predicate(&pred);
        let ray = Ray::new(origin, dir.normalize_or(Vec3::NEG_Y));
        let qp = self.state.physics.query_filtered(filter);
        let (h, hit) = qp.cast_ray_and_get_normal(&ray, max as Real, true)?;
        let point = origin + dir.normalize_or(Vec3::NEG_Y) * hit.time_of_impact as f32;
        let entity = self.state.physics.colliders.get(h).and_then(|c| crate::physics::entity_from_tag(c.user_data)).map(EntityId);
        Some(RayHit { point, normal: hit.normal, entity })
    }

    /// The room's free objects as they are now (for saving sandbox edits), in room space.
    pub fn room_objects(&self, id: u16) -> Vec<crate::room::ObjectDef> {
        let Some(slot) = self.state.world.rooms.get(id as usize) else { return Vec::new() };
        let inv = slot.place.quat().inverse();
        let region = Some(RegionKey::Room(id));
        let dormant = self.state.world.dormant_entities.get(&RegionKey::Room(id)).into_iter().flatten().map(|d| &d.entity);
        self.state
            .entities
            .iter()
            .filter(|e| e.region == region)
            .chain(dormant)
            .filter(|e| e.character.is_none() && e.bomb.is_none() && e.lifetime.is_none() && !e.name.starts_with('~'))
            .filter_map(|e| {
                let v = e.visual.as_ref()?;
                // Animated objects are saved at their start pose, without running state.
                let (pos, rot0) = match &e.behavior {
                    crate::entity::Behavior::Move(m) => m.origin.unwrap_or((e.pos, e.rot)),
                    crate::entity::Behavior::Rotate(r) => r.origin.unwrap_or((e.pos, e.rot)),
                    // Vehicles are placed by where they stand.
                    _ if e.vehicle.is_some() => (e.pos - Vec3::Y * e.vehicle.as_ref().map(|v| v.base).unwrap_or(0.0), e.rot),
                    _ => (e.pos, e.rot),
                };
                let local = inv * (pos - slot.place.origin);
                let rot = inv * rot0;
                let (yaw, pitch, roll) = rot.to_euler(glam::EulerRot::YXZ);
                let r1 = |a: f32| (a.to_degrees() * 10.0).round() / 10.0;
                Some(crate::room::ObjectDef {
                    name: e.name.clone(),
                    shape: v.shape,
                    asset: e.prop.as_ref().map(|p| p.asset.clone()),
                    scale: e.prop.as_ref().map(|p| p.scale).unwrap_or(1.0),
                    seed: e.prop.as_ref().map(|p| p.seed).unwrap_or(0),
                    roles: e.prop.as_ref().map(|p| p.roles.clone()).unwrap_or_default(),
                    params: e.prop.as_ref().map(|p| p.params.clone()).unwrap_or_default(),
                    patch: e.prop.as_ref().map(|p| p.patch.clone()).unwrap_or_default(),
                    pos: (local * 1000.0).round() / 1000.0,
                    yaw: r1(yaw),
                    pitch: r1(pitch),
                    roll: r1(roll),
                    color: crate::color::to_hex(v.color),
                    body: e.body_kind,
                    look: v.look,
                    emissive: v.emissive,
                    behavior: fresh_behavior(&e.behavior),
                    hazard: e.hazard.clone(),
                    density: e.material.density,
                    friction: e.material.friction,
                    restitution: e.material.restitution,
                    damping: e.material.damping,
                    light: v.light.as_deref().cloned(),
                    particles: v.particles.as_deref().cloned(),
                    distortion: v.distortion.as_deref().cloned(),
                    vehicle: e.vehicle.as_ref().map(|x| {
                        let mut def = x.def.clone();
                        def.route.iter_mut().for_each(|p| *p = inv * (*p - slot.place.origin));
                        def
                    }),
                    health: e.health.as_ref().map(|x| x.def.clone()),
                    sway: v.sway,
                    soft: e.soft.as_ref().map(|s| s.def.clone()),
                })
            })
            .collect()
    }
}

/// A behaviour as authored (running state cleared).
fn fresh_behavior(b: &crate::entity::Behavior) -> crate::entity::Behavior {
    use crate::entity::Behavior;
    match b {
        Behavior::Move(m) => Behavior::Move(crate::entity::MoverDef { origin: None, ..m.clone() }),
        Behavior::Rotate(r) => Behavior::Rotate(crate::entity::RotatorDef { origin: None, ..r.clone() }),
        Behavior::Emitter(e) => Behavior::Emitter(crate::entity::EmitterDef { timer: 0.0, angle: 0.0, shots: 0, ..e.clone() }),
        Behavior::Spawner(s) => {
            Behavior::Spawner(crate::entity::SpawnerDef { timer: 0.0, pending: 0, spawned: Default::default(), ..s.clone() })
        }
        Behavior::Rain { interval, max, area, height, .. } => {
            Behavior::Rain { interval: *interval, max: *max, area: *area, height: *height, timer: 0, spawned: Default::default() }
        }
        Behavior::Catalogue(c) => Behavior::Catalogue(c.fresh()),
        Behavior::ClipBrowser(c) => Behavior::ClipBrowser(c.fresh()),
        other => other.clone(),
    }
}

/// Replaces the `[[object]]` tables of a room file with `objects`, keeping everything else
/// (maps, comments) as written. Objects are always written at the end of the file.
pub fn rewrite_room_objects(text: &str, objects: &[crate::room::ObjectDef]) -> String {
    let mut keep = String::new();
    let mut in_obj = false;
    for line in text.lines() {
        let t = line.trim_start();
        if t.starts_with("[[object]]") {
            in_obj = true;
            continue;
        }
        if in_obj && t.starts_with('[') {
            in_obj = false;
        }
        if !in_obj {
            keep.push_str(line);
            keep.push('\n');
        }
    }
    while keep.ends_with("\n\n") {
        keep.pop();
    }
    for o in objects {
        keep.push('\n');
        keep.push_str(&object_toml(o));
    }
    keep
}

fn num(x: f32) -> String {
    let r = (x * 1000.0).round() / 1000.0;
    if r == r.trunc() { format!("{r:.1}") } else { format!("{r}") }
}

fn vec3(v: Vec3) -> String {
    format!("[{}, {}, {}]", num(v.x), num(v.y), num(v.z))
}

/// One `[[object]]` table in the same compact style as hand-written room files.
pub fn object_toml(o: &crate::room::ObjectDef) -> String {
    if let Some(asset) = &o.asset {
        let mut text =
            format!("[[object]]\nname = {:?}\nasset = {:?}\nscale = {}\npos = {}\n", o.name, asset, num(o.scale), vec3(o.pos));
        for (key, value) in [("yaw", o.yaw), ("pitch", o.pitch), ("roll", o.roll)] {
            if value.abs() > 0.05 {
                text.push_str(&format!("{key} = {}\n", num(value)));
            }
        }
        text.push_str(&format!("body = \"{}\"\n", if o.body == BodyKind::None { "none" } else { "fixed" }));
        if o.seed != 0 {
            text.push_str(&format!("seed = {}\n", o.seed));
        }
        if !o.roles.is_empty() {
            let roles: Vec<String> = o.roles.iter().map(|(role, color)| format!("{role:?} = {color:?}")).collect();
            text.push_str(&format!("roles = {{ {} }}\n", roles.join(", ")));
        }
        if !o.params.is_empty() {
            let params: Vec<String> = o
                .params
                .iter()
                .map(|(name, value)| match value {
                    serde_json::Value::String(choice) => format!("{name} = {choice:?}"),
                    value => format!("{name} = {value}"),
                })
                .collect();
            text.push_str(&format!("params = {{ {} }}\n", params.join(", ")));
        }
        if let Some(patch) = toml::Value::try_from(&o.patch).ok().filter(|_| !o.patch.is_empty()) {
            // A TOML value displays inline: an array of inline tables.
            text.push_str(&format!("patch = {patch}\n"));
        }
        return text;
    }
    let shape = match o.shape {
        Shape::Box { half } => format!("{{ type = \"box\", half = {} }}", vec3(half)),
        Shape::RoundedBox { half, radius } => {
            format!("{{ type = \"rounded_box\", half = {}, radius = {} }}", vec3(half), num(radius))
        }
        Shape::Sphere { radius } => format!("{{ type = \"sphere\", radius = {} }}", num(radius)),
        Shape::Capsule { half_height, radius } => {
            format!("{{ type = \"capsule\", half_height = {}, radius = {} }}", num(half_height), num(radius))
        }
        Shape::Cylinder { half_height, radius } => {
            format!("{{ type = \"cylinder\", half_height = {}, radius = {} }}", num(half_height), num(radius))
        }
    };
    let mut t = format!("[[object]]\nname = {:?}\nshape = {shape}\npos = {}\n", o.name, vec3(o.pos));
    for (k, v) in [("yaw", o.yaw), ("pitch", o.pitch), ("roll", o.roll)] {
        if v.abs() > 0.05 {
            t.push_str(&format!("{k} = {}\n", num(v)));
        }
    }
    t.push_str(&format!("color = {:?}\n", o.color));
    if o.body != BodyKind::Dynamic {
        t.push_str(&format!(
            "body = {:?}\n",
            serde_json::to_value(o.body).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default()
        ));
    }
    if o.look != Look::Cel {
        t.push_str(&format!("look = {:?}\n", params::ChoiceParam::name(o.look)));
    }
    if o.emissive != 0.0 {
        t.push_str(&format!("emissive = {}\n", num(o.emissive)));
    }
    if o.behavior != crate::entity::Behavior::None {
        if let Ok(v) = toml::Value::try_from(&o.behavior) {
            t.push_str(&format!("behavior = {}\n", inline(&v)));
        }
    }
    if let Some(h) = &o.hazard {
        if let Ok(v) = toml::Value::try_from(h) {
            t.push_str(&format!("hazard = {}\n", inline(&v)));
        }
    }
    for (k, v, d) in [
        ("density", o.density, 1.0),
        ("friction", o.friction, 0.5),
        ("restitution", o.restitution, 0.0),
        ("damping", o.damping, 0.0),
    ] {
        if (v - d).abs() > 1e-4 {
            t.push_str(&format!("{k} = {}\n", num(v)));
        }
    }
    if let Some(s) = &o.soft {
        if let Ok(v) = toml::Value::try_from(s) {
            t.push_str(&format!("soft = {}\n", inline(&v)));
        }
    }
    let fx = [
        ("light", o.light.as_ref().and_then(|x| toml::Value::try_from(x).ok())),
        ("particles", o.particles.as_ref().and_then(|x| toml::Value::try_from(x).ok())),
        ("distortion", o.distortion.as_ref().and_then(|x| toml::Value::try_from(x).ok())),
        ("vehicle", o.vehicle.as_ref().and_then(|x| toml::Value::try_from(x).ok())),
        ("health", o.health.as_ref().and_then(|x| toml::Value::try_from(x).ok())),
    ];
    for (k, v) in fx {
        if let Some(v) = v {
            t.push_str(&format!("{k} = {}\n", inline(&v)));
        }
    }
    if o.sway != crate::shape::Sway::None {
        t.push_str(&format!("sway = \"{}\"\n", crate::params::ChoiceParam::name(o.sway)));
    }
    t
}

fn inline(v: &toml::Value) -> String {
    match v {
        toml::Value::Table(m) => {
            let parts: Vec<String> = m.iter().map(|(k, v)| format!("{k} = {}", inline(v))).collect();
            format!("{{ {} }}", parts.join(", "))
        }
        toml::Value::Array(a) => format!("[{}]", a.iter().map(inline).collect::<Vec<_>>().join(", ")),
        other => other.to_string(),
    }
}
