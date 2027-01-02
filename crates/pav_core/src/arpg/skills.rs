//! Skills in action: starting a cast (cost, cooldown, speed), steering the ones that move you
//! (leap, dash, charge), landing hits when the swing connects, projectiles and ground effects.
//! Hero skills and monster attacks run through the same code.

use glam::Vec3;
use serde::{Deserialize, Serialize};

use super::combat::*;
use super::data::{Behavior, SkillDef, data};
use super::{Game, TeleShape, Telegraph, feet_of, flat};
use crate::entity::EntityId;
use crate::frame::SimEvent;
use crate::sim::Sim;

/// Seconds a dash or charge takes once it fires.
const DASH_TIME: f32 = 0.18;
const CHARGE_SPEED: f32 = 14.0;
/// From the first sign of a monster's blow to the blow (s), at least, when it has the skill from the heroes: it is as quick
/// as they like it in their hands, and quicker than anybody can see and step aside. The heavier it is, the longer. (A monster's
/// own skills, `telegraph`, have the time that suits them.)
fn warning(s: &SkillDef) -> f32 {
    (0.35 + 0.22 * s.effect).clamp(0.5, 1.0)
}

fn yaw_dir(y: f32) -> Vec3 {
    Vec3::new(y.sin(), 0.0, y.cos())
}

/// What a tweak changes about a skill.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TweakField {
    /// Percent more damage.
    Damage,
    /// More projectiles, drops, wave segments (+n).
    Count,
    /// Percent larger area (and explosions).
    Radius,
    /// Percent shorter cooldown; percent cheaper.
    Cooldown,
    Cost,
    /// Projectiles pierce / chain to +n more enemies.
    Pierce,
    Chain,
    /// Percentage points more ailment chance.
    Ailment,
    /// Percent longer duration (fields, buffs, channels).
    Duration,
    /// Percent faster to use.
    Speed,
    /// Percent more range.
    Range,
    /// More knockback (+n).
    Knockback,
    /// Becomes this element (1 fire, 2 cold, 3 lightning, 4 poison).
    Element,
}

impl TweakField {
    pub const ALL: [TweakField; 13] = [
        TweakField::Damage,
        TweakField::Count,
        TweakField::Radius,
        TweakField::Cooldown,
        TweakField::Cost,
        TweakField::Pierce,
        TweakField::Chain,
        TweakField::Ailment,
        TweakField::Duration,
        TweakField::Speed,
        TweakField::Range,
        TweakField::Knockback,
        TweakField::Element,
    ];
    pub fn key(self) -> &'static str {
        [
            "damage",
            "count",
            "radius",
            "cooldown",
            "cost",
            "pierce",
            "chain",
            "ailment",
            "duration",
            "speed",
            "range",
            "knockback",
            "element",
        ][self as usize]
    }
    pub fn from_key(k: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|f| f.key() == k)
    }
}

/// A change to one skill (passive tree nodes, item affixes, monster affixes).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tweak {
    pub skill: String,
    pub field: TweakField,
    pub value: f32,
}

impl Tweak {
    /// How it reads ("Fireball: +1 projectile").
    pub fn describe(&self, skill_name: &str) -> String {
        let v = self.value;
        // The `tweak.<field>` line; `count` (the value) picks the plural for counted things.
        let n = if (v - v.round()).abs() < 0.05 {
            crate::lines::Arg::Int(v.round() as i64)
        } else {
            crate::lines::Arg::Num(((v as f64) * 10.0).round() / 10.0)
        };
        let id = match self.field {
            TweakField::Damage => "tweak.damage",
            TweakField::Count => "tweak.count",
            TweakField::Radius => "tweak.radius",
            TweakField::Cooldown => "tweak.cooldown",
            TweakField::Cost => "tweak.cost",
            TweakField::Pierce => "tweak.pierce",
            TweakField::Chain => "tweak.chain",
            TweakField::Ailment => "tweak.ailment",
            TweakField::Duration => "tweak.duration",
            TweakField::Speed => "tweak.speed",
            TweakField::Range => "tweak.range",
            TweakField::Knockback => "tweak.knockback",
            TweakField::Element => {
                let e = super::lines::element_name(super::data::Element::ALL[(v.max(0.0) as usize).min(4)]);
                return crate::t!("tweak.element", skill = skill_name, element = e);
            }
        };
        crate::t!(id, skill = skill_name, value = n.clone(), count = n)
    }
}

/// A skill as this actor uses it: the data plus the actor's tweaks for it.
pub fn tuned(def: &SkillDef, tweaks: &[Tweak]) -> SkillDef {
    let mut d = def.clone();
    for t in tweaks.iter().filter(|t| t.skill == def.key || t.skill == "*") {
        let v = t.value;
        let pct = 1.0 + v / 100.0;
        match t.field {
            TweakField::Damage => {
                d.effect *= pct;
                d.base = [d.base[0] * pct, d.base[1] * pct];
            }
            TweakField::Count => d.count = (d.count as f32 + v).max(1.0) as u32,
            TweakField::Radius => {
                d.radius *= pct;
                d.explode *= pct;
                d.scatter *= pct.sqrt();
                // (What a swing covers is its arc.)
                d.angle = (d.angle * pct).min(360.0);
            }
            TweakField::Cooldown => d.cooldown *= (1.0 - v / 100.0).max(0.0),
            TweakField::Cost => d.cost *= (1.0 - v / 100.0).max(0.0),
            TweakField::Pierce => d.pierce += v.max(0.0) as u32,
            TweakField::Chain => d.chain += v.max(0.0) as u32,
            TweakField::Ailment => d.ailment += v / 100.0,
            TweakField::Duration => d.duration *= pct,
            TweakField::Speed => d.time /= pct.max(0.1),
            TweakField::Range => d.range *= pct,
            TweakField::Knockback => d.knockback += v,
            TweakField::Element => {
                d.element = super::data::Element::ALL[(v.max(0.0) as usize).min(4)];
                d.color = "#ffffff".into();
            }
        }
    }
    d
}

/// Skill `id` as actor `a` uses it.
pub fn skill_of(a: &Actor, id: u16) -> SkillDef {
    let d = data();
    tuned(d.skill(id), &a.tweaks)
}

