//! A simple player bot: fights the nearest monster, uses skills when they are ready, drinks
//! potions when low and rolls out of monster telegraphs. Agents use it (the `autoplay` tool)
//! to balance and speed-test levels; tests use it to prove the loop works.

use std::collections::BTreeMap;
use std::sync::Arc;

use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use super::combat::{Blow, Team};
use super::data::{Behavior, data};
use super::worth::Worth;
use super::{TeleShape, feet_of, flat};
use crate::entity::EntityId;
use crate::input::{InputFrame, buttons};
use crate::nav::NavGrid;
use crate::sim::Sim;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct BotStats {
    pub ticks: u64,
    pub kills: u64,
    pub deaths: u32,
    pub dodges: u32,
    pub potions: u32,
    pub damage_taken: f32,
    pub xp: f64,
    /// Picked up (what is spent isn't taken off).
    pub gold: u64,
    pub levels: u32,
    /// How much of the damage came from whom with what, and how often that was the end: `bone_archer: bone_arrow` as the
    /// files of game/ have them, `burning`, `spikes`. (The tools tell the most of it.)
    #[serde(skip)]
    pub hurt_by: BTreeMap<String, f32>,
    #[serde(skip)]
    pub fell_to: BTreeMap<String, u32>,
}

/// Whom and what a hurt came from, in the words of game/*.toml. (Of generated monsters each is one of its kind.)
fn source(g: &super::Game, by: Option<EntityId>, blow: Blow) -> String {
    let what = match blow {
        Blow::Skill(i) => data().skill(i).key.clone(),
        Blow::Wound(1) => "burning".into(),
        Blow::Wound(4) => "poison".into(),
        Blow::Wound(_) => "bleeding".into(),
        Blow::Spikes => "spikes".into(),
        Blow::Lava => "lava".into(),
        Blow::Keg => "keg".into(),
    };
    match by.and_then(|b| g.actors.get(&b)) {
        Some(a) => {
            let who = a.boss.as_ref().map_or(&a.family, |b| &b.key);
            let kind = [("genome:", "generated"), ("gen:", "grown_guardian")].iter().find(|k| who.starts_with(k.0));
            format!("{}: {what}", kind.map_or(who.as_str(), |k| k.1))
        }
        None => what,
    }
}

/// Bot memory between ticks.
#[derive(Clone, Debug, Default)]
pub struct Bot {
    last_life: f32,
    down: bool,
    pub stats: BotStats,
    /// Where to walk when nothing is around (set by the caller; levels find their own way).
    pub goal: Option<Vec3>,
    /// Levels: it takes an outer way down, with its omen, where there is one.
    pub dares: bool,
    /// It goes to town as it comes to a level with something to do there, as a player would: to sell what it won't wear,
    /// to buy what is better, to have more and stronger potions.
    pub shops: bool,
    /// What it is about there: the level it goes back to, since when, and the town's walkable grid.
    errand: Option<(u32, u64, Arc<NavGrid>)>,
    /// The last level it went from.
    went: u32,
    /// Levels: the way to the exit room (waypoints), when it was planned, and where the hero
    /// was a moment ago (to notice being stuck).
    route: Vec<Vec3>,
    route_at: u64,
    stuck: (Vec3, u64),
    /// Tries in a row to get loose.
    tries: u32,
    /// Loot: the item being walked to and the way there, how many ticks went into each, and the
    /// items given up on.
    loot: Option<(u32, Vec<Vec3>)>,
    loot_time: BTreeMap<u32, u32>,
    loot_skip: Vec<u32>,
    /// The level's walkable grid with its rift gates and kegs blocked, for the level (seed,
    /// depth) and the number of kegs still standing it was made for (`walk_grid`).
    walk: Option<((u64, u32, usize), Arc<NavGrid>)>,
    /// The same with the holes in it, and the tick they were looked for.
    holed: Option<(u64, Arc<NavGrid>)>,
    /// Trials: what is left of the way to the mark, for the trial it was planned for (its id
    /// and the tick it began).
    way: (String, u64, Vec<Vec3>),
}

/// Rift gates take whoever comes within a metre of them; the bot's walks keep this far off.
const GATE_CLEAR: f32 = 1.75;
/// Powder kegs are solid but actors, so the level's grid leaves them out; a keg's radius and a
/// hero's.
const KEG_CLEAR: f32 = 0.9;

const SLOT_BUTTONS: [u32; 6] =
    [buttons::PRIMARY, buttons::SECONDARY, buttons::SKILL3, buttons::SKILL4, buttons::SKILL5, buttons::SKILL6];

