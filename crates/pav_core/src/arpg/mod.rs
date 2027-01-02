//! Shardfall, the showcase hack-and-slash (docs/GAME.md). The game lives inside the
//! simulation (`SimState::game`), so snapshots, rewind, replays, agent tools and the live bridge
//! all work on it. Each tick: `game_pre` turns input and monster brains into movement and skill
//! use before characters move; `game_post` lands hits, moves projectiles, ticks ailments and
//! hands out rewards after physics.

pub mod ahead;
pub mod boss;
pub mod bot;
pub mod bounty;
pub mod brain;
pub mod cmd;
pub mod combat;
pub mod data;
pub mod genome;
pub mod hall;
pub mod hero;
pub mod items;
pub mod levelgen;
pub mod lines;
pub mod loot;
pub mod mechanics;
pub mod omens;
pub mod party;
pub mod powers;
pub mod round;
pub mod scene;
pub mod skills;
pub mod stats;
pub mod tree;
pub mod trials;
pub mod tricks;
pub mod world;
pub mod worth;

pub use cmd::{GameCmd, Place, Spot, SpotKind};

use std::collections::BTreeMap;
use std::sync::Arc;

use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::entity::EntityId;
use crate::frame::{Ambience, SimEvent};
use crate::input::{InputFrame, buttons};
use crate::params::{ParamVisitor, Tunable};
use crate::sim::Sim;
use brain::{AGGRO_RANGE, Brain, PACK_RANGE, SLEEP_RANGE, SkillOption, WAKE_RANGE};
use combat::*;
use data::{Behavior, data};
use hero::Hero;
use stats::{Base, Mods, Sheet};

/// Difficulty multipliers for play-testing (pause menu, `difficulty.*` parameters).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Difficulty {
    pub player_damage: f32,
    pub player_life: f32,
    pub enemy_damage: f32,
    pub enemy_life: f32,
    pub enemy_speed: f32,
    /// Feel: hit-stop and screen shake strength.
    pub hitstop: f32,
    pub shake: f32,
}

impl Default for Difficulty {
    fn default() -> Self {
        Self {
            player_damage: 1.0,
            player_life: 1.0,
            enemy_damage: 1.0,
            enemy_life: 1.0,
            enemy_speed: 1.0,
            hitstop: 1.0,
            shake: 1.0,
        }
    }
}

impl Tunable for Difficulty {
    fn visit(&mut self, v: &mut dyn ParamVisitor) {
        v.float("player_damage", &mut self.player_damage, 0.1, 10.0, "Damage the hero deals (x)");
        v.float("player_life", &mut self.player_life, 0.1, 10.0, "Hero life (x)");
        v.float("enemy_damage", &mut self.enemy_damage, 0.0, 10.0, "Damage monsters deal (x)");
        v.float("enemy_life", &mut self.enemy_life, 0.1, 10.0, "Monster life (x)");
        v.float("enemy_speed", &mut self.enemy_speed, 0.3, 3.0, "Monster movement and attack speed (x)");
        v.float("hitstop", &mut self.hitstop, 0.0, 3.0, "Hit-stop strength (feel)");
        v.float("shake", &mut self.shake, 0.0, 3.0, "Screen shake strength (feel)");
    }
}

/// How strong the foes are, as the player has it (the pause menu): kept with their hero. What is slain at a harder one pays
/// more. Trials and rounds are at Normal, the same for everybody.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hardness {
    Story,
    #[default]
    Normal,
    Hard,
    Brutal,
    Nightmare,
}

impl Hardness {
    pub const ALL: [Hardness; 5] = [Self::Story, Self::Normal, Self::Hard, Self::Brutal, Self::Nightmare];

    /// Its line, `difficulty.<name>`, and what tools call it.
    pub fn name(self) -> &'static str {
        ["story", "normal", "hard", "brutal", "nightmare"][self as usize]
    }

    /// Foes' life and blows, of what they are at Normal.
    pub fn strength(self) -> f32 {
        [0.5, 1.0, 1.6, 2.5, 4.0][self as usize]
    }

    /// Experience, gold and how much rarer finds are, of what a foe gives at Normal.
    pub fn pays(self) -> f32 {
        [1.0, 1.0, 1.3, 1.7, 2.25][self as usize]
    }
}

/// What a potion gives back, of a hero's life, before what makes it stronger.
pub const POTION: f32 = 0.45;
/// Dodge: speed (m/s), duration (s) and recovery (s).
pub const DODGE_SPEED: f32 = 17.0;
pub const DODGE_TIME: f32 = 0.26;
pub const DODGE_RECOVERY: f32 = 0.75;
/// Hero base movement speed comes from `movement.speed`; monsters move at this share of it.
pub const MONSTER_PACE: f32 = 0.78;
/// Seconds a dead monster lies before it clears; one with a captured fall lies that long once
/// down, sinking for `CORPSE_SINK` of them.
pub const CORPSE_TIME: f32 = 1.7;
pub const CORPSE_SINK: f32 = 0.4;

/// How long a dead monster's body stays: 1.7 s, or a captured fall's time to the ground and a
/// moment to sink.
fn corpse_time(sim: &Sim, id: EntityId) -> f32 {
    let def = sim.state.entities.get(id).and_then(|e| e.character.as_ref()).and_then(|c| c.puppet.as_deref());
    match def.filter(|p| p.body == crate::puppet::BodyPlan::Biped).and_then(crate::clips::death_clip) {
        Some((_, _, land)) => (land + CORPSE_SINK + 0.1).max(CORPSE_TIME),
        None => CORPSE_TIME,
    }
}

/// Captured falls the hero dies with, in turn (anim/*.json, from open motion libraries).
pub const HERO_DEATHS: &[&str] =
    &["QUATERNIUS/Death01", "MESH2MOTION/Death_D", "MESH2MOTION/Death_C", "CMU/Fall_On_Face", "MESH2MOTION/Death_A"];
/// Captured gestures for the hero's big moments (upper body, so they never stop the hero).
pub const HERO_LEVEL_UP: &str = "MESH2MOTION/Cheer_One_arm";
pub const HERO_BOSS_DOWN: &str = "MESH2MOTION/Cheering_Two_Hands";

/// The wave arena (G1 test ground; later the Proving Grounds in town).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ArenaState {
    pub wave: u32,
    pub next_in: f32,
    pub center: Vec3,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Game {
    pub hero: Hero,
    pub hero_id: Option<EntityId>,
    pub actors: BTreeMap<EntityId, Actor>,
    pub shots: Vec<Shot>,
    pub effects: Vec<Effect>,
    /// Whom a wave has struck (`Behavior::Wave`): which one, by who sent it and how old it is now.
    #[serde(default)]
    pub(crate) struck: Vec<(EntityId, (Option<EntityId>, f32))>,
    pub floaters: Vec<Floater>,
    /// Hit-stop (seconds of near-frozen time left) and screen shake (decaying strength).
    pub hitstop: f32,
    pub shake: f32,
    /// Banner message and seconds left: for everybody, and for the hero alone (a level gained), one after another.
    pub message: Option<(String, f32)>,
    #[serde(default)]
    pub words: party::Words,
    pub arena: Option<ArenaState>,
    /// Hero is down: seconds until respawning at `spawn`.
    pub respawn: f32,
    pub spawn: Vec3,
    pub next_pack: u32,
    pub time: f32,
    /// Seconds since the last level-up (HUD flash).
    pub level_flash: f32,
    /// Where we are, and where we're going at the end of this tick.
    pub place: Place,
    pub travel: Option<u32>,
    /// The omen over a depth (`omens`): which, and its key.
    #[serde(default)]
    pub omen: Option<(u32, String)>,
    /// Loot on the ground.
    pub loot: Vec<loot::GroundItem>,
    pub gold: Vec<loot::GoldPile>,
    /// Item drop rate multiplier (tools and tests).
    pub loot_rate: f32,
    /// Auto-loot items at least this rare (unless off).
    pub auto_loot: Rarity,
    pub auto_loot_off: bool,
    pub full_warned: f32,
    /// The vendor's wares and items sold back to it.
    pub vendor: Vec<items::Item>,
    pub buyback: Vec<items::Item>,
    /// Things to use in this place (vendor, stash, portal).
    pub spots: Vec<Spot>,
    /// Pending echo strikes and the powers' clock.
    pub echoes: Vec<powers::Echo>,
    pub power_clock: f32,
    /// Bumped when anything in the bags changes; the inventory view is cached per revision.
    pub inv_rev: u64,
    #[serde(skip)]
    pub inv_cache: Option<Arc<InvView>>,
    #[serde(skip)]
    worth: worth::Known,
    /// Town folk (animated, not fighting).
    pub npcs: Vec<scene::Npc>,
    /// The Menagerie's creatures on show (and the seed of the current set).
    pub exhibits: Vec<scene::Exhibit>,
    pub lab_seed: u64,
    /// The level in progress (levels only).
    pub level: Option<Box<mechanics::LevelState>>,
    /// Kill streak: kills chained within a moment of each other, the clock, the xp they gave.
    #[serde(default)]
    pub streak: (u32, f32, f64),
    /// How many gib chunks are flying (keeps big fights in budget).
    #[serde(default)]
    pub gib_load: f32,
    /// Heroes of the other playable characters, waiting in the Hall of Heroes (by character).
    #[serde(default)]
    pub roster: BTreeMap<String, Hero>,
    /// The characters performing on their pedestals (town).
    #[serde(default)]
    pub performers: Vec<hall::Performer>,
    /// A round on the AI Hub (docs/AI_HUB.md): each depth's layout and monsters come from this
    /// seed and the depth alone, so every player's copy builds the same levels.
    #[serde(default)]
    pub round_seed: Option<u64>,
    /// The hero is deeper than ever: it counts once they have arrived.
    #[serde(default)]
    pub new_depth: bool,
    /// It was by an outer way, with an omen: told where one arrives, for a bounty is paid on the spot.
    #[serde(default)]
    pub by_omen: bool,
    /// Shared-world co-op: the other players' heroes (`party.rs`), and the seat of the game's
    /// own hero.
    #[serde(default)]
    pub party: Vec<party::PartyMember>,
    #[serde(default)]
    pub seat: u32,
    /// A trial (`trials.rs`): one goal, reached or missed against the clock.
    #[serde(default)]
    pub trial: Option<trials::TrialState>,
    /// The run of moments it is part of (the plaza's hourglass).
    #[serde(default)]
    pub run: Option<trials::TrialRun>,
    /// Monsters that fell where a caller can reach them, and bombs about to go off (`tricks.rs`).
    #[serde(default)]
    pub fallen: Vec<tricks::Fallen>,
    #[serde(default)]
    pub charges: Vec<tricks::Charge>,
    /// How many times their life the heroes and the monsters have (`Difficulty`): what was there when that changes
    /// changes with it.
    #[serde(default)]
    lives: Option<[f32; 2]>,
    /// How hard the world is: as the first player has it (`relive`), whoever's turn it is.
    #[serde(default)]
    hard: Hardness,
}

/// Seconds a message is up when another waits for its place.
const TO_READ: f32 = 1.8;

impl Game {
    pub fn new(hero: Hero) -> Self {
        Self {
            hero,
            hero_id: None,
            actors: BTreeMap::new(),
            shots: Vec::new(),
            effects: Vec::new(),
            struck: Vec::new(),
            floaters: Vec::new(),
            hitstop: 0.0,
            shake: 0.0,
            message: None,
            words: Default::default(),
            arena: None,
            respawn: 0.0,
            spawn: Vec3::ZERO,
            next_pack: 1,
            time: 0.0,
            level_flash: 10.0,
            place: Place::Arena,
            travel: None,
            omen: None,
            loot: Vec::new(),
            gold: Vec::new(),
            loot_rate: 1.0,
            auto_loot: Rarity::Magic,
            auto_loot_off: false,
            full_warned: -10.0,
            vendor: Vec::new(),
            buyback: Vec::new(),
            spots: Vec::new(),
            echoes: Vec::new(),
            power_clock: 0.0,
            inv_rev: 0,
            inv_cache: None,
            worth: Default::default(),
            npcs: Vec::new(),
            exhibits: Vec::new(),
            lab_seed: 0,
            level: None,
            streak: (0, 0.0, 0.0),
            gib_load: 0.0,
            roster: BTreeMap::new(),
            performers: Vec::new(),
            round_seed: None,
            new_depth: false,
            by_omen: false,
            party: Vec::new(),
            seat: 0,
            trial: None,
            run: None,
            fallen: Vec::new(),
            charges: Vec::new(),
            lives: None,
            hard: Hardness::default(),
        }
    }

    /// The hero is the player's own, to save and to restore: a trial's and a round's are not.
    pub fn keeps_hero(&self) -> bool {
        self.trial.is_none() && self.run.is_none() && self.round_seed.is_none()
    }

    /// Marks the bags (or the sheet) as changed for the inventory view.
    pub fn inv_changed(&mut self) {
        self.inv_rev += 1;
        self.inv_cache = None;
    }

    fn view_bags(&mut self) {
        let worth = self.worth.to(&self.hero, &data());
        self.inv_cache = Some(Arc::new(self.inv_view(worth)));
    }