/// A skill with the size it has for who uses it: a blow reaches as far as a hero's `weapon` lets it, or a monster's own
/// size, and what covers ground grows with their area of effect. What is hit, what is warned of and how far it is
/// said to reach all go by this.
pub fn sized(a: &Actor, weapon: Option<f32>, def: &SkillDef) -> SkillDef {
    let grows = a.sheet.area.max(0.1).sqrt();
    let mut s = def.clone();
    match s.behavior {
        Behavior::Melee => s.range *= grows * weapon.unwrap_or(a.radius / 0.42 * 0.5 + 0.5),
        // (A missile is as large for everybody, its burst isn't.)
        Behavior::Projectile => s.explode *= grows,
        Behavior::Dash | Behavior::Charge | Behavior::Blink | Behavior::Call => {}
        Behavior::Rain => (s.radius, s.scatter) = (s.radius * grows, s.scatter.max(0.5) * grows),
        _ => s.radius *= grows,
    }
    s
}

/// How far from its user a skill hits (add the target's radius), of one that is `sized`: bots and auto-targeting use
/// it to tell whether a foe is in range.
pub fn reach(s: &SkillDef) -> f32 {
    match s.behavior {
        Behavior::Projectile => s.range * 0.7,
        Behavior::Nova | Behavior::Channel | Behavior::Buff => s.radius,
        Behavior::Wave => 1.2 + s.count as f32 * s.radius * 1.2,
        _ => s.range,
    }
}

/// Skills cast at a spot on the ground (up to their range) rather than in a direction.
pub fn ground_target(s: &SkillDef) -> bool {
    matches!(s.behavior, Behavior::Leap | Behavior::Blink | Behavior::Meteor | Behavior::Field | Behavior::Rain)
}

/// What a skill costs `a` to begin. (A channelled one pays as it goes: the first pulse up front.)
pub fn cost_of(a: &Actor, def: &SkillDef) -> f32 {
    def.cost * a.sheet.mana_cost * if def.behavior == Behavior::Channel { def.interval.max(0.05) } else { 1.0 }
}

/// Whether an actor could begin `skill` now, were it not busy: it is off cooldown, and there is the mana
/// for it (a hero is told when there isn't).
pub fn ready(g: &mut Game, sim: &Sim, id: EntityId, skill: u16) -> bool {
    let Some(a) = g.actors.get(&id).filter(|a| !a.dead && a.cooldown(skill) <= 0.0) else { return false };
    let can = a.can_pay(cost_of(a, &skill_of(a, skill)));
    if !can && let Some((feet, _)) = feet_of(sim, id) {
        no_means(g, id, feet);
    }
    can
}

/// Tells a hero that there is no mana for a skill (with Blood Magic, no life).
fn no_means(g: &mut Game, id: EntityId, feet: Vec3) {
    let now = g.time;
    if let Some(a) = g.actors.get_mut(&id).filter(|a| Some(id) == g.hero_id && now - a.warned >= 1.0) {
        a.warned = now;
        let blood = a.has_power(super::powers::PowerKind::BloodMagic);
        g.float_text(feet + Vec3::Y * 2.2, if blood { crate::t!("float.no_life") } else { crate::t!("float.no_mana") });
    }
}

/// Whether the skill under way ends now for the one that waits: a channel at once, and the main attack
/// (whatever is on the first button, which mostly repeats by itself) as soon as it has struck.
fn gives_way(a: &Actor) -> bool {
    let (Some(c), Some((next, ..))) = (&a.cast, &a.queued) else { return false };
    let behavior = data().skill(c.skill).behavior;
    let moves = matches!(behavior, Behavior::Dash | Behavior::Charge | Behavior::Leap);
    *next != c.skill && c.fired && !moves && (c.button == crate::input::buttons::PRIMARY || behavior == Behavior::Channel)
}

/// Starts `skill` toward `target` if the actor can (alive, off cooldown, enough mana).
pub fn try_cast(g: &mut Game, sim: &mut Sim, id: EntityId, skill: u16, target: Vec3) -> bool {
    let Some(def) = g.actors.get(&id).map(|a| skill_of(a, skill)) else { return false };
    let def = &def;
    let Some((feet, _)) = feet_of(sim, id) else { return false };
    let facing = sim.state.entities.get(id).and_then(|e| e.character.as_ref()).map(|c| c.facing).unwrap_or(0.0);
    let enemy_speed = g.difficulty(&sim.config).enemy_speed;
    let weapon_aps = g.profile(id).map(|h| h.weapon.aps);
    let is_hero = weapon_aps.is_some();
    let Some(a) = g.actors.get_mut(&id) else { return false };
    if a.dead || a.frozen() || a.cooldown(skill) > 0.0 {
        return false;
    }
    if !a.pay(cost_of(a, def)) {
        no_means(g, id, feet);
        return false;
    }
    if def.cooldown > 0.0 {
        a.set_cooldown(skill, def.cooldown / a.sheet.cooldown.max(0.1));
    }
    let speed = if def.is_attack() { a.sheet.attack_speed * weapon_aps.map_or(1.0, |aps| aps / 1.4) } else { a.sheet.cast_speed }
        * if a.team == Team::Monster { enemy_speed } else { 1.0 };
    let mut dur = def.time / speed.max(0.1);
    let mut hit_at = dur * def.hit;
    if a.team == Team::Monster && !def.telegraph {
        let wait = (warning(def) / speed.max(0.1) - hit_at).max(0.0);
        (dur, hit_at) = (dur + wait, hit_at + wait);
    }
    if def.behavior == Behavior::Channel {
        // Until the button is let go (the hero) or for its duration (monsters).
        dur = if is_hero { 1.0e6 } else { def.duration.max(def.time) };
    }
    let combo = if def.combo > 1 && a.combo_timer > 0.0 { (a.combo + 1) % def.combo } else { 0 };
    a.combo = combo;
    a.combo_timer = 0.6;
    let mut to = flat(target - feet);
    if to.length() < 0.1 {
        to = yaw_dir(facing);
    }
    let dir = to.normalize();
    let mut target = Vec3::new(target.x, feet.y, target.z);
    if matches!(def.behavior, Behavior::Leap | Behavior::Blink | Behavior::Meteor | Behavior::Field | Behavior::Rain)
        && to.length() > def.range
    {
        target = feet + dir * def.range;
    }
    a.cast = Some(Cast {
        skill,
        t: 0.0,
        dur,
        hit_at,
        dir,
        target,
        origin: feet,
        fired: false,
        combo,
        side: if combo % 2 == 0 { 1.0 } else { -1.0 },
        hits: Vec::new(),
        pulses: 0,
        next: 0.0,
        button: 0,
    });
    true
}

