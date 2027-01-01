//! M9 vehicles: a raycast-vehicle drift car, an arcade helicopter and a boat the player can get
//! into (interact), drive, slide, fly, sail and leave; hills, seats for several and a game's own
//! hand on the controls; rewind stays exact (tests/vehicle_room.toml).

use glam::{Vec2, Vec3};
use pav_core::input::buttons;
use pav_core::room::RoomDef;
use pav_core::vehicle::{Controls, VehicleDef, VehicleKind};
use pav_core::{EntityId, InputFrame, Sim};

fn room() -> Sim {
    let def = RoomDef::parse(include_str!("vehicle_room.toml")).expect("room parses");
    let mut sim = Sim::empty(1);
    pav_core::scenes::build_standalone_room(&mut sim, "vt", def);
    sim.state.scene = "vt".into();
    sim.run(30, &InputFrame::default());
    sim
}

fn press(b: u32) -> InputFrame {
    InputFrame { pressed: b, held: b, ..Default::default() }
}

fn hold(dir: Vec2, held: u32) -> InputFrame {
    InputFrame { move_dir: dir, held, ..Default::default() }
}

fn get_in(sim: &mut Sim, name: &str) -> pav_core::EntityId {
    let v = sim.state.entities.find(name).unwrap();
    let (vid, vpos) = (v.id, v.pos);
    let pid = sim.state.player.unwrap();
    sim.set_position(pid, vpos + Vec3::new(1.6, -0.8, 0.0));
    sim.run(2, &InputFrame::default());
    sim.run(1, &press(buttons::INTERACT));
    assert_eq!(sim.player().unwrap().character.as_ref().unwrap().riding, Some(vid), "got into the {name}");
    vid
}

fn speed(sim: &Sim, name: &str) -> f32 {
    let e = sim.state.entities.find(name).unwrap();
    sim.state.physics.bodies[e.body.unwrap()].linvel().length()
}

#[test]
fn the_car_drives_turns_and_drifts() {
    let mut sim = room();
    get_in(&mut sim, "car");
    let start = sim.state.entities.find("car").unwrap().pos;
    // Facing north (-Z): drive north.
    sim.run(120, &hold(Vec2::new(0.0, -1.0), 0));
    let p = sim.state.entities.find("car").unwrap().pos;
    assert!(start.z - p.z > 8.0, "drove north: {start} -> {p}");
    assert!(speed(&sim, "car") > 6.0, "speed {}", speed(&sim, "car"));
    // Steer east with the handbrake: the tail slides out.
    let mut slide = 0.0f32;
    for _ in 0..50 {
        sim.run(1, &hold(Vec2::new(1.0, -0.3), buttons::JUMP));
        slide = slide.max(sim.state.entities.find("car").unwrap().vehicle.as_ref().unwrap().drift);
    }
    assert!(slide > 2.0, "drifted sideways at {slide} m/s");
    // The player rides along and the camera follows.
    let car = sim.state.entities.find("car").unwrap().pos;
    assert!(sim.player().unwrap().pos.distance(car) < 1.5);
    assert!(sim.state.focus.distance(car) < 1.5);
}

#[test]
fn the_car_turns_toward_the_stick() {
    for east in [true, false] {
        let mut sim = room();
        get_in(&mut sim, "car");
        // Facing north (-Z): get moving, then push the stick east (or west).
        sim.run(60, &hold(Vec2::new(0.0, -1.0), 0));
        let x = if east { 1.0 } else { -1.0 };
        sim.run(60, &hold(Vec2::new(x, 0.0), 0));
        let e = sim.state.entities.find("car").unwrap();
        let vel = sim.state.physics.bodies[e.body.unwrap()].linvel();
        assert!(vel.x * x > 3.0, "stick {} turned the car that way: velocity {vel}", if east { "east" } else { "west" });
    }
}

#[test]
fn the_helicopter_takes_off_and_flies() {
    let mut sim = room();
    get_in(&mut sim, "heli");
    let start = sim.state.entities.find("heli").unwrap().pos;
    sim.run(90, &InputFrame::default()); // rotor spins up
    sim.run(90, &hold(Vec2::ZERO, buttons::JUMP));
    let up = sim.state.entities.find("heli").unwrap().pos;
    assert!(up.y - start.y > 3.0, "climbed: {start} -> {up}");
    sim.run(90, &hold(Vec2::new(1.0, 0.0), 0));
    let p = sim.state.entities.find("heli").unwrap().pos;
    assert!(p.x - up.x > 5.0, "flew east: {up} -> {p}");
    assert!((p.y - up.y).abs() < 1.5, "held altitude (climb momentum fades): {up} -> {p}");
}