    fn inv_view(&self, worth: Arc<worth::Worth>) -> InvView {
        let d = data();
        InvView {
            rev: self.inv_rev,
            finds: items::upgrades(&self.hero.equipment, &self.hero.inventory, &d, &worth),
            worth,
            equipment: self.hero.equipment.to_vec(),
            inventory: self.hero.inventory.clone(),
            stash: self.hero.stash.clone(),
            vendor: self.vendor.clone(),
            buyback: self.buyback.clone(),
            gold: self.hero.gold,
            bar: self.hero.bar.clone(),
            level: self.hero.level,
            auto_loot: if self.auto_loot_off { 4 } else { self.auto_loot as u8 },
            sheet: self.hero_actor().map(|a| a.sheet.clone()).unwrap_or_default(),
            weapon: self.hero.weapon.clone(),
            powers: self.hero.powers.clone(),
            tree: self.hero.tree.clone(),
            masteries: self.hero.masteries.clone(),
            points: self.hero.points(),
            refund_cost: self.hero.refund_cost(),
            respec_cost: self.hero.respec_cost(),
            tweaks: self.hero_actor().map(|a| a.tweaks.clone()).unwrap_or_default(),
            max_depth: self.hero.max_depth,
            brew: [0, 1].map(|k| scene::brew_price(&self.hero, self.potion(), k)),
            potion_max: self.hero.potion_max,
            character: self.hero.character_key(&d).to_string(),
        }
    }

    /// As hard as the first player has it; a trial and a round are the same for everybody.
    pub fn hardness(&self) -> Hardness {
        if self.trial.is_some() || self.round_seed.is_some() { Hardness::Normal } else { self.hard }
    }

    /// The settings, with how hard the player has it on top.
    pub(crate) fn difficulty(&self, c: &crate::sim::SimConfig) -> Difficulty {
        let (k, mut d) = (self.hardness().strength(), c.difficulty.clone());
        d.enemy_damage *= k;
        d.enemy_life *= k;
        d.enemy_speed *= 1.0 + (k - 1.0) * 0.12;
        d
    }

    /// What a blow comes to that goes by the life of whose it is (a burst, a burning aura). How hard it is counts once: a
    /// monster's life has it in it already.
    pub(crate) fn by_life(&self, c: &crate::sim::SimConfig, team: Team, life: f32) -> f32 {
        let d = self.difficulty(c);
        match team {
            Team::Hero => life * d.player_damage,
            _ => life / d.enemy_life.max(0.01) * d.enemy_damage,
        }
    }

    pub fn hero_actor(&self) -> Option<&Actor> {
        self.hero_id.and_then(|id| self.actors.get(&id))
    }

    /// Time runs at this rate (hit-stop nearly freezes it).
    pub fn time_scale(&self) -> f32 {
        if self.hitstop > 0.0 { 0.06 } else { 1.0 }
    }

    pub fn say(&mut self, text: impl Into<String>, secs: f32) {
        self.message = Some((text.into(), secs));
    }

    /// Says it to the hero alone: in a party it is on their own player's screen. What there is to say besides waits its turn.
    pub fn tell(&mut self, text: impl Into<String>, secs: f32) {
        self.words.push_back((text.into(), secs));
    }

    pub fn float(&mut self, pos: Vec3, value: f32, kind: FloatKind) {
        if self.floaters.len() > 160 {
            self.floaters.remove(0);
        }
        self.floaters.push(Floater { pos, value, kind, text: String::new(), age: 0.0 });
    }

    pub fn float_text(&mut self, pos: Vec3, text: impl Into<String>) {
        self.floaters.push(Floater { pos, value: 0.0, kind: FloatKind::Text, text: text.into(), age: 0.0 });
    }

    pub fn monsters_alive(&self) -> usize {
        self.actors.values().filter(|a| a.team == Team::Monster && !a.dead).count()
    }
}

fn flat(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z)
}

fn yaw_of(d: Vec3) -> f32 {
    d.x.atan2(d.z)
}

/// Feet position and body height of a character entity (or of a prop actor, from its shape:
/// kegs, totems).
pub(crate) fn feet_of(sim: &Sim, id: EntityId) -> Option<(Vec3, f32)> {
    let e = sim.state.entities.get(id)?;
    match e.character.as_ref() {
        Some(ch) => Some((e.pos - Vec3::Y * ch.height() * 0.5, ch.height())),
        None => {
            let h = e.visual.as_ref()?.shape.half_extents().y;
            Some((e.pos - Vec3::Y * h, h * 2.0))
        }
    }
}

impl Sim {
    /// Turns the player into the hero and starts the game rules in this scene.
    pub fn start_game(&mut self, hero: Hero) {
        self.resume_game(Game::new(hero));
    }

    /// Continues a game in this (freshly built) scene: the hero, their bags and settings come
    /// along; everything that belonged to the old place is left behind.
    pub fn resume_game(&mut self, mut g: Game) {
        let pid = match self.state.player {
            Some(p) => p,
            None => self.spawn_player(),
        };
        g.actors.clear();
        g.shots.clear();
        g.effects.clear();
        g.struck.clear();
        g.floaters.clear();
        g.loot.clear();
        g.gold.clear();
        g.spots.clear();
        g.echoes.clear();
        g.charges.clear();
        g.fallen.clear();
        g.npcs.clear();
        g.exhibits.clear();
        g.performers.clear();
        g.arena = None;
        g.level = None;
        g.respawn = 0.0;
        g.message = None;
        g.hitstop = 0.0;
        g.shake = 0.0;
        g.travel = None;
        g.hero.potions = g.hero.potion_max;
        g.hero.end_told();
        g.fit_bounty();
        g.spawn = self.state.spawn;
        let mut a = Actor::new(Team::Hero, &g.hero.name, g.hero.level, g.hero.sheet());
        a.radius = 0.42;
        g.actors.insert(pid, a);
        g.hero_id = Some(pid);
        refresh_hero(self, &mut g, true);
        for i in 0..g.party.len() {
            party::spawn_member(self, &mut g, i);
        }
        self.state.game = Some(Box::new(g));
    }

    /// Puts a saved hero into the running game: gear, bags, passives, potions and waypoints,
    /// recomputed and healed; the vendor restocks for their level.
    pub fn load_hero(&mut self, hero: Hero) -> bool {
        self.note(|| crate::history::Act::Hero(Box::new(hero.clone())));
        let Some(mut g) = self.state.game.take() else { return false };
        g.hero = hero;
        g.hero.end_told();
        g.buyback.clear();
        g.fit_bounty();
        g.hero.potions = g.hero.potion_max;
        refresh_hero(self, &mut g, true);
        g.relive(self);
        if g.place == Place::Town {
            g.restock(self);
        }
        hall::describe(&mut g);
        g.inv_changed();
        self.state.game = Some(g);
        true
    }

    /// In a freshly built place of the game: who is played is the character `key` from here on (nothing, if they are already).
    pub fn play_as(&mut self, key: &str) {
        self.note(|| crate::history::Act::As(key.into()));
        hall::play_as(self, key);
    }

    /// Puts the heroes of the other playable characters (a save's) in the Hall of Heroes.
    pub fn load_roster(&mut self, roster: BTreeMap<String, Hero>) {
        self.note(|| crate::history::Act::Roster(roster.clone()));
        if let Some(g) = self.state.game.as_mut() {
            let playing = g.hero.character_key(&data()).to_string();
            g.roster = roster.into_iter().filter(|(k, _)| *k != playing).collect();
            hall::describe(g);
        }
    }

    /// Spawns a monster of a family (game/monsters.toml) at `feet`.
    pub fn spawn_monster(&mut self, family: &str, level: u32, rarity: Rarity, feet: Vec3, pack: u32) -> Option<EntityId> {
        let mut g = self.state.game.take()?;
        let id = spawn_monster_into(self, &mut g, family, level, rarity, feet, pack);
        self.state.game = Some(g);
        id
    }

    /// Time scale for this tick (hit-stop).
    pub(crate) fn game_time_scale(&self) -> f32 {
        self.state.game.as_ref().map(|g| g.time_scale()).unwrap_or(1.0)
    }

    pub(crate) fn game_pre(&mut self, input: &InputFrame, dt: f32, events: &mut Vec<SimEvent>) -> BTreeMap<EntityId, InputFrame> {
        let Some(mut g) = self.state.game.take() else { return BTreeMap::new() };
        let out = g.pre(self, input, dt, events);
        self.state.game = Some(g);
        out
    }

    /// Travel requested this tick: the next place is built around the same hero (same tick,
    /// same random stream, so replays and rewind stay exact).
    pub(crate) fn game_travel(&mut self, events: &mut Vec<SimEvent>) {
        let Some(dest) = self.state.game.as_mut().and_then(|g| g.travel.take()) else { return };
        let Some(place) = Place::from_code(dest) else { return };
        let g = self.state.game.take().unwrap();
        let mut fresh = self.elsewhere();
        scene::build_place(&mut fresh, place, *g);
        self.arrive(fresh, place.scene());
        events.push(SimEvent::Travel { place: dest });
    }

    pub(crate) fn game_post(&mut self, dt: f32, raw_dt: f32, events: &mut Vec<SimEvent>) {
        let Some(mut g) = self.state.game.take() else { return };
        g.post(self, dt, raw_dt, events);
        self.state.game = Some(g);
    }
}

/// Lands a hit on `target` (tools and tests; the game's own hits come from skills).
pub fn debug_hit(sim: &mut Sim, g: &mut Game, target: EntityId, dmg: &Damage, events: &mut Vec<SimEvent>) -> f32 {
    let from = feet_of(sim, target).map(|f| f.0).unwrap_or(Vec3::ZERO);
    g.hit(sim, target, dmg, from, events)
}

/// The same, from a place of its own.
pub fn debug_hit_from(
    sim: &mut Sim,
    g: &mut Game,
    target: EntityId,
    dmg: &Damage,
    from: Vec3,
    events: &mut Vec<SimEvent>,
) -> f32 {
    g.hit(sim, target, dmg, from, events)
}

/// Recomputes the hero's numbers from the profile (level, gear, passives, difficulty) and their
/// look (weapon in hand).
pub fn refresh_hero(sim: &mut Sim, g: &mut Game, heal: bool) {
    let Some(hid) = g.hero_id else { return };
    let d = data();
    let gear = g.hero.gear(&d);
    let tree = d.tree.bonus(&g.hero.tree, &g.hero.masteries);
    let mut mods = gear.mods.clone();
    mods.merge(&tree.mods);
    mods.merge(&g.hero.mods);
    g.hero.gift(&d).into_iter().for_each(|gift| mods.merge(gift));
    let mut powers = gear.powers.clone();
    powers.extend(tree.powers.iter().copied());
    if let Some(a) = g.actors.get(&hid) {
        for b in &a.buffs {
            mods.merge(&b.mods);
        }
    }
    g.hero.weapon = gear.weapon.clone();
    g.hero.powers = powers.clone();
    let mut sheet = Sheet::compute(g.hero.base(), &mods);
    if let Some(p) = powers::combined(&powers, powers::PowerKind::BloodMagic) {
        sheet.life_max += sheet.mana_max * p.a / 100.0;
        sheet.mana_max = 0.0;
    }
    sheet.life_max *= sim.config.difficulty.player_life;
    g.inv_changed();
    if let Some(a) = g.actors.get_mut(&hid) {
        a.powers = powers;
        a.tweaks = tree.tweaks;
        let frac = if a.sheet.life_max > 0.0 { a.life / a.sheet.life_max } else { 1.0 };
        let mfrac = if a.sheet.mana_max > 0.0 { a.mana / a.sheet.mana_max } else { 1.0 };
        a.level = g.hero.level;
        a.name = g.hero.name.clone();
        a.sheet = sheet;
        a.life = if heal { a.sheet.life_max } else { (frac * a.sheet.life_max).min(a.sheet.life_max) };
        a.mana = if heal { a.sheet.mana_max } else { mfrac * a.sheet.mana_max };
    }
    // What the hero looks like: their character, in their weapon, off-hand and armour.
    let look = hero_look(&hall::base_look(&d, &g.hero, &sim.config.puppet), &g.hero, &d);
    if let Some(ch) = sim.state.entities.get_mut(hid).and_then(|e| e.character.as_mut()) {
        ch.puppet = Some(std::sync::Arc::new(look));
    }
}

