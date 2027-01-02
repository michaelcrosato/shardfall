//! The descent: themes (game/themes.toml), the designed levels (game/levels.toml) and the
//! endless Depths after them. `plan` says what a depth *is* (name, colours, mechanics,
//! monsters, boss); `build_level` lays it out (levelgen), then raises the floor, walls, lights,
//! props, the mechanics' pieces and the monster packs. Every part is data or a seed, so the
//! same building blocks keep making new levels forever.

use std::collections::BTreeMap;

use glam::{Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};

use super::Game;
use super::cmd::{Place, Spot, SpotKind};
use super::combat::{Rarity, Team};
use super::data::{Data, Element, data};
use super::hero::Hero;
use super::levelgen::{Layout, Rect, RoomRole, RoomShape};
use super::mechanics::{Boon, ChestState, Feature, FeatureKind, LevelState};
use crate::color::{Color, to_hex};
use crate::entity::{BodyKind, EntityId, Spawn};
use crate::fxdef::{DistortDef, EmitterDef, LightDef};
use crate::rng::{Rng, hash3};
use crate::shape::{Look, Shape, Visual};
use crate::sim::Sim;
use crate::statics::{Block, Facing, RegionKey, block_flags};
use crate::zones::{Zone, ZoneKind};

/// Level dressing: library props from `game/props.toml` sets.
pub mod dress;

/// A level's look and its inhabitants.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeDef {
    pub key: String,
    pub name: String,
    pub floor: [String; 2],
    pub wall: String,
    pub pillar: String,
    pub accent: String,
    pub light: String,
    /// Metres of wall between wall lights.
    pub light_every: f32,
    pub sky: String,
    pub sun: f32,
    pub sun_angle: f32,
    /// The sunlight's colour, and the fill light's from above and from below (hex; "" = neutral):
    /// what makes a frozen cave blue and an ember hall warm.
    pub sun_color: String,
    pub ambient: f32,
    pub fill: String,
    pub bounce: String,
    pub particles: String,
    /// Hazy air (volumetric light: torch halos, sunbeams) and how strongly lamps glow in it.
    pub haze: f32,
    pub halos: f32,
    /// The music (a track of sound/music.toml), and how long the halls echo (0..1).
    pub music: String,
    pub echo: f32,
    /// Grass, weeds or seaweed in patches on the floor ("" = none): it sways and parts around
    /// whoever walks through (drawing only).
    pub grass: String,
    /// Element weights for grown creatures: physical, fire, cold, lightning, poison.
    pub elements: [f32; 5],
    pub families: Vec<String>,
    pub props: Vec<String>,
    /// Library materials (`MAT/…`, drawing only) for the floor, the walls, the pillars and the
    /// caps (the walls' top course, the slabs on furniture). With a floor material the floor is
    /// laid in `floor[0]` and the material gives the variation; without one, tiles alternate.
    pub floor_mat: Option<String>,
    pub wall_mat: Option<String>,
    pub pillar_mat: Option<String>,
    pub cap_mat: Option<String>,
}

impl ThemeDef {
    /// Colours for the materials' theme roles (`$floor` → `#rrggbb`).
    pub fn palette(&self) -> BTreeMap<String, String> {
        [
            ("$floor", &self.floor[0]),
            ("$floor2", &self.floor[1]),
            ("$wall", &self.wall),
            ("$pillar", &self.pillar),
            ("$accent", &self.accent),
            ("$light", &self.light),
        ]
        .into_iter()
        .map(|(role, hex)| (role.to_string(), hex.clone()))
        .collect()
    }
}

/// The twelve level mechanics. Each designed level introduces one and is named after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mechanic {
    Shrines,
    PowderKeg,
    Gauntlet,
    RiftGates,
    Windways,
    Totems,
    MoltenFloor,
    FrozenLake,
    CrumblingHalls,
    LightlessDeep,
    CursedVaults,
    TimeRift,
}

impl Mechanic {
    pub const ALL: [Mechanic; 12] = [
        Mechanic::Shrines,
        Mechanic::PowderKeg,
        Mechanic::Gauntlet,
        Mechanic::RiftGates,
        Mechanic::Windways,
        Mechanic::Totems,
        Mechanic::MoltenFloor,
        Mechanic::FrozenLake,
        Mechanic::CrumblingHalls,
        Mechanic::LightlessDeep,
        Mechanic::CursedVaults,
        Mechanic::TimeRift,
    ];
    pub fn key(self) -> &'static str {
        match self {
            Mechanic::Shrines => "shrines",
            Mechanic::PowderKeg => "powder_keg",
            Mechanic::Gauntlet => "gauntlet",
            Mechanic::RiftGates => "rift_gates",
            Mechanic::Windways => "windways",
            Mechanic::Totems => "totems",
            Mechanic::MoltenFloor => "molten_floor",
            Mechanic::FrozenLake => "frozen_lake",
            Mechanic::CrumblingHalls => "crumbling_halls",
            Mechanic::LightlessDeep => "lightless_deep",
            Mechanic::CursedVaults => "cursed_vaults",
            Mechanic::TimeRift => "time_rift",
        }
    }
    pub fn from_key(k: &str) -> Option<Mechanic> {
        Mechanic::ALL.into_iter().find(|m| m.key() == k)
    }
    /// What the player sees in the level card.
    pub fn name(self) -> &'static str {
        match self {
            Mechanic::Shrines => "Shrines",
            Mechanic::PowderKeg => "Powder kegs",
            Mechanic::Gauntlet => "Spike plates",
            Mechanic::RiftGates => "Rift gates",
            Mechanic::Windways => "Windways",
            Mechanic::Totems => "Ward totems",
            Mechanic::MoltenFloor => "Lava",
            Mechanic::FrozenLake => "Ice",
            Mechanic::CrumblingHalls => "Crumbling floors",
            Mechanic::LightlessDeep => "Darkness",
            Mechanic::CursedVaults => "Cursed chests",
            Mechanic::TimeRift => "Time bubbles",
        }
    }
    /// For the names of generated depths ("The Howling Molten Caverns").
    pub fn adjective(self) -> &'static str {
        match self {
            Mechanic::Shrines => "Hallowed",
            Mechanic::PowderKeg => "Smouldering",
            Mechanic::Gauntlet => "Spiked",
            Mechanic::RiftGates => "Folded",
            Mechanic::Windways => "Howling",
            Mechanic::Totems => "Warded",
            Mechanic::MoltenFloor => "Molten",
            Mechanic::FrozenLake => "Frozen",
            Mechanic::CrumblingHalls => "Crumbling",
            Mechanic::LightlessDeep => "Lightless",
            Mechanic::CursedVaults => "Cursed",
            Mechanic::TimeRift => "Timeless",
        }
    }
    /// One line on how to use it.
    pub fn hint(self) -> &'static str {
        match self {
            Mechanic::Shrines => "walk through a shrine for a boon",
            Mechanic::PowderKeg => "hit a keg near a pack",
            Mechanic::Gauntlet => "plates spike on a beat",
            Mechanic::RiftGates => "gates fold the halls together",
            Mechanic::Windways => "the wind carries everyone",
            Mechanic::Totems => "totems shield nearby monsters",
            Mechanic::MoltenFloor => "lava burns whoever stands in it",
            Mechanic::FrozenLake => "everyone slides; frozen foes shatter",
            Mechanic::CrumblingHalls => "the floor falls away behind you",
            Mechanic::LightlessDeep => "light the wells",
            Mechanic::CursedVaults => "open a chest, survive its keepers",
            Mechanic::TimeRift => "monsters crawl inside the bubbles",
        }
    }
}

/// A designed level (game/levels.toml).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LevelDef {
    pub name: String,
    pub mechanic: Mechanic,
    pub theme: String,
    pub rooms: usize,
    pub about: String,
    #[serde(default)]
    pub also: Vec<Mechanic>,
    #[serde(default)]
    pub boss: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct LevelsFile {
    pub level: Vec<LevelDef>,
}

/// Light and air of a level, for the view.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mood {
    pub sky: String,
    pub sun: f32,
    pub sun_angle: f32,
    #[serde(default)]
    pub sun_color: String,
    pub ambient: f32,
    #[serde(default)]
    pub fill: String,
    #[serde(default)]
    pub bounce: String,
    /// Fog end (m); 0 = no fog.
    pub fog: f32,
    /// Hazy air and lamp halos (0 = clear air).
    #[serde(default)]
    pub haze: f32,
    #[serde(default)]
    pub halos: f32,
    /// What is heard: a track, and how long the halls echo.
    pub music: String,
    pub echo: f32,
    /// The theme's colours for the roles its materials name (`$floor`, `$wall` …): the view
    /// tints the level's blocks with them.
    #[serde(default)]
    pub palette: BTreeMap<String, String>,
}

/// What a depth is: everything decided before a single block is placed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LevelPlan {
    pub depth: u32,
    pub name: String,
    pub about: String,
    pub theme: ThemeDef,
    /// The signature mechanic first, then the ones mixed in.
    pub mechanics: Vec<Mechanic>,
    pub rooms: usize,
    pub boss: Option<String>,
    pub monster_level: u32,
    /// Favoured behaviour archetypes for grown creatures (endless depths).
    pub archetypes: Vec<String>,
    /// Share of packs that are grown from genomes rather than designed families.
    pub genome_share: f32,
    pub endless: bool,
}

impl LevelPlan {
    pub fn has(&self, m: Mechanic) -> bool {
        self.mechanics.contains(&m)
    }
    /// 1 for the signature mechanic, 0.5 for a mixed-in one, 0 if absent.
    pub fn weight(&self, m: Mechanic) -> f32 {
        match self.mechanics.iter().position(|x| *x == m) {
            Some(0) => 1.0,
            Some(_) => 0.5,
            None => 0.0,
        }
    }
    pub fn mood(&self) -> Mood {
        let t = &self.theme;
        let dark = self.weight(Mechanic::LightlessDeep);
        Mood {
            // (What lies around the rooms is the dark they float in, not a coloured board.)
            sky: crate::color::to_hex(Color::hex(&t.sky).scale(0.35)),
            sun: t.sun * (1.0 - dark * 0.9),
            sun_angle: t.sun_angle,
            sun_color: t.sun_color.clone(),
            ambient: t.ambient * (1.0 - dark * 0.6),
            fill: t.fill.clone(),
            bounce: t.bounce.clone(),
            fog: if dark >= 1.0 { 26.0 } else { 70.0 },
            haze: t.haze,
            // In the dark, the torches' glow is most of what you see.
            halos: t.halos * (1.0 + dark * 0.8),
            music: t.music.clone(),
            echo: t.echo,
            palette: t.palette(),
        }
    }
    /// "Level 3" or "Depth 17".
    pub fn label(&self) -> String {
        super::lines::piece(if self.endless { "level.label.endless" } else { "level.label" }, &[("depth", self.depth.into())])
    }
}

/// How many levels are designed (the rest are generated).
pub fn designed(d: &Data) -> u32 {
    d.levels.len() as u32
}

/// Monster level at a depth: 1, 3, 5 ... (23 at the last designed level), then +2 per depth.
pub fn monster_level(d: &Data, depth: u32) -> u32 {
    let _ = d;
    1 + (depth.max(1) - 1) * 2
}

