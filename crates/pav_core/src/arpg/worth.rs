//! What a thing is worth to a hero as they are: with their skills, their passives and what they wear. It tells an upgrade
//! from a trinket (the green frame, the find on offer, where a ring goes) and chooses for whoever nobody chooses for:
//! the bot, a friend on the first player's screen. It goes by an estimate of how strong they are: what they deal in a
//! second against how much they stand. An item is worn for the sake of it, all in all (`Worth::wearing`), so no two can
//! each be better than the other; for the hundreds of passives, what a little more of each stat would add does.
//! Both in shares: 0.05 is a twentieth stronger.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::combat::{monster_damage, spell_scale};
use super::data::{Behavior, Data, SkillDef};
use super::hero::{Hero, WeaponStats, also_off};
use super::items::{EquipSlot, Item};
use super::powers::{Power, PowerKind};
use super::skills::{Tweak, TweakField, tuned};
use super::stats::{Base, Mods, Sheet, Stat};
use super::tree::{Node, NodeKind};

/// Less than this is no upgrade worth stopping for.
pub const WORTHWHILE: f32 = 0.02;
/// What a unique power, and a change to a skill the estimate doesn't see, count for.
const POWER: f32 = 0.12;
const UNSEEN: f32 = 0.02;

/// A hero's strength, and what adds to it.
#[derive(Clone, Debug, Default)]
pub struct Worth {
    /// What they are made of, but for what they wear; that; and how strong it makes them.
    made: Made,
    worn: Vec<Option<Item>>,
    now: f32,
    /// What one more of each stat adds, in shares.
    stats: BTreeMap<Stat, f32>,
}

/// What the estimate goes by.
#[derive(Clone, Debug, Default)]
struct Made {
    level: f32,
    base: Base,
    skills: Vec<SkillDef>,
    weapon: WeaponStats,
    mods: Mods,
    powers: Vec<Power>,
}

/// A skill as it is used: what one use deals, and what its wounds go on to do; its time, its mana, and how long until the
/// next may come.
struct Use {
    deals: f32,
    time: f32,
    mana: f32,
    every: f32,
    /// How much of it slows who it is done to (freezing), and opens them to more (shock).
    holds: f32,
    opens: f32,
}

impl Made {
    /// But for what they wear.
    fn of(h: &Hero, d: &Data, more: &[Tweak]) -> Made {
        let tree = d.tree.bonus(&h.tree, &h.masteries);
        let mut mods = tree.mods;
        mods.merge(&h.mods);
        h.gift(d).into_iter().for_each(|gift| mods.merge(gift));
        let tweaks: Vec<Tweak> = tree.tweaks.iter().chain(more).cloned().collect();
        let bar = h.bar.iter().filter_map(|k| d.skill_id(k));
        let skills = bar.map(|id| tuned(d.skill(id), &tweaks)).collect();
        Made { level: h.level as f32, base: h.base(), skills, weapon: WeaponStats::fists(), mods, powers: tree.powers }
    }