/// The hero's puppet dressed in their gear.
pub fn hero_look(base: &crate::puppet::PuppetDef, hero: &Hero, d: &data::Data) -> crate::puppet::PuppetDef {
    use items::EquipSlot as E;
    let mut look = base.clone();
    look.weapon.kind = hero.weapon.kind;
    let worn = |s: E| hero.worn(s).and_then(|it| Some((it, it.base_def(d)?)));
    if let Some((it, b)) = worn(E::Weapon) {
        look.weapon.color = b.color.clone();
        // A character's own glow (a mage's staff) shines through any weapon.
        look.weapon.glow = (b.glow + if it.rarity == Rarity::Unique { 0.5 } else { 0.0 }).max(base.weapon.glow);
        look.weapon.size = 1.0 + (b.level as f32 / 75.0) * 0.12;
    }
    look.weapon.offhand = crate::puppet::OffhandKind::None;
    if let Some((_, b)) = worn(E::Offhand) {
        look.weapon.offhand = b.offhand_kind();
        look.weapon.offhand_color = b.color.clone();
    }
    let gear = &mut look.gear;
    if let Some((it, b)) = worn(E::Helmet) {
        gear.helm = crate::params::ChoiceParam::from_index(
            ["none", "cap", "helm", "great", "crown", "horned", "halo"].iter().position(|k| *k == b.look).unwrap_or(2),
        );
        gear.helm_color = b.color.clone();
        gear.glow = gear.glow.max(b.glow + if it.rarity == Rarity::Unique { 0.4 } else { 0.0 });
    }
    if let Some((it, b)) = worn(E::Body) {
        look.shirt = b.color.clone();
        gear.armor_color = b.color.clone();
        gear.pauldrons = match b.look.as_str() {
            "vest" => 0.0,
            "mail" => 0.7,
            "scale" => 0.85,
            _ => 1.0,
        };
        // A character's own cape stays on under any armour.
        let caped = b.look.ends_with("cape") || it.rarity == Rarity::Unique;
        gear.cape = if caped { 1.0f32 } else { 0.0 }.max(base.gear.cape);
        gear.cape_color = match (it.rarity == Rarity::Unique, base.gear.cape > 0.0) {
            (true, _) => "#8a2a1a".into(),
            (false, true) => base.gear.cape_color.clone(),
            (false, false) => "#3a2f4a".into(),
        };
    }
    if let Some((_, b)) = worn(E::Gloves) {
        gear.gloves = b.color.clone();
    }
    if let Some((_, b)) = worn(E::Boots) {
        look.shoes = b.color.clone();
    }
    if let Some((_, b)) = worn(E::Belt) {
        gear.belt = b.color.clone();
    }
    look
}

pub(crate) fn spawn_monster_into(
    sim: &mut Sim,
    g: &mut Game,
    family: &str,
    level: u32,
    rarity: Rarity,
    feet: Vec3,
    pack: u32,
) -> Option<EntityId> {
    let d = data();
    let spec = d.family(family)?.spec();
    spawn_spec_into(sim, g, &spec, level, rarity, feet, pack)
}

/// Spawns a monster from a spec (designed family or genome). Magic monsters roll one affix,
/// rares two or three and a name of their own.
pub fn spawn_spec_into(
    sim: &mut Sim,
    g: &mut Game,
    spec: &genome::MonsterSpec,
    level: u32,
    rarity: Rarity,
    feet: Vec3,
    pack: u32,
) -> Option<EntityId> {
    let d = data();
    let n_affixes = match rarity {
        Rarity::Magic => 1,
        Rarity::Rare => 2 + sim.state.rng.below(2) as usize,
        _ => 0,
    };
    let affixes = genome::roll_affixes(&d, &mut sim.state.rng, level, n_affixes, &spec.skills);
    let mut affixes = affixes;
    // (What its omen gives every foe of the level.)
    if let Some(a) = g.omen_here(&d).and_then(|o| o.affix.as_ref()).filter(|a| !affixes.contains(a)) {
        affixes.push(a.clone());
    }
    let mut spec = spec.clone();
    let (mods, affix_names) = genome::apply_affixes(&d, &mut spec, &affixes);
    let name = if rarity == Rarity::Rare { genome::rare_name(&mut sim.state.rng) } else { spec.name.clone() };
    spawn_actor(sim, g, &spec, &name, level, rarity, feet, pack, mods, affix_names)
}

/// Puts a monster in the world: entity, stats, brain.
#[allow(clippy::too_many_arguments)]
pub(crate) fn spawn_actor(
    sim: &mut Sim,
    g: &mut Game,
    spec: &genome::MonsterSpec,
    name: &str,
    level: u32,
    rarity: Rarity,
    feet: Vec3,
    pack: u32,
    mods: Mods,
    affixes: Vec<String>,
) -> Option<EntityId> {
    let mut look = spec.puppet.clone();
    if rarity >= Rarity::Rare {
        look.scale *= 1.15;
    }
    let facing = sim.state.rng.range(-3.1, 3.1);
    let id = sim.spawn_npc(name, feet, facing, look.clone(), None, None);
    let diff = g.difficulty(&sim.config);
    g.lives.get_or_insert([diff.player_life, diff.enemy_life]);
    let d = data();
    let omen = g.omen_here(&d);
    let times = |of: fn(&omens::Omen) -> f32| omen.map_or(1.0, of);
    let base = Base {
        life: monster_life(level) * spec.life * rarity.life_mult() * diff.enemy_life * times(|o| o.life),
        mana: 100.0,
        life_regen: 0.0,
        mana_regen: 10.0,
        armor: level as f32 * 2.0,
        res: 0.0,
    };
    let mut a = Actor::new(Team::Monster, name, level, Sheet::compute(base, &mods));
    a.base = base;
    a.mods = mods;
    a.family = spec.key.clone();
    a.rarity = rarity;
    a.radius = spec.radius * look.scale;
    a.base_damage = monster_damage(level) * spec.damage * rarity.damage_mult() * times(|o| o.damage);
    a.speed = spec.speed * MONSTER_PACE * times(|o| o.speed);
    a.skills = spec.skills.clone();
    a.brain = Some(Brain::new(spec.brain, feet));
    a.xp = monster_xp(level) * spec.xp * rarity.xp_mult() * times(|o| o.xp);
    a.pack = pack;
    a.powers = spec.powers.clone();
    a.tweaks = spec.tweaks.clone();
    a.genome = spec.genome;
    a.affixes = affixes;
    a.life = a.sheet.life_max;
    a.mana = a.sheet.mana_max;
    if a.has_power(powers::PowerKind::Ambush) {
        tricks::bury(sim, &mut a, id, feet);
    }
    g.actors.insert(id, a);
    Some(id)
}

impl Game {
    /// The first player's difficulty is the world's. Another one holds for everyone there is, at once: each has as much of
    /// their new life left as they had of the old.
    pub fn relive(&mut self, sim: &mut Sim) {
        self.hard = self.hero.hardness;
        let now = self.difficulty(&sim.config);
        let now = [now.player_life, now.enemy_life];
        let Some(was) = self.lives.replace(now).filter(|was| *was != now) else { return };
        refresh_hero(sim, self, false);
        for i in 0..self.party.len() {
            self.with_member(sim, i, |g, sim| refresh_hero(sim, g, false));
        }
        let k = now[1] / was[1].max(0.01);
        for a in self.actors.values_mut().filter(|a| a.team == Team::Monster) {
            a.base.life *= k;
            a.sheet.life_max *= k;
            a.life *= k;
        }
    }

    // ------------------------------------------------------------------ before movement
    fn pre(&mut self, sim: &mut Sim, input: &InputFrame, dt: f32, events: &mut Vec<SimEvent>) -> BTreeMap<EntityId, InputFrame> {
        let d = data();
        self.relive(sim);
        let mut out = BTreeMap::new();
        if let Some(c) = input.cmd {
            self.command(sim, c, events);
        }
        if input.pressed & (crate::input::buttons::PRIMARY | crate::input::buttons::INTERACT | crate::input::buttons::DODGE) != 0
        {
            trials::again(self);
        }
        if let Some(hid) = self.hero_id {
            self.hero_input(sim, hid, input, &mut out, events);
        }
        if !self.party.is_empty() {
            party::member_inputs(self, sim, &mut out, events);
        }
        if !self.npcs.is_empty() {
            scene::npc_inputs(self, sim, dt, &mut out);
        }
        // Every living hero (one, or a party's): each monster goes for the nearest.
        let heroes: Vec<(Vec3, f32)> = self.living_heroes(sim).into_iter().map(|(_, f, r)| (f, r)).collect();
        let nearest = |feet: Vec3| -> Option<usize> {
            (0..heroes.len()).min_by(|a, b| flat(heroes[*a].0 - feet).length().total_cmp(&flat(heroes[*b].0 - feet).length()))
        };
        let hero = heroes.first().copied();
        let speed_k = self.difficulty(&sim.config).enemy_speed;
        // A level's boss keeps to its room by the way down: it doesn't step out of it, and lets a
        // hero who leaves it go. One met anywhere else left the way down sealed and an empty room
        // by it. (A leap can still take it out: then it walks home, or is there once nobody looks.)
        let lair = self.level.as_deref().and_then(|lv| Some((lv.boss?, lv.layout.rooms[lv.layout.exit].rect)));
        let left_lair = lair.filter(|(_, room)| {
            hero.is_some() && heroes.iter().all(|(hf, _)| !room.shrink(-0.6).contains(Vec2::new(hf.x, hf.z)))
        });
        // Levels: monsters chase the hero around walls along a flow field (one per hero).
        let flows: Vec<_> = heroes
            .iter()
            .map(|(hf, _)| match self.level.as_mut() {
                Some(lv) => lv.hero_flow(sim, &self.actors, *hf).zip(lv.nav.clone()),
                None => None,
            })
            .collect();
        let ids: Vec<EntityId> = self.actors.iter().filter(|(_, a)| a.brain.is_some()).map(|(id, _)| *id).collect();
        // Waking up: packs aggro together.
        let mut woke = Vec::new();
        for id in &ids {
            let Some((feet, _)) = feet_of(sim, *id) else { continue };
            let Some((hf, _)) = nearest(feet).map(|k| heroes[k]) else { continue };
            let a = &self.actors[id];
            let b = a.brain.as_ref().unwrap();
            let range = if b.asleep { WAKE_RANGE } else { AGGRO_RANGE };
            if !a.dead && a.tricks.under.is_none() && !b.aggro && flat(hf - feet).length() < range {
                woke.push((a.pack, feet));
            }
        }
        self.sleepers(sim, &ids);
        // (One of them calls out.)
        let mut called = Vec::new();
        for (pack, at) in woke {
            if !called.contains(&pack) {
                called.push(pack);
                let one = ids.iter().find(|id| self.actors[id].pack == pack && self.actors[id].boss.is_none());
                events.extend(one.and_then(|id| self.cry(sim, *id, 0.8, 1.0)));
            }
            for id in &ids {
                let Some((feet, _)) = feet_of(sim, *id) else { continue };
                let a = self.actors.get_mut(id).unwrap();
                if a.pack == pack && flat(feet - at).length() < PACK_RANGE.max(AGGRO_RANGE) {
                    a.brain.as_mut().unwrap().aggro = true;
                }
            }
        }
        let mut burst = Vec::new();
        // (Fallen heroes count too: the camera is still on them.)
        let ids_of = self.hero_id.into_iter().chain(self.party.iter().filter_map(|m| m.id));
        let watched: Vec<Vec3> = ids_of.filter_map(|id| feet_of(sim, id)).map(|f| f.0).collect();
        for id in ids {
            let Some((feet, _)) = feet_of(sim, id) else { continue };
            let room = lair.filter(|l| l.0 == id).map(|l| l.1);
            let strayed = room.is_some_and(|r| !r.contains(Vec2::new(feet.x, feet.z)));
            if strayed && left_lair.is_some() && watched.iter().all(|w| flat(*w - feet).length() > SLEEP_RANGE) {
                let home = self.actors[&id].brain.as_ref().unwrap().home;
                sim.set_position(id, home);
                continue;
            }
            let a = &self.actors[&id];
            if a.tricks.under.is_some() {
                continue;
            }
            let asleep = !a.dead
                && a.cast.is_none()
                && !a.brain.as_ref().is_some_and(|b| b.aggro)
                && !watched.is_empty()
                && watched.iter().all(|w| flat(*w - feet).length() > SLEEP_RANGE);
            if let Some(ch) = sim.state.entities.get_mut(id).and_then(|e| e.character.as_mut()) {
                ch.dormant = asleep;
            }
            if asleep {
                continue;
            }
            // One in a wall (born or thrown there) falls for ever and stays where it is: out beside it.
            let falls = sim.state.entities.get(id).and_then(|e| e.character.as_ref()).map_or(0.0, |c| c.air_time);
            if falls > 1.2 && feet.y > -1.5 && !self.actors[&id].dead {
                let open = self.level.as_ref().and_then(|l| l.nav.as_ref()).and_then(|n| Some(n.center(n.nearest_open(feet)?)));
                let home = self.actors[&id].brain.as_ref().unwrap().home;
                sim.set_position(id, open.unwrap_or(home) + Vec3::Y * 0.05);
                continue;
            }
            let target = nearest(feet);
            let hero = target.map(|k| heroes[k]);
            let flow = target.and_then(|k| flows[k].clone());
            let a = self.actors.get_mut(&id).unwrap();
            let mut inp = InputFrame::default();
            if left_lair.is_some_and(|(boss, _)| boss == id) {
                a.brain.as_mut().unwrap().aggro = false;
            }
            if !a.dead && !a.frozen() && a.cast.is_none() && a.tricks.stands() {
                let options: Vec<SkillOption> =
                    a.skills.iter().map(|s| SkillOption { id: *s, def: d.skill(*s), ready: a.cooldown(*s) <= 0.0 }).collect();
                let reach = a.radius + hero.map(|h| h.1).unwrap_or(0.4);
                let dec = a.brain.as_mut().unwrap().think(feet, hero.map(|h| h.0), reach, &options, &mut sim.state.rng, dt);
                inp.move_dir = dec.move_dir;
                if let (Some((field, grid)), data::Archetype::Runner, true) =
                    (&flow, a.brain.as_ref().unwrap().arch, dec.move_dir != Vec2::ZERO)
                {
                    let was = sim
                        .state
                        .entities
                        .get(id)
                        .and_then(|e| e.character.as_ref())
                        .map_or(Vec2::ZERO, |c| Vec2::new(c.vel.x, c.vel.z).normalize_or_zero());
                    inp.move_dir = tricks::way_out(feet, was, field, grid).unwrap_or(dec.move_dir);
                }
                if let (Some((field, grid)), Some((hf, _))) = (&flow, hero) {
                    let to = flat(hf - feet);
                    let mv = Vec3::new(inp.move_dir.x, 0.0, inp.move_dir.y);
                    let chasing = mv.length() > 0.1 && to.length() > 1.6 && mv.normalize().dot(to.normalize()) > 0.3;
                    if chasing && !grid.clear(feet, hf) {
                        if let Some(d) = field.dir(grid, feet) {
                            inp.move_dir = glam::Vec2::new(d.x, d.z) * mv.length().min(1.0);
                        }
                    }
                }
                if let Some(r) = room {
                    let (at, next) = (Vec2::new(feet.x, feet.z), Vec2::new(feet.x, feet.z) + inp.move_dir);
                    if !strayed {
                        // Up to its door and no farther.
                        let inside = next.clamp(r.min, r.max) - at;
                        inp.move_dir = inside.clamp_length_max(inp.move_dir.length());
                    } else if left_lair.is_some() {
                        let home = a.brain.as_ref().unwrap().home - feet;
                        inp.move_dir = Vec2::new(home.x, home.z).normalize_or_zero();
                    }
                }
                // Wandering, a monster with a captured walk strolls at the walk's own pace, so its
                // feet keep to the ground (giving chase, it runs flat out: a run loop keeps up).
                let wandering = !strayed && !a.brain.as_ref().is_some_and(|b| b.aggro) && inp.move_dir.length() > 0.01;
                let pace = sim.state.entities.get(id).and_then(|e| e.character.as_ref()).and_then(|c| c.puppet.as_deref());
                if let Some(p) = pace.and_then(crate::clips::walk_pace).filter(|_| wandering) {
                    let top = sim.config.movement.speed * a.speed * a.sheet.move_speed * speed_k;
                    let m = inp.move_dir.length();
                    inp.move_dir *= (p / top.max(0.1)).clamp(m * 0.6, m * 1.6) / m;
                }
                if let Some((skill, target)) = dec.cast {
                    skills::try_cast(self, sim, id, skill, target);
                }
                if dec.detonate {
                    burst.push(id);
                }
            }
            let a = &self.actors[&id];
            let chill = a.ailments.chill.0;
            if let Some(ch) = sim.state.entities.get_mut(id).and_then(|e| e.character.as_mut()) {
                ch.heavy = a.immovable;
                ch.haste = a.speed * a.sheet.move_speed * speed_k * (1.0 - chill) - 1.0;
                ch.slow = if a.dead || a.frozen() || a.cast.is_some() || !a.tricks.stands() { 1.0 } else { 0.0 };
                let turned = hero.and_then(|h| tricks::guard_face(a, ch.facing, h.0 - feet, dt));
                ch.face = a.cast.as_ref().map(|c| yaw_of(c.dir)).or(turned);
            }
            out.insert(id, inp);
        }
        // Bombers that reached you.
        for id in burst {
            self.kill(sim, id, events);
        }
        // Skills that move their user (leaps, dashes, charges).
        let casting: Vec<EntityId> = self.actors.iter().filter(|(_, a)| a.cast.is_some()).map(|(id, _)| *id).collect();
        for id in casting {
            skills::steer_cast(self, sim, id);
        }
        out
    }