impl Bot {
    /// The input for this tick.
    pub fn input(&mut self, sim: &Sim) -> InputFrame {
        let Some(g) = sim.state.game.as_ref() else { return InputFrame::default() };
        let Some(hid) = g.hero_id else { return InputFrame::default() };
        let Some(hero) = g.actors.get(&hid) else { return InputFrame::default() };
        let Some((me, _)) = feet_of(sim, hid) else { return InputFrame::default() };
        let d = data();
        self.stats.ticks += 1;
        if self.last_life > hero.life {
            let lost = self.last_life - hero.life;
            // (A blow flashes as it lands; what hurts between two is a wound; and without one it is what they pay for a skill.)
            let struck = hero.dead || hero.flash > 0.1;
            if struck || hero.ailments.hurts().iter().any(|h| *h > 0.0) {
                let (by, blow) = if struck { (hero.last_hit, hero.last_blow) } else { (None, hero.ailments.worst()) };
                self.stats.damage_taken += lost;
                *self.stats.hurt_by.entry(source(g, by, blow)).or_default() += lost;
            }
        }
        if hero.dead && !self.down {
            *self.stats.fell_to.entry(source(g, hero.last_hit, hero.last_blow)).or_default() += 1;
        }
        (self.last_life, self.down) = (hero.life, hero.dead);
        if hero.dead {
            return InputFrame::default();
        }
        let mut f = InputFrame::default();
        // Spend passive points (one per tick, every few ticks).
        if self.stats.ticks.is_multiple_of(6) {
            f.cmd = g.hero.next_passive(&d).map(super::GameCmd::Allocate);
        } else if self.stats.ticks % 6 == 3 {
            f.cmd = g.hero.next_mastery(&d).map(|(id, o)| super::GameCmd::Mastery(id, o));
        }
        // Wear upgrades now and then.
        if f.cmd.is_none() && self.stats.ticks % 90 == 45 {
            let finds = super::items::upgrades(&g.hero.equipment, &g.hero.inventory, &d, &Worth::to(&g.hero, &d));
            f.cmd = finds.first().map(|(id, to)| super::GameCmd::EquipTo(*id, to.index() as u8));
        }
        // Low life: drink.
        if hero.life < hero.sheet.life_max * 0.35 && g.hero.potions > 0 {
            f.pressed |= buttons::POTION;
            f.held |= buttons::POTION;
            self.stats.potions += 1;
        }
        // Standing in a telegraph: roll out of it. (What is thrown from farther off there is time to see come.)
        const CLOSE: f32 = 9.0;
        let frame = g.frame(sim);
        for t in &frame.telegraphs {
            let (inside, away) = match t.shape {
                TeleShape::Circle { center, radius } => (flat(me - center).length() < radius + 0.4, flat(me - center)),
                TeleShape::Arc { center, dir, range, angle } => {
                    let to = flat(me - center);
                    (
                        to.length() < range.min(CLOSE) + 0.4
                            && to.normalize_or_zero().dot(dir) > (angle.to_radians() * 0.5).cos() - 0.2,
                        to,
                    )
                }
                TeleShape::Line { from, dir, length, width } => {
                    let to = flat(me - from);
                    let along = to.dot(dir);
                    let side = Vec3::new(-dir.z, 0.0, dir.x);
                    (
                        along > -0.5 && along < length.min(CLOSE) && to.dot(side).abs() < width * 0.5 + 0.4,
                        side * to.dot(side).signum(),
                    )
                }
            };
            if inside && t.progress > 0.35 {
                let a = away.normalize_or(Vec3::X);
                // (With the roll not ready yet, a step out of it, as anybody would.)
                if hero.dodge_cd > 0.0 {
                    let a = steer(sim, me, a, 1.2);
                    f.move_dir = Vec2::new(a.x, a.z);
                    return f;
                }
                f.move_dir = Vec2::new(a.x, a.z);
                f.pressed |= buttons::DODGE;
                f.held |= buttons::DODGE;
                self.stats.dodges += 1;
                return f;
            }
        }
        if let Some(f) = self.play_trial(sim, g, me, f) {
            return f;
        }
        if let Some(f) = self.errands(sim, g, me) {
            return f;
        }
        // Target: the nearest living monster (in levels: one close by, or one already fighting).
        let lv = g.level.as_deref();
        // In levels, only what it can see (walls hide the rest; the route leads round to them).
        let visible = |p: Vec3, id: crate::entity::EntityId| {
            let from = me + Vec3::Y;
            let d = p + Vec3::Y - from;
            match sim.raycast(from, d, d.length(), None) {
                None => true,
                Some(hit) => hit.entity == Some(id) || hit.entity.is_some_and(|e| g.actors.contains_key(&e)),
            }
        };
        let target = g
            .actors
            .iter()
            .filter(|(_, a)| a.team == Team::Monster && !a.dead && a.tricks.under.is_none())
            .filter_map(|(id, a)| {
                let (p, h) = feet_of(sim, *id)?;
                let dist = flat(p - me).length();
                let aggro = a.brain.as_ref().is_some_and(|b| b.aggro);
                // (Who raises the dead goes first as well.)
                let totem = a.family == "totem" || a.has_power(super::powers::PowerKind::Raise);
                let near = lv.is_none() || ((dist < 9.0 || ((aggro || totem) && dist < 15.0)) && (dist < 2.5 || visible(p, *id)));
                // Totems first (they shield the pack), then the nearest.
                near.then_some((p, h, a.radius, dist - if totem { 8.0 } else { 0.0 }))
            })
            .min_by(|a, b| a.3.total_cmp(&b.3))
            .map(|(p, h, r, _)| (p, h, r));
        // Crumbling floor: don't stop to fight, keep running. In a windway neither, but for what
        // is right there: every cast is a metre lost to a headwind, for ever.
        let target = target.filter(|(p, _, r)| {
            let close = flat(*p - me).length() < r + 2.5;
            !lv.is_some_and(|l| l.on_crumble(me) || (!close && l.in_wind(me)))
        });
        let Some((t, h, r)) = target else {
            if let Some(f) = self.fetch_loot(sim, g, me, f) {
                return f;
            }
            if let Some(lv) = lv {
                // (On a trial's stage there is nowhere to go on to: after the nearest foe, round what hides it.)
                if let Some(d) = g.trial.as_ref().filter(|t| t.from == 0).and_then(|_| self.seek(sim, g, lv, me)) {
                    f.move_dir = Vec2::new(d.x, d.z);
                    return f;
                }
                return self.walk_level(sim, g, lv, me, f);
            }
            if let Some(goal) = self.goal {
                let d = flat(goal - me);
                if d.length() > 0.6 {
                    let n = d.normalize();
                    f.move_dir = Vec2::new(n.x, n.z);
                }
            }
            return f;
        };
        f.aim = Some(t + Vec3::Y * h * 0.5);
        let dist = flat(t - me).length();
        // Nearly dead and no potions: back off and let life come back (or a potion drop).
        if hero.life < hero.sheet.life_max * 0.22 && g.hero.potions == 0 && dist < 6.0 {
            let away = steer(sim, me, flat(me - t).normalize_or(Vec3::X), 1.8);
            f.move_dir = Vec2::new(away.x, away.z);
            if hero.dodge_cd <= 0.0 {
                f.pressed |= buttons::DODGE;
                f.held |= buttons::DODGE;
            }
            return f;
        }
        // Keep spinning while something is close.
        if let Some(c) = &hero.cast {
            let def = d.skill(c.skill);
            if def.behavior == Behavior::Channel && c.button != 0 && dist <= def.radius + r + 0.5 {
                f.held |= c.button;
                let n = flat(t - me).normalize_or_zero();
                f.move_dir = Vec2::new(n.x, n.z) * 0.5;
                return f;
            }
        }
        // A ready skill that reaches, best (longest cooldown) first; else the basic attack. (`soon`: one from afar the mana
        // for which is about to be there.)
        let mut best: Option<(usize, f32)> = None;
        let mut soon = false;
        for (slot, key) in g.hero.bar.iter().enumerate() {
            let Some(id) = d.skill_id(key) else { continue };
            let s = super::skills::skill_of(hero, id);
            let cost = super::skills::cost_of(hero, &s);
            if hero.cooldown(id) > 0.0 || !hero.can_pay(cost) {
                let wait = (cost - hero.mana) / hero.sheet.mana_regen.max(0.1);
                soon |= hero.cooldown(id) <= 0.0 && wait < 1.0 && s.range > 8.0 && dist < s.range * 0.7;
                continue;
            }
            // Blink only to close a long gap.
            if s.behavior == Behavior::Blink && dist < 7.0 {
                continue;
            }
            let reach = super::skills::reach(&super::skills::sized(hero, Some(g.hero.weapon.reach), &s)) + r;
            if dist <= reach && best.is_none_or(|b| s.cooldown + s.cost * 0.01 > b.1) {
                best = Some((slot, s.cooldown + s.cost * 0.01));
            }
        }
        match best {
            Some((slot, _)) => {
                f.held |= SLOT_BUTTONS[slot];
                f.pressed |= SLOT_BUTTONS[slot];
                if dist > 2.0 && slot == 0 {
                    let n = steer(sim, me, flat(t - me).normalize_or_zero(), dist.min(1.8));
                    f.move_dir = Vec2::new(n.x, n.z);
                }
            }
            // Who casts doesn't walk into their claws for want of a moment's mana: they give ground. (Two seconds of every
            // four: what no spell gets at is walked up to all the same.)
            None if soon && dist < 6.0 && self.stats.ticks % 240 < 120 => {
                let n = steer(sim, me, flat(me - t).normalize_or(Vec3::X), 1.8);
                f.move_dir = Vec2::new(n.x, n.z) * 0.8;
            }
            None => {
                let n = steer(sim, me, flat(t - me).normalize_or_zero(), dist.min(1.8));
                f.move_dir = Vec2::new(n.x, n.z);
            }
        }
        f
    }

