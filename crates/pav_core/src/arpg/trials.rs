//! Trials (game/trials.toml): short challenges, each a goal reached or missed in seconds or
//! minutes. The plaza's hourglass runs them one after another (`Place::Trials`), and 52in1
//! deals them in its rounds (its "challenges", docs/AI_HUB.md): every copy builds the same one
//! from the round's seed ([`trial_sim`]), holds it until the start, and reports how far its
//! player got ([`TrialView::score`]). Each is a scene too (`trial/<id>`), so the tools and tests
//! play them like any place.
//!
//! A trial is a stage of its own, built by hand from the levels' pieces, or a level of the
//! descent, with a fresh hero (the same on every copy). The game decides the outcome inside the
//! simulation ([`update`]), so replays and every copy agree on it; the app reports it.

use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use super::combat::{Rarity, Team};
use super::data::{Data, data};
use super::hero::Hero;
use super::{Game, Place, feet_of, flat};
use crate::Sim;
use crate::rng::Rng;

/// How long a trial is, as 52in1 sorts its challenges.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// 3 to 15 seconds: what to do and doing it, both against the clock.
    Moment,
    Short,
    Medium,
    Long,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Moment => "moment",
            Kind::Short => "short",
            Kind::Medium => "medium",
            Kind::Long => "long",
        }
    }
    /// The longest one may last (seconds).
    pub fn most(self) -> u32 {
        match self {
            Kind::Moment => 15,
            Kind::Short => 150,
            Kind::Medium => 300,
            Kind::Long => 600,
        }
    }
}

/// What decides a trial, and what its score counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Goal {
    /// Every monster down: how many.
    Defeat,
    /// Every pile of gold picked up: how many.
    Collect,
    /// Still standing when the time runs out: seconds.
    Survive,
    /// On the mark at the end of the way: metres of it.
    Reach,
    /// Every keg blown and every totem down: how many.
    Break,
    /// The boss down: percent of its life.
    Slay,
    /// `target` levels down: levels.
    Descend,
    /// As much as one can: monsters felled, or piles of gold. No finish line.
    Most,
}

/// Monsters of a stage: one group, of one of `family` (drawn from the seed), or a boss.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Foes {
    pub family: Vec<String>,
    pub boss: String,
    pub at: [f32; 2],
    pub n: u32,
    pub level: u32,
    pub rarity: Option<Rarity>,
    /// Hunting the hero from the start (else once they see them).
    pub awake: bool,
    /// Lying asleep, until somebody is beside them or strikes one.
    pub asleep: bool,
    /// Metres between them (0: a loose pack).
    pub spread: f32,
}

/// More monsters while a stage lasts.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Waves {
    pub every: f32,
    pub n: u32,
    pub level: u32,
    /// How far from the middle they come in.
    pub from: f32,
    pub family: Vec<String>,
}

/// A stage: rooms and what stands in them, all placed by hand (metres; x east, z south).
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Stage {
    pub theme: String,
    pub rooms: Vec<[f32; 4]>,
    /// x0, z0, x1, z1 and the two rooms it joins.
    pub halls: Vec<[f32; 6]>,
    pub crumble: Vec<usize>,
    pub ice: Vec<usize>,
    pub hero: [f32; 2],
    pub way: Vec<[f32; 2]>,
    pub foes: Vec<Foes>,
    pub waves: Option<Waves>,
    pub kegs: Vec<[f32; 2]>,
    pub totems: Vec<[f32; 2]>,
    pub gold: Vec<[f32; 2]>,
    /// x, z and when in the cycle it starts (s).
    pub spikes: Vec<[f32; 3]>,
    pub lava: Vec<[f32; 3]>,
    pub gates: Vec<[f32; 4]>,
    pub wind: Vec<[f32; 6]>,
    /// x0, z0, x1, z1, height.
    pub walls: Vec<[f32; 5]>,
}

/// One trial, as game/trials.toml writes it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct TrialDef {
    pub id: String,
    pub kind: Kind,
    /// 52in1's verb: what the player does.
    pub verb: String,
    pub seconds: u32,
    pub goal: Goal,
    /// Most and Descend: the score a good first try makes, or the levels to go down.
    #[serde(default)]
    pub target: u32,
    /// Most: "gold" counts piles instead of monsters.
    #[serde(default)]
    pub most: String,
    /// The hero's level.
    pub level: u32,
    #[serde(default)]
    pub fragile: bool,
    /// Lost as soon as something that lay in wait comes up.
    #[serde(default)]
    pub quiet: bool,
    /// The goal in English, as 52in1's tag says it (at most 60 letters).
    pub text: String,
    /// A level of the descent instead of a stage.
    #[serde(default)]
    pub depth: u32,
    #[serde(flatten)]
    pub stage: Stage,
}

