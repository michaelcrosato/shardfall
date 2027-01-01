//! What a thing is worth to a hero as they are: with their skills, their passives and what they wear. It tells an upgrade
//! from a trinket (the green frame, the find on offer, where a ring goes) and chooses for whoever nobody chooses for:
//! the bot, a friend on the first player's screen. It is an estimate of how strong they are (what they deal in a
//! second against how much they stand), and of what a little more of each stat would add, in shares: 0.05 is a
//! twentieth stronger.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::combat::{monster_damage, spell_scale};
use super::data::{Behavior, Data, SkillDef};
use super::hero::{Hero, WeaponStats};
use super::items::{Item, ItemStats};
use super::skills::{Tweak, TweakField, tuned};
use super::stats::{Base, Mods, Sheet, Stat};
use super::tree::{Node, NodeKind};

/// Less than this is no upgrade worth stopping for.
pub const WORTHWHILE: f32 = 0.02;
/// What a unique power, and a change to a skill the estimate doesn't see, count for.
const POWER: f32 = 0.12;
const UNSEEN: f32 = 0.02;

/// What each thing adds to a hero's strength, in shares of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Worth {
    /// By one of each stat.
    stats: BTreeMap<Stat, f32>,
    /// By one more damage a second of the weapon in hand, and one percent of its critical strikes.
    dps: f32,
    crit: f32,
}

/// What the estimate goes by.
struct Made {
    level: f32,
    base: Base,
    skills: Vec<SkillDef>,
    weapon: WeaponStats,
    mods: Mods,
}

impl Made {
    fn of(h: &Hero, d: &Data, more: &[Tweak]) -> Made {
        let (gear, tree) = (h.gear(d), d.tree.bonus(&h.tree, &h.masteries));
        let mut mods = gear.mods;
        mods.merge(&tree.mods);
        mods.merge(&h.mods);
        let tweaks: Vec<Tweak> = tree.tweaks.iter().chain(more).cloned().collect();
        let bar = h.bar.iter().filter_map(|k| d.skill_id(k));
        let skills = bar.map(|id| tuned(d.skill(id), &tweaks)).collect();
        Made { level: h.level as f32, base: h.base(), skills, weapon: gear.weapon, mods }
    }

    /// What they deal in a second, doing what they can with the time and the mana there is: what strikes hardest for
    /// the time it takes first, as often as it may be used, and the rest after it.
    fn deals(&self, s: &Sheet) -> f32 {
        let (w, get) = (&self.weapon, |k| s.mods.get(k));
        let mut uses: Vec<(f32, f32, f32, f32)> = Vec::new(); // damage of one, its time, its mana, how long until the next
        let mut mana = s.mana_regen + s.mana_max * 0.02 + s.mana_on_hit * 1.5;
        for k in self.skills.iter().filter(|k| !matches!(k.behavior, Behavior::Blink | Behavior::Call)) {
            let mut hit = [0.0f32; 5];
            let el = k.element.index();
            let (speed, crit) = if k.is_attack() {
                hit[0] = (w.phys[0] + w.phys[1]) * 0.5 + get(Stat::AddedPhys);
                for (i, a) in [Stat::AddedFire, Stat::AddedCold, Stat::AddedLightning, Stat::AddedPoison].into_iter().enumerate()
                {
                    hit[i + 1] = get(a);
                }
                if el != 0 {
                    hit[el] += std::mem::take(&mut hit[0]);
                }
                let learnt = (s.skill_levels + if k.has("melee") { s.melee_levels } else { 0.0 }) * 2.0;
                let k = spell_scale(self.level + learnt) / spell_scale(self.level) * k.effect;
                hit.iter_mut().for_each(|x| *x *= k);
                (s.attack_speed * w.aps / 1.4, w.crit)
            } else {
                let learnt = (s.skill_levels + s.spell_levels) * 2.0;
                hit[el] = (k.base[0] + k.base[1]) * 0.5 * spell_scale(self.level + learnt) + get(Stat::AddedSpell);
                (s.cast_speed, 6.0)
            };
            let tags = k.tag_refs();
            let dealt: f32 = hit.iter().enumerate().map(|(i, x)| x * s.damage_mult(&tags, i)).sum();
            let crits = ((crit * s.crit_inc + s.crit_flat) / 100.0).clamp(0.0, 1.0);
            let dealt = dealt * (1.0 + crits * (s.crit_multi - 1.0));
            // How many it strikes at once, or how often one.
            let wide = 1.0 + 0.6 * s.area;
            let many = match k.behavior {
                Behavior::Melee => 1.0 + (k.angle / 360.0) * s.area.sqrt(),
                Behavior::Projectile => {
                    let n = (k.count + s.proj_count).max(1) as f32;
                    let through = (k.pierce + s.pierce + k.chain + s.chain) as f32;
                    n.sqrt() * (1.0 + 0.25 * through.min(4.0)) * if k.explode > 0.0 { wide } else { 1.0 }
                }
                Behavior::Field => k.duration * s.duration * wide * 0.6,
                Behavior::Rain | Behavior::Wave => k.count as f32 * 0.35 * wide,
                Behavior::Dash | Behavior::Charge => 1.4,
                Behavior::Buff => 0.5,
                _ => wide * (k.radius / 3.0).clamp(0.6, 1.6),
            };
            let channel = k.behavior == Behavior::Channel;
            let time = if channel { k.interval.max(0.05) } else { k.time } / speed.max(0.1);
            let cost = k.cost * s.mana_cost * if channel { k.interval.max(0.05) } else { 1.0 };
            if cost <= 0.0 {
                mana += k.mana_gain;
            }
            uses.push((dealt * many, time.max(0.05), cost, time.max(k.cooldown / s.cooldown.max(0.1))));
        }
        uses.sort_by(|a, b| (b.0 / b.1).total_cmp(&(a.0 / a.1)));
        let (mut left, mut dealt) = (1.0f32, 0.0);
        for (damage, time, cost, period) in uses {
            let times = (1.0 / period).min(left / time).min(if cost > 0.0 { mana / cost } else { f32::MAX }).max(0.0);
            dealt += damage * times;
            left -= times * time;
            mana -= times * cost;
        }
        dealt.max(0.1)
    }