    pub(crate) fn hero_input(
        &mut self,
        sim: &mut Sim,
        hid: EntityId,
        input: &InputFrame,
        out: &mut BTreeMap<EntityId, InputFrame>,
        events: &mut Vec<SimEvent>,
    ) {
        let d = data();
        let Some((feet, _)) = feet_of(sim, hid) else { return };
        let facing = sim.state.entities.get(hid).and_then(|e| e.character.as_ref()).map(|c| c.facing).unwrap_or(0.0);
        let Some(a) = self.actors.get(&hid) else { return };
        if a.dead {
            out.insert(hid, InputFrame::default());
            if let Some(ch) = sim.state.entities.get_mut(hid).and_then(|e| e.character.as_mut()) {
                ch.slow = 1.0;
            }
            return;
        }
        let frozen = a.frozen();
        let aim = input.aim.map(flat).unwrap_or(feet + Vec3::new(facing.sin(), 0.0, facing.cos()) * 4.0);
        let aim = Vec3::new(aim.x, feet.y, aim.z);
        // Dodge: cancels whatever you were doing.
        if input.just(buttons::DODGE) && a.dodge_cd <= 0.0 && !frozen {
            let mv = Vec3::new(input.move_dir.x, 0.0, input.move_dir.y);
            let dir = if mv.length() > 0.2 { mv.normalize() } else { Vec3::new(facing.sin(), 0.0, facing.cos()) };
            let recovery = DODGE_RECOVERY / a.sheet.dodge_recovery.max(0.2);
            let a = self.actors.get_mut(&hid).unwrap();
            a.cast = None;
            a.queued = None;
            a.iframes = DODGE_TIME + 0.06;
            a.dodge_cd = recovery;
            if let Some(ch) = sim.state.entities.get_mut(hid).and_then(|e| e.character.as_mut()) {
                ch.dash_vel = dir * DODGE_SPEED;
                ch.dash_time = DODGE_TIME;
                ch.dash_roll = true;
                ch.face = Some(yaw_of(dir));
            }
            events.push(SimEvent::Roll { pos: feet });
        }
        // Potion: a big heal over a moment.
        if input.just(buttons::POTION) && self.hero.potions > 0 {
            let a = self.actors.get_mut(&hid).unwrap();
            if a.life < a.sheet.life_max {
                self.hero.potions -= 1;
                let was = a.life;
                a.life = (a.life + a.sheet.life_max * POTION * a.sheet.potion).min(a.sheet.life_max);
                let heal = a.life - was;
                self.float(feet + Vec3::Y * 2.0, heal, FloatKind::Heal);
                events.push(SimEvent::Potion { pos: feet });
            }
        }
        // A channel that waits its turn is given up with its button; a frozen hero gives up whatever waits.
        let gone = |q: &(u16, Vec3, u32)| frozen || d.skill(q.0).behavior == Behavior::Channel && !input.down(q.2);
        if let Some(a) = self.actors.get_mut(&hid).filter(|a| a.queued.as_ref().is_some_and(gone)) {
            a.queued = None;
        }
        // Skills: a fresh press wins over a held button; held buttons keep repeating.
        let slots = [buttons::PRIMARY, buttons::SECONDARY, buttons::SKILL3, buttons::SKILL4, buttons::SKILL5, buttons::SKILL6];
        let body = sim.state.entities.get(hid).and_then(|e| e.character.as_ref());
        let dodging = body.is_some_and(|c| c.dash_time > 0.0 && c.dash_roll);
        let free = |g: &Game| !dodging && g.actors[&hid].cast.is_none();
        if free(self) {
            skills::cast_queued(self, sim, hid);
        }
        let want = slots.iter().position(|b| input.just(*b)).or_else(|| slots.iter().position(|b| input.down(*b)));
        if let Some(slot) = want.filter(|_| !frozen)
            && let Some(skill) = d.skill_id(&self.hero.bar[slot])
        {
            // No press is lost: one that comes while the hero is busy waits (`skills::gives_way`), but for the
            // same skill again early in it, or a tap too many would do it twice.
            let again = |c: &combat::Cast| c.skill == skill && c.dur - c.t >= c.dur * 0.45;
            if free(self) {
                if skills::try_cast(self, sim, hid, skill, aim)
                    && let Some(c) = self.actors.get_mut(&hid).and_then(|a| a.cast.as_mut())
                {
                    c.button = slots[slot];
                }
            } else if input.just(slots[slot])
                && !self.actors[&hid].cast.as_ref().is_some_and(again)
                && skills::ready(self, sim, hid, skill)
            {
                self.actors.get_mut(&hid).unwrap().queued = Some((skill, aim, slots[slot]));
            }
        }
        // Channels last while their button is held.
        let channel_released = self.actors[&hid]
            .cast
            .as_ref()
            .is_some_and(|c| d.skill(c.skill).behavior == Behavior::Channel && c.button != 0 && !input.down(c.button));
        if channel_released {
            self.actors.get_mut(&hid).unwrap().cast = None;
        }
        let a = &self.actors[&hid];
        let def = a.cast.as_ref().map(|c| d.skill(c.skill));
        let stand = input.down(buttons::FOCUS);
        if let Some(ch) = sim.state.entities.get_mut(hid).and_then(|e| e.character.as_mut()) {
            ch.haste = a.sheet.move_speed * (1.0 - a.ailments.chill.0) - 1.0;
            ch.slow = match (def, &a.cast) {
                _ if frozen => 1.0,
                (Some(def), Some(c)) => match def.behavior {
                    Behavior::Dash | Behavior::Leap | Behavior::Charge => 0.0,
                    Behavior::Channel => 0.45,
                    _ if stand => 1.0,
                    _ if !c.fired => 0.72,
                    _ => 0.35,
                },
                _ => 0.0,
            };
            let channeling = def.is_some_and(|d| d.behavior == Behavior::Channel);
            if !(ch.dash_time > 0.0 && ch.dash_roll) {
                ch.face = if channeling { None } else { a.cast.as_ref().map(|c| yaw_of(c.dir)) };
            }
        }
        let mut movement = if frozen { InputFrame::default() } else { *input };
        // The primary skill already consumed this attack; the character controller must
        // not also throw a demo bomb or fire its blaster.
        movement.held &= !buttons::PRIMARY;
        movement.pressed &= !buttons::PRIMARY;
        out.insert(hid, movement);
    }

    // ------------------------------------------------------------------ after physics
    fn post(&mut self, sim: &mut Sim, dt: f32, raw_dt: f32, events: &mut Vec<SimEvent>) {
        self.time += dt;
        // Arriving counts once: for the bounty the hero came with, not for the one that follows it too. (And there, not
        // in the tick they leave: what it pays would stay behind.)
        if matches!(self.place, Place::Level(_)) && self.travel.is_none() {
            let (new, by_omen) = (std::mem::take(&mut self.new_depth), std::mem::take(&mut self.by_omen));
            let way = by_omen && self.hero.bounty.is_some_and(|b| b.deed == bounty::Deed::Way);
            let deed = if way { Some(bounty::Deed::Way) } else { new.then_some(bounty::Deed::Level) };
            if let Some((deed, (at, _))) = deed.zip(self.hero_id.and_then(|h| feet_of(sim, h))) {
                self.did(sim, deed, at, events);
            }
        }
        self.first_bounty(sim);
        // Casts: land hits, finish, start the buffered one.
        let ids: Vec<EntityId> = self.actors.keys().copied().collect();
        for id in &ids {
            match self.member_of(*id) {
                Some(i) => self.with_member(sim, i, |g, sim| skills::advance_cast(g, sim, *id, dt, events)),
                None => skills::advance_cast(self, sim, *id, dt, events),
            }
        }
        skills::update_shots(self, sim, dt, events);
        skills::update_effects(self, sim, dt, events);
        self.power_tick(sim, dt, events);
        self.tick_monster_powers(sim, dt);
        self.tick_tricks(sim, dt, events);
        self.update_bosses(sim, events);
        self.update_loot(sim, dt, events);
        for i in 0..self.party.len() {
            self.with_member(sim, i, |g, sim| g.pickups(sim, dt, events));
            self.look_after(sim, i);
        }
        // Ailments, regeneration, timers.
        for id in &ids {
            match self.member_of(*id) {
                Some(i) => self.with_member(sim, i, |g, sim| g.tick_actor(sim, *id, dt, events)),
                None => self.tick_actor(sim, *id, dt, events),
            }
        }
        // Deaths: topple, sink, vanish; the hero gets back up in a moment.
        let mut gone = Vec::new();
        for (id, a) in self.actors.iter_mut() {
            if a.dead {
                a.death_t += dt;
                if a.team != Team::Hero && a.death_t > corpse_time(sim, *id) {
                    gone.push(*id);
                }
            }
        }
        for id in gone {
            self.actors.remove(&id);
            sim.despawn(id);
        }
        self.respawn_tick(sim, dt);
        for i in 0..self.party.len() {
            self.with_member(sim, i, |g, sim| g.respawn_tick(sim, dt));
        }
        // Animation state for every actor.
        for id in self.actors.keys().copied().collect::<Vec<_>>() {
            self.pose_actor(sim, id);
        }
        // Floating numbers and banners run on real time.
        for f in &mut self.floaters {
            f.age += raw_dt;
            f.pos.y += raw_dt * (1.4 - f.age).max(0.2);
        }
        self.floaters.retain(|f| f.age < f.life());
        for words in self.party.iter_mut().map(|m| &mut m.words).chain([&mut self.words]) {
            // (With more to say, a line is there as long as it takes to read.)
            let more = words.len() > 1;
            let Some((_, t)) = words.front_mut() else { continue };
            *t = if more { t.min(TO_READ) } else { *t } - raw_dt;
            if *t <= 0.0 {
                words.pop_front();
            }
        }
        // (Everybody's waits for the hero's own to be over.)
        if let Some((_, t)) = self.message.as_mut().filter(|_| self.words.is_empty()) {
            *t -= raw_dt;
            if *t <= 0.0 {
                self.message = None;
            }
        }
        self.hitstop = (self.hitstop - raw_dt).max(0.0);
        self.gib_load = (self.gib_load - 30.0 * dt).max(0.0);
        self.tick_streak(sim, dt, events);
        self.crowd_disperses();
        self.shake *= (-9.0 * raw_dt).exp();
        self.level_flash += raw_dt;
        self.party.iter_mut().for_each(|m| m.level_flash += raw_dt);
        if matches!(self.place, Place::Level(_)) {
            // (Everybody's time goes on, whoever's end is told.)
            let mut told = self.hero.plays(raw_dt);
            for m in &mut self.party {
                told |= m.hero.plays(raw_dt);
            }
            if told {
                events.push(SimEvent::sound("course.finish", self.hero_id.and_then(|h| sim.feet(h)).unwrap_or(self.spawn)));
            }
        }
        scene::update_arena(self, sim, dt);
        // (On the wall clock, not the slowed time of a heavy hit: a round ends by it.)
        trials::update(self, sim, raw_dt);
        mechanics::update_level(self, sim, dt, events);
        scene::update_npcs(self, sim, dt, events);
        hall::update(self, sim, dt);
        for i in 0..self.party.len() {
            if self.party[i].inv_cache.is_none() {
                self.with_member(sim, i, |g, _| g.view_bags());
            }
        }
        if self.inv_cache.is_none() {
            self.view_bags();
        }
    }