#[derive(Deserialize)]
pub(crate) struct TrialsFile {
    pub trial: Vec<TrialDef>,
}

impl TrialDef {
    /// The trial's tag for 52in1's page: `(name, content)`.
    pub fn tag(&self) -> (String, String) {
        let name = format!("hub:{}", self.kind.name());
        match self.kind {
            Kind::Moment => (name, format!("{} {} {} {}", self.id, self.verb, self.seconds, self.text)),
            _ => (name, format!("{} {} {}", self.id, self.verb, self.text)),
        }
    }

    /// What is wrong with it (the data's loader says so).
    pub(crate) fn check(&self, d: &Data) -> Result<(), String> {
        let id_ok = !self.id.is_empty()
            && self.id.len() <= 24
            && self.id.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-');
        let fail = |what: String| Err(format!("trial '{}': {what}", self.id));
        if !id_ok {
            return fail("an id is 1 to 24 lowercase letters, digits and hyphens".into());
        }
        if !(3..=self.kind.most()).contains(&self.seconds) {
            return fail(format!("a {} lasts 3 to {} seconds", self.kind.name(), self.kind.most()));
        }
        if self.text.is_empty() || self.text.chars().count() > 60 {
            return fail("text is the goal in at most 60 letters".into());
        }
        if matches!(self.goal, Goal::Most | Goal::Descend) && self.target == 0 {
            return fail("needs a target".into());
        }
        if self.depth > 0 {
            return if self.stage.rooms.is_empty() { Ok(()) } else { fail("has a depth and rooms: one or the other".into()) };
        }
        let s = &self.stage;
        if !d.themes.contains_key(&s.theme) {
            return fail(format!("no theme '{}'", s.theme));
        }
        if s.rooms.is_empty() {
            return fail("needs rooms, or a depth".into());
        }
        if self.goal == Goal::Reach && s.way.len() < 2 {
            return fail("needs a way to its mark".into());
        }
        let families = s.foes.iter().flat_map(|f| &f.family).chain(s.waves.iter().flat_map(|w| &w.family));
        for f in families {
            if d.family(f).is_none() {
                return fail(format!("no monster '{f}'"));
            }
        }
        for f in &s.foes {
            if f.family.is_empty() && !d.bosses.iter().any(|b| b.key == f.boss) {
                return fail(format!("foes need a family, or a boss (no boss '{}')", f.boss));
            }
        }
        Ok(())
    }
}

/// A trial in play (`Game::trial`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TrialState {
    pub id: String,
    pub goal: Goal,
    pub gold: bool,
    pub fragile: bool,
    /// Lost as soon as something that lay in wait comes up.
    #[serde(default)]
    pub quiet: bool,
    /// Seconds of play left; it counts once play begins (the world holds still before).
    pub left: f32,
    pub seconds: f32,
    /// Reached (true) or missed (false), once decided: the world then stops for good. A Most
    /// trial is neither: it is over when the time is.
    pub outcome: Option<bool>,
    pub over: bool,
    /// How far the player got, and the score that reaches the goal.
    pub score: u32,
    pub target: u32,
    /// Reach: the way (mirrored as the stage is) and the furthest point of it reached (m).
    pub way: Vec<Vec3>,
    pub furthest: f32,
    /// Descend: the depth it began at.
    pub from: u32,
    pub boss: Option<crate::entity::EntityId>,
    /// Kills when it began, and the seconds until more monsters come.
    pub kills: u32,
    pub next_wave: f32,
    pub waves: u32,
    /// Seconds since it was decided.
    pub since: f32,
}

/// A run of moments at the plaza's hourglass (`Game::run`): one after another, each a little
/// shorter, until three are missed.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct TrialRun {
    /// The moments left in the bag, last first (refilled and shuffled when empty).
    pub bag: Vec<String>,
    pub cleared: u32,
    pub missed: u32,
    /// Three missed: the run is over, and waits for the player.
    pub over: bool,
    /// The one being played has been counted.
    pub counted: bool,
    /// The most cleared in a run, this one included, and whether it is this one.
    pub best: u32,
    pub beaten: bool,
}