    /// What it takes to fell them: blows of their level's foes, two in five of them elemental.
    fn stands(&self, s: &Sheet) -> f32 {
        let blow = monster_damage(self.level as u32) * 1.5;
        let armor = (s.armor / (s.armor + 6.0 * blow)).min(0.85);
        let burns = s.res[1..].iter().sum::<f32>() / 400.0;
        let past = (1.0 - 0.6 * s.evasion / 100.0) * (1.0 - 0.6 * s.block / 100.0);
        let through = (0.6 * (1.0 - armor) + 0.4 * (1.0 - burns)) * s.taken * past;
        let back = s.life_regen * 8.0 + s.life_on_hit * 12.0 + s.life_on_kill * 4.0;
        (s.life_max + back) / through.max(0.05)
    }

    fn strength(&self) -> f32 {
        let s = Sheet::compute(self.base, &self.mods);
        let deals = self.deals(&s);
        // (What is leeched is a little of what they deal; going faster keeps them out of harm.)
        let stands = self.stands(&s) * (1.0 + (s.life_leech * 2.0).min(0.5));
        deals * stands.powf(0.8) * (1.0 + 0.35 * (s.move_speed - 1.0))
    }
}

/// What the estimate doesn't see, or sees too coarsely, by one of it.
const SMALL: &[(Stat, f32)] = &[
    (Stat::ProjectileSpeed, 0.0004),
    (Stat::DurationInc, 0.0006),
    (Stat::Thorns, 0.0004),
    (Stat::BleedChance, 0.0015),
    (Stat::IgniteChance, 0.0015),
    (Stat::FreezeChance, 0.0025),
    (Stat::ShockChance, 0.0025),
    (Stat::PoisonChance, 0.0015),
    (Stat::AilmentInc, 0.0006),
    (Stat::ItemRarity, 0.0006),
    (Stat::GoldFind, 0.0003),
    (Stat::XpGain, 0.0012),
    (Stat::DodgeRecovery, 0.0008),
    (Stat::PotionInc, 0.0012),
    (Stat::ManaRegen, 0.0004),
    (Stat::Mana, 0.0002),
    (Stat::ManaInc, 0.0004),
];