    fn wearing<'a>(mut self, worn: impl Iterator<Item = &'a Option<Item>>, d: &Data) -> Made {
        for it in worn.flatten() {
            let s = it.stats(d);
            self.mods.merge(&s.mods);
            self.powers.extend(s.power);
            if s.aps > 0.0 {
                self.weapon = WeaponStats { phys: s.phys, aps: s.aps, crit: s.crit, reach: s.reach, ..self.weapon };
            }
        }
        self
    }

    fn power(&self, k: PowerKind) -> Option<&Power> {
        self.powers.iter().rfind(|p| p.kind == k)
    }

    fn uses(&self, s: &Sheet) -> Vec<Use> {
        let (w, get) = (&self.weapon, |k| s.mods.get(k));
        let share = |k| self.power(k).map_or(0.0, |p| p.a / 100.0);
        let (echo, slams) = (share(PowerKind::EchoStrike), share(PowerKind::MeteorSlam));
        let storm = self.power(PowerKind::StormCall).map_or(0.0, |p| p.b / 100.0 * p.a.min(2.0) * 0.7);
        let one = |k: &SkillDef| {
            let mut hit = [0.0f32; 5];
            let el = k.element.index();
            let (speed, crit) = if k.is_attack() {
                hit[0] = (w.phys[0] + w.phys[1]) * 0.5 + get(Stat::AddedPhys);
                let added = [Stat::AddedFire, Stat::AddedCold, Stat::AddedLightning, Stat::AddedPoison];
                added.into_iter().enumerate().for_each(|(i, a)| hit[i + 1] = get(a));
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
            let mut el = el;
            if let Some(p) = self.power(PowerKind::Convert) {
                el = (p.a.max(0.0) as usize).min(4);
                let all = hit.iter().sum();
                hit = [0.0; 5];
                hit[el] = all;
            }
            let tags = k.tag_refs();
            hit.iter_mut().enumerate().for_each(|(i, x)| *x *= s.damage_mult(&tags, i));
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
            let crits = ((crit * s.crit_inc + s.crit_flat) / 100.0).clamp(0.0, 1.0);
            let again = if k.has("melee") { echo } else { 0.0 } + if k.has("spell") { storm } else { 0.0 };
            let slam = if matches!(k.behavior, Behavior::Slam | Behavior::Leap) { slams } else { 0.0 };
            let many = many * (1.0 + crits * (s.crit_multi - 1.0)) * (1.0 + again + slam);
            // The wounds: of what is dealt, by the chance of each.
            let chance = |i: usize| (s.ailment[i] + if i == el { k.ailment } else { 0.0 }).clamp(0.0, 1.0);
            let wounds = (hit[0] * chance(0) * 0.35 + hit[1] * chance(1) * 0.45 + hit[4] * chance(4) * 0.3) * s.ailment_inc;
            let all: f32 = hit.iter().sum();
            let part = |i: usize| if all > 0.0 { hit[i] / all * chance(i) } else { 0.0 };
            let channel = k.behavior == Behavior::Channel;
            let time = (if channel { k.interval.max(0.05) } else { k.time } / speed.max(0.1)).max(0.05);
            let mana = k.cost * s.mana_cost * if channel { time } else { 1.0 };
            let every = time.max(k.cooldown / s.cooldown.max(0.1));
            Use { deals: (all + wounds) * many, time, mana, every, holds: part(2), opens: part(3) }
        };
        let used = self.skills.iter().filter(|k| !matches!(k.behavior, Behavior::Blink | Behavior::Call));
        used.map(one).collect()
    }

    /// What they deal in a second, doing what they can with the time and the mana there is: what strikes hardest for
    /// the time it takes first, as often as it may be used, and the rest after it. And how much of it holds its foes.
    fn deals(&self, s: &Sheet) -> (f32, f32) {
        let mut uses = self.uses(s);
        uses.sort_by(|a, b| (b.deals / b.time).total_cmp(&(a.deals / a.time)));
        let free = self.skills.iter().filter(|k| k.cost <= 0.0).map(|k| k.mana_gain).sum::<f32>();
        let mut mana = s.mana_regen + s.mana_max * 0.02 + s.mana_on_hit * 1.5 + free;
        let (mut left, mut dealt, mut opens, mut holds) = (1.0f32, 0.0, 0.0, 0.0);
        for u in uses {
            let paid = if u.mana > 0.0 { mana / u.mana } else { f32::MAX };
            let times = (1.0 / u.every).min(left / u.time).min(paid).max(0.0);
            left -= times * u.time;
            mana -= times * u.mana;
            let d = u.deals * times;
            (dealt, opens, holds) = (dealt + d, opens + d * u.opens, holds + d * u.holds);
        }
        let dealt = f32::max(dealt, 0.1);
        (dealt * (1.0 + 0.25 * opens / dealt), holds / dealt)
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
        let mut s = Sheet::compute(self.base, &self.mods);
        // (Who pays in blood has no mana: it is life, and so is what skills cost.)
        if let Some(p) = self.power(PowerKind::BloodMagic) {
            s.life_max += s.mana_max * p.a / 100.0;
            (s.mana_max, s.mana_on_hit) = (s.life_max * 0.5, s.life_on_hit);
            s.mana_regen = s.life_regen;
        }
        let (deals, holds) = self.deals(&s);
        // (What is leeched is a little of what they deal; what is frozen doesn't strike; going faster keeps them out of harm.)
        let stands = self.stands(&s) * (1.0 + (s.life_leech * 2.0).min(0.5) + 0.5 * holds);
        let blood = self.power(PowerKind::BloodMagic).is_some();
        let mana = |k: &Stat| matches!(k, Stat::Mana | Stat::ManaInc | Stat::ManaRegen);
        let small: f32 = SMALL.iter().filter(|(k, _)| !(blood && mana(k))).map(|(k, v)| self.mods.get(*k) * v).sum();
        let powers = self.powers.iter().filter(|p| self.served_by(p.kind, &s)).count();
        let besides = (1.0 + small).max(0.1) * (1.0 + POWER * powers as f32) * (1.0 + 0.35 * (s.move_speed - 1.0));
        deals * stands.powf(0.8) * besides
    }
}