/// How many misses end a run.
pub const MISSES: u32 = 3;
/// Seconds the outcome shows before a run's next moment.
const BREATH: f32 = 1.4;

impl TrialRun {
    /// How much of its time each moment has: a little less with each one cleared.
    fn pace(&self) -> f32 {
        (1.0 - 0.025 * self.cleared as f32).max(0.6)
    }
}

/// What the HUD and the app see of a trial.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TrialView {
    pub id: String,
    pub goal: Goal,
    pub gold: bool,
    pub left: f32,
    pub seconds: f32,
    pub outcome: Option<bool>,
    /// Decided, or its time is up.
    pub over: bool,
    pub score: u32,
    pub target: u32,
    /// Where to go, while there is a mark to reach.
    pub mark: Option<Vec3>,
    /// On a stage of its own (no map, no way down).
    pub stage: bool,
    /// The run it is part of.
    pub run: Option<RunView>,
}

/// How a run goes: moments cleared and missed, whether it is over, the most cleared in one and
/// whether that is this run's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RunView {
    pub cleared: u32,
    pub missed: u32,
    pub over: bool,
    pub best: u32,
    pub beaten: bool,
}

impl TrialView {
    /// What to do, in the player's language (`trial.<id>`, its hyphens as underscores).
    pub fn title(&self) -> String {
        super::lines::piece(&format!("trial.{}", self.id.replace('-', "_")), &[])
    }

    /// What its score counts, a word or two, in the player's language.
    pub fn label(&self) -> String {
        match self.goal {
            Goal::Defeat => crate::t!("trial.score.slain"),
            Goal::Most if !self.gold => crate::t!("trial.score.slain"),
            Goal::Collect | Goal::Most => crate::t!("trial.score.gold"),
            Goal::Survive => crate::t!("trial.score.seconds"),
            Goal::Reach => crate::t!("trial.score.metres"),
            Goal::Break => crate::t!("trial.score.broken"),
            Goal::Slay => crate::t!("trial.score.boss"),
            Goal::Descend => crate::t!("trial.score.levels"),
        }
    }
}

pub fn find(d: &Data, id: &str) -> Option<TrialDef> {
    d.trials.iter().find(|t| t.id == id).cloned()
}

/// The same numbers on every copy: the round's seed and the trial's name.
fn rng_for(id: &str, seed: u64) -> Rng {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in id.bytes() {
        h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
    }
    Rng::new(seed ^ h)
}

/// Trial `id` from `seed`, in a world of its own (52in1's rounds).
pub fn trial_sim(id: &str, seed: u64) -> Result<Sim, String> {
    Sim::new(&format!("trial/{id}"), seed).map_err(|e| e.to_string())
}

/// Builds trial `id` into an empty `sim` from its seed (the scene `trial/<id>`).
pub fn build_trial(sim: &mut Sim, id: &str) -> Result<(), String> {
    let d = data();
    let t = find(&d, id).ok_or_else(|| {
        let ids: Vec<&str> = d.trials.iter().map(|t| t.id.as_str()).collect();
        format!("no trial '{id}' (trials: {})", ids.join(", "))
    })?;
    let seed = sim.state.seed;
    set_up(sim, &t, seed, None);
    Ok(())
}

/// Builds the next moment of a run (the scene `trials`, and every step of the run after it).
pub(crate) fn build_run(sim: &mut Sim, game: Option<Game>) {
    let d = data();
    let last = game.and_then(|g| g.run).unwrap_or_default();
    let mut run = if last.over { TrialRun { best: last.best, ..Default::default() } } else { last };
    run.counted = false;
    let seed = (sim.state.rng.next_u32() as u64) << 32 | sim.state.rng.next_u32() as u64;
    if run.bag.is_empty() {
        let mut rng = Rng::new(seed);
        run.bag = d.trials.iter().filter(|t| t.kind == Kind::Moment).map(|t| t.id.clone()).collect();
        for i in (1..run.bag.len()).rev() {
            run.bag.swap(i, rng.below(i as u32 + 1) as usize);
        }
    }
    let Some(t) = run.bag.pop().and_then(|id| find(&d, &id)) else { return };
    set_up(sim, &t, seed, Some(run));
}

