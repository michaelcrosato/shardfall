//! Agent tools for Shardfall: inspect and change the hero, spawn monsters, let a bot play,
//! list skills, reload the data folder. They work on any scene that runs the game (`arena`,
//! later the town and levels), headless or live (`pav live`).

use std::collections::BTreeMap;

use anyhow::{Result, anyhow, bail};
use glam::Vec3;
use pav_core::arpg::combat::{Rarity, Team};
use pav_core::arpg::data::data;
use pav_core::arpg::items::{EquipSlot, Item, RollSpec, Slot, roll_item, unique_item};
use pav_core::arpg::{GameCmd, Place};
use pav_core::issue::unknown;
use serde_json::{Value, json};

use crate::session::Session;
use crate::tools::{Args, Output, get_bool, get_f32, get_str, get_u64, round3, vec_arg};

fn game(s: &Session) -> Result<&pav_core::arpg::Game> {
    s.sim.state.game.as_deref().ok_or_else(|| anyhow!("this scene is not running Shardfall (try `load scene=arena`)"))
}

fn hero_json(s: &Session) -> Result<Value> {
    let g = game(s)?;
    let h = g.hero_actor();
    let d = data();
    Ok(json!({
        "name": g.hero.name,
        "character": g.hero.character_key(&d),
        "level": g.hero.level,
        "hardness": g.hardness().name(),
        "xp": g.hero.xp.floor(),
        "xp_next": pav_core::arpg::hero::xp_to_next(g.hero.level).ceil(),
        "gold": g.hero.gold,
        "kills": g.hero.kills,
        "deaths": g.hero.deaths,
        "potions": g.hero.potions,
        "life": h.map(|a| round3(a.life)),
        "life_max": h.map(|a| round3(a.sheet.life_max)),
        "mana": h.map(|a| round3(a.mana)),
        "mana_max": h.map(|a| round3(a.sheet.mana_max)),
        "dead": h.map(|a| a.dead),
        "weapon": g.hero.weapon.name,
        "bar": g.hero.bar,
        "place": format!("{:?}", g.place).to_lowercase(),
        "bag": g.hero.inventory.len(),
        "stash": g.hero.stash.len(),
        // The other playable characters' heroes, waiting in the Hall of Heroes.
        "hall": g.roster.iter().map(|(k, h)| json!({ "character": k, "level": h.level, "max_depth": h.max_depth })).collect::<Vec<_>>(),
        // A trial (scene trial/<id>, or the run `trials`): its clock, its score and the outcome.
        "trial": g.trial.as_ref().map(|t| {
            let v = t.view(g);
            json!({ "id": v.id, "left": round3(v.left), "score": v.score, "target": v.target, "outcome": v.outcome,
                "over": v.over, "run": v.run })
        }),
    }))
}

pub fn t_game(s: &mut Session, _: &Args) -> Result<Output> {
    let g = game(s)?;
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for a in g.actors.values().filter(|a| a.team == Team::Monster && !a.dead) {
        *counts.entry(format!("{} ({:?}, level {})", a.family, a.rarity, a.level).to_lowercase()).or_default() += 1;
    }
    Ok(Output::Json(json!({
        "hero": hero_json(s)?,
        "monsters_alive": g.monsters_alive(),
        "monsters": counts,
        "projectiles": g.shots.len(),
        "effects": g.effects.len(),
        "wave": g.arena.as_ref().map(|a| a.wave),
        // (What is on the screen: the hero's own come first, one after another.)
        "message": g.words.front().or(g.message.as_ref()).map(|m| pav_core::lines::display(m.0.clone())),
        "tick": s.sim.state.tick,
    })))
}

pub fn t_hero(s: &mut Session, a: &Args) -> Result<Output> {
    game(s)?;
    // (Looking changes nothing.)
    if a.is_empty() {
        return Ok(Output::Json(hero_json(s)?));
    }
    let mut g = s.sim.state.game.take().unwrap();
    let r = (|| -> Result<()> {
        if let Some(k) = get_str(a, "character") {
            // Play as another character (the Hall of Heroes' switch, from anywhere).
            let d = data();
            if d.character(k).is_none() {
                let keys: Vec<&str> = d.characters.iter().map(|c| c.key.as_str()).collect();
                bail!("no character '{k}' (game/heroes.toml has: {})", keys.join(", "));
            }
            if g.hero.character_key(&d) != k {
                pav_core::arpg::hall::switch(&mut g, &mut s.sim, k).map_err(|e| anyhow!(e))?;
            }
        }
        if let Some(l) = a.get("level") {
            g.hero.level = l.as_u64().ok_or_else(|| anyhow!("level must be a number"))?.max(1) as u32;
            g.hero.xp = 0.0;
        }
        if let Some(h) = get_str(a, "hardness") {
            use pav_core::arpg::Hardness;
            let names: Vec<&str> = Hardness::ALL.iter().map(|h| h.name()).collect();
            let found = Hardness::ALL.into_iter().find(|x| x.name() == h);
            g.hero.hardness = found.ok_or_else(|| anyhow!("hardness: {}", names.join(" | ")))?;
        }
        if a.contains_key("gold") {
            g.hero.gold = get_u64(a, "gold", 0)?;
        }
        if let Some(x) = a.get("xp").and_then(|v| v.as_f64()) {
            g.hero.gain_xp(x);
        }
        if let Some(k) = get_str(a, "skill") {
            let slot = get_u64(a, "slot", 0)? as usize;
            if slot > 5 {
                bail!("slot is 0-5");
            }
            if data().skill_id(k).is_none() {
                bail!("{}", data().no_skill(k));
            }
            g.hero.bar[slot] = k.to_string();
        }
        Ok(())
    })();
    let heal = a.get("heal").and_then(|v| v.as_bool()).unwrap_or(false) || a.contains_key("level");
    if heal {
        g.hero.potions = g.hero.potion_max;
    }
    pav_core::arpg::refresh_hero(&mut s.sim, &mut g, heal);
    g.relive(&mut s.sim);
    s.sim.state.game = Some(g);
    r?;
    Ok(Output::Json(hero_json(s)?))
}

pub fn t_monster(s: &mut Session, a: &Args) -> Result<Output> {
    let d = data();
    let Some(family) = get_str(a, "family") else {
        let list: Vec<Value> = d
            .families
            .iter()
            .map(|f| json!({"key": f.key, "name": f.name, "body": format!("{:?}", f.body).to_lowercase(), "archetype": format!("{:?}", f.archetype).to_lowercase(), "skills": f.skills}))
            .collect();
        return Ok(Output::Json(json!(list)));
    };
    if d.family(family).is_none() {
        bail!("{}", d.no_family(family));
    }
    let g = game(s)?;
    let level = get_u64(a, "level", g.hero.level as u64)? as u32;
    let rarity = match get_str(a, "rarity").unwrap_or("normal") {
        "normal" => Rarity::Normal,
        "magic" => Rarity::Magic,
        "rare" => Rarity::Rare,
        "unique" | "boss" => Rarity::Unique,
        o => bail!("{}", unknown("rarity", o, RARITIES)),
    };
    let count = get_u64(a, "count", 1)?.clamp(1, 60) as usize;
    let (feet, facing) = match s.sim.player() {
        Some(p) => {
            let ch = p.character.as_ref().unwrap();
            (p.pos - Vec3::Y * ch.height() * 0.5, ch.facing)
        }
        None => (Vec3::ZERO, 0.0),
    };
    let at = match vec_arg(a, "pos")?.filter(|v| v.len() == 3) {
        Some(v) => Vec3::new(v[0], v[1], v[2]),
        None => feet + Vec3::new(facing.sin(), 0.0, facing.cos()) * 6.0,
    };
    let aggro = a.get("aggro").and_then(|v| v.as_bool()).unwrap_or(true);
    let pack = g.next_pack;
    let mut ids = Vec::new();
    for i in 0..count {
        let ang = i as f32 * 2.4;
        let p = at + Vec3::new(ang.cos(), 0.0, ang.sin()) * (i as f32).sqrt() * 0.9;
        if let Some(id) = s.sim.spawn_monster(family, level, rarity, p, pack) {
            ids.push(id.0);
        }
    }
    if let Some(g) = s.sim.state.game.as_mut() {
        g.next_pack += 1;
        for id in &ids {
            if let Some(b) = g.actors.get_mut(&pav_core::EntityId(*id)).and_then(|a| a.brain.as_mut()) {
                b.aggro = aggro;
            }
        }
    }
    Ok(Output::Json(json!({ "spawned": ids, "family": family, "level": level, "rarity": format!("{rarity:?}").to_lowercase() })))
}

pub fn t_autoplay(s: &mut Session, a: &Args) -> Result<Output> {
    game(s)?;
    let secs = a.get("seconds").and_then(|v| v.as_f64()).unwrap_or(30.0).clamp(0.1, 3600.0);
    let ticks = (secs * s.sim.config.tick_rate.hz() as f64) as u64;
    let mut bot = pav_core::arpg::bot::Bot::default();
    bot.goal = vec_arg(a, "goal")?.filter(|v| v.len() == 3).map(|v| Vec3::new(v[0], v[1], v[2]));
    let t = std::time::Instant::now();
    let stats = bot.run(&mut s.sim, ticks);
    s.keep_events();
    s.sync_camera();
    let (hurt_by, fell_to) = crate::agent_tools::hurts(&stats);
    // (In a trial `hero.trial` says how it went, and what time was left.)
    Ok(Output::Json(json!({
        "stats": stats,
        "hurt_by": hurt_by,
        "fell_to": fell_to,
        "hero": hero_json(s)?,
        "wall_ms": t.elapsed().as_millis(),
    })))
}

/// Plays the running game's own bot tick by tick: Shardfall's (which remembers its route), or a
/// hook game's. A scene without a game gets no input.
#[derive(Default)]
pub(crate) struct BotPlayer(pav_core::arpg::bot::Bot);

impl BotPlayer {
    pub fn step(&mut self, s: &mut Session) {
        let input = if s.sim.state.game.is_some() { self.0.input(&s.sim) } else { s.sim.bot_input() };
        s.sim.step(&input);
    }
}

pub fn t_skills(_: &mut Session, a: &Args) -> Result<Output> {
    let d = data();
    let only = get_str(a, "key");
    let list: Vec<Value> = d
        .skills
        .iter()
        .filter(|k| only.is_none_or(|o| o == k.key))
        .map(|k| serde_json::to_value(k).unwrap_or_default())
        .collect();
    if list.is_empty() {
        bail!("{}", d.no_skill(only.unwrap_or("")));
    }
    Ok(Output::Json(json!(list)))
}

pub fn t_game_reload(_: &mut Session, _: &Args) -> Result<Output> {
    pav_core::arpg::data::reload(true).map_err(|e| anyhow!(e))?;
    let d = data();
    Ok(Output::Json(json!({ "skills": d.skills.len(), "families": d.families.len() })))
}