impl Made {
    /// Whether a unique power is of use to them, of those the estimate can't put a number to. (An echo, a storm, a meteor
    /// and one element for all are in what they deal.)
    fn served_by(&self, k: PowerKind, s: &Sheet) -> bool {
        use PowerKind as P;
        match k {
            P::EchoStrike | P::StormCall | P::MeteorSlam | P::Convert | P::BloodMagic => false,
            P::BlockNova => s.block > 0.0,
            P::FrostCrits => s.crit_inc > 1.2 || s.crit_flat > 2.0,
            P::ManaShield => s.mana_max > s.life_max * 0.5,
            _ => true,
        }
    }
}

/// What the estimate doesn't see, or sees too coarsely, by one of it.
const SMALL: &[(Stat, f32)] = &[
    (Stat::ProjectileSpeed, 0.0004),
    (Stat::DurationInc, 0.0006),
    (Stat::Thorns, 0.0004),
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
        let made = Made::of(h, d, &[]);
        let worn = h.equipment.to_vec();
        let mut m = made.clone().wearing(worn.iter(), d);
        let now = m.strength();
        let mut stats = BTreeMap::new();
        for &s in Stat::ALL {
            // (Of what comes in ones, one; of the rest, a handful.)
            let whole = matches!(
                s,
                Stat::ProjectileCount | Stat::Pierce | Stat::Chain | Stat::SkillLevels | Stat::MeleeLevels | Stat::SpellLevels
            );
            let by = if whole { 1.0 } else { 5.0 };
            let was = m.mods.0.get(&s).copied();
            m.mods.add(s, by);
            let v = (m.strength() / now - 1.0) / by;
            match was {
                Some(v) => drop(m.mods.0.insert(s, v)),
                None => drop(m.mods.0.remove(&s)),
            }
            if v.abs() > 1e-6 {
                stats.insert(s, v);
            }
        }
        Worth { made, worn, now, stats }
    }

    /// How much stronger they are with that on at `at`, in place of what is there and what else comes off for it.
    pub fn wearing(&self, it: &Item, at: EquipSlot, d: &Data) -> f32 {
        if self.worn.is_empty() {
            return 0.0;
        }
        let also = also_off(&self.worn, d, it, at);
        let it = Some(it.clone());
        let on = self.worn.iter().enumerate().filter(|(i, _)| also.is_none_or(|a| a.index() != *i));
        let on = on.map(|(i, w)| if i == at.index() { &it } else { w });
        self.made.clone().wearing(on, d).strength() / self.now - 1.0
    }

    /// How much stronger so much more of one stat makes them.
    pub fn of_stat(&self, s: Stat, v: f32) -> f32 {
        self.stats.get(&s).copied().unwrap_or(0.0) * v
    }

    fn of_stats(&self, stats: &[(Stat, f32)], power: bool) -> f32 {
        let adds = stats.iter().map(|(s, v)| self.of_stat(*s, *v));
        adds.sum::<f32>() + if power { POWER * 0.5 } else { 0.0 }
    }
}