/// The trial's place, a fresh hero in it, and its clock.
fn set_up(sim: &mut Sim, t: &TrialDef, seed: u64, run: Option<TrialRun>) {
    let d = data();
    let mut hero = Hero::new_character(&d, super::round::SEAT_CHARACTERS[0]);
    hero.level = t.level;
    if t.kind != Kind::Moment {
        // A fight of minutes is a hero's of that level, gear and all. (A moment is tuned to the
        // sword one starts with.)
        hero.gear_up(&d);
    }
    // (Their passives are taken: nobody has time for that here.)
    hero.grow(&d);
    hero.potions = hero.potion_max;
    let mut g = Game::new(hero);
    g.round_seed = Some(seed);
    let mut rng = rng_for(&t.id, seed);
    let seconds = t.seconds as f32 * run.as_ref().map_or(1.0, |r| r.pace());
    let mut st = TrialState {
        id: t.id.clone(),
        goal: t.goal,
        gold: t.most == "gold",
        fragile: t.fragile,
        quiet: t.quiet,
        left: seconds,
        seconds,
        outcome: None,
        over: false,
        score: 0,
        target: t.target,
        way: Vec::new(),
        furthest: 0.0,
        from: t.depth,
        boss: None,
        kills: 0,
        next_wave: 0.0,
        waves: 0,
        since: 0.0,
    };
    if t.depth > 0 {
        super::world::build_level(sim, t.depth, Some(g));
    } else {
        // Half the seeds see it mirrored.
        let side = if rng.f32() < 0.5 { -1.0 } else { 1.0 };
        super::world::build_stage(sim, &t.stage, side, t.level, g);
        let g = sim.state.game.as_mut().expect("a stage has a game");
        st.way = t.stage.way.iter().map(|p| Vec3::new(p[0] * side, 0.0, p[1])).collect();
        let mut g = std::mem::replace(&mut **g, Game::new(Hero::default()));
        for f in &t.stage.foes {
            let at = Vec3::new(f.at[0] * side, 0.0, f.at[1]);
            if !f.boss.is_empty() {
                st.boss = g.spawn_boss(sim, &f.boss, f.level.max(1), at + Vec3::Y * 0.1);
                g.message = None;
            } else {
                let fam = &f.family[rng.below(f.family.len() as u32) as usize];
                spawn_group(sim, &mut g, fam, f, at);
            }
        }
        if let Some(w) = &t.stage.waves {
            for _ in 0..2 {
                wave(sim, &mut g, w, &mut rng, &t.stage);
            }
            st.next_wave = w.every;
        }
        for p in &t.stage.gold {
            drop_gold(&mut g, Vec2::new(p[0] * side, p[1]));
        }
        if st.gold {
            for _ in 0..5 {
                scatter_gold(&mut g, &mut rng, &t.stage);
            }
        }
        **sim.state.game.as_mut().unwrap() = g;
    }
    let mut g = sim.state.game.take().expect("a trial has a game");
    if t.depth == 0 {
        // One goal and nothing else: no way home, nothing dropped.
        g.spots.clear();
        g.loot_rate = 0.0;
    }
    g.message = None;
    st.kills = g.hero.kills as u32;
    st.target = match t.goal {
        Goal::Defeat => g.monsters_alive() as u32,
        Goal::Collect => g.gold.len() as u32,
        Goal::Survive => seconds.round() as u32,
        Goal::Reach => length(&st.way).round() as u32,
        Goal::Break => (t.stage.kegs.len() + t.stage.totems.len()) as u32,
        Goal::Slay => 100,
        Goal::Descend | Goal::Most => t.target,
    }
    .max(1);
    g.trial = Some(st);
    g.run = run;
    sim.state.game = Some(g);
}

fn length(way: &[Vec3]) -> f32 {
    way.windows(2).map(|w| flat(w[1] - w[0]).length()).sum()
}

/// How far along the way `p` is, when it is on it (within 3 m), else 0.
fn along(way: &[Vec3], p: Vec3) -> f32 {
    let mut gone = 0.0;
    let mut best = 0.0f32;
    for w in way.windows(2) {
        let (a, d) = (w[0], flat(w[1] - w[0]));
        let len = d.length().max(1e-3);
        let t = (flat(p - a).dot(d) / (len * len)).clamp(0.0, 1.0);
        if flat(p - (a + d * t)).length() < 3.0 {
            best = best.max(gone + t * len);
        }
        gone += len;
    }
    best
}

