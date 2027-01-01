//! Vehicles. A drift car uses rapier's raycast vehicle (four sprung wheels on a dynamic chassis
//! that lies as the ground under them does and never rolls over; the handbrake takes grip away
//! from the rear wheels so it slides). A helicopter is an arcade flyer: it hovers, climbs and
//! descends on jump / crouch, and tilts into its motion. A boat keeps to water, heels into its
//! turns and carries its way.
//!
//! Interact (E) gets a player in and out: the first drives, the stick pointing where to go, the
//! others ride along. Riders are out of sight, or seen in the vehicle's `seats`. With nobody at
//! the wheel it goes round its `route`, if it has one. A game drives one itself with `Sim::drive`
//! (a steering wheel, a rival) or `Sim::drive_to` (to a point), whoever sits in it or nobody.

use glam::{Quat, Vec2, Vec3};
use rapier::control::{DynamicRayCastVehicleController, WheelTuning};
use rapier::prelude::*;
use serde::{Deserialize, Serialize};

use crate::choice_enum;
use crate::entity::{BodyKind, EntityId, Spawn};
use crate::input::{InputFrame, buttons};
use crate::params::{ParamVisitor, Tunable};
use crate::shape::{Shape, Visual};
use crate::sim::Sim;

choice_enum! {
    #[derive(Default)]
    pub enum VehicleKind {
        #[default]
        Car => "car",
        Helicopter => "helicopter",
        Boat => "boat",
    }
}

/// What is done at a vehicle's controls for a tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Controls {
    /// Ahead (to 1) or back (to -1).
    pub throttle: f32,
    /// Left (to -1) or right (to 1).
    pub steer: f32,
    /// Helicopter: up (to 1) or down (to -1).
    pub lift: f32,
    pub brake: bool,
    /// Car: the handbrake, which lets the tail slide out.
    pub slide: bool,
}

/// Unset fields come from the kind's preset (see `VehicleDef::preset`).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct VehicleDef {
    pub kind: VehicleKind,
    pub color: String,
    pub accent: String,
    /// Body half extents (x width, y height, z length).
    pub size: Vec3,
    /// Kilograms.
    pub mass: f32,
    /// Car: engine force per driven wheel (N). Helicopter and boat: acceleration (m/s²).
    pub power: f32,
    pub max_speed: f32,
    /// Sideways grip of a car's tyres or a boat's keel (higher = less sliding).
    pub grip: f32,
    /// Car: rear grip while the handbrake (jump) is held: low = big drifts.
    pub drift_grip: f32,
    /// Car: steering lock (degrees). Boat: how fast it turns under way (degrees a second).
    pub steer: f32,
    /// Helicopter: climb speed (m/s).
    pub climb: f32,
    /// Helicopter: highest flying height above the ground it was placed on (m).
    pub ceiling: f32,
    /// Seats in the open, from the body's middle (x right, y up, z ahead): riders are seen in
    /// them, and the first drives. None: one seat inside, its rider out of sight.
    pub seats: Vec<Vec3>,
    /// The points it drives round, over and over, while nobody is at the wheel (a room file's are
    /// in its layout, like `pos`), and how fast: a share of its top speed.
    pub route: Vec<Vec3>,
    pub pace: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VehicleDefRaw {
    kind: Option<VehicleKind>,
    color: Option<String>,
    accent: Option<String>,
    size: Option<Vec3>,
    mass: Option<f32>,
    power: Option<f32>,
    max_speed: Option<f32>,
    grip: Option<f32>,
    drift_grip: Option<f32>,
    steer: Option<f32>,
    climb: Option<f32>,
    ceiling: Option<f32>,
    seats: Option<Vec<Vec3>>,
    route: Option<Vec<Vec3>>,
    pace: Option<f32>,
}

impl<'de> Deserialize<'de> for VehicleDef {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let r = VehicleDefRaw::deserialize(d)?;
        let mut v = VehicleDef::preset(r.kind.unwrap_or_default());
        macro_rules! set {
            ($($f:ident),*) => { $( if let Some(x) = r.$f { v.$f = x; } )* };
        }
        set!(color, accent, size, mass, power, max_speed, grip, drift_grip, steer, climb, ceiling, seats, route, pace);
        Ok(v)
    }
}

impl Default for VehicleDef {
    fn default() -> Self {
        Self::preset(VehicleKind::Car)
    }
}

impl VehicleDef {
    /// One of that kind as it usually is.
    pub fn preset(kind: VehicleKind) -> Self {
        match kind {
            VehicleKind::Car => Self {
                kind,
                color: "#e8443a".into(),
                accent: "#2b2f3a".into(),
                size: Vec3::new(0.85, 0.32, 1.9),
                mass: 380.0,
                power: 2600.0,
                max_speed: 22.0,
                grip: 3.0,
                drift_grip: 0.6,
                steer: 32.0,
                climb: 0.0,
                ceiling: 0.0,
                seats: Vec::new(),
                route: Vec::new(),
                pace: 0.6,
            },
            VehicleKind::Helicopter => Self {
                kind,
                color: "#3a7be0".into(),
                accent: "#f2c14e".into(),
                size: Vec3::new(0.8, 0.7, 1.4),
                mass: 155.0,
                power: 12.0,
                max_speed: 14.0,
                grip: 0.0,
                drift_grip: 0.0,
                steer: 0.0,
                climb: 5.0,
                ceiling: 14.0,
                seats: Vec::new(),
                route: Vec::new(),
                pace: 0.6,
            },
            VehicleKind::Boat => Self {
                kind,
                color: "#e9e2d0".into(),
                accent: "#9a5b34".into(),
                size: Vec3::new(0.95, 0.35, 2.1),
                mass: 220.0,
                power: 7.0,
                max_speed: 11.0,
                grip: 2.2,
                drift_grip: 0.0,
                steer: 75.0,
                climb: 0.0,
                ceiling: 0.0,
                seats: vec![Vec3::new(0.0, 0.3, -0.9), Vec3::new(0.0, 0.3, 0.35)],
                route: Vec::new(),
                pace: 0.6,
            },
        }
    }
}