/// What depth `depth` is. Designed levels come from game/levels.toml; past them, a depth is a
/// fixed combination (the same depth is always the same kind of place) of a theme blended
/// with another's colours, a signature mechanic plus others, favoured monster archetypes and,
/// every third depth, a boss.
pub fn plan(d: &Data, depth: u32) -> LevelPlan {
    let depth = depth.max(1);
    let ml = monster_level(d, depth);
    if let Some(l) = d.levels.get(depth as usize - 1) {
        let mut mechanics = vec![l.mechanic];
        mechanics.extend(l.also.iter().copied().filter(|m| *m != l.mechanic));
        return LevelPlan {
            depth,
            name: l.name.clone(),
            about: l.about.clone(),
            theme: d.themes.get(&l.theme).cloned().unwrap_or_default(),
            mechanics,
            rooms: l.rooms,
            boss: l.boss.clone(),
            monster_level: ml,
            archetypes: Vec::new(),
            genome_share: (0.12 + 0.06 * (depth - 1) as f32).min(0.8),
            endless: false,
        };
    }
    let n = designed(d);
    let k = depth - n;
    let mut rng = Rng::new(0x5ad_e9d5 ^ (depth as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15));
    let keys: Vec<&String> = d.themes.keys().collect();
    let ia = rng.below(keys.len() as u32) as usize;
    let ib = (ia + 1 + rng.below(keys.len().max(2) as u32 - 1) as usize) % keys.len();
    let (a, b) = (&d.themes[keys[ia]], &d.themes[keys[ib]]);
    let hue = [0.0, 25.0, -25.0, 50.0, -50.0, 90.0, 180.0, -90.0][rng.below(8) as usize];
    let theme = blend_theme(a, b, hue);
    // Mechanics: one signature, one to three mixed in as the depths go on.
    let mut pool: Vec<Mechanic> = Mechanic::ALL.to_vec();
    let mut mechanics = Vec::new();
    let count = 2 + (k >= 8) as usize + (k >= 20) as usize;
    for _ in 0..count {
        let i = rng.below(pool.len() as u32) as usize;
        mechanics.push(pool.remove(i));
    }
    let noun = theme.name.rsplit(' ').next().unwrap_or("Depths").to_string();
    let name = format!("The {} {}", mechanics.iter().take(2).map(|m| m.adjective()).collect::<Vec<_>>().join(" "), noun);
    let names: Vec<&str> = mechanics.iter().map(|m| m.name()).collect();
    let about = format!("{}: everything you have learned, all at once.", join_and(&names));
    let mut arch: Vec<&String> = d.genome.archetype.keys().collect();
    let mut archetypes = Vec::new();
    for _ in 0..2.min(arch.len()) {
        archetypes.push(arch.remove(rng.below(arch.len() as u32) as usize).clone());
    }
    // Bosses: the designed ones no level used yet, then grown ones, every third depth.
    let boss = if k.is_multiple_of(3) {
        let unused: Vec<&super::boss::BossDef> =
            d.bosses.iter().filter(|b| !d.levels.iter().any(|l| l.boss.as_deref() == Some(b.key.as_str()))).collect();
        match unused.get((k / 3 - 1) as usize) {
            Some(b) => Some(b.key.clone()),
            None => Some(format!("gen:{}", (depth as u64).wrapping_mul(0x51ed_270b) ^ 0xb055)),
        }
    } else {
        None
    };
    LevelPlan {
        depth,
        name,
        about,
        theme,
        mechanics,
        rooms: 9 + (k as usize / 4).min(6),
        boss,
        monster_level: ml,
        archetypes,
        genome_share: 0.75,
        endless: true,
    }
}

fn join_and(v: &[&str]) -> String {
    match v.len() {
        0 => String::new(),
        1 => v[0].to_string(),
        n => format!("{} and {}", v[..n - 1].join(", "), v[n - 1]),
    }
}

fn shift(c: &str, deg: f32) -> String {
    to_hex(Color::hex(c).hue_shift(deg))
}

/// A new palette: `a`'s architecture turned around the colour wheel, `b`'s lights. The
/// materials stay `a`'s (their roles take the turned colours).
pub fn blend_theme(a: &ThemeDef, b: &ThemeDef, hue: f32) -> ThemeDef {
    let mut t = a.clone();
    t.key = format!("{}+{}@{}", a.key, b.key, hue as i32);
    t.floor = [shift(&a.floor[0], hue), shift(&a.floor[1], hue)];
    t.wall = shift(&a.wall, hue);
    t.pillar = shift(&a.pillar, hue);
    t.sky = shift(&a.sky, hue);
    // The light: `b`'s sun over `a`'s air turned with its stones.
    t.sun_color = b.sun_color.clone();
    for (c, from) in [(&mut t.fill, &a.fill), (&mut t.bounce, &a.bounce)] {
        *c = if from.is_empty() { String::new() } else { shift(from, hue) };
    }
    t.accent = shift(&b.accent, hue * 0.5);
    t.light = shift(&b.light, hue * 0.5);
    t.particles = b.particles.clone();
    t.haze = (a.haze + b.haze) * 0.5;
    t.halos = (a.halos + b.halos) * 0.5;
    let grass = if a.grass.is_empty() { &b.grass } else { &a.grass };
    t.grass = if grass.is_empty() { String::new() } else { shift(grass, hue * 0.5) };
    for (i, e) in t.elements.iter_mut().enumerate() {
        *e = (*e + b.elements[i]) * 0.5;
    }
    for p in &b.props {
        if !t.props.contains(p) && t.props.len() < 4 {
            t.props.push(p.clone());
        }
    }
    for f in &b.families {
        if !t.families.contains(f) {
            t.families.push(f.clone());
        }
    }
    t
}

/// Who lives in a level: enough to raise more packs later (a cursed chest's keepers).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PackInfo {
    pub families: Vec<String>,
    pub elements: [f32; 5],
    pub archetypes: Vec<String>,
    pub genome_share: f32,
    pub depth: u32,
}

impl PackInfo {
    pub fn of(plan: &LevelPlan) -> Self {
        Self {
            families: plan.theme.families.clone(),
            elements: plan.theme.elements,
            archetypes: plan.archetypes.clone(),
            genome_share: plan.genome_share,
            depth: plan.depth,
        }
    }
}

/// A pack: a designed family of the theme, or creatures grown from a genome (element by the
/// theme's weights, archetype often one the depth favours). Rares bring normal followers.
#[allow(clippy::too_many_arguments)]
pub(crate) fn spawn_pack(
    g: &mut Game,
    sim: &mut Sim,
    rng: &mut Rng,
    info: &PackInfo,
    feet: Vec3,
    level: u32,
    rarity: Rarity,
    aggro: bool,
) -> Vec<EntityId> {
    let d = data();
    let here: Vec<&super::data::FamilyDef> =
        info.families.iter().filter_map(|f| d.family(f)).filter(|f| f.from <= info.depth.max(1)).collect();
    let generated = rng.f32() < info.genome_share || here.is_empty();
    // (Who, how many, and who comes along.)
    let mut band: Vec<(super::genome::MonsterSpec, u32)> = Vec::new();
    if generated {
        let seed = ((rng.next_u32() as u64) << 16) | info.depth as u64;
        let total: f32 = info.elements.iter().sum::<f32>().max(1e-3);
        let mut pick = rng.f32() * total;
        let mut element = Element::Physical;
        for (i, w) in info.elements.iter().enumerate() {
            if pick < *w {
                element = Element::ALL[i];
                break;
            }
            pick -= w;
        }
        let archetype = if !info.archetypes.is_empty() && rng.f32() < 0.6 {
            Some(info.archetypes[rng.below(info.archetypes.len() as u32) as usize].clone())
        } else {
            None
        };
        let opts = super::genome::GenomeOpts { archetype, element: Some(element), ..Default::default() };
        match super::genome::Genome::generate(&d, seed, level, &opts) {
            Ok(gn) => {
                let big = gn.puppet.scale > 1.3 || gn.archetype == "tank";
                let count = if big { 1 } else { ((3.0 + rng.below(3) as f32) * gn.pack).round().max(1.0) as u32 };
                band.push((gn.spec(&d), count));
            }
            Err(_) => return Vec::new(),
        }
    } else {
        let mut some = |[least, most]: [u32; 2]| least + rng.below(most.saturating_sub(least) + 1);
        let n = some([0, here.len() as u32 - 1]);
        let f = here[n as usize];
        band.push((f.spec(), some(f.pack)));
        for (k, n) in &f.with {
            band.extend(d.family(k).map(|w| (w.spec(), some(*n))));
        }
    }
    let pack = g.next_pack;
    g.next_pack += 1;
    let mut out = Vec::new();
    let all: u32 = band.iter().map(|b| b.1).sum();
    for (i, spec) in band.iter().flat_map(|(spec, n)| (0..*n).map(move |_| spec)).enumerate() {
        let r = if rarity == Rarity::Rare && i > 0 { Rarity::Normal } else { rarity };
        // (One alone stands on the spot.)
        let (a, off) = (i as f32 * 2.4, if all > 1 { 0.6 + i as f32 * 0.4 } else { 0.0 });
        let at = feet + Vec3::new(a.cos(), 0.0, a.sin()) * off;
        if let Some(id) = super::spawn_spec_into(sim, g, spec, level, r, at, pack) {
            if let Some(b) = g.actors.get_mut(&id).and_then(|a| a.brain.as_mut()) {
                b.aggro = aggro;
            }
            out.push(id);
        }
    }
    // Now and then a pack is found asleep: the hero's first move, or a way round.
    if !aggro && rarity == Rarity::Normal && info.depth >= 2 && out.len() > 1 && rng.f32() < 0.16 {
        out.iter().for_each(|id| g.lull(sim, *id));
    }
    out
}

// ------------------------------------------------------------------------------- building

const WALL_H: f32 = 1.9;

/// Builds depth `depth` around a game in progress (travel) or a fresh one.
pub fn build_level(sim: &mut Sim, depth: u32, game: Option<Game>) {
    build_level_with(sim, depth, game, true);
}