#[test]
fn getting_out_puts_you_beside_it() {
    let mut sim = room();
    let vid = get_in(&mut sim, "car");
    sim.run(1, &press(buttons::INTERACT));
    let p = sim.player().unwrap();
    assert_eq!(p.character.as_ref().unwrap().riding, None);
    let car = sim.state.entities.get(vid).unwrap().pos;
    let d = Vec2::new(p.pos.x - car.x, p.pos.z - car.z).length();
    assert!(d > 1.0 && d < 2.5, "beside the car: {d}");
    sim.run(30, &hold(Vec2::new(-1.0, 0.0), 0));
    assert!(sim.player().unwrap().character.as_ref().unwrap().grounded, "walking again");
}

#[test]
fn rewind_with_vehicles_is_repeatable() {
    let mut sim = room();
    get_in(&mut sim, "car");
    sim.run(20, &hold(Vec2::new(0.0, -1.0), 0));
    let (t, h) = (sim.state.tick, sim.state_hash());
    sim.run(60, &hold(Vec2::new(0.6, -1.0), buttons::JUMP));
    let (t2, h2) = (sim.state.tick, sim.state_hash());
    assert!(sim.rewind_to(t));
    assert_eq!(sim.state_hash(), h);
    assert!(sim.rewind_to(t2));
    assert_eq!(sim.state_hash(), h2, "re-simulation with a car matches");
}

/// A straight 218 m strip, the car at its south end facing north: room to reach top speed.
fn strip() -> Sim {
    let (w, len) = (12, 220);
    let mut map = format!("{}\n", "#".repeat(w));
    for _ in 0..len - 2 {
        map += &format!("#{}#\n", ".".repeat(w - 2));
    }
    map += &format!("{0}..{0}\n", "#".repeat(w / 2 - 1));
    let src = format!(
        r##"name = "Strip"
entrance = {{ at = [{door}, {last}], facing = "south" }}
[layout]
origin = [-6.0, 0.0, -110.0]
[[layout.layer]]
map = '''
{map}'''
[layout.legend.'.']
blocks = [{{ y0 = -0.5, y1 = 0, color = "#8d939c" }}]
[layout.legend.'#']
blocks = [{{ y0 = -0.5, y1 = 0, color = "#8d939c" }}, {{ y0 = 0, y1 = 2, color = "#b9c3cf" }}]

[[object]]
name = "car"
pos = [6.0, 0.0, 200.0]
yaw = 180
vehicle = {{ kind = "car" }}
"##,
        door = w / 2 - 1,
        last = len - 1
    );
    let def = RoomDef::parse(&src).expect("room parses");
    let mut sim = Sim::empty(1);
    pav_core::scenes::build_standalone_room(&mut sim, "strip", def);
    sim.state.scene = "strip".into();
    sim.run(30, &InputFrame::default());
    get_in(&mut sim, "car");
    sim
}

fn gear(sim: &Sim) -> i8 {
    sim.state.entities.find("car").unwrap().vehicle.as_ref().unwrap().gearbox.gear
}

/// Runs `ticks` of `input`, returning each gear the box went into (in order) and the speed then.
fn shifts(sim: &mut Sim, ticks: u32, input: &InputFrame) -> Vec<(i8, f32)> {
    let mut out = Vec::new();
    for _ in 0..ticks {
        let before = gear(sim);
        sim.run(1, input);
        if gear(sim) != before {
            out.push((gear(sim), speed(sim, "car")));
        }
    }
    out
}