/// Moves actors whose skill carries them (each tick before characters move).
pub fn steer_cast(g: &mut Game, sim: &mut Sim, id: EntityId) {
    let Some(a) = g.actors.get(&id) else { return };
    let Some(c) = &a.cast else { return };
    let def = &skill_of(a, c.skill);
    let Some(ch) = sim.state.entities.get_mut(id).and_then(|e| e.character.as_mut()) else { return };
    match def.behavior {
        Behavior::Leap => {
            let start = c.dur * 0.15;
            if c.t >= start && c.t < c.hit_at {
                let left = (c.hit_at - c.t).max(1e-3);
                let from = ch.anim.facing; // keep facing the landing point
                let _ = from;
                let span = c.hit_at - start;
                ch.dash_vel = (c.target - c.origin) / span.max(1e-3);
                ch.dash_time = left;
                ch.dash_roll = false;
            }
        }
        Behavior::Dash | Behavior::Charge if c.fired => {
            let len = if def.behavior == Behavior::Dash { DASH_TIME } else { def.range / CHARGE_SPEED };
            if c.t < c.hit_at + len {
                let speed = if def.behavior == Behavior::Dash { def.range / DASH_TIME } else { CHARGE_SPEED };
                ch.dash_vel = c.dir * speed;
                ch.dash_time = (c.hit_at + len - c.t).max(1e-3);
                ch.dash_roll = false;
            }
        }
        _ => {}
    }
}

/// Advances an actor's cast; lands its hit at the right moment and starts the buffered one.
pub fn advance_cast(g: &mut Game, sim: &mut Sim, id: EntityId, dt: f32, events: &mut Vec<SimEvent>) {
    let Some(a) = g.actors.get_mut(&id) else { return };
    if a.dead {
        return;
    }
    if a.frozen() {
        return;
    }
    let Some(skill) = a.cast.as_ref().map(|c| c.skill) else { return };
    let def = skill_of(a, skill);
    if gives_way(a) {
        a.cast = None;
        cast_queued(g, sim, id);
        return;
    }
    let Some(c) = &mut a.cast else { return };
    c.t += dt;
    if def.behavior == Behavior::Channel {
        channel(g, sim, id, &def, events);
        return;
    }
    let fire = !c.fired && c.t >= c.hit_at;
    if fire {
        c.fired = true;
    }
    let (t, dur, hit_at) = (c.t, c.dur, c.hit_at);
    if fire {
        fire_skill(g, sim, id, &def, events);
    }
    // Dashes and charges cut through whatever they pass.
    if matches!(def.behavior, Behavior::Dash | Behavior::Charge) && t >= hit_at {
        let len = if def.behavior == Behavior::Dash { DASH_TIME } else { def.range / CHARGE_SPEED };
        if t <= hit_at + len + 0.02 {
            sweep_hits(g, sim, id, &def, events);
            if def.behavior == Behavior::Dash && Some(id) == g.hero_id {
                if let Some(a) = g.actors.get_mut(&id) {
                    a.iframes = a.iframes.max(0.05);
                }
            }
        }
    }
    let Some(a) = g.actors.get_mut(&id) else { return };
    if t >= dur {
        a.cast = None;
        cast_queued(g, sim, id);
    }
}

/// Starts the skill that waited for this one to end, if any. (With its button: a channel lasts while that
/// is held.)
pub(crate) fn cast_queued(g: &mut Game, sim: &mut Sim, id: EntityId) {
    let Some((skill, target, button)) = g.actors.get_mut(&id).and_then(|a| a.queued.take()) else { return };
    if try_cast(g, sim, id, skill, target)
        && let Some(c) = g.actors.get_mut(&id).and_then(|a| a.cast.as_mut())
    {
        c.button = button;
    }
}

/// Advances a cast that nobody feels: its clock, its queue and its swing through the air, but no hit lands
/// and nothing is thrown (a hero played ahead of the world: `ahead`).
pub(crate) fn advance_unfelt(g: &mut Game, sim: &mut Sim, id: EntityId, dt: f32, events: &mut Vec<SimEvent>) {
    let Some(a) = g.actors.get_mut(&id).filter(|a| !a.dead && !a.frozen()) else { return };
    let over = gives_way(a);
    let Some(skill) = a.cast.as_ref().map(|c| c.skill) else { return };
    let def = skill_of(a, skill);
    let Some(c) = &mut a.cast else { return };
    c.t += dt;
    let (strikes, done) = (!c.fired && c.t >= c.hit_at, c.t >= c.dur);
    let feet = feet_of(sim, id).map_or(Vec3::ZERO, |f| f.0);
    if def.behavior == Behavior::Channel {
        if pulses(g, id, &def) {
            events.push(SimEvent::Swing { pos: feet, heavy: false });
        }
    } else if strikes {
        c.fired = true;
        events.extend(swing(&def, c.combo, feet));
    }
    if over || done {
        g.actors.get_mut(&id).unwrap().cast = None;
        cast_queued(g, sim, id);
    }
}

/// What a skill sounds like going through the air, as it strikes.
fn swing(def: &SkillDef, combo: u32, feet: Vec3) -> Option<SimEvent> {
    let heavy = match def.behavior {
        Behavior::Melee => def.knockback >= 2.5 || last_swing(def, combo),
        Behavior::Dash | Behavior::Charge => def.behavior == Behavior::Charge,
        _ => return None,
    };
    Some(SimEvent::Swing { pos: feet, heavy })
}

/// The last swing of a combo reaches wider and hits harder.
fn last_swing(def: &SkillDef, combo: u32) -> bool {
    def.combo > 1 && combo + 1 == def.combo
}

