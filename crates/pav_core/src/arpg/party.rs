//! Shared-world co-op (docs/AI_HUB.md): heroes besides the game's own (`Game::hero`), each a
//! player's, in the same world. A party member keeps its own profile (level, gear, skill bar,
//! potions), entity and respawn timer; each tick the game runs a member's input, casts, pickups
//! and rewards by swapping it into the hero's place (`with_member`), so every rule written for
//! the hero holds for every hero. Monsters go for the nearest living hero.
//!
//! The world is the same on every player's copy: the app (`pav_app::coop`) gives every copy
//! the same inputs for the same ticks, and each copy shows its own hero (`Sim::viewer`).

use std::borrow::Cow;

use glam::Vec3;
use serde::{Deserialize, Serialize};

use super::combat::{Actor, Team};
use super::hero::Hero;
use super::items::Item;
use super::{Game, feet_of, refresh_hero};
use crate::entity::EntityId;
use crate::history::Act;
use crate::input::InputFrame;
use crate::{Sim, SimEvent};

/// Messages for one player alone, the first of them on their screen: each with the seconds it has left.
pub type Words = std::collections::VecDeque<(String, f32)>;

/// Another player's hero.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PartyMember {
    /// The player's seat (the hub's player id).
    pub seat: u32,
    pub hero: Hero,
    pub id: Option<EntityId>,
    /// Seconds until a fallen member gets up.
    #[serde(default)]
    pub respawn: f32,
    /// This tick's input.
    #[serde(default)]
    pub input: InputFrame,
    /// They share the first player's screen: no windows of their own, so their hero grows by
    /// itself (`Hero::grow`), and what they pick up and don't wear goes to the first player.
    #[serde(default)]
    pub local: bool,
    /// Their level, points and bag when they last looked through it for something better.
    #[serde(default)]
    pub looked: (u32, u32, Vec<u32>),
    /// What their own screen says, in turn, and seconds since a level gained.
    #[serde(default)]
    pub words: Words,
    #[serde(default = "long_ago")]
    pub level_flash: f32,
    /// Their bags as shown (`Game::inv_cache`), and how often they changed.
    #[serde(default)]
    pub inv_rev: u64,
    #[serde(skip)]
    pub inv_cache: Option<std::sync::Arc<super::InvView>>,
    /// Their own filter for what they pick up by walking over it (`Game::auto_loot`).
    #[serde(default = "from_magic")]
    pub auto_loot: super::combat::Rarity,
    #[serde(default)]
    pub auto_loot_off: bool,
}

impl PartyMember {
    /// What they wear and carry that was found in play, and not what they came in.
    fn finds(&self) -> impl Iterator<Item = &Item> {
        self.hero.equipment.iter().flatten().chain(&self.hero.inventory).filter(|it| !it.lent)
    }
}

fn from_magic() -> super::combat::Rarity {
    super::combat::Rarity::Magic
}

fn long_ago() -> f32 {
    10.0
}

impl Game {
    /// Runs `f` with party member `i` in the hero's place (`hero`, `hero_id`, `respawn`, what their
    /// screen says, the bags' view), then puts everything back.
    pub(crate) fn with_member<R>(&mut self, sim: &mut Sim, i: usize, f: impl FnOnce(&mut Game, &mut Sim) -> R) -> R {
        self.swap_member(i);
        let r = f(self, sim);
        self.swap_member(i);
        r
    }

    fn swap_member(&mut self, i: usize) {
        let m = &mut self.party[i];
        std::mem::swap(&mut self.hero, &mut m.hero);
        std::mem::swap(&mut self.hero_id, &mut m.id);
        std::mem::swap(&mut self.respawn, &mut m.respawn);
        std::mem::swap(&mut self.words, &mut m.words);
        std::mem::swap(&mut self.level_flash, &mut m.level_flash);
        std::mem::swap(&mut self.inv_rev, &mut m.inv_rev);
        std::mem::swap(&mut self.inv_cache, &mut m.inv_cache);
        std::mem::swap(&mut self.auto_loot, &mut m.auto_loot);
        std::mem::swap(&mut self.auto_loot_off, &mut m.auto_loot_off);
    }

    /// The frame as the player in seat `viewer` sees it: a party member's own hero in the HUD (the game
    /// is copied with them in the hero's place).
    pub fn frame_for(&self, sim: &Sim, viewer: Option<u32>) -> super::GameFrame {
        match viewer.and_then(|v| self.party.iter().position(|m| m.seat == v)) {
            Some(i) => {
                let mut g = self.clone();
                g.swap_member(i);
                let mut f = g.frame(sim);
                f.heroes = self.hero_seats();
                f
            }
            None => self.frame(sim),
        }
    }