const RARITIES: [&str; 4] = ["normal", "magic", "rare", "unique"];

fn rarity_arg(a: &Args) -> Result<Option<Rarity>> {
    Ok(match get_str(a, "rarity") {
        None => None,
        Some("normal") => Some(Rarity::Normal),
        Some("magic") => Some(Rarity::Magic),
        Some("rare") => Some(Rarity::Rare),
        Some("unique") => Some(Rarity::Unique),
        Some(o) => bail!("{}", unknown("rarity", o, RARITIES)),
    })
}

fn slot_arg(a: &Args) -> Result<Option<Slot>> {
    match get_str(a, "slot") {
        None => Ok(None),
        Some(k) => Slot::ALL.iter().copied().find(|s| s.key() == k).map(Some).ok_or_else(|| {
            let slots = Slot::ALL.iter().map(|s| s.key());
            anyhow!(unknown("slot", k, slots))
        }),
    }
}

/// An item as JSON: name, rarity, level, tooltip lines.
pub fn item_json(it: &Item) -> Value {
    let d = data();
    let t = it.describe(&d);
    json!({
        "id": it.id,
        "name": t.name,
        "base": it.base,
        "rarity": format!("{:?}", it.rarity).to_lowercase(),
        "level": it.level,
        "kind": t.kind,
        "header": t.header,
        "implicit": t.implicit,
        "mods": t.mods.iter().map(|m| m.0.clone()).collect::<Vec<_>>(),
        "power": (!t.power.is_empty()).then_some(t.power),
        "value": it.value(),
    })
}

pub fn t_loot_roll(s: &mut Session, a: &Args) -> Result<Output> {
    let d = data();
    let level = get_u64(a, "level", s.sim.state.game.as_ref().map(|g| g.hero.level as u64).unwrap_or(10))? as u32;
    let count = get_u64(a, "count", 5)?.clamp(1, 20000) as usize;
    let mut rng = pav_core::rng::Rng::new(get_u64(a, "seed", 1)?);
    let spec = RollSpec {
        level,
        rarity: rarity_arg(a)?,
        slot: slot_arg(a)?,
        rarity_bonus: a.get("bonus").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
    };
    let items: Vec<Item> = (0..count).filter_map(|i| roll_item(&d, &mut rng, spec, i as u32 + 1)).collect();
    if count <= 20 {
        return Ok(Output::Json(json!(items.iter().map(item_json).collect::<Vec<_>>())));
    }
    // A summary: how loot is distributed.
    let mut rarity: BTreeMap<String, usize> = BTreeMap::new();
    let mut slots: BTreeMap<String, usize> = BTreeMap::new();
    let mut affixes: BTreeMap<String, usize> = BTreeMap::new();
    let mut uniques: BTreeMap<String, usize> = BTreeMap::new();
    let mut values = Vec::new();
    for it in &items {
        *rarity.entry(format!("{:?}", it.rarity).to_lowercase()).or_default() += 1;
        *slots.entry(it.slot(&d).key().to_string()).or_default() += 1;
        for m in &it.mods {
            if !m.affix.is_empty() {
                *affixes.entry(m.affix.clone()).or_default() += 1;
            }
        }
        if !it.unique.is_empty() {
            *uniques.entry(it.unique.clone()).or_default() += 1;
        }
        values.push(it.value());
    }
    values.sort();
    let mut top: Vec<(String, usize)> = affixes.into_iter().collect();
    top.sort_by_key(|t| std::cmp::Reverse(t.1));
    let never: Vec<&str> = d
        .affixes
        .iter()
        .filter(|af| af.reached(level) > 0 && !top.iter().any(|t| t.0 == af.key))
        .map(|af| af.key.as_str())
        .collect();
    Ok(Output::Json(json!({
        "items": items.len(),
        "level": level,
        "rarity": rarity,
        "slots": slots,
        "uniques": uniques,
        "affixes_most": top.iter().take(12).collect::<Vec<_>>(),
        "affixes_least": top.iter().rev().take(8).collect::<Vec<_>>(),
        "affixes_never_rolled": never,
        "value": { "min": values.first(), "median": values.get(values.len() / 2), "max": values.last() },
    })))
}

pub fn t_give(s: &mut Session, a: &Args) -> Result<Output> {
    game(s)?;
    let d = data();
    let level = get_u64(a, "level", game(s)?.hero.level as u64)? as u32;
    let (rarity, slot) = (rarity_arg(a)?, slot_arg(a)?);
    let mut g = s.sim.state.game.take().unwrap();
    let id = g.hero.new_id();
    let item = if let Some(u) = get_str(a, "unique") {
        match d.unique(u) {
            Some(def) => Ok(unique_item(&d, &mut s.sim.state.rng, def, level, id)),
            None => Err(anyhow!(unknown("unique", u, d.uniques.iter().map(|u| u.key.as_str())))),
        }
    } else if let Some(b) = get_str(a, "base") {
        d.base(b).map(|b| Item::plain(id, b, level)).ok_or_else(|| anyhow!(d.no_base(b)))
    } else {
        let spec = RollSpec { level, rarity, slot, rarity_bonus: 0.0 };
        roll_item(&d, &mut s.sim.state.rng, spec, id).ok_or_else(|| anyhow!("nothing fits"))
    };
    let item = match item {
        Ok(i) => i,
        Err(e) => {
            s.sim.state.game = Some(g);
            return Err(e);
        }
    };
    let json = item_json(&item);
    g.hero.inventory.push(item);
    g.inv_changed();
    s.sim.state.game = Some(g);
    if a.get("equip").and_then(|v| v.as_bool()).unwrap_or(false) {
        s.sim.step(&pav_core::InputFrame { cmd: Some(GameCmd::Equip(id)), ..Default::default() });
        s.keep_events();
    }
    Ok(Output::Json(json!({ "item": json, "hero": hero_json(s)? })))
}

pub fn t_inventory(s: &mut Session, a: &Args) -> Result<Output> {
    let g = game(s)?;
    let brief = a.get("brief").and_then(|v| v.as_bool()).unwrap_or(false);
    let show = |it: &Item| {
        if brief { json!(format!("#{} {} ({:?}, level {})", it.id, it.name, it.rarity, it.level)) } else { item_json(it) }
    };
    let worn: BTreeMap<&str, Value> =
        EquipSlot::ALL.iter().filter_map(|e| g.hero.worn(*e).map(|it| (e.key(), show(it)))).collect();
    Ok(Output::Json(json!({
        "place": format!("{:?}", g.place).to_lowercase(),
        "gold": g.hero.gold,
        "worn": worn,
        "bag": g.hero.inventory.iter().map(show).collect::<Vec<_>>(),
        "stash": g.hero.stash.iter().map(show).collect::<Vec<_>>(),
        "vendor": g.vendor.iter().map(|it| { let mut v = show(it); if let Some(o) = v.as_object_mut() { o.insert("price".into(), json!(pav_core::arpg::cmd::buy_price(it))); } v }).collect::<Vec<_>>(),
        "on_ground": g.loot.iter().map(|l| json!({ "id": l.item.id, "name": l.item.name, "rarity": format!("{:?}", l.item.rarity).to_lowercase(), "pos": [round3(l.pos.x), round3(l.pos.y), round3(l.pos.z)] })).collect::<Vec<_>>(),
        "powers": g.hero.powers.iter().map(|p| p.describe()).collect::<Vec<_>>(),
        "weapon": g.hero.weapon,
    })))
}

/// Every menu action (`GameCmd`) as `game_cmd do=` has it, and what it goes by.
const ACTIONS: &[(&str, &str)] = &[
    ("pickup", "id"),
    ("equip", "id (slot)"),
    ("unequip", "slot"),
    ("drop", "id"),
    ("sell", "id"),
    ("sell_all", "rarity"),
    ("buy", "id"),
    ("temper", "slot"),
    ("gamble", "slot (weapon, offhand, helmet, body, gloves, boots, belt, amulet, ring)"),
    ("brew", "name=flask | strength"),
    ("stash", "id"),
    ("take", "id"),
    ("auto_loot", "rarity"),
    ("sort", ""),
    ("bar", "slot 0-5, skill"),
    ("allocate", "id (a node of the tree)"),
    ("refund", "id"),
    ("respec", ""),
    ("mastery", "id, option"),
    ("learn", "what suits the hero best, with every point"),
    ("travel", "place, depth"),
    ("use", "spot"),
    ("release", "spot (the Menagerie's)"),
    ("reroll", "(the Menagerie's)"),
    ("character", "name"),
    ("hardness", "name=story | normal | hard | brutal | nightmare"),
];

/// The name of each. (Another `GameCmd` doesn't compile until it has one here; give it its line above, and its way in
/// `cmd_of`.)
fn action_of(c: &GameCmd) -> &'static str {
    match c {
        GameCmd::Pickup(_) => "pickup",
        GameCmd::Equip(_) | GameCmd::EquipTo(..) => "equip",
        GameCmd::Unequip(_) => "unequip",
        GameCmd::Drop(_) => "drop",
        GameCmd::Sell(_) => "sell",
        GameCmd::SellAll(_) => "sell_all",
        GameCmd::Buy(_) => "buy",
        GameCmd::Temper(_) => "temper",
        GameCmd::Gamble(_) => "gamble",
        GameCmd::Brew(_) => "brew",
        GameCmd::Stash(_) => "stash",
        GameCmd::Take(_) => "take",
        GameCmd::AutoLoot(_) => "auto_loot",
        GameCmd::Sort => "sort",
        GameCmd::Bar(..) => "bar",
        GameCmd::Allocate(_) => "allocate",
        GameCmd::Refund(_) => "refund",
        GameCmd::Respec => "respec",
        GameCmd::Mastery(..) => "mastery",
        GameCmd::Learn => "learn",
        GameCmd::Travel(_) => "travel",
        GameCmd::Use(_) => "use",
        GameCmd::Release(_) => "release",
        GameCmd::Reroll => "reroll",
        GameCmd::Character(_) => "character",
        GameCmd::Hardness(_) => "hardness",
    }
}