/// Rolls a hit's damage for an attacker using a skill (`mult`: combo and other bonuses).
pub fn roll_damage(g: &Game, sim: &mut Sim, id: EntityId, def: &SkillDef, mult: f32) -> Damage {
    let d = data();
    let skill = d.skill_id(&def.key).unwrap_or(0);
    let Some(a) = g.actors.get(&id) else { return Damage::default() };
    let rng = &mut sim.state.rng;
    let sheet = &a.sheet;
    let hero = g.profile(id);
    let mut amt = [0.0f32; 5];
    let crit_base;
    let el = def.element.index();
    if def.is_attack() {
        if let Some(h) = hero {
            let w = &h.weapon;
            amt[0] = rng.range(w.phys[0], w.phys[1]);
            crit_base = w.crit;
            use super::stats::Stat::*;
            for (i, s) in [(0, AddedPhys), (1, AddedFire), (2, AddedCold), (3, AddedLightning), (4, AddedPoison)] {
                let v = sheet.mods.get(s);
                if v > 0.0 {
                    amt[i] += v * rng.range(0.6, 1.4);
                }
            }
            if el != 0 {
                // Elemental attack skills convert the physical part.
                amt[el] += amt[0];
                amt[0] = 0.0;
            }
            // A level more of the skill does to a blow what it does to a spell.
            let own = h.level as f32;
            let learnt = h.skill_level(sheet, false, def.has("melee"));
            let more = super::combat::spell_scale(learnt) / super::combat::spell_scale(own);
            amt.iter_mut().for_each(|x| *x *= more);
        } else {
            amt[el] = a.base_damage * rng.range(0.85, 1.15);
            crit_base = 5.0;
        }
        for x in &mut amt {
            *x *= def.effect;
        }
    } else {
        let v = if let Some(h) = hero {
            let lvl = h.skill_level(sheet, true, false);
            rng.range(def.base[0], def.base[1].max(def.base[0])) * super::combat::spell_scale(lvl)
                + sheet.mods.get(super::stats::Stat::AddedSpell) * rng.range(0.6, 1.4)
        } else {
            a.base_damage * def.effect * rng.range(0.85, 1.15)
        };
        amt[el] = v;
        crit_base = 6.0;
    }
    // Avatar keystones: everything becomes one element.
    let mut el = el;
    if let Some(p) = a.power(super::powers::PowerKind::Convert) {
        let to = (p.a.max(0.0) as usize).min(4);
        let total: f32 = amt.iter().sum();
        amt = [0.0; 5];
        amt[to] = total;
        el = to;
    }
    let tags = def.tag_refs();
    for (i, x) in amt.iter_mut().enumerate() {
        *x *= sheet.damage_mult(&tags, i) * mult;
    }
    let diff = g.difficulty(&sim.config);
    let k = if a.team == Team::Hero { diff.player_damage } else { diff.enemy_damage };
    for x in &mut amt {
        *x *= k;
    }
    let crit = rng.f32() * 100.0 < crit_base * sheet.crit_inc + sheet.crit_flat;
    if crit {
        for x in &mut amt {
            *x *= sheet.crit_multi;
        }
    }
    let mut ailment = sheet.ailment;
    ailment[el] += def.ailment;
    Damage {
        amount: amt,
        crit,
        ailment,
        ailment_mult: sheet.ailment_inc,
        knockback: def.knockback,
        source: Some(id),
        skill,
        attack: def.is_attack(),
        melee: def.has("melee"),
    }
}

/// Hostile, living actors that `pred(feet, radius)` accepts.
fn targets(g: &Game, sim: &Sim, team: Team, pred: impl Fn(Vec3, f32) -> bool) -> Vec<(EntityId, Vec3)> {
    g.actors
        .iter()
        .filter(|(_, a)| a.within_reach() && team.hostile(a.team))
        .filter_map(|(id, a)| {
            let (feet, _) = feet_of(sim, *id)?;
            pred(feet, a.radius).then_some((*id, feet))
        })
        .collect()
}

/// Damages everything hostile in a circle (each target rolls its own damage).
pub fn circle_hit(
    g: &mut Game,
    sim: &mut Sim,
    id: EntityId,
    def: &SkillDef,
    center: Vec3,
    radius: f32,
    mult: f32,
    events: &mut Vec<SimEvent>,
) -> usize {
    let Some(team) = g.actors.get(&id).map(|a| a.team) else { return 0 };
    let hit = targets(g, sim, team, |f, r| flat(f - center).length() <= radius + r && (f.y - center.y).abs() < 3.0);
    for (t, _) in &hit {
        let dmg = roll_damage(g, sim, id, def, mult);
        g.hit(sim, *t, &dmg, center, events);
    }
    hit.len()
}

fn fire_skill(g: &mut Game, sim: &mut Sim, id: EntityId, def: &SkillDef, events: &mut Vec<SimEvent>) {
    let Some(c) = g.actors.get(&id).and_then(|a| a.cast.clone()) else { return };
    fire_cast(g, sim, id, def, &c, 1.0, false, events);
}