    /// Each player's seat and their hero's entity (the game's own first).
    pub fn hero_seats(&self) -> Vec<(u32, EntityId)> {
        if self.party.is_empty() {
            return Vec::new();
        }
        self.hero_id.map(|h| (self.seat, h)).into_iter().chain(self.party.iter().filter_map(|m| Some((m.seat, m.id?)))).collect()
    }

    /// The hero this entity is, whoever stands in the hero's place (`with_member`): what strikes later, a trail
    /// or a storm, strikes with its owner's weapon.
    pub fn profile(&self, id: EntityId) -> Option<&Hero> {
        let own = (self.hero_id == Some(id)).then_some(&self.hero);
        own.or_else(|| self.party.iter().find(|m| m.id == Some(id)).map(|m| &m.hero))
    }

    /// The hero to save: with the finds the guests on their screen wear, which are theirs (`look_after`).
    pub fn hero_kept(&self) -> Cow<'_, Hero> {
        let guests = self.party.iter().filter(|m| m.local);
        guests.flat_map(|m| m.finds()).fold(Cow::Borrowed(&self.hero), |mut h, it| {
            h.to_mut().keep(it.clone());
            h
        })
    }

    /// The party member whose hero this entity is.
    pub fn member_of(&self, id: EntityId) -> Option<usize> {
        self.party.iter().position(|m| m.id == Some(id))
    }

    /// Every hero's entity: the game's own first, then the party's.
    pub fn hero_ids(&self) -> Vec<EntityId> {
        self.hero_id.into_iter().chain(self.party.iter().filter_map(|m| m.id)).collect()
    }

    /// The living heroes' feet and radius.
    pub(crate) fn living_heroes(&self, sim: &Sim) -> Vec<(EntityId, Vec3, f32)> {
        self.hero_ids()
            .into_iter()
            .filter_map(|h| {
                let a = self.actors.get(&h)?;
                if a.dead {
                    return None;
                }
                Some((h, feet_of(sim, h)?.0, a.radius))
            })
            .collect()
    }

    /// The hero with this seat: the game's own (`None`) or a party member's index.
    pub fn seat_slot(&self, seat: u32) -> Option<Option<usize>> {
        if self.seat == seat {
            return Some(None);
        }
        self.party.iter().position(|m| m.seat == seat).map(Some)
    }
}

/// Spawns a member's hero at the place's spawn point, a step to the side for each seat.
pub(crate) fn spawn_member(sim: &mut Sim, g: &mut Game, i: usize) {
    let offset = Vec3::new(((i as f32) - 1.0) * 1.2, 0.0, 1.0);
    let at = sim.state.spawn + offset;
    let id = sim.spawn_character(&format!("hero {}", g.party[i].seat), at);
    let m = &mut g.party[i];
    m.hero.potions = m.hero.potion_max;
    m.respawn = 0.0;
    let mut a = Actor::new(Team::Hero, &m.hero.name, m.hero.level, m.hero.sheet());
    a.radius = 0.42;
    g.actors.insert(id, a);
    m.id = Some(id);
    g.with_member(sim, i, |g, sim| refresh_hero(sim, g, true));
}

impl Sim {
    /// Adds a player's hero to the running game (`Sim::join`): `seat` plays `character`.
    pub(crate) fn join_party(&mut self, seat: u32, character: &str) {
        let Some(mut g) = self.state.game.take() else { return };
        let d = super::data::data();
        let hero = Hero::new_character(&d, character);
        g.party.push(PartyMember {
            seat,
            hero,
            id: None,
            respawn: 0.0,
            input: InputFrame::default(),
            local: false,
            looked: Default::default(),
            words: Words::new(),
            level_flash: long_ago(),
            inv_rev: 0,
            inv_cache: None,
            auto_loot: from_magic(),
            auto_loot_off: false,
        });
        let i = g.party.len() - 1;
        spawn_member(self, &mut g, i);
        self.state.game = Some(g);
    }

    /// A player left a shared world: their hero leaves with them. When it is the game's own, the
    /// next player's takes its place (alone, it stays).
    pub(crate) fn leave_party(&mut self, seat: u32) {
        let Some(mut g) = self.state.game.take() else { return };
        if g.seat == seat && !g.party.is_empty() {
            g.swap_member(0);
            let first = &mut g.party[0];
            std::mem::swap(&mut g.seat, &mut first.seat);
            self.state.player = g.hero_id;
        }
        if let Some(i) = g.party.iter().position(|m| m.seat == seat) {
            let m = g.party.remove(i);
            if m.local {
                m.finds().cloned().for_each(|it| g.hero.keep(it));
                g.inv_changed();
            }
            if let Some(id) = m.id {
                g.actors.remove(&id);
                self.despawn(id);
            }
        }
        self.state.game = Some(g);
    }

