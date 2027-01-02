//! The hero's profile: everything that survives from level to level (and is saved): level and
//! experience, gold, the skill bar, equipment and the passive tree.

use serde::{Deserialize, Serialize};

use super::combat::Rarity;
use super::data::Data;
use super::items::{EquipSlot, Item, Slot};
use super::powers::Power;
use super::stats::{Base, Mods, Sheet, Stat};
use super::worth::Worth;
use crate::puppet::WeaponKind;

/// Bag and stash sizes.
pub const INVENTORY_SIZE: usize = 40;
pub const STASH_SIZE: usize = 120;

/// What the equipped weapon contributes to attacks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WeaponStats {
    pub name: String,
    pub kind: WeaponKind,
    pub phys: [f32; 2],
    /// Attacks per second.
    pub aps: f32,
    /// Base critical strike chance (%).
    pub crit: f32,
    /// Melee reach multiplier.
    pub reach: f32,
}

impl Default for WeaponStats {
    fn default() -> Self {
        Self { name: "Rusted Sword".into(), kind: WeaponKind::Sword, phys: [6.0, 11.0], aps: 1.4, crit: 5.0, reach: 1.0 }
    }
}

impl WeaponStats {
    /// Bare hands.
    pub fn fists() -> Self {
        Self { name: "Fists".into(), kind: WeaponKind::None, phys: [2.0, 5.0], aps: 1.6, crit: 4.0, reach: 0.8 }
    }
}

/// All the way down: how a hero came to the end of the designed levels, the first time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Done {
    /// Seconds in the levels until then, falls, and foes slain.
    pub secs: f64,
    pub falls: u32,
    pub kills: u64,
    /// Seconds since it has been told (below zero: until it is).
    pub told: f32,
}

impl Done {
    /// How long it is told, and how long after the last guardian fell it begins.
    pub const SECS: f32 = 13.0;
    const AFTER: f32 = 2.6;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hero {
    pub name: String,
    /// Which playable character (game/heroes.toml; "" = the first, for heroes saved before
    /// there were others).
    pub character: String,
    pub level: u32,
    pub xp: f64,
    pub gold: u64,
    /// Skill bar: skill keys for the slots (mouse left, mouse right, Q, E, R, F).
    pub bar: [String; 6],
    pub weapon: WeaponStats,
    pub potions: u32,
    pub potion_max: u32,
    pub kills: u64,
    pub deaths: u32,
    /// Extra stat modifiers (tools, tests, blessings); gear and passives add theirs on top.
    pub mods: Mods,
    /// Worn items, by `EquipSlot` index.
    pub equipment: [Option<Item>; 10],
    pub inventory: Vec<Item>,
    pub stash: Vec<Item>,
    /// Next item id.
    pub next_item: u32,
    /// Powers from gear and the tree (recomputed with the sheet).
    pub powers: Vec<Power>,
    /// Allocated passive tree nodes, mastery choices (node -> option), extra points.
    pub tree: std::collections::BTreeSet<u32>,
    pub masteries: std::collections::BTreeMap<u32, u8>,
    pub bonus_points: u32,
    /// Deepest level reached (waypoints go back to any of them), and the deepest guardian who paid a passive point.
    pub max_depth: u32,
    #[serde(default)]
    pub guardian: u32,
    /// How strong the player has the foes (`Game::hardness`).
    pub hardness: super::Hardness,
    /// Seconds spent in the levels, and how they came to the end of them.
    pub played: f64,
    pub done: Option<Done>,
    /// The bounty they are on, and how many they have done.
    pub bounty: Option<super::bounty::Bounty>,
    pub bounties: u32,
    /// The families they have met that say something of themselves (`FamilyDef::hint`).
    pub met: std::collections::BTreeSet<String>,
}

impl Default for Hero {
    fn default() -> Self {
        Self {
            name: "Wanderer".into(),
            character: String::new(),
            level: 1,
            xp: 0.0,
            gold: 0,
            bar: [
                "slash".into(),
                "fireball".into(),
                "cleave".into(),
                "leap_slam".into(),
                "frost_nova".into(),
                "blade_dash".into(),
            ],
            weapon: WeaponStats::default(),
            potions: 3,
            potion_max: 3,
            kills: 0,
            deaths: 0,
            mods: Mods::default(),
            equipment: [
                Some(Item {
                    id: 1,
                    base: "rusted_sword".into(),
                    level: 1,
                    rarity: Rarity::Normal,
                    name: "Rusted Sword".into(),
                    mods: Vec::new(),
                    unique: String::new(),
                    lent: false,
                }),
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
            ],
            inventory: Vec::new(),
            stash: Vec::new(),
            next_item: 2,
            powers: Vec::new(),
            tree: Default::default(),
            masteries: Default::default(),
            bonus_points: 0,
            guardian: 0,
            hardness: Default::default(),
            played: 0.0,
            done: None,
            max_depth: 0,
            bounty: None,
            bounties: 0,
            met: Default::default(),
        }
    }
}

/// Where an item goes among what is worn. A ring: to the hand where it makes them strongest (`Worth::wearing`; of two alike, in
/// place of the one that sells for less), which is also where it is compared and said to be better (`items::upgrade`).
pub fn slot_among(worn: &[Option<Item>], d: &Data, item: &Item, worth: &Worth) -> EquipSlot {
    let sells = |s: EquipSlot| worn.get(s.index()).and_then(|i| i.as_ref()).map_or(0, |i| i.value() + 1);
    let places = EquipSlot::ALL.into_iter().filter(|e| e.slot() == item.slot(d));
    let best = places.map(|at| (if item.slot(d) == Slot::Ring { worth.wearing(item, at, d) } else { 0.0 }, at));
    best.reduce(|a, b| {
        let more = (b.0 - a.0).abs() > 1e-4 && b.0 > a.0 || (b.0 - a.0).abs() <= 1e-4 && sells(b.1) < sells(a.1);
        if more { b } else { a }
    })
    .map_or(EquipSlot::Weapon, |b| b.1)
}

/// Where else something comes off when `item` is worn at `slot`: two-handed weapons and off-hands exclude each other.
pub fn also_off(worn: &[Option<Item>], d: &Data, item: &Item, slot: EquipSlot) -> Option<EquipSlot> {
    let two_hand = |it: &Item| it.base_def(d).is_some_and(|b| b.two_hand);
    let at = |s: EquipSlot| worn.get(s.index()).and_then(|i| i.as_ref());
    match slot {
        EquipSlot::Weapon if two_hand(item) => at(EquipSlot::Offhand).map(|_| EquipSlot::Offhand),
        EquipSlot::Offhand => at(EquipSlot::Weapon).filter(|w| two_hand(w)).map(|_| EquipSlot::Weapon),
        _ => None,
    }
}

impl Hero {
    /// A new hero of a playable character: level 1 in their starting kit (weapon, worn gear,
    /// skill bar).
    pub fn new_character(d: &Data, key: &str) -> Hero {
        let mut h = Hero::default();
        let Some(c) = d.character(key) else { return h };
        h.name = c.name.clone();
        h.character = c.key.clone();
        for (i, s) in c.bar.iter().take(6).enumerate() {
            h.bar[i] = s.clone();
        }
        h.equipment = Default::default();
        h.next_item = 1;
        for base in std::iter::once(&c.weapon).chain(&c.gear) {
            let Some(b) = d.base(base) else { continue };
            let item = Item::plain(h.new_id(), b, 1);
            let slot = h.slot_for(d, &item);
            h.equipment[slot.index()] = Some(item);
        }
        h.weapon = h.gear(d).weapon;
        h
    }