/// Lands a skill's hit (or launches its projectiles) for a cast. `extra` scales the damage;
/// `echo` marks a repeat (echo strikes) so it doesn't echo again.
#[allow(clippy::too_many_arguments)]
pub(crate) fn fire_cast(
    g: &mut Game,
    sim: &mut Sim,
    id: EntityId,
    def: &SkillDef,
    c: &Cast,
    extra: f32,
    echo: bool,
    events: &mut Vec<SimEvent>,
) {
    let Some((feet, height)) = feet_of(sim, id) else { return };
    let Some(a) = g.actors.get(&id) else { return };
    let team = a.team;
    let sheet = a.sheet.clone();
    let weapon = g.profile(id).map(|h| h.weapon.reach);
    let is_hero = weapon.is_some();
    let size = sized(a, weapon, def);
    let area = sheet.area.max(0.1);
    let color = def.rgb();
    let el_color = def.element.color();
    let last = last_swing(def, c.combo);
    let mult = if last { 1.5 } else { 1.0 } * extra;
    let mut center = feet;
    match def.behavior {
        Behavior::Melee => {
            let range = size.range * if last { 1.25 } else { 1.0 };
            let half = (def.angle * if last { 1.2 } else { 1.0 }).to_radians() * 0.5;
            let dir = c.dir;
            center = feet + dir * range * 0.6;
            let hit = targets(g, sim, team, |f, r| {
                let to = flat(f - feet);
                let dist = to.length();
                dist <= range + r
                    && (dist < r + 0.3 || to.normalize_or_zero().dot(dir) >= half.cos())
                    && (f.y - feet.y).abs() < 2.5
            });
            for (t, _) in &hit {
                let mut dmg = roll_damage(g, sim, id, def, mult);
                if last {
                    dmg.knockback *= 1.8;
                }
                g.hit(sim, *t, &dmg, feet, events);
            }
            g.effects.push(Effect {
                kind: EffectKind::Ring,
                pos: feet + Vec3::Y * (height * 0.55),
                radius: range,
                t: 0.0,
                dur: 0.18,
                color,
                team,
                dmg: None,
                dir,
                angle: def.angle * if last { 1.2 } else { 1.0 },
            });
            events.extend(swing(def, c.combo, feet));
        }
        Behavior::Slam | Behavior::Leap => {
            center = if def.behavior == Behavior::Slam { feet + c.dir * def.range * 0.8 } else { feet };
            let r = size.radius;
            circle_hit(g, sim, id, def, center, r, mult, events);
            g.effects.push(Effect {
                kind: EffectKind::Ring,
                pos: center,
                radius: r,
                t: 0.0,
                dur: 0.45,
                color,
                team,
                dmg: None,
                dir: c.dir,
                angle: 360.0,
            });
            g.effects.push(Effect {
                kind: EffectKind::Burst,
                pos: center,
                radius: r,
                t: 0.0,
                dur: 0.3,
                color,
                team,
                dmg: None,
                dir: c.dir,
                angle: 0.0,
            });
            g.shake = (g.shake + def.shake * sim.config.difficulty.shake * if is_hero { 1.0 } else { 0.5 }).min(1.5);
            events.push(SimEvent::Slam { pos: center, radius: r });
        }
        Behavior::Nova => {
            let r = size.radius;
            circle_hit(g, sim, id, def, feet, r, mult, events);
            g.effects.push(Effect {
                kind: EffectKind::Ring,
                pos: feet,
                radius: r,
                t: 0.0,
                dur: 0.5,
                color: el_color,
                team,
                dmg: None,
                dir: c.dir,
                angle: 360.0,
            });
            g.shake = (g.shake + def.shake * sim.config.difficulty.shake).min(1.5);
            events.push(SimEvent::Spell { pos: feet, element: def.element as u8 });
        }
        Behavior::Projectile => {
            let n = def.count.max(1) + if is_hero { sheet.proj_count } else { 0 };
            let spread = def.spread.to_radians();
            let base_yaw = c.dir.x.atan2(c.dir.z);
            let from = feet + Vec3::Y * (height * 0.65) + c.dir * 0.5;
            let speed = def.speed * if is_hero { sheet.proj_speed } else { 1.0 };
            // (However many there are, one goes where it is aimed. Of an even number the odd one is now on this side, now on
            // that: two that flew to either side of the mark both missed it.)
            let odd = if n % 2 == 1 { 0.0 } else { [0.5, -0.5][(sim.state.tick / 16 % 2) as usize] };
            for i in 0..n {
                let off = (i as f32 - (n - 1) as f32 * 0.5 + odd) * spread;
                let dir = yaw_dir(base_yaw + off);
                let dmg = roll_damage(g, sim, id, def, mult);
                g.shots.push(Shot {
                    owner: id,
                    team,
                    skill: dmg.skill,
                    pos: from,
                    vel: dir * speed,
                    radius: def.radius.max(0.1),
                    life: def.range / speed.max(1.0),
                    dmg,
                    pierce: def.pierce + if is_hero { sheet.pierce } else { 0 },
                    chain: def.chain + if is_hero { sheet.chain } else { 0 },
                    explode: size.explode,
                    hit: Vec::new(),
                    color: if def.color == "#ffffff" { el_color } else { color },
                    orbit: None,
                });
            }
            events.push(SimEvent::Spell { pos: from, element: def.element as u8 });
            center = c.target;
        }
        Behavior::Dash | Behavior::Charge => {
            events.extend(swing(def, c.combo, feet));
        }
        // Channels pulse in `channel`.
        Behavior::Channel => {}
        Behavior::Wave => {
            let r = size.radius;
            let n = def.count.max(1);
            for i in 0..n {
                let at = feet + c.dir * (1.2 + i as f32 * r * STRETCH);
                let dmg = roll_damage(g, sim, id, def, mult);
                g.effects.push(Effect {
                    kind: EffectKind::Delayed,
                    pos: at,
                    radius: r,
                    t: 0.0,
                    dur: 0.03 + i as f32 * 0.055,
                    color,
                    team,
                    dmg: Some(dmg),
                    dir: c.dir,
                    angle: WAVE,
                });
            }
            center = feet + c.dir * (1.2 + n as f32 * r * 0.7);
            g.shake = (g.shake + def.shake * sim.config.difficulty.shake).min(1.5);
            events.push(SimEvent::Slam { pos: feet + c.dir * 1.2, radius: r });
        }
        Behavior::Buff => {
            let r = size.radius;
            let time = def.duration * sheet.duration;
            // The user and its allies near it. (Players against each other have none.)
            let alone = team == Team::Hero && sim.state.players.versus;
            let allies: Vec<EntityId> = g
                .actors
                .iter()
                .filter(|(oid, o)| !o.dead && o.team == team && (!alone || **oid == id))
                .filter_map(|(oid, _)| feet_of(sim, *oid).map(|f| (*oid, f.0)))
                .filter(|(_, f)| flat(*f - feet).length() <= r)
                .map(|x| x.0)
                .collect();
            for oid in allies {
                if let Some(o) = g.actors.get_mut(&oid) {
                    o.buffs.retain(|b| b.name != def.name);
                    o.buffs.push(Buff { kind: BuffKind::Fury, name: def.name.clone(), time, mods: def.buff_mods.clone() });
                }
                g.refresh_actor(sim, oid);
            }
            // Taunt and shove whatever is close.
            let foes = targets(g, sim, team, |f, rr| flat(f - feet).length() <= r + rr);
            for (t, _) in &foes {
                if let Some(b) = g.actors.get_mut(t).and_then(|a| a.brain.as_mut()) {
                    b.aggro = true;
                }
                if def.effect > 0.0 {
                    let dmg = roll_damage(g, sim, id, def, mult);
                    g.hit(sim, *t, &dmg, feet, events);
                }
            }
            g.effects.push(Effect {
                kind: EffectKind::Ring,
                pos: feet,
                radius: r,
                t: 0.0,
                dur: 0.6,
                color,
                team,
                dmg: None,
                dir: c.dir,
                angle: 360.0,
            });
            g.shake = (g.shake + def.shake * sim.config.difficulty.shake).min(1.5);
            events.push(SimEvent::Spell { pos: feet, element: 0 });
        }
        Behavior::Meteor => {
            let r = size.radius;
            let dmg = roll_damage(g, sim, id, def, mult);
            g.effects.push(Effect {
                kind: EffectKind::Meteor,
                pos: c.target,
                radius: r,
                t: 0.0,
                dur: def.delay.max(0.1),
                color: el_color,
                team,
                dmg: Some(dmg),
                dir: c.dir,
                angle: 360.0,
            });
            center = c.target;
            events.push(SimEvent::Spell { pos: feet, element: def.element as u8 });
        }
        Behavior::Field => {
            let r = size.radius;
            // Damage per pulse (four pulses a second).
            let dmg = roll_damage(g, sim, id, def, mult * 0.25);
            g.effects.push(Effect {
                kind: EffectKind::Field,
                pos: c.target,
                radius: r,
                t: 0.0,
                dur: def.duration.max(0.5) * sheet.duration,
                color: if def.color == "#ffffff" { el_color } else { color },
                team,
                dmg: Some(dmg),
                dir: c.dir,
                angle: 360.0,
            });
            center = c.target;
            events.push(SimEvent::Spell { pos: c.target, element: def.element as u8 });
        }
        Behavior::Rain => {
            let r = size.radius;
            let spread = size.scatter;
            for i in 0..def.count.max(1) {
                let rng = &mut sim.state.rng;
                let a = rng.range(0.0, std::f32::consts::TAU);
                let dist = spread * rng.f32().sqrt();
                let at = c.target + Vec3::new(a.cos(), 0.0, a.sin()) * dist;
                let delay = 0.25 + i as f32 * 0.07 + rng.range(0.0, 0.12);
                let dmg = roll_damage(g, sim, id, def, mult);
                g.effects.push(Effect {
                    kind: EffectKind::Delayed,
                    pos: at,
                    radius: r,
                    t: 0.0,
                    dur: delay,
                    color: if def.color == "#ffffff" { el_color } else { color },
                    team,
                    dmg: Some(dmg),
                    dir: c.dir,
                    angle: RAIN,
                });
            }
            center = c.target;
            events.push(SimEvent::Spell { pos: feet, element: def.element as u8 });
        }
        Behavior::Call => super::tricks::raise(g, sim, id, events),
        Behavior::Blink => {
            let to = flat(c.target - feet);
            let len = to.length().min(def.range);
            let dir = to.normalize_or(c.dir);
            // Stop short of walls.
            let ignore = sim.state.entities.get(id).and_then(|e| e.body);
            let clear = crate::projectile::static_hit(&sim.state.physics, feet + Vec3::Y * 0.8, dir, len + 0.6, ignore)
                .map(|t| (t - 0.6).max(0.0))
                .unwrap_or(len);
            let dest = feet + dir * clear.min(len);
            for p in [feet, dest] {
                g.effects.push(Effect {
                    kind: EffectKind::Burst,
                    pos: p,
                    radius: 2.0,
                    t: 0.0,
                    dur: 0.3,
                    color: el_color,
                    team,
                    dmg: None,
                    dir,
                    angle: 0.0,
                });
            }
            sim.set_position(id, dest);
            if let Some(a) = g.actors.get_mut(&id) {
                a.iframes = a.iframes.max(0.25);
            }
            // Arriving hurts whatever stands there.
            if def.effect > 0.0 || def.base[1] > 0.0 {
                circle_hit(g, sim, id, def, dest, def.radius.max(1.5) * area.sqrt(), mult, events);
            }
            center = dest;
            events.push(SimEvent::Spell { pos: dest, element: def.element as u8 });
        }
    }
    g.power_on_fire(sim, id, def, c, center, echo, events);
}