/// The menu action `what`, from a tool's arguments.
fn cmd_of(what: &str, a: &Args) -> Result<GameCmd> {
    let d = data();
    let id = || -> Result<u32> { Ok(get_u64(a, "id", 0)? as u32) };
    let eslot = || -> Result<u8> {
        let k = get_str(a, "slot").ok_or_else(|| anyhow!("slot is required"))?;
        Ok(EquipSlot::from_key(k).ok_or_else(|| anyhow!(unknown("slot", k, EquipSlot::ALL.iter().map(|s| s.key()))))?.index()
            as u8)
    };
    Ok(match what {
        "pickup" => GameCmd::Pickup(id()?),
        "equip" if a.contains_key("slot") => GameCmd::EquipTo(id()?, eslot()?),
        "equip" => GameCmd::Equip(id()?),
        "unequip" => GameCmd::Unequip(eslot()?),
        "drop" => GameCmd::Drop(id()?),
        "sell" => GameCmd::Sell(id()?),
        "buy" => GameCmd::Buy(id()?),
        "temper" => GameCmd::Temper(eslot()?),
        "stash" => GameCmd::Stash(id()?),
        "take" => GameCmd::Take(id()?),
        "sell_all" => GameCmd::SellAll(get_u64(a, "rarity", 0)? as u8),
        "auto_loot" => GameCmd::AutoLoot(get_u64(a, "rarity", 1)? as u8),
        "sort" => GameCmd::Sort,
        "bar" => {
            let slot = a.get("slot").and_then(|x| x.as_u64().or_else(|| x.as_str()?.parse().ok())).filter(|s| *s < 6);
            let slot = slot.ok_or_else(|| anyhow!("slot 0-5 is required"))? as u8;
            let k = get_str(a, "skill").ok_or_else(|| anyhow!("skill is required"))?;
            GameCmd::Bar(slot, d.skill_id(k).ok_or_else(|| anyhow!(d.no_skill(k)))?)
        }
        "travel" => GameCmd::Travel(place_arg(a)?.code()),
        "use" => GameCmd::Use(get_u64(a, "spot", 0)? as u32),
        "character" => {
            let k = get_str(a, "name").ok_or_else(|| anyhow!("name=KEY is required (a game/heroes.toml character)"))?;
            GameCmd::Character(
                d.character_index(k)
                    .ok_or_else(|| anyhow!(unknown("character", k, d.characters.iter().map(|c| c.key.as_str()))))?
                    as u8,
            )
        }
        "gamble" => {
            let k = get_str(a, "slot").ok_or_else(|| anyhow!("slot is required"))?;
            let i = Slot::ALL.iter().position(|s| s.key() == k);
            GameCmd::Gamble(i.ok_or_else(|| anyhow!(unknown("slot", k, Slot::ALL.iter().map(|s| s.key()))))? as u8)
        }
        "brew" => GameCmd::Brew(match get_str(a, "name") {
            Some("flask") => 0,
            Some("strength") => 1,
            o => bail!("{}", unknown("brew", o.unwrap_or(""), ["flask", "strength"])),
        }),
        "allocate" => GameCmd::Allocate(id()?),
        "refund" => GameCmd::Refund(id()?),
        "respec" => GameCmd::Respec,
        "mastery" => GameCmd::Mastery(id()?, get_u64(a, "option", 0)? as u8),
        "learn" => GameCmd::Learn,
        "release" => GameCmd::Release(get_u64(a, "spot", 0)? as u32),
        "reroll" => GameCmd::Reroll,
        "hardness" => {
            use pav_core::arpg::Hardness;
            let k = get_str(a, "name").ok_or_else(|| anyhow!("name is required"))?;
            let i = Hardness::ALL.iter().position(|h| h.name() == k);
            GameCmd::Hardness(i.ok_or_else(|| anyhow!(unknown("difficulty", k, Hardness::ALL.map(|h| h.name()))))? as u8)
        }
        o => bail!("{}", unknown("action", o, ACTIONS.iter().map(|x| x.0))),
    })
}

pub fn t_game_cmd(s: &mut Session, a: &Args) -> Result<Output> {
    game(s)?;
    let what = get_str(a, "do").ok_or_else(|| anyhow!("'do' is required (do=help lists them)"))?;
    if what == "help" {
        return Ok(Output::Json(
            ACTIONS.iter().map(|(k, by)| (k.to_string(), json!(by))).collect::<serde_json::Map<_, _>>().into(),
        ));
    }
    let cmd = cmd_of(what, a)?;
    let floaters_before = game(s)?.floaters.len();
    s.sim.step(&pav_core::InputFrame { cmd: Some(cmd), ..Default::default() });
    s.keep_events();
    s.sync_camera();
    // Complaints float over the hero; report them.
    let g = game(s)?;
    let said: Vec<String> =
        g.floaters.iter().skip(floaters_before).filter(|f| !f.text.is_empty()).map(|f| f.text.clone()).collect();
    Ok(Output::Json(json!({ "did": action_of(&cmd), "said": said, "scene": s.sim.state.scene, "hero": hero_json(s)? })))
}

/// A tiny software canvas for diagrams (no GPU needed).
pub struct Canvas {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
}

impl Canvas {
    pub fn new(w: u32, h: u32, bg: [u8; 3]) -> Self {
        let mut px = vec![255u8; (w * h * 4) as usize];
        for p in px.chunks_mut(4) {
            p[..3].copy_from_slice(&bg);
        }
        Self { w, h, px }
    }
    fn blend(&mut self, x: i32, y: i32, c: [u8; 3], a: f32) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
            return;
        }
        let i = ((y as u32 * self.w + x as u32) * 4) as usize;
        for (k, ck) in c.iter().enumerate() {
            self.px[i + k] = (self.px[i + k] as f32 * (1.0 - a) + *ck as f32 * a) as u8;
        }
    }
    pub fn disc(&mut self, cx: f32, cy: f32, r: f32, c: [u8; 3]) {
        let (x0, x1, y0, y1) = ((cx - r - 1.0) as i32, (cx + r + 1.0) as i32, (cy - r - 1.0) as i32, (cy + r + 1.0) as i32);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                let a = (r + 0.5 - d).clamp(0.0, 1.0);
                if a > 0.0 {
                    self.blend(x, y, c, a);
                }
            }
        }
    }
    /// A circle outline.
    pub fn ring(&mut self, cx: f32, cy: f32, r: f32, width: f32, c: [u8; 3]) {
        let (x0, x1, y0, y1) =
            ((cx - r - width) as i32, (cx + r + width) as i32, (cy - r - width) as i32, (cy + r + width) as i32);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                let a = (width * 0.5 + 0.5 - (d - r).abs()).clamp(0.0, 1.0);
                if a > 0.0 {
                    self.blend(x, y, c, a);
                }
            }
        }
    }

    /// Width in pixels of a number drawn with `number`.
    pub fn number_width(&self, n: usize, scale: f32) -> f32 {
        let digits = n.to_string().len() as f32;
        digits * 4.0 * scale - scale
    }

    /// A number in a 3x5 pixel font (marks on screenshots).
    pub fn number(&mut self, x: f32, y: f32, n: usize, scale: f32, c: [u8; 3]) {
        const GLYPHS: [u16; 10] = [
            0b111_101_101_101_111,
            0b010_110_010_010_111,
            0b111_001_111_100_111,
            0b111_001_111_001_111,
            0b101_101_111_001_001,
            0b111_100_111_001_111,
            0b111_100_111_101_111,
            0b111_001_001_001_001,
            0b111_101_111_101_111,
            0b111_101_111_001_111,
        ];
        for (i, ch) in n.to_string().chars().enumerate() {
            let g = GLYPHS[ch.to_digit(10).unwrap_or(0) as usize];
            let ox = x + i as f32 * 4.0 * scale;
            for row in 0..5 {
                for col in 0..3 {
                    if g & (1 << (14 - (row * 3 + col))) != 0 {
                        let (px, py) = (ox + col as f32 * scale, y + row as f32 * scale);
                        self.rect((px, py), (px + scale, py + scale), c, 1.0);
                    }
                }
            }
        }
    }

    /// A filled axis-aligned rectangle (pixel coordinates, any corner order).
    pub fn rect(&mut self, a: (f32, f32), b: (f32, f32), c: [u8; 3], alpha: f32) {
        let (x0, x1) = (a.0.min(b.0).round() as i32, a.0.max(b.0).round() as i32);
        let (y0, y1) = (a.1.min(b.1).round() as i32, a.1.max(b.1).round() as i32);
        for y in y0..y1 {
            for x in x0..x1 {
                self.blend(x, y, c, alpha);
            }
        }
    }
    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), width: f32, c: [u8; 3]) {
        let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        let n = (len / 0.7).ceil().max(1.0) as i32;
        for i in 0..=n {
            let t = i as f32 / n as f32;
            self.disc(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, width * 0.5, c);
        }
    }
}

pub fn t_tree_map(s: &mut Session, a: &Args) -> Result<Output> {
    use pav_core::arpg::tree::NodeKind;
    let d = data();
    let t = &d.tree;
    let size = get_u64(a, "size", 1200)?.clamp(256, 4096) as u32;
    let rings = get_u64(a, "rings", 2)? as u32;
    let alloc = s.sim.state.game.as_ref().map(|g| g.hero.tree.clone()).unwrap_or_default();
    let shown: Vec<&pav_core::arpg::tree::Node> = t.nodes.iter().filter(|n| n.ring <= rings).collect();
    let extent = shown.iter().map(|n| n.pos.length()).fold(1.0f32, f32::max) + 1.0;
    let scale = size as f32 * 0.5 / extent;
    let at = |p: glam::Vec2| (size as f32 * 0.5 + p.x * scale, size as f32 * 0.5 + p.y * scale);
    let mut c = Canvas::new(size, size, [18, 17, 22]);
    let col = |n: &pav_core::arpg::tree::Node| {
        let k = t.sectors.get(n.sector as usize).map(|s| s.color).unwrap_or([0.8; 3]);
        [(k[0] * 255.0) as u8, (k[1] * 255.0) as u8, (k[2] * 255.0) as u8]
    };
    for n in &shown {
        for l in &n.links {
            let Some(m) = t.node(*l).filter(|m| m.ring <= rings && m.id > n.id) else { continue };
            let on = alloc.contains(&n.id) && alloc.contains(&m.id);
            c.line(at(n.pos), at(m.pos), if on { 3.0 } else { 1.5 }, if on { [240, 220, 150] } else { [70, 66, 72] });
        }
    }
    for n in &shown {
        let (x, y) = at(n.pos);
        let r = match n.kind {
            NodeKind::Start => 9.0,
            NodeKind::Keystone => 8.0,
            NodeKind::Notable => 6.0,
            NodeKind::Mastery => 5.5,
            NodeKind::Skill => 4.5,
            NodeKind::Astral if n.lore == "star" => 4.5,
            _ => 3.2,
        } * (size as f32 / 1200.0).sqrt();
        let base = col(n);
        let fill = if alloc.contains(&n.id) || n.kind == NodeKind::Start { [250, 235, 170] } else { base };
        if matches!(n.kind, NodeKind::Keystone | NodeKind::Notable | NodeKind::Mastery) {
            c.disc(x, y, r + 1.5, [230, 230, 230]);
        }
        if n.kind == NodeKind::Skill {
            c.disc(x, y, r + 1.5, [140, 220, 255]);
        }
        c.disc(x, y, r, fill);
    }
    let png = pav_render::capture::encode_png(size, size, &c.px)?;
    let path = std::path::PathBuf::from(get_str(a, "out").map(String::from).unwrap_or("out/tree.png".into()));
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&path, &png)?;
    let count = |k: NodeKind| t.nodes.iter().filter(|n| n.kind == k && n.ring == 0).count();
    let meta = json!({
        "path": path,
        "nodes_main": t.nodes.iter().filter(|n| n.ring == 0).count(),
        "nodes_total": t.nodes.len(),
        "notables": count(NodeKind::Notable),
        "keystones": count(NodeKind::Keystone),
        "masteries": count(NodeKind::Mastery),
        "skill_nodes": count(NodeKind::Skill),
        "astral_rings": t.nodes.iter().map(|n| n.ring).max(),
        "allocated": alloc.len(),
    });
    Ok(Output::Image { png, path: Some(path), meta })
}