    /// An actor's animation for this tick: the swing of its cast, its fall.
    pub(crate) fn pose_actor(&self, sim: &mut Sim, id: EntityId) {
        let d = data();
        let Some(a) = self.actors.get(&id) else { return };
        let Some(ch) = sim.state.entities.get_mut(id).and_then(|e| e.character.as_mut()) else { return };
        match &a.cast {
            Some(c) => {
                let def = d.skill(c.skill);
                let t = if def.behavior == Behavior::Channel {
                    // Spinning: one turn per pulse.
                    ((c.t - c.hit_at).max(0.0) / def.interval.max(0.05)).fract()
                } else {
                    (c.t / c.dur.max(1e-3)).clamp(0.0, 1.0)
                };
                // A look may swing its own move for the skill (one per combo swing).
                let (anim, side) = ch
                    .puppet
                    .as_deref()
                    .and_then(|p| crate::moves::attack_move(p, &def.key, c.combo, c.side))
                    .unwrap_or((def.anim, c.side));
                // (When it strikes, of the whole: a monster may wind up for longer than the skill says.)
                let hit = if def.behavior == Behavior::Channel { def.hit } else { c.hit_at / c.dur.max(1e-3) };
                ch.anim.set_action(anim, t, hit, side);
                ch.anim.lift = if def.behavior == Behavior::Leap {
                    let start = c.dur * 0.15;
                    let p = ((c.t - start) / (c.hit_at - start).max(1e-3)).clamp(0.0, 1.0);
                    (p * std::f32::consts::PI).sin() * 1.5
                } else {
                    0.0
                };
                // A biped with a captured attack for the skill plays it over the move, timed
                // so the clip's strike lands on the hit (not channels and leaps: they keep
                // their moves).
                let attack = ch
                    .puppet
                    .as_deref()
                    .filter(|p| p.body == crate::puppet::BodyPlan::Biped)
                    .filter(|_| !matches!(def.behavior, Behavior::Channel | Behavior::Leap))
                    .and_then(|p| crate::clips::attack_clip(p, &def.key, c.combo));
                if let Some((clip, strike)) = attack {
                    // Nearly its own speed: a short clip starts late (the move winds up
                    // first), a long one part-way in, so the strike still lands on the hit.
                    let rate = (strike / c.hit_at.max(0.05)).clamp(0.8, 1.6);
                    let at = (c.t - c.hit_at) * rate + strike;
                    let left = crate::clips::with(clip, |k| k.dur - crate::clips::FADE / 3.0 - at).unwrap_or(0.0);
                    if at >= 0.0 && left > 0.0 && (ch.anim.clip != clip || (ch.anim.clip_t - at).abs() > 0.15) {
                        ch.anim.replay_clip(clip, crate::clips::ONCE | crate::clips::QUICK, rate);
                        ch.anim.clip_t = at;
                    }
                }
            }
            None => {
                ch.anim.set_action(crate::moves::MoveId::NONE, 0.0, 0.0, 1.0);
                ch.anim.lift = 0.0;
                // The cast is over: a captured attack gives way (a walk takes over from it).
                if ch.puppet.as_deref().is_some_and(|p| crate::clips::is_attack(p, ch.anim.clip)) {
                    ch.anim.stop_clip();
                }
            }
        }
        // (Called back, or out of the ground: it gets up.)
        let rise = a.tricks.rise / tricks::RISE;
        ch.anim.down = if a.dead { (a.death_t / 0.9).min(1.0) } else { rise.clamp(0.0, 1.0) * 0.5 };
        // A monster with a captured fall dies with it: down as it falls (the clip lays the
        // body down, no topple), then sinking as a toppled one does before it clears.
        let fall = (a.team != Team::Hero)
            .then(|| ch.puppet.as_deref().filter(|p| p.body == crate::puppet::BodyPlan::Biped).and_then(crate::clips::death_clip))
            .flatten();
        if let (true, Some((clip, rate, land))) = (a.dead, fall) {
            if ch.anim.clip != clip {
                ch.anim.play_clip(clip, crate::clips::QUICK, rate);
            }
            ch.anim.down =
                if a.death_t < land { 0.5 * a.death_t / land } else { 0.5 + 0.5 * ((a.death_t - land) / CORPSE_SINK).min(1.0) };
        }
        // The hero falls with a captured death and lies still until rising again (monsters
        // topple: their bodies have to clear quickly).
        if a.team == Team::Hero && ch.puppet.as_ref().is_none_or(|p| p.body == crate::puppet::BodyPlan::Biped) {
            // Their character's falls, in turn (the count already includes this death).
            let falls = self.hero_deaths(&d);
            let death = crate::clips::find_cached(falls[(self.hero.deaths as usize).saturating_sub(1) % falls.len()]);
            if a.dead && death != 0 && ch.anim.clip != death {
                ch.anim.play_clip(death, 0, 1.0);
            } else if !a.dead && falls.iter().any(|d| crate::clips::find_cached(d) == ch.anim.clip) {
                ch.anim.stop_clip();
            }
            if a.dead && death != 0 {
                // Lying where it fell (the procedural sink is for bodies that clear).
                ch.anim.down = ch.anim.down.min(0.5);
            }
        }
    }

    /// An actor's clocks that run by themselves: flashes, dodges, cooldowns, combos.
    pub(crate) fn clock_actor(&mut self, id: EntityId, dt: f32) {
        let Some(a) = self.actors.get_mut(&id) else { return };
        a.flash = (a.flash - dt).max(0.0);
        a.iframes = (a.iframes - dt).max(0.0);
        a.dodge_cd = (a.dodge_cd - dt).max(0.0);
        for c in &mut a.cooldowns {
            c.1 = (c.1 - dt).max(0.0);
        }
        if a.cast.is_none() {
            a.combo_timer = (a.combo_timer - dt).max(0.0);
        }
    }

    fn tick_actor(&mut self, sim: &mut Sim, id: EntityId, dt: f32, events: &mut Vec<SimEvent>) {
        self.clock_actor(id, dt);
        let Some(a) = self.actors.get_mut(&id) else { return };
        let mut buffs_changed = false;
        for b in &mut a.buffs {
            b.time -= dt;
        }
        a.buffs.retain(|b| {
            let keep = b.time > 0.0;
            buffs_changed |= !keep;
            keep
        });
        if a.dead {
            return;
        }
        let ail = &mut a.ailments;
        ail.freeze = (ail.freeze - dt).max(0.0);
        ail.chill.1 = (ail.chill.1 - dt).max(0.0);
        if ail.chill.1 <= 0.0 {
            ail.chill.0 = 0.0;
        }
        ail.shock.1 = (ail.shock.1 - dt).max(0.0);
        if ail.shock.1 <= 0.0 {
            ail.shock.0 = 0.0;
        }
        // What eats at it most is what fells it, and whoever laid that on gets the kill (also in the tick it
        // burns out).
        let worst = ail.worst();
        let mut dot = 0.0;
        let mut eats: Vec<(EntityId, f32)> = Vec::new();
        for x in [&mut ail.ignite, &mut ail.bleed].into_iter().chain(&mut ail.poison).filter(|x| x.time > 0.0) {
            dot += x.dps * dt;
            x.time -= dt;
            let Some(by) = x.source else { continue };
            match eats.iter_mut().find(|e| e.0 == by) {
                Some(e) => e.1 += x.dps,
                None => eats.push((by, x.dps)),
            }
        }
        ail.poison.retain(|p| p.time > 0.0);
        let killer = eats.into_iter().reduce(|a, b| if b.1 > a.1 { b } else { a }).map(|e| e.0);
        a.life -= dot * a.sheet.taken;
        a.life = (a.life + a.sheet.life_regen * dt).min(a.sheet.life_max);
        a.mana = (a.mana + a.sheet.mana_regen * dt).min(a.sheet.mana_max);
        if a.life <= 0.0 {
            a.last_hit = killer.or(a.last_hit);
            a.last_blow = worst;
            self.kill(sim, id, events);
        }
        if buffs_changed {
            self.refresh_actor(sim, id);
        }
    }