/// A channelled skill: pulses around the user every `interval` while held, paying as it goes.
/// A channel under way: whether a pulse is due now, and paid for (the first was up front). It ends with its
/// time, or the mana for it.
fn pulses(g: &mut Game, id: EntityId, def: &SkillDef) -> bool {
    let aps = g.profile(id).map_or(1.0, |h| h.weapon.aps / 1.4);
    let Some(a) = g.actors.get_mut(&id) else { return false };
    let Some(c) = a.cast.clone() else { return false };
    let speed = if def.is_attack() { a.sheet.attack_speed * aps } else { a.sheet.cast_speed }.max(0.2);
    if c.t >= c.dur {
        a.cast = None;
        return false;
    }
    // (One after the other, each as long after the last as they are quick now: faster or slower on the way.)
    let due = if c.pulses == 0 { c.hit_at } else { c.next };
    if c.t < due {
        return false;
    }
    // By the second, however quick: what is quicker strikes more often for the same.
    if c.pulses > 0 && !a.pay(cost_of(a, def) / speed) {
        a.cast = None;
        return false;
    }
    if let Some(c) = a.cast.as_mut() {
        (c.pulses, c.fired, c.next) = (c.pulses + 1, true, due + def.interval.max(0.05) / speed);
    }
    true
}

fn channel(g: &mut Game, sim: &mut Sim, id: EntityId, def: &SkillDef, events: &mut Vec<SimEvent>) {
    let Some((feet, height)) = feet_of(sim, id) else { return };
    if !pulses(g, id, def) {
        return;
    }
    let Some(a) = g.actors.get(&id) else { return };
    let Some(c) = a.cast.clone() else { return };
    let team = a.team;
    let (r, again) = (sized(a, None, def).radius, strikes_again(a, def));
    circle_hit(g, sim, id, def, feet, r, 1.0 + again, events);
    g.effects.push(Effect {
        kind: EffectKind::Ring,
        pos: feet + Vec3::Y * (height * 0.5),
        radius: r,
        t: 0.0,
        dur: 0.2,
        color: def.rgb(),
        team,
        dmg: None,
        dir: c.dir,
        angle: 360.0,
    });
    events.push(SimEvent::Swing { pos: feet, heavy: false });
    g.power_on_fire(sim, id, def, &c, feet, true, events);
}

/// What a melee skill's echo adds (`PowerKind::EchoStrike`) where it goes on as it strikes, and can't come a moment later:
/// it is in the blow.
fn strikes_again(a: &Actor, def: &SkillDef) -> f32 {
    a.power(super::powers::PowerKind::EchoStrike).filter(|_| def.has("melee")).map_or(0.0, |p| p.a / 100.0)
}