    /// To town and about it, when there is something to do there.
    fn errands(&mut self, sim: &Sim, g: &super::Game, me: Vec3) -> Option<InputFrame> {
        use super::{GameCmd, Place, SpotKind};
        let does = |cmd| Some(InputFrame { cmd: Some(cmd), ..Default::default() });
        let (h, d) = (&g.hero, data());
        let brew = [0, 1].into_iter().find(|k| super::scene::brew_price(h, g.potion(), *k).is_some_and(|p| h.gold >= p));
        if let Place::Level(depth) = g.place {
            self.errand = None;
            let early = g.level.as_ref().is_some_and(|l| l.time < 2.0) && g.travel.is_none();
            let wants = h.inventory.len() * 2 >= super::hero::INVENTORY_SIZE || brew.is_some();
            if !(self.shops && early && wants && self.went != depth && g.keeps_hero()) {
                return None;
            }
            self.went = depth;
            return does(GameCmd::Travel(Place::Town.code()));
        }
        if !self.shops || g.place != Place::Town || self.went == 0 || g.travel.is_some() {
            return None;
        }
        if self.errand.is_none() {
            let (lo, hi) = (Vec2::splat(-24.0), Vec2::splat(24.0));
            let grid = NavGrid::build(sim, lo, hi, 0.5, 0.4, &|_| false);
            self.errand = Some((self.went, self.stats.ticks, Arc::new(grid)));
        }
        let (depth, since, grid) = self.errand.clone()?;
        let back = GameCmd::Travel(Place::Level(depth).code());
        // (Not for ever: somebody may stand in the way.)
        if self.stats.ticks > since + 60 * 90 {
            return does(back);
        }
        let worth = Worth::to(h, &d);
        // What is better goes on, with room in the bag for what comes off; the rest is sold.
        let wear = super::items::upgrades(&h.equipment, &h.inventory, &d, &worth).first().copied();
        if let Some((id, to)) = wear.filter(|_| h.inventory.len() < super::hero::INVENTORY_SIZE) {
            return does(GameCmd::EquipTo(id, to.index() as u8));
        }
        let sell = h.inventory.iter().find(|it| wear.is_none_or(|w| w.0 != it.id));
        let better = |it: &&super::items::Item| {
            super::cmd::buy_price(it) <= h.gold && super::items::upgrade(&h.equipment, it, &d, &worth).is_some_and(|u| u.1 > 0.05)
        };
        // (What is worn, brought up to their level: what does the most for its price.)
        let temper = || {
            let of = |s: &super::items::EquipSlot| {
                let it = h.worn(*s)?;
                let price = super::cmd::temper_price(it, h.level);
                let gain = worth.wearing(&it.tempered(&d, h.level)?, *s, &d);
                (price <= h.gold && gain > 0.01).then(|| (*s, gain / price.max(1) as f32))
            };
            super::items::EquipSlot::ALL.iter().filter_map(of).max_by(|a, b| a.1.total_cmp(&b.1)).map(|t| t.0)
        };
        let (kind, cmd) = match (sell, g.vendor.iter().find(better), brew) {
            (Some(it), ..) => (SpotKind::Vendor, GameCmd::Sell(it.id)),
            (_, Some(it), _) => (SpotKind::Vendor, GameCmd::Buy(it.id)),
            (.., Some(kind)) => (SpotKind::Alchemist, GameCmd::Brew(kind)),
            _ => match temper() {
                Some(slot) => (SpotKind::Vendor, GameCmd::Temper(slot.index() as u8)),
                None => return does(back),
            },
        };
        let Some(at) = g.spots.iter().position(|s| s.kind == kind) else { return does(back) };
        if g.near_spot(sim) == Some(at) {
            return does(cmd);
        }
        let (way, _) = grid.path_near(me, g.spots[at].pos);
        let next = way.into_iter().find(|p| flat(*p - me).length() > 0.7).unwrap_or(g.spots[at].pos);
        let to = steer(sim, me, flat(next - me).normalize_or_zero(), flat(next - me).length().min(1.2));
        Some(InputFrame { move_dir: Vec2::new(to.x, to.z), ..Default::default() })
    }