    /// Lands a hit on `target` from `from` (for knockback). Returns the damage dealt.
    pub(crate) fn hit(&mut self, sim: &mut Sim, target: EntityId, dmg: &Damage, from: Vec3, events: &mut Vec<SimEvent>) -> f32 {
        let diff = sim.config.difficulty.clone();
        let Some((feet, height)) = feet_of(sim, target) else { return 0.0 };
        let facing = sim.state.entities.get(target).and_then(|e| e.character.as_ref()).map_or(0.0, |c| c.facing);
        let Some(t) = self.actors.get_mut(&target) else { return 0.0 };
        if t.dead || t.iframes > 0.0 || t.tricks.under.is_some() {
            return 0.0;
        }
        let head = feet + Vec3::Y * (height + 0.3);
        if t.team == Team::Hero && dmg.attack {
            let rng = &mut sim.state.rng;
            if rng.f32() * 100.0 < t.sheet.evasion {
                self.float_text(head, crate::t!("float.evade"));
                return 0.0;
            }
            if rng.f32() * 100.0 < t.sheet.block {
                let nova = t.power(powers::PowerKind::BlockNova);
                self.float_text(head, crate::t!("float.block"));
                events.push(SimEvent::Block { pos: feet });
                if let Some(p) = nova {
                    self.block_nova(sim, target, feet, p, events);
                }
                return 0.0;
            }
        }
        // The attacker's powers: crits freeze (and hit frozen things harder).
        if let Some(l) = self.level.as_mut() {
            l.fought_at.get_or_insert(l.time);
        }
        let mut dmg = std::borrow::Cow::Borrowed(dmg);
        let src_powers = dmg.source.and_then(|s| self.actors.get(&s)).map(|s| s.powers.clone()).unwrap_or_default();
        let Some(t) = self.actors.get_mut(&target) else { return 0.0 };
        if dmg.crit {
            if let Some(p) = powers::combined(&src_powers, powers::PowerKind::FrostCrits) {
                if t.frozen() {
                    dmg.to_mut().amount.iter_mut().for_each(|x| *x *= 1.0 + p.a / 100.0);
                }
            }
        }
        let dmg = dmg.as_ref();
        let mut parts = mitigate(dmg, t);
        // A shield held up in front of it takes most of the blow, and what comes with it.
        let past = tricks::past_guard(t, facing, feet, from);
        let guarded = past < 1.0;
        parts.iter_mut().for_each(|x| *x *= past);
        if let Some(p) = t.power(powers::PowerKind::StandFirm).filter(|_| t.cast.is_some()) {
            parts.iter_mut().for_each(|x| *x *= (1.0 - p.a / 100.0).max(0.0));
        }
        let mut total: f32 = parts.iter().sum();
        if let Some(p) = t.power(powers::PowerKind::ManaShield) {
            let absorb = (total * p.a / 100.0).min(t.mana);
            t.mana -= absorb;
            total -= absorb;
        }
        t.life -= total;
        t.flash = 0.12;
        t.last_hit = dmg.source;
        t.last_blow = dmg.blow();
        if let Some(b) = &mut t.brain {
            b.aggro = true;
        }
        let life_max = t.sheet.life_max.max(1.0);
        let boss = t.rarity == Rarity::Unique;
        let say_so = guarded && t.tricks.said <= 0.0;
        if say_so {
            t.tricks.said = 0.7;
        }
        // Ailments.
        let rng = &mut sim.state.rng;
        // (What is taken off each of their hurts is taken off a wound's as well, as it goes on hurting: once, then.)
        let am = dmg.ailment_mult.max(0.1) / t.sheet.taken.max(0.05);
        if parts[0] > 0.0 && rng.f32() < dmg.ailment[0] {
            let dps = parts[0] * 0.7 / 4.0 * am;
            if dps > t.ailments.bleed.dps || t.ailments.bleed.time <= 0.0 {
                t.ailments.bleed = Dot { dps, time: 4.0, source: dmg.source };
            }
        }
        if parts[1] > 0.0 && rng.f32() < dmg.ailment[1] {
            let dps = parts[1] * 0.9 / 4.0 * am;
            if dps > t.ailments.ignite.dps || t.ailments.ignite.time <= 0.0 {
                t.ailments.ignite = Dot { dps, time: 4.0, source: dmg.source };
            }
        }
        if parts[2] > 0.0 {
            let amount = (parts[2] / life_max * 3.0).clamp(0.12, 0.5);
            t.ailments.chill = (t.ailments.chill.0.max(amount), 2.0);
            if rng.f32() < dmg.ailment[2] || parts[2] >= 0.2 * life_max {
                let time = (0.5 + parts[2] / life_max * 2.0).min(1.8) * if boss { 0.35 } else { 1.0 };
                t.ailments.freeze = t.ailments.freeze.max(time);
                if let Some(c) = &t.cast {
                    if !c.fired {
                        t.cast = None;
                    }
                }
            }
        }
        if dmg.crit && src_powers.iter().any(|p| p.kind == powers::PowerKind::FrostCrits) {
            t.ailments.freeze = t.ailments.freeze.max(if boss { 0.4 } else { 1.2 });
            if t.cast.as_ref().is_some_and(|c| !c.fired) {
                t.cast = None;
            }
        }
        if let Some(p) = powers::combined(&src_powers, powers::PowerKind::Execute) {
            if !boss && t.life > 0.0 && t.life < life_max * p.a / 100.0 {
                t.life = 0.0;
            }
        }
        if parts[3] > 0.0 && rng.f32() < dmg.ailment[3] {
            let amount = (parts[3] / life_max * 2.0).clamp(0.1, 0.5);
            t.ailments.shock = (t.ailments.shock.0.max(amount), 4.0);
        }
        if parts[4] > 0.0 && rng.f32() < dmg.ailment[4] && t.ailments.poison.len() < 25 {
            t.ailments.poison.push(Dot { dps: parts[4] * 0.3 / 2.0 * am, time: 2.0, source: dmg.source });
        }
        // Frozen on ice: one more hit and they shatter.
        let shattered =
            t.team == Team::Monster && !boss && t.life > 0.0 && t.frozen() && self.level.as_ref().is_some_and(|l| l.on_ice(feet));
        if shattered {
            t.life = 0.0;
        }
        let team = t.team;
        let immovable = t.immovable || boss || guarded || t.has_power(powers::PowerKind::StandFirm);
        let killed = t.life <= 0.0;
        let kind = if dmg.crit { FloatKind::Crit(dmg.main_element() as u8) } else { FloatKind::Damage(dmg.main_element() as u8) };
        self.float(head, total, kind);
        if say_so {
            self.float_text(head + Vec3::Y * 0.35, crate::t!("float.block"));
            events.push(SimEvent::Block { pos: feet + flat(from - feet).normalize_or_zero() * 0.5 });
        }
        if shattered {
            self.float_text(head + Vec3::Y * 0.4, crate::t!("float.shatter"));
            events.push(SimEvent::Break { pos: feet + Vec3::Y * 0.6 });
        }
        // Knockback and flinch.
        let dir = flat(feet - from).normalize_or(Vec3::X);
        if let Some(ch) = sim.state.entities.get_mut(target).and_then(|e| e.character.as_mut()) {
            if !immovable && dmg.knockback > 0.0 {
                ch.impulse += dir * dmg.knockback * if team == Team::Hero { 0.6 } else { 1.0 };
                if dmg.knockback >= 2.0 && team != Team::Hero {
                    ch.stun = ch.stun.max(0.18);
                }
            }
            ch.anim.hit(dir, 0.5 + 0.25 * dmg.knockback.min(4.0) + if dmg.crit { 0.5 } else { 0.0 });
        }
        // The attacker: leech and on-hit gains; the hero's hits stop time a little.
        if let Some(src) = dmg.source {
            let gain = data().skill(dmg.skill).mana_gain;
            if let Some(s) = self.actors.get_mut(&src) {
                if !s.dead {
                    s.life = (s.life + s.sheet.life_on_hit + total * s.sheet.life_leech).min(s.sheet.life_max);
                    s.mana = (s.mana + s.sheet.mana_on_hit + gain).min(s.sheet.mana_max);
                }
                if s.team == Team::Hero {
                    let d = data();
                    let def = d.skill(dmg.skill);
                    let stop = def.hitstop * if dmg.crit { 1.7 } else { 1.0 } * diff.hitstop;
                    self.hitstop = self.hitstop.max(stop);
                    self.shake = (self.shake + def.shake * 0.5 * diff.shake).min(1.5);
                }
            }
        }
        if team == Team::Hero {
            self.shake = (self.shake + (total / life_max * 2.0).min(0.6) * diff.shake).min(1.5);
        }
        self.prick(sim, target, dmg, events);
        // (As hard as it would be on the first level: how a blow looks and sounds says what it did, at any depth.)
        let of_one = match team {
            Team::Hero => 70.0 / life_max,
            _ => monster_life(1) / monster_life(self.actors.get(&target).map_or(1, |t| t.level)),
        };
        events.push(SimEvent::Strike {
            pos: feet + Vec3::Y * height * 0.6,
            power: total * of_one,
            element: dmg.main_element() as u8,
            crit: dmg.crit,
        });
        // A blow that hurts is heard from who takes it.
        if team == Team::Hero && !killed && total >= life_max * 0.07 {
            events.push(self.groan(target, "hurt", feet));
        }
        if killed {
            // A crushing blow bursts it apart.
            if team == Team::Monster && (dmg.crit || total >= life_max * 0.6 || shattered) {
                self.gibs(sim, target, feet, height, from, (total / life_max).min(2.0));
            }
            self.kill(sim, target, events);
        }
        total
    }

    /// Thorns: whoever strikes `target` from close by has so much of it back, past any armour. (Nothing comes
    /// of it on either side but the wound.)
    fn prick(&mut self, sim: &mut Sim, target: EntityId, dmg: &Damage, events: &mut Vec<SimEvent>) {
        let back = self.actors.get(&target).map_or(0.0, |t| t.sheet.thorns);
        let Some(src) = dmg.source.filter(|s| back > 0.0 && dmg.melee && *s != target) else { return };
        let Some((feet, height)) = feet_of(sim, src) else { return };
        let Some(s) = self.actors.get_mut(&src).filter(|s| !s.dead && s.within_reach()) else { return };
        (s.life, s.flash, s.last_hit) = (s.life - back, 0.12, Some(target));
        let killed = s.life <= 0.0;
        self.float(feet + Vec3::Y * (height + 0.3), back, FloatKind::Damage(0));
        if killed {
            self.kill(sim, src, events);
        }
    }

    /// Kill streaks: kills chained within 1.6 s of each other pay a bonus when the chain ends
    /// (from six kills: +3% of the chain's xp per kill past five, up to +75%).
    fn tick_streak(&mut self, sim: &mut Sim, dt: f32, events: &mut Vec<SimEvent>) {
        if self.streak.0 == 0 {
            return;
        }
        self.streak.1 -= dt;
        if self.streak.1 > 0.0 {
            return;
        }
        let (n, _, xp) = std::mem::take(&mut self.streak);
        if n < 6 {
            return;
        }
        let bonus = (xp * (0.03 * (n - 5) as f64).min(0.75)).round();
        let name = match n {
            6..=11 => "float.streak.rampage",
            12..=24 => "float.streak.massacre",
            _ => "float.streak.annihilation",
        };
        let paid = crate::t!(name, kills = n, xp = bonus);
        for i in 0..self.party.len() {
            self.with_member(sim, i, |g, sim| g.pay_streak(sim, bonus, &paid, events));
        }
        self.pay_streak(sim, bonus, &paid, events);
    }

    /// A kill streak's experience, for one hero.
    fn pay_streak(&mut self, sim: &mut Sim, bonus: f64, paid: &str, events: &mut Vec<SimEvent>) {
        let ups = self.hero.gain_xp(bonus);
        let Some((hf, _)) = self.hero_id.and_then(|h| feet_of(sim, h)) else { return };
        self.float_text(hf + Vec3::Y * 2.7, paid);
        events.push(SimEvent::Coin { pos: hf });
        if ups > 0 {
            refresh_hero(sim, self, true);
            self.level_flash = 0.0;
            events.push(SimEvent::LevelUp { pos: hf });
            self.hero_gesture(sim, Self::level_up_gesture);
        }
    }

    /// Works out anyone's numbers again after a boon or a curse: a hero's from their profile, a
    /// monster's from its base. (A hero has no base: theirs came out as one life and no mana.)
    pub(crate) fn refresh_actor(&mut self, sim: &mut Sim, id: EntityId) {
        if let Some(i) = self.member_of(id) {
            self.with_member(sim, i, |g, sim| refresh_hero(sim, g, false));
        } else if Some(id) == self.hero_id {
            refresh_hero(sim, self, false);
        } else if let Some(a) = self.actors.get_mut(&id) {
            a.recompute();
        }
    }

    /// The living hero nearest to a place: whose doing it is when a monster comes to harm there by
    /// nobody's hand.
    pub(crate) fn nearest_hero(&self, sim: &Sim, at: Vec3) -> Option<EntityId> {
        let d = |h: &(EntityId, Vec3, f32)| flat(h.1 - at).length();
        self.living_heroes(sim).into_iter().min_by(|a, b| d(a).total_cmp(&d(b))).map(|h| h.0)
    }

    /// Chunks of a monster's colours that fly from the blow and bounce about (physics bodies).
    fn gibs(&mut self, sim: &mut Sim, id: EntityId, feet: Vec3, height: f32, from: Vec3, power: f32) {
        if self.gib_load > 70.0 {
            return;
        }
        let Some(p) = sim.state.entities.get(id).and_then(|e| e.character.as_ref()?.puppet.clone()) else { return };
        let cols: Vec<crate::color::Color> =
            [&p.skin, &p.shirt, &p.accent].iter().filter_map(|c| crate::color::Color::try_hex(c)).collect();
        if cols.is_empty() {
            return;
        }
        let n = (4.0 + power * 4.0).min(10.0) as usize;
        self.gib_load += n as f32;
        let away = flat(feet - from).normalize_or(Vec3::X);
        let hz = sim.config.tick_rate.hz() as f32;
        for i in 0..n {
            let rng = &mut sim.state.rng;
            let at = feet + Vec3::new(rng.range(-0.25, 0.25), rng.range(0.25, 0.9) * height, rng.range(-0.25, 0.25));
            let s = rng.range(0.05, 0.12) * p.scale.max(0.5);
            let half = Vec3::new(s, s * rng.range(0.6, 1.0), s * rng.range(0.7, 1.3));
            let dir = (away + Vec3::new(rng.range(-0.7, 0.7), 0.0, rng.range(-0.7, 0.7))).normalize_or(away);
            let vel = dir * rng.range(2.0, 4.5) * (0.8 + power * 0.4) + Vec3::Y * rng.range(2.0, 4.5);
            let rot = glam::Quat::from_euler(glam::EulerRot::XYZ, rng.range(0.0, 3.0), rng.range(0.0, 3.0), 0.0);
            let life = (rng.range(1.8, 2.8) * hz) as u32;
            let mut v = crate::shape::Visual::new(crate::shape::Shape::Box { half }, cols[i % cols.len()]);
            v.look = crate::shape::Look::Lit;
            let gid = sim.spawn(crate::entity::Spawn::new("~gib", at).visual(v).body(crate::entity::BodyKind::Dynamic).rot(rot));
            if let Some(e) = sim.state.entities.get_mut(gid) {
                e.lifetime = Some(life);
                let ph = &mut sim.state.physics;
                if let Some(bd) = e.body.and_then(|h| ph.bodies.get_mut(h)) {
                    bd.set_linvel(vel, true);
                    for c in bd.colliders() {
                        ph.colliders[*c].set_collision_groups(crate::physics::BITS);
                    }
                }
            }
        }
    }

    /// A fallen hero gets back up at the place's start after a moment.
    fn respawn_tick(&mut self, sim: &mut Sim, dt: f32) {
        // Most trials are lost when the hero falls: nobody gets back up.
        if self.trial.as_ref().is_some_and(|t| t.over || !matches!(t.goal, trials::Goal::Descend | trials::Goal::Most)) {
            return;
        }
        let Some(hid) = self.hero_id else { return };
        if self.actors.get(&hid).is_some_and(|a| a.dead) {
            self.respawn -= dt;
            if self.respawn <= 0.0 {
                let spawn = self.level.as_ref().and_then(|l| l.threshold).unwrap_or(self.spawn);
                sim.set_position(hid, spawn);
                let a = self.actors.get_mut(&hid).unwrap();
                a.dead = false;
                a.death_t = 0.0;
                a.ailments = Ailments::default();
                a.iframes = 2.0;
                refresh_hero(sim, self, true);
                self.hero.potions = self.hero.potion_max;
                // Who was after them has given up, unless another hero is there to fight.
                let others: Vec<Vec3> = self.living_heroes(sim).into_iter().filter(|h| h.0 != hid).map(|h| h.1).collect();
                let left = |id| feet_of(sim, id).is_some_and(|f| others.iter().all(|o| o.distance(f.0) > 20.0));
                for (id, a) in self.actors.iter_mut().filter(|(_, a)| a.team == Team::Monster) {
                    if let Some(b) = a.brain.as_mut().filter(|_| left(*id)) {
                        b.aggro = false;
                    }
                }
            }
        }
    }