/// `build_level`, dressed with library props or bare (`dress = false`: everything else is
/// the same, which `tests/levels.rs` checks).
pub fn build_level_with(sim: &mut Sim, depth: u32, game: Option<Game>, dress: bool) {
    let d = data();
    super::scene::game_movement(sim);
    let mut plan = plan(&d, depth);
    // The omen over it, when the hero came by an outer way.
    let omen = game.as_ref().and_then(|g| g.omen.as_ref()).filter(|o| o.0 == depth);
    let omen = omen.and_then(|(_, key)| d.omens.iter().find(|o| o.key == *key)).cloned().unwrap_or_default();
    if let Some(m) = omen.mechanic.filter(|m| !plan.has(*m)) {
        plan.mechanics.push(m);
    }
    let seed = match game.as_ref().and_then(|g| g.round_seed) {
        // A round: the same level on every player's copy.
        Some(round) => crate::rng::hash3(round, depth as i32, 0x5eed, 0) | ((depth as u64) << 32),
        None => (sim.state.rng.next_u32() as u64) | ((depth as u64) << 32),
    };
    let layout = Layout::generate(seed, plan.rooms);
    // What it is made of comes from its seed alone, foes' affixes and names too: who races on the same one meets
    // the same, whatever they did on the way.
    let played = std::mem::replace(&mut sim.state.rng, crate::rng::Rng::new(crate::rng::hash3(seed, depth as i32, 0x3a4e, 0)));
    let mut b = Builder::new(sim, &plan, layout, seed);
    b.choose_floors();
    b.geometry();
    b.ambience();
    let start = b.layout.rooms[b.layout.start].rect.center();
    let spawn = Vec3::new(start.x, 0.1, start.y + 2.0);
    let portal_at = Vec3::new(start.x, 0.0, start.y - 3.0);
    // (A round on 52in1 has no way home: `round.rs`.)
    let home = game.as_ref().is_none_or(|g| g.round_seed.is_none());
    if home {
        // A softer portal down here: the levels are darker than the town.
        let pool = super::scene::portal(b.sim, portal_at);
        if let Some(v) = b.sim.state.entities.get_mut(pool).and_then(|e| e.visual.as_mut()) {
            v.emissive = 0.3;
            v.color = Color::hex("#4aa8d8");
            if let Some(l) = v.light.as_mut() {
                l.intensity = 1.2;
            }
        }
    }
    b.taken[b.layout.start].push((Vec2::new(portal_at.x, portal_at.z), 3.0));
    b.taken[b.layout.start].push((Vec2::new(spawn.x, spawn.z), 2.5));
    let exit = b.layout.rooms[b.layout.exit].rect.center();
    let exit_at = Vec3::new(exit.x, 0.0, exit.y);
    b.exit_gate(exit_at);
    b.taken[b.layout.exit].push((exit, 4.0));
    // The outer ways down, each with its omen. (From the second level on; where a round or a trial leads is set.)
    let choice = depth >= 2 && game.as_ref().is_none_or(|g| g.round_seed.is_none() && g.trial.is_none());
    let mut ways: Vec<(Vec3, &super::omens::Omen)> = Vec::new();
    if choice {
        let next = self::plan(&d, depth + 1);
        let room = b.layout.rooms[b.layout.exit].rect.shrink(1.9);
        let at = super::omens::places(exit, |p| room.contains(p));
        ways.extend(at.into_iter().zip(super::omens::beside(&d, &next, seed)));
        for (at, o) in &ways {
            b.outer_way(*at, &o.color);
            b.taken[b.layout.exit].push((Vec2::new(at.x, at.z), 1.8));
        }
    }
    // The hero arrives.
    let sim = &mut *b.sim;
    sim.state.spawn = spawn;
    sim.spawn_player();
    match game {
        Some(g) => sim.resume_game(g),
        None => sim.start_game(Hero::default()),
    }
    let mut g = sim.state.game.take().unwrap();
    g.place = Place::Level(depth);
    g.new_depth |= depth > g.hero.max_depth;
    g.hero.max_depth = g.hero.max_depth.max(depth);
    g.inv_changed();
    if home {
        let name = "spot.portal_town".into();
        g.spots.push(Spot { kind: SpotKind::Portal, name, pos: portal_at, reach: 2.8, info: Vec::new() });
    }
    let exit_spot = g.spots.len();
    g.spots.push(Spot {
        kind: SpotKind::Exit,
        name: crate::t!(
            "spot.exit",
            place = super::lines::piece(
                if plan.endless || depth >= designed(&d) { "level.label.endless" } else { "level.label" },
                &[("depth", (depth + 1).into())]
            )
        ),
        pos: exit_at,
        reach: if ways.is_empty() { 3.0 } else { 2.4 },
        info: Vec::new(),
    });
    for (pos, o) in &ways {
        let (name, info) = (format!("omen.{}", o.key), vec![o.key.clone()]);
        g.spots.push(Spot { kind: SpotKind::Omen, name, pos: *pos, reach: 2.2, info });
    }
    let mut st = LevelState::new(&plan, b.layout.clone(), seed, exit_spot);
    st.safe = spawn;
    b.game = Some(*g);
    b.mechanics();
    b.monsters(&mut st);
    st.features = std::mem::take(&mut b.features);
    st.seen[st.layout.start] = true;
    st.exit_open = st.boss.is_none();
    if !st.exit_open {
        st.seal = Some(b.exit_seal(exit_at));
    }
    let mut g = b.game.take().unwrap();
    g.level = Some(Box::new(st));
    b.sim.state.game = Some(Box::new(g));
    // Last, so it never moves anything (game/props.toml).
    if dress {
        b.dress(seed);
    }
    b.sim.state.rng = played;
}

/// Builds a trial's stage: its rooms and halls in its theme, and every piece where the file puts
/// it (`side` -1 mirrors it left to right). The hero of `game` arrives in it.
pub(crate) fn build_stage(sim: &mut Sim, stage: &super::trials::Stage, side: f32, level: u32, game: Game) {
    let d = data();
    super::scene::game_movement(sim);
    // Seen from further back than a level is.
    sim.state.world.open = Some(crate::room::builtin("_trials").0);
    let rect = |r: &[f32]| {
        let (a, b) = (r[0] * side, r[2] * side);
        Rect { min: Vec2::new(a.min(b), r[1]), max: Vec2::new(a.max(b), r[3]) }
    };
    let n = stage.rooms.len();
    let rooms = stage.rooms.iter().enumerate().map(|(i, r)| super::levelgen::Room {
        cell: (i as i32, 0),
        rect: rect(r),
        shape: RoomShape::Plain,
        role: RoomRole::Side,
        depth: i,
    });
    let corridors = stage.halls.iter().map(|h| {
        // It runs along x between rooms side by side, else along z.
        let (a, b) = (h[4] as usize, h[5] as usize);
        let (ra, rb) = (rect(&stage.rooms[a]), rect(&stage.rooms[b]));
        let along_x = ra.max.x <= rb.min.x + 0.01 || rb.max.x <= ra.min.x + 0.01;
        super::levelgen::Corridor { rect: rect(&h[..4]), along_x, rooms: (a, b) }
    });
    let layout = Layout { rooms: rooms.collect(), corridors: corridors.collect(), start: 0, exit: n - 1, path: (0..n).collect() };
    let mut plan = plan(&d, 1);
    plan.theme = d.themes[&stage.theme].clone();
    plan.mechanics = if stage.ice.is_empty() { Vec::new() } else { vec![Mechanic::FrozenLake] };
    plan.monster_level = level;
    plan.boss = None;
    let mut b = Builder::new(sim, &plan, layout, 0);
    for &i in &stage.crumble {
        b.crumble[i] = true;
    }
    for &i in &stage.ice {
        b.ice[i] = true;
    }
    b.geometry();
    b.ambience();
    let (wall, wm, pillar, cm) =
        (b.color(&plan.theme.wall), plan.theme.wall_mat.clone(), b.color(&plan.theme.pillar), plan.theme.cap_mat.clone());
    for w in &stage.walls {
        let r = rect(&w[..4]);
        b.block_mat(Vec3::new(r.min.x, 0.0, r.min.y), Vec3::new(r.max.x, w[4], r.max.y), wall, &wm);
        let lip = 0.08;
        let (lo, hi) = (Vec3::new(r.min.x - lip, w[4], r.min.y - lip), Vec3::new(r.max.x + lip, w[4] + 0.14, r.max.y + lip));
        b.block_mat(lo, hi, pillar, &cm);
    }
    let at = |x: f32, z: f32| Vec2::new(x * side, z);
    let room_of = |b: &Builder, p: Vec2| b.layout.place_of(p).filter(|i| *i < n).unwrap_or(0);
    // The hero arrives.
    let spawn = at(stage.hero[0], stage.hero[1]);
    b.sim.state.spawn = Vec3::new(spawn.x, 0.1, spawn.y);
    b.sim.spawn_player();
    b.sim.resume_game(game);
    let mut g = b.sim.state.game.take().unwrap();
    g.place = Place::Level(1);
    b.game = Some(*g);
    for i in 0..n {
        let r = b.layout.rooms[i].rect;
        let c = Vec3::new(r.center().x, 0.0, r.center().y);
        if b.ice[i] {
            b.feature(FeatureKind::Ice { min: r.min, max: r.max }, c, i, None, Vec::new());
        }
        if b.crumble[i] {
            b.feature(FeatureKind::Crumble { min: r.min, max: r.max }, c, i, None, Vec::new());
        }
    }
    for w in &stage.wind {
        let r = rect(&w[..4]);
        let room = room_of(&b, r.center());
        b.wind(r, Vec3::new(w[4] * side, 0.0, w[5]), room);
    }
    for s in &stage.spikes {
        let p = at(s[0], s[1]);
        let room = room_of(&b, p);
        b.spikes(p, room, s[2]);
    }
    for l in &stage.lava {
        let p = at(l[0], l[1]);
        let room = room_of(&b, p);
        b.lava(p, room, l[2]);
    }
    for t in &stage.gates {
        let (p, q) = (at(t[0], t[1]), at(t[2], t[3]));
        let (rp, rq) = (room_of(&b, p), room_of(&b, q));
        let (i, j) = (b.gate(p, rp), b.gate(q, rq));
        for (from, dest) in [(i, j), (j, i)] {
            if let FeatureKind::Gate { to } = &mut b.features[from].kind {
                *to = dest;
            }
        }
    }
    for k in &stage.kegs {
        let p = at(k[0], k[1]);
        let room = room_of(&b, p);
        b.keg(p, room, level);
    }
    for t in &stage.totems {
        let p = at(t[0], t[1]);
        let room = room_of(&b, p);
        b.totem(p, room, (level / 2).max(1));
    }
    if let Some(m) = stage.way.last() {
        let p = at(m[0], m[1]);
        b.mark(Vec3::new(p.x, 0.0, p.y));
    }
    let mut st = LevelState::new(&plan, b.layout.clone(), 0, usize::MAX);
    st.safe = b.sim.state.spawn;
    st.features = std::mem::take(&mut b.features);
    st.seen.fill(true);
    let mut g = b.game.take().unwrap();
    g.level = Some(Box::new(st));
    b.sim.state.game = Some(Box::new(g));
}

struct Builder<'a> {
    sim: &'a mut Sim,
    plan: &'a LevelPlan,
    layout: Layout,
    rng: Rng,
    /// Per room: circles already used (obstacles, pieces, packs).
    taken: Vec<Vec<(Vec2, f32)>>,
    ice: Vec<bool>,
    crumble: Vec<bool>,
    features: Vec<Feature>,
    game: Option<Game>,
}

impl<'a> Builder<'a> {
    fn new(sim: &'a mut Sim, plan: &'a LevelPlan, layout: Layout, seed: u64) -> Self {
        let n = layout.rooms.len();
        Self {
            sim,
            plan,
            layout,
            rng: Rng::new(seed ^ 0xb111_d3e5),
            taken: vec![Vec::new(); n],
            ice: vec![false; n],
            crumble: vec![false; n],
            features: Vec::new(),
            game: None,
        }
    }

    fn color(&self, hex: &str) -> Color {
        Color::hex(hex)
    }