#[test]
fn the_gearbox_climbs_through_the_gears_and_comes_back_down() {
    let mut sim = strip();
    assert_eq!(gear(&sim), 1, "a parked car waits in first");
    let max = sim.state.entities.find("car").unwrap().vehicle.as_ref().unwrap().def.max_speed;
    // Flat out, north: up through the gears in order, each near the top of the one before.
    let north = hold(Vec2::new(0.0, -1.0), 0);
    let mut seen = Vec::new();
    let mut to_95 = None;
    for t in 0..240 {
        seen.extend(shifts(&mut sim, 1, &north));
        if to_95.is_none() && speed(&sim, "car") > 0.95 * max {
            to_95 = Some((t + 1) as f32 / 60.0);
        }
    }
    let gears: Vec<i8> = seen.iter().map(|s| s.0).collect();
    assert_eq!(gears, [2, 3, 4, 5], "shifted up in order: {seen:?}");
    for ((g, at), top) in seen.iter().zip(pav_core::vehicle::GEAR_TOPS) {
        assert!((at / max - top).abs() < 0.04, "into {g} at {at:.1} m/s, near the top of the gear below ({top})");
    }
    // Top speed as with one gear (22 m/s), and as soon: 95% of it took 2.8 s before the gearbox.
    let top = speed(&sim, "car");
    assert!((top - max).abs() < 0.03 * max, "top speed {top:.2} of {max}");
    let to_95 = to_95.expect("reached 95% of top speed");
    assert!(to_95 < 3.0, "95% of top speed after {to_95:.2} s");
    // Braking (and nothing more) brings it back down one gear at a time, to first.
    let down = shifts(&mut sim, 240, &hold(Vec2::ZERO, buttons::CROUCH));
    let gears: Vec<i8> = down.iter().map(|s| s.0).collect();
    assert_eq!(gears, [4, 3, 2, 1], "shifted down in order: {down:?}");
    assert!(speed(&sim, "car") < 0.5, "stopped");
}

#[test]
fn backing_up_selects_reverse() {
    let mut sim = strip();
    // Pull back from rest (south, behind the car): reverse, and the car backs up.
    let z = sim.state.entities.find("car").unwrap().pos.z;
    let back = shifts(&mut sim, 90, &hold(Vec2::new(0.0, 1.0), 0));
    assert_eq!(back.first().map(|s| s.0), Some(-1), "into reverse: {back:?}");
    assert_eq!(gear(&sim), -1);
    assert!(sim.state.entities.find("car").unwrap().pos.z - z > 2.0, "backed up");
    // Push ahead again: first gear (the car brakes, stops and drives off forward).
    let ahead = shifts(&mut sim, 90, &hold(Vec2::new(0.0, -1.0), 0));
    assert_eq!(ahead.first().map(|s| s.0), Some(1), "out of reverse: {ahead:?}");
}

#[test]
fn the_gearbox_does_not_hunt() {
    use pav_core::vehicle::Gearbox;
    // Speed wobbling round the shift from first to second, throttle on: one shift, no more.
    let mut gb = Gearbox::default();
    let mut changes = 0;
    for t in 0..240 {
        let speed = 0.24 * 22.0 + 0.6 * (t as f32 * 0.4).sin();
        let g = gb.gear;
        gb.update(speed, 22.0, 1.0, false, 1.0 / 60.0);
        changes += (gb.gear != g) as u32;
    }
    assert_eq!((gb.gear, changes), (2, 1));
    // A shift cuts the pull for a moment, then the new gear pulls.
    let mut gb = Gearbox::default();
    assert_eq!(gb.update(5.8, 22.0, 1.0, false, 1.0 / 60.0), 0.0, "cut while shifting into second");
    assert!(gb.shifting > 0.0 && gb.gear == 2);
    for _ in 0..8 {
        gb.update(5.8, 22.0, 1.0, false, 1.0 / 60.0);
    }
    assert_eq!(gb.update(5.8, 22.0, 1.0, false, 1.0 / 60.0), pav_core::vehicle::GEAR_PULL[1], "pulls again after the cut");
    // Stopped dead by a wall in fifth with the throttle held: straight to first, pulling at once.
    let mut gb = Gearbox { gear: 5, ..Default::default() };
    let pull = gb.update(1.0, 22.0, 1.0, false, 1.0 / 60.0);
    assert_eq!((gb.gear, gb.shifting), (1, 0.0), "one step down to first, no cut");
    assert_eq!(pull, pav_core::vehicle::GEAR_PULL[0]);
    // The brake held with the throttle, or the throttle against the roll: the old one-gear pull.
    let mut gb = Gearbox::default();
    assert_eq!(gb.update(0.0, 22.0, 1.0, true, 1.0 / 60.0), 1.0, "braking: first's extra pull is off");
    let mut gb = Gearbox { gear: -1, ..Default::default() };
    gb.update(-3.0, 22.0, 1.0, false, 1.0 / 60.0);
    assert_eq!(gb.gear, 1);
    assert_eq!(gb.update(-3.0, 22.0, 1.0, false, 1.0 / 60.0), 1.0, "pushing ahead to stop a car rolling back");
}