    /// A trial whose goal is not a fight: along the way to the mark (waiting for spikes to
    /// fall), from pile to pile, up to the kegs and totems, or out of everything's way. `None`:
    /// fight as anywhere.
    fn play_trial(&mut self, sim: &Sim, g: &super::Game, me: Vec3, mut f: InputFrame) -> Option<InputFrame> {
        use super::mechanics::FeatureKind;
        use super::trials::Goal;
        let t = g.trial.as_ref()?;
        if t.over {
            return Some(InputFrame::default());
        }
        let lv = g.level.as_deref()?;
        let head = |f: &mut InputFrame, to: Vec3| {
            let d = flat(to - me);
            let n = steer(sim, me, d.normalize_or_zero(), d.length().min(1.2));
            f.move_dir = Vec2::new(n.x, n.z);
        };
        match t.goal {
            Goal::Reach => {
                let began = sim.state.tick.saturating_sub(((t.seconds - t.left) * 60.0).round() as u64);
                if self.way.0 != t.id || self.way.1.abs_diff(began) > 90 {
                    self.way = (t.id.clone(), began, t.way[1..].to_vec());
                }
                let way = &mut self.way.2;
                // On to the next point at each one, or past it (a rift gate carries on).
                while way.len() > 1
                    && (flat(way[0] - me).length() < 0.9 || flat(way[1] - me).length() + 6.0 < flat(way[0] - me).length())
                {
                    way.remove(0);
                }
                let next = *way.first()?;
                let step = flat(next - me).normalize_or_zero() * 0.9;
                let on = |f: &super::mechanics::Feature, half: f32, p: Vec3| {
                    (p.x - f.pos.x).abs() < half + 0.4 && (p.z - f.pos.z).abs() < half + 0.4
                };
                // Spikes strike as they come up: onto a plate only with time to cross it.
                let wait = lv.features.iter().any(|x| match &x.kind {
                    FeatureKind::Spikes { half, period, phase, .. } if on(x, *half, me + step) && !on(x, *half, me) => {
                        (period - 0.5 - (lv.time + phase).rem_euclid(*period)).rem_euclid(*period) < 1.0
                    }
                    _ => false,
                });
                if !wait {
                    let d = flat(next - me).normalize_or_zero();
                    f.move_dir = Vec2::new(d.x, d.z);
                    // A low wall in the way: round it.
                    if sim.raycast(me + Vec3::Y * 0.45, d, 1.6, None).is_some() {
                        head(&mut f, next);
                    }
                }
                Some(f)
            }
            Goal::Collect | Goal::Most if t.goal == Goal::Collect || t.gold => {
                let near = |a: &&super::loot::GoldPile, b: &&super::loot::GoldPile| {
                    flat(a.pos - me).length().total_cmp(&flat(b.pos - me).length())
                };
                head(&mut f, g.gold.iter().min_by(near)?.pos);
                Some(f)
            }
            Goal::Break | Goal::Defeat => {
                // Kegs first, and for a sleeping pack the keg is the weapon.
                let (p, h, r) = g
                    .actors
                    .iter()
                    .filter(|(_, a)| !a.dead && (a.team == Team::Neutral || (t.goal == Goal::Break && a.family == "totem")))
                    .filter_map(|(id, a)| feet_of(sim, *id).map(|(p, h)| (p, h, a.radius)))
                    .min_by(|a, b| flat(a.0 - me).length().total_cmp(&flat(b.0 - me).length()))?;
                let dist = flat(p - me).length();
                f.aim = Some(p + Vec3::Y * h * 0.5);
                let d = data();
                let ready = g
                    .hero_actor()
                    .is_some_and(|a| d.skill_id("fireball").is_some_and(|i| a.cooldown(i) <= 0.0 && a.mana >= d.skill(i).cost));
                if dist < 9.0 && ready {
                    f.held |= SLOT_BUTTONS[1];
                    f.pressed |= SLOT_BUTTONS[1];
                } else if dist < r + 1.7 {
                    f.held |= SLOT_BUTTONS[0];
                    f.pressed |= SLOT_BUTTONS[0];
                } else {
                    head(&mut f, p);
                }
                Some(f)
            }
            Goal::Survive if t.fragile => {
                // Away from every monster and wall, and out of the line of every shot.
                let mut away = Vec3::ZERO;
                for (id, a) in g.actors.iter().filter(|(_, a)| a.team == Team::Monster && !a.dead) {
                    let Some((p, _)) = feet_of(sim, *id) else { continue };
                    let d = flat(me - p);
                    away += d.normalize_or(Vec3::X) * (6.0 / (d.length() - a.radius).max(0.5));
                }
                let mut near_shot = false;
                for s in g.shots.iter().filter(|s| s.team == Team::Monster) {
                    let v = flat(s.vel);
                    let to = flat(me - s.pos);
                    let along = to.dot(v.normalize_or_zero());
                    let side = to - v.normalize_or_zero() * along;
                    if along > -0.5 && along < 7.0 && side.length() < 1.3 {
                        let out = side.normalize_or(Vec3::new(-v.z, 0.0, v.x).normalize_or(Vec3::X));
                        away += out * 14.0;
                        near_shot |= along < 1.6;
                    }
                }
                let r = lv.layout.rooms[0].rect;
                let c = Vec3::new(r.center().x, 0.0, r.center().y);
                let edge = flat(me - c);
                let half = r.size() * 0.5;
                for (d, h, n) in [(edge.x, half.x, Vec3::X), (edge.z, half.y, Vec3::Z)] {
                    away -= n * d.signum() * (3.0 / (h - d.abs()).max(0.3)).powi(2);
                }
                // Round the room, not into a corner.
                away += Vec3::new(-edge.z, 0.0, edge.x).normalize_or(Vec3::X) * 1.2;
                let d = steer(sim, me, away.normalize_or(Vec3::X), 1.2);
                f.move_dir = Vec2::new(d.x, d.z);
                if near_shot && g.hero_actor().is_some_and(|a| a.dodge_cd <= 0.0) {
                    f.pressed |= buttons::DODGE;
                    f.held |= buttons::DODGE;
                }
                Some(f)
            }
            _ => None,
        }
    }