    /// A block wearing one of the theme's materials (drawing only), if it has that one.
    fn block_mat(&mut self, min: Vec3, max: Vec3, c: Color, mat: &Option<String>) {
        let mut b = Block::new(min, max, c);
        b.material = mat.clone();
        let st = &mut self.sim.state;
        st.statics.add(&mut st.physics, b);
    }

    /// Rooms between the start and the exit (not those two).
    fn middle_rooms(&self) -> Vec<usize> {
        (0..self.layout.rooms.len()).filter(|i| *i != self.layout.start && *i != self.layout.exit).collect()
    }

    fn chance(&mut self, p: f32) -> bool {
        self.rng.f32() < p
    }

    /// Which rooms are ice and which crumble (the floor is built from this).
    fn choose_floors(&mut self) {
        let wi = self.plan.weight(Mechanic::FrozenLake);
        let wc = self.plan.weight(Mechanic::CrumblingHalls);
        for i in self.middle_rooms() {
            if wi > 0.0 && self.chance(0.65 * wi) {
                self.ice[i] = true;
            } else if wc > 0.0 && self.chance(0.6 * wc) {
                self.crumble[i] = true;
            }
        }
        // At least one of each mechanic the level has.
        let mid = self.middle_rooms();
        if wi > 0.0 && !self.ice.iter().any(|x| *x) && !mid.is_empty() {
            self.ice[mid[0]] = true;
        }
        if wc > 0.0 && !self.crumble.iter().any(|x| *x) && mid.len() > 1 {
            let r = mid[mid.len() / 2];
            self.ice[r] = false;
            self.crumble[r] = true;
        }
    }

    /// Floor, walls and room furniture.
    fn geometry(&mut self) {
        let t = self.plan.theme.clone();
        let floor = [self.color(&t.floor[0]), self.color(&t.floor[1])];
        let ice = [Color::hex("#477c9b"), Color::hex("#477c9b")];
        let wall = self.color(&t.wall);
        // Ice is ice in every theme; stone floors wear the theme's floor material.
        let (stone, frozen) = (t.floor_mat.clone(), Some("MAT/ice".to_string()));
        for i in 0..self.layout.rooms.len() {
            let r = self.layout.rooms[i].rect;
            let (cols, mat) = if self.ice[i] { (ice, frozen.clone()) } else { (floor, stone.clone()) };
            self.floor(r, if self.crumble[i] { 2.0 } else { 4.0 }, cols, mat, self.crumble[i], i as i32);
            self.room_walls(i, wall);
            self.furniture(i);
        }
        let wm = t.wall_mat.clone();
        for c in 0..self.layout.corridors.len() {
            let cor = self.layout.corridors[c].clone();
            let (a, b) = cor.rooms;
            let (cols, mat) = if self.ice[a] && self.ice[b] { (ice, frozen.clone()) } else { (floor, stone.clone()) };
            self.floor(cor.rect, 4.0, cols, mat, false, 1000 + c as i32);
            let r = cor.rect;
            if cor.along_x {
                if r.max.x - r.min.x > 2.0 {
                    let (z0, z1) = (r.min.y - 1.0, r.max.y);
                    for z in [z0, z1] {
                        self.block_mat(Vec3::new(r.min.x + 1.0, 0.0, z), Vec3::new(r.max.x - 1.0, WALL_H, z + 1.0), wall, &wm);
                    }
                }
            } else if r.max.y - r.min.y > 2.0 {
                let (x0, x1) = (r.min.x - 1.0, r.max.x);
                for x in [x0, x1] {
                    self.block_mat(Vec3::new(x, 0.0, r.min.y + 1.0), Vec3::new(x + 1.0, WALL_H, r.max.y - 1.0), wall, &wm);
                }
            }
        }
    }

    /// Floor tiles over `r`. With a material they are all `cols[0]` (the material gives the
    /// variation); without one they alternate and vary a little.
    fn floor(&mut self, r: Rect, tile: f32, cols: [Color; 2], mat: Option<String>, crumble: bool, salt: i32) {
        let nx = ((r.max.x - r.min.x) / tile).ceil() as i32;
        let nz = ((r.max.y - r.min.y) / tile).ceil() as i32;
        for i in 0..nx {
            for j in 0..nz {
                let x0 = r.min.x + i as f32 * tile;
                let z0 = r.min.y + j as f32 * tile;
                let x1 = (x0 + tile).min(r.max.x);
                let z1 = (z0 + tile).min(r.max.y);
                let c = if mat.is_some() {
                    cols[0]
                } else {
                    let v = (hash3(self.plan.depth as u64, i, salt, j) % 1000) as f32 / 1000.0;
                    cols[((i + j) % 2) as usize].scale(0.94 + 0.12 * v)
                };
                let mut b = Block::new(Vec3::new(x0, -0.5, z0), Vec3::new(x1, 0.0, z1), c);
                b.material = mat.clone();
                if crumble {
                    b.crumble = 0.55;
                    b.regrow = 16.0;
                    b.flags |= block_flags::PLAYER_CRUMBLE;
                }
                let st = &mut self.sim.state;
                st.statics.add(&mut st.physics, b);
            }
        }
    }

    /// Walls around a room with gaps for its doors; lights along them.
    fn room_walls(&mut self, i: usize, wall: Color) {
        let r = self.layout.rooms[i].rect;
        let doors = self.layout.doors(i);
        let light_every = self.plan.theme.light_every.max(6.0);
        let lights = self.plan.weight(Mechanic::LightlessDeep) < 1.0;
        let (wm, cm) = (self.plan.theme.wall_mat.clone(), self.plan.theme.cap_mat.clone());
        for side in 0..4 {
            let (lo, hi) = if side % 2 == 0 { (r.min.y - 1.0, r.max.y + 1.0) } else { (r.min.x - 1.0, r.max.x + 1.0) };
            let mut gaps: Vec<(f32, f32)> = doors.iter().filter(|d| d.0 == side).map(|d| (d.1, d.2)).collect();
            gaps.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut segs = Vec::new();
            let mut at = lo;
            for (g0, g1) in &gaps {
                if *g0 > at {
                    segs.push((at, *g0));
                }
                at = at.max(*g1);
            }
            if hi > at {
                segs.push((at, hi));
            }
            for (s0, s1) in segs {
                let (min, max) = match side {
                    0 => (Vec3::new(r.max.x, 0.0, s0), Vec3::new(r.max.x + 1.0, WALL_H, s1)),
                    1 => (Vec3::new(s0, 0.0, r.max.y), Vec3::new(s1, WALL_H, r.max.y + 1.0)),
                    2 => (Vec3::new(r.min.x - 1.0, 0.0, s0), Vec3::new(r.min.x, WALL_H, s1)),
                    _ => (Vec3::new(s0, 0.0, r.min.y - 1.0), Vec3::new(s1, WALL_H, r.min.y)),
                };
                self.block_mat(min, max, wall, &wm);
                // A few darker stones in the wall's top course.
                if s1 - s0 > 3.0 {
                    let cap = wall.scale(0.82);
                    let (cmin, cmax) = (Vec3::new(min.x, WALL_H, min.z), Vec3::new(max.x, WALL_H + 0.18, max.z));
                    self.block_mat(cmin, cmax, cap, &cm);
                }
                if !lights {
                    continue;
                }
                // Sconces along the inner face, away from the corners and doors.
                let len = s1 - s0;
                let n = (len / light_every).floor() as i32;
                for k in 0..n {
                    let u = s0 + len * (k as f32 + 0.5) / n as f32;
                    if u < lo + 2.5 || u > hi - 2.5 {
                        continue;
                    }
                    let (pos, out) = match side {
                        0 => (Vec3::new(r.max.x - 0.15, 1.9, u), Vec3::NEG_X),
                        1 => (Vec3::new(u, 1.9, r.max.y - 0.15), Vec3::NEG_Z),
                        2 => (Vec3::new(r.min.x + 0.15, 1.9, u), Vec3::X),
                        _ => (Vec3::new(u, 1.9, r.min.y + 0.15), Vec3::Z),
                    };
                    self.sconce(pos, out);
                }
            }
        }
    }

    fn sconce(&mut self, at: Vec3, out: Vec3) {
        let t = &self.plan.theme;
        let iron = Color::hex("#2a2624");
        // Decoration only: a bracket at head height must never catch anyone.
        let b0 = at - Vec3::splat(0.12);
        let st = &mut self.sim.state;
        st.statics
            .add(&mut st.physics, Block::new(b0 - Vec3::Y * 0.1, b0 + Vec3::splat(0.24), iron).with_flags(block_flags::GHOST));
        let mut v = Visual::new(Shape::Sphere { radius: 0.11 }, Color::hex(&t.light));
        v.look = Look::Unlit;
        v.emissive = 2.4;
        v.light = Some(Box::new(LightDef {
            color: t.light.clone(),
            radius: 9.0,
            intensity: 1.7,
            flicker: 0.45,
            offset: out * 0.4,
            ..Default::default()
        }));
        v.particles = Some(Box::new(EmitterDef {
            preset: "fire".into(),
            color: t.light.clone(),
            size: 0.35,
            rate: 14.0,
            ..Default::default()
        }));
        self.sim.spawn(Spawn::new("sconce", at + out * 0.25 + Vec3::Y * 0.3).visual(v));
    }