    /// Who sleeps and is struck wakes, and those lying round who is awake do.
    fn sleepers(&mut self, sim: &mut Sim, ids: &[EntityId]) {
        let asleep: Vec<EntityId> =
            ids.iter().copied().filter(|id| self.actors[id].brain.as_ref().is_some_and(|b| b.asleep)).collect();
        if asleep.is_empty() {
            return;
        }
        let up: Vec<(u32, Vec3)> = ids
            .iter()
            .filter(|id| self.actors[id].brain.as_ref().is_some_and(|b| b.aggro) && !self.actors[id].dead)
            .filter_map(|id| Some((self.actors[id].pack, feet_of(sim, *id)?.0)))
            .collect();
        for id in asleep {
            let Some((feet, _)) = feet_of(sim, id) else { continue };
            let a = self.actors.get_mut(&id).unwrap();
            let pack = a.pack;
            let b = a.brain.as_mut().unwrap();
            if a.dead || b.aggro || up.iter().any(|u| u.0 == pack && flat(u.1 - feet).length() < WAKE_RANGE) {
                (b.asleep, b.aggro) = (false, true);
                sim.stop_clip(id);
            }
        }
    }

    /// Puts one to sleep where it stands: it lies down, when it has two legs.
    pub(crate) fn lull(&mut self, sim: &mut Sim, id: EntityId) {
        let Some(b) = self.actors.get_mut(&id).and_then(|a| a.brain.as_mut()) else { return };
        (b.asleep, b.aggro) = (true, false);
        let who = sim.state.entities.get(id).and_then(|e| e.character.as_ref()).and_then(|c| c.puppet.as_ref());
        if who.is_some_and(|p| p.body == crate::puppet::BodyPlan::Biped) {
            sim.play_clip(id, brain::SLEEPING, crate::clips::Motion::Loop);
        }
    }

    /// A monster's cry, by its kind (`cry.spider.skitterer` in sound/sounds.toml, or what is nearest to it there):
    /// the larger the deeper, and no two alike.
    fn cry(&self, sim: &Sim, id: EntityId, loud: f32, high: f32) -> Option<SimEvent> {
        let a = self.actors.get(&id).filter(|a| a.team == Team::Monster)?;
        let (feet, height) = feet_of(sim, id)?;
        let body = sim.state.entities.get(id)?.character.as_ref()?.puppet.as_ref().map_or(Default::default(), |p| p.body);
        let name = match &a.boss {
            Some(b) => format!("cry.boss.{}", b.key),
            None => format!("cry.{}.{}", format!("{body:?}").to_lowercase(), a.family),
        };
        // (Nobody has the same throat: a few semitones either way.)
        let own = ((id.0.wrapping_mul(2_654_435_761) >> 24) as f32 / 255.0 - 0.5) * 0.24;
        let pitch = high * (1.0 + own) * if a.boss.is_some() { 1.0 } else { (0.45 / a.radius.max(0.2)).sqrt().clamp(0.7, 1.3) };
        Some(SimEvent::Sound { name: name.into(), pos: Some(feet + Vec3::Y * height * 0.8), gain: loud, pitch })
    }

    /// What is heard of a hero in pain (`hurt`, `death`): `hurt.ysolde`.
    fn groan(&self, id: EntityId, what: &str, feet: Vec3) -> SimEvent {
        let who = if Some(id) == self.hero_id {
            Some(&self.hero)
        } else {
            self.party.iter().find(|m| m.id == Some(id)).map(|m| &m.hero)
        };
        let name = format!("{what}.{}", who.map_or("", |h| h.character.as_str()));
        SimEvent::Sound { name: name.into(), pos: Some(feet + Vec3::Y * 1.5), gain: 1.0, pitch: 1.0 }
    }

    /// Something died: rewards for the hero, or the hero is down.
    pub(crate) fn kill(&mut self, sim: &mut Sim, id: EntityId, events: &mut Vec<SimEvent>) {
        let Some((feet, _)) = feet_of(sim, id) else { return };
        let Some(a) = self.actors.get_mut(&id) else { return };
        if a.dead {
            return;
        }
        a.dead = true;
        a.death_t = 0.0;
        a.life = 0.0;
        a.cast = None;
        a.ailments = Ailments::default();
        let (by, blow) = (a.last_hit, a.last_blow);
        if a.team == Team::Hero {
            // (Whoever it was may be gone by the time it is told.)
            let who = by.filter(|b| *b != id).and_then(|b| self.actors.get(&b)).map(|b| b.name.clone()).unwrap_or_default();
            self.actors.get_mut(&id).unwrap().fell_to = Some((who, blow));
        }
        let a = &self.actors[&id];
        let (team, xp, level, rarity, radius, life_max, killer) =
            (a.team, a.xp, a.level, a.rarity, a.radius, a.sheet.life_max, a.last_hit);
        let was_boss = a.boss.is_some();
        let burst = a.power(powers::PowerKind::DeathBurst);
        let (raised, hoard, powder) =
            (a.tricks.raised, a.has_power(powers::PowerKind::Hoard), a.power(powers::PowerKind::Powder));
        events.push(SimEvent::Slain { pos: feet, size: radius });
        // (Not all of a pack at once.)
        if team == Team::Monster && (was_boss || !id.0.is_multiple_of(3)) {
            events.extend(self.cry(sim, id, if was_boss { 1.3 } else { 0.9 }, 0.86));
        } else if team == Team::Hero {
            events.push(self.groan(id, "death", feet));
        }
        if let Some(p) = burst {
            self.death_burst(sim, team, feet, life_max / rarity.life_mult(), p);
        }
        if let Some(p) = powder {
            tricks::light(self, feet, p, killer);
        }
        if team == Team::Hero
            && let Some(i) = self.member_of(id)
        {
            self.party[i].hero.deaths += 1;
            self.party[i].respawn = 3.0;
            return;
        }
        if team == Team::Hero {
            self.hero.deaths += 1;
            self.respawn = 3.0;
            return;
        }
        if team != Team::Monster {
            return;
        }
        // What was called back has nothing left to give.
        if raised {
            return;
        }
        tricks::fell(self, sim, id, feet);
        // Rewards: the kill counts for whoever made it (a party member's own hero).
        let killer = killer.or_else(|| self.nearest_hero(sim, feet));
        self.streak = (self.streak.0 + 1, 1.6, self.streak.2 + xp as f64);
        match killer.and_then(|k| self.member_of(k)) {
            Some(i) => self.party[i].hero.kills += 1,
            None => self.hero.kills += 1,
        }
        if was_boss {
            self.hero_gesture(sim, |c| if c.triumph.is_empty() { HERO_BOSS_DOWN } else { &c.triumph });
        }
        if let Some(k) = killer {
            self.power_on_kill(sim, k, feet, life_max, events);
        }
        // Every hero gains from it; the drops fall once.
        for i in 0..self.party.len() {
            self.with_member(sim, i, |g, sim| g.reward(sim, feet, xp, level, rarity, false, events));
        }
        self.reward(sim, feet, xp, level, rarity, true, events);
        if hoard {
            // All of it, at once.
            self.drop_loot(sim, feet, level, Rarity::Rare, events);
            self.drop_loot(sim, feet, level, Rarity::Rare, events);
            if self.trial.as_ref().is_none_or(|t| t.from != 0) {
                self.drop_gold(sim, feet, level, 14.0, 7);
            }
            self.say(crate::t!("foe.hoard.caught"), 2.5);
        }
        use bounty::Deed;
        for deed in [Deed::Slay, Deed::Crowd] {
            self.did(sim, deed, feet, events);
        }
        if was_boss {
            self.did(sim, Deed::Boss, feet, events);
        } else if rarity >= Rarity::Magic {
            self.did(sim, Deed::Elites, feet, events);
        }
    }

    /// A kill's rewards for the hero: experience, life on kill, a potion, a level gained;
    /// `loot`: the drops too (once per kill, whoever's hero is in the hero's place).
    #[allow(clippy::too_many_arguments)]
    fn reward(&mut self, sim: &mut Sim, feet: Vec3, xp: f32, level: u32, rarity: Rarity, loot: bool, events: &mut Vec<SimEvent>) {
        let Some(hid) = self.hero_id else { return };
        let (xp_gain, on_kill) = match self.actors.get(&hid) {
            Some(h) => (h.sheet.xp_gain, h.sheet.life_on_kill),
            None => (1.0, 0.0),
        };
        let ups = self.hero.gain_xp((xp * xp_gain * self.hardness().pays()) as f64);
        if let Some(h) = self.actors.get_mut(&hid) {
            h.life = (h.life + on_kill).min(h.sheet.life_max);
        }
        if loot {
            self.drop_loot(sim, feet, level, rarity, events);
        }
        let rng = &mut sim.state.rng;
        if self.hero.potions < self.hero.potion_max && rng.f32() < [0.06, 0.2, 0.6, 1.0][rarity as usize] {
            self.hero.potions += 1;
            self.float_text(feet + Vec3::Y * 1.6, crate::t!("float.potion"));
        }
        if ups > 0 {
            let hf = feet_of(sim, hid).map(|f| f.0).unwrap_or(feet);
            refresh_hero(sim, self, true);
            self.level_flash = 0.0;
            let args = [("level", self.hero.level.into()), ("count", self.hero.points().into())];
            self.tell(crate::lines::marked("msg.level_up", &args), 2.5);
            events.push(SimEvent::LevelUp { pos: hf });
            self.hero_gesture(sim, Self::level_up_gesture);
        }
    }

    /// The hero's character's cheer for a level gained.
    fn level_up_gesture(c: &data::CharacterDef) -> &str {
        if c.level_up.is_empty() { HERO_LEVEL_UP } else { &c.level_up }
    }

    /// The captured falls the hero dies with, in turn: their character's, or the default ones.
    fn hero_deaths<'a>(&self, d: &'a data::Data) -> Vec<&'a str> {
        match d.character(&self.hero.character) {
            Some(c) if !c.deaths.is_empty() => c.deaths.iter().map(String::as_str).collect(),
            _ => HERO_DEATHS.to_vec(),
        }
    }

    /// The hero acts out a moment with a captured gesture on the upper body (it fades out at its
    /// end, and any action interrupts it): `pick` chooses it from their character.
    fn hero_gesture(&self, sim: &mut Sim, pick: impl Fn(&data::CharacterDef) -> &str) {
        let Some(hid) = self.hero_id else { return };
        let d = data();
        let name = d.character(&self.hero.character).map_or(HERO_LEVEL_UP, &pick);
        let id = crate::clips::find_cached(name);
        if let Some(ch) = sim.state.entities.get_mut(hid).and_then(|e| e.character.as_mut()) {
            if id != 0 && ch.anim.act_kind == 0 && ch.anim.down <= 0.0 {
                ch.anim.play_clip(id, crate::clips::UPPER | crate::clips::ONCE, 1.0);
            }
        }
    }
}

// ---------------------------------------------------------------------- what the view needs

/// A skill slot on the HUD.
#[derive(Clone, Debug, Default)]
pub struct SlotHud {
    pub key: String,
    pub name: String,
    pub cooldown: f32,
    pub cooldown_max: f32,
    pub cost: f32,
    pub affordable: bool,
    pub element: u8,
    pub spell: bool,
    /// How far it hits (`skills::reach`), how far it can be aimed, whether it is held (a
    /// channel) and whether it lands on a spot (`skills::ground_target`): touch controls aim
    /// with these.
    pub reach: f32,
    pub range: f32,
    pub channel: bool,
    pub ground: bool,
}

#[derive(Clone, Debug, Default)]
pub struct HeroHud {
    pub name: String,
    pub level: u32,
    pub xp: f64,
    pub xp_next: f64,
    pub life: f32,
    pub life_max: f32,
    pub mana: f32,
    pub mana_max: f32,
    pub gold: u64,
    pub potions: u32,
    pub potion_max: u32,
    pub slots: Vec<SlotHud>,
    pub hardness: Hardness,
    pub dead: bool,
    pub respawn: f32,
    /// They have come to the end of the designed levels, and it is being told.
    pub done: Option<hero::Done>,
    /// Who or what felled them and with what, and how to come through it next time.
    pub fell_to: Option<(String, String)>,
    pub dodge_cd: f32,
    pub level_flash: f32,
    pub kills: u64,
    /// The bounty they are on: what to do, how much of it is done, of how much.
    pub bounty: Option<(String, u32, u32)>,
}

/// A monster (or the hero) as the HUD sees it.
#[derive(Clone, Debug)]
pub struct ActorView {
    pub id: EntityId,
    pub feet: Vec3,
    pub height: f32,
    pub radius: f32,
    pub team: Team,
    pub name: String,
    pub level: u32,
    pub rarity: Rarity,
    pub life: f32,
    pub dead: bool,
    pub aggro: bool,
    /// Bleed, ignite, chill, freeze, shock, poison.
    pub ailments: [bool; 6],
    pub affixes: Vec<String>,
}

#[derive(Clone, Copy, Debug)]
pub enum TeleShape {
    Arc { center: Vec3, dir: Vec3, range: f32, angle: f32 },
    Circle { center: Vec3, radius: f32 },
    Line { from: Vec3, dir: Vec3, length: f32, width: f32 },
}

/// A monster attack winding up: where it will land and how close it is (0..1).
#[derive(Clone, Copy, Debug)]
pub struct Telegraph {
    pub shape: TeleShape,
    pub progress: f32,
    pub color: [f32; 3],
}