    /// The way to the nearest foe, by the grid.
    fn seek(&mut self, sim: &Sim, g: &super::Game, lv: &super::mechanics::LevelState, me: Vec3) -> Option<Vec3> {
        let foes = g.actors.iter().filter(|(_, a)| a.team == Team::Monster && !a.dead && a.tricks.under.is_none());
        let near = foes.filter_map(|(id, _)| feet_of(sim, *id)).map(|(p, _)| p);
        let to = near.min_by(|a, b| flat(*a - me).length().total_cmp(&flat(*b - me).length()))?;
        let (way, _) = self.walk_grid(sim, lv)?.path_near(me, to);
        let next = way.into_iter().find(|p| flat(*p - me).length() > 0.7)?;
        Some(steer(sim, me, flat(next - me).normalize_or_zero(), flat(next - me).length().min(1.2)))
    }

    /// Nothing to fight: pick up what dropped nearby (what the loot filter would take), like
    /// a player clicking labels. Without it the bot fought every boss in its starting gear.
    fn fetch_loot(&mut self, sim: &Sim, g: &super::Game, me: Vec3, mut f: InputFrame) -> Option<InputFrame> {
        if g.hero.bag_full() || g.auto_loot_off {
            return None;
        }
        let nav = g.level.as_deref().and_then(|l| self.walk_grid(sim, l));
        let clear = |p: Vec3| {
            let from = me + Vec3::Y;
            let d = p + Vec3::Y * 0.3 - from;
            sim.raycast(from, d, d.length(), None).is_none_or(|hit| hit.entity.is_some_and(|e| g.actors.contains_key(&e)))
        };
        let (id, p, dist) = g
            .loot
            .iter()
            .filter(|l| l.rest && l.item.rarity >= g.auto_loot && !self.loot_skip.contains(&l.item.id))
            .map(|l| (l.item.id, l.pos, flat(l.pos - me).length()))
            .filter(|x| x.2 < 12.0 && clear(x.1))
            .min_by(|a, b| a.2.total_cmp(&b.2))?;
        let close = dist < super::loot::CLICK_REACH - 1.0;
        if self.loot.as_ref().is_none_or(|l| l.0 != id) {
            // In levels, only what the navigation grid can reach (not inside a ring of
            // pillars, say): a short walk, planned once.
            let way = match nav.as_deref().filter(|_| !close) {
                Some(n) => match n.path(me, p) {
                    Some(w) if w.windows(2).map(|s| flat(s[1] - s[0]).length()).sum::<f32>() < 18.0 => w,
                    _ => {
                        self.loot_skip.push(id);
                        return None;
                    }
                },
                None => vec![p],
            };
            self.loot = Some((id, way));
        }
        let (_, way) = self.loot.as_mut()?;
        // Ten seconds on one item, however often it turned to another: it's out of reach after
        // all, forget it.
        let spent = self.loot_time.entry(id).or_default();
        *spent += 1;
        if *spent > 600 {
            self.loot_skip.push(id);
            self.loot = None;
            return None;
        }
        if close && f.cmd.is_none() {
            f.cmd = Some(super::GameCmd::Pickup(id));
            return Some(f);
        }
        while way.len() > 1 && flat(way[0] - me).length() < 1.0 {
            way.remove(0);
        }
        let next = way.first().copied().unwrap_or(p);
        let n = steer(sim, me, flat(next - me).normalize_or_zero(), flat(next - me).length().min(1.8));
        f.move_dir = Vec2::new(n.x, n.z);
        Some(f)
    }