    /// Pillars, a ring, a split wall or corner blocks, by the room's shape.
    fn furniture(&mut self, i: usize) {
        let room = self.layout.rooms[i].clone();
        let r = room.rect;
        let c = r.center();
        let s = r.size();
        let pillar = self.color(&self.plan.theme.pillar);
        let wall = self.color(&self.plan.theme.wall);
        let t = &self.plan.theme;
        let (wm, pm, cm) = (t.wall_mat.clone(), t.pillar_mat.clone(), t.cap_mat.clone());
        // Doors: keep the way in clear.
        for (side, a, b) in self.layout.doors(i) {
            let m = (a + b) * 0.5;
            let p = match side {
                0 => Vec2::new(r.max.x - 2.5, m),
                1 => Vec2::new(m, r.max.y - 2.5),
                2 => Vec2::new(r.min.x + 2.5, m),
                _ => Vec2::new(m, r.min.y + 2.5),
            };
            self.taken[i].push((p, 3.0));
        }
        match room.shape {
            RoomShape::Plain => {}
            RoomShape::Pillars => {
                let along_x = s.x >= s.y;
                let (len, across) = if along_x { (s.x, s.y) } else { (s.y, s.x) };
                let n = ((len - 8.0) / 5.0).floor().max(1.0) as i32;
                for row in [-1.0f32, 1.0] {
                    for k in 0..n {
                        let u = -len * 0.5 + 4.0 + (len - 8.0) * (k as f32 + 0.5) / n as f32;
                        let v = row * across * 0.22;
                        let p = if along_x { c + Vec2::new(u, v) } else { c + Vec2::new(v, u) };
                        let mut b = Block::new(
                            Vec3::new(p.x - 0.6, 0.0, p.y - 0.6),
                            Vec3::new(p.x + 0.6, WALL_H + 0.6, p.y + 0.6),
                            pillar,
                        )
                        .with_flags(block_flags::ROUNDED);
                        b.material = pm.clone();
                        let st = &mut self.sim.state;
                        st.statics.add(&mut st.physics, b);
                        self.taken[i].push((p, 1.2));
                    }
                }
            }
            RoomShape::Ring => {
                let h = s * 0.16;
                self.block_mat(Vec3::new(c.x - h.x, 0.0, c.y - h.y), Vec3::new(c.x + h.x, 1.1, c.y + h.y), wall, &wm);
                self.block_mat(
                    Vec3::new(c.x - h.x - 0.15, 1.1, c.y - h.y - 0.15),
                    Vec3::new(c.x + h.x + 0.15, 1.3, c.y + h.y + 0.15),
                    pillar,
                    &cm,
                );
                self.taken[i].push((c, h.length() + 1.0));
            }
            RoomShape::Split => {
                // A low wall across the middle, open at both ends and in the centre.
                if s.x >= s.y {
                    for (z0, z1) in [(r.min.y + 3.0, c.y - 2.0), (c.y + 2.0, r.max.y - 3.0)] {
                        if z1 - z0 > 1.0 {
                            self.block_mat(Vec3::new(c.x - 0.5, 0.0, z0), Vec3::new(c.x + 0.5, 1.4, z1), wall, &wm);
                            self.taken[i].push((Vec2::new(c.x, (z0 + z1) * 0.5), (z1 - z0) * 0.5 + 0.5));
                        }
                    }
                } else {
                    for (x0, x1) in [(r.min.x + 3.0, c.x - 2.0), (c.x + 2.0, r.max.x - 3.0)] {
                        if x1 - x0 > 1.0 {
                            self.block_mat(Vec3::new(x0, 0.0, c.y - 0.5), Vec3::new(x1, 1.4, c.y + 0.5), wall, &wm);
                            self.taken[i].push((Vec2::new((x0 + x1) * 0.5, c.y), (x1 - x0) * 0.5 + 0.5));
                        }
                    }
                }
            }
            RoomShape::Cross => {
                for (sx, sz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    let p = c + Vec2::new(sx * (s.x * 0.5 - 4.0), sz * (s.y * 0.5 - 4.0));
                    let (lo, hi) = (Vec3::new(p.x - 1.4, 0.0, p.y - 1.4), Vec3::new(p.x + 1.4, WALL_H, p.y + 1.4));
                    self.block_mat(lo, hi, wall, &wm);
                    let (lo, hi) = (Vec3::new(p.x - 1.5, WALL_H, p.y - 1.5), Vec3::new(p.x + 1.5, WALL_H + 0.2, p.y + 1.5));
                    self.block_mat(lo, hi, pillar, &cm);
                    self.taken[i].push((p, 2.2));
                }
            }
        }
    }

    /// A free point in a room, `clear` metres from anything taken, at least `margin` from the walls.
    fn spot(&mut self, room: usize, clear: f32, margin: f32) -> Option<Vec2> {
        let r = self.layout.rooms[room].rect.shrink(margin);
        if r.max.x <= r.min.x || r.max.y <= r.min.y {
            return None;
        }
        for _ in 0..60 {
            let p = Vec2::new(self.rng.range(r.min.x, r.max.x), self.rng.range(r.min.y, r.max.y));
            if self.taken[room].iter().all(|(q, qr)| (p - *q).length() > qr + clear) {
                self.taken[room].push((p, clear));
                return Some(p);
            }
        }
        None
    }

    /// Drifting particles and grass in every room (the props come last: `dress`).
    fn ambience(&mut self) {
        let t = self.plan.theme.clone();
        for i in 0..self.layout.rooms.len() {
            let r = self.layout.rooms[i].rect;
            let s = r.size();
            if !t.particles.is_empty() {
                let mut v = Visual::new(Shape::Sphere { radius: 0.01 }, Color::hex("#000000"));
                v.look = Look::Unlit;
                v.particles = Some(Box::new(EmitterDef {
                    preset: t.particles.clone(),
                    color: if t.particles == "magic" || t.particles == "fireflies" { t.accent.clone() } else { String::new() },
                    rate: (s.x * s.y * 0.03).clamp(6.0, 22.0),
                    area: Vec3::new(s.x * 0.45, 1.2, s.y * 0.45),
                    ground: Some(-2.0),
                    ..Default::default()
                }));
                let c = r.center();
                self.sim.spawn(Spawn::new("~air", Vec3::new(c.x, 2.0, c.y)).visual(v));
            }
            if !t.grass.is_empty() {
                self.grass(i, &t.grass);
            }
        }
    }

    /// Patches of grass in a room. Positions come from a hash of the level and room, not the
    /// level's random stream, so a theme gaining grass builds the same level as before.
    fn grass(&mut self, room: usize, color: &str) {
        let r = self.layout.rooms[room].rect;
        let (c, s) = (r.center(), r.size());
        let seed = 0x6a55_u64 ^ ((self.plan.depth as u64) << 20) ^ room as u64;
        let patches = ((s.x * s.y) / 14.0).clamp(2.0, 10.0) as i32;
        let base = Color::hex(color);
        let st = &mut self.sim.state;
        for k in 0..patches {
            let f = |a: i32| crate::rng::hash_f32(seed, k, a, 7);
            let centre = c + Vec2::new((f(0) - 0.5) * (s.x - 2.0).max(0.5), (f(1) - 0.5) * (s.y - 2.0).max(0.5));
            let tufts = 8 + (f(2) * 10.0) as i32;
            for j in 0..tufts {
                let g = |a: i32| crate::rng::hash_f32(seed, k * 64 + j, a, 11);
                let a = g(0) * std::f32::consts::TAU;
                let p = centre + Vec2::new(a.cos(), a.sin()) * g(1).sqrt() * 1.4;
                let hh = 0.16 + g(2) * 0.18;
                let pos = Vec3::new(p.x, hh - 0.03, p.y);
                let d = crate::statics::Decor {
                    shape: Shape::Box { half: Vec3::new(0.28, hh, 0.28) },
                    pos,
                    rot: Quat::from_rotation_y(g(3) * 6.3),
                    color: base.scale(0.85 + 0.3 * g(4)),
                    look: Look::Cel,
                    emissive: 0.0,
                    solid: false,
                    collider: None,
                    sway: crate::shape::Sway::Grass,
                    material: None,
                };
                st.statics.add_decor(&mut st.physics, RegionKey::chunk_of(pos), d);
            }
        }
    }

    /// The gate to the next depth.
    fn exit_gate(&mut self, at: Vec3) {
        let st = &mut self.sim.state;
        let stone = Color::hex(&self.plan.theme.pillar).scale(0.8);
        for k in 0..2 {
            let x = if k == 0 { -2.2 } else { 2.2 };
            st.statics.add(
                &mut st.physics,
                Block::new(at + Vec3::new(x - 0.35, 0.0, -0.35), at + Vec3::new(x + 0.35, 3.6, 0.35), stone)
                    .with_flags(block_flags::ROUNDED),
            );
        }
        st.statics.add(&mut st.physics, Block::new(at + Vec3::new(-2.7, 3.6, -0.45), at + Vec3::new(2.7, 4.1, 0.45), stone));
        let mut v = Visual::new(Shape::Cylinder { half_height: 0.03, radius: 1.7 }, Color::hex("#ffb63a"));
        v.look = Look::Rift;
        v.emissive = 0.3;
        v.light = Some(Box::new(LightDef {
            color: "#ffc86a".into(),
            radius: 10.0,
            intensity: 2.0,
            pulse: 0.5,
            offset: Vec3::Y * 1.5,
            ..Default::default()
        }));
        v.particles = Some(Box::new(EmitterDef {
            preset: "magic".into(),
            color: "#ffe2a0".into(),
            area: Vec3::new(1.4, 0.05, 1.4),
            size: 1.3,
            ..Default::default()
        }));
        v.distortion =
            Some(Box::new(DistortDef { kind: "ripple".into(), radius: 1.8, strength: 0.3, period: 1.4, offset: Vec3::Y * 0.4 }));
        self.sim.spawn(Spawn::new("exit gate", at + Vec3::Y * 0.04).visual(v));
    }

    /// An outer way down: a smaller whirl on the floor, in its omen's colour, between two low stones.
    fn outer_way(&mut self, at: Vec3, color: &str) {
        let st = &mut self.sim.state;
        let stone = Color::hex(&self.plan.theme.pillar).scale(0.8);
        for x in [-1.5, 1.5] {
            let (min, max) = (at + Vec3::new(x - 0.22, 0.0, -0.22), at + Vec3::new(x + 0.22, 1.3, 0.22));
            st.statics.add(&mut st.physics, Block::new(min, max, stone).with_flags(block_flags::ROUNDED));
        }
        let mut v = Visual::new(Shape::Cylinder { half_height: 0.03, radius: 1.15 }, Color::hex(color));
        v.look = Look::Rift;
        v.emissive = 0.3;
        v.light = Some(Box::new(LightDef {
            color: color.into(),
            radius: 7.0,
            intensity: 1.5,
            pulse: 0.7,
            offset: Vec3::Y * 1.2,
            ..Default::default()
        }));
        v.particles = Some(Box::new(EmitterDef {
            preset: "magic".into(),
            color: color.into(),
            area: Vec3::new(0.9, 0.05, 0.9),
            ..Default::default()
        }));
        self.sim.spawn(Spawn::new("outer way", at + Vec3::Y * 0.04).visual(v));
    }

    /// The mark a trial's way ends at: a whirl of light on the floor under a pillar of it, seen
    /// from across the stage.
    fn mark(&mut self, at: Vec3) {
        let mut v = Visual::new(Shape::Cylinder { half_height: 0.03, radius: 1.4 }, Color::hex("#ffc64a"));
        v.look = Look::Rift;
        v.emissive = 0.3;
        v.light = Some(Box::new(LightDef {
            color: "#ffd27a".into(),
            radius: 9.0,
            intensity: 1.8,
            pulse: 0.8,
            offset: Vec3::Y * 1.5,
            ..Default::default()
        }));
        v.particles = Some(Box::new(EmitterDef {
            preset: "magic".into(),
            color: "#ffe2a0".into(),
            area: Vec3::new(1.2, 0.05, 1.2),
            ..Default::default()
        }));
        self.sim.spawn(Spawn::new("mark", at + Vec3::Y * 0.04).visual(v));
        let mut beam = Visual::new(Shape::Cylinder { half_height: 6.0, radius: 0.16 }, Color::hex("#ffe2a0"));
        beam.look = Look::Unlit;
        beam.emissive = 1.2;
        self.sim.spawn(Spawn::new("~mark beam", at + Vec3::Y * 6.0).visual(beam));
    }

    /// A ring of red runes over the gate while the level's boss lives.
    fn exit_seal(&mut self, at: Vec3) -> EntityId {
        let mut v = Visual::new(Shape::Cylinder { half_height: 0.05, radius: 1.9 }, Color::hex("#ff2a2a"));
        v.look = Look::Unlit;
        v.emissive = 1.4;
        v.light = Some(Box::new(LightDef {
            color: "#ff3a2a".into(),
            radius: 6.0,
            intensity: 1.6,
            pulse: 1.2,
            offset: Vec3::Y,
            ..Default::default()
        }));
        v.particles = Some(Box::new(EmitterDef {
            preset: "embers".into(),
            color: "#ff4a3a".into(),
            area: Vec3::new(1.6, 0.05, 1.6),
            rate: 20.0,
            ..Default::default()
        }));
        self.sim.spawn(Spawn::new("exit seal", at + Vec3::Y * 0.09).visual(v))
    }