    /// The same character from the start, with nothing but what is in the stash, which the heroes share.
    pub fn anew(&self, d: &Data) -> Hero {
        let mut h = Hero::new_character(d, self.character_key(d));
        h.share(self.stash.clone());
        h
    }

    /// The stash the heroes share is this one's now, its items numbered for their bags.
    pub(crate) fn share(&mut self, stash: Vec<Item>) {
        for mut it in stash {
            it.id = self.new_id();
            self.stash.push(it);
        }
    }

    /// Dressed for their level: in every slot the best base found by then, plain, of that level;
    /// the weapon of the kind they begin with, and a shield where a hand is free. The same every
    /// time.
    pub fn gear_up(&mut self, d: &Data) {
        let begins = self.worn(EquipSlot::Weapon).and_then(|w| w.base_def(d)).map(|b| (b.kind.clone(), b.two_hand));
        for slot in EquipSlot::ALL {
            let fits = |b: &&super::items::BaseDef| match slot {
                EquipSlot::Weapon => begins.as_ref().is_some_and(|w| w.0 == b.kind),
                EquipSlot::Offhand => b.kind == "shield" && begins.as_ref().is_some_and(|w| !w.1),
                _ => true,
            };
            let found = d.bases.iter().filter(|b| b.slot == slot.slot() && b.level <= self.level).filter(fits);
            if let Some(b) = found.max_by_key(|b| b.level) {
                self.equipment[slot.index()] = Some(Item::plain(self.new_id(), b, self.level));
            }
        }
        self.weapon = self.gear(d).weapon;
    }

    /// Spends the passive points there are on what suits them best, and chooses in the masteries so come to. Whether
    /// anything changed.
    pub fn learn(&mut self, d: &Data) -> bool {
        let mut changed = false;
        while let Some(id) = self.next_passive(d) {
            changed |= self.tree.insert(id);
        }
        while let Some((id, o)) = self.next_mastery(d) {
            self.masteries.insert(id, o);
            changed = true;
        }
        changed
    }