    /// Nothing to fight: head for the exit room along the doors and corridors, take the way
    /// down when it's open (the boss waits there), and shake loose when stuck on furniture.
    fn walk_level(
        &mut self,
        sim: &Sim,
        g: &super::Game,
        lv: &super::mechanics::LevelState,
        me: Vec3,
        mut f: InputFrame,
    ) -> InputFrame {
        let me2 = Vec2::new(me.x, me.z);
        let outer = g.spots.iter().position(|s| s.kind == super::SpotKind::Omen).filter(|_| self.dares);
        let spot = outer.unwrap_or(lv.exit_spot);
        let exit = g.spots.get(spot).map(|s| s.pos);
        let in_exit = lv.layout.place_of(me2) == Some(lv.layout.exit);
        if let Some(at) = exit.filter(|_| in_exit) {
            if lv.exit_open && flat(at - me).length() < 2.0 {
                f.cmd = Some(super::GameCmd::Use(spot as u32));
                return f;
            }
            self.route = vec![at];
        } else if self.route.is_empty() || self.stats.ticks > self.route_at + 240 {
            // The navigation grid knows the furniture (and the bot's copy the rift gates and
            // kegs); the room graph is the fallback.
            let goal = exit.unwrap_or_else(|| {
                let c = lv.layout.rooms[lv.layout.exit].rect.center();
                Vec3::new(c.x, 0.0, c.y)
            });
            let walk = self.walk_grid(sim, lv);
            let path = walk.and_then(|w| w.path(me, goal)).or_else(|| lv.nav.as_ref().and_then(|n| n.path(me, goal)));
            self.route = match path {
                Some(p) => p.into_iter().map(|q| Vec3::new(q.x, me.y, q.z)).collect(),
                None => lv.layout.route(me2, lv.layout.exit).into_iter().map(|p| Vec3::new(p.x, me.y, p.y)).collect(),
            };
            self.route_at = self.stats.ticks;
        }
        while self.route.len() > 1 && flat(self.route[0] - me).length() < 1.2 {
            self.route.remove(0);
        }
        let Some(next) = self.route.first().copied() else { return f };
        let want = flat(next - me).normalize_or_zero();
        let mut dir = steer(sim, me, want, flat(next - me).length().min(1.8));
        // Still stuck: sidestep for a moment and plan again. (No two tries in a row alike, or it may
        // come back to the same spot every second for good; every third is for the middle of the room.)
        if self.stats.ticks.is_multiple_of(60) {
            if flat(self.stuck.0 - me).length() < 0.5 {
                self.tries += 1;
                self.stuck.1 = self.stats.ticks + 20 + (self.tries as u64 * 17) % 50;
                self.route.clear();
            } else if self.stats.ticks > self.stuck.1 + 60 {
                self.tries = 0;
            }
            self.stuck.0 = me;
        }
        if self.stats.ticks < self.stuck.1 {
            let room = lv.layout.place_of(me2).map(|i| lv.layout.rooms[i].rect.center());
            dir = match room.filter(|_| self.tries.is_multiple_of(3)) {
                Some(c) => steer(sim, me, flat(Vec3::new(c.x, me.y, c.y) - me).normalize_or_zero(), 1.5),
                None => Vec3::new(-dir.z, 0.0, dir.x) * if self.tries.is_multiple_of(2) { 1.0 } else { -1.0 },
            };
        }
        f.move_dir = Vec2::new(dir.x, dir.z);
        // Spikes throw a walker back, and against a wind always at the same moment: roll across.
        let plate = |f: &super::mechanics::Feature| {
            let super::mechanics::FeatureKind::Spikes { half, .. } = f.kind else { return false };
            let on = |p: Vec3| (p.x - f.pos.x).abs() < half + 0.3 && (p.z - f.pos.z).abs() < half + 0.3;
            on(me + dir * 0.7) && !on(me)
        };
        if g.hero_actor().is_some_and(|a| a.dodge_cd <= 0.0) && lv.features.iter().any(plate) {
            f.pressed |= buttons::DODGE;
            f.held |= buttons::DODGE;
        }
        f
    }