    fn game(&mut self) -> &mut Game {
        self.game.as_mut().unwrap()
    }

    // ---------------------------------------------------------------------- mechanics

    fn feature(&mut self, kind: FeatureKind, pos: Vec3, room: usize, entity: Option<EntityId>, deco: Vec<EntityId>) -> usize {
        self.features.push(Feature { kind, pos, room, entity, deco });
        self.features.len() - 1
    }

    /// Places every mechanic of the plan, signature ones generously, mixed-in ones sparingly.
    fn mechanics(&mut self) {
        let plan = self.plan;
        let mid = self.middle_rooms();
        if mid.is_empty() {
            return;
        }
        // Ice and crumbling floors were built with the floor: remember where they are.
        for i in 0..self.layout.rooms.len() {
            let r = self.layout.rooms[i].rect;
            let c = Vec3::new(r.center().x, 0.0, r.center().y);
            if self.ice[i] {
                self.feature(FeatureKind::Ice { min: r.min, max: r.max }, c, i, None, Vec::new());
            }
            if self.crumble[i] {
                self.feature(FeatureKind::Crumble { min: r.min, max: r.max }, c, i, None, Vec::new());
            }
        }
        for c in 0..self.layout.corridors.len() {
            let cor = &self.layout.corridors[c];
            if self.ice[cor.rooms.0] && self.ice[cor.rooms.1] {
                let (r, room) = (cor.rect, cor.rooms.0);
                let p = Vec3::new(r.center().x, 0.0, r.center().y);
                self.feature(FeatureKind::Ice { min: r.min, max: r.max }, p, room, None, Vec::new());
            }
        }
        let all: Vec<usize> = (0..self.layout.rooms.len()).filter(|i| *i != self.layout.start).collect();
        let w = |m| plan.weight(m);
        if w(Mechanic::Shrines) > 0.0 && !mid.is_empty() {
            let n = ((mid.len() as f32 * 0.55 * w(Mechanic::Shrines)).round() as usize).max(1);
            for k in 0..n {
                let room = mid[(k * mid.len() / n + self.rng.below(2) as usize).min(mid.len() - 1)];
                if let Some(p) = self.spot(room, 2.2, 3.0) {
                    let boon = Boon::ALL[self.rng.below(Boon::ALL.len() as u32) as usize];
                    self.shrine(p, room, boon);
                }
            }
        }
        if w(Mechanic::RiftGates) > 0.0 && self.layout.path.len() >= 3 {
            // A shortcut from near the start to near the exit, and (signature levels) one from
            // a side room into the middle of the path.
            let path = self.layout.path.clone();
            let n = path.len();
            let mut pairs = vec![(path[1.min(n - 2)], path[n - 2].max(path[1]))];
            if pairs[0].0 == pairs[0].1 {
                pairs[0] = (path[0], path[n - 1]);
            }
            if w(Mechanic::RiftGates) >= 1.0 {
                let side: Vec<usize> =
                    (0..self.layout.rooms.len()).filter(|i| self.layout.rooms[*i].role == RoomRole::Side).collect();
                let a = if side.is_empty() { path[2.min(n - 1)] } else { side[self.rng.below(side.len() as u32) as usize] };
                let b = path[n / 2];
                if a != b {
                    pairs.push((a, b));
                }
            }
            for (a, b) in pairs {
                let pa = self.spot(a, 2.5, 3.5).or_else(|| self.spot(a, 1.6, 2.4));
                let pb = self.spot(b, 2.5, 3.5).or_else(|| self.spot(b, 1.6, 2.4));
                let (Some(pa), Some(pb)) = (pa, pb) else { continue };
                let ia = self.gate(pa, a);
                let ib = self.gate(pb, b);
                if let FeatureKind::Gate { to } = &mut self.features[ia].kind {
                    *to = ib;
                }
                if let FeatureKind::Gate { to } = &mut self.features[ib].kind {
                    *to = ia;
                }
            }
        }
        if w(Mechanic::Windways) > 0.0 {
            let n = self.layout.corridors.len();
            for c in 0..n {
                if !self.chance(0.95 * w(Mechanic::Windways)) {
                    continue;
                }
                let cor = self.layout.corridors[c].clone();
                // Mostly blowing toward the exit (the path's direction), now and then against it.
                let (a, b) = cor.rooms;
                let ca = self.layout.rooms[a].rect.center();
                let cb = self.layout.rooms[b].rect.center();
                let mut dir = (cb - ca).normalize_or_zero();
                if self.chance(0.25) {
                    dir = -dir;
                }
                // Stretch the strip into both rooms a little.
                let r = cor.rect;
                let ext = 3.0;
                let rect = if cor.along_x {
                    Rect { min: Vec2::new(r.min.x - ext, r.min.y), max: Vec2::new(r.max.x + ext, r.max.y) }
                } else {
                    Rect { min: Vec2::new(r.min.x, r.min.y - ext), max: Vec2::new(r.max.x, r.max.y + ext) }
                };
                self.wind(rect, Vec3::new(dir.x, 0.0, dir.y), a);
            }
            // A crosswind in a few rooms.
            for &room in &mid {
                if self.chance(0.3 * w(Mechanic::Windways)) {
                    let r = self.layout.rooms[room].rect;
                    let c = r.center();
                    let along_x = self.chance(0.5);
                    let rect = if along_x {
                        Rect { min: Vec2::new(r.min.x + 1.0, c.y - 2.0), max: Vec2::new(r.max.x - 1.0, c.y + 2.0) }
                    } else {
                        Rect { min: Vec2::new(c.x - 2.0, r.min.y + 1.0), max: Vec2::new(c.x + 2.0, r.max.y - 1.0) }
                    };
                    let s = if self.chance(0.5) { 1.0 } else { -1.0 };
                    let dir = if along_x { Vec3::X * s } else { Vec3::Z * s };
                    self.wind(rect, dir, room);
                }
            }
        }
        if w(Mechanic::Gauntlet) > 0.0 {
            let n = self.layout.corridors.len();
            for c in 0..n {
                if !self.chance(0.8 * w(Mechanic::Gauntlet)) {
                    continue;
                }
                let r = self.layout.corridors[c].rect;
                let room = self.layout.corridors[c].rooms.0;
                let phase = self.rng.range(0.0, 2.6);
                self.spikes(r.center(), room, phase);
            }
            for &room in &mid {
                if !self.chance(0.5 * w(Mechanic::Gauntlet)) {
                    continue;
                }
                // A row of plates firing one after another.
                let r = self.layout.rooms[room].rect;
                let c = r.center();
                let along_x = r.size().x >= r.size().y;
                let phase = self.rng.range(0.0, 2.6);
                for k in -1..=1 {
                    let p = if along_x { c + Vec2::new(k as f32 * 4.0, 0.0) } else { c + Vec2::new(0.0, k as f32 * 4.0) };
                    if self.taken[room].iter().all(|(q, qr)| (p - *q).length() > qr + 2.0) {
                        self.taken[room].push((p, 2.2));
                        self.spikes(p, room, phase + (k + 1) as f32 * 0.35);
                    }
                }
            }
        }
        if w(Mechanic::MoltenFloor) > 0.0 {
            for &room in &mid {
                if !self.chance(0.75 * w(Mechanic::MoltenFloor) + 0.15) {
                    continue;
                }
                let n = 1 + (w(Mechanic::MoltenFloor) >= 1.0) as u32 + self.rng.below(2);
                for _ in 0..n {
                    let radius = self.rng.range(1.8, 3.2);
                    let spot = (0..4).find_map(|_| {
                        self.spot(room, radius + 0.8, radius + 1.5).filter(|p| !self.in_the_wind(*p, radius + 0.6))
                    });
                    if let Some(p) = spot {
                        self.lava(p, room, radius);
                    }
                }
            }
        }
        if w(Mechanic::TimeRift) > 0.0 {
            for &room in &mid {
                if !self.chance(0.6 * w(Mechanic::TimeRift) + 0.1) {
                    continue;
                }
                let radius = self.rng.range(5.0, 6.5);
                let c = self.layout.rooms[room].rect.center();
                self.bubble(c, room, radius);
            }
        }
        if w(Mechanic::LightlessDeep) > 0.0 {
            for &room in &all {
                if room == self.layout.exit || !self.chance(0.75 * w(Mechanic::LightlessDeep) + 0.1) {
                    continue;
                }
                if let Some(p) = self.spot(room, 2.0, 3.0) {
                    self.well(p, room);
                }
            }
        }
        if w(Mechanic::CursedVaults) > 0.0 {
            let mut rooms: Vec<usize> = mid.clone();
            rooms.sort_by_key(|r| if self.layout.rooms[*r].role == RoomRole::Side { 0 } else { 1 });
            let n = if w(Mechanic::CursedVaults) >= 1.0 { (rooms.len() / 2).max(2) } else { 1 };
            for &room in rooms.iter().take(n) {
                if let Some(p) = self.spot(room, 4.0, 4.0) {
                    self.chest(p, room);
                }
            }
        }
    }

    fn shrine(&mut self, p: Vec2, room: usize, boon: Boon) {
        let at = Vec3::new(p.x, 0.0, p.y);
        let st = &mut self.sim.state;
        let stone = Color::hex(&self.plan.theme.pillar);
        st.statics.add(
            &mut st.physics,
            Block::new(at + Vec3::new(-0.9, 0.0, -0.9), at + Vec3::new(0.9, 0.25, 0.9), stone.scale(0.85))
                .with_flags(block_flags::GHOST | block_flags::ROUNDED),
        );
        let col = boon.color();
        let mut v = Visual::new(Shape::Box { half: Vec3::new(0.18, 0.18, 0.18) }, Color::hex(col));
        v.look = Look::Unlit;
        v.emissive = 2.4;
        v.light = Some(Box::new(LightDef { color: col.into(), radius: 7.0, intensity: 2.0, pulse: 0.7, ..Default::default() }));
        v.particles = Some(Box::new(EmitterDef {
            preset: "magic".into(),
            color: col.into(),
            area: Vec3::new(0.6, 0.6, 0.6),
            ..Default::default()
        }));
        let gem = self.sim.spawn(Spawn::new("shrine", at + Vec3::Y * 1.4).visual(v));
        let mut deco = Vec::new();
        for k in 0..3 {
            let a = k as f32 / 3.0 * std::f32::consts::TAU;
            let mut v = Visual::new(Shape::Box { half: Vec3::new(0.12, 0.7, 0.12) }, stone);
            v.look = Look::Lit;
            let mut s = Spawn::new("shrine stone", at + Vec3::new(a.cos() * 0.75, 0.7, a.sin() * 0.75)).visual(v);
            s.rot = Quat::from_rotation_y(-a) * Quat::from_rotation_z(0.18);
            deco.push(self.sim.spawn(s));
        }
        self.feature(FeatureKind::Shrine { boon, used: false }, at, room, Some(gem), deco);
    }