impl Hero {
    /// What a passive adds: its stats, its change to a skill they use, the best of a mastery's choices.
    fn worth_of_node(&self, d: &Data, w: &Worth, n: &Node) -> f32 {
        let own = w.of_stats(&n.stats, n.power.is_some());
        let skill = n.tweaks.iter().filter(|t| t.skill == "*" || self.bar.contains(&t.skill));
        let skill: Vec<Tweak> = skill.filter(|t| t.field != TweakField::Element).cloned().collect();
        let skill = if skill.is_empty() {
            0.0
        } else {
            (Made::of(self, d, &skill).wearing(self.equipment.iter(), d).strength() / w.now - 1.0).max(0.0) + UNSEEN
        };
        let mastery = d.tree.masteries.get(&n.mastery).into_iter().flat_map(|m| &m.options);
        own + skill + mastery.map(|(_, stats, p)| w.of_stats(stats, p.is_some())).fold(0.0, f32::max)
    }

    /// The passive to take next, for a hero no one is choosing for (the bot, a player who shares the screen): the first
    /// step of the way that gives the most for each point spent on it, a few points ahead. Never a keystone (they
    /// change how the hero has to be played).
    pub fn next_passive(&self, d: &Data) -> Option<u32> {
        if self.points() == 0 {
            return None;
        }
        let w = Worth::to(self, d);
        let free = |id: u32| d.tree.node(id).filter(|n| n.kind != NodeKind::Keystone && !self.tree.contains(&n.id));
        let mut known = BTreeMap::new();
        let mut value =
            |id: u32| *known.entry(id).or_insert_with(|| d.tree.node(id).map_or(0.0, |n| self.worth_of_node(d, &w, n)));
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
            let worth = options.map(|(o, (_, stats, p))| (w.of_stats(stats, p.is_some()), o));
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
                && k.character == h.character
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
    use crate::arpg::items::{EquipSlot, RollSpec, Slot, roll_item, upgrades};

    fn hero(d: &Data, who: &str, level: u32) -> Hero {
        let mut h = Hero::new_character(d, who);
        h.level = level;
        h.gear_up(d);
        h.grow(d);
        h
    }

    /// A staff for who casts, a maul for who strikes.
    #[test]
    fn each_to_their_own() {
        let d = data();
        let plain = |base: &str| Item::plain(900, d.base(base).unwrap(), 19);
        for (who, casts) in [("ysolde", true), ("kestrel", false)] {
            let w = Worth::to(&hero(&d, who, 19), &d);
            let of = |base| w.wearing(&plain(base), EquipSlot::Weapon, &d);
            assert_eq!(of("quarterstaff") > of("mallet"), casts, "{who}");
        }
    }

    /// A chance to freeze is of use to who deals cold, and to nobody else; as an echo of melee blows is to who strikes.
    #[test]
    fn what_cannot_help_is_worth_nothing() {
        let d = data();
        let gain = |who: &str, stat: Stat, value: f32| {
            let h = hero(&d, who, 38);
            let mut it = Item::plain(163, d.base("wraps").unwrap(), 38);
            let (w, plain) = (Worth::to(&h, &d), it.clone());
            it.mods.push(crate::arpg::items::Rolled { stat, value, affix: "x".into(), tier: 1, local: false, prefix: false });
            w.wearing(&it, EquipSlot::Gloves, &d) - w.wearing(&plain, EquipSlot::Gloves, &d)
        };
        assert!(gain("kestrel", Stat::FreezeChance, 12.0).abs() < 1e-4);
        assert!(gain("ysolde", Stat::FreezeChance, 12.0) > 0.002);
        let echo = |who: &str| {
            let h = hero(&d, who, 38);
            let of = |power| {
                let mut m = Made::of(&h, &d, &[]);
                m.powers.extend(power);
                m.strength()
            };
            of(Some(Power { kind: PowerKind::EchoStrike, a: 50.0, b: 0.0 })) / of(None)
        };
        assert!(echo("kestrel") > 1.15 && echo("ysolde") < 1.05, "{} {}", echo("kestrel"), echo("ysolde"));
    }

    /// Who pays for skills with their life has use of mana as life, and none of its coming back. And what one hero thinks of a
    /// thing is not what another does who wears the same.
    #[test]
    fn it_depends_on_who_asks() {
        let d = data();
        let mut h = hero(&d, "ysolde", 30);
        let keystone = d.tree.nodes.iter().find(|n| n.power.is_some_and(|p| p.kind == PowerKind::BloodMagic)).unwrap().id;
        let ring = |stat, value| {
            let mut it = Item::plain(900, d.base("iron_ring").unwrap(), 30);
            it.mods.push(crate::arpg::items::Rolled { stat, value, affix: "x".into(), tier: 1, local: false, prefix: true });
            it
        };
        let of = |h: &Hero, it: &Item| Worth::to(h, &d).wearing(it, EquipSlot::Ring2, &d);
        h.equipment[EquipSlot::Ring2.index()] = Some(Item::plain(899, d.base("iron_ring").unwrap(), 30));
        let (mana, back) = (ring(Stat::Mana, 40.0), ring(Stat::ManaRegen, 25.0));
        assert!(of(&h, &back) > 0.0);
        h.tree.insert(keystone);
        assert!(of(&h, &mana) > 0.02 && of(&h, &back).abs() < 1e-4, "{} {}", of(&h, &mana), of(&h, &back));
        // The same things on somebody else.
        let mut known = Known::default();
        h.tree.clear();
        let hers = known.to(&h, &d).now;
        h.character = "wanderer".into();
        assert!((known.to(&h, &d).now / hers - 1.0).abs() > 0.05, "another's gift is another's");
    }

    /// Of two finds never each is better than the other: putting on what is better would go on for ever.
    #[test]
    fn no_two_things_are_each_better_than_the_other() {
        use crate::arpg::items::upgrade;
        let d = data();
        for slot in [Slot::Weapon, Slot::Helmet, Slot::Gloves] {
            let mut rng = crate::rng::Rng::new(1);
            let base = hero(&d, "kestrel", 1);
            let mut seen: Vec<(Hero, Worth, Item)> = Vec::new();
            for k in 0..120 {
                let spec = RollSpec {
                    level: 1,
                    slot: Some(slot),
                    rarity: Some(crate::arpg::combat::Rarity::Rare),
                    ..Default::default()
                };
                let a = roll_item(&d, &mut rng, spec, 100 + k).unwrap();
                let mut me = base.clone();
                let Some((to, _)) = upgrade(&me.equipment, &a, &d, &Worth::to(&me, &d)) else { continue };
                me.equipment[to.index()] = Some(a.clone());
                let w = Worth::to(&me, &d);
                for (other, theirs, b) in &seen {
                    let both = upgrade(&me.equipment, b, &d, &w).is_some() && upgrade(&other.equipment, &a, &d, theirs).is_some();
                    assert!(!both, "{}: {} and {}", a.base, a.id, b.id);
                }
                seen.push((me, w, a));
            }
            assert!(seen.len() > 10, "{slot:?}: {} to choose from", seen.len());
        }
    }

    /// Whatever there is to choose from, one who wears what is better comes to an end of it, stronger each time; also with
    /// resistances at their cap, where one thing's are worth nothing until the other's are gone.
    #[test]
    fn what_is_better_is_not_worse_than_what_it_replaced() {
        let d = data();
        let mut worn = 0;
        for seed in 0..24 {
            let mut rng = crate::rng::Rng::new(seed);
            let mut h = hero(&d, ["wanderer", "kestrel", "ysolde"][seed as usize % 3], 30);
            h.mods.add(Stat::AllRes, 60.0);
            for k in 0..34 {
                let spec = RollSpec { level: 20 + k % 16, rarity_bonus: 200.0, ..Default::default() };
                h.inventory.extend(roll_item(&d, &mut rng, spec, 5000 + k));
            }
            let (mut steps, mut strong) = (0, Worth::to(&h, &d).now);
            loop {
                let w = Worth::to(&h, &d);
                assert!(
                    steps == 0 || w.now > strong * (1.0 + WORTHWHILE * 0.9),
                    "seed {seed}, step {steps}: {} after {strong}",
                    w.now
                );
                strong = w.now;
                let Some((id, to)) = upgrades(&h.equipment, &h.inventory, &d, &w).first().copied() else { break };
                h.equip(&d, id, Some(to)).unwrap();
                steps += 1;
                assert!(steps < 60, "seed {seed}: no end to it");
            }
            worn += steps;
        }
        assert!(worn > 60, "{worn} worn in all");
    }
}