impl Tunable for VehicleDef {
    fn visit(&mut self, v: &mut dyn ParamVisitor) {
        v.float("power", &mut self.power, 0.0, 10000.0, "Engine force per wheel (car) / acceleration (helicopter, boat)");
        v.float("max_speed", &mut self.max_speed, 1.0, 60.0, "Top speed (m/s)");
        v.float("grip", &mut self.grip, 0.1, 10.0, "Side grip of the tyres, or the keel");
        v.float("drift_grip", &mut self.drift_grip, 0.05, 5.0, "Rear grip with the handbrake (drift)");
        v.float("steer", &mut self.steer, 5.0, 180.0, "Steering lock (degrees), or a boat's turn a second");
        v.float("climb", &mut self.climb, 0.5, 15.0, "Helicopter climb speed (m/s)");
        v.float("ceiling", &mut self.ceiling, 1.0, 200.0, "Helicopter: highest flying height (m)");
    }
}

/// Where each forward gear tops out, as a share of the car's top speed.
pub const GEAR_TOPS: [f32; 5] = [0.25, 0.45, 0.65, 0.85, 1.0];
/// Each forward gear's pull, times the car's power: strong in first, weaker in fifth. Tuned so
/// the car reaches its top speed about as soon as it did with one gear (tests/vehicles.rs).
pub const GEAR_PULL: [f32; 5] = [1.6, 1.4, 1.25, 1.1, 1.0];
/// Up a gear at this share of the gear's top; down once below this share of the top of the
/// gear beneath (the gap between them keeps it from hunting).
const UPSHIFT: f32 = 0.97;
const DOWNSHIFT: f32 = 0.8;
/// A shift cuts the engine's pull this long (s), and no other shift starts meanwhile.
pub const SHIFT_TIME: f32 = 0.13;
/// Rolling this fast (m/s) the other way, the box follows the car into (or out of) reverse.
const ROLLING: f32 = 0.8;

/// A car's automatic gearbox: five forward gears and a reverse, picked from the car's speed and
/// which way the throttle pushes. The player never shifts, so every device drives the same.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Gearbox {
    /// -1 reverse, 1-5 forward.
    pub gear: i8,
    /// Seconds left of a shift's torque cut.
    pub shifting: f32,
    /// How far through its gear's band the car is, 0..1 (1: the top, where it shifts up), as an
    /// engine's revs would show it.
    pub rpm: f32,
}

impl Default for Gearbox {
    fn default() -> Self {
        Self { gear: 1, shifting: 0.0, rpm: 0.0 }
    }
}

impl Gearbox {
    /// One tick: picks the gear for forward speed `speed` (m/s, negative backing up) of a car
    /// whose top speed is `max`, with the smoothed `throttle` (-1..1) and the brake held or not.
    /// Returns the share of the car's power its wheels get now.
    pub fn update(&mut self, speed: f32, max: f32, throttle: f32, braking: bool, dt: f32) -> f32 {
        self.shifting = (self.shifting - dt).max(0.0);
        let frac = speed / max.max(0.1);
        let want = if self.gear < 0 {
            // Out of reverse when asked forward, or once rolling forward.
            if throttle > 0.05 || speed > ROLLING { 1 } else { -1 }
        } else if (throttle < -0.05 && speed < ROLLING) || (throttle <= 0.05 && speed < -ROLLING) {
            // Into reverse when asked back from (nearly) stopped, or rolling back off the throttle.
            -1
        } else {
            let mut g = self.gear.clamp(1, 5) as usize;
            if g < 5 && frac > GEAR_TOPS[g - 1] * UPSHIFT {
                g += 1;
            } else {
                // Down as far as the speed asks, in one go (a car stopped by a wall from fifth
                // goes straight to first, not through every gear on the way).
                while g > 1 && frac < GEAR_TOPS[g - 2] * DOWNSHIFT {
                    g -= 1;
                }
            }
            g as i8
        };
        if want != self.gear {
            if want < 0 || self.gear < 0 {
                // Into or out of reverse (from about stopped): at once, without a cut.
                self.gear = want;
            } else if want < self.gear {
                // Down: at once and without a cut (the engine is wanted now: pulling out of a
                // corner or off a wall), even in the middle of an upshift's cut.
                self.gear = want;
                self.shifting = 0.0;
            } else if self.shifting <= 0.0 {
                self.gear = want;
                self.shifting = SHIFT_TIME;
            }
        }
        // How far through its gear's band the car is (reverse: as if from rest in second).
        let g = if self.gear < 0 { 2 } else { self.gear.clamp(1, 5) as usize };
        let low = if g > 1 && self.gear > 0 { GEAR_TOPS[g - 2] } else { 0.0 };
        self.rpm = ((frac.abs() - low) / (GEAR_TOPS[g - 1] - low)).clamp(0.0, 1.0);
        let against_the_roll = speed.abs() > ROLLING && (throttle > 0.0) != (speed > 0.0);
        if self.gear < 0 || (throttle > 0.0) != (self.gear > 0) || braking || against_the_roll {
            // Reverse, pushing against the gear or the way the car rolls (slowing it down), or
            // the brake held with the throttle: the engine pulls and brakes as hard as it always
            // did (the gears' extra pull is for driving off, not for out-pulling the brake).
            1.0
        } else if self.shifting > 0.0 && throttle.abs() > 0.05 {
            // (Cut only while it pulls: a wheel with no engine force brakes, so a cut with the
            // throttle let go would brake the car harder than it does in gear.)
            0.0
        } else {
            GEAR_PULL[g - 1]
        }
    }
}