    fn gate(&mut self, p: Vec2, room: usize) -> usize {
        let at = Vec3::new(p.x, 0.0, p.y);
        let st = &mut self.sim.state;
        let stone = Color::hex("#3a3448");
        for k in 0..6 {
            let a = k as f32 / 6.0 * std::f32::consts::TAU;
            let c = at + Vec3::new(a.cos(), 0.0, a.sin()) * 1.5;
            st.statics.add(
                &mut st.physics,
                Block::new(c + Vec3::new(-0.18, 0.0, -0.18), c + Vec3::new(0.18, 1.1 + 0.3 * (k % 2) as f32, 0.18), stone)
                    .with_flags(block_flags::ROUNDED),
            );
        }
        let mut v = Visual::new(Shape::Cylinder { half_height: 0.03, radius: 1.2 }, Color::hex("#a060ff"));
        v.look = Look::Rift;
        v.emissive = 0.4;
        v.light = Some(Box::new(LightDef {
            color: "#a070ff".into(),
            radius: 7.0,
            intensity: 1.8,
            pulse: 0.9,
            offset: Vec3::Y,
            ..Default::default()
        }));
        v.particles = Some(Box::new(EmitterDef {
            preset: "magic".into(),
            color: "#c9a0ff".into(),
            area: Vec3::new(0.9, 0.05, 0.9),
            ..Default::default()
        }));
        v.distortion =
            Some(Box::new(DistortDef { kind: "ripple".into(), radius: 1.3, strength: 0.4, period: 0.9, offset: Vec3::Y * 0.3 }));
        let e = self.sim.spawn(Spawn::new("rift gate", at + Vec3::Y * 0.04).visual(v));
        self.feature(FeatureKind::Gate { to: usize::MAX }, at, room, Some(e), Vec::new())
    }

    fn wind(&mut self, rect: Rect, dir: Vec3, room: usize) {
        let facing = if dir.x > 0.5 {
            Facing::East
        } else if dir.x < -0.5 {
            Facing::West
        } else if dir.z > 0.5 {
            Facing::South
        } else {
            Facing::North
        };
        let zone = Zone {
            min: Vec3::new(rect.min.x, -0.5, rect.min.y),
            max: Vec3::new(rect.max.x, 2.5, rect.max.y),
            kind: ZoneKind::Conveyor,
            course: String::new(),
            index: 0,
            params: Default::default(),
            camera: None,
            label: String::new(),
            label_size: None,
            color: Some(Color::hex("#9fd8ff").scale(0.35)),
            facing: Some(facing),
            speed: 4.5,
            signal: String::new(),
            note: String::new(),
        };
        let c = rect.center();
        let st = &mut self.sim.state;
        st.statics.add_zone_to(RegionKey::chunk_of(Vec3::new(c.x, 0.0, c.y)), zone);
        // Chevrons streaming down the strip.
        let len = if dir.x.abs() > 0.5 { rect.size().x } else { rect.size().y };
        let n = (len / 3.0).floor().max(1.0) as usize;
        let mut chevrons = Vec::new();
        for k in 0..n {
            for sd in [-1.0f32, 1.0] {
                let mut v = Visual::new(Shape::Box { half: Vec3::new(0.04, 0.01, 0.45) }, Color::hex("#bfe4f8"));
                v.look = Look::Unlit;
                v.emissive = 0.25;
                let mut s = Spawn::new("~wind", Vec3::new(c.x, 0.03, c.y)).visual(v);
                s.rot = Quat::from_rotation_y(dir.x.atan2(dir.z) + sd * 0.7);
                let id = self.sim.spawn(s);
                chevrons.push(id);
                let _ = k;
            }
        }
        let mut v = Visual::new(Shape::Sphere { radius: 0.01 }, Color::hex("#000000"));
        v.look = Look::Unlit;
        v.particles = Some(Box::new(EmitterDef {
            preset: "dust".into(),
            color: "#dff2ff".into(),
            rate: 8.0,
            size: 0.5,
            area: Vec3::new(rect.size().x * 0.5, 0.6, rect.size().y * 0.5),
            ..Default::default()
        }));
        let air = self.sim.spawn(Spawn::new("~gust", Vec3::new(c.x, 0.8, c.y)).visual(v));
        self.feature(
            FeatureKind::Wind { min: rect.min, max: rect.max, dir, chevrons },
            Vec3::new(c.x, 0.0, c.y),
            room,
            Some(air),
            Vec::new(),
        );
    }

    /// Whether a wind blows over a place that wide, or onto it: nobody can keep out of lava there.
    /// (Spikes can be timed.)
    fn in_the_wind(&self, p: Vec2, radius: f32) -> bool {
        const CARRY: f32 = 4.0;
        self.features.iter().any(|f| {
            let FeatureKind::Wind { min, max, dir, .. } = &f.kind else { return false };
            let on = Vec2::new(dir.x, dir.z) * CARRY;
            p.clamp(min.min(*min + on), max.max(*max + on)).distance(p) < radius
        })
    }

    fn spikes(&mut self, p: Vec2, room: usize, phase: f32) {
        let at = Vec3::new(p.x, 0.0, p.y);
        let half = 1.9;
        let st = &mut self.sim.state;
        st.statics.add(
            &mut st.physics,
            Block::new(at + Vec3::new(-half, 0.0, -half), at + Vec3::new(half, 0.03, half), Color::hex("#3a3634"))
                .with_flags(block_flags::GHOST),
        );
        let mut spikes = Vec::new();
        for i in 0..3 {
            for j in 0..3 {
                let o = Vec3::new((i as f32 - 1.0) * 1.2, -0.6, (j as f32 - 1.0) * 1.2);
                let mut v = Visual::new(Shape::Capsule { half_height: 0.32, radius: 0.09 }, Color::hex("#c8c4bc"));
                v.look = Look::Lit;
                spikes.push(self.sim.spawn(Spawn::new("~spike", at + o).visual(v)));
            }
        }
        self.feature(FeatureKind::Spikes { half, period: 2.8, phase, up: false, spikes }, at, room, None, Vec::new());
    }

    fn lava(&mut self, p: Vec2, room: usize, radius: f32) {
        let at = Vec3::new(p.x, 0.0, p.y);
        let mut crust = Visual::new(Shape::Cylinder { half_height: 0.02, radius: radius + 0.35 }, Color::hex("#1e1410"));
        crust.look = Look::Lit;
        let crust = self.sim.spawn(Spawn::new("lava crust", at + Vec3::Y * 0.015).visual(crust));
        let mut v = Visual::new(Shape::Cylinder { half_height: 0.02, radius }, Color::hex("#d8380a"));
        v.look = Look::Unlit;
        v.emissive = 0.75;
        v.light = Some(Box::new(LightDef {
            color: "#ff5a18".into(),
            radius: radius * 2.4,
            intensity: 1.5,
            flicker: 0.35,
            offset: Vec3::Y * 0.8,
            ..Default::default()
        }));
        v.particles = Some(Box::new(EmitterDef {
            preset: "embers".into(),
            area: Vec3::new(radius * 0.7, 0.05, radius * 0.7),
            rate: radius * 6.0,
            ..Default::default()
        }));
        v.distortion = Some(Box::new(DistortDef {
            kind: "haze".into(),
            radius: radius * 0.9,
            strength: 0.25,
            period: 1.0,
            offset: Vec3::Y * 0.6,
        }));
        let pool = self.sim.spawn(Spawn::new("lava", at + Vec3::Y * 0.04).visual(v));
        // Brighter seams and darker cooling crusts floating on it.
        let mut deco = vec![crust];
        for k in 0..3 {
            let a = self.rng.range(0.0, std::f32::consts::TAU);
            let o = Vec3::new(a.cos(), 0.0, a.sin()) * radius * self.rng.range(0.15, 0.6);
            let r = radius * self.rng.range(0.18, 0.32);
            let (c, e) = if k == 0 { ("#ffb030", 1.1) } else { ("#3a1a10", 0.0) };
            let mut v = Visual::new(Shape::Cylinder { half_height: 0.02, radius: r }, Color::hex(c));
            v.look = if e > 0.0 { Look::Unlit } else { Look::Lit };
            v.emissive = e;
            deco.push(self.sim.spawn(Spawn::new("~lava crust", at + o + Vec3::Y * (0.06 + k as f32 * 0.004)).visual(v)));
        }
        self.feature(FeatureKind::Lava { radius, tick: 0.0 }, at, room, Some(pool), deco);
    }

    fn bubble(&mut self, p: Vec2, room: usize, radius: f32) {
        let at = Vec3::new(p.x, 0.0, p.y);
        self.taken[room].push((p, 1.0));
        let mut v = Visual::new(Shape::Cylinder { half_height: 0.01, radius }, Color::hex("#1c3c5c"));
        v.look = Look::Unlit;
        v.emissive = 0.08;
        v.light = Some(Box::new(LightDef {
            color: "#8fd0ff".into(),
            radius: radius * 1.6,
            intensity: 1.2,
            pulse: 0.25,
            offset: Vec3::Y * 2.0,
            ..Default::default()
        }));
        v.particles = Some(Box::new(EmitterDef {
            preset: "magic".into(),
            color: "#bfe6ff".into(),
            area: Vec3::new(radius * 0.7, 1.2, radius * 0.7),
            rate: 18.0,
            speed: 0.3,
            ..Default::default()
        }));
        v.distortion =
            Some(Box::new(DistortDef { kind: "ring".into(), radius, strength: 0.25, period: 3.0, offset: Vec3::Y * 0.5 }));
        let disc = self.sim.spawn(Spawn::new("time bubble", at + Vec3::Y * 0.035).visual(v));
        // Clock hands turning slowly in the middle.
        let mut hands = Vec::new();
        for (len, w) in [(radius * 0.55, 0.07), (radius * 0.35, 0.1)] {
            let mut v = Visual::new(Shape::Box { half: Vec3::new(w, 0.015, len * 0.5) }, Color::hex("#dff3ff"));
            v.look = Look::Unlit;
            v.emissive = 0.9;
            hands.push(self.sim.spawn(Spawn::new("~clock hand", at + Vec3::new(0.0, 0.06, len * 0.5)).visual(v)));
        }
        self.feature(FeatureKind::Bubble { radius, hands }, at, room, Some(disc), Vec::new());
    }

    fn well(&mut self, p: Vec2, room: usize) {
        let at = Vec3::new(p.x, 0.0, p.y);
        let st = &mut self.sim.state;
        let stone = Color::hex(&self.plan.theme.pillar).scale(0.75);
        st.statics.add(
            &mut st.physics,
            Block::new(at + Vec3::new(-0.75, 0.0, -0.75), at + Vec3::new(0.75, 0.7, 0.75), stone)
                .with_flags(block_flags::ROUNDED),
        );
        let mut v = Visual::new(Shape::Cylinder { half_height: 0.03, radius: 0.55 }, Color::hex("#5a2a14"));
        v.look = Look::Unlit;
        v.emissive = 0.8;
        v.light =
            Some(Box::new(LightDef { color: "#ff7a3a".into(), radius: 2.6, intensity: 0.8, flicker: 0.6, ..Default::default() }));
        let coals = self.sim.spawn(Spawn::new("well", at + Vec3::Y * 0.74).visual(v));
        self.feature(FeatureKind::Well { lit: false }, at, room, Some(coals), Vec::new());
    }