#[test]
fn the_same_drive_shifts_the_same_way_twice() {
    let drive = |sim: &mut Sim| {
        let mut log = Vec::new();
        for (ticks, input) in [
            (150, hold(Vec2::new(0.0, -1.0), 0)),
            (40, hold(Vec2::new(0.4, -1.0), buttons::JUMP)),
            (60, hold(Vec2::new(0.0, -1.0), 0)),
            (50, hold(Vec2::ZERO, buttons::CROUCH)),
            (60, hold(Vec2::new(0.0, 1.0), 0)),
        ] {
            log.extend(shifts(sim, ticks, &input).into_iter().map(|(g, s)| (g, s.to_bits())));
        }
        (log, sim.state_hash())
    };
    let (a, b) = (drive(&mut strip()), drive(&mut strip()));
    assert!(a.0.len() >= 6, "the drive shifts: {:?}", a.0);
    assert_eq!(a, b, "same inputs, same gears at the same speeds, same state");
}

/// A yard 40 m wide and 100 m long, its north half a pool (the surface at 0) when `wet`.
fn yard(wet: bool) -> Sim {
    let row = |c: char| format!("#{}#\n", c.to_string().repeat(38));
    let wall = format!("{}\n", "#".repeat(40));
    let map = wall.clone() + &row(if wet { '~' } else { '.' }).repeat(50) + &row('.').repeat(48) + &wall;
    let src = format!(
        r##"name = "Yard"
entrance = {{ at = [19, 99], facing = "south" }}
[layout]
origin = [-20.0, 0.0, -50.0]
[[layout.layer]]
map = '''
{map}'''
[layout.legend.'.']
blocks = [{{ y0 = -0.5, y1 = 0, color = "#8d939c" }}]
[layout.legend.'~']
blocks = [{{ y0 = -3.5, y1 = -3, color = "#8d939c" }}]
zone = {{ kind = "water", y0 = -3.0, y1 = 0.0 }}
[layout.legend.'#']
blocks = [{{ y0 = -3.5, y1 = 2, color = "#b9c3cf" }}]
"##
    );
    let mut sim = Sim::empty(1);
    pav_core::scenes::build_standalone_room(&mut sim, "yard", RoomDef::parse(&src).expect("room parses"));
    sim.state.scene = "yard".into();
    sim.run(10, &InputFrame::default());
    sim
}

fn car(sim: &mut Sim, at: Vec3, yaw: f32, def: VehicleDef) -> EntityId {
    let id = sim.spawn_vehicle("car", def, at, glam::Quat::from_rotation_y(yaw), None);
    sim.run(30, &InputFrame::default());
    id
}