/// Dashes and charges: everything along the way, once each.
fn sweep_hits(g: &mut Game, sim: &mut Sim, id: EntityId, def: &SkillDef, events: &mut Vec<SimEvent>) {
    let Some((feet, _)) = feet_of(sim, id) else { return };
    let Some(a) = g.actors.get(&id) else { return };
    let team = a.team;
    let again = strikes_again(a, def);
    let already = a.cast.as_ref().map(|c| c.hits.clone()).unwrap_or_default();
    let width = def.radius.max(0.5);
    let hit: Vec<(EntityId, Vec3)> = targets(g, sim, team, |f, r| flat(f - feet).length() <= width + r)
        .into_iter()
        .filter(|(t, _)| !already.contains(t))
        .collect();
    for (t, _) in hit {
        if let Some(c) = g.actors.get_mut(&id).and_then(|a| a.cast.as_mut()) {
            c.hits.push(t);
        }
        let dmg = roll_damage(g, sim, id, def, 1.0 + again);
        g.hit(sim, t, &dmg, feet, events);
        if def.behavior == Behavior::Charge {
            // A charge stops at the first thing it hits.
            if let Some(ch) = sim.state.entities.get_mut(id).and_then(|e| e.character.as_mut()) {
                ch.dash_time = 0.0;
            }
            if let Some(c) = g.actors.get_mut(&id).and_then(|a| a.cast.as_mut()) {
                c.t = c.t.max(c.hit_at + def.range / CHARGE_SPEED);
            }
            break;
        }
    }
}

/// A missile so high over somebody's feet still strikes them (m).
const TALL: f32 = 2.0;

/// Projectiles: fly, stop at walls, hit, pierce, chain, explode.
pub fn update_shots(g: &mut Game, sim: &mut Sim, dt: f32, events: &mut Vec<SimEvent>) {
    let d = data();
    let mut shots = std::mem::take(&mut g.shots);
    let mut keep = Vec::with_capacity(shots.len());
    for mut s in shots.drain(..) {
        if s.orbit.is_some() {
            if super::powers::update_orbit(g, sim, &mut s, dt, events) {
                keep.push(s);
            }
            continue;
        }
        let step = s.vel * dt;
        let len = step.length();
        let dir = step / len.max(1e-6);
        let mut end = false;
        let mut struck = None;
        let mut boom: Option<Vec3> = None;
        // Walls.
        let ignore = sim.state.entities.get(s.owner).and_then(|e| e.body);
        let wall = crate::projectile::static_hit(&sim.state.physics, s.pos, dir, len + s.radius, ignore);
        // Actors along the segment.
        let mut best: Option<(f32, EntityId)> = None;
        for (id, a) in &g.actors {
            if !a.within_reach() || !s.team.hostile(a.team) || s.hit.contains(id) || *id == s.owner {
                continue;
            }
            let Some((feet, h)) = feet_of(sim, *id) else { continue };
            let t = (feet - s.pos).dot(dir).clamp(0.0, len);
            let p = s.pos + dir * t;
            // (Aimed from above, by where things stand. A beast's body is low in the world however large it is drawn, and
            // what a hero throws flies at chest height: it strikes whatever stands on the same floor.)
            let up = p.y - feet.y;
            if flat(p - feet).length() <= a.radius + s.radius && up > -1.0 && up < h.max(TALL) + s.radius {
                if best.is_none_or(|b| t < b.0) {
                    best = Some((t, *id));
                }
            }
        }
        if let Some(w) = wall {
            if best.is_none_or(|b| w < b.0) {
                s.pos += dir * w;
                end = true;
                boom = Some(s.pos);
                best = None;
            }
        }
        if let Some((t, id)) = best {
            let at = s.pos + dir * t;
            s.hit.push(id);
            struck = Some(id);
            let mut dmg = s.dmg.clone();
            dmg.knockback = dmg.knockback.max(0.4);
            g.hit(sim, id, &dmg, at - dir, events);
            if s.explode > 0.0 {
                boom = Some(at);
            }
            // (Through whom it strikes when there is somebody behind them, or nobody to leap to: one that could do both used to
            // fly on through the first of a row abreast into nothing.)
            let behind = |o: &EntityId, a: &Actor| {
                let Some((f, _)) = feet_of(sim, *o) else { return false };
                let (along, left) = (flat(f - at).dot(dir), s.vel.length() * s.life);
                let aside = (flat(f - at) - flat(dir) * along).length();
                *o != id && along > 0.0 && along < left && aside <= a.radius + s.radius
            };
            let mut others = g.actors.iter().filter(|(o, a)| a.within_reach() && s.team.hostile(a.team) && !s.hit.contains(o));
            if s.pierce > 0 && (s.chain == 0 || others.any(|(o, a)| behind(o, a))) {
                s.pierce -= 1;
            } else if s.chain > 0 {
                // Chain to the nearest other enemy.
                s.chain -= 1;
                let next = g
                    .actors
                    .iter()
                    .filter(|(o, a)| a.within_reach() && s.team.hostile(a.team) && !s.hit.contains(o))
                    .filter_map(|(o, _)| feet_of(sim, *o).map(|f| (*o, f.0)))
                    .map(|(o, f)| (o, f, flat(f - at).length()))
                    .filter(|x| x.2 < 9.0)
                    .min_by(|a, b| a.2.total_cmp(&b.2));
                match next {
                    Some((_, f, _)) => {
                        let speed = s.vel.length();
                        s.pos = at;
                        s.vel = (Vec3::new(f.x, at.y, f.z) - at).normalize_or(dir) * speed;
                        keep.push(s);
                        if let Some(b) = boom {
                            explode(g, sim, &d, &keep.last().unwrap().clone(), b, struck, events);
                        }
                        continue;
                    }
                    None => end = true,
                }
            } else {
                end = true;
            }
        }
        if let Some(b) = boom {
            explode(g, sim, &d, &s, b, struck, events);
        }
        if !end {
            s.pos += step;
            s.life -= dt;
            if s.life <= 0.0 {
                end = true;
            }
        }
        if !end {
            keep.push(s);
        }
    }
    keep.append(&mut g.shots);
    g.shots = keep;
}