    /// Spends what there is to spend as the bot would, and wears what is better. Whether anything
    /// changed.
    pub fn grow(&mut self, d: &Data) -> bool {
        let mut changed = self.learn(d);
        // (Each makes them stronger than they were, all in all, so there is an end to it. One there is no room in the bag
        // to change for waits.)
        loop {
            let better = super::items::upgrades(&self.equipment, &self.inventory, d, &Worth::to(self, d));
            if !better.iter().any(|(id, to)| self.equip(d, *id, Some(*to)).is_ok()) {
                break;
            }
            changed = true;
        }
        changed
    }

    /// Puts an item in the bag. It keeps its number unless the hero has that one already (a drop
    /// in a party may be numbered by another hero's count).
    pub fn stow(&mut self, mut it: Item) {
        if self.find(it.id).is_some() {
            it.id = self.new_id();
        }
        self.next_item = self.next_item.max(it.id.saturating_add(1));
        self.inventory.push(it);
    }

    /// Something of theirs comes back to them: into the bag, or into the stash where that is full.
    pub(crate) fn keep(&mut self, mut it: Item) {
        it.id = self.new_id();
        if self.bag_full() { self.stash.push(it) } else { self.inventory.push(it) }
    }

    /// Which playable character this hero is (`Hero::character`, "" meaning the first).
    pub fn character_key<'a>(&'a self, d: &'a Data) -> &'a str {
        d.character(&self.character).map_or(self.character.as_str(), |c| c.key.as_str())
    }
}

impl Hero {
    /// Time in the levels goes on for them; whether their end of it is told from now on.
    pub(crate) fn plays(&mut self, secs: f32) -> bool {
        self.played += secs as f64;
        let Some(d) = &mut self.done else { return false };
        let before = d.told < 0.0;
        d.told = (d.told + secs).min(Done::SECS);
        before && d.told >= 0.0
    }

    /// They go elsewhere: what was being told of the end has been.
    pub(crate) fn end_told(&mut self) {
        if let Some(d) = self.done.as_mut().filter(|d| d.told >= 0.0) {
            d.told = Done::SECS;
        }
    }

    /// The last of the designed levels is behind them, the first time.
    pub(crate) fn finish(&mut self) {
        let (secs, falls, kills) = (self.played, self.deaths, self.kills);
        self.done.get_or_insert(Done { secs, falls, kills, told: -Done::AFTER });
    }

    /// What their character is better at than the others (`CharacterDef::gift`).
    pub fn gift<'a>(&self, d: &'a Data) -> Option<&'a Mods> {
        d.character(self.character_key(d)).map(|c| &c.gift_mods)
    }
}

/// What the hero's gear adds up to.
#[derive(Clone, Debug, Default)]
pub struct Gear {
    pub mods: Mods,
    pub weapon: WeaponStats,
    pub powers: Vec<Power>,
}

/// Whether a hero of that character and level can have a skill on the bar: one they have reached, or began
/// with (taken off, it can be put back).
pub fn knows(d: &Data, character: &str, level: u32, skill: &super::data::SkillDef) -> bool {
    skill.unlock <= level || d.character(character).is_some_and(|c| c.bar.contains(&skill.key))
}

/// Experience needed to go from `level` to the next.
pub fn xp_to_next(level: u32) -> f64 {
    let l = level as f64;
    30.0 * l.powf(1.9) + 20.0 * l
}

impl Hero {
    pub fn base(&self) -> Base {
        let l = (self.level - 1) as f32;
        Base {
            life: 70.0 + 12.0 * l,
            mana: 50.0 + 4.0 * l,
            life_regen: 1.0 + 0.1 * l,
            mana_regen: 5.0 + 0.15 * l,
            armor: 0.0,
            res: 0.0,
        }
    }

    pub fn sheet(&self) -> Sheet {
        Sheet::compute(self.base(), &self.mods)
    }

    /// Adds experience; returns how many levels were gained.
    pub fn gain_xp(&mut self, xp: f64) -> u32 {
        self.xp += xp;
        let mut ups = 0;
        while self.xp >= xp_to_next(self.level) {
            self.xp -= xp_to_next(self.level);
            self.level += 1;
            ups += 1;
        }
        ups
    }

    /// Skill level of a skill with these tags (hero level based, plus gear).
    pub fn skill_level(&self, sheet: &Sheet, spell: bool, melee: bool) -> f32 {
        self.level as f32
            + sheet.skill_levels * 2.0
            + if spell { sheet.spell_levels * 2.0 } else { 0.0 }
            + if melee { sheet.melee_levels * 2.0 } else { 0.0 }
    }