/// A drivable vehicle (an entity component).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Vehicle {
    pub def: VehicleDef,
    /// Height of the body centre above the ground it was placed on.
    pub base: f32,
    /// Height of that ground.
    #[serde(default)]
    pub ground: f32,
    pub car: Option<DynamicRayCastVehicleController>,
    pub driver: Option<EntityId>,
    /// Who sits in the other seats.
    #[serde(default)]
    pub passengers: Vec<Option<EntityId>>,
    /// What the game does at the controls this tick (`Sim::drive`).
    #[serde(default)]
    pub orders: Option<Controls>,
    /// `Sim::drive_to`: seconds it has pushed and got nowhere, or (below 0) has left to get round
    /// what holds it; and how often that was, as it tries one side and then the other.
    #[serde(default)]
    pub stuck: f32,
    #[serde(default)]
    pub tries: u32,
    /// The point of its `route` it drives to.
    #[serde(default)]
    pub leg: u32,
    /// How fast it goes ahead (m/s, below 0 backing up).
    #[serde(default)]
    pub speed: f32,
    pub steer: f32,
    pub throttle: f32,
    /// Smoothed sideways slide (m/s), for tyre smoke and a boat's wake.
    pub drift: f32,
    pub rotor: f32,
    pub rotor_speed: f32,
    /// Helicopter and boat: smoothed tilt (pitch, roll) and heading.
    pub tilt: Vec2,
    pub yaw: f32,
    /// Car: the way its body stands up, smoothed from the ground under its wheels.
    #[serde(default = "straight_up")]
    pub up: Vec3,
    /// Boat: on water now.
    #[serde(default)]
    pub afloat: bool,
    /// Car: the automatic gearbox.
    #[serde(default)]
    pub gearbox: Gearbox,
}

fn straight_up() -> Vec3 {
    Vec3::Y
}

/// What the view needs to draw a vehicle.
#[derive(Clone, Debug, PartialEq)]
pub struct VehicleView {
    pub kind: VehicleKind,
    pub half: Vec3,
    pub color: String,
    pub accent: String,
    /// Wheel centres (world), spin angle (radians) and steering angle.
    pub wheels: Vec<(Vec3, f32, f32)>,
    pub rotor: f32,
    pub drift: f32,
    pub driven: bool,
    /// Its seats in the open (`VehicleDef::seats`).
    pub seats: Vec<Vec3>,
    /// Boat: how fast it goes ahead over the water (m/s), 0 aground.
    pub way: f32,
}

/// How far a seated figure's feet are below its seat (m).
const SEAT_HEIGHT: f32 = 0.5;

impl Vehicle {
    /// Makes a body this vehicle's: its weight, and how it may turn (when it is made, and when its
    /// room wakes).
    pub(crate) fn fit(&mut self, ph: &mut crate::physics::PhysicsState, body: RigidBodyHandle) {
        for c in ph.bodies.get(body).map(|b| b.colliders().to_vec()).unwrap_or_default() {
            if let Some(c) = ph.colliders.get_mut(c) {
                c.set_mass(self.def.mass.max(1.0));
            }
        }
        if let Some(b) = ph.bodies.get_mut(body) {
            // Arcade handling: physics only turns them about up (no flipping), and how they lie is
            // the controller's; helicopters and boats turn by their controller alone.
            b.set_enabled_rotations(false, self.def.kind == VehicleKind::Car, false, true);
            b.set_angular_damping(2.0);
            b.set_linear_damping(0.05);
        }
        if let Some(c) = &mut self.car {
            c.chassis = body;
        }
    }

    /// Which seat `who` has (0 drives).
    pub fn seat_of(&self, who: EntityId) -> Option<usize> {
        if self.driver == Some(who) {
            return Some(0);
        }
        self.passengers.iter().position(|p| *p == Some(who)).map(|i| i + 1)
    }

    /// A seat nobody has.
    pub fn free_seat(&self) -> Option<usize> {
        if self.driver.is_none() {
            return Some(0);
        }
        (1..self.def.seats.len()).find(|i| self.passengers.get(i - 1).is_none_or(|p| p.is_none()))
    }

    /// The middle of `who`, `height` tall, seated in a vehicle at `pos` turned `rot`.
    pub(crate) fn rider_at(&self, who: EntityId, height: f32, pos: Vec3, rot: Quat) -> Vec3 {
        match self.seat_of(who).and_then(|i| self.def.seats.get(i)) {
            Some(seat) => pos + rot * (*seat + Vec3::Y * (height * 0.5 - SEAT_HEIGHT)),
            None => pos + Vec3::Y * (height * 0.5 - self.def.size.y),
        }
    }

    /// The turn (radians) it is steered fully for.
    fn ease(&self) -> f32 {
        if self.def.kind == VehicleKind::Car { self.def.steer.to_radians().max(0.1) } else { 0.6 }
    }

    /// How tight a circle it goes round in, at least (its radius, m).
    fn circle(&self) -> f32 {
        let steer = self.def.steer.to_radians().max(0.05);
        match self.def.kind {
            VehicleKind::Car => self.def.size.z * 1.36 / steer.tan(),
            VehicleKind::Boat => self.def.max_speed / (2.5 * steer),
            VehicleKind::Helicopter => 0.0,
        }
    }

    /// A rider in the open as it is seen: which clip it sits in.
    pub(crate) fn sitting(&self, who: EntityId) -> Option<&'static str> {
        self.seat_of(who).filter(|i| *i < self.def.seats.len()).map(|i| if i == 0 { "Driving_Loop" } else { "Sitting_Idle_Loop" })
    }
    pub fn view(&self) -> VehicleView {
        let wheels = self
            .car
            .as_ref()
            .map(|c| c.wheels().iter().map(|w| (w.center(), w.rotation as f32, w.steering as f32)).collect())
            .unwrap_or_default();
        VehicleView {
            kind: self.def.kind,
            half: self.def.size,
            color: self.def.color.clone(),
            accent: self.def.accent.clone(),
            wheels,
            rotor: self.rotor,
            drift: self.drift,
            driven: self.driver.is_some(),
            seats: self.def.seats.clone(),
            way: if self.afloat { self.speed } else { 0.0 },
        }
    }
}