/// Runs one game command as an input frame; returns complaints that floated up.
fn run_cmd(s: &mut Session, cmd: GameCmd) -> Vec<String> {
    let before = s.sim.state.game.as_ref().map(|g| g.floaters.len()).unwrap_or(0);
    s.sim.step(&pav_core::InputFrame { cmd: Some(cmd), ..Default::default() });
    s.keep_events();
    s.sim
        .state
        .game
        .as_ref()
        .map(|g| g.floaters.iter().skip(before).filter(|f| !f.text.is_empty()).map(|f| f.text.clone()).collect())
        .unwrap_or_default()
}

pub fn t_tree(s: &mut Session, a: &Args) -> Result<Output> {
    use pav_core::arpg::tree::NodeKind;
    game(s)?;
    let d = data();
    let t = &d.tree;
    let find_node = |q: &str| -> Option<u32> {
        if let Ok(id) = q.parse::<u32>() {
            return t.node(id).map(|n| n.id);
        }
        let q = q.to_lowercase();
        t.nodes
            .iter()
            .filter(|n| n.ring == 0)
            .find(|n| n.name.to_lowercase() == q)
            .or_else(|| t.nodes.iter().find(|n| n.name.to_lowercase().contains(&q) || n.key == q))
            .map(|n| n.id)
    };
    let mut said = Vec::new();
    if let Some(q) = get_str(a, "take") {
        let id = find_node(q).ok_or_else(|| anyhow!("no node matches '{q}'"))?;
        let alloc = game(s)?.hero.tree.clone();
        let path = t.path_to(&alloc, id).ok_or_else(|| anyhow!("no path"))?;
        for p in path {
            said.extend(run_cmd(s, GameCmd::Allocate(p)));
        }
    }
    if let Some(q) = get_str(a, "refund") {
        let id = find_node(q).ok_or_else(|| anyhow!("no node matches '{q}'"))?;
        said.extend(run_cmd(s, GameCmd::Refund(id)));
    }
    if a.get("respec").and_then(|v| v.as_bool()).unwrap_or(false) {
        said.extend(run_cmd(s, GameCmd::Respec));
    }
    if crate::tools::get_bool(a, "learn", false)? {
        said.extend(run_cmd(s, GameCmd::Learn));
    }
    if let Some(q) = get_str(a, "mastery") {
        let id = find_node(q).ok_or_else(|| anyhow!("no node matches '{q}'"))?;
        said.extend(run_cmd(s, GameCmd::Mastery(id, get_u64(a, "option", 0)? as u8)));
    }
    let g = game(s)?;
    let alloc = &g.hero.tree;
    let describe = |n: &pav_core::arpg::tree::Node| {
        json!({
            "id": n.id,
            "name": n.name,
            "kind": format!("{:?}", n.kind).to_lowercase(),
            "does": t.describe(n),
            "allocated": alloc.contains(&n.id),
            "points_away": if alloc.contains(&n.id) { 0 } else { t.path_to(alloc, n.id).map(|p| p.len()).unwrap_or(0) },
        })
    };
    let found: Vec<Value> = match get_str(a, "find") {
        Some(q) => {
            let q = q.to_lowercase();
            t.nodes
                .iter()
                .filter(|n| n.ring == 0 || a.get("astral").and_then(|v| v.as_bool()).unwrap_or(false))
                .filter(|n| {
                    q == "keystone" && n.kind == NodeKind::Keystone
                        || n.name.to_lowercase().contains(&q)
                        || t.describe(n).iter().any(|l| l.to_lowercase().contains(&q))
                })
                .take(40)
                .map(describe)
                .collect()
        }
        None => Vec::new(),
    };
    let bonus = t.bonus(alloc, &g.hero.masteries);
    let mut lines: Vec<String> = bonus.mods.0.iter().map(|(st, v)| pav_core::arpg::stats::describe(*st, *v)).collect();
    lines.extend(bonus.powers.iter().map(|p| p.describe()));
    for tw in &bonus.tweaks {
        let name = d.skill_id(&tw.skill).map(|i| d.skill(i).name.clone()).unwrap_or_default();
        lines.push(tw.describe(&name));
    }
    Ok(Output::Json(json!({
        "points": g.hero.points(),
        "allocated": alloc.len(),
        "tree_gives": lines,
        "found": found,
        "said": said,
        "refund_cost": g.hero.refund_cost(),
        "respec_cost": g.hero.respec_cost(),
        "nodes": t.nodes.iter().filter(|n| n.ring == 0).count(),
    })))
}

// ------------------------------------------------------------------------------ creatures

fn genome_opts(a: &Args) -> Result<pav_core::arpg::genome::GenomeOpts> {
    use pav_core::params::ChoiceParam;
    let body = match get_str(a, "body") {
        None => None,
        Some(b) => Some(
            pav_core::puppet::BodyPlan::NAMES
                .iter()
                .position(|n| *n == b)
                .map(pav_core::puppet::BodyPlan::from_index)
                .ok_or_else(|| anyhow!(unknown("body", b, pav_core::puppet::BodyPlan::NAMES.iter().copied())))?,
        ),
    };
    let element = match get_str(a, "element") {
        None => None,
        Some(e) => Some(
            pav_core::arpg::data::Element::ALL
                .iter()
                .copied()
                .find(|x| x.name().eq_ignore_ascii_case(e))
                .ok_or_else(|| anyhow!(unknown("element", e, pav_core::arpg::data::Element::ALL.iter().map(|x| x.name()))))?,
        ),
    };
    let parts = match get_str(a, "parts") {
        None => None,
        Some(list) => Some(
            list.split(',')
                .map(|p| {
                    pav_core::parts::AttachKind::NAMES
                        .iter()
                        .position(|n| *n == p.trim())
                        .map(pav_core::parts::AttachKind::from_index)
                        .ok_or_else(|| anyhow!(unknown("part", p, pav_core::parts::AttachKind::NAMES.iter().copied())))
                })
                .collect::<Result<Vec<_>>>()?,
        ),
    };
    Ok(pav_core::arpg::genome::GenomeOpts { body, archetype: get_str(a, "archetype").map(String::from), element, parts })
}

fn genome_json(g: &pav_core::arpg::genome::Genome) -> Value {
    json!({
        "seed": g.seed,
        "name": g.name,
        "body": format!("{:?}", g.body).to_lowercase(),
        "archetype": g.archetype,
        "brain": format!("{:?}", g.brain).to_lowercase(),
        "element": g.element.name(),
        "size": round3(g.puppet.scale),
        "parts": g.puppet.parts.iter().map(|p| format!("{:?} x{:.1}{}", p.kind, p.size, if p.count > 0 { format!(" ({})", p.count) } else { String::new() }).to_lowercase()).collect::<Vec<_>>(),
        "skills": g.skills,
        "life": round3(g.life),
        "damage": round3(g.damage),
        "speed": round3(g.speed),
        "powers": g.powers.iter().map(|p| p.describe()).collect::<Vec<_>>(),
        "colors": [g.puppet.skin.clone(), g.puppet.shirt.clone(), g.puppet.accent.clone()],
    })
}

pub fn t_genome(s: &mut Session, a: &Args) -> Result<Output> {
    let d = data();
    let seed = get_u64(a, "seed", 1)?;
    let level = get_u64(a, "level", 10)? as u32;
    let g = pav_core::arpg::genome::Genome::generate(&d, seed, level, &genome_opts(a)?).map_err(|e| anyhow!(e))?;
    let mut out = genome_json(&g);
    if a.get("spawn").and_then(|v| v.as_bool()).unwrap_or(false) {
        game(s)?;
        let feet = s.sim.player().map(|p| p.pos - Vec3::Y * p.character.as_ref().unwrap().height() * 0.5).unwrap_or_default();
        let spec = g.spec(&d);
        let mut gm = s.sim.state.game.take().unwrap();
        let pack = gm.next_pack;
        gm.next_pack += 1;
        let id = pav_core::arpg::spawn_spec_into(
            &mut s.sim,
            &mut gm,
            &spec,
            level,
            Rarity::Normal,
            feet + Vec3::new(0.0, 0.0, -6.0),
            pack,
        );
        s.sim.state.game = Some(gm);
        out["spawned"] = json!(id.map(|i| i.0));
    }
    Ok(Output::Json(out))
}

pub fn t_bestiary(_: &mut Session, a: &Args) -> Result<Output> {
    let d = data();
    let count = get_u64(a, "count", 20)?.clamp(1, 5000);
    let level = get_u64(a, "level", 10)? as u32;
    let start = get_u64(a, "seed", 1)?;
    let opts = genome_opts(a)?;
    let mut list = Vec::new();
    let mut by: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
    let mut names = std::collections::BTreeSet::new();
    for i in 0..count {
        let g = pav_core::arpg::genome::Genome::generate(&d, start + i, level, &opts).map_err(|e| anyhow!(e))?;
        for (k, v) in [
            ("body", format!("{:?}", g.body).to_lowercase()),
            ("archetype", g.archetype.clone()),
            ("element", g.element.name().to_string()),
            ("parts", g.puppet.parts.len().to_string()),
        ] {
            *by.entry(k.into()).or_default().entry(v).or_default() += 1;
        }
        for p in &g.puppet.parts {
            *by.entry("part kinds".into()).or_default().entry(format!("{:?}", p.kind).to_lowercase()).or_default() += 1;
        }
        names.insert(g.name.clone());
        if list.len() < 30 {
            list.push(json!(format!(
                "#{} {} — {} {} ({}), {}",
                g.seed,
                g.name,
                g.element.name(),
                format!("{:?}", g.body).to_lowercase(),
                g.archetype,
                g.skills.join("/")
            )));
        }
    }
    Ok(Output::Json(json!({ "count": count, "distinct_names": names.len(), "spread": by, "examples": list })))
}