    pub fn has_stat(&self, s: Stat) -> bool {
        self.mods.get(s) != 0.0
    }

    pub fn worn(&self, s: EquipSlot) -> Option<&Item> {
        self.equipment[s.index()].as_ref()
    }

    /// Sums the worn items: stats, the weapon in hand and powers.
    pub fn gear(&self, d: &Data) -> Gear {
        let mut g = Gear { weapon: WeaponStats::fists(), ..Default::default() };
        for (i, it) in self.equipment.iter().enumerate() {
            let Some(it) = it else { continue };
            let st = it.stats(d);
            g.mods.merge(&st.mods);
            if let Some(p) = st.power {
                g.powers.push(p);
            }
            if i == EquipSlot::Weapon.index() {
                if let Some(b) = it.base_def(d) {
                    g.weapon = WeaponStats {
                        name: it.name.clone(),
                        kind: b.weapon_kind(),
                        phys: st.phys,
                        aps: st.aps,
                        crit: st.crit,
                        reach: st.reach,
                    };
                }
            }
        }
        g
    }

    /// Passive points to spend: one per level after the first, plus bonuses.
    pub fn points(&self) -> u32 {
        (self.level - 1 + self.bonus_points).saturating_sub(self.tree.len() as u32)
    }

    /// Gold to take back one node, and to reset the whole tree.
    pub fn refund_cost(&self) -> u64 {
        4 + self.level as u64 * 2
    }
    pub fn respec_cost(&self) -> u64 {
        self.refund_cost() * self.tree.len() as u64 / 2
    }

    /// A new item id.
    pub fn new_id(&mut self) -> u32 {
        let id = self.next_item.max(1);
        self.next_item = id + 1;
        id
    }

    /// Whether they can have a skill on the bar.
    pub fn knows(&self, d: &Data, skill: &super::data::SkillDef) -> bool {
        knows(d, self.character_key(d), self.level, skill)
    }

    pub fn bag_full(&self) -> bool {
        self.inventory.len() >= INVENTORY_SIZE
    }

    /// Where an item would go when equipped (`slot_among`).
    pub fn slot_for(&self, d: &Data, item: &Item) -> EquipSlot {
        // (Only of rings there are two to choose between.)
        let worth = if item.slot(d) == Slot::Ring { Worth::to(self, d) } else { Worth::default() };
        slot_among(&self.equipment, d, item, &worth)
    }

    /// Wears an item from the bag. Returns an error message when it can't.
    pub fn equip(&mut self, d: &Data, id: u32, to: Option<EquipSlot>) -> Result<(), String> {
        let i = self.inventory.iter().position(|it| it.id == id).ok_or("no such item in the bag")?;
        let slot = to.unwrap_or_else(|| self.slot_for(d, &self.inventory[i]));
        if slot.slot() != self.inventory[i].slot(d) {
            return Err(crate::t!(
                "error.wrong_slot",
                item = super::lines::item_name(d, &self.inventory[i]),
                slot = super::lines::equip_slot_name(slot)
            ));
        }
        // (What comes off besides goes to the bag too.)
        let also = also_off(&self.equipment, d, &self.inventory[i], slot);
        let freed = self.equipment[slot.index()].is_some() as usize + also.is_some() as usize;
        if self.inventory.len() - 1 + freed > INVENTORY_SIZE {
            return Err(crate::t!("error.bag_full"));
        }
        let item = self.inventory.remove(i);
        if let Some(old) = self.equipment[slot.index()].replace(item) {
            self.inventory.insert(i.min(self.inventory.len()), old);
        }
        if let Some(o) = also {
            if let Some(old) = self.equipment[o.index()].take() {
                self.inventory.push(old);
            }
        }
        Ok(())
    }

    /// Takes off an item into the bag.
    pub fn unequip(&mut self, slot: EquipSlot) -> Result<(), String> {
        if self.equipment[slot.index()].is_none() {
            return Err("nothing worn there".into());
        }
        if self.bag_full() {
            return Err(crate::t!("error.bag_full"));
        }
        let it = self.equipment[slot.index()].take().unwrap();
        self.inventory.push(it);
        Ok(())
    }

    /// Finds an item anywhere on the hero (bag, worn, stash).
    pub fn find(&self, id: u32) -> Option<&Item> {
        self.inventory.iter().chain(self.equipment.iter().flatten()).chain(self.stash.iter()).find(|i| i.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levelling_carries_over() {
        let mut h = Hero::default();
        let ups = h.gain_xp(xp_to_next(1) + xp_to_next(2) + 5.0);
        assert_eq!(ups, 2);
        assert_eq!(h.level, 3);
        assert!((h.xp - 5.0).abs() < 1e-6);
    }
}