    /// A party member who shares the first player's screen, at their hero's `level`: dressed for
    /// it, their passives taken, healed.
    pub fn set_party_level(&mut self, seat: u32, level: u32) {
        self.note(|| Act::Level(seat, level));
        let Some(mut g) = self.state.game.take() else { return };
        if let Some(i) = g.party.iter().position(|m| m.seat == seat) {
            let d = super::data::data();
            let m = &mut g.party[i];
            (m.local, m.hero.level, m.hero.xp) = (true, level.max(1), 0.0);
            m.hero.gear_up(&d);
            m.hero.equipment.iter_mut().flatten().for_each(|it| it.lent = true);
            m.hero.grow(&d);
            g.with_member(self, i, |g, sim| refresh_hero(sim, g, true));
        }
        self.state.game = Some(g);
    }
}

impl Game {
    /// A player on the first player's screen, after their pickups: they wear what is better for
    /// them and spend their points; the rest of what they found is the first player's, and so is what
    /// they wear of it once they go (`leave_party`).
    pub(crate) fn look_after(&mut self, sim: &mut Sim, i: usize) {
        let m = &mut self.party[i];
        if !m.local {
            return;
        }
        // (They buy nothing, and go without a word: their gold is the hero's who stays.)
        let gold = std::mem::take(&mut m.hero.gold);
        if gold > 0 {
            self.hero.gold += gold;
            self.inv_changed();
        }
        let m = &mut self.party[i];
        if m.hero.inventory.is_empty() && m.hero.points() == 0 {
            return;
        }
        // (Once for each change: what the first player's full bag has no room for would be looked through every tick.)
        let things = |h: &super::hero::Hero| (h.level, h.points(), h.inventory.iter().map(|it| it.id).collect::<Vec<_>>());
        let new = m.looked != things(&m.hero);
        let changed = new && m.hero.grow(&super::data::data());
        // (What they came in was only lent to them.)
        m.hero.inventory.retain(|it| !it.lent);
        m.looked = things(&m.hero);
        let mut moved = false;
        while !self.hero.bag_full() && !self.party[i].hero.inventory.is_empty() {
            let it = self.party[i].hero.inventory.remove(0);
            self.stow(it);
            moved = true;
        }
        if moved {
            self.inv_changed();
        }
        if changed {
            self.with_member(sim, i, |g, sim| refresh_hero(sim, g, false));
        }
    }
}

/// Before movement: each member's commands and input, as the hero's.
pub(crate) fn member_inputs(
    g: &mut Game,
    sim: &mut Sim,
    out: &mut std::collections::BTreeMap<EntityId, InputFrame>,
    events: &mut Vec<SimEvent>,
) {
    for i in 0..g.party.len() {
        let input = g.party[i].input;
        // A press or a command acts once: the next tick hears only what is still held (a local
        // player's input is set once a frame, and a frame can span two ticks).
        g.party[i].input.spend();
        g.with_member(sim, i, |g, sim| {
            if let Some(c) = input.cmd {
                g.command(sim, c, events);
            }
            if let Some(hid) = g.hero_id {
                g.hero_input(sim, hid, &input, out, events);
            }
        });
    }
}

impl Sim {
    /// A hash of the world's play (the tick, the random stream, every body's motion and every
    /// actor's life and mana): equal on every copy of a shared world while they agree. Unlike
    /// `state_hash` it leaves out text (messages, names), which follows each player's language.
    pub fn world_hash(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut eat = |v: u64| {
            for b in v.to_le_bytes() {
                h ^= b as u64;
                h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        eat(self.state.tick);
        eat(self.state.rng.state());
        if self.state.play.is_some() {
            eat(self.play_hash());
        }
        for (_, b) in self.state.physics.bodies.iter() {
            for v in b.translation().to_array().into_iter().chain(b.linvel().to_array()) {
                eat((v as f64).to_bits());
            }
        }
        if let Some(g) = &self.state.game {
            for (id, a) in &g.actors {
                eat(id.0 as u64);
                eat(a.life.to_bits() as u64);
                eat(a.mana.to_bits() as u64);
                eat(a.dead as u64);
            }
            eat(g.loot.len() as u64);
            eat(g.hero.kills);
            for m in &g.party {
                eat(m.hero.kills);
            }
        }
        h
    }
}