pub fn t_boss(s: &mut Session, a: &Args) -> Result<Output> {
    let d = data();
    let Some(key) =
        get_str(a, "key").map(String::from).or_else(|| a.get("seed").and_then(|v| v.as_u64()).map(|x| format!("gen:{x}")))
    else {
        let list: Vec<Value> = d
            .bosses
            .iter()
            .map(|b| json!({ "key": b.key, "name": b.name, "title": b.title, "phases": b.phases.iter().map(|p| json!({ "at": p.at, "say": p.say })).collect::<Vec<_>>() }))
            .collect();
        return Ok(Output::Json(json!({ "bosses": list, "generated": "seed=N spawns a generated boss" })));
    };
    game(s)?;
    let level = get_u64(a, "level", game(s)?.hero.level as u64)? as u32;
    let feet = s.sim.player().map(|p| p.pos - Vec3::Y * p.character.as_ref().unwrap().height() * 0.5).unwrap_or_default();
    let mut gm = s.sim.state.game.take().unwrap();
    let id = gm.spawn_boss(&mut s.sim, &key, level, feet + Vec3::new(0.0, 0.0, -9.0));
    s.sim.state.game = Some(gm);
    let id = id.ok_or_else(|| anyhow!(d.no_boss(&key)))?;
    let g = game(s)?;
    let b = &g.actors[&id];
    Ok(Output::Json(
        json!({ "spawned": id.0, "name": b.name, "life": round3(b.sheet.life_max), "level": level, "skills": b.skills.iter().map(|k| d.skill(*k).key.clone()).collect::<Vec<_>>() }),
    ))
}

/// The creature a tool should show: seed=, family=, boss=, or the hero.
fn creature_look(s: &Session, a: &Args) -> Result<(String, pav_core::puppet::PuppetDef, Option<pav_core::arpg::data::SkillDef>)> {
    let d = data();
    let level = get_u64(a, "level", 20)? as u32;
    let first_skill = |skills: &[u16]| skills.first().map(|k| d.skill(*k).clone());
    if let Some(k) = get_str(a, "boss") {
        let def = pav_core::arpg::boss::boss_def(&d, k, level).ok_or_else(|| anyhow!(d.no_boss(k)))?;
        let spec = pav_core::arpg::boss::boss_spec(&d, &def, level).map_err(|e| anyhow!(e))?;
        return Ok((spec.name.clone(), spec.puppet.clone(), first_skill(&spec.skills)));
    }
    if let Some(k) = get_str(a, "family") {
        let f = d.family(k).ok_or_else(|| anyhow!(d.no_family(k)))?;
        return Ok((f.name.clone(), f.puppet.clone(), first_skill(&f.skill_ids)));
    }
    if let Some(k) = get_str(a, "character") {
        // A playable character, as a new hero of theirs looks: in their starting kit.
        let c = d.character(k).ok_or_else(|| {
            let keys: Vec<&str> = d.characters.iter().map(|c| c.key.as_str()).collect();
            anyhow!("no character '{k}' (game/heroes.toml has: {})", keys.join(", "))
        })?;
        let hero = pav_core::arpg::hero::Hero::new_character(&d, &c.key);
        let look = pav_core::arpg::hero_look(&c.puppet_over(&s.sim.config.puppet), &hero, &d);
        let first = c.bar.first().and_then(|k| d.skill_id(k)).map(|i| d.skill(i).clone());
        return Ok((c.full_name(), look, first));
    }
    if a.contains_key("seed") || a.contains_key("body") || a.contains_key("archetype") || a.contains_key("parts") {
        let g = pav_core::arpg::genome::Genome::generate(&d, get_u64(a, "seed", 1)?, level, &genome_opts(a)?)
            .map_err(|e| anyhow!(e))?;
        let spec = g.spec(&d);
        return Ok((g.name.clone(), g.puppet.clone(), first_skill(&spec.skills)));
    }
    let p = s.sim.player().and_then(|p| p.character.as_ref()?.puppet.clone()).map(|p| (*p).clone()).unwrap_or_default();
    Ok(("the hero".into(), p, d.skill_id("slash").map(|i| d.skill(i).clone())))
}

/// `creature_look` with `def=` applied: JSON puppet fields laid over the chosen creature
/// (`{"parts": [{"kind": "wings"}], "shirt": "#3050a0"}`), or a whole new one with
/// `{"body": "quadruped", ...}` and nothing else chosen.
fn authored_look(s: &Session, a: &Args) -> Result<(String, pav_core::puppet::PuppetDef, Option<pav_core::arpg::data::SkillDef>)> {
    use pav_core::params::ChoiceParam;
    let (mut name, look, skill) = creature_look(s, a)?;
    let Some(over) = a.get("def") else { return Ok((name, look, skill)) };
    let over: Value = match over {
        Value::String(t) => serde_json::from_str(t).map_err(|e| anyhow!("def is not JSON: {e}"))?,
        v => v.clone(),
    };
    let Value::Object(fields) = over else { bail!("def must be a JSON object of puppet fields") };
    // A new body plan starts from that plan's preset, not the chosen creature's proportions.
    let mut base = match fields.get("body").and_then(|b| b.as_str()) {
        Some(b) if b != look.body.name() => {
            let plan = pav_core::puppet::BodyPlan::NAMES
                .iter()
                .position(|n| *n == b)
                .map(pav_core::puppet::BodyPlan::from_index)
                .ok_or_else(|| anyhow!(unknown("body", b, pav_core::puppet::BodyPlan::NAMES.iter().copied())))?;
            name = format!("a new {b}");
            serde_json::to_value(pav_core::puppet::PuppetDef::preset(plan))?
        }
        _ => serde_json::to_value(&look)?,
    };
    if let Value::Object(m) = &mut base {
        for (k, v) in fields {
            m.insert(k, v);
        }
    }
    let def: pav_core::puppet::PuppetDef = serde_json::from_value(base).map_err(|e| anyhow!("def: {e}"))?;
    // An imported figure stands at its own proportions.
    let def = if def.figure.is_empty() {
        def
    } else {
        pav_core::figure::get(&def.figure).map_err(|e| anyhow!("def.figure: {e}"))?.fit(&def)
    };
    Ok((format!("{name} (authored)"), def, skill))
}

/// Room around a creature in `turntable`/`animsheet`: the box around its poses spans at most
/// 1/FRAME_MARGIN of the frame.
const FRAME_MARGIN: f32 = 1.15;

/// Renders a creature alone on a small floor: from several angles, or through an action. The
/// camera holds still and frames the box around every frame's pose, so tall horns, long tails,
/// leaps and lunges all stay in the picture.
/// What the subject does across the frames of `creature_frames`.
#[derive(Clone, Copy)]
enum Motion {
    /// Stands still while the camera goes round it.
    Turn,
    /// Plays a move from start to end (its hit at `hit`, the alternate swing on `side < 0`).
    Act { anim: pav_core::moves::MoveId, hit: f32, side: f32 },
    /// Plays a motion clip from start to end.
    Clip { id: u32, dur: f32, flags: u8 },
}

fn creature_frames(
    s: &mut Session,
    look: pav_core::puppet::PuppetDef,
    frames: usize,
    size: u32,
    motion: Motion,
    tilt: f32,
) -> Result<Vec<Vec<u8>>> {
    s.gpu()?;
    let mut tmp = Session::new("empty", 1)?;
    tmp.gpu = s.gpu.take();
    if let Some(p) = tmp.sim.state.player.take() {
        tmp.sim.despawn(p);
    }
    let id = tmp.sim.spawn_npc("subject", Vec3::new(0.5, 0.0, 0.5), 0.0, look.clone(), None, None);
    tmp.sim.run(20, &pav_core::InputFrame::default());
    tmp.camera.params.tilt = tilt;
    tmp.camera.params.fov = 38.0;
    tmp.camera.params.height_offset = 0.0;
    tmp.camera.params.follow_lag = 0.0;
    // Frame i: the camera's yaw, and the subject's animation advanced to it.
    let step = |i: usize, st: &mut pav_core::puppet::PuppetState| {
        let u = i as f32 / (frames - 1).max(1) as f32;
        match motion {
            Motion::Turn => 30.0 + i as f32 * 360.0 / frames as f32,
            Motion::Act { anim, hit, side } => {
                st.set_action(anim, u, hit, side);
                st.time += 0.05;
                60.0
            }
            Motion::Clip { id, dur, flags } => {
                (st.clip, st.clip_t, st.clip_w, st.clip_flags, st.clip2) = (id, dur * u, 1.0, flags, 0);
                st.time += 0.05;
                60.0
            }
        }
    };
    let mut shots = Vec::with_capacity(frames);
    let r = (|| -> Result<()> {
        // Pose every frame as the view will and frame the box around all of them.
        let e = tmp.sim.state.entities.get(id).ok_or_else(|| anyhow!("subject did not spawn"))?;
        let ch = e.character.as_ref().ok_or_else(|| anyhow!("subject has no body"))?;
        let (feet, mut st, rig) = (e.pos - Vec3::Y * ch.height() * 0.5, ch.anim, ch.rig.as_ref().map(|r| r.view()));
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        let mut views = Vec::with_capacity(frames);
        for i in 0..frames {
            tmp.camera.params.yaw = step(i, &mut st);
            let fwd = tmp.camera.forward();
            let (a, b) = crate::agent_tools::pose_bounds(&pav_core::puppet::pose(&look, &st, rig.as_ref(), feet, fwd));
            (lo, hi) = (lo.min(a), hi.max(b));
            views.push((fwd, tmp.camera.up(), tmp.camera.ground_axes().1));
        }
        let centre = (lo + hi) * 0.5;
        // Creatures of ordinary build keep the distance their scale always gave them; anything
        // that would spill out of that (tall horns, long tails, wide swings) backs the camera off
        // until every corner of the box sits inside the square frame.
        let reach = (tmp.camera.params.fov.to_radians() * 0.5).tan() / FRAME_MARGIN;
        let mut distance = 2.2 + look.scale * 2.6;
        for (fwd, up, right) in views {
            for k in 0..8 {
                let corner = Vec3::new(
                    if k & 1 == 0 { lo.x } else { hi.x },
                    if k & 2 == 0 { lo.y } else { hi.y },
                    if k & 4 == 0 { lo.z } else { hi.z },
                );
                let q = corner - centre;
                distance = distance.max(q.dot(up).abs().max(q.dot(right).abs()) / reach - q.dot(fwd));
            }
        }
        tmp.sim.state.focus = centre;
        tmp.camera.params.distance = distance;
        for i in 0..frames {
            let ch = tmp
                .sim
                .state
                .entities
                .get_mut(id)
                .and_then(|e| e.character.as_mut())
                .ok_or_else(|| anyhow!("subject is gone"))?;
            tmp.camera.params.yaw = step(i, &mut ch.anim);
            shots.push(tmp.render(size, size)?);
        }
        Ok(())
    })();
    s.gpu = tmp.gpu.take();
    r?;
    Ok(shots)
}