    /// The level's grid with its rift gates and standing powder kegs blocked: a walk that
    /// crosses a gate folds the hero elsewhere, often back toward the start, and the grid
    /// leaves kegs out (they are actors), so the bot would keep walking into either. `None`
    /// before the level has a grid.
    fn walk_grid(&mut self, sim: &Sim, lv: &super::mechanics::LevelState) -> Option<Arc<NavGrid>> {
        use super::mechanics::FeatureKind;
        let grid = self.still_grid(lv)?;
        // Where the floor falls away it may be gone: no way across a hole. (Looked at once a second.)
        if !lv.features.iter().any(|f| matches!(f.kind, FeatureKind::Crumble { .. })) {
            return Some(grid);
        }
        let now = sim.state.tick;
        if let Some((_, seen)) = self.holed.as_ref().filter(|h| h.0 <= now && now < h.0 + 60) {
            return Some(seen.clone());
        }
        let falls = lv.features.iter().filter_map(|f| match f.kind {
            FeatureKind::Crumble { min, max } => Some((min, max)),
            _ => None,
        });
        let holes: Vec<usize> = falls
            .filter_map(|(min, max)| {
                let at = |p: Vec2| grid.cell_of(Vec3::new(p.x, 0.0, p.y));
                Some((at(min + 0.1)?, at(max - 0.1)?))
            })
            .flat_map(|(a, b)| {
                let w = grid.w;
                (a / w..=b / w).flat_map(move |y| (a % w..=b % w).map(move |x| y * w + x))
            })
            .filter(|i| {
                let c = grid.center(*i);
                let floor = |x: f32, z: f32| sim.raycast(Vec3::new(c.x + x, 0.5, c.z + z), Vec3::NEG_Y, 1.5, None).is_some();
                !(floor(0.0, 0.0) && floor(0.4, 0.0) && floor(-0.4, 0.0) && floor(0.0, 0.4) && floor(0.0, -0.4))
            })
            .collect();
        let mut grid = (*grid).clone();
        holes.into_iter().for_each(|i| grid.blocked[i] = true);
        let grid = Arc::new(grid);
        self.holed = Some((now, grid.clone()));
        Some(grid)
    }