fn drop_gold(g: &mut Game, p: Vec2) {
    let pos = Vec3::new(p.x, 0.05, p.y);
    g.gold.push(super::loot::GoldPile { amount: 25, pos, vel: Vec3::ZERO, rest: true, age: 1.0 });
}

/// A pile of gold somewhere in the stage's first room, clear of its walls.
fn scatter_gold(g: &mut Game, rng: &mut Rng, s: &Stage) {
    let r = s.rooms[0];
    drop_gold(g, Vec2::new(rng.range(r[0] + 2.0, r[2] - 2.0), rng.range(r[1] + 2.0, r[3] - 2.0)));
}

/// More monsters at the room's edge.
fn wave(sim: &mut Sim, g: &mut Game, w: &Waves, rng: &mut Rng, s: &Stage) {
    let a = rng.range(0.0, std::f32::consts::TAU);
    let r = s.rooms[0];
    let at = Vec3::new((a.cos() * w.from).clamp(r[0] + 1.5, r[2] - 1.5), 0.0, (a.sin() * w.from).clamp(r[1] + 1.5, r[3] - 1.5));
    let fam = w.family[rng.below(w.family.len() as u32) as usize].clone();
    let f = Foes { n: w.n, level: w.level, awake: true, ..Default::default() };
    spawn_group(sim, g, &fam, &f, at);
}

/// A group of monsters of family `fam` in a loose spiral round `at`.
fn spawn_group(sim: &mut Sim, g: &mut Game, fam: &str, f: &Foes, at: Vec3) {
    let Some(spec) = data().family(fam).map(|f| f.spec()) else { return };
    let pack = g.next_pack;
    g.next_pack += 1;
    for i in 0..f.n.max(1) {
        let a = i as f32 * 2.4;
        // (One alone stands on the spot, on either side of a mirrored stage.)
        let close = if f.n > 1 { 0.8 + i as f32 * 0.35 } else { 0.0 };
        let r = if f.spread > 0.0 { f.spread * (i as f32).sqrt() } else { close };
        let feet = at + Vec3::new(a.cos(), 0.0, a.sin()) * r;
        let rarity = f.rarity.unwrap_or(Rarity::Normal);
        if let Some(id) = super::spawn_spec_into(sim, g, &spec, f.level.max(1), rarity, feet, pack)
            && let Some(b) = g.actors.get_mut(&id).and_then(|a| a.brain.as_mut())
        {
            b.aggro = f.awake;
            if f.asleep {
                g.lull(sim, id);
            }
        }
    }
}