/// A shot bursts at `at`; `struck` has just had the whole of it.
fn explode(
    g: &mut Game,
    sim: &mut Sim,
    d: &super::data::Data,
    s: &Shot,
    at: Vec3,
    struck: Option<EntityId>,
    events: &mut Vec<SimEvent>,
) {
    if s.explode <= 0.0 {
        return;
    }
    let def = d.skill(s.skill).clone();
    let team = s.team;
    let hit = targets(g, sim, team, |f, r| flat(f - at).length() <= s.explode + r);
    for (t, _) in hit {
        if struck == Some(t) {
            continue;
        }
        let mut dmg = s.dmg.clone().scaled(0.75);
        dmg.knockback = 1.5;
        g.hit(sim, t, &dmg, at, events);
    }
    g.effects.push(Effect {
        kind: EffectKind::Ring,
        pos: at,
        radius: s.explode,
        t: 0.0,
        dur: 0.35,
        color: s.color,
        team,
        dmg: None,
        dir: Vec3::Z,
        angle: 360.0,
    });
    g.effects.push(Effect {
        kind: EffectKind::Burst,
        pos: at,
        radius: s.explode,
        t: 0.0,
        dur: 0.25,
        color: s.color,
        team,
        dmg: None,
        dir: Vec3::Z,
        angle: 0.0,
    });
    g.shake = (g.shake + 0.12 * sim.config.difficulty.shake).min(1.5);
    events.push(SimEvent::Blast { pos: at, element: def.element as u8 });
}

/// Ground effects: rings fade, delayed hits land.
pub fn update_effects(g: &mut Game, sim: &mut Sim, dt: f32, events: &mut Vec<SimEvent>) {
    let mut effects = std::mem::take(&mut g.effects);
    g.struck.iter_mut().for_each(|s| s.1.1 += dt);
    g.struck.retain(|s| s.1.1 < 2.0);
    for e in &mut effects {
        let before = e.t;
        e.t += dt;
        if e.kind == EffectKind::Field && (before / 0.25).floor() != (e.t / 0.25).floor() && e.t < e.dur {
            if let Some(dmg) = e.dmg.clone() {
                let hit = targets(g, sim, e.team, |f, r| flat(f - e.pos).length() <= e.radius + r);
                for (t, _) in hit {
                    g.hit(sim, t, &dmg, e.pos, events);
                }
            }
        }
        if matches!(e.kind, EffectKind::Delayed | EffectKind::Meteor) && before < e.dur && e.t >= e.dur {
            if let Some(dmg) = e.dmg.clone() {
                // (A wave's pieces strike all along its mark, and nobody twice: those of one wave are as old as each other.)
                let wave = (e.angle == WAVE).then_some((dmg.source, e.t));
                let side = Vec3::new(-e.dir.z, 0.0, e.dir.x);
                let hit = targets(g, sim, e.team, |f, r| {
                    let to = flat(f - e.pos);
                    match wave {
                        Some(_) => to.dot(e.dir).abs() <= e.radius && to.dot(side).abs() <= e.radius + r,
                        None => to.length() <= e.radius + r,
                    }
                });
                for (t, _) in hit {
                    if let Some(w) = wave {
                        if g.struck.contains(&(t, w)) {
                            continue;
                        }
                        g.struck.push((t, w));
                    }
                    g.hit(sim, t, &dmg, e.pos, events);
                }
                events.push(SimEvent::Slam { pos: e.pos, radius: e.radius });
            }
        }
    }
    effects.retain(|e| e.t < e.dur + if matches!(e.kind, EffectKind::Delayed | EffectKind::Meteor) { 0.35 } else { 0.0 });
    effects.append(&mut g.effects);
    g.effects = effects;
}

/// A wave's pieces: how far one is from the next (of their radius), and what tells them and the drops of a rain from other
/// blows that come late (`Effect::angle`).
const STRETCH: f32 = 1.45;
const WAVE: f32 = -1.0;
const RAIN: f32 = -2.0;

/// How much of a missile's way is marked on the ground: past it there is time to see it come.
const FAR_SHOT: f32 = 14.0;

/// Where a monster's wind-up will land: each of its blows is marked.
pub fn telegraph(a: &Actor, c: &Cast, feet: Vec3) -> Option<Telegraph> {
    if c.fired || a.team != Team::Monster {
        return None;
    }
    let def = sized(a, None, &skill_of(a, c.skill));
    let progress = (c.t / c.hit_at.max(1e-3)).clamp(0.0, 1.0);
    let shape = match def.behavior {
        Behavior::Melee => TeleShape::Arc { center: feet, dir: c.dir, range: def.range + 0.3, angle: def.angle },
        Behavior::Slam => TeleShape::Circle { center: feet + c.dir * def.range * 0.8, radius: def.radius },
        Behavior::Nova => TeleShape::Circle { center: feet, radius: def.radius },
        Behavior::Charge | Behavior::Dash => {
            TeleShape::Line { from: feet, dir: c.dir, length: def.range, width: def.radius.max(0.6) * 2.0 }
        }
        // (As far as they fly; several by all of the fan, and a little beside it.)
        Behavior::Projectile if def.count > 1 => {
            let angle = ((def.count - 1) as f32 * def.spread + 8.0).min(360.0);
            TeleShape::Arc { center: feet, dir: c.dir, range: def.range.min(FAR_SHOT), angle }
        }
        Behavior::Projectile => TeleShape::Line { from: feet, dir: c.dir, length: def.range.min(FAR_SHOT), width: 0.35 },
        Behavior::Leap => TeleShape::Circle { center: c.target, radius: def.radius },
        Behavior::Meteor | Behavior::Field => TeleShape::Circle { center: c.target, radius: def.radius },
        Behavior::Rain => TeleShape::Circle { center: c.target, radius: def.scatter + def.radius },
        Behavior::Channel | Behavior::Buff => TeleShape::Circle { center: feet, radius: def.radius },
        Behavior::Wave => TeleShape::Line {
            from: feet,
            dir: c.dir,
            length: 1.2 + def.count.max(1) as f32 * def.radius * STRETCH,
            width: def.radius * 2.0,
        },
        // (It arrives there, and that hurts.)
        Behavior::Blink => TeleShape::Circle { center: c.target, radius: def.radius.max(1.5) * a.sheet.area.max(0.1).sqrt() },
        Behavior::Call => return None,
    };
    Some(Telegraph { shape, progress, color: if def.color == "#ffffff" { [1.0, 0.25, 0.15] } else { def.rgb() } })
}