    /// The level's grid without what stands about on it (kept until a keg is gone).
    fn still_grid(&mut self, lv: &super::mechanics::LevelState) -> Option<Arc<NavGrid>> {
        use super::mechanics::FeatureKind;
        let nav = lv.nav.as_ref()?;
        let blocks: Vec<(Vec3, f32)> = lv
            .features
            .iter()
            .filter_map(|f| match f.kind {
                FeatureKind::Gate { .. } => Some((f.pos, GATE_CLEAR)),
                FeatureKind::Keg { fuse } if fuse >= 0.0 => Some((f.pos, KEG_CLEAR)),
                _ => None,
            })
            .collect();
        let kegs = blocks.iter().filter(|(_, r)| *r == KEG_CLEAR).count();
        let key = (lv.seed, lv.depth, kegs);
        if let Some((k, grid)) = &self.walk {
            if *k == key {
                return Some(grid.clone());
            }
        }
        let grid = if blocks.is_empty() {
            nav.clone()
        } else {
            let mut grid = (**nav).clone();
            for (p, r) in &blocks {
                let (Some(a), Some(b)) = (grid.cell_of(*p - Vec3::new(*r, 0.0, *r)), grid.cell_of(*p + Vec3::new(*r, 0.0, *r)))
                else {
                    continue;
                };
                for y in a / grid.w..=b / grid.w {
                    for x in a % grid.w..=b % grid.w {
                        let i = y * grid.w + x;
                        if flat(grid.center(i) - *p).length() < *r {
                            grid.blocked[i] = true;
                        }
                    }
                }
            }
            Arc::new(grid)
        };
        self.walk = Some((key, grid.clone()));
        Some(grid)
    }

    /// Runs the bot for up to `ticks` (to the end of a trial that stands alone) and returns what
    /// happened.
    pub fn run(&mut self, sim: &mut Sim, ticks: u64) -> BotStats {
        // A run of trials gives each a hero of its own: what is counted is what changes while it
        // is the same one.
        let whose = |g: &super::Game| g.run.as_ref().map(|r| (r.bag.len(), r.cleared, r.missed));
        let count = |g: &super::Game| (g.hero.kills, g.hero.deaths, g.hero.gold, g.hero.level, total_xp(g.hero.level, g.hero.xp));
        let mut was = sim.state.game.as_ref().map(|g| (whose(g), count(g)));
        for _ in 0..ticks {
            let f = self.input(sim);
            sim.step(&f);
            let Some(g) = sim.state.game.as_ref() else { break };
            let now = (whose(g), count(g));
            if let Some((_, w)) = was.filter(|w| w.0 == now.0) {
                let n = now.1;
                self.stats.kills += n.0.saturating_sub(w.0);
                self.stats.deaths += n.1.saturating_sub(w.1);
                self.stats.gold += n.2.saturating_sub(w.2);
                self.stats.levels += n.3.saturating_sub(w.3);
                self.stats.xp += (n.4 - w.4).max(0.0);
            }
            was = Some(now);
            if g.run.is_none() && g.trial.as_ref().is_some_and(|t| t.outcome.is_some()) {
                break;
            }
        }
        self.stats.clone()
    }
}

/// Steers around furniture and holes in the floor (tiles that have crumbled): the free heading
/// closest to the one wanted (three rays a body's width apart, so thin gaps between stones don't
/// count as free).
fn steer(sim: &Sim, me: Vec3, want: Vec3, look: f32) -> Vec3 {
    let free = |d: Vec3| {
        let side = Vec3::new(-d.z, 0.0, d.x) * 0.45;
        let clear = |o: &Vec3| match sim.raycast(me + Vec3::Y * 0.45 + *o, d, look, None) {
            None => true,
            // Monsters are not furniture: walk into them (that's the fight).
            Some(h) => h.entity.is_some_and(|e| sim.state.entities.get(e).is_some_and(|x| x.character.is_some())),
        };
        let floor = |o: &Vec3| sim.raycast(me + d * look.min(1.0) + Vec3::Y * 0.5 + *o * 0.7, Vec3::NEG_Y, 1.5, None).is_some();
        [Vec3::ZERO, side, -side].iter().all(|o| clear(o) && floor(o))
    };
    let way = |k: f32| glam::Quat::from_rotation_y(k) * want;
    const TURNS: [f32; 11] = [0.0, 0.45, -0.45, 0.9, -0.9, 1.35, -1.35, 1.8, -1.8, 2.4, -2.4];
    if let Some(d) = TURNS.into_iter().map(way).find(|d| free(*d)) {
        return d;
    }
    // Hemmed in: on at any rate, but not where there is no floor.
    let floor = |d: &Vec3| sim.raycast(me + *d * look.min(1.0) + Vec3::Y * 0.5, Vec3::NEG_Y, 1.5, None).is_some();
    TURNS.into_iter().map(way).find(floor).unwrap_or(want)
}

fn total_xp(level: u32, xp: f64) -> f64 {
    (1..level).map(super::hero::xp_to_next).sum::<f64>() + xp
}