/// Over a hill of 15 degrees, up and down again: the body lies as the ground does, keeps its speed, and is never
/// thrown over; left on the slope it stays where it is.
#[test]
fn a_car_takes_a_hill() {
    // Two slabs leaning together: 15 m up, 15 m down, along z.
    let (lean, half) = (15.0f32, 8.0f32);
    let (up, along) = (lean.to_radians().sin() * half, lean.to_radians().cos() * half);
    let mut sim = yard(false);
    for (z, pitch) in [(along, 1.0f32), (-along, -1.0)] {
        use pav_core::entity::{BodyKind, Spawn};
        use pav_core::shape::{Shape, Visual};
        let shape = Shape::Box { half: Vec3::new(6.0, 0.25, half) };
        let rot = glam::Quat::from_rotation_x(pitch * lean.to_radians());
        let at = Vec3::new(0.0, up, z) - rot * Vec3::Y * 0.25;
        sim.spawn(
            Spawn::new("slope", at).visual(Visual::new(shape, pav_core::color::Color::WHITE)).body(BodyKind::Fixed).rot(rot),
        );
    }
    let id = car(&mut sim, Vec3::new(0.0, 0.0, 30.0), std::f32::consts::PI, VehicleDef::default());
    let (mut top, mut steep, mut slow) = (0.0f32, 0.0f32, f32::MAX);
    let mut parked = None;
    for t in 0..600 {
        sim.drive(id, Controls { throttle: 0.7, ..Default::default() });
        sim.run(1, &InputFrame::default());
        let e = sim.state.entities.get(id).unwrap();
        top = top.max(e.pos.y);
        let up = e.rot * Vec3::Y;
        steep = steep.max(up.angle_between(Vec3::Y).to_degrees());
        assert!(up.y > 0.8, "it stands on its wheels at tick {t}: {up}");
        if (-10.0..12.0).contains(&e.pos.z) {
            slow = slow.min(e.vehicle.as_ref().unwrap().speed);
        }
        if e.pos.z < 8.0 && parked.is_none() {
            parked = Some(sim.state.clone());
        }
        if e.pos.z < -25.0 {
            break;
        }
    }
    assert!(top > up * 2.0 + 0.3, "over the top: {top}");
    assert!((10.0..25.0).contains(&steep), "it lay as the slope does: {steep}");
    assert!(slow > 5.0, "the hill did not stop it: {slow}");
    assert!(sim.state.entities.get(id).unwrap().pos.z < -25.0, "down the other side");
    // Halfway up, nobody at the wheel.
    sim.state = parked.unwrap();
    sim.run(120, &InputFrame::default());
    let at = sim.state.entities.get(id).unwrap().pos;
    sim.run(180, &InputFrame::default());
    let then = sim.state.entities.get(id).unwrap().pos;
    assert!(then.distance(at) < 0.3, "parked on the slope: {at} -> {then}");
}

/// A boat floats, takes its crew across the water, and stays put aground. Whoever sits in the
/// open is seen there, sitting.
#[test]
fn a_boat_carries_two_over_water() {
    let mut sim = yard(true);
    let def = VehicleDef::preset(VehicleKind::Boat);
    let id = sim.spawn_vehicle(
        "boat",
        def.clone(),
        Vec3::new(0.0, 0.0, -8.0),
        glam::Quat::from_rotation_y(std::f32::consts::PI),
        None,
    );
    let (me, mate) = (sim.state.player.unwrap(), sim.spawn_character("mate", Vec3::new(3.0, 0.1, 6.0)));
    sim.run(60, &InputFrame::default());
    sim.set_position(me, Vec3::new(1.5, 0.2, -8.0));
    sim.run(2, &InputFrame::default());
    sim.run(1, &press(buttons::INTERACT));
    sim.enter_vehicle(mate, id);
    let boat = |sim: &Sim| sim.state.entities.get(id).unwrap().clone();
    let v = boat(&sim).vehicle.unwrap();
    assert_eq!((v.seat_of(me), v.seat_of(mate), v.free_seat()), (Some(0), Some(1), None));
    sim.run(180, &hold(Vec2::new(0.0, -1.0), 0));
    let e = boat(&sim);
    assert!(e.pos.y.abs() < 0.5, "it floats: {}", e.pos);
    assert!(e.pos.z < -20.0 && e.vehicle.as_ref().unwrap().speed > 7.0, "under way: {} at {}", e.pos, e.vehicle.unwrap().speed);
    let f = sim.frame();
    for (who, seat) in [(me, def.seats[0]), (mate, def.seats[1])] {
        let seen = f.objects.iter().find(|o| o.id == who).and_then(|o| o.puppet.as_ref().map(|p| (o.pos, p.lean)));
        let (at, lean) = seen.expect("the crew is seen");
        assert!(lean.is_some() && at.distance(boat(&sim).pos + boat(&sim).rot * seat) < 0.6, "in their seat");
    }
    // It turns toward the stick, and out of it there is water on one side.
    sim.run(90, &hold(Vec2::new(1.0, 0.0), 0));
    assert!(sim.state.physics.bodies[boat(&sim).body.unwrap()].linvel().x > 4.0, "heading east");
    sim.run(1, &press(buttons::INTERACT));
    assert!(boat(&sim).vehicle.unwrap().driver.is_none() && sim.player().unwrap().character.as_ref().unwrap().riding.is_none());
    // Ashore it goes nowhere.
    sim.place_vehicle(id, Vec3::new(0.0, 0.0, 20.0), 0.0);
    let at = boat(&sim).pos;
    for _ in 0..120 {
        sim.drive(id, Controls { throttle: 1.0, ..Default::default() });
        sim.run(1, &InputFrame::default());
    }
    assert!(boat(&sim).pos.distance(at) < 0.5, "aground: {at} -> {}", boat(&sim).pos);
}