impl Worth {
    /// To this hero, now.
    pub fn to(h: &Hero, d: &Data) -> Worth {
        let mut m = Made::of(h, d, &[]);
        let now = m.strength();
        let more = |m: &Made| m.strength() / now - 1.0;
        let mut out = Worth::default();
        for &s in Stat::ALL {
            // (Of what comes in ones, one; of the rest, a handful.)
            let whole = matches!(
                s,
                Stat::ProjectileCount | Stat::Pierce | Stat::Chain | Stat::SkillLevels | Stat::MeleeLevels | Stat::SpellLevels
            );
            let by = if whole { 1.0 } else { 5.0 };
            let was = m.mods.0.get(&s).copied();
            m.mods.add(s, by);
            let small = SMALL.iter().find(|x| x.0 == s).map_or(0.0, |x| x.1);
            let v = more(&m) / by + small;
            match was {
                Some(v) => drop(m.mods.0.insert(s, v)),
                None => drop(m.mods.0.remove(&s)),
            }
            if v.abs() > 1e-6 {
                out.stats.insert(s, v);
            }
        }
        let dps = (m.weapon.phys[0] + m.weapon.phys[1]) * 0.5 * m.weapon.aps;
        let phys = m.weapon.phys;
        m.weapon.phys = phys.map(|p| p * 1.1);
        out.dps = more(&m) / (dps * 0.1).max(0.1);
        m.weapon.phys = phys;
        m.weapon.crit += 1.0;
        out.crit = more(&m);
        out
    }

    fn mods<'a>(&self, all: impl Iterator<Item = (&'a Stat, &'a f32)>) -> f32 {
        all.map(|(s, v)| self.stats.get(s).copied().unwrap_or(0.0) * v).sum()
    }

    pub fn of_stats(&self, s: &ItemStats) -> f32 {
        let dps = (s.phys[0] + s.phys[1]) * 0.5 * s.aps;
        self.mods(s.mods.0.iter()) + dps * self.dps + s.crit * self.crit + if s.power.is_some() { POWER } else { 0.0 }
    }

    /// Of an item, worn.
    pub fn of(&self, it: &Item, d: &Data) -> f32 {
        self.of_stats(&it.stats(d))
    }

    fn of_mastery(&self, stats: &[(Stat, f32)], power: bool) -> f32 {
        self.mods(stats.iter().map(|(s, v)| (s, v))) + if power { POWER * 0.5 } else { 0.0 }
    }
}

impl Hero {
    /// What a passive adds: its stats, its change to a skill they use, the best of a mastery's choices.
    fn worth_of_node(&self, d: &Data, w: &Worth, now: f32, n: &Node) -> f32 {
        let own = w.of_mastery(&n.stats, n.power.is_some());
        let skill = n.tweaks.iter().filter(|t| t.skill == "*" || self.bar.contains(&t.skill));
        let skill: Vec<Tweak> = skill.filter(|t| t.field != TweakField::Element).cloned().collect();
        let skill = if skill.is_empty() { 0.0 } else { (Made::of(self, d, &skill).strength() / now - 1.0).max(0.0) + UNSEEN };
        let mastery = d.tree.masteries.get(&n.mastery).into_iter().flat_map(|m| &m.options);
        own + skill + mastery.map(|(_, stats, p)| w.of_mastery(stats, p.is_some())).fold(0.0, f32::max)
    }

    /// The passive to take next, for a hero no one is choosing for (the bot, a player who shares the screen): the first
    /// step of the way that gives the most for each point spent on it, a few points ahead. Never a keystone (they
    /// change how the hero has to be played).
    pub fn next_passive(&self, d: &Data) -> Option<u32> {
        if self.points() == 0 {
            return None;
        }
        let (w, now) = (Worth::to(self, d), Made::of(self, d, &[]).strength());
        let free = |id: u32| d.tree.node(id).filter(|n| n.kind != NodeKind::Keystone && !self.tree.contains(&n.id));
        let mut known = BTreeMap::new();
        let mut value =
            |id: u32| *known.entry(id).or_insert_with(|| d.tree.node(id).map_or(0.0, |n| self.worth_of_node(d, &w, now, n)));
        let next = |id: u32| -> Vec<u32> {
            let links = d.tree.node(id).into_iter().flat_map(|n| &n.links);
            links.copied().filter(|l| free(*l).is_some_and(|n| n.kind != NodeKind::Start)).collect()
        };
        let open = d.tree.nodes.iter().filter(|n| free(n.id).is_some() && d.tree.can_allocate(&self.tree, n.id));
        let ways = open.map(|n| (best(n.id, 0.0, &mut Vec::new(), &next, &mut value), n.id));
        ways.max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1))).map(|w| w.1)
    }

    /// A mastery taken without a choice yet, and the best of its free options.
    pub fn next_mastery(&self, d: &Data) -> Option<(u32, u8)> {
        let t = &d.tree;
        let w = Worth::to(self, d);
        self.tree.iter().find_map(|id| {
            let n = t.node(*id).filter(|n| !n.mastery.is_empty() && !self.masteries.contains_key(id))?;
            let same = |nid: &u32| t.node(*nid).is_some_and(|x| x.mastery == n.mastery);
            let used: Vec<u8> = self.masteries.iter().filter(|(nid, _)| same(nid)).map(|(_, o)| *o).collect();
            let options = (0u8..).zip(&t.masteries.get(&n.mastery)?.options).filter(|(o, _)| !used.contains(o));
            let worth = options.map(|(o, (_, stats, p))| (w.of_mastery(stats, p.is_some()), o));
            worth.max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1))).map(|b| (*id, b.1))
        })
    }
}