/// The hero's bags, gear and the vendor's wares (shared between frames until they change).
#[derive(Clone, Debug, Default)]
pub struct InvView {
    pub rev: u64,
    /// What things are worth to this hero, as they are now.
    pub worth: Arc<worth::Worth>,
    pub equipment: Vec<Option<items::Item>>,
    pub inventory: Vec<items::Item>,
    /// What in the bag is worth wearing, and where, the best first: the HUD offers it in one press.
    pub finds: Vec<(u32, items::EquipSlot)>,
    pub stash: Vec<items::Item>,
    pub vendor: Vec<items::Item>,
    pub buyback: Vec<items::Item>,
    pub gold: u64,
    pub bar: [String; 6],
    pub level: u32,
    /// Auto-loot filter: rarity index, 4 = off.
    pub auto_loot: u8,
    pub sheet: Sheet,
    pub weapon: hero::WeaponStats,
    pub powers: Vec<powers::Power>,
    /// The passive tree: allocated nodes, mastery picks, points left and what changes cost.
    pub tree: std::collections::BTreeSet<u32>,
    pub masteries: BTreeMap<u32, u8>,
    pub points: u32,
    pub refund_cost: u64,
    pub respec_cost: u64,
    pub tweaks: Vec<skills::Tweak>,
    /// Deepest level reached (waypoints).
    pub max_depth: u32,
    /// The alchemist's brews (more potions, stronger potions): price, or None when maxed.
    pub brew: [Option<u64>; 2],
    pub potion_max: u32,
    /// Which playable character the hero is (game/heroes.toml key).
    pub character: String,
}

/// An item on the ground as the HUD and view see it.
#[derive(Clone, Debug)]
pub struct LootView {
    pub id: u32,
    pub pos: Vec3,
    pub name: String,
    pub rarity: Rarity,
    pub slot: items::Slot,
    pub color: [f32; 3],
    pub rest: bool,
    pub age: f32,
}

/// Something usable nearby (vendor, stash, portal).
#[derive(Clone, Debug)]
pub struct SpotView {
    pub kind: SpotKind,
    pub name: String,
    pub pos: Vec3,
    pub info: Vec<String>,
}

/// The boss being fought (for the big bar).
#[derive(Clone, Debug)]
pub struct BossView {
    pub name: String,
    pub title: String,
    pub life: f32,
    /// Phases passed and the life shares where they start.
    pub phase: u8,
    pub marks: Vec<f32>,
}

#[derive(Clone, Debug, Default)]
pub struct GameFrame {
    pub place: Place,
    /// Shared-world co-op: each player's seat and their hero's entity.
    pub heroes: Vec<(u32, EntityId)>,
    /// The hero whose screen this is.
    pub me: Option<EntityId>,
    /// The level in progress: card, map, marks, mood.
    pub level: Option<mechanics::LevelView>,
    pub boss: Option<BossView>,
    pub inv: Option<Arc<InvView>>,
    pub loot: Vec<LootView>,
    pub gold: Vec<Vec3>,
    pub spots: Vec<SpotView>,
    /// Index into `spots` of the one the hero can use right now.
    pub near: Option<usize>,
    pub hero: Option<HeroHud>,
    pub actors: Vec<ActorView>,
    pub shots: Vec<Shot>,
    pub effects: Vec<Effect>,
    pub floaters: Vec<Floater>,
    pub telegraphs: Vec<Telegraph>,
    pub shake: f32,
    pub message: Option<String>,
    pub wave: u32,
    pub monsters: usize,
    /// A trial: its goal, clock, score and outcome.
    pub trial: Option<trials::TrialView>,
}

impl GameFrame {
    /// The hero whose screen this is, as drawn.
    pub fn my_hero(&self) -> Option<&ActorView> {
        self.actors.iter().find(|a| Some(a.id) == self.me)
    }
}

impl Game {
    /// Puppet tint for an entity: hit flash, frozen, burning, shocked.
    pub fn tint(&self, id: EntityId) -> Option<([f32; 3], f32)> {
        let a = self.actors.get(&id)?;
        if a.flash > 0.0 {
            return Some(([1.0, 1.0, 1.0], (a.flash / 0.12).min(1.0) * 0.8));
        }
        if a.dead {
            return None;
        }
        let ail = &a.ailments;
        if ail.freeze > 0.0 {
            return Some(([0.55, 0.85, 1.0], 0.55));
        }
        if ail.ignite.time > 0.0 {
            let f = 0.25 + 0.15 * (self.time * 18.0 + id.0 as f32).sin();
            return Some(([1.0, 0.45, 0.1], f));
        }
        if ail.shock.1 > 0.0 {
            return Some(([1.0, 0.95, 0.4], 0.25 + 0.2 * (self.time * 30.0).sin().abs()));
        }
        if ail.chill.1 > 0.0 {
            return Some(([0.6, 0.85, 1.0], 0.25));
        }
        if !ail.poison.is_empty() {
            return Some(([0.5, 0.95, 0.3], 0.25));
        }
        None
    }

    /// What is heard here: the place's music, more of it the thicker the fight.
    pub fn ambience(&self, sim: &Sim) -> Ambience {
        // Whoever's screen it is, and whoever shares it.
        let seats = self.hero_seats();
        let me = sim.viewer.and_then(|v| seats.iter().find(|s| s.0 == v)).map(|s| s.1).or(self.hero_id);
        let beside = self.party.iter().filter(|m| m.local && me == self.hero_id).filter_map(|m| m.id);
        let heroes: Vec<Vec3> = me.into_iter().chain(beside).filter_map(|h| feet_of(sim, h)).map(|f| f.0).collect();
        let (mut foes, mut boss) = (0.0f32, None);
        for (id, a) in self.actors.iter().filter(|(_, a)| a.team == Team::Monster && !a.dead) {
            if !a.brain.as_ref().is_some_and(|b| b.aggro) {
                continue;
            }
            let near = feet_of(sim, *id).is_some_and(|f| heroes.iter().any(|h| h.distance_squared(f.0) < 18.0 * 18.0));
            if a.boss.is_some() {
                boss = Some(a.life / a.sheet.life_max.max(1.0));
            } else if near {
                foes += match a.rarity {
                    Rarity::Normal => 1.0,
                    Rarity::Magic => 2.0,
                    _ => 4.0,
                };
            }
        }
        // One stray is a matter of a blow; three begin a fight, eight are one.
        let fight = ((foes - 1.0) / 7.0).clamp(0.0, 1.0);
        let fight = if foes >= 2.0 { 0.25 + 0.75 * fight } else { 0.0 };
        let moment = self.trial.as_ref().is_some_and(|t| t.seconds <= 30.0);
        let (music, echo, wet) = match self.place {
            _ if moment => ("trials", 0.45, 0.45),
            Place::Town => ("town", 0.3, 0.35),
            Place::Trials => ("trials", 0.45, 0.45),
            Place::Arena => ("forge", 0.5, 0.5),
            Place::Lab => ("depths", 0.6, 0.5),
            Place::Level(_) => {
                let (track, echo) = self.level.as_ref().map_or(("depths", 0.5), |l| (l.mood.music.as_str(), l.mood.echo));
                // A boss brings its own, all of it once it is hurt.
                return match boss {
                    Some(life) => {
                        Ambience { music: Some("boss".into()), intensity: if life < 0.6 { 1.0 } else { 0.4 }, echo, wet: 0.45 }
                    }
                    None => Ambience { music: Some(track.into()), intensity: fight, echo, wet: 0.6 },
                };
            }
        };
        Ambience { music: Some(music.into()), intensity: fight, echo, wet }
    }

    pub fn frame(&self, sim: &Sim) -> GameFrame {
        let d = data();
        let hero = self.hero_id.and_then(|h| self.actors.get(&h)).map(|a| HeroHud {
            name: d.character(self.hero.character_key(&d)).map(lines::hero_name).unwrap_or_else(|| self.hero.name.clone()),
            level: self.hero.level,
            xp: self.hero.xp,
            xp_next: hero::xp_to_next(self.hero.level),
            life: a.life,
            life_max: a.sheet.life_max,
            mana: a.mana,
            mana_max: a.sheet.mana_max,
            gold: self.hero.gold,
            potions: self.hero.potions,
            potion_max: self.hero.potion_max,
            slots: self
                .hero
                .bar
                .iter()
                .map(|k| match d.skill_id(k) {
                    Some(id) => {
                        let s = &skills::skill_of(a, id);
                        let cost = skills::cost_of(a, s);
                        SlotHud {
                            key: k.clone(),
                            name: lines::skill_name(s),
                            cooldown: a.cooldown(id),
                            cooldown_max: s.cooldown / a.sheet.cooldown.max(0.1),
                            cost,
                            affordable: a.can_pay(cost),
                            element: s.element as u8,
                            spell: s.has("spell"),
                            reach: skills::reach(&skills::sized(a, Some(self.hero.weapon.reach), s)),
                            range: s.range,
                            channel: s.behavior == Behavior::Channel,
                            ground: skills::ground_target(s),
                        }
                    }
                    None => SlotHud::default(),
                })
                .collect(),
            hardness: self.hardness(),
            dead: a.dead,
            respawn: self.respawn,
            done: self.hero.done.filter(|d| (0.0..hero::Done::SECS).contains(&d.told) && matches!(self.place, Place::Level(_))),
            fell_to: a.fell_to.as_ref().filter(|_| a.dead).map(|(who, blow)| lines::fell_to(&d, who, *blow)),
            dodge_cd: a.dodge_cd,
            level_flash: self.level_flash,
            kills: self.hero.kills,
            bounty: self.hero.bounty.map(|b| (b.what(), b.done, b.need)),
        });
        let mut actors = Vec::new();
        let mut telegraphs = Vec::new();
        for (id, a) in &self.actors {
            // (A sleeping monster is out of every picture: `brain::SLEEP_RANGE`.)
            if sim.state.entities.get(*id).and_then(|e| e.character.as_ref()).is_some_and(|c| c.dormant) {
                continue;
            }
            let Some((feet, height)) = feet_of(sim, *id) else { continue };
            actors.push(ActorView {
                id: *id,
                feet,
                height,
                radius: a.radius,
                team: a.team,
                name: a.name.clone(),
                level: a.level,
                rarity: a.rarity,
                life: (a.life / a.sheet.life_max.max(1.0)).clamp(0.0, 1.0),
                dead: a.dead,
                aggro: a.brain.as_ref().is_some_and(|b| b.aggro),
                ailments: [
                    a.ailments.bleed.time > 0.0,
                    a.ailments.ignite.time > 0.0,
                    a.ailments.chill.1 > 0.0,
                    a.ailments.freeze > 0.0,
                    a.ailments.shock.1 > 0.0,
                    !a.ailments.poison.is_empty(),
                ],
                affixes: a.affixes.clone(),
            });
            if let Some(t) = a.cast.as_ref().and_then(|c| skills::telegraph(a, c, feet)) {
                telegraphs.push(t);
            }
        }
        let loot = self
            .loot
            .iter()
            .map(|g| {
                let base = g.item.base_def(&d);
                LootView {
                    id: g.item.id,
                    pos: g.pos,
                    name: lines::item_name(&d, &g.item),
                    rarity: g.item.rarity,
                    slot: base.map(|b| b.slot).unwrap_or_default(),
                    color: base.and_then(|b| crate::color::Color::try_hex(&b.color)).map(|c| c.0).unwrap_or([0.8; 3]),
                    rest: g.rest,
                    age: g.age,
                }
            })
            .collect();
        let boss = self
            .actors
            .values()
            .filter(|a| !a.dead && a.boss.is_some() && a.brain.as_ref().is_none_or(|b| b.aggro))
            .max_by(|a, b| a.sheet.life_max.total_cmp(&b.sheet.life_max))
            .and_then(|a| {
                let st = a.boss.as_ref()?;
                let def = boss::boss_def(&d, &st.key, a.level)?;
                Some(BossView {
                    name: a.name.clone(),
                    title: lines::boss_title(&def),
                    life: (a.life / a.sheet.life_max.max(1.0)).clamp(0.0, 1.0),
                    phase: st.phase,
                    marks: def.phases.iter().map(|p| p.at).collect(),
                })
            });
        if let Some(l) = &self.level {
            telegraphs.extend(l.telegraphs());
        }
        GameFrame {
            heroes: self.hero_seats(),
            me: self.hero_id,
            place: self.place,
            level: self.level.as_ref().map(|l| l.view(self, self.hero_id.and_then(|h| feet_of(sim, h)).map(|f| f.0))),
            boss,
            inv: self.inv_cache.clone().or_else(|| Some(Arc::new(self.inv_view(worth::Worth::to(&self.hero, &d).into())))),
            loot,
            gold: self.gold.iter().map(|g| g.pos).collect(),
            spots: self
                .spots
                .iter()
                .map(|s| SpotView { kind: s.kind, name: s.name.clone(), pos: s.pos, info: s.info.clone() })
                .collect(),
            near: self.offered_spot(sim),
            hero,
            actors,
            shots: self.shots.clone(),
            effects: self.effects.clone(),
            floaters: self.floaters.clone(),
            telegraphs,
            shake: self.shake,
            message: self.words.front().or(self.message.as_ref()).map(|m| crate::lines::labelled(&m.0)),
            wave: self.arena.as_ref().map(|a| a.wave).unwrap_or(0),
            monsters: self.monsters_alive(),
            trial: self.trial.as_ref().map(|m| m.view(self)),
        }
    }
}

/// Unused-move helper kept for brains that steer by a 2D direction.
pub fn dir2(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z).normalize_or_zero()
}