/// A rival finds its own way round a set of posts, and out of a corner it was set down in.
#[test]
fn a_rival_drives_its_route() {
    let mut sim = yard(false);
    // Nose against the north wall.
    let id =
        car(&mut sim, Vec3::new(15.0, 0.0, -46.0), std::f32::consts::PI, VehicleDef { max_speed: 16.0, ..Default::default() });
    let posts =
        [Vec3::new(0.0, 0.0, -20.0), Vec3::new(-14.0, 0.0, 10.0), Vec3::new(10.0, 0.0, 35.0), Vec3::new(14.0, 0.0, -10.0)];
    let mut next = 0;
    for _ in 0..60 * 30 {
        sim.drive_to(id, posts[next], 0.9);
        sim.run(1, &InputFrame::default());
        let at = sim.state.entities.get(id).unwrap().pos;
        if Vec2::new(at.x - posts[next].x, at.z - posts[next].z).length() < 3.5 {
            next += 1;
            if next == posts.len() {
                return;
            }
        }
    }
    panic!("reached {next} of {} posts: {}", posts.len(), sim.state.entities.get(id).unwrap().pos);
}

/// Whoever gets in and looks round first can still drive off: a car that stands is asleep to the
/// physics by then.
#[test]
fn a_car_that_stood_a_while_starts() {
    for name in ["car", "heli"] {
        let mut sim = room();
        get_in(&mut sim, name);
        sim.run(300, &InputFrame::default());
        sim.run(60, &hold(Vec2::new(0.0, 1.0), 0));
        assert!(speed(&sim, name) > 2.0, "the {name} is under way: {}", speed(&sim, name));
    }
}

/// With the stick alone, as a game's bot plays, a vehicle gets to a point near or far on any side of
/// it, those inside its turning circle too.
#[test]
fn the_stick_to_a_point_gets_there() {
    for kind in [VehicleKind::Car, VehicleKind::Boat, VehicleKind::Helicopter] {
        let mut sim = yard(kind == VehicleKind::Boat);
        let start = Vec3::new(0.0, 0.0, -25.0);
        let id = sim.spawn_vehicle("it", VehicleDef::preset(kind), start, glam::Quat::IDENTITY, None);
        sim.enter_vehicle(sim.state.player.unwrap(), id);
        sim.run(60, &InputFrame::default());
        let (from, mut slowest) = (sim.state.clone(), 0);
        for k in 0..8 {
            for far in [4.0, 9.0, 16.0] {
                sim.state = from.clone();
                let way = Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_4) * far;
                let point = start + Vec3::new(way.x, 0.0, way.y);
                let there = |sim: &Sim| {
                    let at = sim.state.entities.get(id).unwrap().pos;
                    Vec2::new(at.x - point.x, at.z - point.z).length() < 1.6
                };
                let ticks = (0..60 * 20).take_while(|_| {
                    let stick = sim.stick_to(id, point);
                    sim.run(1, &hold(stick, 0));
                    !there(&sim)
                });
                slowest = slowest.max(ticks.count());
                assert!(slowest < 60 * 9, "{kind:?}: {way} not reached: {}", sim.state.entities.get(id).unwrap().pos);
            }
        }
    }
}

/// Someone who leaves the world leaves their seat to the next.
#[test]
fn a_seat_is_free_again_when_its_rider_is_gone() {
    let mut sim = yard(false);
    let id = car(&mut sim, Vec3::new(0.0, 0.0, 10.0), 0.0, VehicleDef::default());
    let guest = sim.spawn_character("guest", Vec3::new(2.0, 0.1, 10.0));
    sim.enter_vehicle(guest, id);
    assert!(sim.state.entities.get(id).unwrap().vehicle.as_ref().unwrap().free_seat().is_none());
    sim.despawn(guest);
    sim.run(2, &InputFrame::default());
    get_in(&mut sim, "car");
}