/// A stick's direction at the controls of a vehicle heading `yaw` at `speed`: toward it, or
/// backing up when it points behind a slow one. `ease`: the turn (radians) it steers fully for.
fn toward(wish: Vec2, yaw: f32, speed: f32, ease: f32) -> Controls {
    let push = wish.length().min(1.0);
    if push <= 0.1 {
        return Controls::default();
    }
    let diff = wrap(wish.x.atan2(wish.y) - yaw);
    let (throttle, turn) = if diff.abs() < 1.9 {
        (push, diff)
    } else if speed > 3.0 {
        (-0.4 * push, diff)
    } else {
        (-0.6 * push, -wrap(diff - std::f32::consts::PI))
    };
    Controls { throttle, steer: -(turn / ease.max(0.1)).clamp(-1.0, 1.0), ..Default::default() }
}

fn wrap(a: f32) -> f32 {
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

impl Sim {
    /// Creates a vehicle at `pos` (bottom centre of the body) facing `rot`.
    pub fn spawn_vehicle(
        &mut self,
        name: &str,
        def: VehicleDef,
        pos: Vec3,
        rot: Quat,
        region: Option<crate::statics::RegionKey>,
    ) -> EntityId {
        let half = def.size;
        let wheel_r = (half.y * 1.1).max(0.25);
        let center = pos + Vec3::Y * (half.y + if def.kind == VehicleKind::Car { wheel_r * 0.9 } else { 0.0 });
        let mut v =
            Visual::new(Shape::RoundedBox { half, radius: half.y.min(half.x) * 0.45 }, crate::color::Color::hex(&def.color));
        v.look = crate::shape::Look::Cel;
        let mut sp = Spawn::new(name, center).visual(v).body(BodyKind::Dynamic).rot(rot).friction(0.4);
        sp.region = region;
        let id = self.spawn(sp);
        let Some(body) = self.state.entities.get(id).and_then(|e| e.body) else { return id };
        let car = (def.kind == VehicleKind::Car).then(|| {
            let mut c = DynamicRayCastVehicleController::new(body);
            c.index_forward_axis = 2;
            let tuning = WheelTuning {
                suspension_stiffness: 40.0,
                suspension_compression: 0.83 * 4.0,
                suspension_damping: 0.88 * 4.0,
                max_suspension_travel: 0.3,
                side_friction_stiffness: def.grip,
                friction_slip: 3.0,
                max_suspension_force: 60000.0,
            };
            let (x, z) = (half.x - 0.08, half.z * 0.68);
            for (wx, wz) in [(-x, z), (x, z), (-x, -z), (x, -z)] {
                c.add_wheel(Vec3::new(wx, -half.y * 0.4, wz), Vec3::NEG_Y, Vec3::NEG_X, wheel_r * 0.9, wheel_r, &tuning);
            }
            c
        });
        let yaw = {
            let f = rot * Vec3::Z;
            f.x.atan2(f.z)
        };
        if let Some(e) = self.state.entities.get_mut(id) {
            e.vehicle = Some(Box::new(Vehicle {
                base: center.y - pos.y,
                ground: pos.y,
                def,
                car,
                driver: None,
                passengers: Vec::new(),
                orders: None,
                stuck: 0.0,
                tries: 0,
                leg: 0,
                speed: 0.0,
                steer: 0.0,
                throttle: 0.0,
                drift: 0.0,
                rotor: 0.0,
                rotor_speed: 0.0,
                tilt: Vec2::ZERO,
                yaw,
                up: Vec3::Y,
                afloat: false,
                gearbox: Gearbox::default(),
            }));
        }
        let st = &mut self.state;
        if let Some(v) = st.entities.get_mut(id).and_then(|e| e.vehicle.as_mut()) {
            v.fit(&mut st.physics, body);
        }
        id
    }

    /// The car the player drives, for the HUD: its gear.
    pub fn drive_hud(&self) -> Option<crate::frame::DriveHud> {
        let ch = self.player()?.character.as_ref()?;
        let v = self.state.entities.get(ch.riding?)?.vehicle.as_ref().filter(|v| v.def.kind == VehicleKind::Car)?;
        Some(crate::frame::DriveHud { gear: v.gearbox.gear, rpm: v.gearbox.rpm })
    }

    /// Puts a vehicle down at `feet` facing `yaw`, stopped (respawns while driving).
    pub fn place_vehicle(&mut self, vid: EntityId, feet: Vec3, yaw: f32) {
        let Some(e) = self.state.entities.get_mut(vid) else { return };
        let Some(v) = e.vehicle.as_mut() else { return };
        v.yaw = yaw;
        (v.tilt, v.up, v.stuck) = (Vec2::ZERO, Vec3::Y, 0.0);
        v.gearbox = Gearbox::default();
        let center = feet + Vec3::Y * v.base;
        let rot = Quat::from_rotation_y(yaw);
        e.pos = center;
        e.rot = rot;
        if let Some(b) = e.body.and_then(|h| self.state.physics.bodies.get_mut(h)) {
            b.set_position(Pose::from_parts(center, rot), true);
            b.set_linvel(Vec3::ZERO, true);
            b.set_angvel(Vec3::ZERO, true);
        }
    }

    /// Riders sit in their vehicles (after the physics step moved them).
    pub(crate) fn seat_riders(&mut self) {
        let seats: Vec<(EntityId, Vec3)> = self
            .state
            .entities
            .iter()
            .filter_map(|e| {
                let ch = e.character.as_ref()?;
                let v = self.state.entities.get(ch.riding?)?;
                Some((e.id, v.vehicle.as_ref()?.rider_at(e.id, ch.height(), v.pos, v.rot)))
            })
            .collect();
        for (id, seat) in seats {
            if let Some(e) = self.state.entities.get_mut(id) {
                e.pos = seat;
            }
        }
    }

    /// Gets a player in / out of the nearest vehicle (interact).
    pub(crate) fn vehicle_interact(&mut self, pid: EntityId, input: &InputFrame) {
        if !input.just(buttons::INTERACT) {
            return;
        }
        let riding = self.state.entities.get(pid).and_then(|e| e.character.as_ref()).and_then(|c| c.riding);
        match riding {
            Some(vid) => self.exit_vehicle(pid, vid),
            None => {
                let p = self.state.entities.get(pid).map(|e| e.pos).unwrap_or_default();
                let near = self
                    .state
                    .entities
                    .iter()
                    .filter(|e| e.vehicle.as_ref().is_some_and(|v| v.free_seat().is_some()))
                    .map(|e| (e.id, e.pos.distance(p)))
                    .filter(|(_, d)| *d < 3.2)
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                if let Some((vid, _)) = near {
                    self.enter_vehicle(pid, vid);
                }
            }
        }
    }

    /// Seats a character: at the wheel, or in the next free seat (`VehicleDef::seats`).
    pub fn enter_vehicle(&mut self, who: EntityId, vid: EntityId) {
        let Some(v) = self.state.entities.get_mut(vid).and_then(|e| e.vehicle.as_mut()) else { return };
        match v.free_seat() {
            None => return,
            Some(0) => v.driver = Some(who),
            Some(i) => {
                v.passengers.resize(v.passengers.len().max(i), None);
                v.passengers[i - 1] = Some(who);
            }
        }
        if let Some(b) = self.state.entities.get(vid).and_then(|e| e.body).and_then(|h| self.state.physics.bodies.get_mut(h)) {
            b.wake_up(true);
        }
        let body = self.state.entities.get(who).and_then(|e| e.body);
        if let Some(ch) = self.state.entities.get_mut(who).and_then(|e| e.character.as_mut()) {
            ch.riding = Some(vid);
            ch.vel = Vec3::ZERO;
        }
        // The rider's capsule stops colliding while seated.
        if let Some(b) = body.and_then(|h| self.state.physics.bodies.get(h)) {
            for c in b.colliders().to_vec() {
                if let Some(col) = self.state.physics.colliders.get_mut(c) {
                    col.set_sensor(true);
                }
            }
        }
        self.events.push(crate::frame::SimEvent::Pad { pos: self.state.entities.get(vid).map(|e| e.pos).unwrap_or_default() });
    }

    /// Somebody gets out.
    pub fn exit_vehicle(&mut self, who: EntityId, vid: EntityId) {
        let (pos, rot, half) = match self.state.entities.get(vid) {
            Some(e) => (e.pos, e.rot, e.vehicle.as_ref().map(|v| v.def.size).unwrap_or(Vec3::ONE)),
            None => (Vec3::ZERO, Quat::IDENTITY, Vec3::ONE),
        };
        let mut seat = 0;
        if let Some(v) = self.state.entities.get_mut(vid).and_then(|e| e.vehicle.as_mut()) {
            seat = v.seat_of(who).unwrap_or(0);
            if seat == 0 {
                v.driver = None;
                v.throttle = 0.0;
            } else {
                v.passengers[seat - 1] = None;
            }
        }
        let body = self.state.entities.get(who).and_then(|e| e.body);
        if let Some(b) = body.and_then(|h| self.state.physics.bodies.get(h)) {
            for c in b.colliders().to_vec() {
                if let Some(col) = self.state.physics.colliders.get_mut(c) {
                    col.set_sensor(false);
                }
            }
        }
        if let Some(ch) = self.state.entities.get_mut(who).and_then(|e| e.character.as_mut()) {
            ch.riding = None;
            ch.anim.stop_clip();
        }
        // Step out to the side (the driver to one, whoever sits beside to the other), at the
        // vehicle's bottom.
        let side = rot * if seat % 2 == 0 { Vec3::NEG_X } else { Vec3::X };
        let side = Vec3::new(side.x, 0.0, side.z).normalize_or(Vec3::NEG_X);
        let out = pos + side * (half.x + 0.7) - Vec3::Y * half.y;
        self.set_position(who, Vec3::new(out.x, out.y.max(pos.y - half.y - 1.0), out.z));
    }

    /// What to do at a vehicle's controls this tick, whoever sits in it or nobody: a game's own
    /// steering wheel, a rival. Without it a player at the wheel steers with the stick, which
    /// points where to go.
    pub fn drive(&mut self, vid: EntityId, controls: Controls) {
        if let Some(v) = self.state.entities.get_mut(vid).and_then(|e| e.vehicle.as_mut()) {
            v.orders = Some(controls);
        }
    }

    /// Drives a vehicle toward `target` this tick, as a rival on its line or a truck on its route:
    /// at `pace` (a share of its top speed) where the way is straight, slower into a turn, and
    /// backing out when something holds it. Call it every tick with the point it is to reach next.
    pub fn drive_to(&mut self, vid: EntityId, target: Vec3, pace: f32) {
        let dt = self.dt();
        let Some(e) = self.state.entities.get_mut(vid) else { return };
        let (to, f) = (target - e.pos, e.rot * Vec3::Z);
        let Some(v) = e.vehicle.as_mut() else { return };
        let yaw = f.x.atan2(f.z);
        let turn = wrap(to.x.atan2(to.z) - yaw);
        let want = v.def.max_speed * pace.clamp(0.0, 1.0) * (1.0 - 0.75 * (turn.abs() / 1.3).min(1.0));
        let over = v.speed - want;
        // Ahead, whichever way it faces: round in a turn when the point is behind.
        let mut c = Controls {
            throttle: (0.25 - over * 0.5).clamp(0.0, 1.0),
            steer: -(turn / v.ease()).clamp(-1.0, 1.0),
            brake: over > v.def.max_speed * 0.15,
            ..Default::default()
        };
        // Held by something for a second: back out, and then past it, by one side or the other.
        if v.stuck < 0.0 {
            v.stuck = (v.stuck + dt).min(0.0);
            let side = if v.tries.is_multiple_of(2) { 1.0 } else { -1.0 };
            c = match v.stuck < -1.1 {
                true => Controls { throttle: -0.8, steer: side, ..Default::default() },
                false => Controls { throttle: 0.7, steer: -side, ..Default::default() },
            };
        } else if c.throttle > 0.2 && v.speed < 1.2 {
            v.stuck += dt;
            if v.stuck > 1.0 {
                v.stuck = -2.6;
                v.tries += 1;
            }
        } else {
            v.stuck = 0.0;
        }
        v.orders = Some(c);
    }

    /// The stick a good player at its wheel holds to get to `target`, for a game's `bot`: the way
    /// there, pushed less into a turn. Held straight at the point, a boat circles one that lies
    /// inside its turn: then this backs off first.
    pub fn stick_to(&self, vid: EntityId, target: Vec3) -> Vec2 {
        let Some((e, v)) = self.state.entities.get(vid).and_then(|e| Some((e, e.vehicle.as_ref()?))) else { return Vec2::ZERO };
        let f = e.rot * Vec3::Z;
        let (to, ahead) = (Vec2::new(target.x - e.pos.x, target.z - e.pos.z), Vec2::new(f.x, f.z).normalize_or(Vec2::Y));
        let (dist, way, turn) = (to.length(), to.normalize_or_zero(), wrap(to.x.atan2(to.y) - ahead.x.atan2(ahead.y)));
        // Inside the circle it turns in, on that side. (Once it slows for that it backs off well
        // clear, or it would go to and fro on the spot.)
        let chord = 2.3 * v.circle() * turn.abs().min(1.5).sin();
        let slow = 1.0 - ((v.speed - 0.5) / 2.5).clamp(0.0, 1.0);
        if turn.abs() > 0.3 && dist < chord * (1.0 + 0.6 * slow) {
            return (-ahead - way * 0.7).normalize_or_zero();
        }
        // Behind it: round in a turn (the stick pulled back would drive it there backwards).
        let (turn, way) = match turn.abs() > 1.7 && v.circle() > 0.0 {
            true => (1.7f32, Vec2::from_angle(-1.7 * turn.signum()).rotate(ahead)),
            false => (turn.abs(), way),
        };
        let mut want = v.def.max_speed * (1.0 - 0.75 * (turn / 1.3).min(1.0));
        if turn > 0.25 {
            want = want.min(2.0 + 0.5 * dist);
        }
        way * (0.3 - (v.speed - want) * 0.5).clamp(0.15, 1.0)
    }

    /// Nobody at the wheel and no orders: on round its route.
    fn drive_route(&mut self, vid: EntityId) {
        let Some(e) = self.state.entities.get_mut(vid) else { return };
        let (pos, ahead, half) = (e.pos, e.rot * Vec3::Z, e.vehicle.as_ref().map_or(1.0, |v| v.def.size.z));
        let Some(v) = e.vehicle.as_mut().filter(|v| v.driver.is_none() && v.orders.is_none() && !v.def.route.is_empty()) else {
            return;
        };
        let at = |v: &Vehicle| v.def.route[v.leg as usize % v.def.route.len()];
        let to = at(v) - pos;
        let dist = Vec2::new(to.x, to.z).length();
        // There, or just past it (it might circle a point inside its turn for good).
        if dist < half + 1.5 || (dist < half * 3.0 + 2.0 && to.dot(ahead) < 0.0) {
            v.leg = (v.leg + 1) % v.def.route.len() as u32;
        }
        let (target, pace) = (at(v), v.def.pace);
        self.drive_to(vid, target, pace);
    }

    /// The water's surface where a hull at `pos` floats, if it is on water.
    fn water_under(&self, pos: Vec3, half_y: f32) -> Option<f32> {
        // (A hull riding high, or pressed under by a landing, is on it all the same.)
        let at = |y: f32| self.state.statics.zones_at(Vec3::new(pos.x, pos.y + y, pos.z));
        let water =
            [0.0, -half_y - 0.3, half_y].into_iter().flat_map(at).filter(|(_, z)| z.kind == crate::zones::ZoneKind::Water);
        water.map(|(_, z)| z.max.y).max_by(f32::total_cmp)
    }

    /// Drives every vehicle one tick (before the physics step). `given`: inputs the game put in place
    /// of the players' own.
    pub(crate) fn drive_vehicles(
        &mut self,
        input: &InputFrame,
        given: &std::collections::BTreeMap<EntityId, InputFrame>,
        dt: f32,
    ) {
        let ids: Vec<EntityId> = self.state.entities.iter().filter(|e| e.vehicle.is_some()).map(|e| e.id).collect();
        let players = self.players();
        for id in ids {
            self.drive_route(id);
            // Someone gone from the world leaves their seat.
            let rides = |who: EntityId| {
                self.state.entities.get(who).and_then(|e| e.character.as_ref()).is_some_and(|c| c.riding == Some(id))
            };
            let mut here = self.state.entities.get(id).and_then(|e| e.vehicle.as_ref()).map(|v| (v.driver, v.passengers.clone()));
            if let Some((driver, others)) = &mut here {
                *driver = driver.filter(|w| rides(*w));
                others.iter_mut().for_each(|o| *o = o.filter(|w| rides(*w)));
            }
            let pos = self.state.entities.get(id).map(|e| (e.pos, e.vehicle.as_ref().map_or(0.3, |v| v.def.size.y)));
            let water = pos.and_then(|(p, h)| self.water_under(p, h));
            let time = self.time() as f32;
            let Some(e) = self.state.entities.map.get_mut(&id) else { continue };
            let (Some(body), Some(mut v)) = (e.body, e.vehicle.take()) else { continue };
            (v.driver, v.passengers) = here.unwrap_or_default();
            let driver = players.iter().find(|p| v.driver == Some(p.id));
            let idle = InputFrame::default();
            let inp = match driver {
                Some(p) if given.contains_key(&p.id) => &given[&p.id],
                Some(p) if Some(p.id) == self.state.player => input,
                Some(p) => &p.input,
                None => &idle,
            };
            let ph = &mut self.state.physics;
            let (rot, vel) = ph.bodies.get(body).map_or((Quat::IDENTITY, Vec3::ZERO), |b| (*b.rotation(), b.linvel()));
            let fwd = rot * Vec3::Z;
            v.speed = vel.dot(fwd);
            // The stick's way, or the game's orders for this tick.
            let wish = Vec2::new(inp.move_dir.x, inp.move_dir.y);
            let orders = v.orders.take();
            let c = orders.unwrap_or_else(|| Controls {
                slide: inp.down(buttons::JUMP),
                brake: inp.down(buttons::CROUCH),
                lift: inp.down(buttons::JUMP) as i32 as f32 - inp.down(buttons::CROUCH) as i32 as f32,
                ..toward(wish, fwd.x.atan2(fwd.z), v.speed, v.ease())
            });
            match v.def.kind {
                VehicleKind::Car => v.drive_car(ph, body, c, orders.is_some() || driver.is_some(), dt),
                VehicleKind::Helicopter => {
                    // (A player's stick is where to fly, whichever way it faces.)
                    let way = match orders {
                        None => Vec3::new(wish.x, 0.0, wish.y).clamp_length_max(1.0),
                        Some(c) => Quat::from_rotation_y(v.yaw) * Vec3::Z * c.throttle,
                    };
                    v.fly(ph, body, c, way, orders.is_some(), dt)
                }
                VehicleKind::Boat => v.sail(ph, body, c, water, time, dt),
            }
            if let Some(e) = self.state.entities.map.get_mut(&id) {
                e.vehicle = Some(v);
            }
        }
    }
}

impl Vehicle {
    fn drive_car(&mut self, ph: &mut crate::physics::PhysicsState, body: RigidBodyHandle, c: Controls, manned: bool, dt: f32) {
        // (A car that has stood for a moment is asleep to the physics, and the wheels alone don't
        // wake it.)
        if let Some(b) = ph.bodies.get_mut(body).filter(|_| c.throttle != 0.0) {
            b.wake_up(true);
        }
        let side = ph.bodies.get(body).map_or(0.0, |b| b.linvel().dot(*b.rotation() * Vec3::X));
        self.throttle += (c.throttle - self.throttle) * (1.0 - (-10.0 * dt).exp());
        self.steer += (-c.steer - self.steer) * (1.0 - (-12.0 * dt).exp());
        let lock = self.def.steer.to_radians();
        let pull = self.gearbox.update(self.speed, self.def.max_speed, self.throttle, c.brake || c.slide, dt);
        let mut stands = false;
        if let Some(car) = &mut self.car {
            let over = self.speed.abs() > self.def.max_speed && self.speed.signum() == self.throttle.signum();
            for (i, w) in car.wheels_mut().iter_mut().enumerate() {
                let front = i < 2;
                w.steering = if front { (self.steer * lock) as Real } else { 0.0 };
                // (A wheel the engine turns, however little, is one the brake has no hold of.)
                let idle = c.throttle == 0.0 && (c.brake || !manned || self.throttle.abs() < 0.02);
                w.engine_force = if front || over || idle { 0.0 } else { (self.throttle * self.def.power * pull) as Real };
                w.brake = if c.brake || !manned {
                    40.0
                } else if c.slide && !front {
                    12.0
                } else if c.throttle == 0.0 {
                    2.0
                } else {
                    0.0
                };
                w.side_friction_stiffness = if !manned {
                    // (Each tyre its quarter of what holds the car: more corrects too far, back
                    // and forth, and leaves the brakes little.)
                    0.25
                } else if c.slide && !front {
                    self.def.drift_grip as Real
                } else {
                    self.def.grip as Real
                };
            }
            let filter = QueryFilter::default().exclude_rigid_body(body).exclude_sensors();
            let qpm = ph.broad_phase.as_query_pipeline_mut(
                ph.narrow_phase.query_dispatcher(),
                &mut ph.bodies,
                &mut ph.colliders,
                filter,
            );
            car.update_vehicle(dt as Real, qpm);
            // The body lies as the ground under its wheels does. (A wheel in the air counts where it
            // hangs; with all four there, it levels out.)
            let on = car.wheels().iter().filter(|w| w.raycast_info().is_in_contact).count();
            stands = !manned && on > 2;
            let at = |i: usize| {
                let (w, info) = (&car.wheels()[i], car.wheels()[i].raycast_info());
                if info.is_in_contact { info.contact_point_ws } else { w.center() - self.up * w.radius }
            };
            let ground = match on {
                0 => Vec3::Y,
                _ => (at(0) - at(3)).cross(at(1) - at(2)).normalize_or(Vec3::Y),
            };
            let ground = if ground.y < 0.0 { -ground } else { ground };
            // (No steeper than a car stands on.)
            let ground = if ground.y < 0.6 { (ground + Vec3::Y).normalize() } else { ground };
            self.up = self.up.lerp(ground, 1.0 - (-if on == 0 { 1.5 } else { 14.0 } * dt).exp()).normalize_or(Vec3::Y);
        }
        if let Some(b) = ph.bodies.get_mut(body) {
            let f = *b.rotation() * Vec3::Z;
            let ahead = (f - self.up * f.dot(self.up)).normalize_or(f);
            let rot = Quat::from_mat3(&glam::Mat3::from_cols(self.up.cross(ahead), self.up, ahead));
            if rot.angle_between(*b.rotation()) > 1e-3 {
                b.set_rotation(rot, true);
            }
            let v = b.linvel();
            let along = v - self.up * v.dot(self.up);
            if stands && along.length() < 0.8 {
                // Parked: it stays there, on a slope too (the brakes alone let it creep).
                b.set_linvel(v - along, false);
            }
        }
        self.drift += (side.abs() - self.drift) * (1.0 - (-8.0 * dt).exp());
    }

    fn fly(
        &mut self,
        ph: &mut crate::physics::PhysicsState,
        body: RigidBodyHandle,
        c: Controls,
        way: Vec3,
        steered: bool,
        dt: f32,
    ) {
        let Some(b) = ph.bodies.get_mut(body) else { return };
        let target_rotor = if self.driver.is_some() || steered { 1.0 } else { 0.0 };
        self.rotor_speed += (target_rotor - self.rotor_speed) * (1.0 - (-1.5 * dt).exp());
        let flying = self.rotor_speed > 0.7;
        b.set_gravity_scale(if flying { 0.0 } else { 1.0 }, true);
        if flying {
            let vel = b.linvel();
            let wish = way * self.def.max_speed;
            let dvh = (wish - Vec3::new(vel.x, 0.0, vel.z)).clamp_length_max(self.def.power * dt);
            // Climbing eases off toward the ceiling.
            let room = self.ground + self.def.ceiling - (b.translation().y - self.base);
            let climb = self.def.climb * if c.lift > 0.0 { c.lift * room.clamp(0.0, 1.0) } else { c.lift };
            let vy = vel.y + (climb - vel.y) * (1.0 - (-4.0 * dt).exp());
            let nv = Vec3::new(vel.x + dvh.x, vy, vel.z + dvh.z);
            b.set_linvel(nv, true);
            // Lean into the motion, turn toward where it is going (or as it is told).
            let h = Vec2::new(nv.x, nv.z);
            if steered {
                self.yaw = wrap(self.yaw - c.steer * 1.6 * dt);
            } else if h.length() > 1.0 {
                let want = h.x.atan2(h.y);
                self.yaw += wrap(want - self.yaw) * (1.0 - (-2.5 * dt).exp());
            }
            let accel = dvh / dt.max(1e-4) / self.def.power.max(0.1);
            let (s, co) = self.yaw.sin_cos();
            let local = Vec2::new(accel.x * co - accel.z * s, accel.x * s + accel.z * co);
            let speed_tilt = Vec2::new(h.length() / self.def.max_speed.max(0.1), 0.0);
            let target = Vec2::new(local.y * 0.25 + speed_tilt.x * 0.18, -local.x * 0.25);
            self.tilt += (target - self.tilt) * (1.0 - (-5.0 * dt).exp());
        } else {
            self.tilt *= (-3.0 * dt).exp();
        }
        b.set_rotation(self.leaning(), true);
        self.rotor = (self.rotor + self.rotor_speed * 28.0 * dt).rem_euclid(std::f32::consts::TAU);
    }

    /// A boat: it floats at `water`'s surface, its screw pushes along the keel, which holds it from
    /// sliding sideways (not quite), and it turns with the way it has on. Aground it stays put.
    fn sail(
        &mut self,
        ph: &mut crate::physics::PhysicsState,
        body: RigidBodyHandle,
        c: Controls,
        water: Option<f32>,
        time: f32,
        dt: f32,
    ) {
        let Some(b) = ph.bodies.get_mut(body) else { return };
        self.afloat = water.is_some();
        b.set_gravity_scale(if self.afloat { 0.0 } else { 1.0 }, true);
        let (vel, pos) = (b.linvel(), b.translation());
        let heading = Quat::from_rotation_y(self.yaw);
        let (f, r) = (heading * Vec3::Z, heading * Vec3::X);
        let (ahead, side) = (vel.dot(f), vel.dot(r));
        let k = |rate: f32| 1.0 - (-rate * dt).exp();
        self.throttle += (c.throttle - self.throttle) * k(3.0);
        self.steer += (-c.steer - self.steer) * k(5.0);
        let Some(surface) = water else {
            let v = Vec3::new(vel.x, 0.0, vel.z) * (-8.0 * dt).exp();
            b.set_linvel(Vec3::new(v.x, vel.y, v.z), true);
            self.tilt *= (-3.0 * dt).exp();
            (self.speed, self.drift) = (v.dot(f), 0.0);
            b.set_rotation(self.leaning(), true);
            return;
        };
        let top = self.def.max_speed.max(0.1);
        let want = if c.brake { 0.0 } else { self.throttle * top * if self.throttle < 0.0 { 0.35 } else { 1.0 } };
        // Full ahead it pulls with all its power; let go, the water slows it gently.
        let most =
            if want.abs() > ahead.abs() || want * ahead < 0.0 || c.brake { self.def.power } else { 1.2 + ahead.abs() * 0.35 };
        let ahead = ahead + (want - ahead).clamp(-most * dt, most * dt);
        let side = side * (-self.def.grip * dt).exp();
        let turn = self.steer * self.def.steer.to_radians() * (ahead / top * 2.5).clamp(-0.6, 1.0);
        self.yaw = wrap(self.yaw + turn * dt);
        // Riding on the swell.
        let swell =
            |x: f32, z: f32| 0.05 * (time * 1.5 + x * 0.35 + z * 0.2).sin() + 0.03 * (time * 2.3 - x * 0.2 + z * 0.5).sin();
        let float = surface + self.def.size.y * 0.25 + swell(pos.x, pos.z);
        let rise = ((float - pos.y) * 7.0).clamp(-4.0, 4.0);
        let vy = vel.y + (rise - vel.y) * k(8.0);
        let v = f * ahead + r * side;
        b.set_linvel(Vec3::new(v.x, vy, v.z), true);
        let (bow, beam) = (pos + f * self.def.size.z, pos + r * self.def.size.x);
        let pitch = (swell(pos.x, pos.z) - swell(bow.x, bow.z)) / self.def.size.z
            - 0.1 * ahead / top
            - 0.05 * (self.throttle - ahead / top);
        let roll =
            (swell(beam.x, beam.z) - swell(pos.x, pos.z)) / self.def.size.x + 0.22 * self.steer * (ahead / top).clamp(-1.0, 1.0);
        self.tilt += (Vec2::new(pitch, roll) - self.tilt) * k(5.0);
        self.speed = ahead;
        self.drift += (side.abs() - self.drift) * k(8.0);
        b.set_rotation(self.leaning(), true);
    }

    fn leaning(&self) -> Quat {
        Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(self.tilt.x) * Quat::from_rotation_z(self.tilt.y)
    }
}