fn save_png(a: &Args, default: &str, png: &[u8]) -> Result<std::path::PathBuf> {
    let path = std::path::PathBuf::from(get_str(a, "out").map(String::from).unwrap_or(default.into()));
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&path, png)?;
    Ok(path)
}

pub fn t_turntable(s: &mut Session, a: &Args) -> Result<Output> {
    let (name, look, _) = authored_look(s, a)?;
    let body = crate::agent_tools::anatomy(&look);
    let angles = get_u64(a, "angles", 8)?.clamp(1, 16) as usize;
    let size = get_u64(a, "size", 256)?.clamp(64, 1024) as u32;
    let shots = creature_frames(s, look, angles, size, Motion::Turn, 22.0)?;
    let cols = get_u64(a, "columns", 4)? as u32;
    let (tw, th, px) = pav_render::capture::tile_frames(&shots, size, size, cols);
    let png = pav_render::capture::encode_png(tw, th, &px)?;
    let path = save_png(a, "out/turntable.png", &png)?;
    Ok(Output::Image {
        png,
        path: Some(path.clone()),
        meta: json!({ "creature": name, "angles": angles, "path": path, "anatomy": body, "def": look_json(a) }),
    })
}

pub fn t_animsheet(s: &mut Session, a: &Args) -> Result<Output> {
    let d = data();
    let (name, look, first) = authored_look(s, a)?;
    let frames = get_u64(a, "frames", 8)?.clamp(2, 24) as usize;
    let size = get_u64(a, "size", 220)?.clamp(64, 1024) as u32;
    let side = if get_f32(a, "side", 1.0)? < 0.0 { -1.0 } else { 1.0 };
    let (motion, meta) = if let Some(c) = get_str(a, "clip") {
        // A motion clip, start to end.
        let lib = pav_core::clips::library();
        let id = lib.find(c).ok_or_else(|| anyhow!("no clip '{c}' (the clips tool lists them)"))?;
        let clip = lib.get(id).ok_or_else(|| anyhow!("no clip '{c}'"))?;
        let mut flags = 0;
        for (k, f) in
            [("mirror", pav_core::clips::MIRROR), ("upper", pav_core::clips::UPPER), ("travel", pav_core::clips::TRAVEL)]
        {
            if get_bool(a, k, false)? {
                flags |= f;
            }
        }
        let full = lib.name_of(id).unwrap_or_default();
        (
            Motion::Clip { id, dur: clip.dur, flags },
            json!({ "clip": full, "seconds": clip.dur, "loop": clip.looping, "desc": clip.desc }),
        )
    } else if let Some(m) = get_str(a, "move") {
        // Any move by name, at its own timing unless hit= says where the hit lands.
        let anim = pav_core::moves::MoveId::named(m).filter(|m| m.index() != 0).ok_or_else(|| {
            anyhow!("unknown move '{m}' (anim/moves.toml has: {})", pav_core::moves::table().names().join(", "))
        })?;
        let table = pav_core::moves::table();
        let mv = pav_core::moves::played(&table, anim.index(), side).cloned().unwrap_or_default();
        let own = (mv.wind + mv.hit * mv.active) / (mv.wind + mv.active + mv.recover).max(1e-3);
        let hit = get_f32(a, "hit", own)?;
        (Motion::Act { anim, hit, side }, json!({ "move": mv.name, "about": mv.about, "hit": hit }))
    } else {
        let def = match get_str(a, "skill") {
            Some(k) => d.skill_id(k).map(|i| d.skill(i).clone()).ok_or_else(|| anyhow!(d.no_skill(k)))?,
            None => first.ok_or_else(|| anyhow!("no skill to show"))?,
        };
        // Which swing of a combo (1, 2, 3...): alternate swings come from the other side.
        let combo = get_u64(a, "swing", 1)?.max(1) as u32 - 1;
        let side = if combo % 2 == 1 { -side } else { side };
        // A biped with a captured attack for the skill strikes with it, as in the game.
        let captured = (look.body == pav_core::puppet::BodyPlan::Biped)
            .then(|| pav_core::clips::attack_clip(&look, &def.key, combo))
            .flatten()
            .and_then(|(id, strike)| pav_core::clips::with(id, |c| (id, strike, c.dur)));
        match captured {
            Some((id, strike, dur)) => (
                Motion::Clip { id, dur, flags: 0 },
                json!({ "skill": def.key, "swing": combo + 1, "clip": pav_core::clips::library().name_of(id), "strike": strike, "seconds": dur }),
            ),
            None => {
                // The look's own move for the skill (`attack_moves`), or the skill's.
                let (anim, side) = pav_core::moves::attack_move(&look, &def.key, combo, side).unwrap_or((def.anim, side));
                (Motion::Act { anim, hit: def.hit, side }, json!({ "skill": def.key, "swing": combo + 1, "move": anim.name() }))
            }
        }
    };
    let tilt = get_f32(a, "tilt", 22.0)?.clamp(0.0, 89.0);
    let shots = creature_frames(s, look, frames, size, motion, tilt)?;
    let cols = get_u64(a, "columns", 8)? as u32;
    let (tw, th, px) = pav_render::capture::tile_frames(&shots, size, size, cols);
    let png = pav_render::capture::encode_png(tw, th, &px)?;
    let path = save_png(a, "out/animsheet.png", &png)?;
    let mut meta = meta;
    meta["creature"] = json!(name);
    meta["frames"] = json!(frames);
    meta["path"] = json!(path);
    Ok(Output::Image { png, path: Some(path.clone()), meta })
}

/// `place=town|arena|lab|level` (with `depth=` for levels).
fn place_arg(a: &Args) -> Result<Place> {
    Ok(match get_str(a, "place").unwrap_or("town") {
        "town" => Place::Town,
        "arena" => Place::Arena,
        "lab" => Place::Lab,
        "level" => Place::Level(get_u64(a, "depth", 1)?.max(1) as u32),
        o => bail!("unknown place '{o}' (town, arena, lab, level)"),
    })
}

fn plan_json(p: &pav_core::arpg::world::LevelPlan) -> Value {
    json!({
        "depth": p.depth,
        "label": p.label(),
        "name": p.name,
        "about": p.about,
        "endless": p.endless,
        "theme": p.theme.key,
        "palette": { "floor": p.theme.floor, "wall": p.theme.wall, "accent": p.theme.accent, "light": p.theme.light, "sky": p.theme.sky },
        "materials": { "floor": p.theme.floor_mat, "wall": p.theme.wall_mat, "pillar": p.theme.pillar_mat, "cap": p.theme.cap_mat },
        "mechanics": p.mechanics.iter().map(|m| json!({ "key": m.key(), "name": m.name(), "hint": m.hint(), "weight": p.weight(*m) })).collect::<Vec<_>>(),
        "rooms": p.rooms,
        "boss": p.boss,
        "monster_level": p.monster_level,
        "families": p.theme.families,
        "favoured_archetypes": p.archetypes,
        "genome_share": round3(p.genome_share),
    })
}

fn feature_name(k: &pav_core::arpg::mechanics::FeatureKind) -> &'static str {
    use pav_core::arpg::mechanics::FeatureKind as F;
    match k {
        F::Shrine { .. } => "shrine",
        F::Keg { .. } => "keg",
        F::Spikes { .. } => "spikes",
        F::Gate { .. } => "gate",
        F::Wind { .. } => "wind",
        F::Totem => "totem",
        F::Lava { .. } => "lava",
        F::Ice { .. } => "ice",
        F::Crumble { .. } => "crumble",
        F::Well { .. } => "well",
        F::Chest { .. } => "chest",
        F::Bubble { .. } => "bubble",
    }
}

/// What a depth is (no args: the level being played, with its live state).
pub fn t_level(s: &mut Session, a: &Args) -> Result<Output> {
    let d = data();
    if let Some(depth) = a.get("depth").map(|_| get_u64(a, "depth", 1)) {
        let depth = depth?.max(1) as u32;
        let to = get_u64(a, "to", depth as u64)?.max(depth as u64) as u32;
        if to > depth {
            let list: Vec<Value> = (depth..=to.min(depth + 60)).map(|n| plan_json(&pav_core::arpg::world::plan(&d, n))).collect();
            return Ok(Output::Json(json!({ "designed": pav_core::arpg::world::designed(&d), "levels": list })));
        }
        return Ok(Output::Json(plan_json(&pav_core::arpg::world::plan(&d, depth))));
    }
    let g = game(s)?;
    let lv = g.level.as_ref().ok_or_else(|| anyhow!("not in a level (try `level depth=3`, or `go place=level depth=3`)"))?;
    let mut by_kind: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
    for (i, f) in lv.features.iter().enumerate() {
        let state = match &f.kind {
            pav_core::arpg::mechanics::FeatureKind::Shrine { boon, used } => json!({ "boon": boon.name(), "used": used }),
            pav_core::arpg::mechanics::FeatureKind::Gate { to, .. } => json!({ "to": to }),
            pav_core::arpg::mechanics::FeatureKind::Well { lit } => json!({ "lit": lit }),
            pav_core::arpg::mechanics::FeatureKind::Chest { state, wave, .. } => {
                json!({ "state": format!("{state:?}").to_lowercase(), "wave": wave })
            }
            pav_core::arpg::mechanics::FeatureKind::Keg { fuse } => json!({ "exploded": *fuse < 0.0 }),
            pav_core::arpg::mechanics::FeatureKind::Totem => json!({ "alive": f.entity.is_some() }),
            _ => json!({}),
        };
        by_kind
            .entry(feature_name(&f.kind))
            .or_default()
            .push(json!({ "i": i, "room": f.room, "pos": [round3(f.pos.x), round3(f.pos.z)], "state": state }));
    }
    let hero = g.hero_id.and_then(|h| s.sim.state.entities.get(h)).map(|e| e.pos);
    if get_bool(a, "rooms", false)? {
        let rooms: Vec<Value> = lv
            .layout
            .rooms
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let (c, size) = (r.rect.center(), r.rect.size());
                json!({ "i": i, "role": format!("{:?}", r.role).to_lowercase(), "shape": format!("{:?}", r.shape).to_lowercase(),
                        "center": [round3(c.x), round3(c.y)], "size": [round3(size.x), round3(size.y)], "seen": lv.seen[i] })
            })
            .collect();
        return Ok(Output::Json(json!({ "depth": lv.depth, "hero_room": hero.and_then(|p| lv.room_at(p)), "rooms": rooms })));
    }
    Ok(Output::Json(json!({
        "depth": lv.depth,
        "label": lv.label,
        "name": lv.name,
        "mechanics": lv.mechanics.iter().map(|m| m.key()).collect::<Vec<_>>(),
        "rooms": lv.layout.rooms.len(),
        "rooms_seen": lv.seen.iter().filter(|x| **x).count(),
        "hero_room": hero.and_then(|p| lv.room_at(p)),
        "exit_open": lv.exit_open,
        "boss": if lv.boss_name.is_empty() { None } else { Some(&lv.boss_name) },
        "monsters_alive": g.monsters_alive(),
        "features": by_kind,
        "spots": g.spots.iter().enumerate().map(|(i, s)| json!({ "i": i, "kind": format!("{:?}", s.kind).to_lowercase(), "name": pav_core::arpg::lines::spot_name(&s.name), "pos": [round3(s.pos.x), round3(s.pos.z)] })).collect::<Vec<_>>(),
        "time": round3(lv.time),
    })))
}

