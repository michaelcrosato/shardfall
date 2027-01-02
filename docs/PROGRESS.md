# Progress

The current state, kept to one page because every session reads it (Claude Code loads it through
`CLAUDE.md`). The full journal (what was built, how it works, every decision) is
`docs/HISTORY.md`, newest first: search it when you need the background on something.

## Where things stand (2027-01-01)
- All engine milestones (M1–M10) and Shardfall milestones (G1–G6) are done. Shardfall is the
  hack-and-slash showcase built on the engine (`docs/GAME.md`); the pavilion is the engine's
  tech demo (`docs/DESIGN.md`), and the game opens on its plaza (`rooms/_plaza.toml`): Shardfall
  through the rift, the trials, the engine's tools as stations.
- **The audit** (2026-12-31, `docs/HISTORY.md`): speed, the first minute, trials and bounties, music
  and sound as text, a game's own screen on the hook, netcode that never waits, saves; then what
  outside auditors found: exact replays with a party, levels that work for everyone in it, fair
  rounds, a smoother campaign, skills that come when asked for (2027-01-01); a rule's edit playable
  in 6 seconds, and a session that survives a game's panic; crowds that flow at a tenth of the cost,
  voices made of text, first person; three ways down from each level, walls that stop light, a log of any run.
- **Games on the engine** (`docs/MAKE_A_GAME.md`; two templates, `starter` and `pairs`): HUD, buttons,
  menus, camera, models, sounds, saves and 52in1 rounds are data a game returns (`pav_core::games`);
  31 built so far, their feedback in `docs/FEEDBACK.md`; the last, for two players, in 8 minutes. What an agent waits for is measured: a rule's
  edit 6 s, a page 9 s, a browser check 7 s, twenty bot games 1 s, six settings of a number on ten
  seeds 1 s (2027-01-01).
- **Data and tools:** moves and clips from open libraries with the Animation, Object and Creature
  Studios (`docs/*_STUDIO.md`); the asset store (`docs/AGENT_ASSET_STORE.md`: 72 core props, 19
  materials, 437 clips); looks, water, volumetric light; three playable characters.
- **Controller first**: one controls table (`pav_ui::controls`), drawn prompts, D-pad menus, any
  pad, a TV's scale, touch; the DualSense's extras in 52in1.
- **On 52in1** (`docs/AI_HUB.md`): one page plays every online mode and 25 challenges, couch co-op,
  the player's settings and saves, any language; `scripts/hub-check.sh` runs the hub's own check.
- Builds: one-file builds sent in chat, no hosted site (`CLAUDE.md`); Lite is frozen.

## Next
- **Gameplay and content:** add data (themes, levels, families, affixes, uniques, tree clusters,
  characters) and check it with the tools (`levelmap`, `see`, `campaign`, `turntable`,
  `animsheet`).
- **On hold (the user's call, 2026-10-17): roaming co-op** (`docs/COOP_PLAN.md`, stages C0-C6),
  between the user's own builds. The hub's shared-world rounds (2026-11-09) are built; don't
  start the plan until the user says.
- **Waiting on the user:** S3b's rigid-or-skinned verdict (the review page opens again and
  holds no verdicts yet, 2026-10-21: https://claude.ai/artifact/VjP2RUbwaSJ3ggXkrJJnQs); S4's
  and S5's other halves run as sessions in my-3dge and riftlight from `docs/handoffs/` (not
  started: my-3dge still pins Shardfall at `fa2dab6`).
- **Armed, not run** (`docs/AGENT_ASSET_STORE.md` §13): S6 phase-out at each change of the
  benchmark agent, and the triggers listed there, each with a small plan when it fires.

## Open issues
- Balance: the `campaign` bot, which shops and picks what suits its hero (`arpg/worth.rs`), is through levels 1-12 in
  20-34 game minutes and falls 0 to 9 times (the Wanderer and Kestrel 1.3 on average, Ysolde 4.7: three seeds each, 2027-01-01);
  at Hard 8-14 times, at Brutal 18-29. To depth 30 in 50-110 minutes with 7 to 22 falls. A hero nobody looks after falls a dozen times by level 12.
- Older known issues and limits: "Known issues and limits" in `docs/HISTORY.md`.

## Keeping this page current
When you finish something, write it up as a dated entry at the top of `docs/HISTORY.md` (what
changed, how it works, the decisions), then update the sections above. Keep this page under 60
lines: `pav_tools/tests/docs_limits.rs` fails past that, so move detail to HISTORY.