/// How many points ahead a way into the tree is looked at.
const AHEAD: usize = 8;

/// The most for each point on any way through `id`, after those gone already (and what they gave).
fn best(id: u32, sum: f32, way: &mut Vec<u32>, next: &dyn Fn(u32) -> Vec<u32>, value: &mut dyn FnMut(u32) -> f32) -> f32 {
    let sum = sum + value(id);
    way.push(id);
    let mut most = sum / way.len() as f32;
    if way.len() < AHEAD {
        for on in next(id) {
            if !way.contains(&on) {
                most = most.max(best(on, sum, way, next, value));
            }
        }
    }
    way.pop();
    most
}

/// What was last worked out, and for whom: it holds until they wear, learn or use something else.
#[derive(Clone, Debug, Default)]
pub struct Known(Vec<(Hero, Arc<Worth>)>);

impl Known {
    pub fn to(&mut self, h: &Hero, d: &Data) -> Arc<Worth> {
        let same = |k: &Hero| {
            (k.level, &k.bar, &k.tree, &k.masteries) == (h.level, &h.bar, &h.tree, &h.masteries)
                && (&k.equipment, &k.mods) == (&h.equipment, &h.mods)
        };
        if let Some(k) = self.0.iter().find(|k| same(&k.0)) {
            return k.1.clone();
        }
        let worth = Arc::new(Worth::to(h, d));
        // (One for each who plays in the world.)
        self.0.truncate(3);
        self.0.insert(0, (Hero { inventory: Vec::new(), stash: Vec::new(), ..h.clone() }, worth.clone()));
        worth
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arpg::data::data;
    use crate::arpg::items::{EquipSlot, RollSpec, roll_item};

    fn hero(d: &Data, who: &str, level: u32) -> Hero {
        let mut h = Hero::new_character(d, who);
        h.level = level;
        h.gear_up(d);
        h.grow(d);
        h
    }

    /// A staff for who casts, a maul for who strikes; and nothing that helps neither.
    #[test]
    fn each_to_their_own() {
        let d = data();
        let plain = |base: &str| Item::plain(900, d.base(base).unwrap(), 19);
        for (who, casts) in [("ysolde", true), ("kestrel", false)] {
            let h = hero(&d, who, 19);
            let w = Worth::to(&h, &d);
            let (staff, maul) = (w.of(&plain("quarterstaff"), &d), w.of(&plain("mallet"), &d));
            assert_eq!(staff > maul, casts, "{who}");
        }
    }

    /// The shares add up to about what wearing the thing does.
    #[test]
    fn the_estimate_holds_for_whole_things() {
        let d = data();
        let mut rng = crate::rng::Rng::new(4);
        for who in ["wanderer", "kestrel", "ysolde"] {
            let h = hero(&d, who, 16);
            let (w, now) = (Worth::to(&h, &d), Made::of(&h, &d, &[]).strength());
            let (mut right, mut all) = (0, 0);
            for k in 0..240 {
                let spec = RollSpec { level: 8 + k % 14, ..Default::default() };
                let Some(it) = roll_item(&d, &mut rng, spec, 5000 + k) else { continue };
                let to = EquipSlot::ALL.into_iter().find(|e| e.slot() == it.slot(&d)).unwrap();
                let said = w.of(&it, &d) - h.worn(to).map_or(0.0, |i| w.of(i, &d));
                let mut with = h.clone();
                with.equipment[to.index()] = Some(it);
                let is = Made::of(&with, &d, &[]).strength() / now - 1.0;
                if said.abs() > 0.05 && is.abs() > 0.02 {
                    (right, all) = (right + ((said > 0.0) == (is > 0.0)) as u32, all + 1);
                }
            }
            assert!(all > 25 && right as f32 > all as f32 * 0.9, "{who}: {right} of {all} told right");
        }
    }
}