/// A route is plain data: a ferry goes round it while nobody is at the wheel. And a vehicle weighs what it says.
#[test]
fn a_ferry_goes_its_round() {
    let mut sim = yard(true);
    let round =
        [Vec3::new(-12.0, 0.0, -10.0), Vec3::new(-12.0, 0.0, -40.0), Vec3::new(12.0, 0.0, -40.0), Vec3::new(12.0, 0.0, -10.0)];
    let def = VehicleDef { route: round.to_vec(), mass: 777.0, ..VehicleDef::preset(VehicleKind::Boat) };
    let id = sim.spawn_vehicle("ferry", def, Vec3::new(0.0, 0.0, -10.0), glam::Quat::IDENTITY, None);
    sim.run(1, &InputFrame::default());
    assert!((sim.state.physics.bodies[sim.state.entities.get(id).unwrap().body.unwrap()].mass() - 777.0).abs() < 1.0);
    let mut seen = [false; 4];
    for _ in 0..60 * 40 {
        sim.run(1, &InputFrame::default());
        let at = sim.state.entities.get(id).unwrap().pos;
        for (p, s) in round.iter().zip(&mut seen) {
            *s |= Vec2::new(at.x - p.x, at.z - p.z).length() < 4.0;
        }
    }
    assert_eq!(seen, [true; 4], "it called at every point");
    // Someone takes the wheel: it is theirs.
    let me = sim.state.player.unwrap();
    sim.enter_vehicle(me, id);
    sim.run(120, &InputFrame::default());
    assert!(sim.state.entities.get(id).unwrap().vehicle.as_ref().unwrap().speed.abs() < 4.0, "it waits for its driver");
}

/// A room that sleeps and wakes (its player went elsewhere) gives back the same car: its weight, its wheels.
#[test]
fn a_car_wakes_as_it_fell_asleep() {
    let mut sim = yard(false);
    let id = car(&mut sim, Vec3::new(0.0, 0.0, 10.0), 0.0, VehicleDef { mass: 555.0, ..Default::default() });
    let mass = |sim: &Sim| sim.state.physics.bodies[sim.state.entities.get(id).unwrap().body.unwrap()].mass();
    sim.add_set("shed", RoomDef::parse(include_str!("vehicle_room.toml")).unwrap());
    // (Its player drives it through the door: they get out, and it stays.)
    let me = sim.state.player.unwrap();
    sim.enter_vehicle(me, id);
    let parked = sim.state.entities.get(id).unwrap().pos;
    assert!(sim.enter_set("shed", ""));
    sim.run(30, &InputFrame::default());
    assert!(sim.state.entities.get(id).is_none(), "asleep with its yard");
    assert_eq!(sim.player().unwrap().character.as_ref().unwrap().riding, None);
    assert!(sim.enter_set("yard", ""));
    sim.run(30, &InputFrame::default());
    let now = sim.state.entities.get(id).unwrap().pos;
    assert!(now.distance(parked) < 0.3, "where it was left: {parked} -> {now}");
    assert!((mass(&sim) - 555.0).abs() < 1.0, "{} kg", mass(&sim));
    let at = sim.state.entities.get(id).unwrap().pos;
    for _ in 0..90 {
        sim.drive(id, Controls { throttle: 1.0, ..Default::default() });
        sim.run(1, &InputFrame::default());
    }
    assert!(sim.state.entities.get(id).unwrap().pos.distance(at) > 4.0, "and it drives");
}

/// Whoever is put elsewhere is there, also out of the seat they were in.
#[test]
fn a_rider_put_elsewhere_gets_out() {
    let mut sim = room();
    let id = sim.state.player.unwrap();
    let vid = get_in(&mut sim, "car");
    let there = sim.state.entities.get(vid).unwrap().pos + Vec3::new(0.0, 0.5, 9.0);
    sim.set_position(id, there);
    sim.run(5, &InputFrame::default());
    let rides = |sim: &Sim| sim.player().unwrap().character.as_ref().unwrap().riding;
    assert!(rides(&sim).is_none() && sim.feet(id).unwrap().distance(there) < 1.0);
    assert!(sim.state.entities.get(vid).unwrap().vehicle.as_ref().unwrap().driver.is_none(), "the seat is free");
    // And so it is when that is done again.
    let (tick, hash) = (sim.state.tick, sim.state_hash());
    assert!(sim.rewind_to(tick) && sim.state_hash() == hash);
}