/// Travel anywhere at once (waypoints unlocked as needed): the place is built around the hero.
pub fn t_go(s: &mut Session, a: &Args) -> Result<Output> {
    let place = place_arg(a)?;
    let g = s.sim.state.game.as_mut().ok_or_else(|| anyhow!("this scene is not running Shardfall"))?;
    if let Place::Level(n) = place {
        g.hero.max_depth = g.hero.max_depth.max(n);
    }
    if let Some(key) = get_str(a, "omen") {
        let d = data();
        let all = || d.omens.iter().map(|o| o.key.as_str());
        let Place::Level(n) = place else { bail!("omen= is over a level: place=level depth=N") };
        if !all().any(|k| k == key) {
            bail!("{}", pav_core::issue::unknown("omen", key, all()));
        }
        s.sim.state.game.as_mut().unwrap().omen = Some((n, key.into()));
    }
    let said = run_cmd(s, GameCmd::Travel(place.code()));
    s.sync_camera();
    let g = game(s)?;
    let omen = g.omen_here(&data()).map(|o| o.name());
    Ok(Output::Json(json!({
        "place": g.place.name(),
        "omen": omen,
        "said": said,
        "scene": s.sim.state.scene,
        "monsters_alive": g.monsters_alive(),
    })))
}

/// Puts the hero next to a level feature (shrine, keg, gate, totem, lava, well, chest, bubble,
/// spikes, wind, ice, crumble), the exit, the portal or the boss: the quickest way to look at one.
pub fn t_goto_feature(s: &mut Session, a: &Args) -> Result<Output> {
    let kind = get_str(a, "kind").ok_or_else(|| anyhow!("kind is required (shrine, keg, gate, exit, ...)"))?;
    let nth = get_u64(a, "n", 0)? as usize;
    let g = game(s)?;
    let lv = g.level.as_ref().ok_or_else(|| anyhow!("not in a level"))?;
    let pos = match kind {
        "exit" => g.spots.iter().find(|s| s.kind == pav_core::arpg::SpotKind::Exit).map(|s| s.pos),
        "portal" => g.spots.iter().find(|s| s.kind == pav_core::arpg::SpotKind::Portal).map(|s| s.pos),
        "boss" => lv.boss.and_then(|b| s.sim.feet(b)),
        k => lv.features.iter().filter(|f| feature_name(&f.kind) == k).nth(nth).map(|f| f.pos),
    }
    .ok_or_else(|| {
        let mut here: std::collections::BTreeMap<&str, usize> = Default::default();
        lv.features.iter().for_each(|f| *here.entry(feature_name(&f.kind)).or_default() += 1);
        let here: Vec<String> = here.into_iter().map(|(k, n)| format!("{k} ({n})")).collect();
        let boss = if lv.boss.is_some() { ", boss" } else { "" };
        anyhow!("no '{kind}' #{nth} in this level: it has exit, portal{boss}, {}", here.join(", "))
    })?;
    let off = match vec_arg(a, "offset")? {
        Some(v) if v.len() == 3 => Vec3::new(v[0], v[1], v[2]),
        Some(_) => bail!("offset is [x, y, z]"),
        None => Vec3::new(0.0, 0.0, if kind == "boss" { 6.0 } else { 3.0 }),
    };
    let hid = g.hero_id.ok_or_else(|| anyhow!("no hero"))?;
    s.sim.set_position(hid, pos + off + Vec3::Y * 0.05);
    s.sim.step(&pav_core::InputFrame::default());
    s.keep_events();
    s.sync_camera();
    Ok(Output::Json(json!({ "kind": kind, "at": [round3(pos.x), round3(pos.y), round3(pos.z)], "hero": hero_json(s)? })))
}

/// A top-down map of a level (the one being played, or a fresh one built for `depth=`):
/// rooms by role, corridors, walls, every mechanic's pieces, packs and the boss.
pub fn t_levelmap(s: &mut Session, a: &Args) -> Result<Output> {
    use pav_core::arpg::mechanics::FeatureKind as F;
    let fresh;
    let sim = if a.contains_key("depth") {
        let depth = get_u64(a, "depth", 1)?.max(1);
        let seed = get_u64(a, "seed", 1)?;
        fresh = pav_core::Sim::new(&format!("level/{depth}"), seed)?;
        &fresh
    } else {
        &s.sim
    };
    let g = sim.state.game.as_deref().ok_or_else(|| anyhow!("not running Shardfall"))?;
    let lv = g.level.as_ref().ok_or_else(|| anyhow!("not in a level (pass depth=N)"))?;
    let size = get_u64(a, "size", 900)?.clamp(256, 4096) as u32;
    let b = lv.layout.bounds();
    let span = (b.max - b.min).max_element() + 8.0;
    let k = size as f32 / span;
    let o = (b.min + b.max) * 0.5;
    let at = |x: f32, z: f32| (size as f32 * 0.5 + (x - o.x) * k, size as f32 * 0.5 + (z - o.y) * k);
    let mut c = Canvas::new(size, size, [16, 15, 20]);
    let hexc = |h: &str| {
        let v = u32::from_str_radix(h.trim_start_matches('#'), 16).unwrap_or(0x808080);
        [(v >> 16) as u8, (v >> 8) as u8, v as u8]
    };
    let theme = pav_core::arpg::world::plan(&data(), lv.depth).theme;
    for cor in &lv.layout.corridors {
        c.rect(at(cor.rect.min.x, cor.rect.min.y), at(cor.rect.max.x, cor.rect.max.y), hexc(&theme.floor[1]), 1.0);
    }
    for r in &lv.layout.rooms {
        let col = match r.role {
            pav_core::arpg::levelgen::RoomRole::Start => [70, 120, 170],
            pav_core::arpg::levelgen::RoomRole::Exit => [180, 150, 70],
            _ => hexc(&theme.floor[0]),
        };
        c.rect(at(r.rect.min.x - 1.0, r.rect.min.y - 1.0), at(r.rect.max.x + 1.0, r.rect.max.y + 1.0), hexc(&theme.wall), 1.0);
        c.rect(at(r.rect.min.x, r.rect.min.y), at(r.rect.max.x, r.rect.max.y), col, 1.0);
    }
    for cor in &lv.layout.corridors {
        c.rect(at(cor.rect.min.x, cor.rect.min.y), at(cor.rect.max.x, cor.rect.max.y), hexc(&theme.floor[1]), 1.0);
    }
    for f in &lv.features {
        let (x, y) = at(f.pos.x, f.pos.z);
        match &f.kind {
            F::Ice { min, max } => c.rect(at(min.x, min.y), at(max.x, max.y), [170, 215, 240], 0.45),
            F::Crumble { min, max } => c.rect(at(min.x, min.y), at(max.x, max.y), [60, 40, 30], 0.45),
            F::Wind { min, max, .. } => c.rect(at(min.x, min.y), at(max.x, max.y), [200, 235, 255], 0.3),
            F::Lava { radius, .. } => c.disc(x, y, radius * k, [255, 100, 30]),
            F::Bubble { radius, .. } => c.disc(x, y, radius * k, [90, 170, 255]),
            F::Spikes { half, .. } => {
                c.rect(at(f.pos.x - half, f.pos.z - half), at(f.pos.x + half, f.pos.z + half), [150, 60, 50], 0.8)
            }
            _ => {}
        }
    }
    // The dressing (props baked into the level): the floor they cover, solid ones lighter.
    for p in sim.state.statics.chunks.values().flat_map(|c| &c.props) {
        let Some(parts) = p.parts() else { continue };
        let b = p.bounds(&parts);
        c.rect(at(b.min.x, b.min.z), at(b.max.x, b.max.z), if p.solid { [150, 140, 125] } else { [95, 90, 82] }, 0.9);
    }
    for f in &lv.features {
        let (x, y) = at(f.pos.x, f.pos.z);
        let r = (k * 0.8).max(3.0);
        match &f.kind {
            F::Shrine { boon, .. } => c.disc(x, y, r * 1.2, hexc(boon.color())),
            F::Keg { fuse } if *fuse >= 0.0 => c.disc(x, y, r * 0.7, [210, 120, 40]),
            F::Gate { to, .. } => {
                c.disc(x, y, r * 1.3, [180, 110, 255]);
                if let Some(t) = lv.features.get(*to) {
                    c.line((x, y), at(t.pos.x, t.pos.z), 1.0, [140, 90, 200]);
                }
            }
            F::Totem if f.entity.is_some() => c.disc(x, y, r, [150, 230, 90]),
            F::Well { lit } => c.disc(x, y, r, if *lit { [255, 190, 90] } else { [130, 60, 30] }),
            F::Chest { .. } => c.disc(x, y, r * 1.2, [160, 80, 255]),
            _ => {}
        }
    }
    for (id, act) in &g.actors {
        if act.team != Team::Monster || act.dead || act.family == "totem" {
            continue;
        }
        let Some(e) = sim.state.entities.get(*id) else { continue };
        let (x, y) = at(e.pos.x, e.pos.z);
        let (r, col) = match act.rarity {
            Rarity::Unique => (k * 1.6, [255, 60, 40]),
            Rarity::Rare => (k * 0.9, [255, 220, 90]),
            Rarity::Magic => (k * 0.6, [120, 150, 255]),
            Rarity::Normal => (k * 0.45, [220, 70, 60]),
        };
        c.disc(x, y, r.max(1.5), col);
    }
    for sp in &g.spots {
        let (x, y) = at(sp.pos.x, sp.pos.z);
        match sp.kind {
            pav_core::arpg::SpotKind::Exit => c.disc(x, y, k * 1.8, [255, 215, 110]),
            pav_core::arpg::SpotKind::Portal => c.disc(x, y, k * 1.5, [110, 200, 255]),
            _ => {}
        }
    }
    // The navigation grid as the AI sees it, and the way from the hero to the exit.
    let mut route_len = None;
    if a.get("nav").and_then(|v| v.as_bool()).unwrap_or(false) {
        let mut lv2 = (**lv).clone();
        let grid = lv2.nav_grid(sim, &g.actors);
        for (i, b) in grid.blocked.iter().enumerate() {
            let p = grid.center(i);
            if *b && b_contains(&lv.layout, p) {
                let (x, y) = at(p.x - grid.cell * 0.5, p.z - grid.cell * 0.5);
                let (x2, y2) = at(p.x + grid.cell * 0.5, p.z + grid.cell * 0.5);
                c.rect((x, y), (x2, y2), [200, 40, 40], 0.45);
            }
        }
        let exit = g.spots.iter().find(|s| s.kind == pav_core::arpg::SpotKind::Exit).map(|s| s.pos);
        if let (Some(h), Some(e)) = (g.hero_id.and_then(|h| sim.state.entities.get(h)), exit) {
            if let Some(p) = grid.path(h.pos, e) {
                let mut prev = at(h.pos.x, h.pos.z);
                let mut len = 0.0;
                let mut last = h.pos;
                for q in &p {
                    let n = at(q.x, q.z);
                    c.line(prev, n, 2.5, [120, 255, 140]);
                    len += (glam::Vec2::new(q.x - last.x, q.z - last.z)).length();
                    prev = n;
                    last = *q;
                }
                route_len = Some(round3(len));
            }
        }
    }
    if let Some(h) = g.hero_id.and_then(|h| sim.state.entities.get(h)) {
        let (x, y) = at(h.pos.x, h.pos.z);
        c.disc(x, y, (k * 0.9).max(3.0), [255, 255, 255]);
    }
    let png = pav_render::capture::encode_png(size, size, &c.px)?;
    let path = std::path::PathBuf::from(get_str(a, "out").map(String::from).unwrap_or(format!("out/level{}.png", lv.depth)));
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&path, &png)?;
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for f in &lv.features {
        *counts.entry(feature_name(&f.kind)).or_default() += 1;
    }
    let meta = json!({
        "path": path,
        "depth": lv.depth,
        "name": lv.name,
        "rooms": lv.layout.rooms.len(),
        "corridors": lv.layout.corridors.len(),
        "features": counts,
        "monsters": g.monsters_alive(),
        "props": sim.state.statics.prop_count(),
        "boss": if lv.boss_name.is_empty() { None } else { Some(&lv.boss_name) },
        "route_to_exit_m": route_len,
        "legend": "red cells = not walkable (nav=true), green line = the planned way from the hero to the exit; blue room = start, gold room = exit; red/blue/yellow dots = normal/magic/rare monsters; big red = boss; orange discs = lava; blue discs = time bubbles; pale = ice/wind; dark = crumbling; violet = rift gates (linked); coloured = shrines; brown = kegs; green = totems; purple = cursed chests; grey boxes = dressing props (light: solid)",
    });
    Ok(Output::Image { png, path: Some(path), meta })
}