/// One tick of a trial: its clock, more monsters and gold, how far the player got, and whether
/// the goal is reached or missed; then, in a run, on to the next.
pub(crate) fn update(g: &mut Game, sim: &mut Sim, dt: f32) {
    let Some(mut st) = g.trial.take() else { return };
    if st.over {
        st.since += dt;
        g.trial = Some(st);
        next_in_run(g);
        return;
    }
    st.left = (st.left - dt).max(0.0);
    let hero = g.hero_id.and_then(|h| Some((g.actors.get(&h)?, feet_of(sim, h)?.0)));
    let (down, hurt, feet) = match hero {
        Some((a, f)) => (a.dead, a.life < a.sheet.life_max - 0.5, f),
        None => (true, true, Vec3::ZERO),
    };
    let def = find(&data(), &st.id);
    if let Some(w) = def.as_ref().and_then(|t| t.stage.waves.as_ref()).filter(|_| st.left > 1.5) {
        st.next_wave -= dt;
        if st.next_wave <= 0.0 {
            st.next_wave += w.every;
            st.waves += 1;
            let mut rng = rng_for(&st.id, g.round_seed.unwrap_or(0) ^ ((st.waves as u64) << 20));
            // (A crowd is enough: no more than forty at a time.)
            if g.monsters_alive() < 40 {
                wave(sim, g, w, &mut rng, &def.as_ref().unwrap().stage);
            }
        }
    }
    // More gold wherever some was taken.
    if st.gold && g.gold.len() < 5 {
        let taken = st.score + 1;
        let mut rng = rng_for(&st.id, g.round_seed.unwrap_or(0) ^ ((taken as u64) << 32));
        scatter_gold(g, &mut rng, &def.as_ref().unwrap().stage);
        st.score = taken;
    }
    let left_of = |n: usize| st.target.saturating_sub(n as u32);
    let mut done = false;
    match st.goal {
        Goal::Defeat => {
            let alive = g.monsters_alive();
            st.score = st.score.max(left_of(alive));
            done = alive == 0;
        }
        Goal::Collect => {
            st.score = left_of(g.gold.len());
            done = g.gold.is_empty();
        }
        Goal::Survive => st.score = ((st.seconds - st.left).floor() as u32).min(st.target - 1),
        Goal::Reach => {
            let mark = *st.way.last().unwrap();
            st.furthest = st.furthest.max(along(&st.way, feet));
            st.score = (st.furthest.floor() as u32).min(st.target - 1);
            done = flat(feet - mark).length() < 1.4;
        }
        Goal::Break => {
            let standing = g.actors.values().filter(|a| !a.dead && (a.team == Team::Neutral || a.family == "totem")).count();
            st.score = left_of(standing);
            done = standing == 0;
        }
        Goal::Slay => {
            let life = st
                .boss
                .and_then(|b| g.actors.get(&b))
                .map_or(0.0, |a| if a.dead { 0.0 } else { (a.life / a.sheet.life_max.max(1.0)).clamp(0.0, 1.0) });
            st.score = (((1.0 - life) * 100.0).floor() as u32).min(99);
            done = life <= 0.0;
        }
        Goal::Descend => {
            let at = if let Place::Level(n) = g.place { n } else { st.from };
            st.score = at.saturating_sub(st.from).min(st.target);
            done = st.score >= st.target;
        }
        Goal::Most if !st.gold => st.score = (g.hero.kills as u32).saturating_sub(st.kills),
        Goal::Most => {}
    }
    // (A trial with a way home lets the fallen get back up: it costs them time, not the trial.)
    let woken = st.quiet && g.actors.values().any(|a| a.has_power(super::powers::PowerKind::Ambush) && a.within_reach());
    let failed = (down && !matches!(st.goal, Goal::Descend | Goal::Most)) || (st.fragile && hurt) || woken;
    let time_up = st.left <= 0.0;
    st.outcome = match st.goal {
        Goal::Most => None,
        _ if failed => Some(false),
        Goal::Survive if time_up => Some(true),
        _ if done => Some(true),
        _ if time_up => Some(false),
        _ => None,
    };
    st.over = st.outcome.is_some() || time_up;
    if st.outcome == Some(false) {
        // (All ten slain by the blast that slew the hero too: nine, for it is lost.)
        st.score = st.score.min(st.target.saturating_sub(1));
    }
    if st.outcome == Some(true) {
        st.score = st.target;
    }
    if st.over && g.run.is_none() {
        let line = match st.outcome {
            Some(true) => crate::t!("trial.cleared"),
            Some(false) => crate::t!("trial.missed"),
            None => crate::t!("trial.over"),
        };
        g.say(line, 600.0);
    }
    g.trial = Some(st);
}

/// A run at the hourglass: counts the moment just decided, then goes on to the next, or ends.
fn next_in_run(g: &mut Game) {
    let (Some(run), Some(st)) = (&mut g.run, &g.trial) else { return };
    if !run.counted {
        run.counted = true;
        if st.outcome == Some(true) {
            run.cleared += 1;
            if run.cleared > run.best {
                (run.best, run.beaten) = (run.cleared, true);
            }
        } else {
            run.missed += 1;
            run.over = run.missed >= MISSES;
        }
    }
    if !run.over && st.since >= BREATH {
        g.travel = Some(Place::Trials.code());
    }
}

/// The player presses on when a run is over: another one.
pub(crate) fn again(g: &mut Game) {
    let since = g.trial.as_ref().map_or(0.0, |t| t.since);
    if g.run.as_ref().is_some_and(|r| r.over) && since > 1.0 {
        g.travel = Some(Place::Trials.code());
    }
}

impl TrialState {
    /// The world stands still: it has been decided, or its time is up.
    pub fn view(&self, g: &Game) -> TrialView {
        TrialView {
            id: self.id.clone(),
            goal: self.goal,
            gold: self.gold,
            left: self.left,
            seconds: self.seconds,
            outcome: self.outcome,
            over: self.over,
            score: self.score,
            target: self.target,
            mark: self.way.last().copied(),
            stage: self.from == 0,
            run: g.run.as_ref().map(|r| RunView {
                cleared: r.cleared,
                missed: r.missed,
                over: r.over,
                best: r.best,
                beaten: r.beaten,
            }),
        }
    }
}