    fn chest(&mut self, p: Vec2, room: usize) {
        let at = Vec3::new(p.x, 0.0, p.y);
        let st = &mut self.sim.state;
        st.statics.add(
            &mut st.physics,
            Block::new(at + Vec3::new(-0.75, 0.0, -0.5), at + Vec3::new(0.75, 0.7, 0.5), Color::hex("#3a2a3e"))
                .with_flags(block_flags::ROUNDED),
        );
        let mut v = Visual::new(Shape::Box { half: Vec3::new(0.8, 0.12, 0.55) }, Color::hex("#8a4aff"));
        v.look = Look::Unlit;
        v.emissive = 0.9;
        v.light =
            Some(Box::new(LightDef { color: "#9a5aff".into(), radius: 6.0, intensity: 1.6, pulse: 0.6, ..Default::default() }));
        v.particles = Some(Box::new(EmitterDef {
            preset: "smoke".into(),
            color: "#4a2a6a".into(),
            area: Vec3::new(0.6, 0.1, 0.4),
            rate: 6.0,
            ..Default::default()
        }));
        let lid = self.sim.spawn(Spawn::new("cursed chest", at + Vec3::Y * 0.82).visual(v));
        let g = self.game();
        let spot = g.spots.len();
        g.spots.push(Spot {
            kind: SpotKind::Chest,
            name: "spot.chest".into(),
            pos: at,
            reach: 2.4,
            info: vec![crate::t!("spot.chest.about"), crate::t!("spot.chest.reward")],
        });
        self.feature(
            FeatureKind::Chest { state: ChestState::Closed, wave: 0, keepers: Vec::new(), spot, t: 0.0 },
            at,
            room,
            Some(lid),
            Vec::new(),
        );
    }

    // ---------------------------------------------------------------------- monsters

    fn monsters(&mut self, st: &mut LevelState) {
        let plan = self.plan;
        let depth = plan.depth;
        let level = plan.monster_level;
        let omen = self.game.as_ref().and_then(|g| g.omen_here(&data()).cloned()).unwrap_or_default();
        let magic = ((0.12 + 0.012 * depth as f32).min(0.45) * omen.elites).min(0.7);
        let rare = ((0.05 + 0.006 * depth as f32).min(0.25) * omen.elites).min(0.5);
        let rooms: Vec<usize> = (0..self.layout.rooms.len()).filter(|i| *i != self.layout.start).collect();
        let wk = plan.weight(Mechanic::PowderKeg);
        let wt = plan.weight(Mechanic::Totems);
        let mut owed = 0.0;
        for room in rooms {
            let r = self.layout.rooms[room].rect;
            let area = r.size().x * r.size().y;
            let mut packs = 1 + (area / 190.0) as u32 + (depth >= 6) as u32;
            let is_exit = room == self.layout.exit;
            if is_exit {
                packs = 1;
            }
            // (Where champions are many, no room is without.)
            let mut without = omen.elites >= 2.0;
            // As many as find room, and then the omen's share of those that did, closer together.
            let usual = packs.min(4);
            let (mut p, mut stand, mut more) = (0, 0, 0);
            while p < usual + more {
                let (clear, margin) = if p < usual { (3.0, 3.0) } else { (1.4, 2.2) };
                let at = self.spot(room, clear, margin);
                stand += at.is_some() as u32;
                if p + 1 == usual {
                    owed += stand as f32 * (omen.packs - 1.0);
                    more = owed as u32;
                    owed -= more as f32;
                }
                p += 1;
                let Some(at) = at else { continue };
                // The exit room of a boss-less level is guarded by a rare pack.
                let guard = is_exit && plan.boss.is_none() && p == 1;
                let rarity = if guard || self.chance(rare) {
                    Rarity::Rare
                } else if self.chance(magic) || without {
                    Rarity::Magic
                } else {
                    Rarity::Normal
                };
                without = false;
                let feet = Vec3::new(at.x, 0.1, at.y);
                self.pack(feet, level, rarity);
                // Kegs beside packs, totems among them.
                if wk > 0.0 && self.chance(0.6 * wk + 0.1) {
                    let n = 2 + self.rng.below(3);
                    for k in 0..n {
                        let a = self.rng.range(0.0, std::f32::consts::TAU);
                        let o = Vec2::new(a.cos(), a.sin()) * self.rng.range(2.0, 3.8);
                        let q = at + o;
                        if r.shrink(1.2).contains(q) && self.taken[room].iter().all(|(c, cr)| (q - *c).length() > cr * 0.6) {
                            self.keg(q, room, level);
                        }
                        let _ = k;
                    }
                }
                if wt > 0.0 && self.chance(0.55 * wt + 0.1) {
                    if let Some(q) = self.spot(room, 1.2, 2.5) {
                        if (q - at).length() < 12.0 {
                            self.totem(q, room, level);
                        }
                    }
                }
            }
        }
        // Now and then something golden is about.
        let quiet: Vec<usize> =
            (0..self.layout.rooms.len()).filter(|i| *i != self.layout.start && *i != self.layout.exit).collect();
        let golden = (depth >= 2 && !quiet.is_empty() && self.chance(0.3)) as u32;
        for _ in 0..golden + if quiet.is_empty() { 0 } else { omen.scarabs } {
            let room = quiet[self.rng.below(quiet.len() as u32) as usize];
            if let (Some(at), Some(f)) = (self.spot(room, 1.5, 3.0), data().family("gilded_scarab")) {
                let g = self.game.as_mut().unwrap();
                let pack = g.next_pack;
                g.next_pack += 1;
                super::spawn_spec_into(self.sim, g, &f.spec(), level, Rarity::Normal, Vec3::new(at.x, 0.1, at.y), pack);
            }
        }
        // The boss waits at the exit.
        if let Some(key) = &plan.boss {
            let c = self.layout.rooms[self.layout.exit].rect.center();
            let at = Vec3::new(c.x, 0.1, c.y - 5.0);
            let g = self.game.as_mut().unwrap();
            if let Some(id) = g.spawn_boss(self.sim, key, level + 1, at) {
                if let Some(b) = g.actors.get_mut(&id).and_then(|a| a.brain.as_mut()) {
                    b.aggro = false;
                }
                st.boss = Some(id);
                st.boss_name = g.actors.get(&id).map(|a| a.name.clone()).unwrap_or_default();
            }
        }
    }

    fn pack(&mut self, feet: Vec3, level: u32, rarity: Rarity) {
        let info = PackInfo::of(self.plan);
        let g = self.game.as_mut().unwrap();
        spawn_pack(g, self.sim, &mut self.rng, &info, feet, level, rarity, false);
    }

    fn keg(&mut self, p: Vec2, room: usize, level: u32) {
        let at = Vec3::new(p.x, 0.0, p.y);
        self.taken[room].push((p, 0.6));
        let mut v = Visual::new(Shape::Cylinder { half_height: 0.42, radius: 0.36 }, Color::hex("#7a4a22"));
        v.look = Look::Lit;
        let id = self.sim.spawn(Spawn::new("powder keg", at + Vec3::Y * 0.42).visual(v).body(BodyKind::Fixed));
        let mut band = Visual::new(Shape::Cylinder { half_height: 0.05, radius: 0.38 }, Color::hex("#2a2624"));
        band.look = Look::Lit;
        let b1 = self.sim.spawn(Spawn::new("~keg band", at + Vec3::Y * 0.62).visual(band.clone()));
        let b2 = self.sim.spawn(Spawn::new("~keg band", at + Vec3::Y * 0.22).visual(band));
        let mut fuse = Visual::new(Shape::Sphere { radius: 0.07 }, Color::hex("#ff3a1a"));
        fuse.look = Look::Unlit;
        fuse.emissive = 2.0;
        let f = self.sim.spawn(Spawn::new("~keg mark", at + Vec3::Y * 0.9).visual(fuse));
        let g = self.game.as_mut().unwrap();
        let base = super::stats::Base { life: 1.0, mana: 0.0, life_regen: 0.0, mana_regen: 0.0, armor: 0.0, res: 0.0 };
        let mut a = super::combat::Actor::new(
            Team::Neutral,
            &super::lines::piece("feature.keg", &[]),
            level,
            super::stats::Sheet::compute(base, &Default::default()),
        );
        a.base = base;
        a.radius = 0.4;
        a.immovable = true;
        a.life = a.sheet.life_max;
        g.actors.insert(id, a);
        self.feature(FeatureKind::Keg { fuse: 0.0 }, at, room, Some(id), vec![b1, b2, f]);
    }

    fn totem(&mut self, p: Vec2, room: usize, level: u32) {
        let g = self.game.as_mut().unwrap();
        let f = raise_totem(self.sim, g, &self.plan.theme, p, room, level);
        self.features.push(f);
    }
}

/// A ward totem on the floor: an actor to be broken, and the mechanic that shields who is near it.
pub(crate) fn raise_totem(sim: &mut Sim, g: &mut Game, t: &ThemeDef, p: Vec2, room: usize, level: u32) -> Feature {
    let at = Vec3::new(p.x, 0.0, p.y);
    let mut v = Visual::new(Shape::Box { half: Vec3::new(0.3, 1.05, 0.3) }, Color::hex(&t.wall).scale(0.7));
    v.look = Look::Lit;
    let mut s = Spawn::new("ward totem", at + Vec3::Y * 1.05).visual(v).body(BodyKind::Fixed);
    s.rot = Quat::from_rotation_y(0.785);
    let id = sim.spawn(s);
    let mut deco = Vec::new();
    for (k, y) in [0.7f32, 1.4].iter().enumerate() {
        let mut v = Visual::new(Shape::Box { half: Vec3::new(0.36, 0.06, 0.36) }, Color::hex(&t.accent));
        v.look = Look::Unlit;
        v.emissive = 1.2;
        let mut s = Spawn::new("~totem band", at + Vec3::Y * *y).visual(v);
        s.rot = Quat::from_rotation_y(0.785 + k as f32 * 0.3);
        deco.push(sim.spawn(s));
    }
    let mut eye = Visual::new(Shape::Sphere { radius: 0.2 }, Color::hex(&t.accent));
    eye.look = Look::Unlit;
    eye.emissive = 2.5;
    eye.light =
        Some(Box::new(LightDef { color: t.accent.clone(), radius: 8.0, intensity: 1.4, pulse: 0.8, ..Default::default() }));
    deco.push(sim.spawn(Spawn::new("~totem eye", at + Vec3::Y * 2.35).visual(eye)));
    let life = super::combat::monster_life(level) * 3.0 * g.difficulty(&sim.config).enemy_life;
    let base = super::stats::Base { life, mana: 0.0, life_regen: 0.0, mana_regen: 0.0, armor: level as f32 * 4.0, res: 20.0 };
    let mut a = super::combat::Actor::new(
        Team::Monster,
        &super::lines::piece("feature.totem", &[]),
        level,
        super::stats::Sheet::compute(base, &Default::default()),
    );
    a.base = base;
    a.family = "totem".into();
    a.radius = 0.5;
    a.immovable = true;
    a.life = a.sheet.life_max;
    a.xp = super::combat::monster_xp(level) * 2.0;
    g.actors.insert(id, a);
    Feature { kind: FeatureKind::Totem, pos: at, room, entity: Some(id), deco }
}