/// The authored overrides, echoed back so a design session can be replayed.
fn look_json(a: &Args) -> Value {
    a.get("def").cloned().unwrap_or(Value::Null)
}

/// Whether a point is inside a room or corridor of the layout (the map only shades those).
fn b_contains(l: &pav_core::arpg::levelgen::Layout, p: Vec3) -> bool {
    let q = glam::Vec2::new(p.x, p.z);
    l.rooms.iter().any(|r| r.rect.contains(q)) || l.corridors.iter().any(|c| c.rect.contains(q))
}

/// The game UI as the player sees it: the HUD, the open windows and the touch controls, read
/// as text (every line with where it is, grouped by window) and, with `image=true`, drawn over
/// a capture. `open=`/`close=` toggle windows, `device=` picks mouse, pad or touch, `hover=`
/// shows a tooltip, `click=` presses what is there (its game commands run, a tick each),
/// `tree_zoom=` zooms the passive tree (times its opening view).
pub fn t_ui(s: &mut Session, a: &Args) -> Result<Output> {
    const ARGS: [&str; 11] =
        ["open", "close", "device", "hover", "click", "tree_zoom", "size", "width", "height", "image", "out"];
    for key in a.keys() {
        if !ARGS.contains(&key.as_str()) {
            let fix = pav_core::issue::suggestion(key, ARGS).map(|f| format!(" — {f}")).unwrap_or_default();
            bail!("ui: unknown argument \"{key}\"{fix} (takes {})", ARGS.join(", "));
        }
    }
    if !crate::session::has_ui(&s.sim.frame()) {
        bail!("no game UI here (load scene=world and stand on its plaza, scene=town, or a games/ game such as starter)");
    }
    let names = |key: &str| -> Vec<String> {
        match a.get(key) {
            Some(Value::Array(v)) => v.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect(),
            Some(Value::String(t)) => t.split(',').map(|x| x.trim().to_owned()).filter(|x| !x.is_empty()).collect(),
            _ => Vec::new(),
        }
    };
    let windows = pav_ui::headless::Headless::WINDOWS;
    for (key, open) in [("close", false), ("open", true)] {
        for name in names(key) {
            if key == "close" && name == "all" {
                s.ui.game.close_all();
                (s.ui.game.map, s.ui.language, s.ui.title) = (false, false, false);
            } else if !s.ui.set_open(&name, open) {
                let fix = pav_core::issue::suggestion(&name, windows).map(|f| format!(" — {f}")).unwrap_or_default();
                bail!("{key}: no window \"{name}\"{fix} (windows: {}; close=all)", windows.join(", "));
            }
        }
    }
    if let Some(d) = get_str(a, "device") {
        s.ui.device = match d {
            "mouse" | "keyboard" => pav_ui::Device::KeyboardMouse,
            "pad" | "gamepad" => pav_ui::Device::Gamepad,
            "touch" => pav_ui::Device::Touch,
            o => bail!("device: \"{o}\" is not mouse, pad or touch"),
        };
    }
    if s.ui.title && s.sim.plaza_hud().is_none() {
        s.ui.title = false;
        bail!("the title stands over the plaza: load scene=world");
    }
    s.title(s.ui.title);
    s.ui.size = get_f32(a, "size", s.ui.size)?;
    if a.contains_key("tree_zoom") {
        s.ui.game.tree.set_zoom(get_f32(a, "tree_zoom", 1.0)?);
    }
    let point = |key: &str| -> Result<Option<egui::Pos2>> {
        match vec_arg(a, key)? {
            None => Ok(None),
            Some(v) if v.len() == 2 => Ok(Some(egui::Pos2::new(v[0], v[1]))),
            Some(_) => bail!("{key} is a screen point [x, y] in pixels"),
        }
    };
    let input = pav_ui::headless::Input { hover: point("hover")?, click: point("click")? };
    let w = get_u64(a, "width", 1280)? as u32;
    let h = get_u64(a, "height", 720)? as u32;
    if w < 64 || h < 64 || w > 4096 || h > 4096 {
        bail!("width/height must be 64..4096");
    }
    let image = get_bool(a, "image", false)?;
    let (rgba, drawn) = if image {
        let (rgba, drawn) = s.render_ui(w, h, input)?;
        (Some(rgba), drawn)
    } else {
        (None, s.read_ui(w, h, input))
    };
    let drawn = drawn.ok_or_else(|| anyhow!("no game UI to draw"))?;
    let mut reply = serde_json::to_value(&drawn.reading)?;
    if input.click.is_some() {
        let mut did: Vec<String> = drawn.commands.iter().map(|c| format!("{c:?}")).collect();
        for cmd in drawn.commands {
            s.sim.step(&pav_core::InputFrame { cmd: Some(cmd), ..Default::default() });
        }
        if drawn.press.raw.taken != 0 {
            let id = drawn.press.raw.taken;
            let screen = s.sim.play().map(|g| g.screen(&s.sim)).unwrap_or_default();
            let label = screen.buttons.iter().find(|b| b.id == id).map_or("", |b| b.label.as_str());
            did.push(format!("took [{id}] {label}").trim_end().to_string());
            s.sim.step(&drawn.press);
        } else if drawn.shut {
            did.push("nothing: that button is shut".into());
        } else if drawn.press.pressed != 0 {
            // (A button of the touch screen, or a click on a game's world: its press, a tick long.)
            let names = pav_core::input::buttons::NAMES.iter().filter(|(_, b)| drawn.press.pressed & b != 0);
            let at = drawn.press.aim.map(|a| format!(" at [{:.2}, {:.2}, {:.2}]", a.x, a.y, a.z)).unwrap_or_default();
            did.push(format!("pressed {}{at}", names.map(|(n, _)| *n).collect::<Vec<_>>().join(" ")));
            s.sim.step(&drawn.press);
        }
        s.keep_events();
        s.sync_camera();
        reply["did"] = json!(did);
        if let Some((choice, turn)) = drawn.choice {
            let mut f = pav_core::InputFrame::default();
            (f.raw.choice, f.raw.turn) = (choice, turn);
            s.sim.step(&f);
            s.keep_events();
            s.sync_camera();
            reply["did"] = json!([format!("row {choice} of the game's menu")]);
        }
        if let Some(key) = drawn.plaza {
            // A plaza station's button: a scene is gone to; a studio or a panel is the window's.
            s.open_station(key)?;
            (reply["station"], reply["scene"]) = (json!(key), json!(s.sim.state.scene));
        }
    }
    let Some(rgba) = rgba else { return Ok(Output::Json(reply)) };
    let png = pav_render::capture::encode_png(w, h, &rgba)?;
    let path =
        std::path::PathBuf::from(get_str(a, "out").map(String::from).unwrap_or(format!("out/ui-{}.png", s.sim.state.tick)));
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&path, &png)?;
    reply["path"] = json!(path);
    Ok(Output::Image { png, path: Some(path), meta: reply })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every action there is can be asked for by its name, and help names each.
    #[test]
    fn every_menu_action_has_its_way_in() {
        let args = json!({ "id": 1, "spot": 0, "rarity": 1, "option": 1, "place": "town", "skill": "slash" });
        for (k, by) in ACTIONS {
            let mut a = args.as_object().unwrap().clone();
            a.insert("slot".into(), if *k == "bar" { json!("2") } else { json!("gloves") });
            let name = match *k {
                "brew" => "flask",
                "hardness" => "brutal",
                _ => "kestrel",
            };
            a.insert("name".into(), json!(name));
            let cmd = cmd_of(k, &a).unwrap_or_else(|e| panic!("{k} ({by}): {e}"));
            assert_eq!(action_of(&cmd), *k);
        }
        let mut s = Session::new("town", 1).unwrap();
        let Output::Json(all) = t_game_cmd(&mut s, json!({ "do": "help" }).as_object().unwrap()).unwrap() else { panic!() };
        assert_eq!(all.as_object().unwrap().len(), ACTIONS.len());
        let Output::Json(r) = t_game_cmd(&mut s, json!({ "do": "hardness", "name": "hard" }).as_object().unwrap()).unwrap()
        else {
            panic!()
        };
        s.step(1);
        assert_eq!((&r["did"], game(&s).unwrap().hardness().name()), (&json!("hardness"), "hard"));
    }
}
