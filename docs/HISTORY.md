# History

The full journal, newest first: what was built, how it works, and the decisions made along the
way. Search it when you need the background on something; don't read it whole. The current
state is `docs/PROGRESS.md`. The engine milestones (M1–M10) are in the middle of this file and
Shardfall's (G1–G6) at the end.

## Blows that count once, things worth saving for, and 25 findings (round ten) — 2027-01-01
Our own part:
- **The smith tempers** what one wears: up to the hero's level, each modifier up the tiers that have opened since, for the difference in price and more
  the deeper they come from (`Item::tempered`, `cmd::temper_price`). Gold had no use after level 12 (186,000 of it by depth 30, unspent); now the purse is in use down to depth 20,
  and a find one loves, with its power, goes along.
- **Fourteen more unique items** (38): a helmet, an amulet, a belt, something for bare hands, and eight for below the twelfth level. Every power of every
  one is tried in a fight of its own (`every_unique_does_what_it_says`), which only two of sixteen were.
- **"+1 projectile" made one miss:** two missiles parted for either side of the mark. One of any number goes straight now.
- **A wave strikes once.** Earthsplitter's pieces overlapped: whoever stood in it was struck twice, and at Brutal it was behind 55% of all falls. A blow that a monster has from
  the heroes warns for longer the heavier it is (`skills::warning`: 0.5 to 1 s).
- **What is said can be read.** All the townsfolk say was up for 1.1 seconds, whatever its length; words stay as long as they take to read (`Floater::life`).
- **26 lines nobody asked for** are out of the language file, and a test keeps it so (each is translated ten times).
- The measuring bot steps out of a mark when it can't roll. At Normal a descent takes 20-22 minutes and one fall, at Hard 24-33 and 3-10, at Brutal 28-40 and 11-16, at Nightmare 43-58 and 50-67.

Then Astra's (25 findings; the first and third we had found ourselves the same afternoon; all but the last one's wish for a boss generator held):
- **The ending could cover the town for good**: it was told only while one was on a level, and shown everywhere. It ends with the level it is told on.
- **Hard was counted twice** in what goes by a monster's own life (Molten, Burning: 16 times as much at Nightmare), was the hero's whose turn it was (friends were paid as at Normal), and did
  not hold for monsters made before the hero was known. It is the world's (`Game::hard`, `relive`, `by_life`).
- **Breaks in the line, the other way:** with the way back from the host cut, a guest's hero waited on their screen and walked on in the world: 13 metres in one
  picture when it was over. Who waits does nothing, here and there. What somebody else has taken is gone from one's hands on one's own screen as well. A host whose page is out of
  sight keeps the world on time, and so does a round played alone (`MAKE_UP`, `TimeControl::on_time`).
- **Music began after 7 to 21 seconds**: its first bar was made ready a little at a time. It takes 1 to 3 now, the track before plays on until then, and what is likely to
  come next (`next` in `sound/music.toml`) is there at once. Nothing steps back for an effect nobody hears.
- **Powers and passives that fought each other:** piercing took chaining away, two sources of one power counted as one (`powers::combined`), what eases every hurt eased a wound twice.
- **Shops:** Odo's boxes sold for more than they cost up to level 13; what is sold in bulk can be had back, and nothing is sold that is better than what is worn; no stronger brew for who is healed whole.
- **Records** nobody can read are left alone, however many there are, and a game on the hook that can make nothing of one leaves it alone too (`save::makes_sense`).
- **Chains of carriers** through doors; monsters' modifiers that change nothing for who has them; what one pays for a skill in life is nobody's blow in `campaign`.
- **Words:** blocking is of attacks; a bounty for a crowd says how long it waits, and begins anew on the screen too; the touch help follows the setting for automatic attacks; the heroes' cards say
  what they can do and not how they are animated.
- **For agents:** `game_cmd do=help` and every menu action in it (the compiler asks for a new one's name), `play side=true` (the level's heights as text), `play trace=N` (where a jump went), a
  message on each player's own part of a split screen, labels that stay in the picture, and what makes a jump in the guide.

## An end, a difficulty that stays, and what an outside audit found (round nine) — 2027-01-01
**The largest find of the whole audit came last, from asking who fells the heroes.** `campaign` tells now what hurt them, whose it was and
what was the end of them (`hurt_by`, `fell_to`), and one stalemate at a guardian's door led to this:
- **No missile spell ever struck a beast.** Fireball, ice shards and chain lightning fly level at chest height; spiders, beetles, lizards, wolves
  and slimes have the low body that lets them go under things, 0.66 m however large they are drawn, and the test for a hit asked for both. Half the
  families and most guardians could not be hit by a caster, since the first day (2026-10-01): the bot walked up to them, and a hundred campaigns
  were tuned around it. A missile strikes whatever stands on its floor now (`what_is_thrown_strikes_every_kind_of_body`), and not what hides under it. Ysolde's gift,
  which had been made so large to keep her in step, is a fifth of what it was. For the first time the three are even: 21 to 22 minutes to the end of the twelfth level and 3 falls
  each at Normal, 13 each at Brutal.
- **The blow that hurt most was the one nobody could see.** A monster that has a hero's skill had the hero's quickness: a stalker's blade dash struck 0.05 s after it
  began, without a mark. Every blow of a monster is marked now, and one it has from the heroes takes half a second (`skills::WARNING`; a monster's own keep theirs).
  Falls at Hard: 62 in six descents before, 40 after; the guardians are what fells a hero, not the crowd.
- **Shots in games on the hook** meet a character from the feet to the head, as large as it is drawn (they went by a ball at its middle: no head could be hit).

Of our own part besides:
- **The descent has an end.** Who beat the last of the twelve guardians was told "the way down is open", as after any other. Now the game says
  that it is done, in the player's own minutes, foes and falls (`hero::Done`), and then that the Depths go on. The hero's card in the Hall keeps it.
- **Difficulty** was a play-tester's panel (five buttons that didn't say which was on, seven sliders) and was forgotten at every reload. It is a
  choice of five now (`Hardness`), kept with the hero and so on every device, and a harder one pays: experience, gold and rarer finds. Trials
  and rounds are at Normal for everybody. The bot, two heroes, three seeds each, fell 0 times at Story, 1 at Normal, 11 at Hard, 24 at Brutal and 85 at
  Nightmare (before the two changes above). Screen shake is a setting.
- **The other heroes stand by the rift**, on the title picture too, and one goes in as them from there. They used to be found in town, after
  the first hour's choice was made. And the portal one comes by isn't offered until one has stepped away from it: "Travel" was the one bright
  button a newcomer saw.

Then Astra, sent to the newest code, the studios, slow machines, sound, 52in1's checklist, and to make a whole game with a clock running
(`docs/FEEDBACK.md`, *Tide Bell*: 8 minutes 27). 17 findings; 16 held and are fixed, one waits for 52in1 (the microphone: `docs/ESCALATIONS.md`).
- **A recording could pass for another**: the state's hash left out places that sleep. What was done in a room one had left didn't count.
- **A break in the line** of a shared world was worse than they saw: a guest's packet holds some twenty inputs, so after three seconds without
  word they were hundreds behind for the rest of the round, and their own hero stood still on their screen. The guest goes on from now when the
  line is back, the host lets the rest go and says so (`Tick::over`), and the hero glides to where the world has them: half a second after.
- **A dodge's direction**, again: two pictures between two ticks lost it as two ticks over a network had (`InputFrame::as_meant_by`).
- **Advice** was remembered without whose it was (Ysolde got the Wanderer's), and priced mana for who pays in blood. A friend's finds that
  the first player's full bag had no room for were weighed sixty times a second (1.4 ms a tick).
- **On one screen:** friends' cards under the goal and not over it; a game with fewer seats takes as many as it has; a guest's touchpad no longer opens the
  first player's map; a broken record is left as it is, and the new one goes beside it; a best from before the saves were named is carried.
- **What is said is read.** A bounty done as its guardian fell was wiped by the next level: 128 ticks, seen in none. It waits its turn. And what
  matters is heard: pain, a potion, a level sat 10 to 20 dB under a big fight; the rest steps back for them (`over` in `sound/sounds.toml`).
- **For agents:** `sim.carry` (an item or a character, through doors, in a friend's hands on their own screen; `games/carry.rs`); `said` in `play`; brief answers from `anim_edit`; rewinding goes back as long as it is held, however slow the pictures; a touch the
  browser won't let go of is no error in the console.
- **Left:** the plaza's cost on a software renderer (the page runs at 60 on a card and the quality follows the device).

## A look with a player's eyes — 2027-01-01
Our own pass before the ninth outside round: 52in1's checklist line by line, and contact sheets of every level's fights.
- **Play together** is in the pause menu. The hub asks that a game's own menu offers each way on one device, and ours only showed
  "Join" once a second pad was there. And a keyboard and one controller, what most desks have, could not play together at all: the
  first pad was always the first player's. They say what they have in hand now (`Input::keys_first`), and then every pad is
  somebody else's; friends join from that page as well. Games of the hook with `SEATS` have it too.
- **Ice** was a flat chequerboard, nearly white, which the lamps burnt out. It is a core material now, `MAT/ice`: cracks over deep
  blue, clouded in places (made in the format every prop uses; 6 of 6 cost units). The frost halls' stone was six times as bright as the other themes'
  under the same lamps, and is calmer. The fungal halls were green lamps on green ground with green monsters: violet stone and teal lamps
  now, and what lives there stands out.
- **Names keep out of the HUD** on a desktop as on a phone: the ways down were written across the guardian's bar, the map and the card.
- **Measured, and left:** is there too much walking? Two thirds of a descent are fights, and the quiet between them is mostly under ten
  seconds (three descents by the bot).
- **Covers** are two guardians' fights, staged and replayed by `pav` (`scripts/hub_covers.py`), and not what keys pressed by the clock happened to hit.

## What an outside audit found, round eight — 2027-01-01
Astra played the first ten minutes at five-second steps on a desk and a phone, all sixteen skills, the guardians of the Depths, built a
board game for two, and read the newest code. 22 findings, all reproduced, all held, all fixed.
- **Two things each better than the other** stopped the whole game: a friend on the same screen put one on, then the other, then the
  first, and the tick never ended (so did the shopping bot, 5,401 times). The estimate priced stats at the margin of what was worn, and a
  sword changes the prices. It compares wholes now: everything worn with the thing on, against everything worn now
  (`Worth::wearing`), one number for each, so what is better is better both ways (tests: no two finds of 360 are each better than the
  other). It sees wounds, echoes, storms and one element for all where the hero's skills have use of them: a chance to freeze is worth
  nothing to who deals no cold. 0.55 ms for a full bag.
- **The picture never glided.** A tick was stamped with the time the next was due, so every picture drawn before that showed the
  tick before, still: a 144 Hz screen had 60 poses a second, and every screen was a tick late. It has been so since the browser build.
  (`Clock::advance`; a test draws 1, 8 and 15 ms after a tick.)
- **A dodge goes where it was meant to.** Ticks that come together over a network are joined two to one, and the press went with the
  stick of the second: a roll to the side became one forward.
- **What is thrown stays in its mark.** A Multishot foe marked one line and threw three; missiles fly 11 m and the mark ended at 8.
- **Powers do what they say.** Two Avatars made poison of everything (1 and 3 are 4): one at a time now, and an old hero with two has the
  last. An aura's fire woke a worse one that had gone out, nineteen times its strength. A whirl stood still for a second
  when what quickened it wore off, and a quick weapon paid up to 15 mana a second for the 9 on the card. Stormcaller's bolts go by the
  spell that called them (a field's by a second of it); every melee skill has its echo, in the blow where it goes on as it strikes.
- **Who plays along at one machine.** A game where nobody walks could not be played by the second pad: each has a place of their own among
  what there is to take now, on their picture or with a ring in their colour on a shared one (`Pointing::by_pad`, `marks`; the
  template `pairs` seats four). A reset left them without a hero, and their pad without a way back in. The Cross that
  joins doesn't roll as well.
- **What the player is told.** Who fell reads what it was, whose, and how to come through it next time (`lines::fell_to`). A find on
  offer says its two best gains. The guardian's passive point is paid as it falls and said after its name: it went
  unsaid, for the message was wiped by going on. Messages wait for each other (`Game::words`). On a phone the town says where to go and marks that
  portal, the way down's omens and names are read whole at the edge, the map makes way for a guardian's bar, and what lies out of the picture
  has no label in the corner.
- **For agents.** `input` and `play take=` can be another player's (`seat=1`). `ui` named the keys of the device asked for before. A game's
  data is read again when any file changed, not only when the newest did. `campaign` counts gold in, gold out and minutes in town.
- **On 52in1** the best of a game opened in the pavilion travels with Shardfall's saves (`shardfall_<key>_save`), and its menu leads back there.

With it, of our own:
- **Gifts** (`gift` in `game/heroes.toml`): the three heroes were the same but for looks, and the spellcaster's own skills were starved of
  mana, so the estimate rightly made a spear fighter of her. Each is better at something now: the Wanderer learns faster and has more of a
  flask, Kestrel dodges sooner and is hit less, Ysolde's spells hit twice as hard, cost a quarter less, and her mana comes back at over twice the pace. (Six
  seeds each of eight gifts: less than that and she falls 5 to 7 times in twelve levels, with it 3; she casts in all of them.)
- **Choose for me** in the passive tree spends the points as the bot would (`GameCmd::Learn`), for who would rather play; a comparison says
  in a line what it comes to ("You are about 14% stronger").
- The bot gives ground for a moment when a spell's mana is about to be there, and no longer walks into claws for want of it.
- Twelve levels, three seeds each: 25, 20 and 34 minutes, 1.3, 1.3 and 4.7 falls. All eighteen moments on forty seeds: won each time, the wards 36 times.

## What an outside audit found, round seven — 2027-01-01
Astra was sent to the two other heroes, the Depths, a game of its own on the hook (a race, four beacons, without reading
the renderer or the window), all 48 rooms and the heaviest places. 16 findings; 15 held and are fixed, one was left.
- **Nothing lands outside its mark.** Toxic Rain struck up to a metre beyond the circle that warned of it, and its drops
  fell unannounced. An attack has one size now, whoever asks (`skills::sized`): the blow, the warning, the thumb's
  strikes on touch and the bot go by it. Kestrel's hooks reach 2.1 m and the screen believed 2.6: on touch she could
  swing for ever at somebody just out of reach.
- **What a thing is worth depends on who wears it** (`arpg/worth.rs`). Upgrades went by weapon damage for everybody, so the
  game told its spellcaster to carry a maul, and grew melee passives for her. Now each stat is weighed by what a little more
  of it adds to this hero: what their own skills deal in a second with the time and the mana there is, against how much they stand.
  (Round eight found where that went wrong.) It is behind the green
  frame, the find on offer, where a ring goes, what a friend on the same screen wears and learns, and the bot, which also looks eight
  points ahead into the tree.
- **The bot shops** (`Bot::shops`; `campaign town=false` for the old way): it kept a full bag from level 16 on and wore campaign gear in
  the Depths. Together with the above, over three seeds each: the Wanderer falls 2 times in twelve levels instead of 10, Kestrel 1
  instead of 9, Ysolde 2 instead of 16 (and needs 29 minutes, not 44). Nothing of the game's difficulty changed. So a hero who is
  looked after finds the campaign mild, and one who isn't falls a dozen times: as it should be at Normal. To depth 30: 7 to 22 falls.
- **Trials** were harder than we had measured: their hero came with thirteen passive points to spend, the bot spent them as it
  began, and no player does in fourteen seconds. They come spent now. All eighteen moments on forty seeds: won each time, the
  wards 36 times (they have a second more and one foe less).
- **Guardians of the Depths fight in five ways** and not one (`boss::generated`): with their brood, as a hunter, as a storm, behind ward
  totems that have to be broken, with two champions.
- **A world sent to a copy gone astray** went out at once, up to 720 KB in a frame, and 52in1 takes 640 in a burst and 66 a
  second to each: it goes in pieces over some seconds now, beside the ticks (`Host::send_world`; the test counts every second).
- **Omens** keep their word: a champion in every room, and the guardian burns too. Another hero starts afresh in the hall: without the
  last one's cooldowns, and without the way down that one chose.
- **The screen.** The level's introduction makes way for the first blow; the way down isn't offered while it is sealed, and says why; a
  guardian's bar and name keep clear of the hero's on a phone. Blows sound as hard as they are at any depth (from level 12 on all were at the top).
- **For agents.** `play log=true` gives the exact moment of everything while there is room for it; a room's camera that goes to and fro does so in
  captures; the sandbox's room is a download in a browser.
- **Left:** coarser round meshes would halve the plaza's cost on a software renderer. On a card it is 8 ms of a 1080p frame with nothing that
  stands out, and captures would no longer show what the player sees.

## Split screen, and a page that is quiet while nobody sees it — 2027-01-01
- **Split screen** was the last thing on the builders' list of what the engine lacks (`docs/FEEDBACK.md`). A game of the
  hook says `split` in its `screen`, and friends at one machine each have a picture of their own: two side by
  side (one over the other in a tall window), three and four in quarters. What each sees is what a shared world's players see on their
  own screens: the same moment with other eyes (`Sim::viewer`), so `screen`, `hud` and `sim.me()` need nothing
  new; those frames come beside the first player's (`RenderFrame::beside`). The view builds a picture for each with their camera,
  the game's own or one that follows them (`pav_view/src/split.rs`), and the renderer draws one after the other into its part of
  the window, each submitted by itself, for they share its buffers (`Renderer::render_parts`). Captures and `ui` show
  the same. Every pad moves and looks by its own camera. The starter has it as a rule (`split = true` in its level).
  - **Decided:** Shardfall keeps one picture for everybody (a couch's hack-and-slash is played side by side).
- **A page nobody sees makes no sound** (`web/index.html`): a phone in the pocket and a tab left open played the music on, while the
  game stood still. 52in1 now does this on phones for every game.
- Going back to the very tick a setting was changed at, and on from there, forgot the change (Codex, on #123).

## What an outside audit found, round six — 2027-01-01
Astra was sent to what had been looked at least (couch co-op, phones held upright, menus, the tools): 19 findings, all
reproduced, all held, all fixed.
- **What a friend finds stays.** A guest on the hero's screen wore a unique they had picked up, and it was gone when they
  went, and in no save while they played. What they come in is lent (`Item::lent`) and goes with them; the rest is the
  hero's, in the bag or the stash, and in the save all along (`Game::hero_kept`).
- **Friends on one screen.** Everybody is in the picture, from head to foot and clear of the bars, whatever the screen's shape
  (`CameraRig::take_in`, worked out from the edges of the view); who goes too far for that is back beside the hero. Gold
  between two flew to neither: it goes to the nearer. What either does counts for the hero's bounty, which stood still
  on the screen while they played together.
- **A phone held upright.** The stash and the shops covered the bag, so nothing could be put away or sold: there the two take
  turns under two tabs. The card of an item keeps its buttons in sight under however much there is to say. Touch buttons are
  pressed and held as keys are: a blaster goes on firing, and ducking on the run rolls.
- **What the game says is so.** The ring shown as better is worn in the place it is better than (one rule, `slot_among`, by
  `Item::score`); a comparison counts everything that comes off, and names it (a shield takes a sledge off: -51 a second);
  skills cost on the Skills window what they cost; Odo says from which level there is a unique to win; Wide Arc is wider
  (a test goes through every passive for one skill); the arrow in a level leads on from where the hero is, and not back
  past a rift; no slider goes below what the game allows (a hero with no life died for ever), and another difficulty holds at
  once for everybody there is.
- **For agents.** A recording never stops: at an hour its first half goes, and it goes on from the world as it was then
  (`Sim::recorded`; before, it stopped there and matched nothing); a character made with `spawn_character` belongs to the place it is made in, and sleeps with it
  instead of falling through its floor; whoever is teleported gets out of what they ride; `play seeds=` says the rules draw no
  chances only where they drew none.
- Blink lands on the ground and not a metre above it; who is left alone in a shared world is still reported to the hub.

## What an outside audit found, round five — 2027-01-01
Astra again, on what came of round four: 19 findings, all reproduced, all held. Two were found here while it ran.
- **Two zeros split a shared world.** A stick pushed almost straight up is -0.0 sideways on the copy it is pushed on and
  +0.0 on the others: the hero looked to -180 and +180 degrees, a dodge from standing went two ways, and the worlds
  parted for good. Every input is made plain where it enters the world (`InputFrame::plain`), for recordings too.
- **Copies that differ become one again** (`net.rs`): a guest whose hash isn't the host's says so and is sent the host's
  world as it stands, packed (90 KB in Shardfall, 7 in the starter), in pieces; it takes that up with the ticks run since.
  A second or two, and nobody else notices. Until now it was a line in the log.
- **Rewards and saves.** What a bounty for going down pays lay on the level one had left (in every build that had
  them); the first bounty is no longer fulfilled by arriving; a save with a hero of whom little is left is told apart
  from one who begins, and left alone.
- **Rounds.** Versus goes on to its end and isn't over when somebody is deep; who left at the last moment isn't ranked; a
  player not heard of for half a second stands still instead of running on; a trial that is lost never shows full marks.
- **Who falls to a guardian gets up before its door** (`LevelState::threshold`): each retry was 43 seconds through empty halls.
  At the far end of the hall, and who was after them has given up: in the middle of it, with the chase still on, the
  `campaign` bot fell half again as often.
- **The screen.** A guest's map and names go by their own hero, not the first; a ring is compared with the ring it
  replaces, the lesser one (`hero::slot_among`); what one puts down stays down; on a phone the kegs are aimed at where
  they are the goal, and a find's name keeps to the screen.
- **For agents.** Going back past a change of settings plays what was played with the settings of then, and its recording
  matches; `player` and `input` answer in a game where nobody walks; `audio_capture` hears from where the player is;
  `vary=` without seeds, fewer `players=` than play already and a slot given as a number are refused, refused and taken.
- Left: the microphone (`docs/ESCALATIONS.md`).

## What an outside audit found, round four — 2027-01-01
Astra played three campaigns, both templates and the network tests, and reported 18 faults, each with a reproduction. All 18
held when checked; all are fixed, each with a test that fails without the fix.
- **Stats that did nothing.** A level more of melee skills, or of all skills, did nothing for blows (`roll_damage` asked for
  it for spells only), and Thorns, on gear and in the tree, were read by nobody. A skill level does for a blow what it does
  for a spell; Thorns give a flat wound back to whoever strikes from close by, to the hero's credit. Two stats nobody
  offered and nothing read (`dot_inc`, `minion_inc`) are gone. Luck is larger than what that
  changes in the `campaign` bot's falls (6 on six seeds, 7 on nine, 12 after round five on the same nine).
- **Friends.** What strikes out of a player's turn (a burning trail, a storm) had no weapon for anybody but the first
  (`Game::profile`); two presses that a late copy joined into one tick were one press (`players::joined`); each has a loot
  filter of their own; gold picked up by a friend on the same screen stays with the hero who stays; music follows
  whoever listens.
- **Races.** A level's foes took their affixes and names from the run's random numbers, so two on the same seed met others.
  A level is made from its own seed alone.
- **Shots** of a game on the hook go as far as the first thing on their way, however fast (`projectile::meeting`): they went
  through walls and hit the farther of two. In Shardfall a piercing fireball struck each later foe with blow and burst.
- **A phone left lying won "Slaughter"** (112 of 95): with no finger on the screen for three seconds the hero stops striking by
  itself. **The mounds** are lost as soon as one wakes, and the way through them is one that wakes none (40 of 40).
- **For agents:** a recording knows who was against whom (`Act::Versus`) and is the same on any device (a message names its key
  when it is shown: `lines::marked`, `labelled`); `play take=10,999` that can't be done hasn't half happened.
- **Saves:** two purchases in a row are both written at once; a record that can't be read is put aside under another name
  before anything is written there, and a game on the hook that was only opened leaves its save as it was.
- No mana is said once a second; skills paid with life say so, and channelled ones by the second.
- Found on the way: a foe that comes alone stood 60 to 80 cm beside its spot, always to the same side, so mirrored
  stages were tighter than they were drawn; on levels 7 and 10 fewer than half the packs meant to be there find room
  (left: the balance is tuned on what stands there).

## Three ways down, each with its price — 2027-01-01
- **Omens** (`game/omens.toml`, `arpg/omens.rs`): a level ended in one exit, and the next one was the next one. From
  the second level on two smaller rifts lie beside it, each with an omen: The Crowded Way (half again the foes, half
  again the finds), The Iron Way (foes that won't go down, three times the gold), The Lightless Way... No menu: one reads
  them from across the room and walks into the one one wants. An omen is a record of factors on what a level
  already has (packs, rares, life, blows, pace, an affix for every foe, a mechanic, scarabs; finds, rarity, gold,
  experience), so a new one is a few lines of data. A bounty asks for them.
- Balance (`campaign omens=true`, the bot taking one at every chance, six seeds): all through, 37 to 52 minutes (26 to 44 by
  the plain way), 11 to 36 falls (4 to 16). One that gave every foe the frost affix froze the hero to death 23 times on one
  level and was dropped for lightning.
- Decision: rounds, challenges and trials keep the plain way, so what players are compared by is the same for all.
- **52in1's covers and its new way in**: `page.py --size 640x480 shot=title.jpg` makes the pictures it asks for, and the
  guide says how an agent puts a game there itself, with a key of its person's (`lib/hub/publish.md`, new today).

## Walls stop light, and an edit costs a tenth — 2027-01-01
- **Every light is stopped by walls** (`pav_render/src/walls.rs`). Only the nearest four lights with `shadows` had
  shadow maps; a lamp in a corridor lit the floors behind its walls, and pillars cast nothing. Now each light has the
  distance to the nearest wall in 256 level directions, worked out on the processor (microseconds a light, kept while
  light and walls stay) and compared in the scene shader. Walls are a level's blocks and solid decor a metre high and
  more that reach past the light; what ends below it or begins above it lets it pass. No difference a `bench` shows.
  Props, doors and characters still need a shadow map.
- **An edit to a game's rules compiles in 10 to 45 processor seconds instead of 145** (7 s on a busy machine, not 34):
  with line tables (`debug = "line-tables-only"`) a changed line had the whole of `pav_core` compiled again. The dev
  profile has none now; a panic says its file and line all the same. Turning off optimisation between a crate's parts
  (`lto = "off"`) saves as much but makes the simulation half again as slow.

## A run told in a page, and levels that say what is wrong with them — 2027-01-01
What the second newcomer stumbled over (`docs/FEEDBACK.md`, Hollow Light), checked and fixed.
- **`play bot=true log=true`**: what happened in a run, and when: each change of the game's `status`, each sound and
  word, close ones together until it fits in 70 rows; a clock and places are left out, and named. A 46-second game is
  4 kB. **`play map=true`**: the walkable floor, a letter a metre.
- **A level file says what nobody reads.** Every key was optional and an unknown one ignored; now it is refused, with
  its line and the nearest right name (`deny_unknown_fields`, `room::explain`), misspelt `[camera]` and `[view]`
  settings too (`params::refused`). `room_check` of a game's level lists the markers nobody can walk to (`apart`).
- **A glowing part lights as much as it is large** (`glow_light`): 20 cm across is a lamp of 4 m and up, eyes and keys
  only glow. Before, each lit a room.
- **The screen of a game on the hook is the game's**: its pause menu has resume, settings and its own controls
  (`Game::prompts`), no tools or plaza of the engine's; `say` goes under what it writes at the top; the press that
  picks a pad up counts on a title that has stood half a second.
- **Mouse look**: what the mouse does in the moment it is taken doesn't count, nor a leap out of stillness; a finger or
  a pad never asks the browser for the pointer.
- **A fixed block is measured as it is turned** (`nav::solids`): a fence shut off the square it would sweep.
- **Talk without end** keeps its last 400 syllables only, and `check.sh` gives way to the rest of the machine.

## Crowds that flow, voices, one's own eyes, and a second newcomer — 2027-01-01
What 24 agents said of this engine in their exit interviews (52in1's run matrix, November: in the page of
`my-game-matrix` on the hub), taken claim by claim against today's engine; and the tower defence again, by another
fresh agent (`docs/FEEDBACK.md`).
- **Crowds** (`character::weave`, `Near`). Characters were shapes to each other in rapier's controller: 60 pressing in
  on a hero took 9 to 14 ms a tick, more than a frame on many machines, and they pushed each other by their speed
  (raiders flew off a road at 24 m/s). They are upright and round, so they are circles now, worked out exactly:
  0.5 to 0.8 ms. Who walks gives way: two press 7 cm into each other and so push each other along, and those whose
  ways are against each other squeeze past to the right; without that a pack at a bend locks up like marbles.
  Standing characters and players stay firm: to block the way is part of the game. Hordes surround a hero now instead
  of queueing (18 of 20 within 2.5 m, where 10 were); their blows are an eighth lighter for it, and the `campaign` bot
  falls as often as before (10 times a game on 24 seeds, in 26 to 44 minutes).
- **Voices** (`pav_audio/src/voice.rs`): `wave = "voice"` is a throat, buzz and breath through four resonances, `say`
  spells what it makes, `size`, `breath` and `growl` whose it is. `SimEvent::speak(voice, line, pos)` says a line of
  any language as a murmur: syllables from its letters, a melody that falls at a full stop and rises to a question.
  Emberwatch's people speak their lines; each family of foes cries out as a pack notices a hero and as it falls
  (`cry.BODY.FAMILY`, or what is nearest in `sound/sounds.toml`), each boss as it comes; heroes groan at a blow that
  hurts. Checked by spectrum and level (the vowels ring where a mouth has them), not by ear.
- **One's own eyes, and over the shoulder** (`Camera::look`, `Screen::hold`, `Sim::over_shoulder`): who the camera is
  inside of isn't drawn, only their shadow (`flags::ONLY_SHADOW`); walls aren't cut away from eye level; shadows and
  fog centre on what a game's camera looks at; what is in hand is drawn near and small, so it goes into no wall.
- **A clip by name**: `sim.play_clip(id, "CMU/Wave_Hello", Motion::Gesture)`, `stop_clip`.
- **Packs that sleep** (`Brain::asleep`): they lie there until somebody is beside them, strikes one, or a mate is up.
  The challenge with the kegs is now what it says, and one pack in six of the descent is found asleep.
- **A brood is called in sight of a hero only.** Summoners rooms away sent theirs without end (1,209 kills in 18
  minutes of one level); jammed corridors had hidden it.
- **Nobody is born in a wall** (`Sim::room_beside`), and a monster that is in one gets out: a brood's youngest sat in
  a pillar, falling for ever, and the bot threw fire at it until the clock ran out.
- **The bot** goes round what hides the last foe of a challenge (the scarab: 18 to 40 wins of 40).
- **For those who build:** `play vary="slime_speed=0.4,0.9; lives=1,3"` (60 games in 0.7 s, no build);
  `page.py .. bot=300 shot`; a run's score in a sweep; `play ticks=` without the bot lets time pass;
  `room_check` reads a game's models; a mistake in a level quotes the template's line for that field; a level needs no
  `entrance`; buttons take a key's name ("1", "q"), stay clear of the touch pause button, and the pad starts nearest
  the middle; `SimEvent::burst`, `Spawn::lasting`; a shot with no knockback counts every time.
- **A machine without our set-up:** the browser's target comes with the toolchain, `build-web.sh` installs the
  wasm-bindgen it needs before it compiles, `page.py` finds its Playwright or says how to get it, and
  `START_HERE.md` no longer has everyone build with four jobs.
- Codex on #117 and #118: a fire that burns out as it fells its target gets the kill; a call that failed leaves a changed
  setting to be recorded; no buttons of the last game.

## Where an agent's hour went — 2027-01-01
Two agents of one model had one brief, a tower defence in one page: with the engine it took 61 minutes and 345k
tokens, without it 11 and 191k (`docs/FEEDBACK.md`). The timeline of the 61: 9 thinking and writing, 51
waiting. So the work went into waiting, and into what was read and written to get a click into a game.
- **A page to try an edit in: 9 seconds instead of 55** (`build-web.sh --quick`: a profile of its own, `page`,
  incremental; packed at gzip's fastest).
- **`scripts/page.py` plays a page in 7 seconds, at 60 frames a second.** Our page on browsers told agents to draw
  in software, a frame a second; on the graphics card it takes other flags, which the hub's checks here had had
  for weeks and nobody had written down. Clicks, taps, keys, a controller; the words on the screen with their
  places (`shardfallHub.read()`), pictures, errors, requests.
- **Bot games run side by side** (`games::sweep`, in `play seeds=` and the tests to copy): forty in a quarter of a second.
- **Things to take** (`Screen::button`, `button_at`, `spot`; `raw.taken`, `raw.over`): a game says what can be
  clicked and gets a number back. `pav_ui::pointing` draws them, finds them under a mouse or a finger, and goes
  through them with the pad, which has no pointer: the nearest that way, Cross takes. A key can take one, a bot
  does alike, the tools do by name (`play take=Build`), the wire carries it. In the headless tools a click on
  the open world is a click there too.
- **Levels where nobody walks** (`player = false`): no character, no stick on a touch screen, the camera over the
  middle. **`pairs`** is the template for them, 250 lines, beside `starter`; not a tower defence, so that the same
  brief can be given again.
- **A game's own models** (`Game::MODELS`, `GAME/<key>/<name>`): props in the library's format in a file beside
  the game, in every build; an edit shows at the next `load`, and the library's checks and previews work on
  them. Until now a new game could ship none.
- **`api`** answers what a game can call, from the source as it is (signatures, documentation, one item whole):
  290 KB of source were read for that. What it showed without documentation got some.
- Smaller: `sim.pop` (a word that floats up), `Screen::ring` (metres on the ground), `sim.put`, `set_rotation`,
  `InputFrame::toward`, `Color::mix` and `to_hex`; a level's settings as tables (`[view.light]`); **a new game's
  player has empty hands** (every one threw the demo's bombs at F or a click, and had its aiming disc on the
  floor); a movement key tapped within a frame is a step.
- The guide (`docs/MAKE_A_GAME.md`) begins with what each answer costs, and its snippets were compiled.

## Every press counts, and a session that survives — 2027-01-01
The first outside auditor's second round: 22 findings, each run again here. 21 were as described and are fixed;
one is the user's to decide (`docs/ESCALATIONS.md`: 52in1's microphone rule). Looking for the cause of one
often showed something bigger beside it.
- **More than half of the skills asked for in a swing never came.** (Found beside "auto-attack overrides a
  held skill".) The main attack repeats while its button is held, on a phone nearly always, and a press of
  another skill was heard only in the last 45% of a swing: 58-61% of them were lost, measured at every
  tick of one. Now a press waits for what is under way, and the main attack gives way as soon as it has
  struck (`skills::gives_way`): none is lost, the longest wait is 0.22 s, most start on the next tick. A
  skill asked for in a roll waits for its end; a channel that waited goes with its button; the same skill
  again early in itself doesn't count, or a tap too many would do it twice.
- **Couch co-op: presses and smoothness.** What players two to four did went to the world as a job of its own
  each frame, which overwrote a press no tick had seen, and showed the world anew with it: nothing was
  blended between two ticks any more. It waits beside the first player's now (`Shared::steer`), and a job
  (a save every second, too) leaves the picture gliding.
- **Saves.** What the storage refuses is kept and stays the player's in every scene, is tried again each
  second from wherever they are, and they are told. Steps forward are written at once. A new hero replaces
  the one that is played, not everyone in the hall, and nobody starts anew from a trial.
- **Rivals.** Versus stays versus on the next level; fire and poison count for who laid them on. Guests
  in a full game of the hook were 506 ms behind and are 222: the newest ticks go in every packet, the older
  ones a stretch at a time. A guest hears their own swings at once, and those of whoever stands beside them.
- **On screen.** By touch the end of a run has two buttons; a trial's goal stands between the bars and the
  buttons; in a crowd the life bars of the nearest are drawn, not all over each other; no portal's name over the
  level's. The clock on a skill's button threw black spikes across the screen as it ran out (its wedge was
  drawn with soft edges). Bits of monsters began inside each other and the hero and were thrown out of both,
  some at 400 m/s: they meet the ground and the walls only (`physics::BITS`).
- **For agents.** A tool that says no has changed nothing: not the world, the settings or the recording
  (`Sim::before`, `undo`). Looking changes nothing (`hero` did). **A panic ends the call and not the session**
  (`pav_tools::panics`): the answer says where it was, and the world stands at the beginning of that tick.
  An argument a tool doesn't know is refused with the nearest it does (`capture widht=640` used to
  answer as if nothing were wrong), and so is an unknown name, in the data files too (`issue::unknown`).
  `room_check` has the game read its level (`games::try_level`), so a misspelled rule or `lives = 0` is
  found there. The examples in the guides are run against the tools by a test.
- **Going back to a tick** is to the world after what was done at it, always: with a snapshot of that tick
  it was, without one it wasn't, and the recording had it neither way.
- The campaign bot is through the twelve levels in 25-43 minutes on twelve seeds of twelve (29-49 before its
  skills came when it asked).
- Smaller: a saved level's walking grid is there for the first tick (a bot went another way); what changes hands
  is numbered anew (the smith sold another item back); a hero's first skills can be put back; a bounty is for
  what can be reached; a lit bomb stays where it was; a held key drinks one potion; Create and Options
  together are 52in1's on every pad.

## A page a third lighter — 2026-12-31
Everybody who opens Shardfall on 52in1 waited for 12.0 MB. Two things in it were for hardly anybody:
- **The agents' toolbox.** The Animation Studio in the page asked for its edits through the tools' registry
  (`tools::call`), and naming that registry linked every tool an agent has: importers, snapshots, reports,
  the whole world's serializers. A page now names the studios' own six (`tools::call_studio`), and has no buttons
  that write files: 22.3 MB of code became 15.3.
- **Chinese, Japanese and Korean fonts**, 4.5 MB of them, where 52in1 asks for the device's own (Languages v1:
  "don't bundle large fonts"). egui sets text from font files only, so the browser draws the letters that are
  lacking on a canvas and `pav_ui::traced` traces them into a font (marching squares, straight lines, 250 lines of
  Rust). Names in any script get their letters the same way.
The corner's prompts are readable on ice (their shadow was drawn in white), and in a crowd only names that don't run
into each other are written.

## New foes, each with a question — 2026-12-31
Ten families of monsters differed in speed, reach and life, and all had one answer: more blows. Five new
ones each ask for something else (`arpg/tricks.rs`).
- **Rimeguard** (it was there, its shield a decoration): three quarters of a blow from the front is stopped,
  none from behind or while it swings, and it turns slower than a hero gets round it. **Gravecaller**: raises
  the fallen of its band, each once, with half their life and nothing to give. **Lurker**: waits under the
  floor, a mound of earth over it; the ground bursts half a second after somebody comes near. **Fusewick**:
  a bomb that hops; down it goes off, and hurts its friends five times as much as the hero. **Gilded
  Scarab**: on three levels in ten; runs from whoever comes, sheds gold as it is hurt, leaves treasure when
  it is caught and is gone after 18 seconds.
- **They are powers** (`PowerKind::{Guard, Raise, Ambush, Hoard, Powder}`), so a family (`powers` in
  `game/monsters.toml`), an affix, a boss or a genome can have any of them. Families say how many make a
  pack (`pack`), who comes with them (`with`) and from which depth (`from`); two of them were special cases
  in the code before.
- **The first of its kind says how to fight it**, once per hero (`hint`, `Hero::met`): "Gravecaller: it
  raises the dead, so fell it first".
- **Four challenges more** on 52in1 and in the plaza's hourglass, two with verbs of their own (catch,
  sneak): 25 now.
- **Nobody stays wedged** (`character.rs`, `held`). On more seeds the campaign bot stood still on a frozen
  level, and so would a player have: between a wall and a low block, the round foot of a character rests on
  both, and rapier's controller finds no way out, on plain floor in two directions of eight, on ice in none
  (only a dodge got away). After six ticks of pushing for nothing a character is lifted a step, moved
  across and set down again, if it comes down on something flat or no higher than it was. Every character of
  every game has it.
- The bot itself also hung in two places: out of a corner and back in exactly a second, for good (no two of
  its tries are alike now), and into the same hole in a crumbled floor (it plans round holes now). Twelve
  seeds of twelve finish the twelve levels, in 29-49 minutes.
- `scripts/hub-publish.sh` puts a build on 52in1 in one step, and pushes nothing unless the commit holds
  the whole change and the hub's tests pass. (By hand, a path that was gone made `git add` add nothing, and
  the first commit for v12 only took v11 away. The next, a minute later, held the page, and the site went
  from one to the other.)

## The audit, round three: everyone in a party, and edits in six seconds — 2026-12-31
Gemini 4 Carbon read and ran the engine and reported 19 findings; each was run again here, and all held, three of
them only in part. A newcomer (an agent with only `docs/MAKE_A_GAME.md`) then built a game with boats, two places and
four seats in 22 minutes and wrote down what it had missed.
- **A party's others count** (`arpg/mechanics.rs`, `Game::{refresh_actor, member_of}`). Much of a level only
  knew the first hero: a war cry left everybody else at 1 life and no mana (their gear was forgotten when their
  numbers were worked out again), the map, shrines, gates, wells, pits and lanterns did nothing for them, and
  a kill by a keg or a totem paid nobody. Now each works for whoever is there, and a line meant for one
  player (`Game::tell`) is on that player's screen only.
- **A round ends when it is decided** (`round.rs`). A hook game went on after its result, and a guest could
  still change what had been reported. It is reported once and stands still; there is no menu of the game's
  own in a round.
- **An edit to a game's rules is playable in 6 seconds** instead of 48: incremental builds in the dev profile
  (`Cargo.toml`). Programs run as fast (2% at most). This was the longest wait in making a game here.
- **Cars that had stood for half a second never started again**: asleep to the physics, and the wheels don't
  wake a body. `Sim::stick_to(id, point)` is the stick a bot holds at the wheel: held straight at a point
  inside its turn, a boat circles it for good. Getting in and out comes after the game's `pre`, so a game
  can keep its players aboard.
- **The pavilion rests** (`Sim::rest_the_far`): figures farther than 36 m from everybody stand still (22 of 38
  at the start; a tick takes 0.2 ms instead of 0.6), and steps carry 16 m: 170 a second had been played on
  the plaza, where now there are 36.
- **Music** (`sound/music.toml`). The dungeon's calm parts had 70-90% of their sound under 150 Hz, where a
  laptop or a phone plays nothing: half now, with a middle of harp, lute, pad and flute. `meadow` is new, for
  light games. **`Game::ambience`** lets a game on the hook change its music and how much of it plays; the
  starter's swells as a slime comes near.
- **Screens.** The skill bar, the orbs and the map step aside for open panels; arrows, monsters' bars and
  messages keep clear of titles, clocks and the level's card; a phone's bag uses its height; in town an arrow
  points to the portal while it is out of sight; signs have real arrows (`scripts/fonts.py` draws them: Noto
  Sans has none). With Blood Magic the bar says what life can pay for (`Actor::can_pay`, one rule for the
  bar, the bot and the skills).
- **For agents.** `pav repl` keeps lists and quotes with spaces whole (`move=[1, 0]` was cut in two without a word)
  and names a word that isn't `key=value`. Captures show the corner's prompts as the window does; `camera
  preset=` and `camera_bench` work over a game's own camera; `goto_feature` says what a level has, and goes to
  its boss; `play versus=true`; `play seeds=` says when every seed went the same way; `audio_capture` finds a
  game's sounds without its scene.

Decisions:
- No crate of its own for the games: it would have saved a little more than incremental builds do, for a
  registry in every binary and the tests moved.
- Lava stays as it looks: it stands out from level 7's floor (the report had it blend in). What was unfair
  there was wind that carries into it: no lava lies in a wind now, nor 4 m down it. (Spikes do: they can
  be timed, and level 5 is made of the two.)

## Several places in one game — 2026-12-31
At least six of the 28 builders put several sets into one world (a house and its cellar, a shop, the scenes
of a story) and worked round the engine to do it: fog, light, camera and culling by hand for each.
- **`sim.add_set` and `sim.enter_set`** (`games/sets.rs`). Each place is a room file with its own camera,
  light, sound and `[params]`, stood 80 m from the last. Everybody goes at once; only the place they are in
  is built, simulated and drawn, and the others sleep as they were left, with what the game spawned in them
  (the same sleep as the pavilion's rooms). Going is recorded, so rewinds and replays cross doors exactly.
  `play set=cellar/door` looks at one from the tools. The camera cuts where what it follows jumps more than
  24 m, instead of flying there.
- **A vehicle wakes as it fell asleep**: since the last entry one rebuilt by its room's waking weighed what
  its volume said. One rule fits a body to its vehicle now, made or woken (`Vehicle::fit`). And the room
  editor saves routes in the room's own coordinates. (Codex found both too, in its review of #111.)
- **One graphics device per process** (`pav_render::gpu::Headless`). The test suite died now and then
  without a word: NVIDIA's driver crashed, always at the same address, when tests on several threads opened
  and dropped devices at once. The GPU suites run twice as fast for it.

## Rounds with one way, gear in one press, vehicles that follow the land — 2026-12-31
My own second pass, by playing (the `campaign` bot on ten seeds, captures, the builders' log).
- **Rounds on 52in1 go down and only down** (`arpg/round.rs`). Time running out in town scored a player
  as depth 0, and one player's "Town portal" took a whole shared world out of the level. There is no
  portal home in a round now, and the deepest level reached counts.
- **Better gear in one press** (`InvView::finds`, `GameUi::offer`). A find better than what is worn is
  offered over the skill bar for a while; the use button (G, D-pad right, a tap) puts it on. One rule
  (`items::upgrade`) says what is better, for the offer, the bag's green frames, the bot and couch
  players: a ring goes where the weaker one is, a two-hander counts what it costs the off hand.
- **Couch players grow up** (`Game::look_after`). They have no windows, so what they picked up sat in a
  bag nobody could open, and at level 10 they fought in the gear they began in. Their heroes are dressed
  for their level, spend their points and wear what is better; the rest goes to the first player.
- **Two traps in the levels**, found because the bot hung in them: where a room's wind and a corridor's
  overlapped they added up to 9 m/s against a hero who runs at 6.4, on the only way on; and a boss could be
  blown out of its room, or chase a hero out of it, and stand where it could not come back, with the way
  down sealed. Winds and belts that overlap carry as the faster one; a boss stays in its room, which no
  wind takes it out of. (The bot itself learnt to roll across spikes, to see holes in the floor, and to
  count the time it gives an item.) All ten seeds finish the twelve levels now, in 27-56 minutes.
- **Vehicles** (`vehicle.rs`, the new room `harbour`): a car's body lies as the ground under its wheels
  does, a boat, open seats whose riders are seen (and a second player beside the first), `Sim::drive` for a
  game's own steering, `Sim::drive_to` and a `route` in the room file for rivals, ferries and traffic, which
  find their way round what holds them. Nobody at the wheel, a car stands on a slope. What players ride is
  never cut open by the cutaway, and a vehicle weighs what its `mass` says (the "900 kg" car always
  weighed 380; the preset says so now, and drives as it did).
- **The `ui` tool taps**: on a touch screen `click=` presses the buttons round the thumbs too, not only
  windows.
- A lap counts only with at least half its gates (over the start backwards and across the finish was one).

## Several players in any game's world, and keys that reach it — 2026-12-31
What the builders' log still asked for most: a shared world was Shardfall's alone.
- **`Game::SEATS`** (`games/players.rs`). A game on the hook says how many can play in one world, and its
  rules go over `sim.players()`; the rest is the engine's. Online on 52in1 (`pav_app::{coop,net}`) every
  copy steps the same world with everyone's input, over a network that loses one packet in twenty, and
  a player's own character is played ahead: in Shardfall the hero alone, in a hook game a copy of its whole
  small world. `sim.join`, `leave` and `steer` are the same doors for Shardfall's party. More controllers
  join on one screen (`couch.rs`). The starter seats four: sixty lines, none of them about a network. In
  the hub's harness its others stand still in 0-8% of the frames (15 allowed) and a fifth of a jump a
  second (1 allowed). `play players=3 bot=true seeds=10` plays it headless.
- **Inputs carry the devices** (`wire.rs`): sticks, triggers, turning and menus, for games that read them.
- **A hook game owns its screen**: the pavilion's room card, key hints, number keys and developer keys
  stay out of it (on a page; where it is being made the function keys work), and a touch screen has the
  buttons the game names.
- **Keys reach the game wherever the page's focus is.** 52in1's check had passed while most copies of a
  shared world stood still: their keys went to the page's body, not the canvas, and "not measured" is
  no failure there. A player whose round began without a click had the same. The page passes keys on now.
- **Players of one world walk through each other** (`movement.players_pass`): four heroes began shoulder
  to shoulder, each in another's way.

Decisions:
- Playing a whole copy of a hook game's world ahead costs a second simulation step a tick on a guest: fine
  for worlds of this size, and no rule has to be written twice or marked as predictable.
- A check that says "not measured" is read as a failure from now on (`docs/AI_HUB.md`).

## The audit, round two: what an outside auditor found — 2026-12-31
gpt-6.3-astra read and ran the merged round one and reported 20 findings, each with a script that
shows it. Every one was run again here before anything was changed, and all 20 held. Codex reviews
pull requests again: eight more, all true (two of them astra's too).
- **What an agent sees is what a player sees** (`pav_view::place`). The window and the tools each put a
  place's camera and light on in their own way, and had drifted apart: Shardfall was seen from 15.5 m at
  56 degrees in the game and 18 m at 54 in captures; the trials' own camera (23 m, to show where to go)
  never applied in the game at all, so a player could not see the goal; a run's later stages kept the
  first one's light. One module does it for both now: Shardfall's camera (18 m, 54 degrees), its light,
  the place's file, what pads change, each coming off as the player leaves. A camera or a look setting a
  tool sets stays until `camera preset=default`.
- **Time travel an agent can trust** (`history.rs`, `sim.rs`, `tests/truth.rs`). A state file carries
  the settings, and a recording begins where one is loaded. What is done to a world besides the
  player's input is recorded with it (`history::Act`: settings, teleports, a loaded hero, other
  players coming, playing and going), so a party rewinds and replays exactly. The state's hash covers
  every block. `record_save` plays the recording at once and says when it doesn't match.
- **A scene keeps its own settings.** The app carried all of the last scene's into the next, so
  Shardfall ran on the pavilion's (6.0 m/s, stunned when hit), and so did every 52in1 round. Now only
  what someone tuned goes along (`Sim::tuned`, `retune`), and to a round nothing does.
- **Rounds.** A town portal no longer wins a trial; everyone racing side by side plays the same hero;
  a guest sees their own bag; a press between two ticks counts; whoever leaves a shared world, the
  rest play on; a tie on the clock shows the real standings; nobody rewinds or pauses a round.
- **Saves.** One that fails is tried again and the menu says so; a run's best is written as the page
  goes. (The saved hero was also read and parsed on every frame outside the plaza; now once a visit.)
- **Balance.** The bosses' life, at one level, went 7,250, 2,540, 1,360, 6,100 down the campaign: the
  first was the hardest. It now goes 2,270, 2,200, 1,650, 2,710, and the Cinder Wyrm strikes a third
  less hard. On seeds 1-3 the bot's level 4 went from 6-10 game minutes to 3-5, level 12 from 11-40 to
  5-7; all twelve take it 34-86 minutes by the luck of its finds (seeds 1-5). It had stood in a headwind
  on level 11 for hours, stopping to throw fireballs, and between the stones round a portal; it walks on
  now, the stones stand open on four sides, and `campaign` stops and says where it is `stuck`. The trials longer than a moment
  dress their hero for the level (`Hero::gear_up`): both boss trials went from 0 of 3 to 5 of 5 for the
  bot.
- **Screens.** The interface shrinks with a low window and scrolls at the larger menu sizes; a phone's
  banners, boss bar and labels each have a place of their own; the corner's prompts name only what
  works there.
- **For agents.** In the repository `pav` and the game read `game/` and `anim/` from disk like the
  rooms: an edit shows at the next `load` (it needed a rebuild, and nothing said so). The opening, the
  rift and the stations work headless (`ui open=title`). `audio_capture` follows the music and the
  listener as they change. The app plays a hook game's own `SOUNDS`. `round/<character>` is a scene.

Decisions:
- A recording takes acts, not a snapshot at every outside change: small, readable, and enough for
  everything the app itself does. `spawn` and `give` stay outside it, and `record_save` says so.
- The parity test of the materials asks for 99.5%, not 99.9: a pixel right on an edge falls to either
  side as a GPU rounds, and an NVIDIA card failed it over 178 such pixels of 65,536.

## The audit: a first minute, music, a game's own screen, rounds that never wait — 2026-12-31
A full audit of the engine, the game and the 52in1 page, and what came of it. 52in1's numbers said
where to start: 33 plays of v10 came to 31 minutes in all, so most players left in the first one.
- **Speed.** Far monsters sleep, still characters skip their move, frames draw only what they show,
  quality adapts on every device. In a browser, CPU a frame went from 21-44 ms to 3-5 (levels).
  `bench profile=true` shows where a tick and a frame go.
- **The first minute.** The title stands over the live plaza (`rooms/_plaza.toml`, evening light, the
  rift in view); a new hero goes from the rift straight into level 1, with an arrow to the next room;
  the town and every theme have light of their own; the camera stands at 54 degrees; the wall in
  front of the hero is cut away; menus, prompts and HUD fit any window.
- **Trials** (`game/trials.toml`): 21 short challenges, one after another at the plaza's hourglass and
  52in1's challenges. **Bounties** (`game/bounties.toml`): one thing to do at a time, paid at once.
  Four monster families, five uniques, thirteen props.
- **Sound** (`pav_audio` rebuilt): sounds and music are text, seven tracks whose parts come in with the
  fight, a reverb by place, volumes for each. `audio_capture` shows an agent what it made.
- **A game on the hook owns its screen** (`games/screen.rs`), camera, input, sounds, saves and rounds as
  data; the 28 games agents built here had each patched `App::frame` for these.
- **Rounds** (`docs/AI_HUB.md`): a shared world from inputs alone that waits for nobody, a player's own
  hero played ahead of it, ghosts between two reports; saves by the hub's standard. The hub's own check
  passes all 30 runs.
- **For agents:** the MCP server lists a core of tools and reaches the rest through one (`pav help` by
  family); warnings come with the answers; pathfinding knows steps and narrow doors; data errors name
  the nearest key.

Decisions:
- A shared world stays lockstep on inputs (its traffic is tiny and its worlds are exactly one); what
  changed is that nobody waits. Sending state instead would cost more and drift.
- Music is notes in a text file, not samples (doctrine 4), rendered once per note at 24 kHz and kept.
- A trial's and a round's hero is never saved (`Game::keeps_hero`); a save this build can't read is
  never written over without asking.
- The web page that goes out is built with the `web` profile (minutes, a tenth smaller); SIMD and
  wasm-opt gave nothing measurable and were left out.

## The map only where there is one (v10); v9 under a stand-in DualSense, a voice, WebKit — 2026-11-19

After v9 went on the wall, the checks that stand in for hardware ran again on it. In 52in1's own hub
at its newest main (`hub_live.mjs` with `--voice`): the light bar's colours and the right trigger's
weapon mode reached the stand-in DualSense as HID reports, with rumbles; the game reads the gyro
itself, so the hub leaves the right stick alone; nothing asked for the microphone before 52in1
allowed it, then `openMicrophone` once and the speaker once; leaving gave the trigger back (mode
0x05) and the light bar; and the voice recording's shouts were all heard (6 due over a loop and a
bit, 6 matched, none missed, none stray). Its first run logged 70 404s: the test checkout, moved to
52in1's newest main, had lost Shardfall's covers, which the wall asks for again and again; with them
back the run had none. `pad_check.py --dualsense` on the one-file page: 48 bursts, 47 shouts, 3 War
Cries, one `openMicrophone`, no `getUserMedia`, 294 gyro reads, the level and potion cues from the
speaker, no page errors.

WebKit 26.6 (Playwright's, with the iPhone 17 Pro profiles upright and sideways) has no
`navigator.gpu` on Linux, so the game shows its notice ("needs WebGPU ... Safari (iOS 26 or
later)"), laid out for both, with no page errors. Real iOS Safari 26 has WebGPU; only an iPhone can
show the game there.

Found on the way: the touchpad's press (and D-pad left, and M) toggles the big map, which only a
descent level draws, yet the bottom prompts offered "Map" in town and the Proving Grounds, the press
did nothing visible there, and the flag it flipped opened the big map by itself on the next level.
Now the prompt shows only on a level (`hint_prompts` takes `map`), the keys and the pad toggle it
only there (`App::has_map`), and the flag is cleared wherever there is no level. Touch already did
this (its map button shows only on a level). A test checks the prompt for the pad and for keys and
mouse.

The fix went onto 52in1 as v10 the same way v9 did (52in1 commit b7992edb): the session harness
passed all 21 runs on import, check-pages, hub-check --draws-only, the fill check (with WebGPU on)
fills wide, ultra-wide and square, v9's translations carried in with no line added or changed, the
game's date kept, a Fixes line in PATCH-NOTES, 52in1's 752 tests. The package's own frames show the
fix: no "Map" in the Proving Grounds, "Map" on level 6.

## On 52in1's wall: build v9 replaces v8; the final build checked in the browser — 2026-11-19

The build from #104 (main `07e9f9b`) went through the browser checks first, on the one-file page:
`pad_check.py` (the pause menu on a pad: Resume, a step down, Settings with PlayStation glyphs),
`touch_check.py` (a phone upright and sideways: the touch card swiped away, two fingers, the bag
and its tabs to the tree, a window flicked shut, the menu and a flick; the Proving Grounds played
hands off, a melee hero's auto-attack reaching wave 2 and a ranged hero's auto-fire wave 4) and
`tree_browser_slow.py` (R1 lands on the tree's canvas; the stick zooms). No page errors.

Then onto the live wall by 52in1's procedure (`docs/adding-a-game.md`), as v8 was: v8 removed,
`hub-package.sh --build v9` (catalogue checker: 124 checks), v8's nine languages carried into the
page with 52in1's own helpers (`gameBlocks`, `withTranslations`), `pnpm ingest` with SwiftShader's
WebGPU (its session harness: may be dealt, every run passing: parallel 1-2, ghost 2-4, shared-world
co-op 2-4 and its server, versus 2-4, moments 1-2, the host leaving, alone), v8's date kept, the
package's frames as the strip, check-pages, hub-check --draws-only, the one new line
(`tree.reset.confirm`) and Arabic's six missing `float.xp` forms translated with Haiku 5.5 medium
($0.014), 52in1's 752 tests, today's PATCH-NOTES line for Shardfall widened rather than a second
one, pushed to its main (commit 8bdc6285: its Workers Builds check passed, 52in1.com serves the page
with only the hub's companion script added to its head, and v8's address is gone). `fill.mjs` hides
`navigator.gpu`; a local, uncommitted copy that leaves it on, given the SwiftShader flags, finds the
game fills the window wide, ultra-wide and square. An earlier try at this import, under load from
other sessions' browsers, timed out in the three-player versus run and was discarded; this one ran
with the machine quieter.

Not checkable here, left for the user's hardware: a physical DualSense (light bar, adaptive
triggers, haptics, touchpad, gyro, speaker), a real microphone for the shout, and iOS Safari
(WebKit with an iPhone profile is the closest; the build needs WebGPU).

## Review of #103: where the pad lands on the tree and beside it, its first press, drags — 2026-11-19

#103 merged without a review. Twelve rounds of independent review followed, each with two to
four reviewers on different lenses, every finding put to two skeptics who tried to refute it,
most with harnesses driving the real `GameUi` and `PadNav`. They upheld 4, 5, 4, 1, 2, 1, 1, 4,
4, 2, 6, then 1 findings: the last a pick among the list's own stops that round eleven took
from the one best step anywhere (the pause menu beside a station guide skipped its visible rows). Some were older defects in the code touched; some came from the previous round's
fixes, which added flags (`alone`, then `returning`) to decide when the tree may ask. The final
rules are simpler:
- **Who decides where the pad lands** (`padnav::FOCUS`): `GameUi` clears the request at the start
  of each pass, and the panels ask again as they draw. The tree asks for its canvas, whatever the
  device, unless a panel drawn before it asked this pass, and not while a mastery's options are
  up. The Skills window's chooser asks for a card, and the Skills window for the row it was
  opened from, while the chooser is up and through the frame after it closes (`chose`, then no
  more). They are drawn first, so they win. The bag and the sheet never ask, so beside them, or
  beside an idle Skills window, the canvas gets the pad. A request for something another window
  hides lands the pad on the canvas of the window on top there, a Skills row under the tree on
  its canvas, and never on a button over it: in round six, at the menu's Large size, the
  "smallest item there" was Reset all. Found:
  - With the keys' P then K, the tree's request, written last, overrode the chooser's. It opened
    on its first card and went back to the wrong row (#103's regression).
  - P then a pad started on the Bag tab: the tree asked only once a pad was in hand.
  - With I then P, a pad landed on the bag's slots hidden under the tree.
  - After a mastery's options closed beside another panel, the pad left the tree; beside a
    Skills window whose chooser had been used once, the row's standing request took it (round
    four), even to a row hidden under the tree, where Cross clicked a node nobody aimed at.
- **Covered items** (`padnav::shown`): an item another window covers at all nine sample points
  (its middle, corners and edges) is neither a stop nor a landing place. Two panels the keys
  opened can overlap, and the ring sat on hidden bag slots or Skills rows while Cross clicked the
  window on top. A big canvas whose middle a window covers still counts, by its edges. The item
  the pad is on stays its own while something passes over it: in round five a toast (the Field
  guide's "copied") over the ringed phrase sent the pad to the row's go-there link, so the next
  Cross teleported.
- **A mastery's options** are a Foreground popup, as the skill chooser is. The D-pad used to step
  out of them to the tree's Reset all, where Cross refunded every node for gold. They ask for the
  option chosen, else the first free one.
- **Back on a canvas** (`PadNav::canvas_at`): when a dialog over it closes, the pad returns to the
  point it left (the mastery node), if the canvas's rect is unchanged. A rescale (the UI's size,
  a turned phone) moves the nodes, so then it goes to the middle.
- **Picking up the pad:** its first frame's presses only show where it is (`PadNav::seen`), and
  the next press acts. On the tree it starts where the mouse points. The pad's view can differ
  from the mouse's (a clamped zoom, the prompt row for the help line), and the first Cross used
  to take or refund a node the player wasn't looking at. The rule also stops a Cross still held as
  a menu comes up (the one that opened a vendor) from clicking its first item.
- **The pointer follows its item:** on an ordinary item the pad's pointer is the middle of what
  shows of it (its clipped rect) as drawn now. Picking up the pad swaps the panels' key prompts
  for glyphs, so the Skills window (anchored at the bottom) changed height and its rows moved
  32 pt. The pointer stayed where the row had been, and Cross clicked the gap or the next row.
  The harness showed it once it drew with the game's own style (`game_style`): the bare egui
  sizes had hidden it.
- **Lists on a pad** (rounds seven and eight). The right stick scrolls under a still pointer, as
  a mouse wheel does, and the ring is on whatever row shows under it. Over text or locked cards it
  stays on its row while that shows, then the pointer drifts on with no ring (`drifting`), never
  dropping to the window's first item. The stick's scroll goes to egui as a touchpad's
  (`TouchPhase` Start, Move, End), which egui applies at once: as a mouse wheel's it glided on
  after the stick let go, and the ring's row carried the pointer out of the list.
  - A list scrolls before the pad leaves it. A list's view is read from its scroll bar (egui
    senses it for clicks and drags while a list overflows: a thin strip down the view's right
    edge, as tall as the view), its left edge from its rows; a row scrolled out of sight has
    egui's clipped rect empty, its near side on the view's edge. From the item, or the drifting
    pointer, inside a view, the rows past its edge the way the D-pad goes are stops, scored as any
    step is, together with what shows inside the view; only when the list has nothing more that
    way does the pad leave it for anything outside (the stash's Sort under it, a title bar, the
    bag beside the stash, the pause menu beside a guide), however much text lies between (the
    station guide's sections, more than a screen apart).
    A screen may ask for a row out of sight (the skill chooser's card for a skill near the end).
  - Found on the way (rounds ten and eleven): rows scrolled up behind the portal's place buttons
    took the pad from them (reopened still scrolled, Down from Arena skipped Lab); rows a screen
    away were never stops; guesses at a list's extent by lining rows up let the bag beside the
    stash win, missed a lone last card in another column and copy buttons at odd places, read a
    window taller than the screen (the bag at Large) as a list, and found nothing while drifting.
    The scroll bar's view ends the guessing. Landing on a row that
    shows in part or not at all asks egui to scroll it into view: egui centres it in its own
    list (AccessKit's ScrollIntoView, as a screen reader asks), so the rows either side show and
    the D-pad walks a whole list both ways. My first reveal guessed a margin of 6 pt, the game's
    own row spacing, and left the next row at 0 pt: the D-pad stopped at the sixth waypoint and
    Up left the list (round nine). The scroll tests now draw with `game_style`.
  - egui lays a list out where it has scrolled a pass late (a row seen showing can be gone a frame
    later): the scroll counts as going on for two frames after the stick lets go (`settling`),
    and a row being scrolled into view keeps the pad for a few frames (`revealing`). A short
    flick had left the ring on the title bar's collapse arrow that way.
  - Found: in the stash and the portal's waypoints the stick stalled after 23-35 pt with the ring
    on a hidden row. In the Field guide a push carried the ring out and onto the title bar's
    collapse arrow. Over locked skill cards the ring stayed on a card that scrolled away. And the
    D-pad stepped onto hidden waypoints, where Cross travelled somewhere unseen.
- **Reset all asks first** (`tree.reset.confirm`): the first press says "Again to reset all
  (N gold)", and a second within 4 s refunds every node; on every device. Two rounds found a way
  for the pad to land on it by accident.
- **Drags** (`PadNav::grabbed`): a press made on a canvas is held until the button comes up,
  wherever the pointer has gone. A drag that crossed onto a tab never let go, and crossing a tab
  no longer lands on it.
- **Shift:** `release()` lets go of Triangle wherever the pad was. A held Shift stuck in egui and
  made a later tree click take a whole path.
- **Tests**, each failing on the code before: `padnav` (a drag lets go; back to the node; a
  rescaled canvas; the mouse's point; Shift; the first press only shows the pad; a covered item
  is stepped over; a toast leaves the pad where it is; the right stick scrolls a list to its end
  and back, and Cross takes the ringed row; short flicks reach the end and back; scrolling past
  text and locked rows; the D-pad walks a list down, and back up from its end, each row scrolled
  into view; a screen asking for a row out of sight gets it in view; no flick of 3-8 frames ends
  on a title bar; rows behind the place buttons never take the pad from them; a list running past
  the screen; across a screen of text and back; a list before the button under it; a list beside
  another window; Up while drifting goes to a list row; a lone last card in another column; a
  window taller than the screen keeps the pad on it; a list walks its visible rows whatever the
  window beside it offers), and an `OnPad`
  harness in `pav_tools/tests/game_ui.rs` that drives the real `GameUi` with the real `PadNav` in
  the app's order:
  - the chooser beside the tree keeps its place;
  - P then a pad lands on the canvas;
  - with I then P, the pad lands on the canvas, stays in a mastery's options and comes back to
    the node;
  - after the chooser was used, K then P, a mastery's options closed: back on the node;
  - the chooser closed with the tree opened over its row: the pad on the tree's canvas, for
    each of three rows at both the Medium and the Large size, and its next Cross refunds nothing;
  - Reset all asks before it refunds.

  The harness now draws with the game's style and can take a screen size.

  `TreeUi::show_mastery` opens the options for tests.

## The passive tree on a pad in the browser starts on the tree — 2026-11-18

Checked in the browser build (Chromium, WebGPU on SwiftShader, a pad in the standard mapping at
1920x1080): turning to the passive tree with R1 put the pad's ring on the "Bag" tab above it, so
the right stick moved focus instead of zooming (natively it zoomed). A pad picked up fresh with
nothing under the mouse started at the first item, the tab, and ignored the screen's request.
- **Fix:** the tree asks for its canvas (`padnav::FOCUS`) while a pad is in hand and no
  mastery's options are up, and `padnav` honours a request for a canvas even when the pad is
  picked up fresh (a button's request still waits, as before, so the mouse's place wins).
  Test: `padnav::canvas_focus_tests`.
- **Checked:** in the browser the stick now zooms out to the farthest rings and back; on a phone
  held upright, two-finger pinches reach the same farthest view. 52in1's `fill.mjs`, run on a
  local copy that leaves `navigator.gpu` in place, grades Shardfall "fills" at 16:9, 21:9 and
  4:3.

## On 52in1's wall: build v8 replaces v2 — 2026-11-18

At the user's word, the build was brought onto the live wall by 52in1's own procedure
(`docs/adding-a-game.md` in its repository): v2 removed, the v8 package imported (`pnpm ingest`,
its session harness at the door: may be dealt), v2's date kept, the package's three frames as
the strip, the game's 1,842 lines translated into the hub's nine languages with Haiku 5.5
medium ($0.85) and its description and controls with Sonnet 5.5 medium ($0.13), check-pages,
hub-check --draws-only, 52in1's 745 tests, a PATCH-NOTES line, pushed to its main (commit
d49d055a). The wall's tests caught a real gap: a game that plays in shared-world sessions must
carry `co-op` or `versus` among its tags, and #89 had swapped `co-op` out for `gamepad` and
`touch`; `web/hub.json` now has `action-rpg, loot, co-op, gamepad, touch` (five at most, so
`procedural` went). `fill.mjs` can't measure a WebGPU-only game: it hides `navigator.gpu` on
purpose, so it sees the "needs WebGPU" notice.

## The hero's panels as tabs: a phone reaches the sheet, the skills and the tree — 2026-11-18

Found while checking the passive tree on a phone: a touch screen could open only the bag (its
button); the character sheet, the Skills window and the passive tree had no way in (a pad turns
panels with L1/R1 or the touchpad, keys have C, K and P). A touch-only player could not spend
passive points or change skills.
- **Tabs** (`arpg_items::panel_tabs`): along the top of the bag, the character sheet, the Skills
  window and the tree, "Bag · Hero · Skills · Passives", the points to spend on the tree's tab
  in gold. A click or a tap turns to another (egui's temp data carries the request to
  `GameUi::ui`); every device gets them, so the screens stay the same (a pad reaches them with
  the D-pad too, and L1/R1 still turn). The bag shows none beside a shop or a stash; the tree
  shows none on a short touch screen (a phone held sideways), where its canvas needs the height
  and its X and the bag's tabs lead everywhere.
- **Checked:** `pav_tools/tests/game_ui.rs` (a phone: the bag's Passives tab opens the tree, the
  tree's Hero tab the sheet); `touch_check.py` in the browser, upright and sideways (the bag's
  Passives tab opens the tree; upright its Bag tab comes back); captures at 1080p on a pad.
  The game UI tests now take a lock: the device whose glyphs are drawn is the process's, and a
  test on a phone raced one reading the keyboard's.

## The shout ear on real voices, the tree's farthest view, auto-fire for a ranged hero — 2026-11-18

Two more workflows (a real-voice tester, a tuner and its independent check; a tree implementer,
a follow-up and reviewers: 8 agents, about 1.8M subagent tokens), then fixes and checks here:
- **The ear on real voices** (`docs/AI_HUB.md`, the microphone's Known limits): eight LibriVox
  readers and a LibriVox play (public domain) for talk, 61 shouts cut from 40 Freesound previews
  (CC0, CC BY 4.0), spliced in and played in Node and through Chromium's real capture; the
  audio and the harness stay in the git-ignored `.cache/voice` and `target/tmp/voice_test`. The
  ear before missed too many real shouts (+10 dB over the talker: 54% alone, 31% one every 10 s)
  though it never fired on real talk. Tuned: voicing 0.4 (rough voices), a cry judged against
  the bar it began at and kept out of the remembered talk (a shout no longer raises the bar for
  the next), one dip allowed, 8 dB of steadiness, a stricter first 8 s. Now +10 dB 69% alone and
  55% in sequence, +14 dB 85% and 83% (Chromium: 58% and 81% in sequence); `shout_check.mjs`
  80/80; no false shout in 75 minutes of real talk at the readers' level. Its independent check
  found rare false roars (a hot microphone, about one in 50 minutes; talk over a music bed that
  was playing when the ear opened; loud first words just after it opens): written down and left
  (a cap on a loud stretch's length fixed one and broke shouts over a bed). A stray roar casts a
  buff; a missed one makes the feature feel broken.
- **The passive tree's farthest view** (`arpg_tree.rs`): on a pad or a finger the view stops at
  the hero's rings: the main tree and, per sector wedge, the Astral rings out to one past the
  deepest the hero reached there, framed to fit; farther rings are faint outlines (the mouse
  keeps the whole endless field). Panning reaches every node the hero could take with their
  points, and a phone can drag its lowest nodes above the tap panel. Review fixes: near rings
  per wedge (one spoke deep no longer brings back every wedge's star rows); framed by what is
  near; the farthest fitted view centres on what is near (a sideways phone, a hero deep in one
  wedge).
- **Auto-fire for a ranged hero, live:** `touch_check.py` plays Ysolde with Fireball as her
  first skill hands-off in the Proving Grounds: auto-attack fires Fireballs at the nearest foes
  (explosions, a Fireball in flight, mana spent, the wave from 6 to 3). Auto-fire stays touch's:
  the standard says assists make up for touch and must not change pad or keys.
- Checked: tests 497 passed; clippy native and wasm32; fmt; `hub_live.mjs --voice` in 52in1's
  own hub (6/6 shouts, none stray; no microphone before it is allowed); `pad_check.py
  --dualsense` (41 shouts heard, 3 War Cries, 229 gyro reads, the speaker's cues, no
  `getUserMedia`); the tree's farthest view on a pad and a sideways phone for a hero deep in
  Fury's wedge.

## A shout heard through Chrome's own capture, the tree's overview, menus flicked away — 2026-11-18

The standard's open points that could still be closed here, by two workflows (implementers in
worktrees with two reviewers each, then a fixer and an adversarial tester for the shout ear over
two rounds: 10 agents, about 2.3M subagent tokens) and checks run here:
- **The shout ear** (`<script id="shout-detector">` in `web/index.html`, `scripts/shout_check.mjs`):
  the fixed "RMS 0.15" guess became an ear that weighs 20 ms blocks against both the room now
  (3 s) and this player's remembered talk (15 s of voiced blocks), and asks a shout to be loud
  (over 1.6 times the louder, and over 0.05 RMS), voiced (a pitch 70-500 Hz) and steady for
  0.25 s. 78 made-up cases pass (talk at three levels with pauses, a quiet microphone, music,
  coughs, laughs, breaths, the game's own sounds, muting, slow frames); shouts 4x over talk are
  caught 200/200. An adversary's second round still found limits (a shout needs about 0.4 s,
  about 3 s between loud sounds, a recurring tone can count, animated talk a stray roar every
  minute or two): left as they are and written down (`docs/AI_HUB.md`); Settings now says "hold
  a loud shout for about half a second".
- **Chrome's gain control** (found by `hub_live.mjs --voice`, which plays
  `scripts/make_voice_wav.py`'s voice through Chromium's real capture): 52in1 opens the
  microphone with `audio: true`, gain control on, and Chrome won't turn it off on an open track.
  It lifted talk's loudest blocks to a shout's level (0.22 against 0.20), and the ear heard 0 of
  6 shouts. The page now lets 52in1's stream go and opens the same device again with gain
  control off (echo cancellation and noise suppression kept); the ear then heard 6 of 6 shouts
  and nothing else, through 52in1's own hub. That reopen is the page's only `getUserMedia`,
  always after `openMicrophone()`.
- **The passive tree's overview** (`arpg_tree.rs`): level of detail by zoom. At the opening
  zoom and closer nothing changed (captures byte-identical); zoomed out, the start, notables,
  keystones, masteries, skill upgrades, the allocation, takeable nodes and search hits keep full
  strength, ordinary minor nodes shrink to faint dots, the Astral rings fade to their stars, and
  sector names (beside their roads, not on them: a review fix) mark the regions. The D-pad snaps
  only to nodes drawn big enough; the card still names any node under the pointer. The `ui`
  tool takes `tree_zoom=`. Search hits are kept per language and tree data (a review fix).
- **Menus and notices swipe away, live:** `touch_check.py` now also opens the pause menu with its
  button and flicks it closed, upright and sideways (no button under the finger clicked); with
  the touch card swiped away and the bag flicked closed. Aim assist and auto-attack: their
  touch tests pass (`touch::assist_tests`, `auto_attack_strikes_the_nearest_foe_in_reach`).
- Checked: `pad_check.py --dualsense` (47 shouts heard, 3 War Cries, 244 gyro reads, the
  speaker's cues, no `getUserMedia`); `hub_live.mjs --voice` in 52in1's own hub (6/6 shouts, the
  light bar and trigger reports, no microphone before it is allowed); tests 491 passed;
  `shout_check.mjs` 78/78; clippy native and wasm32.
- Still only a physical DualSense and a real voice can say how the gyro feels, how the speaker's
  cues sound and whether a real shout clears the ear; 52in1's live listing shows Shardfall's
  online modes once it ingests the new page (the hub's step).

## Shout to roar, auto-fire at foes, and Shardfall in real 52in1 sessions — 2026-11-17

The standard's last open items, built by a workflow (a mic implementer in a worktree with two
reviewers, and a session tester: 4 agents, about 0.9M subagent tokens), then fixed and checked:
- **The microphone, offered through 52in1's permission** (`pav_app::voice`, the page's
  `shardfallHub.shout`): Shout to roar. While 52in1 allows the microphone (`mic`) and the
  setting is on (its default then), a loud shout (RMS 0.15 for 0.12 s, then 1.5 s of rest) casts
  War Cry when it is on the bar and can be cast; the bar's button works as ever. Settings shows
  the row in 52in1 only: greyed with a line saying where 52in1 allows the microphone, or (with
  `micLater`) to open the game again; muted, it says so and hears nothing. The page asks
  `openMicrophone()` (never `getUserMedia`), only in a Shardfall scene with a hero (review fix:
  it opened on the plaza too), stops the tracks when off, and asks again when a microphone goes
  away (a DualSense unplugged; review fix). A shout presses War Cry again each frame for up to
  0.7 s until it goes off (review fix: one frame was lost mid-swing), and Blood Magic heroes
  (no mana) roar too (review fix). `hub:dualsense` adds `microphone`.
- **Auto-fire at foes** (touch, the blaster rooms): the blaster fires by itself only while
  something shootable is within 16 m (`Sim::foe_near`, `HudFrame::foe_near`); none near, it
  holds fire (it fired all the time before).
- **No controls guide in a 52in1 round:** the 25 s guide covered the life orb for most of a
  moment (each moment is a fresh page); the hub's card has said how to play.
- **Real 52in1 sessions** (`scripts/hub_session.mjs`, `docs/AI_HUB.md` "Testing"): two players
  through the hub's own session page, lobby, card, round coordinator, bridge and results. On the
  final build every round played to "finished", both copies loaded, each saw its mode, no errors:
  parallel, ghost (430/441 messages), shared-world co-op (478/469), versus (479/478) and moments
  on the local transport, and co-op (475/476) and ghost (425/422) over the real WebRTC mesh.
  Moments: the session bot (0.3-4 frames a second here) missed them, but the game's own bot
  clears champion, swarm and pack on seeds 1-3 without dying (`autoplay`).
- **Checked live:** in 52in1's own hub (`hub_live.mjs`) the frame has no microphone until it is
  allowed, the game asks nothing before, and once allowed asks `openMicrophone` once (and the
  speaker once); `pad_check.py --dualsense` (Kestrel, War Cry on her fifth button, L1): 49 bursts, 48 shouts heard,
  3 War Cries (the cooldown holds the rest), one `openMicrophone`, no `getUserMedia`, 259 gyro
  reads, the level and potion cues from the speaker. `touch_check.py`, upright and sideways: the
  "Playing by touch" card swiped away, two thumbs at once, the bag fitted and flicked away; in
  the Proving Grounds one tap and 50 s hands-off took the hero from level 2 to 3 through two
  waves (auto-attack). The touch use button by Hilda ("Trade") upright and sideways (`ui`).
  Tests of pav_core, pav_ui, pav_app, pav_tools: 487 passed; clippy native and wasm32.
- Not testable here: a physical DualSense (the gyro's feel, the speaker cues' sound, a real
  shout's loudness against the threshold) and real iOS Safari.

## Gears, the DualSense's motion and speaker, screens for the sofa, and 52in1's own hub — 2026-11-17

The controls standard's last named items, built by a workflow (three implementers in their own
worktrees, two reviewers each: 9 agents, about 1.8M subagent tokens), then integrated, fixed
and checked live here:
- **An automatic gearbox** (`pav_core::vehicle::Gearbox`, in `Vehicle`, serde default): five
  gears over 25/45/65/85/100% of the car's top speed, pulling 1.6/1.4/1.25/1.1/1.0 of its power,
  up at 97% of a band, down below 80% of the one beneath, a 0.13 s cut on each upshift, reverse
  from (nearly) stopped. Automatic on every device (the "Racing: auto gear changes" assist; pad
  and keys play the same in kind). Top speed and time to it unchanged (22.1 m/s; 95% in 2.8 s
  both ways); off the line it is quicker (25% in 0.35 s, not 0.58 s). A dial at the wheel shows
  the gear (`pav_ui::drive`, rim = revs through the band; on touch at the right edge 40% down,
  label never under 12 points); a short rumble on each shift. No engine sound exists: none added.
  Review fixes: a downshift drops straight to the gear the speed needs, without a cut (a car
  stopped by a wall went 5-4-3-2-1 with half a second of no drive); the brake held with the
  throttle, and a throttle pushing against the roll, get the old one-gear pull (first's 1.6
  out-pulled the brake).
- **Motion** (`pav_app::motion`): in 52in1, with a DualSense whose motion is allowed and the
  game's Motion aim on (default: as the player's 52in1 Motion aim), Shardfall reads `gyro` once
  a frame and turns the pad's aim (gyro x seconds x Low 1 / Medium 2 / High 3), on top of the
  stick; at rest the turn is an offset on the hero's facing that eases back once the controller
  is still for 0.4 s and no skill is held (review fix: the first version held an absolute aim
  that almost never let go). Turns under 2 degrees a second add nothing.
- **The controller's speaker** (`pad_fx`, the page's `shardfallHub.speaker`): with `speaker`
  allowed and the game's setting on, three synthesized cues (a potion drunk, a rare or unique
  picked up, a level-up) from the controller; for the player's own hero only (review fix: a
  partner's potions and pickups played too), a pickup counting from a label click's reach, and a
  speaker that comes back asked for a fresh node.
- **The microphone: never.** No voice feature; the game never calls `openMicrophone` or
  `getUserMedia`. `hub:dualsense` now names `light bar, adaptive triggers, haptics, motion,
  touchpad, speaker`. Settings shows Motion aim, its sensitivity and Controller speaker while a
  DualSense is connected in 52in1, greyed with a line saying where 52in1 allows what it doesn't.
- **Screens for the sofa:** the passive tree opens on its core (no Astral rings at first; zoom
  out for them), "points to spend" big and gold, the Search field and the legend only with keys
  and mouse; the Skills window is six big rows (glyph, icon, name, mana, a line) and a chooser of
  skill cards, no dropdowns; the bag's Auto-pickup is one button that steps through the levels.
  `padnav::FOCUS` lets a screen say where the pad lands. Review fixes: Circle no longer spends
  itself on a mastery window left from a closed tree, and the D-pad steps into a canvas (the
  tree) when nothing else lies that way, so a header can't trap the ring.
- **52in1's own hub, live** (`scripts/hub_live.mjs`, `docs/AI_HUB.md` "Testing"): the hub's Wall,
  Settings, frame host and companion from its repository, a stand-in DualSense for WebHID.
  Shardfall's light bar (#20c060, #ffb020) and R2's weapon effect (mode 0x25) reach the
  controller as reports; leaving gives the light back (the cabinet's #ffb43d) and the trigger
  lets go. The frame gets no microphone until 52in1 allows it, then `microphone` and
  `speaker-selection`; Shardfall never asks for the microphone, and asks for the speaker once a
  cue plays. With Motion aim on, the hub turned the previous build's right stick (to -0.50);
  the new build reads the gyro itself and the hub leaves the stick alone.
- Also checked: `pad_check.py --dualsense` (217 gyro reads, the potion cue into the speaker's
  node, no microphone), tests of pav_core, pav_ui, pav_app and pav_tools (482 passed), clippy
  native and wasm32.
- Worth knowing: `/tmp` here is a 9.8 GB tmpfs (RAM); it filled during this work (another
  project's tools leave 27 MB folders there). Builds and browser checks now run with `TMPDIR`
  on disk (`target/tmp`). Copying `target/debug` into a worktree makes pav_core embed the main
  checkout's `game/` and `rooms/` until `build.rs` is touched.

## Review of #95: sliders on a pad, the tree card, quick taps, the throttle — 2026-11-17

An adversarial review of #95 (a workflow: four reviewers by area, three skeptics per finding
trying to refute it; 25 agents, about 2.4M subagent tokens) confirmed 3 of 7 findings. The live
check of the first fix turned up two more; all are fixed:
- **Sliders were out of the pad's reach.** egui's slider rail only drags (no click), and padnav
  took only clickable widgets, so in Settings the D-pad skipped the sound-effects slider (its
  value box took the ring, and a click there types) and touch's "no flick on a slider" never
  matched one. Padnav now takes drag-only widgets shaped like a rail (wide, at most 64 points
  tall); thin strips that drag (scroll bars, a window's resize edges, under 16 points) are no
  stops at all, so Right in a scrolling menu no longer lands on its scroll bar.
- **The window has to count as focused for a pad.** egui hands keys to a focused widget only
  while the window has the system's focus; a pad player's window may not (a 52in1 frame never
  clicked, a TV browser, Xvfb): while a pad is in use the app tells egui the window is focused,
  so the D-pad's left and right move a slider.
- **A press shorter than a frame clicks** (Cross and Square in menus count their taps, as keys
  do): a quick tap on a slow TV frame was lost.
- **The tree's docked card is shown, not touched** (`interactable(false)`, tooltip order): over
  the nodes it covers it took the hover, so it blinked every other frame and swallowed Cross.
- **R2 at the wheel** acts past the car's own dead zone (0.1) and never asks less than the stick:
  a finger resting on R2 stalled a car driven by the stick.
- Rejected after checking: three readings of the unmapped-pad wrapper (axis order, hat axis,
  the script sharing a block with the 52in1 bridge).
- Checked: a real-egui test (the D-pad reaches a slider, Right and Left move it by its steps, a
  finger on it marks a slide, scroll bars and resize edges are no stops), and the native game
  on Xvfb with a pad script: Options, Settings, down to the sound-effects slider, three lefts
  took it from 100% to 70% with the ring staying on it.

## Any pad, the triggers at the wheel, cards that sit still, a phone's bag — 2026-11-17

The controls pass's last gaps, each checked live rather than only by unit tests:
- **Any controller** (`web/index.html`): Chrome leaves a pad it doesn't know unmapped (mapping
  `''`: a cheap USB pad), and gilrs in WebAssembly reads only standard-mapped pads, so such a pad
  did nothing. The page now reads it in the standard layout before gilrs sees it: buttons in
  order, the sticks from the first four axes, the D-pad from the hat switch (axis 9, or the
  buttons it has). Natively gilrs maps pads through SDL's controller database. Checked:
  `scripts/pad_check.py --unmapped` (a 12-button pad, the D-pad a hat on axis 9) opens the menu,
  moves the ring and takes Settings.
- **At the wheel on a pad:** R2 is the throttle by how far it is pulled (the stick steers; with
  the stick at rest the car keeps straight on), L2 brakes. The car has one gear, so there is no
  gear change to automate: a gearbox would be a new car, not a control (the goal's "if the
  automation is complicated, don't"). Touch keeps its full throttle while steering.
- **Cards that sit still on a pad:** the passive tree's D-pad hops to the nearest node in that
  direction (`padnav::SNAP_POINTS`, which any canvas can publish) instead of nudging a pointer 40
  points, and the node's card docks at the tree's right edge in body text. Items do the same:
  on a pad the bag's, the paper doll's, the smith's and the stash's item card docks beside its
  window, on the side toward the screen's middle, at the window's top (`item_card`); a mouse
  still gets it at the pointer.
- **The character sheet** reads at a distance: Life and Mana as big numbers with their
  regeneration, then Offense, Defense and Utility, each listing only what differs from a fresh
  hero (`character.offense` etc.); damage and powers follow as before.
- **A phone held upright:** the bag (8 across), the stash (10) and the smith's wares overflowed a
  390-point screen (the bag's first column off the left edge: egui's touch-sized 44-point minimum
  column width under 40-point cells). Item grids size their cells to the screen on touch
  (`grid_fit`), and the stash takes fewer columns rather than cells under 38 points.
- **Flicks:** a window flick counts when quick in time or within one frame (a slow frame no
  longer turns it into a drag), and never starts on a slider (`padnav::slider_at`): a quick
  slide of a volume bar no longer closes the menu.
- **Pad scripts** count as the device in use only when a step presses, holds or pushes (an idle
  step left the prompts on pad glyphs while a mouse was being tested).
- **Checked live:**
  - Mouse, native game on Xvfb driven by xdotool: a real click on Hilda's "G: trade" opened her
    shop and the bag; Escape opened the pause menu, the mouse rested on Controls, and the pad
    script's D-pad down then ringed Difficulty (the item after the mouse's, not Settings).
  - Touch, `scripts/touch_check.py` (CDP touch events, a gesture's events sent together as a
    phone delivers them), upright 390x844 and sideways 844x390: the stick and a held skill at
    once, the bag opening fitted, a flick closing it; no page errors.
  - DualSense, `pad_check.py --dualsense` (52in1's player settings injected as its companion
    script gives them; the Proving Grounds): the light bar followed life (`#20c060`, `#ffb020`,
    `#ff2a14`, `#401006`, dead `#300000`), R2 got the weapon trigger while its skill was ready,
    14 rumbles, the touchpad's press opened the map, and nothing asked for the microphone. The
    game uses no microphone or speaker, so there is nothing for the 52in1 permission to gate. A
    real DualSense and a live 52in1 session aren't available on this machine.
  - The `ui` tool at 1080p: the docked item card on a pad, the pointer card on a mouse.
- A quirk of the `ui` tool, not the game: right after `give`, the first reading lists no
  windows until a `step` runs.

## Text for the sofa, the mouse on the world, assists for a thumb, any pad in the browser — 2026-11-17

What a review of the controls pass found missing, closed:
- **Text at ten feet** (`pav_ui::game_style`): the game's windows used egui's desktop sizes
  (small print 9 pt). Outside the studios the text is now sized for a TV (small 12.5, body 15.5,
  headings 22, with `ten_foot_zoom` on top: body about 22 px at 1080p), so item tooltips, the
  passive tree's node cards and every window read from the sofa; the studios keep a desk's
  sizes, touch its own. The tree stays a graph: its words and prompts are what grew.
- **The mouse on the world:** a place's use prompt (Hilda's "G: trade", the stash, the portal)
  is a button now, so a click uses the place the hero stands by, as G or the pad's button
  does (loot names already were). Moving the mouse counts as using it: the item it points at
  is where a controller picks up (hover moves the focus), not only after a click.
- **A press acts once, on the frame it goes down** (the 52in1 guide's rule): in menus Cross and
  Square click at once, however long they are held or slow the frame (egui counts a press
  held past 0.8 s as no click, which a TV frame on a slow GPU easily is). The passive tree,
  a canvas, keeps hold-and-move to drag.
- **Assists for a thumb:** a skill aimed by hand turns onto a foe close to where the thumb
  points (`touch::assist_aim`: within about 15 degrees for missiles, 2.5 m of the landing
  point for ground skills); at the wheel of a car, steering is enough and the throttle stays
  full (the car has one gear: nothing to shift). The use button already pops up only when
  something is in reach, named for what it does (Trade, Stash, Travel, Descend).
- **Any pad in the browser:** `scripts/pad_check.py` plays the browser build with a virtual
  controller in the standard mapping (an Xbox pad by default) through the game's own input
  path: Options opens the menu, D-pad down moves the ring, Cross opens Settings. A pad the
  browser does not map (no standard mapping) reaches gilrs as raw buttons with no names: the
  game plays every pad the browser maps, which is what Chrome and Edge do for the common ones.
- **The Windows build** needs mingw-w64; this machine had none and no passwordless sudo:
  Homebrew's `mingw-w64` (user space) builds it (`scripts/build-windows.sh`).
- **Checked:** `pav_ui` tests (aim assist, a press clicking once, the pad picking up where the
  mouse points), `pav_tools/tests/game_ui.rs` (a click on a loot name picks it up, a click on
  the smith's prompt opens her shop with the bag), the browser build with a virtual Xbox pad,
  captures at 1080p (inventory, tree, character sheet) and touch upright by the smith.

## Prompts everywhere: the skills window, room cards, hints in a corner — 2026-11-17

The last sweep of the controls pass, found by looking at the game on each device:
- **The Skills window** named its slots "Left mouse, Right mouse, Q..." on every device: its
  slots are now the device's glyphs (□ △ ○ R1 L1 R2 on a pad), as the skill bar's are.
- **Room cards** (the pavilion) showed key names on a pad: a controller or touch screen sees the
  pavilion's controls in its own glyphs (`input::room_rows`); the room's own keyboard words stay
  for keys. The old text tables (`input::guide`, `game_guide`'s key and pad rows) are gone, and
  with them the line book's unused `controls.keys.*` and `controls.pad.*` lines.
- **Hints in play** sit in a column in the bottom right corner (the bottom row ran into the
  potion's label and the experience bar at 960 x 720); the pavilion keeps its row.
- Checked: the native game on keys (the corner column, the skill bar's keycaps and mouse
  buttons); the skills window read on a pad (Square, Triangle, Circle, R1, L1, R2); 52in1's
  harness passes its ten cases and the catalogue checker the package (122 checks, covers taken
  from the final page).

## Touch: the blaster fires by itself — 2026-11-17

A follow-up to the controls pass's touch assists ("automate common, low-skill actions...
Dual-stick shooter: auto-fire"). The pavilion's shooter rooms (the blaster: Bullet Hell) fire
by themselves on a touch screen while the thumb steers, under the same Settings switch as
Shardfall's auto-attack. Racing needed nothing: the drift car's throttle is how far the stick
is pushed, so the touch stick already drives it. Keys and pads are unchanged.

## Same-screen co-op: friends join on controllers of their own — 2026-11-17

The last part of the user's controls and 52in1 pass ("supporting all the multiplayer modes"):
52in1's catalogue lists ways to play on one device (`same-screen`, `split-screen`, `hot-seat`)
beside the online ones, offered from the game's own menu, each player on a controller of their
own. Shardfall now has `same-screen co-op 2-4`.
- **Joining** (`pav_app::couch`): every controller but the player's own is told apart now
  (`Input::extra_pads`; the player's own is the first not taken by a local player, and only it
  drives menus). One that has not joined shows "✕ Join" in the bottom right; Cross or Options
  there adds a party hero for it (`Sim::add_party_hero`, then `set_party_level` to the hero's
  level: Kestrel, Ysolde, then the Wanderer). Holding Options for a moment, unplugging the
  controller, or leaving Shardfall takes the hero out. Never in a 52in1 round or a moment.
- **Playing:** each local player's pad drives their hero with the game's layout
  (`controls::GAME_PAD`) through `Sim::set_party_input`, once a frame; the party's rules are the
  shared world's (monsters go for the nearest hero, kills count for whoever made them, travel
  takes everyone). A member's press now acts on one tick only (`member_inputs` clears it: a
  frame can span two ticks; online it changes nothing, the host sets inputs every tick). Use
  (trading, the portal) and the hero's windows stay the hero's.
- **One screen:** the camera centres on the living party and draws back as it spreads (up to
  1.7 times its distance); a player more than 15 m from the hero comes back beside them. A card
  per local player sits under the hero's line (their seat colour, level, life) and their name
  floats over their hero.
- **Decided:** same-screen rather than split-screen (a hack-and-slash's couch co-op, one camera
  on one fight) and no hot-seat (real time). Local heroes start fresh at the hero's level and are
  not saved; keyboard-only second players are left out (the hero's keys are WASD and the
  arrows).
- **Checked:** `pav_core/tests/coop.rs` (a member's press acts once, joining at the hero's
  level), `couch::tests` (a local pad plays the game's layout, never trades), pad scripts that
  drive more controllers (`pad=2`), and the native game under Xvfb with a second pad joining:
  Player 2's card, name and hero on screen with the hero's.

## Controller first: drawn prompts, D-pad menus, a TV's scale, the DualSense, touch upright — 2026-11-17

The second part of the user's controls pass: "Design the game around a PS5 DualSense (or any pad
the browser reports in its standard mapping) played on a TV at 10 feet. With keyboard and mouse,
it's the same game on the same screens... On-screen prompts follow the input used last:
PlayStation glyphs for the controller (with a Settings option to show Xbox glyphs)... Do not use
overly dense, web-style data screens. Tertiary: touch-only devices... portrait and landscape."
Not a redesign: the game's own controls stay; how they are shown, reached and felt changed.
- **One table** (`pav_ui::controls`): which pad button, key and mouse button does what, in play
  (`GAME_PAD`), in the pavilion (`ROOM_PAD`) and in menus. The input maps the pad with it
  (`input.rs` now names buttons as the standard mapping and a DualSense do, `PadButton`), and
  every prompt draws from it, so the two cannot disagree. Hook games get it too:
  `Game::prompts` returns `(action, what)` and the engine draws the glyphs (the starter's).
- **Prompts** (`pav_ui::glyph`): drawn shapes, not font symbols (the game's fonts have no ✕ ○ □
  △): PlayStation's coloured symbols by default, Xbox's lettered buttons in Settings, keycaps and
  mouse buttons on a keyboard, a D-pad with its arm lit. They follow the device used last. Lines
  write `{key:action}` and `t_rich!` draws it with glyphs inline (`lines::rich`; a right-to-left
  language keeps plain names). The skill bar, potion, map, world prompts, the plaza's buttons,
  window footers ("✕ Wear  □ More  ○ Close  L1 R1 Panels"), the hint bar and the guide panel use
  them; a glyph with no letters still says its name to the tools' text reading.
- **Menus on a controller** (`pav_ui::padnav`), for every egui window as it is: the D-pad or the
  stick moves to the nearest clickable item in that direction (read from the last frame's widget
  rects, the open windows only, a popup alone when one is open), a gold ring shows it, egui's
  pointer sits on it so hover, tooltips and clicks work as with a mouse; Cross and Square click,
  Triangle is Shift, the right stick scrolls, Circle goes back, a slider takes left and right as
  its keys, a canvas (the passive tree) gets a free pointer. The pad starts where the mouse was.
- **The pause menu** (`menu.rs`) replaced both the dense desktop menu (buttons, tools, dev
  switches, the scene list and the controls table in one window) and the touch menu: one column
  of big buttons, the same on every device, with pages: Settings (button prompts, vibration,
  sound effects, menu and HUD size, graphics, show FPS, language, full screen; auto-attack on
  touch; inside 52in1 a line that its own settings apply on top), Controls (the device's glyphs),
  Difficulty (and New hero), Engine tools, Developer (looks, tuning, rooms, feel, physics,
  reset, screenshot, every scene). Circle or Esc goes back a page.
- **Ten feet** (`pav_ui::ten_foot_zoom`): the UI is laid out for 720 and grows with the screen
  (1080p half as big again, up to three times), times Settings' size (0.85, 1, 1.2); the studios
  keep a desk's size, touch keeps its own scale. The character sheet shows a modifier only when
  it is not at its base (a new hero: seven rows, not fourteen with "+0%").
- **The controller's extras** (`pad_fx.rs`): short rumbles that say something on any pad that
  has them (the browser's dual-rumble, gilrs's force feedback natively; Settings turns it off,
  52in1 scales it); a DualSense in 52in1 (`window.AIHubSettings.dualsense`, each while allowed)
  shows the hero's life on the light bar (green, amber, red, a red pulse near death; the hub's
  glow outside the game), makes R2 stiff while the sixth skill can't be cast and a light click
  when it can, and turns panels with a touchpad swipe; the touchpad's press (button 17) opens
  the map on any DualSense. `hub:dualsense` names light bar, adaptive triggers, haptics and
  touchpad. Motion aim needs nothing: 52in1 adds the gyro to the right stick, which aims.
- **Touch**: both ways up. The page no longer asks to turn the phone or locks landscape (the
  camera already keeps its field of view across a tall screen); a quick sideways flick across a
  window closes it, as a tap on the game does (the passive tree, which pans, keeps it).
- **Decided:**
  - Prompts are drawn, not printed: a font with ✕ ○ □ △ for every language would be a binary
    asset to approve, and shapes read better at ten feet.
  - Menus snap a pointer to widgets rather than use egui's keyboard focus: egui's directional
    focus searches every window at once (the D-pad could jump from the bag to a loot label),
    and snapping keeps hover tooltips and right clicks working as they do with a mouse.
  - The game's own button layout stays (dodge on Cross, use on D-pad right): the user asked for
    standardization, not a redesign; menus and prompts follow the console conventions.
  - The trigger and light bar speak only through 52in1 (the game never opens the controller,
    as the catalogue requires); outside it a DualSense still rumbles and its touchpad opens the
    map.
- **Found on the way:** egui labels are selectable by default, so every label was a click
  target (and a stop for the pad): the game's style turns that off. `scripts/smoke-linux.sh`
  opened the game on WSLg's Wayland desktop instead of its Xvfb (winit prefers Wayland when
  `WAYLAND_DISPLAY` is set) and needed `xwd`, which this machine lacks: it unsets it and falls
  back to ffmpeg's screen grab. The passive-points nudge sat under the skill bar: it is above it.
- **Checked:** `controls`, `glyph` and `padnav` tests (one pad button per game bit and prompts
  that match it, labels by device and style, markers read as names, D-pad steps to the nearest
  item in line, a real egui window walked and clicked, a menu drawn a frame late starting on its
  first item); `pav_tools/tests/game_ui.rs` reads the glyph prompts; the native game under Xvfb
  driven by a pad script (Options, Down, Cross, Down, Down: the pause menu into Settings, the
  ring on the fourth row); captures at 1080p on pad and keyboard, and touch upright and
  sideways.

## 52in1: one page for every mode, moments, versus and the player's settings — 2026-11-17

The user asked for a pass making the engine and game compliant with every 52in1 protocol and
multiplayer mode (https://52in1.com/lib/hub/README.md and catalogue.md), alongside a controller,
prompt and touch standard (the next entries). The hub had grown since the last package
(2026-11-13): several online modes on one page (`hub:multiplayer`, `info.play`), moments
(2026-11-16), the player's settings and the DualSense (`window.AIHubSettings`, `hub:dualsense`).
- **One page.** `scripts/build-hub.sh` packs `target/hub/pages/shardfall.html` (no longer three
  pages, one per mode). Its head names `hub:multiplayer` `parallel 1-4, ghost 1-4, shared-world
  co-op 1-4, shared-world versus 2-4, moments 1-4`, `hub:players` 1-4, a goal per mode
  (`hub:session-goal-parallel`, `-ghost`, `-co-op`, `-versus`, `-moments`) and one `hub:moment`
  tag per moment; `hub:tags` gained `gamepad` and `touch` (dropping `3d`, the tag that said
  least) and `hub:controls` the pad. The page's bridge connects with every online mode the page
  names and the game builds what the hub dealt (`hub::Info::{moments, shared, versus}`).
- **Moments** (`pav_core::arpg::moments`, scenes `moment/<id>`): four short goals in the Proving
  Grounds with a fixed hero, the same on every copy (built from the round's seed and the
  moment's name): `pack` (defeat, 25 s), `champion` (defeat, 30 s), `swarm` (survive, 20 s),
  `gold` (collect, 20 s). The simulation decides the outcome (all down or all picked up clears
  it, a fallen hero fails it with no respawn, time running out clears only `swarm`); a moment
  drops no loot and has no portal. The copy reports `result({ won, time })` once and holds the
  world still; the HUD shows the goal, a draining time bar, what is left and the outcome, and in
  `gold` rings each pile and points to the ones off screen.
- **Co-op and versus.** The shared world plays as the hub says (`info.play`): co-op puts every
  player in one place in the standings with `won` (the party reached depth 4), as the protocol
  now asks (it used to rank co-op players by kills); versus ranks by kills, most first.
- **The player's settings.** The bridge hands the game `window.AIHubSettings` as JSON
  (`hub::settings`), again on its `change` event: the effects volume multiplies the game's own
  (Shardfall has no music); the hub applies master volume and vibration itself. No feature
  needs a permission (no microphone), so nothing waits on `mic`.
- **Tools.** `scripts/hub_check.py` plays 52in1's harness headless (any case, or the hub's own
  set for every mode the page names); `scripts/hub_covers.py` takes the covers (both Python:
  Node has no Playwright on this machine, Python has it). The checker and harness now come from
  `52in1.com/lib/hub/` (the old raw GitHub address of `ai-hub` answers 404).
- **Decided:**
  - Moments are the arena with one goal rather than stretches of the designed levels: every one
    opens straight into play, reads at a glance, and its set-up is a few seeded spawns. Tuned
    with `autoplay` on seeds 1-5: the bot clears pack 5/5, champion 3/5 (a champion two levels
    below the hero, guards at its level), survives the swarm 5/5 at 40-100% life (packs of six
    at the hero's level + 4 every 2 s); a greedy walk takes the gold in under 80% of its time.
  - Versus is the shared world's kill race (no player-versus-player damage): it costs nothing to
    build on the co-op world and gives the hub a competitive deal for 2-4.
  - No on-device mode yet: same-screen co-op is the next stage of this pass.
- **Checked:** `pav_core/tests/moments.rs` (the same moment on every copy, a fall fails it and
  stays down, survival clears only `swarm`, the gold in time, `web/hub.json`'s moment tags match
  the game's), `coop::tests` (co-op one place, versus by kills), `hub::tests` (the welcome's new
  fields and the settings). 52in1's harness passes all ten of the hub's own cases (parallel 1
  and 2, ghost 2 and 3 with the host leaving, co-op and versus 2 with a poor network and with a
  server, moments 1 and 2 with a poor network); the catalogue checker passes the package (116
  checks, build 2 of `shardfall` against the 2,915 games on the wall).

## The game opens in the Pavilion; Shardfall and the tools are places on its plaza — 2026-11-13

The user asked for the game to start in the demo world, with no menu: "let the player find the
actual game and all its functions through that... the big draw is the demo world and the
supporting tools and the game is really the icing on top."
- **Where it opens.** A plain start (nothing in the address, the command line or
  `shardfall.toml` names a scene, room or studio) loads `world`, the pavilion, after a short
  splash (the emblem and the name over black, any key, click or tap ends it sooner). The camera
  starts high over the plaza, every station in view, and comes down to the player as the splash
  fades (moving cuts it short). There is no start menu: the title screen is gone
  (`pav_ui::title` became `splash.rs` and `tools.rs`).
- **The plaza's stations** (`pav_core::plaza`, ten of them, each a key the window acts on): the
  rift into Shardfall (pillars, a lintel, a rippling pane under the emblem's three shards,
  north-west of the fountain); north-east the starter game, the room list and Language; south-
  west the Animation, Creature and Object Studios; south-east the field guide, tuning and looks.
  Each booth is a plinth with a glowing, lit piece (a figure, an egg, a cube on its corner, a
  turning token or globe...) before a coloured board, with a ring on the floor where the player
  stands. The simulation reports the station whose spot the player is on
  (`HudFrame::plaza`, only on the plaza and never in a game); the window draws each station's
  name over it, a welcome over the plaza's floor, and a card for the station the player is at
  (its name, what it is, and a button: E, the gamepad's interact, a click or a tap uses it).
  `pav_ui::plaza` draws all of it, for the window and headless, so `capture` and `ui` show and
  read it (`Drawn::plaza` names a station whose button was clicked).
- **What each one does.** The rift loads Emberwatch with the saved hero (its button says
  "Continue as NAME, level N", or "Begin the descent"); the studios open as from the old menu;
  starter loads the starter game; looks, tuning and the room list open their panels; the guide
  opens the field guide; Language opens a window of the page's languages (when the address
  names one, it says so). The pause menu keeps the tools panel, and its Title screen button is
  now **The Pavilion** (on touch screens too), which goes back to the plaza in front of the
  rift; so does Emberwatch's **Pavilion Gate**, which used to list the tools.
- **Words.** The station names, prompts, welcome and Language window are lines (`plaza.*`,
  with the tool names and lines the title screen used), so the first screen follows the
  language and the test languages; the title menu's lines left the book. `{key:interact}` is E.
  The 3D signs of the engine tour stay English (the earlier decision: the engine's demo).
- **Decided:**
  - The town stays the game's hub (smith, stash, portal, Hall of Heroes); the pavilion took over
    being where the player arrives. Putting the game's town into the plaza would have mixed the
    hero's controls and rules with the engine's rooms for no gain the user asked for.
  - A short splash stays (the user had asked for "a proper splash screen"); only the menu went.
  - The plaza is open sky, so the view's height cut (2.4 m over the player's feet, for roofs
    and upper floors) is off there: the rift stands taller than it.
  - Station names and cards are egui text over the world, not 3D labels: the renderer's font is
    Latin only, and the first screen has to read in any of the hub's languages.
  - The hub's first cover (`0.jpg`) is the opening view on the plaza now; rounds skip it all as
    before (a session opens straight into its round).
  - The splash and the opening view run on the clock, not the game's capped frame time: on a
    software GPU (a second or more a frame) the capped time stretched a 3-second splash past a
    minute. Frames that slow cut the camera down rather than glide.
- **After the merge,** Codex's review found three things, fixed in a follow-up: going back to the
  plaza from far out loaded it only after the player landed (`Sim::arrive_at` names it an
  interest point first; `world::arriving_at_the_plaza_from_far_away_lands_on_it`), going back
  from inside a studio left the studio open, and a gamepad could not work the Language window.
- **Checked:** the native game under Xvfb, driven by a scripted gamepad and the live bridge
  (splash, opening view, the rift into `town`, the gate back to the rift); the page in headless
  Chromium at 1600, 2100 and 1200 x 900 and in en-XA, zh-XC and ar-XB (the canvas fills the
  window, no console errors); `game_ui::the_plaza_names_its_stations_and_its_cards_open_them`.

## A title screen, the game in any language, and AI Hub rounds and package — 2026-11-09

The user asked for four things: a proper splash screen and start menu with the game first and
the engine's tools prominent there and elsewhere; the AI Hub's session modes (parallel, ghost and
"a proper shared world co-op", `lib/hub/README.md` in michaelcrosato/ai-hub); its languages
(AI Hub Languages v1, `lib/hub/languages.md`); and the game prepared for the hub per AI Hub
Catalogue v1 (`lib/hub/catalogue.md`), with its package handed in and its checker passed.
How the game meets the hub is `docs/AI_HUB.md`; its languages, `docs/LANGUAGES.md`.

- **Title screen** (`pav_ui::title`): a splash (the emblem and wordmark over the town, any key
  or click skips it), then the menu: Play (the saved hero's name and level), New hero, the
  engine's tools as a grid of tiles (the engine tour, the Animation, Object and Creature
  Studios, the starter game, Looks, the rooms, tuning), Language, Full screen and Quit. The game
  opens on it unless the address or `shardfall.toml` names a scene. The tools are also a panel in
  the pause menu (with a Title screen button) and a place in town: the **Pavilion Gate** north
  of the square (`SpotKind::Gate`), whose window lists them.
- **Lines** (`pav_core::lines`, the engine's; the game's book is `arpg::lines`): every word a
  player reads is a line under an id, in `game/lines.toml` (menus, HUD, help, messages, with
  notes, widths, names and a brief) or made from the game data (`skill.<key>.name`...), 1,794
  in all. `t!("id", blank = value)` fills whole sentences: plural forms by CLDR's rules, numbers
  written for the language, `{key:use}` the key for an action. A subagent converted the whole
  game UI and the simulation's messages (the HUD, every window and tooltip, nameplates, the
  townsfolk, shrines, bosses), building item and monster names from their parts at display
  time; a test checks every id the code names is in the book. The engine's own pause-menu
  entries are `dev.` lines: translation skips them and the test languages leave them as written.
- **Choosing and showing a language:** `?lang=` (the hub always adds it), then the title
  screen's Language menu (saved under `lang:` and the path, as the spec says; shown only when the
  address names none), then the browser's or system's languages, then English. A translation is
  the page's `game-translations` block; anything missing shows the English line. Fonts: Noto
  subsets per script in `assets/fonts` (`scripts/fonts.py`, pinned hashes; Latin with
  Vietnamese, Cyrillic, Greek, Arabic, Devanagari, Bengali, Ethiopic, Chinese, Japanese,
  Korean); the page carries them compressed and decodes only what its language and the
  players' names need. Arabic and Urdu lay out right to left: `lines::for_rtl_shaper` arranges
  each line for egui's shaper (numbers and Latin names kept in order) and the menus mirror. The
  test languages `en-XA`, `zh-XC` and `ar-XB` come from the English lines.
- **Rounds** (`pav_app::round`, `pav_app::hub`, `pav_core::arpg::round`): in a hub session the
  page skips the title and menus, builds the round's world from the hub's seed (depth 1, a fresh
  hero per seat, every level from the round's seed and depth: `Game::round_seed`), readies with
  no key press and holds still until the hub's clock reaches 0. Parallel and ghost report
  progress (depth x 1000 + kills) and the result; ghost copies send their hero's look once and
  its place and pose ten times a second, drawn as view-only objects.
- **Shared world** (`pav_app::coop`, `pav_core::arpg::party`): every player's hero in one world.
  `Game::party` holds the other heroes; each runs every hero rule by being swapped into the
  hero's place (`with_member`), so casts, pickups, deaths and respawns need no second code path.
  Monsters go for the nearest living hero (a flow field per hero), kills count for whoever made
  them, every hero gains the experience. The host relays inputs in lockstep: players send theirs,
  the host applies every seat's input each tick (a missing one repeats the last, never waiting)
  and sends the ticks in bundles; every copy replays them, with a world hash every two seconds to
  catch a copy that differs. A hub-run server with no player of its own hosts the same way.
- **What kept a round on time on the hub's test machine.** The harness loads up to four copies
  in same-origin frames on one software GPU, and they must all ready within 20 s. Three fixes,
  each measured: (1) the browser build polled the event loop (`ControlFlow::Poll`), and winit's
  web scheduler kept the page's one thread busy: a CPU profile showed the main thread full with
  the game idle. It now waits for animation frames once its graphics are up: 90% idle. (2) A
  copy waiting for the start only clears its frame. (3) Chrome's SwiftShader takes 0.5-1 s a
  frame whatever is switched off (shadows, effects and a fifth of the pixels changed it from 1 to
  2-3 fps), and 4-5 s for the first: so the round's logic now runs every frame and every 50 ms
  between frames (`App::tick_round`), and inputs, ticks, bundles and reports keep time when the
  drawing can't. With these, all 12 harness runs pass: the three pages at 2 players, at 4 with
  150 ms latency, 50 ms jitter and 5% loss, and with the host leaving; and the shared world
  with a server.
- **The package** (`scripts/hub-package.sh`): one page (`games/shardfall.html`, 16.4 MB: the
  shared-world mode, whose head the catalogue's tags fill from `web/hub.json` plus the model
  and effort given on the command line, never written into the repository), the emblem as its
  icon, and three covers taken by `scripts/hub-covers.js` (the title screen, the Proving Grounds,
  a descent level: 640 x 480, quality 58). It is handed to the user, not committed.
- **Decided:**
  - Co-op had been on hold since 2026-10-17 (the user's call, `docs/COOP_PLAN.md`); the user's
    request for "a proper shared world co-op" on the hub is this part of it. The plan's own
    co-op (free roaming, place owners, WebRTC between the user's builds) stays on hold.
  - Lockstep through the host rather than sending the world: one browser build, a seeded world
    and no clock make every copy's world the same, and inputs are a few bytes a tick.
  - Seats play the three characters in turn (Wanderer, Kestrel, Ysolde, Wanderer), so a round's
    heroes look different.
  - The passive tree's 5,445 per-node lines held 134 distinct texts: small and astral nodes are
    named from sector lines now (the book went from 6,493 to 1,753 lines before this entry's last
    additions).
  - The pages' fonts are decoded on demand rather than all at start: Chinese alone is 1.4 MB.
- **Known:** a subagent's git worktree shares `target/`, and pav_core's build script bakes its
  `CARGO_MANIFEST_DIR` into the embedded data: builds after the worktree's read the worktree's
  `game/` files until the build script reruns. Remove the worktree and delete
  `target/*/build/pav_core-*` (and the wasm ones) after merging one.

## Low cameras keep the ground; the plaza's wing signs stand still — 2026-11-09

The user played the browser build in the world demo and reported two things: the plaza's text
behaved oddly depending on the camera's turn and angle, and a camera turned down low showed
everything "all blue". Both reproduced headless (`set path=camera.tilt`, captures).
- **The blue was the front cut.** Below 30° of tilt the shader removed every fragment more than
  0.9 m in front of the player toward the camera, the ground included, so the sky colour showed
  through where the floor and terrain should be (creatures and particles hung in it). The cut
  now spares everything below the player's feet + 0.25 m (`Cutaway::keep_below`, `cut3.z` in
  `scene.wgsl`): walls and hills between the lens and the player still go, cut down to a floor
  plan, and the floor stays. The see-through fade follows the same rule; at low tilts it had
  been dithering a dark half-disc out of the floor in front of the player.
- **Zoomed far out and low, the blue was the fog.** Driving the browser build (right-drag down,
  then the wheel out to 120 m) still showed blue near the lens: the fog is centred on the player
  (opaque from 80 m) and hides where the world stops streaming, and a camera 120 m back looks at
  ground beyond it. `CameraRig::max_reach` now keeps a perspective camera within a set distance
  of the player along the ground (it comes in as it tilts low; the zoom setting is kept, so
  tilting back up restores it). The app and the tools set it from the view, 8 m inside the fog
  (`ViewSettings::camera_reach`: 40 m in the world demo); without fog (Shardfall) there is no
  limit, and top-down and orthographic cameras are never limited.
- **The text was the wing signs.** They were billboards up to 19 m wide, 1.2 m inside the plaza
  edge, turning with the camera: turned, they swung into the plaza walls and rooms; low, all
  four faced the lens at once and piled on each other; and any part within 9 m of the player
  lost its top to the height cut (everything 2.4 m above the feet). They are now fixed signs
  (`wing_signs` in `world.rs`): a dark board on the low wall either side of each corridor mouth,
  facing the plaza, one line per wing, leaning back 35° so they read from the default 62°
  camera and from a low one. Each top stays under 2.2 m, clear of the height cut; the board
  hides the text from behind.
- **`Label::lean`** (degrees, serde default 0): a wall label leaning back from upright.
- **Decided:** fixed signs rather than better billboards. Any sign that turns to face the
  camera can swing into geometry; a fixed, physically placed sign can't, and it is how a
  player expects a sign to behave. The mouse can still tilt the camera to 0°, which now gives a
  ground-level view.
- **Decided:** the camera limit lives in the rig, not the renderer, so mouse picking matches
  what is drawn; and it follows the fog rather than being global, so object previews (which
  frame big props from far off) and Shardfall's zoom are untouched.

## Vercel retired: the game ships as one-file builds — 2026-11-02

The user stopped deploying to Vercel. For distribution and testing they use a self-contained
HTML file kept up to date, and the Windows `.exe` and Linux binary already built here.
- **`vercel.json`** keeps only `"git": { "deploymentEnabled": false }`: if the Vercel project is
  still connected to the repository, no push builds, and without the file every push to every
  branch would. The build config, `scripts/build-vercel.sh`, `scripts/vercel-ignore.sh` and
  `.vercelignore` are gone. The Vercel project itself was left as it is (pausing or deleting it,
  and the old site at shardfall-eight.vercel.app, is the user's call).
- **`CLAUDE.md`**, "Builds for playing and testing", replaces "Deploying to Vercel": the three
  builds, their commands and paths, and the rule that after a merge that can change the game
  the agent rebuilds `shardfall.html` (`scripts/build-web.sh --single-file`) and sends it in
  chat, with the `.exe` or Linux binary when the user plays that one or asks.
- **Decided:** the builds are not committed. The HTML is ~10 MB of packed wasm that changes on
  every game change, so committing it would add that much to the repository each time; the
  file goes to the user through the chat instead.
- README, AGENTS.md, PROGRESS, DESIGN and the co-op plan no longer point at the site.

## Vercel: a merge to main deploys, and only when the game can change — 2026-10-27

The user unpaused the Vercel project and wanted merges to update the site while keeping Vercel's
cost down without losing quality or function. Asked in chat (the 2026-10-22 rule below forbade
re-enabling auto-deploys), the user chose: main deploys on merge, other branches never build,
and a merge that can't change the game skips its build.
- **Where the money went** (Vercel billing and deployment lists, read through the connector):
  Build CPU minutes and Deployment Storage; Fast Data Transfer and CDN requests billed $0 (the
  wasm is served brotli-compressed, 7.3 MB of 26 MB, and repeat visits get a 304). The project
  builds on the Basic machine (2 vCPU, $0.0035 a CPU-minute), so a ~6-minute build is about
  $0.04. From 2026-10-02 to 10-15 it built about 170 times, two thirds of them branch previews
  nobody opened, 23 on 10-14 alone. 167 builds are retained (~28 MB each, ~4.7 GB, about
  $0.47 a month; Pro keeps previews 180 days and production a year by default).
- **`vercel.json`:** `git.deploymentEnabled` is `{ "main": true, "**": false }` (a branch
  deploys if any matching rule is true, so only `main`), and `ignoreCommand` runs
  `scripts/vercel-ignore.sh`.
- **`scripts/vercel-ignore.sh`** (Vercel's Ignored Build Step: exit 0 skips): diffs
  `VERCEL_GIT_PREVIOUS_SHA` (the last successful deployment on the branch) against `HEAD` and
  skips only when every changed path is on a short list the browser build never reads: `docs/`,
  any `*.md`, `.claude/`, `.github/`, `pavilion-lite/`, `scripts/` (but not the build scripts or
  itself), top-level `crates/*/tests/*.rs` (not fixtures), `.mcp*.json`, `.gitignore`,
  `rustfmt.toml`. The list was checked against the build's real inputs: cargo's dep-info for
  the wasm and `pav_core/build.rs`'s rerun-if-changed paths, 465 files, none on the list.
  No previous deployment, a base missing from the shallow clone (it tries one fetch) or a failed
  diff all build. Tried on history: #70..#74 (co-op plan docs) skip; #68..#74, #77..#78 and a
  `vercel.json` change build.
- **Measured effect:** of the 45 merges to `main` from 2026-10-02 to 10-15, 30 would build:
  about 30 builds where there were about 170, roughly $1.20 against $7 at $0.04 a build. Since
  10-01, 24 of 61 merges change only skip-list files.
- **`scripts/build-vercel.sh`** sets `RUSTUP_TOOLCHAIN` to the pinned version after installing
  it. Without it, `rust-toolchain.toml` made every Vercel build also download clippy, rustfmt
  and the Windows standard library (~150 MB unpacked, ~4.4 s here) for a wasm build that uses
  none. Rebuilt from the same paths, the wasm and JS are byte-identical to before.
- **Not adopted, measured:** caching the toolchain, crates and `target/` under `.vercel/cache`
  (Vercel keeps that folder between builds). Locally on 4 cores a cold build took 231 s and a
  warm one 178 s with every file re-stamped as a fresh clone is: the workspace crates (pav_core
  first) recompile either way. The cache would be ~1.5 GB, Standard's limit, and restoring and
  uploading it eats into the 53 s. **Not adopted, reasoned:** `wasm-opt` (more build minutes to
  shrink transfer that costs $0 now); a bigger machine (CPU-minutes cost the same per core and
  the build is bound by one crate). **Left to the user:** a shorter Deployment Retention Policy
  (Project Settings → Security; the connector can't set it) would free most of the ~4.7 GB, a
  few tens of cents a month.
- Checks: shellcheck on both scripts, `vercel.json` against Vercel's published schema, the
  verification build above. Cost: local builds only, no subagents.
- **On Vercel:** the PR's branch push made no deployment. The merge (`35e587d`) built and went
  live in 637 s on Basic (about $0.07; the last builds before the pause, on 10-15, took 350 s,
  before `pav_ui` and the work since). Headless Chromium on the live site: the town boots in
  1.9 s with no console errors. This entry, a docs-only merge, is the skip step's live test.

## Vercel deploys only on request — 2026-10-22

The user turned off Vercel's automatic deployments: every build costs build minutes and every
deployment is stored and billed daily, and the user looks at very few of them.
- `vercel.json` sets `"git": { "deploymentEnabled": false }`, so a push to any branch builds
  nothing; the last deployment stays live.
- `CLAUDE.md` gained "Deploying to Vercel": the rules (deploy only when asked in the session;
  never re-enable auto-deploys, change `deploymentEnabled`, or deploy by the pause button, a
  deploy hook or the Vercel CLI) and the one method, the Vercel connector's `create_deployment`
  for project `shardfall` (team `michaelcrosato-1122s-projects`) from `michaelcrosato/shardfall`
  `main` to production.
- The project name comes from the 2026-10-01 deployment entry below: the Vercel connector was not
  connected to this session, so it could not be looked up there.
- README's CLI deploy steps were replaced by a pointer to that section; AGENTS.md's PR rule no
  longer mentions a paused Vercel status (there is none to wait on).
- Pushed straight to `main`, as the user asked.

## A session check: environment, hand-offs, stale docs — 2026-10-21

The user asked a fresh cloud session to check the environment, review unfinished plans and
hand-offs, update the docs and write a `/goal` prompt for what remains.
- **Environment:** as on 2026-10-18 (Rust 1.98.1, the Windows-gnu and wasm32 targets,
  lavapipe, Xvfb, mingw, Wine, wasm-bindgen 0.2.129, Playwright's Chromium). The start hook had
  built `pav`. `cargo build` and `cargo test --workspace` (462 pass, 2 ignored) are clean, and so
  is `cargo fmt --check`. `pav gpu` works, a town capture draws the HUD, and `play scene=starter
  bot=true seeds=3` wins 3 of 3. The wasm clippy check passes; with `-D warnings` it still fails
  on the three wasm-only `drop_non_drop` lints in `pav_tools`.
- **Open work:** no open PRs or issues, no other branches, and the branch matched `main`.
  - S3b's review page opens again and is in the user's artifact list. Its `verdicts` collection
    is empty, so the question still stands; PROGRESS and ESCALATIONS now say this.
  - The S4 and S5 hand-offs haven't run: my-3dge still pins Shardfall at `fa2dab6`.
  - Two test games on the engine were started today in their own repositories
    (`ac4-cco55-shardfall`, `gtav-cco55-shardfall`). Their evaluations aren't in yet; they
    feed `docs/FEEDBACK.md`.
- **Balance, re-measured:** `campaign scene=town seed=2 from=1 to=4` repeats 2026-10-19's level
  4 exactly (38.6 game minutes, 56 deaths against the Hollow King; levels 1-3 take 4.7
  minutes). Levels 1-4 take 5 minutes of real time.
- **Docs:** "Known issues and limits" no longer lists patched copies sharing a material row
  (fixed 2026-10-19).

## The campaign plays through level 12 — 2026-10-19

PROGRESS's open issue: the `campaign` bot stalled on level 7, the Molten Floor (seed 1: 36 game
minutes without the exit). Three causes, found by tracing the bot level by level:
- **The boss keeps to its room** (`arpg/mod.rs`): a level's boss drops its aggro when the hero
  leaves the room the way down is in, and walks home. One that chased the hero out stood
  against a wall wherever it lost them (beyond the flow field a monster walks straight at the
  hero), with the way down sealed and the bot waiting by it. A game fix, not a bot one: a
  player met the same sealed exit and an empty room.
- **The bot walks round rift gates** (`arpg/bot.rs`): its walks use its own copy of the level's
  grid with every gate blocked (1.75 m round it). A walk through one folds the hero elsewhere,
  often back toward the start; level 4 on seed 3 looped that way. The plain grid, then the room
  graph, stay the fallbacks when the copy has no way.
- **The bot walks round powder kegs:** kegs are solid but actors, which the level's grid leaves
  out, so the bot planned through them; on level 4 (seed 3) it pressed into three for the rest
  of the hour. The copy blocks standing kegs (0.9 m) too and is rebuilt when one goes up.
- **Checked:** `pav_core/tests/levels.rs`: `the_boss_keeps_to_its_room` (level 7),
  `the_bot_walks_round_rift_gates` (level 4) and `the_bot_walks_round_powder_kegs` (level 2,
  seed 24: the one trap a search of 535 keg clusters on depths 2, 4 and 6 found without the
  fix, and none with it; the test fails without the fix). Campaigns (`campaign scene=town
  from=1 to=12 seconds=9000`), every seed through level 12:

  | Seed | Levels 1-12 | Level 4 | Level 7 | Level 12 | Deaths |
  |---|---|---|---|---|---|
  | 1 | 114 min | 24.1 min, 30 deaths | 18.6 min | 43.3 min, 52 deaths | 116 |
  | 2 | 94 min | 38.6 min, 56 deaths | 8.6 min | 20.6 min | 97 |
  | 3 | 63 min | 20.8 min, 24 deaths | 9.3 min | 11.7 min | 43 |

- **Left open:** levels 4 and 12 are the bot's grinds: it dies, walks back from the start and
  wears the boss down (the boss doesn't heal). Balance, not a stall; PROGRESS lists it.

## The game UI through the tools — 2026-10-19

PROGRESS's open issue: the HUD, inventory, passive tree and touch controls were egui code in
`pav_app`, so the tools could neither read them nor see them in a capture (doctrine 2, 3).
- **`pav_ui`** (new crate): Shardfall's UI moved out of the app unchanged (`arpg_ui.rs`,
  `arpg_items.rs`, `arpg_tree.rs`, `touch.rs`, with `Device`, `touch_style` and the hook games'
  `game_lines`), so the window and the tools draw the same code. `pav_app` imports it.
- **`headless.rs`:** `Headless` holds what the window holds (`GameUi`, `Touch`, the device) and
  draws a frame on a fresh windowless egui context: three passes (windows size themselves from
  the pass before), animation and tooltip delay at zero, one point per pixel. A frame gives a
  `Reading`: every text with its top-left corner, sorted into reading order; the text on each
  window's layer (read from egui's graphics before the pass ends, so a HUD line under a window
  stays HUD), titled by its first line; the rest as HUD (drop shadows merged); and on touch the
  placed controls with their rects. `Overlay` paints the frame's triangles over a capture with
  egui-wgpu, on the capture's device and format.
- **Tools:** `ui` returns the reading; `open=` / `close=` (`all`) toggle the inventory,
  character, skills, tree and map, `device=mouse|pad|touch`, `width=`/`height=`, `hover=[x,y]`
  shows a tooltip, `click=[x,y]` presses what is there and runs its game commands (a tick each,
  as the window sends them), `image=true` draws the UI over the game. `capture` draws the UI
  whenever a game runs (Shardfall, or a `pav_core::games` game's HUD lines); `ui=false` leaves
  it out. `Session::render_ui` and `read_ui` do the work; `render` stays without UI (filmstrips,
  previews, `see`). `pav_render::capture::render_to_rgba_with` takes the overlay.
- **Decisions:** the UI's state (open windows, device) lives in the `Session`, so windows `ui`
  opened stay open for later captures; on the live bridge a session lasts one request, so there
  the tools draw the HUD from the live game, not the player's open windows. A fresh egui context
  per frame keeps readings independent of earlier calls (a window always opens at its default
  place). The pavilion's own HUD (course timers, pad notes, room cards) stays in `pav_app`.
- **Budget:** the MCP tool list stays under its 48,000 characters by trimming help text in
  `game_cmd`, `turntable`, `look`, `anim_preview`, `anim_edit`, `clip_import`, `mocap`,
  `creature_edit` and `animsheet` (mostly argument details the help repeated).
- **Checked:** `pav_tools/tests/game_ui.rs` (the town HUD's orbs, skill keys and townsfolk
  labels; the inventory and tree windows by title; a click on Sort sorts; touch controls on a
  phone-sized screen; a hook game's HUD lines; a capture's bottom band carries the HUD while the
  middle stays the game's). Looked at captures of the town with the inventory open and of a
  level on a phone with the touch fan.

## Patched copies draw their own materials — 2026-10-19

PROGRESS's open issue: copies of one asset whose patches bind different materials under the
same key all drew the last-compiled one.
- **Cause:** the view's material table keys an inline material by its owner and key
  (`BUILTIN/box#skin`) and re-packs that row in place when its content changes, so a live edit
  doesn't use up slots. Every patched copy of the stock box named the same owner, so they
  shared one row and each compile overwrote it.
- **Fix:** a patched copy owns its inline materials under its asset name and a hash of its
  patch ops (`PropInstance::owner`: `BUILTIN/box~<fnv of the ops>`), carried to the view as
  `PropFrame::owner` (was `asset`). Copies with the same patch still share a row, and a live
  edit of the asset still re-packs each copy's row in place; only a changed patch takes a new
  row.
- **Checked:** `copies_patched_under_one_key_draw_their_own_materials` (`pav_view` build
  tests: two boxes patched to brick and oak under one key get two rows, and drawing the second
  leaves the first's row as it was). The Store Showcase's distinct-key check, which guarded the
  workaround, is gone; its cubes keep their own keys.

## A new session's check: environment, open work, stale docs — 2026-10-18

The user asked a fresh cloud session to confirm the environment, find unfinished or planned
work, and update the docs.
- **Environment:** Rust 1.98.1 with the Linux, Windows-gnu and wasm32 targets; lavapipe Vulkan
  (llvmpipe); Xvfb, mingw, Wine, wasm-bindgen 0.2.129 (Cargo.lock's), Playwright's Chromium
  for `check-wgsl.sh`. The start hook had built `pav`; `pav gpu`, a capture and `play
  scene=starter bot=true seeds=3` (3/3 won) work. `cargo test --workspace`: 442 pass, 2
  ignored; `cargo fmt --check` clean; the wasm clippy check passes (with `-D warnings` it fails
  on three wasm-only `drop_non_drop` lints in `pav_tools`, existing).
- **Open work:** no open PRs or issues, and the branch matched `main`. What remains is the
  user's (co-op on hold, S3b's verdict, the sibling sessions for S4 and S5), armed (S6 and the
  store's triggers), or PROGRESS's open issues.
- **Campaign, re-measured** (`campaign scene=town seed=1 from=1 to=12 seconds=3600`): levels
  1-6 in 24.1 game minutes (level 4: 9.6 min and 30 deaths), then 36 minutes on level 7, the
  Molten Floor, without opening the exit (47 deaths in all, hero level 13). The level-4 stall
  PROGRESS listed has been gone since asset plan 4.3 re-rolled the levels; the stall is now
  level 7's.
- **Docs:** PROGRESS's open issue now names level 7. The S3b review page no longer opens and
  isn't in the user's artifact list, so PROGRESS and ESCALATIONS say how to rebuild it.
  `docs/AGENT_ASSET_STORE.md`'s status line said S3-S5 "come next"; it now says they are
  built and lists what is pending.

## Co-op plan on hold — 2026-10-17

The user put co-op on hold: "don't scrap it, just not something we are going to do right now."
- `docs/COOP_PLAN.md` stays as it is, with an on-hold status at the top and in §14, which holds
  the `/goal` line.
- `docs/PROGRESS.md` lists it under "Next" as on hold.
- Rulings E1-E3 wait with it (`docs/ESCALATIONS.md`).
- Nothing was built.
- When it resumes, re-check §3's facts against `main` before building.

## Co-op plan: Codex's second review folded in — 2026-10-16

Codex's review of #72 found ten more gaps, all real. Each is a short change to
`docs/COOP_PLAN.md`:
- **Handoff:** the place holds from the snapshot's tick, and the old owner forwards its queued
  claims to the new owner.
- **Claims:** the owner applies each player's claims in id order, so the watermark never passes
  a gap.
- **Defences:** claims carry damage before mitigation, and the owner applies its own current
  defences for the target.
- **Spawns:** spawn payloads carry references to other entities as `NetId`s.
- **Co-op state:** it splits into a session part, kept on adoption and travel, and a place part,
  rebuilt each time.
- **Early events:** an event naming an unknown `NetId` waits for its `Spawned`, as a stream does.
- **Host terms:** a term is a (number, peer id) pair, and `Report` carries each player's
  profile and the settings version.
- **Standby budget:** standby replication has its own 40 KB/s budget, with snapshots every
  5-10 s.
- **Late kills:** a kill older than the 2 s position buffer is judged from the oldest kept
  position.

This was the last review round on the plan; later edge cases belong to the build stages.

## Co-op plan: Codex's review folded in — 2026-10-16

Codex reviewed #70 after it merged and found twelve gaps in the plan's protocol, all real.
`docs/COOP_PLAN.md` now covers each one:
- **Adoption:** adopting a snapshot keeps the recipient's co-op state, because place snapshots
  leave `Game.net` out.
- **Standby:** every place has a standby, kept promotable with the full place stream (far
  actors at 2 Hz) and a snapshot every 5 s. Graceful leaves hand over in three steps
  (`Handoff`, `Ready`, `OwnerChanged`), so nothing is lost.
- **Host terms:** a new host rebuilds the directory from every player's `Report` under a new
  term.
- **Rooms:**
  - The signaling library's built-in full mesh puts every peer in one mesh.
  - The standalone `matchbox_server` keeps rooms apart by path, and `pav_net` reuses its
    topology. Its newest qualifying release is 0.11.0; there is no 0.12, which the plan had
    named.
  - `Hello` carries the code.
- **Channels:** four (streams, control, unordered events with sequence numbers, bulk), so a lost
  or large message holds up nothing unrelated.
- **Spawns:** a streamed `NetId` waits up to 2 s for its `Spawned`, which now carries the
  complete entity and `Actor`.
- **Claims:** hit claims carry ids and the attacker's resolved result, because the owner doesn't
  have remote builds. The place stream carries a claim watermark, so predicted life never
  subtracts a claim twice.
- **Rescale:** every game rescales the actors it holds when the player count changes.
- **Kills:** `Killed` carries its owner tick, and reward distance is judged at that tick.

## A co-op plan: up to four players, one world — 2026-10-16

The user asked for a plan for online co-op: up to four players, the single-player game with
monster life and damage scaled instead of more monsters, a lag-free feel, no anti-cheat, every
player free to go anywhere on their own, emotes and pings but no chat. They also asked for a
`/goal` line to build it. `docs/COOP_PLAN.md` is the plan; nothing is built yet.
- **Survey:** three read-only passes over the sim core, the game, and the app and tools. The
  plan's §3 lists the facts with line numbers:
  - one `Sim` holds one place, and travel rebuilds it;
  - there is one `state.player`;
  - monster AI, rewards and the map assume one hero;
  - hit-stop slows the whole sim;
  - pause and rewind live in the app;
  - there is no networking crate.
- **Measured:**
  - A full `SimState` snapshot deflates to 41-175 KB (town, and levels 3, 9 and 14), so a
    joining player can take the owner's exact state.
  - A level runs at 330-530 ticks/s in the dev build; town runs at 3,200.
- **Decisions:**
  - *Place owners:* the first player into a place runs its monsters and the others mirror it,
    with handoff by snapshot and promotion when an owner drops.
  - Each hero is simulated by its own player's game.
  - "The attacker decides it hit, the victim decides it was hit."
  - Personal rewards in a shared world.
  - Scaling: life +75% and damage +25% per extra player in the place.
  - Transport: WebRTC through matchbox 0.12, on native and in the browser.
  - An in-process simulated network for tests and tools.
  - Stages C0-C6.
- **Rejected:** one host simulating every place, lockstep or rollback, and a WebSocket relay.
- **Asked:** rulings E1-E3 (a public signaling server, the scaling basis, the loot model), each
  with a default (`docs/ESCALATIONS.md`).

## A game maker's handoff: the game hook, the starter and one guide — 2026-10-16

The user asked for a review of how this repository hands the engine to an agent who wants to
build a game on it, against riftlight, my-3dge and my-3d2dge, and to adopt or change what fits.
(The entry below this one compared how sessions here orient and ship; this one is about the
engine's users.) Each sibling was read from a shallow read-only clone.
- **What they hand a game maker:**
  - riftlight: an engine kit apart from the repository ("Making a game? You don't need this
    repository"): one guide capped at 15k tokens by a test, whose code blocks become the
    starter and examples that e2e plays; a generated API index; `check.mjs`; a manifest with
    a read-first list and each file's tokens; a copy-paste prompt; an e2e test that unzips the
    kit and uses it as an outsider would.
  - my-3dge: two tiers from one checkout, both tested in CI: lean (one page importing the
    engine from a CDN, no checks) and a scaffolded game repository (`new-game.mjs` vendors the
    engine under a SHA-256 lock and writes the game's own agent files and an
    ENGINE-FEEDBACK.md). Its starter's bot must win on 10 seeds, a pattern it credits to
    Pavilion Lite's template. Lint fences game code to the public API; docs are generated and
    drift-checked.
  - my-3d2dge: `dist/handoff/` (text only: the engine, a 15k-token API card read whole, a
    40k-token index searched, check tools, a template game with a headless test), budgets held
    by tests, a lookups test built from what benchmark agents read the source for, a
    clean-room agent benchmark (best run $3.43 and 13 minutes) and a feedback ledger.
- **Here, before:** `START_HERE.md` and the archive spoke to an agent working on Shardfall, and
  `AGENTS.md`, the maintainers' rulebook, was the only rulebook. There was no seam for a second
  game: Shardfall is wired into `sim.rs`, `frame.rs`, the scenes, `pav_view` and `pav_app`.
  The one test game (Capital Strike) took 1.65 h and about 4,000 lines in a game layer the
  engine had no place for, and the hook topped `docs/FEEDBACK.md`'s tally. Pavilion Lite had
  the shape all three siblings share (one document, a `Game` trait, a template with a bot; a
  fresh agent's Key Hunt in 25 minutes), but it is frozen.
- **Adopted, the shared pattern:**
  - **The game hook, `pav_core::games`.** A game is a `Clone` + serde struct implementing
    `Game`: `pre` (before movement; returns inputs for the characters it drives, which replace
    their own), `post` (after physics: the rules), `hud` (text lines), `status` (JSON for tools
    and tests), `outcome` (playing, won, lost) and `bot`; every method has a default. A `build`
    function makes the scene, and one line in `GAMES` makes `<key>` (and `<key>/<rest>`) a scene
    in the tools, the window and the browser. `SimState::play` holds it as a `GameBox`: it
    clones through the game's `Clone` (rewind), and serializes as its key plus the game's own
    CBOR (`ciborium::Value`), loaded back through `GAMES` (snapshot files, the replay hash).
    The engine calls it beside Shardfall's own hooks, which are unchanged.
  - **The starter game** (`games/starter.rs`, about 260 lines; `starter.toml`): collect five
    shards while three slimes chase you round the walls on one flow field; three lives; a
    catch sends everyone back. Its level is a room file (markers place the shards,
    `scenes::markers` is new; `[[npc]]` the slimes; `[camera]` the view), embedded with
    `include_str!`. Its bot plans on a copy of the nav grid with the cells near slimes
    blocked, and makes for the reachable cell farthest from them when every shard is cut off:
    20/20 seeds, 14-28 s. Two simpler bots lost (heading scores 2/20, fleeing straight away
    0/20: both pinned the player against walls). `sim.say` is now public.
  - **`play`**: the running game's HUD, outcome and status; `bot=true` plays on; `seeds=N`
    sweeps fresh runs in compact rows and leaves the session alone. The window draws the HUD
    lines top left; the menus list the games (`scenes::menu`).
  - **One guide read whole:** `docs/MAKE_A_GAME.md` (about 3k tokens): what you get, what to
    read and skip, six steps from the starter, the level format, the hook, building blocks,
    rules, checks, shipping, limits, and an engine feedback section that feeds
    `docs/FEEDBACK.md` (my-3dge's ENGINE-FEEDBACK.md). `docs_limits.rs` caps it at 16 KiB and
    checks every repository path it names. `AGENTS.md` opens by sending game makers there and
    lists `games` among the engine's API modules.
  - **Routes and prompts:** `START_HERE.md` opens with two routes (make a game; work on the
    engine) and a copy-paste prompt for each, and warns that auto-mode agents may refuse to
    unpack an archive unless the prompt says to (riftlight's finding).
  - **The archive, checked as an outsider uses it:** `scripts/check-handoff.sh` packages the
    checkout, unpacks it in an empty directory, builds `pav` there, plays the starter 3/3,
    captures a frame and runs the games tests. The archive leaves out `pavilion-lite/`, whose
    own AGENTS.md calls itself "the only document you need".
  - Tests: `pav_core/tests/games.rs` (the bot wins on ten seeds; standing still loses; snapshot
    files, rewind and replays are exact; each key names one scene) and `pav_tools/tests/play.rs`.
- **Not adopted, and why:**
  - A kit apart from the repository or a scaffolded game repository (riftlight, my-3dge): a
    Rust game compiles with the engine, and a vendored copy under a hash lock is machinery for
    many games tracking engine versions. One checkout or archive with the game in `games/`
    serves the test games; revisit when games outlive one engine version.
  - A CDN tier or single-file kits (my-3dge, my-3d2dge): a Rust engine can't be imported by a
    page; the single-file web build is how a game ships, not how it starts.
  - Generated API references, token manifests, a lint fence for game code: rustdoc exists, the
    guide names the calls a game needs and `AGENTS.md` the API modules. Wait for feedback that
    agents had to read engine source.
  - A standing clean-room agent benchmark (my-3d2dge): the test games are that benchmark; one
    dry run checked this change (below).
- **Dry run** (the choice it decided: what to fix before the next test game; about $5 by its
  context and call count): a fresh Sonnet agent, given only the unpacked archive and
  `START_HERE.md`'s prompt, built "Turret Run" (turrets fire leading three-shot volleys; three
  batteries open the exit; three hits lose) in about an hour and 74 tool calls: 447 lines of
  rules and bot, a 24 x 15 level, 9 tests, zero compile errors, its bot 10/10 with no hits.
  It read engine source the guide didn't cover (projectiles, the tick order, what a hit does,
  field signatures) and spent about 25 minutes on rebuilds while balancing. Fixed from its
  report:
  - **No rebuild for levels and numbers:** `games::level_text` reads `games/<key>.toml` from
    disk when running from the repository (else the built-in copy), and a level's free-form
    `[game]` table (`RoomDef::game`) holds the rules' numbers: the starter's `Rules`, unknown
    keys refused by name. An edit shows at the next `load` or `play seeds=`.
  - **`Hit { target }`** names the character a shot struck (games counted every hit before).
  - **`Sim::feet(id)`** and **`NavGrid::for_room(sim)`**, which it had copied from the starter.
  - **`build.rs` fails loudly** when `rooms/`, `game/` or `anim/` is missing; it embedded empty
    tables, which surfaced much later as a `moves.toml` panic (here when two checkouts shared
    one target directory and one was deleted).
  - **The guide:** the full tick order with shots and what a hit does, every `Projectile`
    field, the edit loop and rebuild costs, `[game]`, `entrance`, a wrong claim about
    `camera preset=top` (the camera follows the player: raise `camera.distance`), filming the
    bot from the REPL, `get_mut` in tests, `cargo fmt`, F5 restarts, the camera's reach and
    the demo controls card as limits.
  - Left for a pattern: a per-game camera hook, `filmstrip` driven by the bot, shot-dodging
    steering in `nav`, a `fire_at` helper.
- **Checks:** the tool list stays under its 48,000-character cap by trimming six tools' help.
  `cargo clippy -p pav_app --target wasm32-unknown-unknown` warns about `drop` on a lock in
  three `pav_tools` files and `asset_watch.rs`, all untouched here (on `main` too).

## Handoff and setup, compared with the sibling repositories — 2026-10-16

The user asked for a look at how riftlight, my-3dge and my-3d2dge orient sessions and hand work
on, and to adopt what fits here, keeping it simple. Each was read from a shallow read-only clone,
deleted afterwards.
- **What they do:**
  - riftlight: a 10-line CLAUDE.md importing a ~120-line AGENTS.md; a Stop hook that runs
    `check.sh --fast` only when work is unshipped (capped at 3 blocks); merge at once with
    auto-merge, and an LLM-free workflow that reverts the commit that turned main red; GitHub
    issues as the queue and escalation log.
  - my-3dge: a 40-line PROGRESS that a check enforces; a SessionStart hook that prints open
    escalations and main's CI status; edit guards and a format hook; an escalation CLI; a 572 KB
    PLAN with a 115 KB ledger.
  - my-3d2dge: one SessionStart hook; merge as soon as the checks pass and fix forward or
    revert; temporary HANDOFF-<topic> plans deleted once folded into the decision log; no CI.
- **Adopted:**
  - **Merge when the checks pass**, with no review wait. Codex has posted no review since #45
    (2026-10-12), so the 30-minute wait in AGENTS.md "Per PR" delayed every PR from #50 to #67
    for nothing. A review that arrives later is handled in a follow-up PR.
  - **PROGRESS capped at 60 lines** by `pav_tools/tests/docs_limits.rs` (with AGENTS.md's 32 KiB
    limit). PROGRESS had grown to 98 lines, mostly the asset store's stage story, which HISTORY
    already holds; it is 48 lines now.
- **Not adopted, and why:**
  - Auto-merge, auto-revert and CI workflows: Shardfall's full checks need lavapipe and run for
    many minutes, so a CI runner adds setup and cost for one user; agents already run them
    before merging.
  - A Stop hook running the tests: too slow to run at every stop. The environment's own Stop
    hook already insists on committed, pushed work.
  - Edit guards, a format-on-edit hook, an escalation CLI, ADRs, per-merge versions and
    changelogs, issue queues: no problem here that they would solve. `docs/ESCALATIONS.md` with a
    15-minute `send_later` check-in already covers escalation.
- **Kept:** CLAUDE.md importing DOCTRINE, AGENTS and PROGRESS; HISTORY as the journal; the
  SessionStart hook that builds `pav`; `docs/handoffs/` for work that belongs in another repo.
- **Cleaned up:** a 107 MB locked worktree and its local branch left by S3b's builder agent
  (merged as #64).

## The store's work on show in the world demo — 2026-10-16

The user asked whether the store's models and animations were easy to see in the demo world. They
were not: the Hall and Catalogue showed the props, but the five KayKit figures only stood still on
a Catalogue page (and only when running from the repository, since they were read from disk), the
rooms played about 100 of the 437 clips, no room showed the 18 materials, the S5 scenes lived only
on a review page, and the Catalogue's page sat 20 m from its pads (and showed nothing in the
browser).
- **Shipped packs.** `props::store::SHIPPED` (today `kaykit_adventurers`) names packs whose files
  every build carries beside the core: `build.rs` embeds them, and the prop text, meshes and rig
  fall back to the build when the disk lacks them (`library_text`, `mesh::get`, `figure::get`).
  Their rows keep their own tier (`disk`): shipping says where the files are, not how far an entry
  has come. `store::shipped()` is the new "every build has it" test that game data and rooms must
  pass (`dress.rs`, `game_asset_refs_are_embedded`, which now also checks `figure` names); the
  embedded tier and `embedded()` are unchanged. The five figures add about 650 KB of text.
  `tests/shipped_pack.rs` loads all five with an empty props root.
- **Looks can name a figure** in rooms, game data and boss looks: `figure` was refused because the
  look check compared keys with the serialized puppet, which leaves an empty `figure` out
  (`PuppetDef::is_look_setting`).
- **Clip Browser** (animation wing, `rooms/clip_browser.toml`, `pav_core::clip_browser`): the
  stock puppet and the five figures play the same clip side by side, started on the same tick.
  NEXT and BACK step through the whole library in order (437 clips, set by set), CMU,
  MESH2MOTION, QUATERNIUS and 100STYLE jump to a set's first clip, AUTO plays them in turn (a loop
  for 5 s, a one-shot twice), with SLOW, NORMAL, MIRROR and AS CAPTURED. A card on the floor gives
  the clip's name and number, length, loop, fit to its capture, description, tags, source and
  licence. It lies on the floor because the view cuts away everything 2.4 m above the player
  within 9 m (`cutaway`), which hid a sign above the stage. The browser's state is simulation
  state (rewind, snapshots).
- **Store Showcase** (Workshop wing, `rooms/store_showcase.toml`, generated by a script kept
  outside the repo): every core material on a 1.2 m cube with its name and use, and the S5 runs'
  three scenes (treasure nook, village well corner, forest camp) placed as their `done.json` has
  them, with a 16-BIT pad for the trial's pixel look and PLAIN. Each cube is `BUILTIN/box` with a
  patch binding `MAT/<name>` under its own material key.
- **Known issue found on the way:** copies of one asset whose patches bind different materials
  under the same key share one material row (the table keys rows by asset and key, and re-packs a
  row in place when its content changes, so live edits don't use up slots): every copy draws the
  last-compiled material. The showcase works around it with a key per cube, and
  `store_showcase_shows_every_core_material` checks the keys stay distinct.
- **Catalogue:** pages on every build (the browser and a lone exe page through the embedded rows
  and the shipped packs', `index::shipped()`; running from the repository adds the committed
  packs). `toward = -1` grows a page away from its object with the first line by the pads; signs
  are a size larger (0.16, header 0.36). The Hall's plinth signs went from 0.2 to 0.24
  (`pav assets reindex=hall`).
- **Checked:** `room_check` on the four rooms; `store_rooms.rs` runs `room_check` on the showcase
  and the browser, checks every core material is on show, and drives the browser headless (the
  cast starts on the authored clip, NEXT, a set pad and BACK move all six together); captures of
  both rooms on their own, from the world demo's corridors and with an empty props root (figures
  and Catalogue rows from the build).

## Asset store S5: the sprite trial, Shardfall's arm — 2026-10-15

Stage S5 of `docs/AGENT_ASSET_STORE.md` (§11, §13, §15), Shardfall's side. **Exit: Shardfall's
arm renders all 3 briefs; §11's four criteria are pending: riftlight session**
(`docs/handoffs/S5-riftlight.md`).
- **The three briefs** (`scripts/asset_bench/s5_briefs.toml`, written here since §11 named none):
  P1 a dungeon treasure nook (chest, two lights, bones, barrel), P2 a village well corner (well,
  signpost, crates, fence), P3 a forest camp (campfire, tent, log seat, rocks). Each a 5 x 5 m
  object scene at the high camera; characters are left out so every arm draws the same things.
- **Shardfall's arm:** one pinned `asset-bench-author` run per brief (model 1, binary `cd710b0`),
  then `bench.py store-render --gate S5`: each run's `done.json` rebuilt in the empty scene,
  centred, at a fixed camera (tilt 62°, 10.5 m), rendered plain and under the `16-bit` look
  (`pixel_art` 4 px blocks with outlines; no new renderer path). All three accepted with zero
  findings, every prop placed from LIB/core (chest, wall torches, bone pile, barrel; well,
  signpost, crate stack, fence; campfire, tent, log seat, rock cluster) in 4-5 engine commands
  and 4-5 model calls each.
- **Review page:** https://claude.ai/artifact/NAqUvr4ZyFVw3yfTmkeekr (private): the three
  scenes, pixel and plain; the riftlight session's both-orders page takes Shardfall's renders
  from it. Nothing waits on its verdicts.
- **The hand-off** builds the rest in riftlight: palette-indexed sprite rows and a reader, edit
  operations with render diffs, the mixing check with 5 planted faults, a harness with a blind
  author definition, the code-drawn arm, the imported arm (Kenney 1-Bit Pack, waiting for the
  owner's own approval comment on riftlight #49, which an agent never posts or links), and the
  both-orders page.
- **Costs:** tests $0.11 (3 author runs; limit $25); S5 total $5.93 against the $80 estimate,
  about 0.3 h of work (22:27-22:37 UTC, inside S3's window, and 23:10-23:13 and 23:38-23:41)
  before its PR's review wait.

## Asset store S4: ten clips a second engine reads from their rows — 2026-10-15

Stage S4 of `docs/AGENT_ASSET_STORE.md` (§13, §15), Shardfall's side. **Exit: met on
Shardfall's side; the cross-engine match is pending: my-3dge session**
(`docs/handoffs/S4-my-3dge.md`).
- **The tolerance, fixed first:** a second engine's decode *matches* when, per clip, the mean
  distance between its 36 body points and Shardfall's over all samples is at most 1 mm and the
  worst at most 5 mm. Shardfall's decoder (`mocap/readable.rs`) is a step-for-step port of
  my-3D2dge's `readable.js`, so an engine that decodes the same rows the same way agrees to float
  noise; anything larger is a convention bug (axis, sign, degrees, interpolation, rest frame).
- **Rows to files:** `store/STORE.tsv`'s header gains a `# Clip sets:` line naming each set's
  file (`MESH2MOTION anim/mesh2motion.json`, ...), so a reader goes id → set file → clip; set
  files are format 1, angles in degrees.
- **The ten clips:** MESH2MOTION (new to my-3dge) Idle_A, Jog, Death_A, Greeting, Crouch_Walk,
  "Climb Ladder" (a name with a space), and QUATERNIUS Walk_Loop, Sword_Attack, Jump_Start,
  Dance_Loop; all CC0.
- **The fixture:** `store/fixtures/clip_points.json` (43 KB): per clip its id, file, set, source,
  duration, loop, its capture fit from the set file (mean/worst mm against the capture: 11/52 to
  28/137), and 6 evenly spaced samples of the 36 body points in mm on the body the clip was
  measured on (`sources.<src>.rest`), rounded to 0.1 mm. `pav_tools/tests/clip_fixture.rs` reads
  each clip through its STORE.tsv row and set file and holds Shardfall's own decode to the
  fixture (mean 0.1 mm, worst 0.2 mm); `PAV_WRITE_FIXTURE=1` rewrites it.
- **The hand-off:** `docs/handoffs/S4-my-3dge.md`, a prompt for a session in my-3dge: move
  `tools/anim/shardfall.ts`'s pin from `fa2dab6` to the S4 merge, fetch only STORE.tsv, the
  fixture and the two set files, read the ten rows, decode on each clip's rest body, compare
  under the tolerance, load the clips with their credits, add a test, and report back.
- **Costs:** tests $0 (limit $5); S4 total $4.58 against the $30 estimate, about 0.2 h of work
  in two windows (21:10-21:14 UTC, inside S3's, and 23:07-23:10) before its PR's review wait.

## Asset store S3b: imported characters as rigid figures — 2026-10-15

Stage S3b of `docs/AGENT_ASSET_STORE.md` (§4, §13, §15). **Exit: met; the rigid-or-skinned call
is pending user** (review page https://claude.ai/artifact/VjP2RUbwaSJ3ggXkrJJnQs, private: one
verdict per figure, "reads well" or "joints read badly"). Built by one agent in its own worktree,
merged here after S3.
- **Source:** KayKit Character Pack Adventurers 1.0 at `672074b` (CC0, Kay Lousberg): Knight
  (SHA-256 matches my-3danimations' `rigs.json` pin), Barbarian, Mage, Rogue and Rogue_Hooded,
  each pinned by SHA-256; raw GLBs stay in `.cache/`. From my-3danimations only
  `packages/core/src/skeleton/tables.ts` and `tools/fixtures/rigs.json` were read (`70a45c6`).
- **Bone tables:** `pav_tools/src/import/skeleton.rs` ports `tables.ts` (MIT, credited with file
  and commit) and adds a KayKit table; `recognize()` picks the table that covers the most
  required bones.
- **Figures:** a skinned model whose rig is recognised becomes a figure instead of being
  skipped (`import/character.rs`, `pav_core/src/figure.rs`). Each triangle goes to the joint that
  weights it most, bones fold into 16 segments, held weapons, shields and books are left out,
  helmets, hats and capes stay. Files in `assets/props/lib/kaykit_adventurers/`: a format-2 body
  prop of the new category `character` (one mesh part per segment, standing), `meshes/<name>_<seg>.json`
  in each segment's frame, `rigs/<name>.json` (bone table, proportions read from the bones,
  segments). No decimation: vertex clustering blurred the Knight's helmet, so figures are whole
  (budget 8,000 triangles). The pack is 502 KB of text. Format in `docs/ASSET_IMPORT.md`,
  "Characters (figures)".
- **Drawing:** a look can name a figure (`PuppetDef.figure`); `pav_view::assets::emit_figure`
  draws it through `emit_asset`'s mesh-part path. Limbs are re-solved at the figure's own bone
  lengths and the body stands where the puppet's lowest point is; limbs follow the puppet's side
  by where they sit, so figures mirror clips as the puppet does. Catalog scale 0.8 (1.75-2.17 m
  with hats).
- **Store:** a `character` kind (`store/licences.tsv` admits it): 5 rows in STORE.tsv, at `disk`
  (100% mesh), in the credits; `assets find=knight` finds the Knight, `find=villager` routes to
  heroes.toml with the figures nearest; the Catalogue room shows them (`store_rooms.rs`).
- **Check:** `asset_edit action=check` adds figure findings: a required bone unmapped, fewer than
  12 segments, a mesh far from its bone, a joint outside its parent's mesh, proportions out of
  range, a body off the floor.
- **Exit test:** `pav_tools/tests/figures.rs` sweeps all 437 embedded clips, plain and
  mirrored, at 7 times each, on the Knight, Barbarian and Mage: no check findings, every
  transform finite; re-importing gives identical bytes. The figures stand in the Catalogue. The
  review page has 40 sheets (5 figures x walk, attack, idle, wave x game and low camera, plus the
  puppet).
- **Not built:** skinning (waits for the user's verdicts); weapons in a figure's hand; the sim's
  collision capsule still uses the look's size. Tool help was trimmed to stay under the 48,000-
  character tool list.
- **Costs:** tests $0 (cargo tests only; limit $10); the builder agent $26.65 (21:08-22:42 UTC),
  this session's merge, page and checks $3.03; S3b total $29.68 against the $120 estimate,
  2.5 h (21:08-23:38 UTC, alongside S3).

## Asset store S3: critical mass, measured over two rounds — 2026-10-15

Stage S3 of `docs/AGENT_ASSET_STORE.md` (§13, §15). **Exit: below critical mass, shortfall
recorded.** Met/needs (top 5) after two rounds: props 0.29, clips 0.25, materials 0.43 (the
rule is 0.8 for each kind).
- **Cost tooling first:** `bench.py cost` prices every model call in the project's transcripts
  the way Claude Code bills it (Claude Code's own price table, 1-hour cache writes at their rate;
  it matched a `cost-state` record to the cent, $8.5840), since `cost-state` records are written
  only now and then. `--mark S-start|-end` (`results/stage_marks.tsv`), `--stage S` (total US$,
  test US$, hours; `--exclude`/`--only` split stages whose agents overlap) and `--test STAGE KIND`
  (rows in `results/test_cost.tsv`). Prices live in git-ignored `.cache/asset_bench/prices.json`.
- **FEEDBACK.md** gains the store's three prompt lines; question 1's default applied after 15
  minutes (ESCALATIONS). **`review_page.py`** gains a flags mode (looks, feels, reads, works,
  broken; each toggles), the per-game page for the user's flags. No test game has arrived, so no
  flag page was published.
- **Harness:** an `S3` arm (S1L's shelf line) on a release binary of the head; `--briefs-file`;
  mixed briefs with one item format for props, materials and clips (`placed`, `forked`, `derived`,
  `made`, `from`); derived props sized by spawning `NAME:preset`/params; `results/store_needs.tsv`
  (one row per need: how, source, offered, met, used) and `bench.py store-needs`. A need is met
  when its item was placed, forked or derived from an entry in the top 5 of a find reply, the
  nearest rows of a `none`, or a shelf the run opened, resolves, and passes its role's size, light
  and loop checks. "Used" counts any row a reply showed.
- **Briefs:** 20 fresh briefs from the blind `store-brief-writer` (two batches of 10, $0.06):
  `s3_briefs.toml` (C01-C10: dock, smithy, shrine, cell, well square, tent, bridge post, mine,
  kitchen, stable) and `s3_briefs_r2.toml` (D01-D10: lighthouse, graveyard, bakery, throne room,
  beach, farm, dragon hoard, swamp hut, training yard, watchtower). 73 needs.
- **Round 1** (C01-C10, model 1, binary `2b5dbbb`): props 5/32 = 0.16, clips 4/10 = 0.40,
  materials 7/9 = 0.78; used: clips 7/10. 9 of 10 runs accepted. Agents searched for nearly every
  role and built what the store lacked: boats, lamp posts, gates, beds, buckets, hay, tents, tools,
  troughs, hearths, pots, statues. "lamp post" and "barred gate" found nothing although a lantern
  and a gate existed: a two-word query with one matching word gave `none`.
- **The fill** (one round, from round 1's misses):
  - Twelve LIB/core foundations, each by a maker agent through the publish loop (zero findings,
    sheets at the game camera, one fix round) and published here: `lamp_post` (:stone_lantern
    :wall), `hand_lantern` (:hanging :mine), `hearth` (:oven :forge :cold), `bucket` (:pail :tall),
    `trough` (:feed :stone :short), `cooking_pot` (:kettle :large), `cot` (:bedroll :bed), `gate`
    (:barred :shrine :farm), `hay_bale` (:round :small :stack), `rowboat` (:canoe :beached), `tent`
    (:small :bell), `hafted_tool` (:pickaxe :broom :shovel :hammer). LIB/core has 59 assets;
    foundations.tsv 40 rows. Archetypes: `light` split into light and `fire`, and new `bed`,
    `container`, `gate`, `shelter`, `tool`, `vegetation`, `vehicle` (S2's seven keep 3-5 each;
    new ones start at 1-3).
  - Core materials `rough_rock`, `checker_tiles`, `packed_earth` (18 core materials).
  - Search: material find goes word by word (forms, synonyms, compound endings: "flagstones" holds
    "stone", "wrought" does not hold "rough") with partial rows, `none`, a route and a logged miss;
    two-word prop and clip queries fall back to rows matching one word ("lamp tower" offers the
    lanterns); clip synonyms for chopping/mining, fishing and waving.
  - The prop shelf names foundations by their LIB/core leaf and drops sizes from the other rows
    (about 1,480 tokens with 40 foundations; cap 1,500).
- **Round 2** (D01-D10, fresh briefs, binary `cd710b0`): props 10/34 = 0.29, clips 2/8 = 0.25,
  materials 3/7 = 0.43; used: clips 4/8. 7 of 10 accepted. The new cot, rowboat, packed earth and
  core fence, bench, barrel and table were placed or forked. Shortfalls: the rowboat's oars span
  461 cm, past "about 300 cm long"; CMU's wave, dig and look-around don't loop where briefs asked
  for loops; agents labelled derived plank materials (worn, mossy, snowy) `made`; and they still
  made a lantern post beside two that fit.
- **Stopped at two rounds** (the rule allows three): props would have to rise from 0.29 to 0.8 in
  one more fill, and each fill reaches only the misses it saw. A library that meets a new scene's
  needs 80% of the time is far beyond the dozens of foundations a round can add, so a third round
  would change no decision (AGENTS.md "Testing budget"). Seeding of the proof-of-concept kinds
  stops here, as §13 says. The logged misses fell from 30 to 20 after the fill, and all 50 are
  distinct queries: none repeated across briefs, the long tail S1 predicted.
- **Plan changes:** cost from priced transcripts, with `cost-state` as a check (§15 named
  `cost-state` alone); a stop after two rounds, with the reason above.
- **Costs:** tests $1.97 (20 bench runs $1.92, 2 brief batches $0.06), limit $30; S3 total
  $41.12 against the $90 estimate, 2.07 h (20:53-22:58 UTC; the S3b builder that ran
  alongside is S3b's).

## Asset store: S3–S5 scoped to Shardfall — 2026-10-15

The user's ruling, after an environment check had cloned all four sibling repositories (4.3 GB)
because §15 told the run to attach them: this project is a prototype for Shardfall, and the
siblings are separate projects.
- **Writes stay in Shardfall.** The run attaches no other repository and pushes nowhere else.
  S4 builds Shardfall's side (10 CC0 clip entries readable from their store rows, their fits in mm
  as a fixture) and a hand-off prompt for a my-3dge session; S5 builds Shardfall's arm on the 3
  briefs and a hand-off prompt for the riftlight sprite side. Their cross-engine results stay
  "pending: <repo> session".
- **Assets may come in** from the siblings when they fit Shardfall's formats or its importers
  translate them, as imports under the licence gate: fetch only the files needed, no full clone.
- Pushing to a sibling had also needed an `add_repo` grant that the session's auto-mode check
  refused; the new scope needs none.

## Asset store: the run section for S3–S5 — 2026-10-15

The user asked for a short prompt that finishes the store plan, with the plan updated as needed.
A workflow audited `docs/AGENT_ASSET_STORE.md` against the repo and the sibling repositories'
clones, drafted the run section, reviewed it through three lenses (a fresh agent, consistency, cost
and completion; 25 issues, 12 major) and fixed what it confirmed.
- **§15 "Executing S3–S5"** holds what the run needs with no chat history: completion first; the
  hard test limits and soft estimates in US$; a `bench.py cost` command first; per stage what to
  build and what exists (S3's `bench.py` gaps, S3b's KayKit pack and bone tables, S4's reader pin,
  S5's parts in riftlight); sibling rules (riftlight merges a pushed `claude/*` branch at once);
  user-only items; PRs; hazards; when the run is done.
- **51 stale passages** fixed: S0-S2 described as future, S1's "nothing later is built", token
  estimates (now US$ within §15's limits), counts (47 core props, 11 checked imports), line
  references, rulings that took their defaults.
- Checked by hand: cost comes from the transcripts' `cost-state` records, not `~/.claude.json`
  (its `lastCost` is written only when a process ends); new `.claude/agents/` files load within
  seconds, so §15 needs no command-line fallback for blind agents.
- **New:** `.claude/agents/store-brief-writer.md`, S3's blind brief writer (`omitClaudeMd`, Write
  only). ESCALATIONS records the user's call to build S3-S5 and the two questions asked before the
  run (the verbatim test-game prompt; the owner's approval on riftlight #49).

## Agent instruction files brought up to current practice — 2026-10-15

The user asked for AGENTS.md and the other files agents read to be checked against current best
practice and right-sized. Sources: Anthropic's Claude Code docs (memory, best practices,
subagents), OpenAI's Codex docs (AGENTS.md, GitHub review), agents.md, and the ETH Zurich study
"Evaluating AGENTS.md" (2026): context files raised agents' cost by over 20% without generally
raising success; overviews didn't help; what helps is what agents can't infer (commands, gotchas,
rules).
- **AGENTS.md** was 530 lines, 42.8 KB: 2.6 times Anthropic's 200-line target, and past Codex's
  default 32 KiB, so Codex (which reviews every PR) never read past line 400: the tests,
  conventions and PR procedure. It is 259 lines, 19 KB. The rules, commands, gotchas and
  conventions stay; the module-by-module code map, the tool families, the browser and phone
  notes, the controls and the test inventory moved word for word to the new `docs/REFERENCE.md`
  (a script checked that every old line is in one of the two files or was changed on purpose).
- **Fixed on the way:** 437 embedded clips, not 423; `wasm32` code isn't only in `pav_app` (other
  crates gate disk access and the GPU backend); the tools list now names all 77 (`npcs` and the
  object and creature tools were missing); the asset rule, stated twice, is one; after a LIB/core
  publish, `reindex=store` as well as `reindex=hall`; the fmt and clippy commands are listed; a
  determinism rule (seeded `rng`, no `HashMap` order in game state) joins the key rules.
- **New:** the Testing budget is rewritten from the user's heuristic (test only to change a
  decision, size the test to the gap, make the call near 50/50, settle close calls only with tool
  tests; costs in US$ as Claude Code bills them). `## Code Review Rules`, the heading Codex reads,
  names the P0/P1 breaks that matter here. Working rule 6 is now cost over speed. Per PR, a
  blocked or paused Vercel status never holds anything up: the user pauses Vercel deployments
  while not testing the web build.
- **CLAUDE.md** told Claude in words to read three files; per Anthropic's docs Claude then sees
  them only if it decides to open them. It now imports them (`@docs/DOCTRINE.md`, `@AGENTS.md`,
  `@docs/PROGRESS.md`): about 30 KB at launch, half what the reading list cost.
- **Subagents** load CLAUDE.md and its imports, so both asset-bench agents now set
  `omitClaudeMd: true`: they stay blind to the repository's docs and their runs don't grow by the
  imports. Before, they carried the 3-line CLAUDE.md and the cloud environment's
  `~/.claude/CLAUDE.md`: about 0.2k tokens of the pinned author's ~5k fixed prompt, a few percent
  of a run's 70-220k tokens, so S1's numbers stay comparable. A blind agent for later stages (S3's brief writer) needs the same flag.
- **PROGRESS.md** was 149 lines against its own one-page rule; the asset-system narrative, all of
  it in this file's entries, is now one bullet: 76 lines.
- Left as they are: `docs/DOCTRINE.md` (the user's), Pavilion Lite (frozen), the `.mcp*.json`
  files, `.claude/settings.json` and the SessionStart hook.

## Asset store S2: a fourth foundation per archetype — 2026-10-15

The goal asked for about 4 foundations per archetype; S2 left six of the seven at 3. Each now has
4 (`store/foundations.tsv`, 28 rows), every one with 2-3 tested transforms and a ≤ 40-token `why`:
- **New where nothing existed**, published through the loop:
  - `side_table`: tapered legs; height, width and drawer knobs; :console, :nightstand, :bare.
  - `log_seat`: an extruded split log with a `sit` socket; S1's campfire agents built one in both
    arms. Length knob; seeds add branch stubs.
  - `wash_tub`: an open lathe turning down inside its rim; diameter and fill knobs.
  - `basket`: a wicker lathe with a half-torus handle and a heap of apples; diameter and goods
    knobs.
  - `tent_stall`: a round pavilion, cone roof in `$accent`, radial posts and valance over a ring
    counter; diameter and goods knobs.
- **Existing core:** `mage_staff` became the fourth weapon. It gained a length knob and a
  crystal choice (frost, ember, none), with its default geometry unchanged.
- **Imports left uncovered are presets of existing foundations**, so none was forked:
  - Quaternius `marketstand_2` (a lean-to) is `gable_stall:shed`;
  - its small barrel is `barrel`;
  - its crate is `crate_stack:single`;
  - its `bench_2` is `bench`.
- Names were kept clear of the benchmark's tasks: a work table (P24), a hand cart (P19, E2) and
  grain sacks (P04) were passed over.
- LIB/core is 47 assets; the Hall has 51 plinths (regenerated). `assets shelf=prop` is about
  1,400 tokens (cap 1,500).

## Asset store S2: proof of concept end to end — 2026-10-15

Stage S2 of `docs/AGENT_ASSET_STORE.md` (§13), built though S1's "no" stands: the user asked for it
(`docs/ESCALATIONS.md`). Five pieces were built in parallel worktrees by subagents and merged.
- **Checks (§7):** `size_band` (bands per archetype in `store/size_bands.tsv`: the last word of
  the name in the table, else the first tag; generous enough that the core props and templates
  stay clean) and `socket_missing` (weapons need `grip`, seats `sit`; format 2 only) join
  `check`'s findings. A model whose material names a texture that is missing, out of range,
  not a PNG or undecodable no longer translates (it drew white). This also refuses JPEG-textured
  models until JPEG decoding is built (plan I9). Three imports lost `checked`: Kenney's barrel
  (115 cm wide), its spear (no grip) and Quaternius `bench_1` (no sit).
- **Five planted defects, 5/5 caught** (`crates/pav_tools/tests/planted_defects.rs`):
  - a 32 cm table and a 48 cm chair (copies of the core ones, scaled): `size_band`;
  - the core barrel sunk 76 cm: `below_floor`;
  - a sword with no grip: `socket_missing`;
  - a glTF with a missing image: the import fails and names the texture.

  A table sunk 76 cm is not caught, because its top ends 2 cm up and `check` reads it as hanging.
- **Lineage (§9):** `asset_edit action=copy` writes a `lineage` object beside `source`: method
  `edited`, the inherited origin (`import` for an asset with a source, else `agent`), parents
  `id@rev`, the licence (SPDX) and the pack's credit. Patches, replace and publish keep it, and
  the library gate requires it complete. Copying a core asset to the workshop under its own name
  continues its lineage rather than naming itself as parent.
- **Store columns and files:** `index.tsv` gains `kind licence method` beside `tier`. Indexing
  refuses a row whose licence isn't admitted. `pav assets reindex=store` also writes
  `store/STORE.tsv`: 107 props, 437 clips and 15 materials, about 50 tokens a row, with per kind
  the imported share by origin and a `foundation` column. `store/README.md` (about 1,480 tokens,
  tested at 1,500 or under) is what an agent reads to use the store.
- **Parametric families (LIB-4, done in the plan):** format 2 reads `params` (ranges and choices
  setting part paths by factor) and `presets`. The file's literals are the defaults.
  `props::apply_params` runs before compile, and variants are cached by params hash and seed.
  `asset_spawn` and `asset_preview` take `params=`, rooms take `params = {…}`, and `NAME:preset`
  works anywhere an asset is named (spawn, preview, rooms, statics, dressing, `emit_asset`).
  Instances and snapshots carry params. The fence family gives 13/11/17 parts for default, low
  and long. Scale, unit and move ops carry the knobs along. Not built: `asset_edit action=param`
  (the tool list has no room; a document `set` does it), params on `ref` nodes and dressing
  items, and an index `params` column.
- **Foundations (§4):** 22 across the seven archetypes S1's briefs and Kenney Mini Dungeon use
  (`store/foundations.tsv`, each with 2-3 tested transforms and a ≤ 40-token `why`):

  | archetype | foundations |
  |---|---|
  | table | table, round_table, hall_table |
  | seat | chair, bench, park_bench |
  | barrel | barrel, cask, tap_barrel |
  | light | brazier, candle_cluster, wall_torch, campfire |
  | crate | crate_stack, chest, slat_crate |
  | weapon | sword, spear, axe |
  | stall | market_stall, gable_stall, canopy_stall |

  - Near-duplicates became presets of one foundation: the Kenney table is `table:wide`, the
    Kenney chair `chair:stool`.
  - Mesh-heavy or flawed imports were forked, rebuilt in primitives and published:
    - Kenney's barrel → cask; its sword and spear (grips added); its chest;
    - Quaternius' bench_1 → park_bench; its bonfire_lit → campfire; its marketstand_1 →
      gable_stall.
  - New where nothing existed: round_table, hall_table, tap_barrel, slat_crate, axe,
    canopy_stall.
  - LIB/core grew from 28 to 42 assets: the 13 above plus `mage_staff`, which the Hall needed.
    Eight core assets gained knobs through the publish loop, with their default geometry
    unchanged.
  - `assets shelf=prop` now leads with the foundations by archetype and their knobs (about 1,240
    tokens).
- **An import fork reached standard:** `LIB/core/cask`, forked from Kenney's barrel (which
  `size_band` flags), rebuilt at 64×73×64 cm with height and girth knobs. Its lineage names
  `LIB/kenney_mini_dungeon/barrel@prop2-d7e9bd374cd92f52`, CC0-1.0, credit Kenney. It stands in
  the Hall.
- **Rooms (§10), in the Workshop wing:**
  - **`library_hall`:** every standard object on a plinth beside a 1.8 m figure, signed with its
    row, generated from the embedded index (`pav assets reindex=hall`; a test fails while it's
    stale). Kestrel sits on the core chair through its `sit` socket, Ysolde holds
    `LIB/core/mage_staff` by its `grip`, and both dance one clip.
  - **`limits`:** seven numbered exhibits, each signed with the check that catches it or "not
    caught". `check` is run on each to agree with its sign, and the import sign is recounted
    from the indexes (28 of 61 imports over 30% mesh).
  - **`catalogue`:** NEXT and BACK pads page through every store prop row, 20 at a time, from
    the embedded index and the committed packs on disk. The web build shows a sign instead.
  - Engine additions:
    - a `catalogue` behaviour (pages are simulation state; rewind and snapshots restore them);
    - an NPC `seat = "<object>"`;
    - a look `weapon.asset` held by its grip socket;
    - a room-object `patch = [ops]` for one-off variants of embedded assets.
  - The seven existing library rooms got short signs naming their entries.
  - `crates/pav_tools/tests/store_rooms.rs` covers all of this, including room_check and every
    id on every sign (132).
- **Kenney Mini Dungeon through every step** (a test in `store_rooms.rs`): ledger (30 lines; its
  two rigged characters skipped), licence gate (CC0, admitted), index (28 rows: 10 checked, 18
  disk), STORE.tsv, `assets find="dungeon chest"`, the Catalogue's pages, and its barrel's fork
  at standard in the Hall.
- **Review page:** https://claude.ai/artifact/DRYw88ptQCayvHoemCoUAa (private; 17 cards: the
  three rooms, foundations and transforms, the cask fork, the five defects). Its verdicts are
  stored and read back with `ArtifactData`; nothing waits on them.
- **Exit (§13 S2):** planted defects 5/5; the rooms pass `room_check` and the ids test; a prop
  forked from an import reached standard through the publish loop; the review page is up.
- **Noted for the user:** `hall_table` resembles benchmark task P01 (a trestle table; it was
  renamed from `trestle_table`, which the holdout test refused) and `chest` resembles P03. Both
  are kept, as the brazier already resembles a benchmark task.
- **Hazard found:** worktrees sharing one cargo target dir mix up embedded build-script output.
  Once, `LIB/core` and `BUILTIN` stopped resolving until `cargo clean -p pav_core`. Build each
  worktree in its own target.

## Asset store S1: does a library pay? — 2026-10-15

Stage S1 of `docs/AGENT_ASSET_STORE.md` (§13). **Result: no, final after the fix and a second
model.** Six room-scale briefs (`scripts/asset_bench/
store_briefs.toml`; `tasks.toml` stays frozen) ran once per arm on one binary whose engine is S0's merged head (built from `c37367d`; the merge
`e173144` changed only docs):
**S1A** (`PAV_FIND=builtin`: `assets find=` sees only the templates and the workshop, `clips find=`
nothing, no shelf) and **S1L** (S0's find and shelf, and the shelf line in the run's README).
- **Harness.** `bench.py store-prepare` gives each run its own `props/` (the two committed packs
  copied in), `anim/` (the admitted on-disk clip sets, linked) and `store/misses.tsv`; the wrapper
  sets `PAV_ASSETS`, `PAV_ANIM`, `PAV_STORE`, cwd RUN and the arm's `env` from `run.json`. Both arms
  read the same docs (`ASSET_STUDIO.md`, plus `MATERIALS.md` for the corridor and stall briefs and
  `ANIMATION_STUDIO.md` for the clips brief). One higher cap for both: 60 commands, 8 images.
  `done.json` lists every item placed, forked or made with its role and position; `bench.py
  store-score` resolves each id, checks made and forked assets, applies each role's size range,
  and the brief's extras (a fork, patterned materials, light, a looping walk). `bench.py tokens`
  reads each run's model calls, tokens read and weighted cost (cache reads 0.1, writes 1.25,
  output 5) from the session's subagent transcripts, matched by the RUN path in the first prompt
  (`results/agent_tokens.tsv`); `--main` does the same for the session's own transcript.
  `bench.py store-report` applies the rule.
- **Round 1** (model 1, the pinned `asset-bench-author` at medium effort, Claude Code subagents in a
  cloud session): all 12 runs accepted but S1L's campfire (a floating flame, 1.4 cm). Model calls /
  tokens read / weighted, S1A → S1L:

  | brief | S1A | S1L | L lower |
  |---|---|---|---|
  | B1 tavern corner | 8 / 103,553 / 31,121 | 4 / 39,354 / 16,262 | yes |
  | B6 campfire with seats | 5 / 53,447 / 18,609 | 7 / 82,776 / 22,806 | no |
  | B4 weapon rack | 6 / 72,547 / 23,054 | 6 / 73,104 / 22,988 | no |
  | B3 corridor in three materials | 6 / 83,591 / 27,560 | 7 / 101,222 / 28,883 | no |
  | B2 forked market stall | 8 / 114,527 / 30,033 | 9 / 137,425 / 33,255 | no |
  | B5 heavy walk and taunt | 7 / 96,543 / 31,829 | 4 / 44,523 / 22,029 | yes |

  L was lower on 2 of 6 briefs with 1 finding against 0: **a fail.** Where S1L's agents searched
  (B1, B2, B5) the store paid or broke even: B1 placed five library props in 4 calls, B5 found the
  heavy walk and the taunt at once. In B3, B4 and B6 they never searched and built everything from
  scratch, though the store held a bonfire, benches, a spear and a sword. The 12 runs read 1.0M
  tokens (the estimate was 4.8M: the pinned author's fixed prompt is about 5k tokens, not 55k).
- **The discovery fix** (the one fix round): `docs/ASSET_STUDIO.md`'s loop started "Look before
  you make": `assets shelf=prop` first, then use, copy or make. Arm A's copy of the doc left that
  sentence out (`bench.py`'s `SHELF_STEP`), as its engine has no shelf.
- **Round 2** reran all 12 on model 2, a stronger model. As specified, the runner was a
  general-purpose agent with model 2 and the author file's prompt body. That agent re-reads a
  ~55k-token fixed prompt on every call, so B1 alone read 1.53M (run 2: S1A 12 calls / 849,580 /
  178,799; S1L 10 / 683,076 / 108,872), and the rest projected past the 6M approval. With no answer
  in 15 minutes, all 12 ran on the pinned `asset-bench-author` with only its model switched to
  model 2 (run 3; `docs/ESCALATIONS.md`). All 24 runs were accepted, with no findings:

  | brief | S1A | S1L | L lower |
  |---|---|---|---|
  | B1 tavern corner | 10 / 151,588 / 40,293 | 6 / 71,237 / 22,094 | yes |
  | B6 campfire with seats | 9 / 118,387 / 29,002 | 12 / 176,091 / 37,491 | no |
  | B4 weapon rack | 8 / 111,815 / 30,405 | 8 / 111,032 / 29,970 | no (calls equal) |
  | B3 corridor in three materials | 8 / 125,715 / 34,553 | 9 / 150,343 / 37,402 | no |
  | B2 forked market stall | 8 / 119,034 / 31,240 | 10 / 158,479 / 36,364 | no |
  | B5 heavy walk and taunt | 11 / 217,311 / 53,685 | 7 / 97,553 / 28,022 | yes |

  L was lower on 2 of 6 again: **a fail, so S1's "no" is final** (§13). With the fix, S1L's agents
  searched in all six briefs, against three in round 1. The store paid where it held the asset:
  B1 and B5 cost about half. Where it held nothing that fit (a rack, a patterned corridor, a lit
  campfire with log seats, a re-skinned stall), the searches added 10-30% and the agents built
  anyway. Their searches found Kenney's spear and sword, Quaternius' two bonfires and the core
  bench and chairs, and they passed over them: the bonfires and the sword sit at `disk` (findings
  or mesh), and the agents made pieces sized to fit one another.
- **So** the store stays S0's find and shelf, and nothing later (S2 and on) is built until the
  user rules otherwise. The discovery fix showed no net benefit and was reverted. A library pays
  per asset it holds, not overall: whether it pays depends on what it holds for the briefs it
  meets, which is what S3's critical-mass measure was to find out.
- **Costs.** The bench runs read 4.1M tokens in total: round 1 1.0M, run 2's B1 pair 1.53M,
  run 3 1.61M. The estimate was 4.8M at about 400k a run; the pinned runner made it 70-220k. This
  session's own orchestration cost more than the runs, because every call re-read its large
  context. From the transcripts, S0 took 136 model calls, 37.1M tokens read and 4.9M weighted.
  S1 so far has taken 89 main calls and 44.5M read, 5.0M weighted; with all subagents, 48.6M read
  and 6.0M weighted.

## Asset store S0: search that finds common words, Kenney rescaled, the shelf — 2026-10-15

Stage S0 of `docs/AGENT_ASSET_STORE.md` (§13). The nine §14 rulings were posted in chat first;
with no answer in 15 minutes their defaults apply (`docs/ESCALATIONS.md`).
- **Kenney Mini Dungeon rescaled** to 2.2 in its catalog (`assets/catalogs/kenney.json`) and
  re-imported: the table is 192×69×143 cm, the chair 105 cm, the barrel 104 cm tall and 115 cm
  wide (the outlier §6 predicts; S2's `size_band` flags it). After the rescale 14 imports are
  editable (≤ 30% mesh) and lint-clean, against 15 before: 12 Kenney, Quaternius `bell` and
  `bench_1`. The rescale gave the round shield and the sword `below_floor` findings and turned
  the spear into primitives (mesh 0%).
- **Descriptions and synonym-rich tags** for those 14, written in the catalogs from their contact
  sheets, so a rebuild keeps them (the Quaternius re-import changed only those two files).
- **The `tier` column.** `index.tsv` gains `tier` after `src`: `standard` for embedded rows
  (templates, LIB/core), `checked` for a committed pack's row with no `check` findings that
  passes the library gate (description, 2-6 tags, token cap, licence) at ≤ 30% mesh, else
  `disk`. `pav_tools::asset_search::build_index` grades rows; the index test uses it. The 14 are
  `checked`.
- **Find** (`assets find=`): query words drop stop words and numbers, gain their singular
  (`tables` → `table`) and the synonyms of their groups in `store/synonyms.tsv` (ranked at 0.8 of
  an exact match). Rows matching every word come first. With 3 or more words and none matching
  all, rows matching 2 or more are shown as `partial`. Otherwise the reply is `none`, up to 3
  nearest rows (rows sharing a word, then the category an `@` hint names, then the closest
  spelling) and a `route`: copy the nearest when it is related, else create; characters and
  motion are routed to their own tools. Each miss appends a line to `store/misses.tsv`
  (`PAV_STORE` moves it). Rows now read `name cat size_cm tier mesh tok tags desc` (136 bytes,
  about 45 tokens); ties rank standard, then checked, then by tokens. The local tier is left
  out unless `tier=local` asks; `tier=` also takes `standard` and `checked`.
- **`kind=clip`** hands the words to the clips ranker, which `clips find=` now uses too: name 5,
  tag 3, set 2, description 1, the same singulars, synonyms, partial and `none` with a route
  (copy the nearest clip, or `mocap find=`). The store's facet leaves out sets whose licences it
  does not admit (`anim/local`); `clips find=` still sees them once loaded.
- **The shelf:** `assets shelf=prop` lists the standard and checked rows by category (about 730
  tokens), `assets shelf=clip` the admitted embedded sets and up to 5 clips per action, CC0 sets
  first (about 1,270 tokens). A test holds each within 1,500. AGENTS.md and the MCP instructions
  name it in one line each.
- **Licences.** `store/licences.tsv` lists what the store admits: CC0-1.0, CC-BY-3.0/4.0 and
  `LicenseRef-CMU` (clips only, with its no-resale term). `pav_core::store::spdx` maps the free
  texts the sets and rows use. An index of a committed pack refuses a row whose licence is not
  admitted, and a test checks every row read. The 13 own materials gained a `source` with
  `CC0-1.0` (§14 Q1).
- **Credits:** `store/CREDITS.md`, generated by `pav assets reindex=store` from every clip set's
  `sources` (embedded and on disk, never `anim/local`) and every committed pack's `PACK.json`,
  one line per licence and credit. A test checks it is current and names every CC-BY source;
  STYLE100's credit is in it.
- **The clip reader** refuses a set whose `format` is not 1, and any field it does not know,
  with an Issue; all 5,987 clips (437 embedded, 780 in `anim/100style`, 4,770 in `anim/cmu`)
  still read.
- **The benchmark's control arm:** with `PAV_FIND=builtin`, `assets find=` sees only the
  templates and the workshop (no partial or `none` replies), `clips find=` and `kind=clip` find
  nothing, and there is no shelf, so S1's two arms run one binary built from this head.
- **The eval (§8).** 10 present assets were drawn at random (seed 20261015) from the 46 standard
  and checked rows. A fresh subagent saw only their id-labelled contact sheets, never the index
  or descriptions, and wrote all 15 queries. find@5 is **9/10**: only "grey cube block" missed
  `BUILTIN/box`. "cave rock spike" found the stalagmite second, "candles on plate" and "brass
  bell" found theirs first. All 5 absent queries ("office swivel chair", "traffic cone", "laser
  blaster rifle", "computer monitor", "vending machine") got `none` and a route. The exit passes
  without the vocabulary rebuild.
- **Exit checks:** the eval above; `wooden table` and `tables` find `LIB/core/table` first, `tree`
  gives `none` with the vegetation rows and "make it", `character` gives `none` routed to
  `game/heroes.toml` and the clips; a row with CC-BY-NC is refused; every CC-BY entry is in the
  credits; a format-2.0 clip file is refused with an Issue; the shelf token test passes
  (`crates/pav_tools/tests/store.rs`, the `clips` and `store` unit tests).

## Design: the agent asset store — 2026-10-15

`docs/AGENT_ASSET_STORE.md` designs a Fab-like library whose customer is an agent, for Shardfall
and its sibling engines (my-3danimations, my-3dge, my-3d2dge, riftlight, SpawnForge). It is design
only; nothing is built. It came from a read-only survey of all six repositories and of outside
stores and standards, three competing designs, four adversarial reviews and a revision, then the
user's corrections.
- **Shape.** Index rows generated from the payloads that already exist (no second copy), a shelf of
  the best entries per kind, one `find`; it lives in Shardfall's `store/` until a second engine
  needs props.
- **Foundations, not a catalogue** (the user's direction). A few foundational entries per kind
  (about 4 chairs, 5 jumps, 8 car frames) plus the transforms that derive the rest. Imports become
  inspired versions in our editable formats, not replicas; likeness is a floor, not a target.
- **Licences.** Only CC0, CC-BY with credit and our own work enter; everything else is excluded.
  Fab's Standard licence (its free assets) bars translation and redistribution, so the collected
  Fab haul stays out. Shardfall's local tiers (`anim/local`, `assets/props/local`) stay outside
  the store.
- **Measure first.** Whether a library makes agents cheaper or better has never been measured in
  any of the repositories (riftlight's library run cost 1.75×, its agent read the whole file). S1
  tests it after a few days of work (S0: search that finds "wooden table", Kenney rescaled, the
  shelf), recording model and harness.
- **Good enough.** Basic checks only; the user judges looks by scrolling the Catalogue room or a
  review page, or by playing. No agent judges.
- **Later stages:** a proof of concept with props, materials and clips and three demo rooms (Hall,
  Limits, Catalogue); critical mass measured by use (needs met ≥ 0.8); imported characters (S3b,
  rigid per-bone parts first; CPU skinning already exists for compiled creatures); clips shared
  with my-3dge; a sprite trial in riftlight with keep/drop criteria; imports retired per kind once
  agent-made assets match them on the user's review page.
- **Open:** nine decisions for the user, each with a default (§14).

## Cloud sessions: the MCP server waits for the cold build — 2026-10-14

A fresh cloud session came up without the `shardfall` MCP server ("connection timed out after
30000ms"). Claude Code connects `.mcp.json` servers in the background while the SessionStart hook
still runs. The server's `cargo run` waited on the hook's cold `pav` build (~4.5 min on 4 cores),
which outlasts the default 30 s connect timeout. `.claude/settings.json` now sets `MCP_TIMEOUT`
to 600000 ms, the same 10 minutes the hook is allowed. The connect stays non-blocking, and a
session whose build is already warm is unaffected. The `pav` CLI offers the same tools whenever
the server is down.
Checked in the same session: lavapipe captures, the pinned toolchains (wasm32 and Windows
targets), wasm-bindgen matching Cargo.lock, Windows linking under Wine, `scripts/check-wgsl.sh`,
the creature compiler build, and pinned downloads (`asset_import get=`).

## Asset plan 6.1: the scale-out closes with the pilot — 2026-10-13

Row 6.1 of `docs/ASSET_SYSTEM_PLAN.md` (I8), in slim form. Its exit, "the GO packs on disk,
searchable from `assets find=`", already holds after 5.3, so the row adds no code.
- **Where the GO packs stand.** 5.3's lean G5 passed two packs, and both were imported whole:
  - Kenney Mini Dungeon: 28 of 30 models; the 2 rigged characters are skipped.
  - Quaternius Medieval Village: 33 of 34 props.

  They sit under `assets/props/lib/` (288 KB of the 40 MB budget) with `PACK.json`, an index and
  their credits in `assets/props/CREDITS.md`. They are kept out of the web upload
  (`.vercelignore`) and shipped in the studio zip by `scripts/package-studio.py --packs`.
  `assets tier=disk` lists their 61 assets, and `assets find=barrel tier=disk` returns both
  packs' barrels.
- **Not scaled further.** The other four pilot packs miss only G5's editability bar, so they stay
  local. No test game and no Shardfall row has asked for more models (`docs/FEEDBACK.md`).
  Any pinned pack rebuilds on this machine with `asset_import get=` and `from=`
  (`docs/ASSET_IMPORT.md`). A pack joins `lib/` when it passes the G5 checks.
- **Seen while checking:** `assets find=` needs every word to match, with no stemming.
  - "wooden table" finds nothing: no tag says "wooden", and `LIB/core/table` says "wood".
  - "table" finds them: 7 on this machine, local packs included.
  - Imported assets carry only their name, category and two tags. If a game's searches come up
    short, the fix is descriptions in the catalog lines, or stemming in `find=`.

## Asset plan 4.3: levels dressed with library props — 2026-10-13

Row 4.3 of `docs/ASSET_SYSTEM_PLAN.md` (SF-1 static bake, SF-2 data dressing; lean G4). Shardfall's
rooms now get 3-6 LIB/core props each, from data and in the theme's colours, instead of the six
hard-coded kinds (rocks, crates, columns, crystals, bones and mushrooms as raw blocks and spheres).
- **Baked props** (`statics.rs`): `StaticProp {asset, pos, rot, scale, seed, solid, collider}` in
  `StaticChunk.props`, with the colours for the theme roles in `StaticChunk.palette`. A baked prop
  has no entity. Its collider is one box round its solid parts, made on `add_prop` and on waking
  and removed on sleep, and `NavGrid::build` marks the same box. The view's region cache draws
  the parts as a placed copy's (`emit_prim`, `Surfaces`) into a scratch scene it keeps, sends
  their generated meshes with every scene and makes their part lights each frame (they flicker).
  Each prop has its own outline group and material seeds, hashed from its region and index.
  `state_hash` adds the prop count. A snapshot writes each prop as one array (~72 B) naming its
  asset. Props name embedded assets only, which change only with a rebuild, so the snapshot
  carries no definitions for them and `PropDefTable` does not walk statics.
- **Dressing** (`arpg/world/dress.rs`, `game/props.toml`): the six old names are sets, so
  themes.toml is unchanged. Each set has a `place` (wall, corner, floor or wall_mount) and items
  `{asset, w, place, scale, solid}`; `data.rs` checks that every item names an embedded asset that
  compiles and that every theme's sets exist. `decorate` became `ambience()` (particles and grass,
  in place) and `dress(seed)`, which runs at the very end of `build_level_with(sim, depth, game,
  dress)`, after the exit seal, from `Rng::new(seed ^ 0xd2e5_5a11)`. It keeps clear of `taken`,
  every actor (the boss, kegs, totems), the wall lights and the wind's strips, gives a standing
  prop its footprint plus 0.5 m, and adds nothing to `taken`. Each room gets 3-6 placed props
  (up to three picks each). Hung props (`wall_mount`) skip doorways, lights and the south wall,
  which the game camera looks over. An asset with `fx` would stay a placed prop (no set uses
  one). `levelmap` draws the props (grey boxes) and counts them.
- **The sets:** rocks (rock_cluster, rubble_pile, stalagmite; corners), crates (crate_stack,
  barrel, sack, urn), columns (column, column_broken, banner on the wall), crystals and mushrooms
  (walked through, as before), bones (bone_pile, walked through; chains on the wall). Rocks,
  crates and columns are solid, as the old blocks and columns were.
- **Checks (lean G4):**
  - `tests/levels.rs`: `dressing_never_moves_mechanics_or_monsters` (depths 1-12, 13, 17 and 25,
    dressed and bare: identical features, actors with their ids and places, spots, seal and
    `state.rng`); `dressing_is_reproducible`; `dressing_snapshot_cost`; `dressing_keeps_paths`
    (the way out, and every room the bare level reaches); `baked_props_collide_sleep_and_restore`.
  - `levelmap nav=true` at depths 1, 4, 7, 10 and 17 (seed 7): the routes to the exit are the
    same length as before (145, 215, 246, 280 and 267 m, within 0.2 m).
  - `campaign scene=town seed=1 from=1 to=12` (60 game minutes): with a level-30 hero, levels
    1-10 took 17.5 game minutes before and 17.0 after (−3%). Before, it also finished level 11
    (2.9 min) and stalled at level 12's boss; after, it stalled in level 11, a re-rolled vault
    that the bot cannot clear with the dressing switched off either (seed 2 of a fresh level 11:
    stuck dressed and bare, 3.9 min before the change). At the hero's own level the bot finished
    3 levels before (4.7 min, then stuck at level 4's boss) and 11 after (levels 1-3: 3.4 min).
    The one-time re-roll moves single levels a lot either way.
  - level/6 (seed 1): 406 entities → 270, 591 blocks → 522. Its render at 960×540 on lavapipe:
    median 203 ms before, 194 ms after (noise).
  - The raw dist wasm grows by 88 KB (26,490,394 → 26,578,824 B).
  - `cargo test` for pav_core, pav_view and pav_tools (`reply_budget` fails on this base, as on
    main before 3.4's fix), clippy, fmt and `cargo check -p pav_app --target
    wasm32-unknown-unknown` pass.
  - The Level 1 review page: Level 1 and Depth 14 (ruins blended), 5 before/after pairs at the
    game camera, seed 7 (`.cache/g4/manifest.json`).
- **The snapshot gate, not met as written.** The bake itself (records and palettes) is 3.8-9.1 KB
  a level, inside the plan's 16 KB, but each solid prop's collider adds ~580 B (rapier writes
  every field of a collider), so the dressing costs 13-37 KB of snapshot at the 15 tested depths.
  A compound per region would cost more (~700 B plus ~280 B a box; a 20-part crate stack's own
  compound ~6 KB). Making props walk-through would meet it, at the cost of rocks, crates and
  columns that were solid before. The old hard-coded dressing cost 75-80 KB a level, so a level's
  snapshot still shrinks (level/1 669 → 608 KB, level/6 1,311 → 1,249 KB at seed 3). The test
  checks what holds: records ≤ 80 B a prop, the bake ≤ 16 KB, ≤ 600 B per collider, nothing else.
- **Decisions:** one box per prop rather than the compound of its parts (above; the paths match
  it). No theme kits (SF-3 deferred) and no `params` on items (LIB-4 deferred). A one-time re-roll
  of mechanics and monsters at the switch (D14): the old dressing drew from the level's stream.
- **Review and landing.**
  - Under the user's rule (AGENTS.md, "Testing budget"), the orchestrator judged the 5
    before/after pairs. The banners hang on the walls, the glowing mushrooms, broken columns,
    rocks and bones read in theme colours, and no prop blocks a door or a path.
  - The snapshot gate is accepted as built. Its purpose, a small snapshot, holds: a level's
    snapshot shrinks.
  - Landed on top of 3.4: `dress` takes the theme's colours from `ThemeDef::palette` (3.4's), and
    the region cache keys on both the level palette and the materials generation.

## Asset plan 5.3: catalogs, the licence gate, the import pilot (lean G5: two packs GO) — 2026-10-12

Row 5.3 (I5 + I6) of `docs/ASSET_SYSTEM_PLAN.md`. Imported CC0 packs are now library packs that
`assets find=` ranks; the pilot decided which are committed.
- **Licence gate and tiers** (`import/licence.rs`, `asset_import::out_dir`). `from=lib/pack`
  routes by the pack's SPDX licence: CC0-1.0 and CC-BY-3.0/4.0 (`asset_library::license_allowed`)
  to `assets/props/lib/<pack>/`, with a `PACK.json` (pack, title, licence, credit, source,
  catalog; checked by `read_pack`) and every asset's `source.license` the pack's
  (`source_allowed`); share-alike, NC, ND, OGA-BY, GPL, QAL and store licences, packs whose
  catalog source says `"local": "why"`, and files outside a pinned pack to the git-ignored
  `local/<pack>/`; anything else is refused ("unknown licence X: review it, then add it to
  …licence.rs"); `core` is never an import target. A whole pack's run removes files of models it
  no longer writes, moves the pack out of the other tier (keeping its index notes), then
  reindexes it and rewrites `CREDITS.md` (`assets reindex=<pack>` does the same by hand). `get`
  also refuses a licence file that does not say the catalog's licence (`CC0`, `publicdomain/zero`
  …), and a git source is pinned by the SHA-256 of its files' sha256sum lines (it was the file
  names only).
- **Catalogs** (`assets/catalogs/{kenney,kaykit,quaternius}.json`): pins (URL or repo and commit,
  archive and licence SHA-256), placement, `label`/`credit`, then one line per model,
  `"<pack>/<id>": ["<category> <2-6 tags>", "<description>"]`, which translations write as
  `category` and `tags`; `$skip` with the reason (Mini Dungeon's two rigged characters,
  Quaternius's smoke puff); `"listed": true` translates only lined models; a line naming no model,
  or one whose first word is not a category, is an error. The 267 lines were made by a script from
  the model names (a keyword table for the category, the name's words and the pack's theme as
  tags) and read over. KayKit's ids drop the `.gltf` of `chair.gltf.glb`.
- **Sources reached from this container:** Kenney Castle, Nature and Food Kits (zips, 2-11 MB);
  KayKit Dungeon Remastered at commit `b0ca9bd` (raw files; the GitHub API and github.com are
  refused here, so the file list came from a blob-less git clone's tree); Quaternius's LowPoly
  Medieval Village Pack (Dec 2020) from OpenGameArt, 8.3 MB of OBJ (the plan's House Interior and
  Modular Dungeon are not among Quaternius's OpenGameArt uploads; the Fantasy Props MegaKit is,
  but 74 MB with trim-sheet textures). Pilot subsets are systematic, not picked by fit: Nature 50
  of 329 (colour variants folded, every 5th by name), Food 40 of 200 (every 5th), KayKit 40 of 203
  (colour variants folded, every 4th), all 34 Quaternius props. Food Kit is scaled 0.3 (its apple
  was 20 cm, its carrot 72 cm) and Quaternius 3 (its barrel 20 cm, its door 72 cm); the modular
  kits keep their own scale.
- **Pilot (lean G5, plan §10.3)**, from the ledgers `assets/catalogs/<lib>/<pack>.tsv`:

  | pack | translated | fit (≥ 80%) | median IoU (≥ 0.90) | median chars (≤ 2,500) | editable (≥ 40% of fit) | G5 | goes to |
  |---|---|---|---|---|---|---|---|
  | Kenney Mini Dungeon | 28 (+2 skipped) | 28 (100%) | 0.983 | 721 | 15 (54%) | pass | lib |
  | Kenney Castle Kit | 76 | 76 (100%) | 0.998 | 398 | 15 (20%) | editable short | local |
  | Kenney Nature Kit (50 of 329) | 50 | 50 (100%) | 0.985 | 521 | 15 (30%) | editable short | local |
  | Kenney Food Kit (40 of 200) | 40 | 39 (98%) | 0.971 | 318 | 7 (18%) | editable short | local |
  | KayKit Dungeon Remastered (40 of 203) | 40 | 40 (100%) | 0.993 | 897 | 14 (35%) | editable short | local |
  | Quaternius Medieval Village props | 33 (+1 skipped) | 31 (94%) | 0.961 | 1,186 | 15 (48%) | pass | lib |
  | **overall** | 267 (+3 skipped) | 264 (99%) | 0.983 | 521 | 81 (31%) | editable short | |

  0 panics (each model now runs under `catch_unwind`; the summary counts `panics`); every pack
  rebuilds byte for byte (two translations of each into fresh folders, identical trees). Not a
  full GO (editable 31% overall) and far from a NO-GO (99% fit, against < 60%): **the two packs
  that pass every criterion are committed** (`lib/kenney_mini_dungeon` 57 KB, 46 files;
  `lib/quaternius_medieval_village` 231 KB, 55 files: 288 KB of the 40 MB disk budget, largest
  file 18 KB); Castle, Nature, Food and KayKit stay in the local tier, each catalog source saying
  why (the whole pilot would have been 1.1 MB). Per pack 2-7 s. The GPU cross-check and the 30
  re-authorings stay deferred. Review sample: 12 compare images in `.cache/g5/` (manifest for
  `scripts/review_page.py`).
- **Why editability fails:** Kenney paints a model in bands of one texture on one connected mesh
  (castle towers and walls, most food), and organic shapes (canopies, bread, bananas) fit no
  primitive, so the asset loop keeps them as one mesh part: exact to look at (IoU ~1), cheap in
  tokens, but not editable. **The fix round** cut multicoloured pieces along their colours (each
  colour patch's connected parts fitted, flat patches as 3-8 mm slabs on their face): +17
  editable assets of 627 (199 → 216 on the four whole Kenney packs), but worst-view IoU fell to
  0.91-0.97 on those, their size rose 2-3× (cocktail 360 → 1,006 chars) and castle towers lost
  their crenellations; limited to splits costing ≤ 0.02 IoU it gave +6. No proven benefit:
  dropped, and the four packs ship local, as §10.3 says.
- **Smaller fixes and decisions.** A view in which the source and the translation both draw
  under 1% of their pixels (a zigzag sheet edge-on: Food Kit's bacon read IoU 0 and `fail`) is
  skipped like a sliver. Food's
  whisk fails at scale 0.3 (wires under the mesh part's millimetre grid). `check=` calls a
  whole-mesh `auto` translation `exact` where the translation said `fit` (5.2's rule, left). Facing
  stays per pack: KayKit's chair faces −x. The plan's `find=` over ledgers, `catalog=` rebuilds
  and per-asset placement are left out (no need shown); the tool's help is unchanged (tools/list
  stays under its cap). The library tests install each pack's mesh files, since they run outside
  the repository root the engine reads them from. New doc `docs/ASSET_IMPORT.md` (importing,
  tiers, checking one asset), linked from `ASSET_STUDIO.md`; test `tests/import_library.rs`
  (routing, `PACK.json`, credits, index, catalog tags, `local`, refusals) and the licence table's
  unit test.
- **Review fixes (Codex, PR #48).**
  - A view is skipped only when both renders are thin. A translation 20 times too big no longer
    reads as a perfect fit.
  - Loose imports into `local/import/` keep each other: the stale-file cleanup is for whole
    catalog packs only.
  - `from=` into `lib/` needs the cache that `get` fetched under the catalog's current pin.
    Pinning the hash a first `get` recorded counts as the same pin.
  - A catalog model line that is not an array is refused, not read as missing.
  - Second round: the licence counts as part of the pin (`SOURCE.json`'s checked licence and
    licence hash must match the catalog's). A CC-BY pack's licence text must name its version
    and none of ShareAlike, NonCommercial or NoDerivatives. Two catalog sources may not write one
    pack. A model that errors on a whole-pack rebuild keeps its last files. A pack that changed
    tiers moves only whole.
  - Third round:
    - A `lib/` source must pin its archive and licence-text hashes.
    - `out=` may not point into `lib/` or `templates/`.
    - The pack name `import` is reserved for loose files.
    - A rebuild that moves a pack to the other tier, or changes its licence, stops on any model
      error instead of keeping stale files.
    - A whole pack of one model takes the folder path, so its stale files are pruned.
  - Fourth round, as one gate (`libraries::verified_for_lib` plus two pack checks) run before
    anything is written into `lib/`:
    - Pins must be non-empty strings.
    - The archive's SHA-256 must have been checked by `get`; ranged reads of packs over 64 MB
      stay local.
    - A part of a pack may not change the pack's details.
    - A renamed pack is refused while its old folder holds the source.
    - `out=` is normalised before the library check, so `local/../lib` is caught.
  - Not done: loose files of one name replacing each other in `local/import/`. That is a
    re-import on this machine, and `out=` keeps them apart.
  - Not done: a translation displaced ten object widths from its source in every view could skip
    all six views. Only a hand edit makes one, and `check=`'s Chamfer numbers show it.
  - Not done: requiring descriptions on imported assets. Their names, categories and tags drive
    `assets find=`, and 61 hand-written lines are not worth it until search misses something.
  - Both committed packs rebuild byte-identically under these rules.

## Asset plan 3.4: theme materials in levels, lean G3 — 2026-10-12

Row 3.4 of `docs/ASSET_SYSTEM_PLAN.md` (MAT-6), in slim form: every dungeon theme now has
flagstone floors, dressed-stone walls, drum pillars and coping stones, drawn by the 3.2-3.3
material path in the theme's own colours.
- **Themes.** `ThemeDef` gains optional `floor_mat`, `wall_mat`, `pillar_mat`, `cap_mat`
  (`game/themes.toml`; data load refuses a name that is not a core material). The level
  builder tags its blocks: `floor()` with a material lays `floor[0]` with no checker or jitter
  (ice keeps its tiles and no material); room and corridor walls wear the wall material, the
  walls' top course and the slabs on ring and cross furniture the cap material, pillars the
  pillar material, low split walls, ring blocks and cross corner blocks the wall material.
  Nothing else changed: no RNG call, block order or geometry, so levels, packs and mechanics are
  identical. `blend_theme` keeps A's materials (its roles take the turned colours).
- **Materials** (core, cm, all role-coloured): `flagstones` (now 80 cm cobbles whose cells take
  `$floor`/`$floor2`, gap 3, cavity 0.25: the theme's two floor colours stone by stone, as the
  old checker alternated them; 2.5 units), `dungeon_wall` (70×35 cm brick courses, `$floor`
  dust up to 70 cm; 2), `pillar_stone` (45 cm drum joints on the sides, light noise; 2),
  `wall_cap` (1 m coping tiles on top faces, which match the 1 m walls on the world grid, light
  noise; 2). All within the 6-unit cap; every layer "clear" at 540p in `asset_preview
  kind=material view=game`. The first flagstones (70 cm, gap 4.5, bevel 6, cavity 0.35) read as
  busy crazy paving with thick black joints in the game: calmer joints won.
- **Palette for statics.** `Mood` gains `palette` (role → hex, from `ThemeDef::palette`), so it
  reaches the view with the level (`GameFrame.level.mood`). The static block and decor loop
  hands it to `MaterialTable::intern` as props hand theirs, so a layer's roles take the theme's
  colours (one row per material and palette: 4 rows in a level). The region cache keys on the
  palette's hash beside the materials generation. Outside levels the roles stay the defaults.
- **`view.material_detail`** (plan D7): `full | first_layer | off`. The table packs rows with one
  layer for `first_layer` and hands out slot 0 for `off` (the row stays interned); a change
  re-packs every row and bumps the instance generation, so static regions rebuild.
  `MatSlot::param` of slot 0 is 0. The app's graphics quality caps it at `first_layer` on
  Medium and Low, and Auto is Medium on touch screens: phones draw the first layer, desktops all.
- **Tools.** `level rooms=true` lists the live level's rooms (role, shape, centre, size), to
  find a pillar room; `level depth=` shows the theme's materials.
- **Checks (lean G3).** Materials are view-only: for 5 seeds (depth/seed 2/1, 5/2, 8/3, 9/4,
  14/5: powder kegs, windways, ice, crumbling floors, an endless blend) the `levelmap` PNGs and a
  REPL transcript (`level` and `entities` at load, `autoplay seconds=20`, then `level`,
  `entities`, `game`) are byte-identical to the 3.3 build's, 10 of 10 files; only the state hash
  in `load`'s reply moves (blocks carry their colour and material, `Mood` its palette).
  `campaign` (seed 1, from level 1) gives identical reports before and after, at 15 and at 60
  game minutes: levels 1-3 cleared (1 death, hero level 1 to 6), then the bot stays on level 4,
  the Rift Gates (113 kills, 7 rooms seen, the boss's seal shut), in both builds: a stall that
  predates this row. Tests of
  pav_core, pav_view, pav_tools and pav_app: 392 pass, 2 ignored (`rooms=` took `tools/list`
  to 48,042 chars, over its 48,000 cap: paid for by trimming `level`'s help, now 47,982);
  `eval_matches_its_golden` re-blessed for flagstones and the 3 new materials; new unit test
  `detail_trims_layers_or_draws_plain`, the blocks test checks a palette gets its own row, the
  quality test the phone cap. Clippy (`-D warnings`, all targets) and rustfmt clean on what this
  touches; `cargo check -p pav_app --target wasm32-unknown-unknown` passes. No shader change, so
  no bench. The 8-theme review (one capture per theme with `material_detail=off` and one with
  `full`, same seed, room and frame, 960×540 at the game camera, `.cache/g3/manifest.json` for
  `scripts/review_page.py`) were captured for review.
- **Decisions.** Caps are a role, not a colour: the walls' top course and the furniture slabs
  (pillar-coloured on rings and crosses) wear `wall_cap`, whose layers only shade, so any base
  colour works. The palette rides in `Mood` (view data the level already carries) rather than in
  each block or region. Ice floors keep their checker. Low quality also gets `first_layer`, not
  `off`: D7 names only first-layer. The Obsidian Rift's one designed depth (10) is the Lightless
  Deep, nearly black at the game camera, so its review capture is depth 17 (obsidian_rift
  architecture turned 25°, Storm Spire lights).
- **Left out.** Per-theme material variety (all 8 use the same set, tinted by their colours),
  materials on scattered rocks, crates and mechanic pieces, `theme=` on the swatch, measuring
  `first_layer` on a phone (D7's "until measured"), and the material bench (no shader change).
- **Review:** under the user's rule (AGENTS.md, "Testing budget"), the orchestrator judged the
  8 before/after captures (plain colours vs materials, same seed and camera) instead of a human
  review page; floors, walls and pillars read clearly in every theme and monsters stay distinct.
- **Also fixed:** `reply_budget` assumed the whole asset listing fits on one page. With the 28
  core assets from 4.2 it is now 33 rows, past the default page of 20, so the test failed on main
  as well. It now checks pages against the listing's `matched` count.

## Asset plan 4.2, part 2: 28 core exemplars — 2026-10-12

The exemplar half of row 4.2 (LIB-5 W0). `LIB/core` now holds 28 reviewed assets, embedded in
every build and found by `assets find=`.
- **What:**
  - The six hard-coded Shardfall kinds as library assets: `rock_cluster`, `crate_stack`,
    `column` (plus `column_broken`), `crystal_cluster`, `bone_pile` and `mushroom_cluster`. Their
    sizes match the code's, and they use the same theme roles (`$wall`, `$pillar`, `$accent`).
  - Dungeon dressing: `rubble_pile`, `stalagmite`, `altar`, `cage`, `chains`, `banner`,
    `wall_torch`.
  - Town and furniture: `barrel`, `sack`, `urn`, `brazier`, `candle_cluster`, `table`, `chair`,
    `bench`, `shelf`, `fence`, `well`, `market_stall`, `signpost`, `anvil`.
  
  All are format 2 in cm, with core or inline materials only. They have 4-68 parts and
  266-718 tokens each (median about 470).
- **How they were made:** two fresh agents, each with a 14-asset brief, used only the CLI
  (`pav repl`) against private copies of `assets/props`. They followed the documented loop:
  create, `check` to zero findings, a 4-view sheet at the game elevation with the 1.8 m figure,
  at most two fix rounds, then `asset_edit action=publish` with `if_revision` and a review. The
  two sets took 62 and about 111 tool calls (about 160k and 230k agent tokens).
- **Review:** the user looked at all 28 sheets on a review page
  (`scripts/review_page.py`, verdicts stored in the page) and accepted all 28. `review.tsv` lines
  read `ok (user review 2026-10-12); author: …`. The user then ruled that assets made this way
  need no routine human review: only edge cases or complex ones go to them (AGENTS.md, "Testing
  budget").
- **Found while authoring** (fixed or noted):
  - An outer material's glow leaked into parts that wear their own material. This is fixed in
    row 3.3: only the nearest material counts.
  - A glowing part (emissive > 0.5) adds a light that counts toward the 4-light budget.
  - `jitter`/`chance` vary seed 0 too.
  - Sheets show wall props standing on the floor; in game they hang from their `wall_mount`.
  - The `BUILTIN/crate` template has `poke` findings of its own.
  - A new core asset can be referenced only after a rebuild (it is embedded).
- **Left out:** the plan's W0 theme-kit pieces (`kit_wall`, `kit_trim`, `kit_corner`,
  `kit_door_frame`, `kit_pilaster`), since SF-3 theme kits are deferred, and side-by-side
  sheets against the old hard-coded kinds (the Level 1 before/after of row 4.3 shows them in
  game).

## Asset plan 3.3: props and statics wear materials, material tools — 2026-10-12

Row 3.3 of `docs/ASSET_SYSTEM_PLAN.md` (MAT-4, MAT-5): props name procedural materials, statics
can, and agents make and judge their own through the shared asset tools.
- **Props.** A format-2 `materials` entry is a library name (`"MAT/oak_planks"`) or a material
  written inline, read by `material::read_inline` in the asset's unit (one checker for files and
  props: inline layers lose `angle`, which no kernel draws, as files already did; the "every
  field" sink fixture changed accordingly). `mat` on a part, group or document, cycle entries and
  `remap` values may name `MAT/…` directly. The canonical writer keeps inline materials as
  written, in the schema's order. Compile resolves each key once (`Mats`): a resolved part's
  `color` is now its own only (`Option`), and `mat` is a `PartMat` (`MAT/…`, `#key` for the
  asset's inline materials, `ASSET#key` inside a reference, with the material as compiled). The
  cascade's look and emissive come from what a material's base chain writes. A name the library
  lacks still compiles (snapshots keep loading), draws magenta and is `check`'s
  `unknown_material` with a did-you-mean; a malformed `MAT/` name is a reader error.
- **Format 1 unchanged.** Its default colour was already written into the source model as the
  part's own (`Doc::from_v1`): the plan's "JSON migration". Tested: an implicit and an explicit
  `#e8704a` read to one `prop1-` revision, the templates keep their goldens, their parts carry
  colours and no material, and captures of `test`, `town` and `level/3` (640×360, 120 ticks)
  are byte-identical to the 3.2 build's.
- **View.** `ViewBuilder` syncs its `MaterialTable` with `Library::current()` each build, so a
  workshop edit or reload re-packs the rows it changed in every view (the app's and every
  session's). Parts intern library materials by name and inline ones as `ASSET#key`
  (`PropFrame` gains `asset`); round parts (cylinder, cone, capsule, tube, lathe) default to the
  axis map, others to object, and a material's own map wins (asked as `None`, so the row follows
  the library, per the 3.2 review fix cherry-picked here as 6a6f23b). Seeds are
  `seed(entity, part index)`; the instance colour is the part's own, else the material's, through
  the instance's palette; generated meshes carry `ext` from `prim.local_box()`. A plain material
  (no layers, legacy shading) uses no row. `Block`/`Decor` gain `material` (left out of
  snapshots when unset): blocks are world-mapped with seed 0, decor seeded by its position. The
  table no longer bumps `instance_generation` when it adds a row (only a re-pack that changes
  instance values does), so a static region is not rebuilt for a new material, and a re-intern
  with an equal material re-packs nothing.
- **Tools.** `kind=material` routes on `assets` (rows `name layers cost desc`), `asset_edit`
  (create, copy, inspect, patch, replace, undo, redo, schema; workshop materials
  `MAT/workshop/x` in `assets/materials/workshop/`, `PAV_MATERIALS` overrides; the props'
  lock, `if_revision`, 32-step history and atomic save; ops `{op:set,fields}`,
  `{op:set,layer:i,fields}`, `{op:add,layer}`, `{op:remove,layer:i}`, errors re-addressed to
  `ops[i]`; each edit resolves in the library it would join, so cycles and broken bases are
  refused; canonical files and `mat1-<fnv>` revisions from `material::write`) and
  `asset_preview` (a swatch: per material a sphere, cube, cylinder and a 2×2 m world-mapped
  slab, `compare=` up to 6 rows, `view=close|game`, 960×540; per layer the feature size, pixels
  at 1080p and 540p, the share of a floor and wall it visibly changes over the layers below, and
  a verdict). Sessions and the app load workshop materials before props. tools/list: 47,966
  chars, under the 48,000 cap, by trimming help text (mocap, clip_import, the asset tools'
  kind and action lines) instead of raising it.
- **Docs.** `docs/MATERIALS.md` (names, use on props, fields, the 14 patterns with defaults and
  costs, legibility, the tool loop, examples), linked from `ASSET_STUDIO.md`; AGENTS.md and the
  MCP instructions name `kind=material`.
- **Checks.** `pav_core/tests/prop_materials.rs` (library and inline materials, explicit
  colours and revisions, unknown names, one patch that adds a material and uses it, snapshot
  round trip, statics serde); view tests (words, maps, seeds, colours and `ext` on the barrel;
  blocks world-mapped with seed 0; colour-only materials draw plain); `material_tools` unit
  tests (create, a five-op patch, op errors, conflicts, dry run, undo/redo, copy, cycles) and
  `pav_tools/tests/material_preview.rs` (a headless swatch and its lines). Demo: the fixture
  `banded_barrel` (barrel_staves, wrought_iron, oak_planks) lints clean. `cargo test
  --workspace` and clippy pass; three `chunks_exact` loops in `creatures.rs` became `as_chunks`
  for the toolchain's clippy.
- **Not done** (noted in the plan): `theme=` on the swatch, a native watcher for hand-edited
  material files, and recompiling props when a workshop material's look or emissive changes
  (colour and patterns update at once). Two placed revisions of one asset share its inline rows;
  the last packed wins until the stale copies refresh.
- **Landed after rows 4.1, 4.2 (part 1) and 5.2.** Assets drawn from game code
  (`pav_view::assets::emit_asset`) wear their materials too: the view shares its material table
  (now behind a mutex) with game code for the frame, beside the whole-scene style
  (`assets::FrameScope`); outside a frame their parts draw in their colours alone. Mesh parts
  (5.2) keep an explicit white base colour under 3.3's optional part colour, and `recolor` takes a
  material key's colour from the library. The library gate (row 4.2) refuses `MAT/workshop/…`
  materials in a published asset: core ships without the workshop. Only the nearest material feeds
  a part's look and emissive (an exemplar author found a document-wide glowing material lighting a
  part that wore its own stone); explicit fields on outer levels still cascade.

## Asset plan 5.2: translation into props and the CPU fidelity metrics — 2026-10-12

Row 5.2 (I3 + I4's CPU half) of `docs/ASSET_SYSTEM_PLAN.md`, ahead of Phases 3-4 like 5.1.
- **Mesh parts in the engine** (F4's loader, moved to I3). `pav_core::props::mesh`: the mesh file
  of §5.5 (`{format:1,name,unit:"mm",tris,budget,palette,v,f,source}`, whole millimetres, ≤ 4,096
  triangles, ≤ 64 colours), parsed with every index checked and written canonically. A part
  `{"mesh":"<pack>/<name>"}` (placement, mirror, copies, `scale`, `recolor:{"0":"#hex"|material}`)
  is read by the format-2 reader (an unknown mesh is an error with the fix), compiles to
  `Primitive::Mesh`, draws as a generated mesh with per-vertex colours (`GeomMesh.colors` →
  `Vertex.color`; the part's own colour is white), collides as its hull, and keys its definition
  (`propk-` over the mesh file's FNV). Meshes are found installed (the importer installs what it
  writes) or on disk under `$PAV_ASSETS` (`lib/<pack>/meshes/`, then `local/<pack>/meshes/`).
- **I3, `import::fit`** (single-threaded per model, f64, BTreeMap order, no randomness):
  - `segment`: connected parts per (node, material) at 0.1 mm; face colours are now the 7-sample
    area mean of the texture (Radon's rule) in linear light × factors, with the sampler's wrap
    modes (5.1's review fix); each piece's colour spread and multicolour flag (§8.5 step 1).
  - `frame`: the yaw-only box in 3° then 1° steps, or the principal axes when 15% smaller, angles
    snapped (whole degrees, quarter turns within 2°).
  - `prims`: box, ellipsoid or sphere, and down each local axis a cylinder, a least-squares
    frustum or cone, a capsule, a lathe (side silhouettes' radius per row, Douglas–Peucker 2%,
    ≤ 12 points) and an extrusion (traced outline, 1 px, ≤ 24 points); when the outline is a
    regular polygon (5-16 corners), faceted cylinders, frustums and lathes (`segments`, turned to
    the corners). Score: worst of the three local silhouette IoUs at 64 px (holes filled, since
    pieces are often open shells, and views in which a flat piece is edge-on skipped) less 0.0002
    a token. Equal shapes are fitted once. Below 0.85 the piece goes into the mesh part.
  - The asset loop: while the six-view IoU is under 0.90 the primitive piece with the largest
    shape error ((1 − IoU) × area) moves into the mesh part; while ΔE is over 6, the one with the
    largest colour error (spread × area).
  - `mesh`: one mesh part per asset for every such piece, welded on whole millimetres (over budget:
    coarser cells, a fifth larger each time, each cell's corners at their mean), the distinct hex
    colours or a 64-colour Oklab median cut.
  - `write`: each primitive in the equivalent form with the fewest angles (the cube's 24 turns, a
    round shape's axis field or one-angle turns either way along its axis, an outline's quarter
    turns and turn-over, a faceted shape's corner turns); centimetres whole when within 3% of the
    extent a number sizes or places, else to 0.1; outlines from their lowest corner
    counter-clockwise; mirror pairs in x then z into `mirror`, three or more equal parts at an
    equal step into `array`; names `<colour>_<type>` (node names when a model has several), the
    colour most parts share at the root; then the engine's reader and canonical writer.
- **I4, `import::metrics` + `import::raster`** (CPU): six orthographic views at 128 px (the source
  ∪ translation window; a view where the source is under 2% as deep as wide is skipped): `iou`
  (worst) and `iou_mean`; `de` = Oklab ΔE × 100 over shared pixels; `mean_mm`/`worst_mm` = the
  symmetric Chamfer distance over 4,096 surface samples each way to the other surface (mean,
  95th percentile); tiers per §8.6 (`exact` only for `fit=mesh`; `editable` = fit with mesh ≤ 30%);
  a token estimate (o200k-like pre-tokens, ~4% over tiktoken here); the compare image (source row
  over translation row, six views at 160 px, lit) in `.cache/asset_import/compare/`. The GPU
  cross-check (`iou_gpu`) is deferred (§10.3).
- **The tool.** `from=FILE|DIR|lib/pack` translates (`fit=auto|prims|mesh`) and writes each asset
  with its mesh file in `meshes/` beside it, to `out_dir()`: `out=`, else the local tier
  `assets/props/local/<pack>/` (now git-ignored; the licence gate that routes CC0 packs to
  `lib/<pack>` is row 5.3, and row 4.1's names slot into that one function). `survey=` fits
  without writing and fills the ledger's `parts mesh_pct iou iou_mean de chars tier` (`iou_gpu`
  empty; `fit=false`: census only), models on up to 8 threads, each on one. `check=FILE` measures
  a translation against the source its `source` names; `compare=true` returns the image. Rigged
  models are skipped (§8.4). Translations carry `source` {library, title, license} and `fit` {iou,
  de, mesh_pct, mean_mm, worst_mm}.
- **Kenney Mini Dungeon** (30 models, 2 rigged skipped; `assets/catalogs/kenney/mini_dungeon.tsv`):
  28/28 in the `fit` tier, 15 of them editable; worst-view IoU median 0.983 (min 0.902), mean-view
  median 0.991, ΔE median 1.2, mesh share median 13%; o200k tokens (tiktoken 0.12.0) median 293
  (230 without `source`/`fit`), max 508; 2.75 s on one core for all 30 (0.77 s on 8 threads);
  two translations of the pack are byte-identical. Targets met: median IoU ≥ 0.95 at ≤ 300 tokens.
- **Decisions.**
  - Multicoloured pieces are not split by colour: the patches are open surfaces no primitive
    fits, and slabs on a face z-fight. They are fitted whole in their mean colour, and the asset
    loop moves them into the mesh part when the colours are off (the walls, whose texture paints
    stone and mortar on one mesh, end up mostly mesh).
  - §8.5's split before the mesh part (cut a piece across an axis, fit both sides, up to four)
    was built and measured: one asset more editable for 4% more tokens and 5× the time, after
    filling silhouette holes had already taken the mesh share from 38% to 13%. No proven benefit:
    dropped.
  - One mesh part per asset (all its fallback pieces) costs one node; its collider is one hull.
  - Pack models' `source` names the library pack and the model; the pack's pin (catalog,
    `SOURCE.json`) holds the URL and SHA-256, which per asset would cost ~60 tokens. No
    `parts_hash` or tags yet (tags come with the catalog entries of row 5.3).
  - A snapshot's definitions find their mesh files through the registry or disk when restored;
    the table does not carry mesh files yet.
  - tools/list stays under G0's 48,000 chars (47,981): the `mocap` help lost its list of
    databases (its no-args reply has them).
- **Review fixes** (9 Codex findings). Ids that make the same name (`Foo`/`foo`, `a/b`/`a_b`)
  get distinct ones (an id that already is its name keeps it, the others `_2`, `_3`...). A model
  more than 1% see-through (alpha mask or blend) is refused (`alpha: ...`): props are opaque. A
  single file in the `fail` tier is not written either. Placement other than the pack's pin or
  the default is recorded in `source.norm` (`"scale=0.5 place=center"`), which `check` replays. A
  file or folder inside a downloaded pack translates only its models (surveying part of a pack
  needs `out=`). Thin small parts (under 3 cm and 0.5% of the asset's box, plan §8.5 step 9) are
  `solid:false`, a mesh part too (mesh parts now take `solid`). Open surfaces of double-sided
  materials make the mesh file `two_sided`: the view draws its backs lit (`TWO_SIDED`), not as the
  cut-open cap (both windings would z-fight: the mesh pipeline does not cull). More than 16 mesh
  parts after copies is an error. `core/<name>` meshes load from the embedded files (the
  browser). Mini Dungeon re-surveyed: only floor-detail changed (5 stones `solid:false`, 1,013 →
  1,083 chars); 10 of its mesh files are two-sided.

## Asset plan 4.2, part 1: pack licences, credits, publish to LIB/core, review pages — 2026-10-12

The tooling half of row 4.2 of `docs/ASSET_SYSTEM_PLAN.md` (LIB-3, LIB-5). The W0 exemplars
follow in part 2, once row 3.3 lets props wear materials.
- **Licences** (`pav_tools/src/asset_library.rs`): every committed pack has a `PACK.json`
  (`pack title license credit source [catalog]`). `lib/` may hold CC0-1.0, CC-BY-3.0 and
  CC-BY-4.0, `lib/core` CC0-1.0 only (own work); test `committed_packs_are_redistributable`
  also checks each asset's `source.license`. `lib/core/PACK.json` and `review.tsv` are not
  embedded, and the index skips `PACK.json`.
- **Credits:** `assets reindex=<pack>` of a committed pack also rewrites
  `assets/props/CREDITS.md` (each pack's licence and credit line; local packs are not shared,
  so not listed); test `credits_file_is_current`. The studio package ships it, and the README
  links it. The plan's `assets credits=true|write` args are left out: reindexing writes the
  file, and the tools/list cap had no room.
- **Publish:** `asset_edit action=publish name=x if_revision=R review="ok: …"` puts a workshop
  asset into `LIB/core` after a sheet review of revision R (a newer revision is refused). The gate: no `check` findings, a description of 1-120
  characters, a category, 2-6 tags, a token cap by category (400 food/tool/signage, 600
  container/lighting/rock/vegetation, 800 most, 2,000 town/dungeon), references to BUILTIN or
  LIB/core only, and own work or a source naming the pack's licence (every asset with a `source`
  names one). It reads everything first, then writes `lib/core/x.json`, its index row, a
  `review.tsv` line (`name revision review`, a review never empty) and the credits, putting the
  files back if any write fails. `PACK.json` needs a title, credit and source. Test
  `core_assets_are_reviewed`: every core asset passes the gate and has a review of its current
  revision, so an edited core asset needs a new review. Other packs come from import (row 5.3),
  so publish has no `pack=` arg; the `review` arg was paid for by trimming the clip library's
  `load=` help (tools/list stays under 48,000 characters). The plan's refusal of WORKSHOP saves
  that depend on local-only sources is left out until an import brings such sources.
- **Review pages** (`scripts/review_page.py`): the lean gates' visual checks go to the user's
  eye. A manifest of items (captures, facts, a note) becomes one page, published as a private
  Artifact with the `db` capability: the user clicks ok / fix / drop (or keys 1-3, j/k to move)
  and adds notes, which save to the artifact's store for the agent to read back; without the
  store they stay in the browser and "Copy verdicts" gives them as text.

## Asset plan 4.1: library names and tiers, `assets find=`, assets drawn from game code — 2026-10-12

Row 4.1 of `docs/ASSET_SYSTEM_PLAN.md` (LIB-1, LIB-2) plus what Capital Strike asked for.
- **Names and tiers** (`pav_core/src/props/store.rs`): `BUILTIN/x`, `WORKSHOP/x`,
  `WORKSHOP_LOCAL/x` and `LIB/<pack>/x` (pack `[a-z][a-z0-9_]{0,31}`; `core` is the embedded
  one). The build script's new `ASSET_DATA` table embeds `assets/props/templates/` and
  `lib/core/**` (json, index) and replaces the hand-listed templates. `props::get` reads a
  pack's asset on first use: `LIB/core` from the embedded data, other packs from
  `disk_root()/lib/<pack>/` or `local/<pack>/` (native only); `props::resolve_ref` says why a
  name fails (unknown, with the nearest known name, or a file that does not compile), and rooms,
  `spawn_prop`, `room_check`, previews and `emit_asset` use it. Library assets are read-only:
  `asset_edit copy from=LIB/...` first. `WORKSHOP_LOCAL` saves to `local/workshop/` (git-ignored
  with all of `assets/props/local`). Existing names and `prop1-` revisions are unchanged.
- **Budgets and packaging:** tests `embedded_assets_fit_budget` (3 MB, 16 KB a prop, 64 KB a
  mesh), `embedded_library_is_valid`, `game_asset_refs_are_embedded` (every `asset`/`model` in
  rooms and game data is BUILTIN or LIB/core and resolves), `committed_packs_fit_budget` (40 MB,
  1 MB a file) and `index_files_are_current`. `.vercelignore` drops packs other than core, local
  tiers and fitted materials; `scripts/package-studio.py --packs a,b` ships on-disk packs and
  refuses more than 30 MB of them without `--allow-large`.
- **Retrieval** (`pav_tools/src/asset_search.rs`): each folder's `index.tsv` (`name cat size_cm
  parts tok fid src tags sockets note desc`; `assets reindex=templates|<pack>` writes it and
  keeps `note`, and `cat`/`tags` that a format-1 document cannot hold) is what queries read;
  workshop rows are made live. `assets find=` needs every word and ranks leaf 5, tag/socket/
  category 3, name 2, description 1, ties to fewer tokens; `category= tags= (@sit: a socket)
  tier= similar=NAME limit= page=`. Rows are `name cat size_cm parts tok tags desc`, cut to
  ≤ 116 bytes: 33-36 o200k tokens measured with tiktoken (the reply-budget test counts 3 bytes a
  token). The four templates got categories and tags.
- **Assets drawn from game code** (`pav_view/src/assets.rs`): `emit_asset(scene, name,
  Placement::at(pos).yaw(deg).id(id), seed, &palette)` draws a unit or a piece of scenery from a
  game's own state each frame, exactly what a placed copy draws (tested against `emit_prop`),
  with generated meshes cached across calls and sent once per scene. No `fx` particles (they
  need per-emitter state). `PropDef::varies` makes every seed of an asset without
  chance/jitter/pick reuse its compiled parts, so per-unit seeds cost nothing there.
- **Decisions:** `desc` joins the index so descriptions are searchable without reading assets;
  `params` waits for LIB-4; reply rows leave out `fid`/`src` while all rows are authored and own;
  `committed_packs_are_redistributable` and `CREDITS.md` move to 4.2 with the licences;
  `lib/core` stays empty (a header-only index) until 4.2 publishes reviewed exemplars; the
  tools/list cap goes from 47,000 to 47,500 characters for the new `assets` args.

## Asset plan 3.2: the renderer draws materials — 2026-10-12

Row 3.2 of `docs/ASSET_SYSTEM_PLAN.md` (MAT-2, MAT-3): procedural materials draw on the GPU,
pixel for pixel as the CPU reference evaluates them. Nothing in the game wears one yet: props
and statics name materials in 3.3, themes in 3.4.
- **Renderer.** `pav_render/src/shaders/materials.wgsl` (the kernel library, ported from the
  prototype with 3.1's fixes) is compiled in front of `scene.wgsl`. Materials are rows of a
  storage buffer (group 1, binding 2; bindings 0-1 are the font's), 368 bytes each
  (`GpuMaterial`, Pod, cast from `pav_core`'s packed words), grown to the next power of two and
  uploaded only when `Scene::materials_version` changes. `MeshInstance`, `SdfInstance` and
  `DynamicMesh` gain `material` (`slot | seed << 12`; 0 is the old path, untouched) and
  `MeshInstance` gains `ext` (half extents; set for rounded boxes, which are built at size).
  `Globals.params.w` is the pixel footprint (no derivatives, so the kernels are Tint-safe in
  loops and after `fs_sdf`'s discard); meshes pass a part-local frame from the vertex shader,
  SDFs build one along a→b. `shade` takes roughness/metallic (a cel highlight band for metals,
  a roughness-driven lit exponent); the outline buffer keeps the geometric normal. A slot past
  the table draws plain.
- **View.** `pav_view::materials::MaterialTable` (on `ViewBuilder`, `materials()`) interns
  (name, map, the role colours the layers use) into stable slots and attaches the table to every
  built scene; `refresh(lib)` re-packs rows in place after a library change, and
  `instance_generation` invalidates the static region caches, which bake the base colour.
  `MatSlot::param(seed)` gives the instance word (world maps take seed 0; `seed(entity, part)`
  for the others). `emit_shape` and `emit_object` take a material word; blocks, decor and props
  pass 0 until 3.3.
- **Checks** (the lean gate's objective part). Slot-0 captures of `test`, `town` and `level/3`
  at 640×360 are byte-identical to captures from before the change. `pav_view/tests/
  material_parity.rs` renders every kernel (variants as extra layers) world-mapped on a floor
  and object-mapped on a turned, scaled, seeded slab, and compares with `eval_packed`: 100% of
  pixels within 1/255 in all 20 cases. `pav_render/examples/material_bench.rs` (a Shardfall-like
  room at the game camera, 960×540, llvmpipe): 68.9 ms with materials off, +16% typical, +48%
  with three-layer mossy stone on every surface (D8 budgets +25% and +60%).
  `scripts/check-wgsl.sh` dumps every renderer module (`examples/dump_wgsl.rs`) and compiles it
  with `createShaderModule` + `getCompilationInfo` in headless Chromium: all clean.
- **Decisions.** A palette with new role colours gets a row of its own instead of re-packing in
  place, so a cached instance never shows another palette's colours; slots aren't freed in a
  session (4,095 at most, then a material draws in its plain colour; a warning past 256).
  Table versions are unique across tables, so a renderer that outlives a view never keeps a
  stale table. The prototype folder `docs/asset_plan/prototypes/materials/` is removed.
- **Shared target dirs.** Cargo hashes workspace crates by their path relative to the
  workspace, so two worktrees building into one `CARGO_TARGET_DIR` overwrite each other's
  crates and can silently test another checkout's code. A per-package profile tweak (e.g.
  `--config 'profile.dev.package.pav_core.codegen-units=255'`, likewise `pav_render`) gives a
  worktree its own crate hashes while sharing the compiled dependencies.

## Asset plan 5.1: the import refactor and the reading half of `asset_import` — 2026-10-12

Row 5.1 (I1 + I2) of `docs/ASSET_SYSTEM_PLAN.md`, moved ahead of Phases 3-4 as §11 allows.
- **I1, no behaviour change.** What the motion importer shares with the asset importer moved to
  `crates/pav_tools/src/import/`: `fetch` (downloads; `cache_dir_for("assets")` =
  `$PAV_ASSET_CACHE` else `.cache/assets`), `catalog` (`Json`, `Catalog`, `Entry`), `ledger`
  (`Ledger`, `csv_line`), `gltf` (the container, accessors, matrices, node hierarchy) and `report`
  (`write_set_to`, the clip report, `set_out`). `mocap` re-exports them, so old paths hold.
  Hardened on the way: GLB chunk types, `bufferView.buffer`, view bounds with checked arithmetic,
  accessors capped at 16M elements, zip entries CRC-32-checked and capped at 256 MiB inflated,
  names written to disk as their base name. `cargo test -p pav_tools` passes unchanged and
  `clip_import` rebuilds MESH2MOTION byte for byte as before the move. The committed
  `anim/mesh2motion.json` differs from today's rebuild only by one legend line added to
  `clips.rs` after it was made (and the title and credit it was given by hand).
- **I2, one intermediate.** `import::scene::Scene` (nodes, world-space meshes in metres with CCW
  front faces, linear colours, materials, decoded images). Readers: glTF 2.0 in-house (.glb;
  .gltf with .bin files or data URIs; indices and strip/fan modes; normals, two UV sets, vertex
  colours; sparse accessors; materials with KHR_texture_transform, emissive strength and unlit;
  PNG images; skinned meshes in their bind pose; required Draco/meshopt/Basis/WebP named in the
  error) and OBJ/MTL through `tobj` 4.0.3 (`Kd` linear, `d`, `Ke`, `map_Kd`; v turned down).
  JPEG is listed but not decoded (deferred, I9). `import::normalize`: up axis, yaw in exact
  quarter turns, metres per unit, `place=keep|floor|center`, inside-out primitives flipped,
  0.1 mm welds, connected parts per (node, material), face colours (base × texel × vertex colour,
  in linear light) and a main-colour palette merged in Oklab.
- **The tool, read-only for now.** `asset_import`: no args, the library directory; `get=lib/pack`
  downloads a pack pinned in `assets/catalogs/<lib>.json` (whole zip up to 64 MB with its SHA-256
  checked, else members by ranges; git sources as listed files at a commit), unpacks only the
  model folder and the licence, checks the licence's SHA-256 and writes `SOURCE.json`;
  `from=<model> list=true` summarises one model, `from=<folder> list=true` a row each;
  `survey=lib/pack|folder` writes a census ledger (`id file tris mats tex comps size_cm flags`,
  the fit columns empty, notes kept). Kenney Mini Dungeon 2.0 is pinned: 30 models read in
  0.17 s, 5,493 triangles, median 4 parts, two skinned characters; two surveys give identical
  bytes.
- **Khronos corpus.** `tests/import_khronos.rs` (ignored; downloads 12 core models at commit
  `edc7c9e`): all 12 read. OrientationTest's arrow tips land 0.003 units from their targets,
  NegativeScaleTest's faces all agree with their normals, sparse values apply, alpha modes,
  vertex colours, second UV sets and texture transforms read. The `gltf` crate fallback is not
  needed.
- **Decisions.** Sizes are reported in cm (D1) while the `Scene` stays in metres (§8.4).
  Placement is `place=` in catalogs and the tool: the plan's catalog example used `origin` for
  both the credit text and the placement. `list=true` is the per-model summary; `find=`,
  `from=` translation, `catalog=`, `check=`/`compare=` and the licence gate arrive with rows 5.2
  and 5.3. KayKit's GitHub listing needs the API, which this container's proxy refuses; git
  sources take an explicit file list until then. `tests/mocap.rs` keeps its own glb helper so the
  existing tests stay untouched; `tests/common` has the importer's builders. G0's tools/list cap
  in `tests/asset_errors.rs` rises from 47,000 to 48,000 chars: the list stood at 46,994 and
  `asset_import` adds 956 (§8.2 budgets up to 2 KB).

## Asset plan 3.1: materials, the core and the CPU reference — 2026-10-12

Row 3.1 of `docs/ASSET_SYSTEM_PLAN.md` (MAT-1): procedural materials exist as data and can be
evaluated on the CPU. Nothing draws them yet (3.2), and props, statics and themes don't reference
them yet (3.3, 3.4).
- **Files.** `assets/materials/*.json` and `pb/*.json` (12 seeds, moved from
  `docs/asset_plan/examples/`) are embedded by `pav_core/build.rs` as `MAT/oak_planks`,
  `MAT/pb/gold` and so on. A strict reader (`material/schema.rs`) gives errors with the path and a
  fix (did-you-mean, ranges, "lengths are in cm"); lengths become metres on read, so the same
  material in cm or m packs identically. `read_inline` is the seam for props' inline materials.
- **Rules.** `base` inherits with a shallow merge, `layers` replaced wholesale, at most 4 hops, no
  cycles. Budgets: ≤ 3 layers, ≤ 4 cell colours, a warning above 6 cost units; legibility
  warnings for features under 5 cm or gaps under 1.5 cm. Every seed loads clean (the costliest,
  mossy_stone, is 5.5 units).
- **CPU reference** (`material/eval.rs`): a line-for-line port of the prototype's WGSL kernels and
  its CPU mirror (same PCG hash, value noise, fbm octave fade, pulses, cell code), reading the
  same packed 368-byte row the GPU will read, so 3.2's parity test compares like with like. The
  `cover` quantile tables are regenerated by a test. An eval golden hashes 64 samples per
  material in four setups, quantised to 8-bit sRGB so it survives libm differences.
- **Decisions.** `angle` is refused for now (no kernel rotates; only the deferred texture fits
  wanted it). Each layer's salt comes from its index and `seed`, not the material name's length as
  in the prototype, so renaming a material keeps its look and `seed` re-rolls a layer. The
  prototype's undocumented shingles flip and two debug kernels are dropped.

## Test games: a feedback log and a single-file web build — 2026-10-12

The user tests the engine with test games: a fresh agent builds a vertical slice of a 1985-2015
classic on it, then writes a candid one-page evaluation of the engine. Results go to
`michaelcrosato/ai-hub` as one self-contained HTML file each.
- **`docs/FEEDBACK.md`** keeps one entry per game (result, agent, cost end to end from the
  transcript, the evaluation's verdict, what was checked and acted on) and a tally of asks, so
  repeated problems and unused features show up. Larger engine work waits for a pattern.
- **First game: Capital Strike**, from Jungle Strike (1993; SNES, Genesis), by Sonnet at medium
  effort in its own worktree: 1.65 h, 170 model calls, about 6.5M tokens weighted by price. The
  renderer, wasm shell, audio synth and headless tools carried it; about 4,000 lines of gameplay
  went into a game layer the engine has no facility for, and it used no props.
- **Acted on now:** `scripts/build-web.sh --single-file` writes one page with the wasm-bindgen
  glue inline and the wasm gzipped in base64 (unpacked with `DecompressionStream`): 9.7 MB for
  Shardfall, from file:// or any host with no other requests. `--title`, `--description`,
  `--theme-color` fill what ai-hub reads; `--scene` bakes a start scene that a query still
  overrides. The page is generated from `web/index.html`, which now loads either the inline game
  or `./shardfall.js`. Also: AGENTS.md no longer implies the helicopter and `health.rs` are a
  ready weapon and damage layer, and the asset plan's row 4.1 gains drawing a library asset from
  game code.

## Asset plan re-plan: Phases 3-6 slimmed, lean gates — 2026-10-12

The user answered the G2 escalation: finish the asset system with only the features that are
needed and showed a benefit, and test it the cheap way.
- **G2 closed.** Format 2 stays: it works, agents' assets are accepted more often (29/30 against
  25/30) with half the lint findings, and it was not shown to look worse. Its cost and looks
  claims count as no proven benefit.
- **Testing budget.** The user's prototype testing policy is now a section of `AGENTS.md`: the
  fewest runs that give confidence, objective checks first, the user's eye on a comparison page
  for looks, cost counted end to end, and a cost estimate before any bigger test.
- **Lean gates** (plan §10.3) replace G3-G5's benchmark batches and judge panels: each row's own
  objective checks, a review page for visual changes, and at most 6 end-to-end runs where cost is
  the claim.
- **Kept, 11 rows:** materials (core, renderer with parity and budget, props and tools, theme
  materials), the library core (names, tiers, retrieval, credits, ~30 reviewed exemplars, static
  props and data-driven dressing), the import pilot (readers, fit, CPU metrics, catalogs and the
  licence gate) and its scale-out after a GO.
- **Deferred:** parametric families, exemplar waves to ~520, theme kits, item and weapon models,
  monster gear, town as data, texture-library fits, the Physically Based importer, extra material
  growth, the GPU fit cross-check, re-authorings beyond the core set, and every judge panel. Test
  games built on the engine decide whether any of them returns.

## Asset plan: G2's token pass doesn't hold end to end — 2026-10-12

A correction to the G2 record in the next entry, from the session's own transcripts. The NO-GO
stands and the plan stays stopped at row 2.5.
- **What the token checks leave out.** `tok_x` and `tok_cum` count what crosses the wrapper: the
  docs, commands, replies and images. Every model call of an author agent also re-reads the
  agent's fixed prompt and tools, about 55k tokens before its first command, and a run's own
  content is only 11-14% of what it reads. So a run's cost follows its number of model calls.
- **End to end.** `scripts/asset_bench/results/agent_tokens.tsv` has each author run's model
  calls, context sizes and visible output. Compared as the gate compares (each of the 24
  authoring tasks against the mean of arm A's runs; medians of the per-task ratios), with the
  fixed prompt held at arm A's 54,827 tokens (F2's batch got 59,280 for reasons outside the
  format):
  - Tokens read, cached or not: arm F 1.20 times arm A's (lower on 9 of 24 tasks), arm F2 1.01
    (12 of 24). Model calls per run (median): A 5, F 7, F2 6. The harness's `turns` count
    wrapper calls only.
  - Priced with every read as a cache read (a tenth), each run's own context written once
    (1.25) and its visible output (tool calls and text, in o200k tokens) at 5: F 1.10, F2 0.91
    (lower on 15 of 24). The transcripts keep no hidden reasoning, so that is left out.
  - Caveat: arm A ran about ten hours earlier with a prompt one line shorter.
- **So** round 2's wrapper saving (`tok_x` 0.51, `tok_cum` 0.56) mostly doesn't carry through:
  end to end, F2's runs cost about 9% less than arm A's, lower on 15 of 24 tasks, which these
  runs can't tell from noise. Its other objective results stand (29/30 accepted against 25, lint
  findings per accepted asset 0.48 against 1.08, median failed calls 0), and the quality vote
  stays a fail.
- **What the testing cost.** The session that ran rows 0.1-2.5 took about 13 hours. Weighting
  tokens by price (cache reads 0.1, cache writes 1.25, output 5), it used about 127M, about 40%
  of it on benchmark runs, judging and their analysis (G2 alone about 35M). Each of the 288 judge
  agents read about 120k tokens, nearly all of it fixed prompt, to look at one image and a short
  prompt (about 1.6k tokens). The largest single cost was the main session re-reading its own
  context, a median of 442k tokens on each of 1,942 calls: about two thirds of the total. How
  testing and the gates change is the user's call, asked in chat.

## Asset plan 2.5: format-2 docs, the fixed bench, and a NO-GO at gate G2 — 2026-10-12

Row 2.5 of `docs/ASSET_SYSTEM_PLAN.md` (F8, EVAL-5). The row's work landed, but gate G2 failed
after its one remediation round, so the plan stops here: Phases 3-6 wait for the user. No kill
criterion (K1-K3) held in either round.
- **Docs and the bench (F8).** `docs/ASSET_STUDIO.md` teaches format 2 with the format-2 bench as
  its example. A test checks that the doc names every key, shape, socket, look and op the reader
  checks, and that its bench reads, compiles clean and takes the doc's patch. `BUILTIN/bench`'s
  rear legs now lean with the backrest instead of piercing it (still format 1; 220x142x98 cm,
  clean check). `asset_edit action=schema` returns format 2's guide unless `format=1` is passed,
  and `inspect legend=true` gives the legend of the asset's own format.
- **Harness.** `bench.py pairs` stacks each authoring run over or under the baseline's run of the
  same task (hashed names, random order). `report --vs` applies G2's pass checks and kill
  criteria. `score` re-scores every stored run with the newest build.
- **Format checks: pass.** Revision goldens, the §5.9 corpus, and format-1 template scenes and
  compounds are unchanged. A 1,024-part asset compiles in 0.42-0.44 ms, and a placed copy
  serialises in under 64 bytes.
- **Round 1, arm F (`8a0764d`): fails on tokens.**
  - Results: 30/30 runs accepted against arm A's 25 of the same 30 tasks. Median ratios to arm A
    were `tok_x` 0.857 and `tok_cum` 1.217 for authoring (limits 0.75 and 0.65) and 0.534 for
    edits. Median failed calls were 1 over all 30 runs (3 over the authoring runs alone). Arm F
    won 15 pairs and lost 9; rubric Δ +0.10.
  - Where the tokens went: 8 runs sent the doc's multi-line example a line at a time, failing up
    to 20 lines each, with every piece echoed back. 29 runs followed each sheet with a
    520-910-token `capture`, as in the run README's example. In 9 runs a create failed on a
    misuse (`cycle` on the node, `facing:"up"`, `height` beside from/to), and 4 runs re-sent
    `create` on an existing name. Runs took a median of 3 turns; arm A's took 1.
- **Remediation (docs, errors, defaults; `c0ae045`).**
  - Docs: both examples are whole one-line commands. The loop makes and shows the object in one
    go, says the sheet is the image (no capture needed) and stops when check and sheet are
    clean. `create` versus `replace`, `cycle` inside the copies, `facing`, the rounded_box radius
    and which findings are faults are spelled out. The doc went from 1,858 to 1,719 tokens.
  - Errors: the REPL answers each piece of a split JSON command with one short line, and two
    commands on one line with a hint. `cycle` on a node and direction words (`up`, `left` ...)
    get fixes. `create` on an existing name points at `replace`.
  - Check: `mirror_overlap` compares the parts' boxes, not their origins, so an off-centre blade
    no longer warns.
- **Round 2, arm F2 (`c0ae045`): fails on quality.**
  - Tokens pass: authoring `tok_x` 0.511 and `tok_cum` 0.561, edits 0.392. 29/30 runs accepted
    (arm A 25), with median failed calls 0, median 2 turns and 4 calls, and 3 captures in 30
    runs (58 in round 1).
  - Quality fails: arm A's asset won 14 of 24 pairs. Arm F2 won 10 with no ties, where parity
    needs 12, and the rubric Δ was −0.183 (limit −0.1). Judges marked down a brazier lost in
    its own glow, sacks that read as vases, merlons sitting on top of a wall and a cart load
    shaped like an egg.
  - The one rejected run (P09) left a tree 0.9 cm off the floor: its agent read a patch reply's
    empty `check`, which lists only new findings, as a clean asset.
- **Verdict: NO-GO.** Round 1 met quality but not tokens; round 2 met tokens but not quality. The
  gate needs both in one round, and its one remediation round is spent. The judging is noisy
  against identical arm-A assets: 11 of 24 tasks changed outcome between the rounds, and turn
  counts do not separate wins from losses. Pooled, the format-2 arms won 25 of 48 pairs. Whether
  to stop, re-judge or change the gate is the user's call; nothing past row 2.5 has started.
  That question is logged in `docs/ESCALATIONS.md`; until the user answers, the plan stays
  stopped.
- Everything that landed stays: format 2 reads, compiles, draws, patches and saves, and the
  remediation's docs and errors are what arm F2 measured. Every final asset is text in
  `scripts/asset_bench/results/assets/G2/`; the run logs and images are in `.cache/asset_bench/`.

## Asset plan 2.4: format-2 patches, one definition per snapshot, seeds — 2026-10-12

Row 2.4 of `docs/ASSET_SYSTEM_PLAN.md` (F6, F7). Format-2 assets are edited by patch, a snapshot
carries each definition once, and placed copies take a seed and a palette.
- **Patch ops on format 2** (`props/patch/v2.rs`). A batch applies to the document's format-2
  view, then the result is read, checked and compiled whole, at most 1,024 ops, atomically.
  - Targets: `part` (dotted through groups), `parts:[…]`, `material`, `socket`, or none for
    the document's own fields. `fields` take dotted keys (`"radial.count":12`) and `null`
    deletes; a `type` replaces the shape fields, and `size`/`half` (or `height`/`half_height`)
    replace each other.
  - Ops: set, add (into a group by a dotted id), remove, rename (attach and socket targets
    follow; for a material, its `mat`, cycle and remap references), copy, mirror, array, expand,
    move, scale and unit. Each problem names its op (`ops[0] stones.ring.radial.count: 0 is
    outside 1 to 64`), compile errors too.
  - `expand` replaces a replicated node by parts `<id>_<i>` placed where its copies were: ends
    stay ends (a spin keeps the cross-section turned), positions take yaw/pitch/roll, attached
    copies shift their offset, cycle entries become each copy's `mat` or `color`, and an arc
    keeps its facing on quarter turns (other turns are refused). An attachment to one copy
    follows it; one to the whole node is refused. So is a node a seed varies (`chance`,
    `jitter` or `pick` in it or inside it, or a `pick` on its group), since new names would
    draw its copies anew. Tests expand the fixtures' 6 replicated nodes without such variation
    (the other 5 are refused), and radial copies of ends, of turned wedges, of attached tabs
    and of arcs, and compare every compiled part's tint and hull (within 0.01 cm).
  - `unit` converts every length (parts, steps, light radius, fx area, sockets, material
    pattern sizes); `scale` multiplies lengths about each part's centre (an attached part
    keeps its offset), or the whole asset about the origin (a reference's `scale` grows with
    it). Every fixture converted to metres
    and back compiles to the same parts.
  - Format-1 assets keep format 1's own batches (set, add and remove of format-1 fields, with
    the same messages); other ops go through the format-2 view, and the result saves in format
    1 while it fits.
- **Tools.** `asset_edit action=patch` edits format-2 assets. `action=inspect resolved=true`
  lists every drawn part in the asset's unit: type and size, then from/to for a part placed by
  its ends, else pos and yaw/pitch/roll, and `mirrored` for a mirror copy. `action=schema
  format=2` is format 2's guide with an `ops` topic (the default stays format 1 until row 2.5).
- **Snapshot dedupe** (`props/table.rs`). `SimState::prop_defs`, declared first (a test checks
  the field order), holds each definition the placed copies use once, with what their
  references compiled against; a copy names its definition by key. A `PropInstance` is 59-61 B
  for the templates, and an extra bench costs its 411 B entity instead of also carrying its
  1,079 B definition. `state_hash` hashes the keys. `snapshot()`, `save_state` and `restore`
  rebuild the table from the placed copies, awake or asleep. Snapshots from before the table,
  with definitions inline, still load to the same `state_hash`, and save with a table again.
- **Seeds and palettes.** `PropInstance` gains `seed` (the variant it draws and collides with)
  and `roles` (colours for `$wall`…, else `DEFAULT_ROLES`). `asset_spawn` takes `seed=` and
  `roles=`, `asset_preview` and its contact sheets `seed=`. Room objects take `seed` and `roles`
  (written back by the room editor, documented in `rooms/_template.toml`), and `room_check`
  names an asset the library lacks, with did-you-mean.
- Fix: the end-to-end test stool from row 2.3 had its three legs in one place (a `radial` of
  radius 0 turns copies about their own centre); they now stand 12 cm out.
- Review fixes: `expand` refused nothing a seed varies (above) and panicked on a cycle without
  entries, which it now refuses; scaling an attached part about itself multiplied its offset;
  `inspect resolved=true` put an arc's ends beside its axis; and `asset_preview seed=` framed
  seed 0's bounds instead of the variant it shows.
- Decisions:
  - `ObjectDef.params` waits for LIB-4, with `PropInstance.params` (§5.5): before parametric
    families there is nothing for a room's params to set.
  - A snapshot key is the FNV-1a hash of `PropDef::key` (a u64), so a copy fits in 64 B with
    its asset name.
  - The placement tools name the variant `seed=`, as the plan does. Like other tools' seeds, a
    one-shot `pav <tool> seed=N` also seeds that call's session.
  - `tools/list` stays under 47,000 chars (46,993) with the seven new arguments, by shortening
    the asset tools' argument descriptions. Dogfood probe 21 (a `mirror` op with `path` on the
    format-1 well) now gets format 2's reply: `path` is unknown, address a part with `part`.

## Asset plan 2.3: compiled parts drive every consumer — 2026-10-12

Row 2.3 of `docs/ASSET_SYSTEM_PLAN.md` (F5, TOOLS-10 and lint on compiled parts). Everything
that draws, collides with, measures or checks a prop now reads its compiled parts, so format-2
assets can be created, drawn and placed.
- **Definitions everywhere.** `props::get` returns the `PropDef`; `install(name, def)` returns
  the assets that reference it, recompiled; the library keeps definitions only. `PropInstance`
  and `PropFrame` hold the definition. Snapshots still embed each instance's document: a
  format-1 definition writes exactly the bytes it always wrote (state hashes of existing worlds
  are unchanged), a format-2 one its canonical document and the definitions its references
  compiled against, compiled again from those alone on load.
- **Exactly format 1.** A part's box is now exact per shape (`centre`/`extent`, format 1's own
  formulas for its shapes) and `bounds(scale)` matches format 1's bounds bit for bit at any
  scale. Frames skip identity turns instead of multiplying by them, so a format-1 part keeps its
  rotation's signed zeros. Tests compare the old and new paths: the renderer's mesh, SDF and
  light lists (`pav_view` build.rs) and the physics compounds (`prop_instances.rs`) are
  identical for the templates and both dogfood files at three scales and poses.
- **Drawing** (`pav_view/src/build.rs`): `ViewBuilder::emit_prop` draws each part through
  `emit_prim`. Format 1's shapes go through `emit_shape`; ellipsoids use the sphere mesh, plain
  cones the cone mesh, round cones the distance field; the rest are generated meshes, built
  once per key, kept by the view builder (up to 256) and sent once per frame. Part lights go
  through `fx::light` (radius times the instance scale); part emitters through the same carry as
  objects', keyed by (entity, emitter). Only parts without a light of their own add the emissive
  glow light. `sway: leaves` sets the sway flag and `grass` draws a tuft. Theme roles take
  `DEFAULT_ROLES` (part, light and emitter colours alike); jitter tints multiply. Hidden parts
  are not drawn. A new previewed prop (or a contact sheet) clears the particles left by the
  last one.
- **Collision** (`prop_instance.rs`): a compound of the solid parts, hidden ones included.
  Format 1's shapes are built as before; capsules with equal radii are capsules, plain cones
  cones, tubes 12 boxes round the wall, tori a ring of up to 12 capsules, and everything else a
  convex hull. More than 256 shapes is a compile error ("mark decorative parts solid:false").
  The fixtures give 7, 42, 16, 0, 64, 15, 3 and 10 shapes. Nav marks solid resolved boxes.
- **Lint** (`props/lint.rs`) runs on the drawn parts of the compiled asset. Generated shapes,
  ellipsoids and round cones count by their box and never hide or cover another part. The
  compile warnings join the findings (its box-contact `floating` gives way to the exact one, and
  `unit_suspect` now names the unit). `hang` and `grip` sockets anchor the asset at that point
  and `wall_mount` at its wall, instead of the floor. The examples: the bench's leaning rear
  legs dip 0.8 cm under the floor, the stall keeps format 1's four crate faults, the well's
  water pokes through its middle stones, the sword and torch are clean.
- **Tools.** `asset_edit` creates, copies, replaces, undoes and redoes documents of either
  format, saved in the lowest format that holds them; `patch` stays format 1 until row 2.4 (a
  format-2 asset answers "send the whole document with action=replace"). Undo steps are JSON
  documents (older typed files read the same way). `check` and the cost line work on compiled
  parts (generated meshes, ellipsoids, cones and part lights count), `inspect bounds=true` lists
  resolved parts, `assets` lists every definition, saved files whose references load later in
  the folder wait for them, and placed copies of dependents refresh too. An end-to-end test
  creates a format-2 stool, checks it, renders it (the generated ring is one uploaded mesh and
  the triangles match the cost line), places it (16 shapes), replaces, undoes and redoes it.
- **Native Object Studio** (TOOLS-10, upkeep only): it lists every definition; format-1 parts
  keep their drafts (the definition's format-1 view is the adapter, so no `V1Part` type was
  needed), and format-2 assets are edited as whole documents in the JSON editor.
- The conformance fixtures moved to `pav_core/tests/fixtures/props/format2/`, where the view and
  tool tests read them too. The asset studio smoke test passes 13/13.
- **Review follow-ups from row 2.2** (the Codex review of its PR, each finding verified first):
  - A reference resolves its document in place, with the caller's seed and its parts' full
    ids, so each copy varies on its own and seeds reach inside. Its `remap` swaps materials
    inside the referenced surface cascade, so explicit colours still win.
  - `remap` keys are checked against the referenced asset's materials, with did-you-mean.
  - A reference's lights and emitters count toward the limits of 4.
  - A definition keeps the definitions its references compiled against; every seed variant
    uses them.
  - Removing an asset that others reference is refused, and `asset_edit` refuses such an undo
    before it touches disk.
  - Not changed: `attach` resolves against the target's authored placement, before its
    chance, jitter and pick. Moving attachments with a jittered target would mean resolving
    anchors per seed and per copy; no asset needs that yet.
- **Review follow-ups from this row** (the Codex review of its PR, each finding verified first):
  - A snapshot carried a format-2 instance's own document only, and a restore compiled its
    references against the live library: editing a referenced asset changed a saved world and
    removing it broke the load. It now embeds `{"document", "refs"}` with the definitions the
    references compiled against, and a restore reads only those.
  - `asset_edit` wrote the file and its history before the registry could refuse the edit (a
    stool replaced to hold the pair of stools that holds it). It now asks first
    (`props::check_install`/`check_remove`) and writes nothing on a refusal; if publishing still
    fails, the asset file and its history are put back.
  - The file watcher retries a file that failed while others in the same batch load, so a file
    that references one later in the batch loads in the same pass.
  - `asset_preview views=true` on a prop that draws nothing (every part hidden or left out at
    seed 0) says so instead of framing an empty sheet.
- Decisions:
  - Undo history as JSON documents moved here from F6: format-2 creates need it.
  - `grip` sockets anchor the floor rules like `hang` (the plan named `hang` and
    `wall_mount`): a held item is not meant to stand on the floor.
  - `inspect resolved=true` moves to row 2.4 with the other `asset_edit` changes (F6).
  - `PropInstance` gains its seed and palette with row 2.4's seeds and rooms (F7), and params
    with parametric families (LIB-4); until then copies draw seed 0 with the default palette.

## Asset plan 2.2: format 2 compiles — 2026-10-12

Row 2.2 of `docs/ASSET_SYSTEM_PLAN.md` (F3, F4 and the §5.9 conformance test). A prop document
of either format compiles to resolved parts, the form the consumers will draw, collide and
measure from row 2.3.
- **Compile** (`props/compile.rs`): `compile(&Doc, deps, seed) -> CompiledProp` (parts, bounds,
  sockets, lights, fx, warnings), pure and deterministic (f32, BTreeMap order, depth first,
  copies in index order, metres). It covers all of §5.4. From/to frames: local y from → to,
  local z the parent's up made perpendicular, `spin` about the axis. `axis` uses the base
  rotations of §5.2 before yaw, pitch and roll; an arc turns about its axis to stay centred on
  `facing`. Groups carry their frame and surface. Copies: arrays by `step` or `span`, grids with
  `index = ia + a·ib`, and radials turning each copy, with angle 0 at +z for a y axis and +y
  otherwise; `cycle` entries set a copy's material or colour. Mirrors map a whole subtree through
  the reflection, and only leaves turn proper (a `mirrored` flag reflects local x). `attach`
  finds the face, edge or corner centre of the target's box in the parent frame, the target's
  ends, or a `[u,v,w]` point; the attaching part's own anchor defaults to the opposite side. Refs
  inline the referenced asset's parts as `id.part`, through scale and mirrors, with `remap`. The
  surface cascade takes the nearest explicit field, then that level's material. Variation is
  seeded per part: FNV-1a of `"{seed}:{id}:{field}"` drives `chance`, `jitter` (position,
  rotation, scale, colour) and `pick`, so adding a part reshuffles nothing else. Lights, fx,
  `sway`, `hidden` and sockets are resolved too. Warnings: `unit_suspect`, `floating` (box
  contact at 0.5 cm, up to 10 groups), `sdf_heavy`, `frame_turn`, `mirror_overlap`. Limits:
  1,024 parts and 64 generated meshes.
- **Exact format 1.** Frames keep their rotation as a quaternion with mirror signs, so a format-1
  part compiles to exactly its own position, rotation and shape (a capsule's cap centres at ±
  `half_height`), bit for bit, for the templates and both dogfood files. The renderer's instance
  lists can then stay identical when the consumers switch in row 2.3.
- **Generators** (`props/geom.rs`): the resolved `Primitive` with its local box (an arc's box is
  its visible sector) and hull points. The meshes the renderer lacks are generated: frustums
  (tapered or cut cylinders and cones), tubes, tori, wedges, lathes and extrusions. The first
  four are unit-normalised like the renderer's meshes, so one mesh serves every size. Lathes and
  extrusions are absolute; a mirrored extrusion is reflected and rewound. Keys are FNV over
  quantized parameters (thousandths, tenths of a degree, tenths of a millimetre). Every mesh is
  closed and faces out (welded edges pair up, the signed volume is positive).
- **Definitions** (`PropDef`): the library holds each document with its revision, its compiled
  parts (seed 0), up to 64 seed variants, its references and their depth (at most 3), and a key:
  the revision, or with references `propk-` over the revision and the referenced keys.
  `install_def` returns the definitions that reference the installed asset, which it
  recompiles; an asset that would reference itself is refused. The consumers keep reading each
  definition's format-1 view (`props::get`) until row 2.3; format-2 definitions have none.
- **Conformance** (`pav_core/tests/prop_format2.rs`): every §5.9 golden holds on the first run.
  The counts are bench 7, greatsword 9, stall 46, torch 6 and well 53. Among the others:
  `leg_back~x` at (−85, 70.5, −41) with pitch −12.01; the well's `stones[1].ring[3]` and
  `roof~z.slab` (yaw 180, pitch 35); the stall's `crate[1].fruit[5]` at (78, 129.06, 53.8); the
  pommel at y −40.5. The probes resolve `arm~x.hand`, the cascade's #30c040, and the attached
  cube and knob. Compiling twice gives identical bytes; the five examples and the templates warn
  nothing. In release a 1,024-part asset compiles in about 0.4 ms on this container (budget 1
  ms): placements are computed once per sibling map, the cascade borrows from the document,
  boxes come from absolute rotations, and mesh keys hash without a buffer.
- Decisions:
  - Format-2 `create` stays refused until row 2.3, when the consumers draw compiled parts, so
    no asset is ever saved that the engine cannot draw. The plan's row list said "until 2.2".
  - `attach` targets are the attaching node's siblings (`group.part` reaches inside one): a
    copy of a group then attaches inside itself. The checker no longer falls back to the top
    level.
  - The mesh-file loader of F4 moves to row 5.3 (I3), which writes mesh files; nothing reads
    or writes them before. Mesh nodes stay "not available yet".
  - Theme roles default to neutral stone and a warm light (`DEFAULT_ROLES`).
  - `PropInstance` gains its seed, roles and params with the consumers (2.3) and snapshots (2.4).

## Asset plan 2.1: format 2 reads, checks and writes — 2026-10-12

Row 2.1 of `docs/ASSET_SYSTEM_PLAN.md` (F1, F2), the first of Phase 2. Format 2 is read, checked
and written, but not built: compile is row 2.2, so an asset that needs format 2 is refused with
the reason, after its errors.
- **Source model** (`props/doc.rs`): `Doc` is the document as written, in its own unit: a tree of
  nodes (primitive, group, `ref`, mesh), materials, sockets, tags, category, source and fit, each
  optional field kept as written (None: not written). Both formats read into it; a format-1 file
  is in metres and its nested `shape` maps onto the flat part. `PropAsset` stays the built model
  the engine uses until the consumers move (F5).
- **Reader.** `read::migrate` routes by format and refuses a newer one ("format 3 needs a newer
  engine (expected 1 or 2)"); 1→2 needs no rewrite of the Value. The format-2 check
  (`props/read/v2.rs`) builds the typed model as it reads: field tables per node kind; types and
  ranges in the document's unit (a length error names the unit, and a metre value in a cm
  document gets the conversion); one of `pos`, `from`/`to` or `attach`(+`offset`); `from`/`to`
  only on the six end-placed types and never with `axis` or Euler angles; `spin` only with them;
  box sizes `[x,y,z]` or `[across,thick]`; capsule ends at least `r + r_end` apart; the tube,
  torus and rounded-box radius limits; `facing` across the axis in the parent frame; one
  replication per node; cycles of material keys, hex colours and roles; `hidden` parts solid;
  material keys with did-you-mean; attach targets resolved siblings first (a copy needs its
  index, a mirror copy its `~axis`; attaching to itself, its own group, its own part or round in
  a circle is refused); `ref` targets that exist; the limits (256 nodes, groups 4 deep, 64 copies,
  grids 32×32 and 256, 1,024 parts, 4 lights and 4 fx after copies); and every part gets a colour
  from itself, a group, the root or a cycle. The guesses in §5.7 get their fix (colour,
  rotation, position, dimensions, half_extents with the doubled size, diameter with the halved
  radius, material, length, children, count, collide, cube, frustum, ring, ramp, mesh, a nested
  `shape`), and a fix that names a field replaces that field's "missing" line. An unknown key
  lists the valid keys only when it has no fix, since a node takes about thirty.
- **Not yet available**, and the errors say so: library materials (`MAT/…`, Phase 3), mesh parts
  (Phase 5), `params`/`presets` (Phase 4). Inline materials are checked against the 14 patterns
  and their parameter names; layer values stay checked JSON until materials are evaluated (MAT-1).
- **Writer and revisions** (`props/write.rs`): §5.1's layout. A header line (format, name, unit,
  the root's surface defaults); each section on a line; each map entry on its own line, group
  children indented two spaces per depth; §5.1's key order; numbers as the shortest f32 round
  trip, zero as `0`. Fields are written as written: an explicit default stays, since surface
  fields cascade and an explicit `look:"cel"` overrides a group's look. Map entries are written in key order: tool inputs arrive as JSON objects
  with no order, and a revision must not depend on how a document arrived, so the plan's
  examples (the bench lists its seat first) read to the same text. `prop2-` revisions hash the
  compact text (the same without line breaks), so a layout change keeps them. `needed_format` is
  1 for metres with only format 1's shapes, fields and keys; such a document is written as format 1
  and keeps a `prop1-` revision.
- **Tools.** `PropAsset::from_value` reads format 2 whole. A document format 1 holds is built and
  saved as format 1; anything else is refused at its first format-2 feature: `unit: unit "cm"
  needs format 2, which this engine checks but cannot build yet — write format 1 (asset_edit
  action=schema)`. The tools' field guide stays format 1; `props::format2::schema` holds format
  2's (legend, document, node, shapes, materials, limits) for row 2.5.
- **Tests.** `pav_core/tests/prop_format2.rs` holds the five examples and three probes inline, in
  canonical form (the §5.9 corpus; compile goldens join in 2.2). Each rewrites byte-identically
  with a pinned `prop2-` revision, the authored bench and the probes' layouts read to the
  canonical text, a document using every field round-trips, and the four templates and both
  dogfood files keep their golden `prop1-` revisions through the source model. Unit tests pin the
  checker's messages; `pav_tools/tests/asset_format2.rs` covers create, dry run and saving.
- Decisions: socket names are the closed vocabulary (grip, grip2, tip, top, wall_mount, hang,
  sit), with did-you-mean for others. A wedge's `peak` defaults to 0, a gable. `half` and
  `half_height` stay readable on format 1's shapes only.

## Asset plan 1.3: agent-first object docs, judge calibration, gate G1 passes — 2026-10-12

Row 1.3 of `docs/ASSET_SYSTEM_PLAN.md` (TOOLS-9, EVAL-3, the GA re-score, EVAL-4). Phase 1 is
closed: G1 passes on its first round.
- **Docs and rules (TOOLS-9).** Docs were half of arm A's `tok_x`, so `docs/ASSET_STUDIO.md` is
  now the agent reference: the loop, format 1, edits, check, sheets, placement and files in 1,684
  tokens (3,665 before; arm A's was 3,002). Starting the studio, connecting a client, the first
  prompt, frame feedback and verification moved to `docs/ASSET_STUDIO_LIVE.md`, which the Windows
  studio package also ships. `AGENTS.md`: the asset rule covers objects and raw downloads
  (`.cache/`, never .glb/.obj/.fbx/.png), and "Adding a tool" lists the six steps. The MCP
  instructions give the object loop (+13 tokens). The field guide adds z-fighting, vertex colour,
  procedural material, triplanar mapping and glTF. The plan's wording for the rule and the MCP
  clause also names `asset_import` and materials; those words are added when the features land
  (Phases 3 and 5).
- **Harness.** `bench.py calib`, `votes`, `judgment` and `report --vs`; `score` counts
  `lint_block`, `lint_other` and triangles, and an edit run needs 2 of 3 judges to answer `done`
  on a before/after image. Images are stacked with the standard library and judged under hashed
  names in one folder, so no path names the arm.
- **Calibration (EVAL-3): pass, first round.** 12 planted-defect pairs (the crate, bench and
  lantern templates and Gate-A P01, P07, P19; each defect twice), shown in both orders to three
  Opus judges at medium effort: 72 judgments. The intact asset won 10/12 pairs with it on top and
  11/12 with it below, with 1 order flip. The misses: a trestle table's top raised 10 cm (judged
  identical, both orders) and a brazier leg pushed up through its bowl (read as "coal specks").
  The judge prompt, which gained the edit-vote question before calibration, is frozen at sha256
  `4db5021c`.
- **GA re-scored with `check`:** 31 of 38 arm-A runs are accepted (37 before): floating parts in
  P17, P20, P21 (both runs), P24 and E6. All six arm-A edits got 3 of 3 `done` votes.
- **G1 (arm T = `132447c`, this row's first commit): pass.** 14 runs (S8 and E1-E6), all done and
  accepted (arm A: 11 of the same 14). Median `tok_x` ratio 0.739 (≤ 0.85), median `tok_cum` ratio
  0.877 (≤ 1), `lint_other` per accepted asset 0 (arm A 0.273); calibration passed; the Phase-1
  checks hold (7/7 planted lint defects, sheet framing 55-90% with the camera restored, exact
  triangle counts). Every edit got 3 of 3 `done` votes. Per task, `tok_x` ranged from 0.38 (E2)
  to 1.51 (P24) of arm A's.
- **What the runs show.** Arm T agents fixed every finding that edit replies reported, and looked
  through contact sheets. Most remaining waste is pretty-printed JSON sent to the line-based REPL:
  P03, P13 and E1 lost 12-18 commands each, the failure arm A also had. A sheet followed by
  `capture` shows the world, because a sheet leaves the stage as it was. Both are candidates for
  a later remediation or docs pass.
- **Incident.** The first G1 batch ran eight authors at once. Arm T agents piped commands
  through scratch files in `/tmp`, and three runs executed another task's asset. The whole batch
  was set aside (`.cache/asset_bench/discarded/`) and every run repeated one at a time; Gate A's
  logs show no crossing. The benchmark README now says to run authors one at a time.
- TOOLS-11 (the optional help diet) was not done; tools/list stays at 46,840 chars.

## Asset plan 1.2: contact sheets and render cost — 2026-10-12

Row 1.2 of `docs/ASSET_SYSTEM_PLAN.md` (TOOLS-6, TOOLS-7).
- **`asset_preview [name=] views=true|[front,right,back,left,top,iso,<degrees>] [elevation=20|game]
  [tile=240] [figure=true]`** returns one PNG. `views=true` is front, right, back and a 3/4 view
  (`iso`, at least 30° up): a 960×240 strip, ~315 image tokens; more than four views wrap to a
  second row (at most 8). Every tile has its own camera, fitted to points on the parts' surfaces
  (`PropPart::hull`: box corners, 16-point rings for cylinders, latitude rings for spheres and
  capsules), so round objects fill a tile as boxes do (about 80% of the larger side). Small
  objects narrow the lens instead of crossing the 0.1 m near plane. `elevation=game` is the game
  camera (56°, fov 40°). `figure=true` adds a grey 1.8 m figure (stage objects 42 and 43) past
  the object's back-right corner when its largest side is 0.5-20 m; otherwise the reply says it
  was left off. The PNG goes to `out/sheet-<name>.png`; the reply is `path`, `width`, `height`,
  `views` and `figure`. A `StudioCheckpoint` puts back the stage (selection, clock, turntable,
  mode) and the human's camera, pending world events are kept, and a sheet gets no live ticket.
- **`capture stats=true|only`**: `RenderStats` gains batches, triangles, mesh_bytes,
  custom_meshes, lights and materials (0 until procedural materials exist). `stats=true` adds them
  to the image meta; `stats=only` returns them with `render_ms` and encodes no image, headless or
  over `--live`.
- Validation (`crates/pav_tools/tests/asset_preview.rs`): six views each of five unlit test
  objects (wide, tall, round, flat, a 3.6 cm bead) span 55-90% of their tiles; camera, stage and
  world hash are unchanged afterwards; a warm 4-tile sheet takes under 1 s (about 80 ms in a debug
  build here, 0.56 s cold). The bench stage draws exactly the cost line's 2,004 triangles plus 37
  stage boxes counted from `MeshKey::generate`. The live smoke makes a sheet over the bridge
  (stage and camera unchanged) and reads `stats=only`: 13/13 checks pass.
- Decisions: `tools/list` stays under 47,000 chars (46,840) with the four new arguments by
  shortening `creature_edit`'s help (D13). The figure stands back-right, where the front, right,
  back and 3/4 views never put it in front of the object. Sheets take no `out=` argument (one file
  per asset) to keep the surface small. `pav_tools` gains `png` as a dev-dependency (already a
  workspace pin) to decode sheets in tests.

## Asset plan 1.1: a geometry lint, dry runs and a cost line — 2026-10-12

Row 1.1 of `docs/ASSET_SYSTEM_PLAN.md` (TOOLS-5, TOOLS-8). Format 1 is unchanged.
- **`asset_edit action=check name=X [target=WxHxD] [all=true]`** (read-only, BUILTIN too):
  `pav_core::props::lint` treats parts as oriented boxes (round shapes contained exactly), finds
  candidate pairs with an axis-aligned sweep and measures them with a 15-axis separating-axis
  test. Codes: `floating` (groups not joined within 0.5 cm to the floor; an asset whose top is at
  its origin hangs from it, and one on a wall anchors there), `below_floor`, `not_grounded`,
  `poke`, `hidden`, `z_fight` (coplanar overlapping faces in different surfaces, sampled where
  both faces really are and nothing covers them), `mirror` (left/right pairs compared as geometry,
  so a symmetric cylinder at roll 90° on both sides is a mirror image), `size`, `tiny`,
  `unit_suspect`, `default_color`, and from the renderer's meshes `heavy`, `meshes`, `lights`.
  Lines read `code: ids fact`, at most 10 then `+N more`; a clean asset has no `check` key. The
  `cost` line counts triangles from `MeshKey::generate` (the bench: 2,004, as the plan
  measured), distinct meshes, SDF parts, lights and generated KB.
- **Every accepted edit** reports the findings it introduced (compared by code and parts, so a
  moved part does not repeat its finding). **`dry_run:true`** on create, copy, patch or replace
  returns the same reply with `saved:false` and `revision_next`, writes and publishes nothing,
  and gets no live ticket.
- **Kind routing** is a table (`tools::KIND_ROUTES`): an unknown kind lists the kinds that tool
  serves; creature forwarding is unchanged; materials and meshes add rows later.
- Validation: the four templates and the dogfood well are clean and the stall shows its four real
  faults (as the prototype found); a bench with 7 planted defects gives exactly those 7 codes;
  256 parts lint within 10 ms (release). On the 44 arm-A assets it finds real faults (floating
  chain links and an anvil horn, buried cheese holes, voussoir fronts overlapping 2 cm² and more
  in different stone colours, light budgets); two false-positive kinds found there (rotated
  z-fight samples, symmetric mirror pairs) were fixed before landing.
- Decisions: `tools/list` stays under 47,000 chars with the three new arguments by shortening
  the `clip_import` and `mocap` help (part of D13's help diet, approved for after Phase 0).
  `lint4.py` was removed. The bench scorer now reads `check` and skips the floor codes for
  hanging and wall tasks; GA is re-scored with it in 1.3.

## Asset plan 0.3: the benchmark harness and the arm-A baseline (Gate A, G0) — 2026-10-12

Row 0.3 of `docs/ASSET_SYSTEM_PLAN.md` (EVAL-1, EVAL-2, G0). Phase 0 is closed: both of its gates
pass.
- **Harness** (`scripts/asset_bench/`, README there). `tasks.toml` freezes the 24 authoring
  tasks, 6 edit tasks and 6 import tasks of §10.1. `pav RUN` is a run's only way to the engine:
  one `pav repl` of the run's arm per call (cwd RUN, relative `props/`), replies unchanged,
  every command logged, refusals past the cap (30 commands and 6 images; 45/9 for the
  three-asset tasks). `bench.py` builds arms (release, arm A from a worktree at `a9ca003`,
  removed after), prepares runs (brief, the arm's own `ASSET_STUDIO.md`, a generated README),
  records runner reports, scores, collects and reports. `tok_x` reads `*_ms` fields as 0 and
  the run path as `RUN`, so `bench.py selftest` replays the planning stall session twice to
  equal numbers and the 31st command is refused. `crates/pav_core/tests/bench_holdout.rs`
  fails if a library leaf ever takes a task's name.
- **Agents.** `.claude/agents/asset-bench-author.md` (Sonnet, medium effort; Bash, Read,
  Write) and `asset-bench-judge.md` (Opus, medium effort; Read). This session started before
  they existed, and agent definitions load at session start, so every run used a
  general-purpose agent with model `sonnet`, effort `medium` and the author file's prompt
  body verbatim (plus "use only Bash, Read and Write"), recorded in each run as
  `agent=general-purpose+asset-bench-author-prompt`. A fresh session can launch them by name.
- **Gate A (arm A = `a9ca003`): pass.** 38 runs (24 tasks, the S8 tasks again, E1-E6): 38/38
  wrote `done.json` (≥ 85% needed), 37 accepted (P19's second cart sits 1 cm below the floor;
  floating parts are checked once `check` lands in 1.1, and the runs are re-scored then).
  Median `tok_x` 6,480, `tok_cum` 14,242, failed 0; first create valid in 37/38. Run-to-run
  spread over S8: median |ln(tok_x₁/tok_x₂)| = 0.257, below ln 1.5, so G2 runs each task once.
  The runner reported about 68-88k tokens per run (mostly its own context). Results:
  `results/runs.tsv`, `summary.json` and every final asset as text in `results/assets/GA/A/`.
- **What the baseline shows.** Arm A agents mostly write the whole asset in one `create`, look
  at one capture and stop (median 3 commands). Docs are about half of `tok_x` (arm A's
  `ASSET_STUDIO.md` is 3,002 tokens; HEAD's is 3,347), and arm A's verbose replies cost most in
  edit tasks (E2 22.6k, E6 29.1k `tok_x`, where inspecting a large asset dominates). Five runs
  lost 9-15 commands each sending pretty-printed JSON to the line-based REPL; that is the
  baseline's interface and is measured the same way in every arm. Risk for G1 (`tok_x` ≤ 0.85×
  A): with so few calls, the docs must not grow; the remediation round may trim them.
- **G0: pass.** The reply budget test, the 23-probe error fixture (19 located), golden template
  revisions, tools/list 46,926 chars (≤ 47,000), `scripts/smoke-asset-studio.py` 12/12 and the
  whole `cargo test`.
- Decisions: tiktoken is pinned at 0.12.0 (2025-10-06, the newest release at least 12 months
  old; doctrine 9). Briefs state needs in the user's terms ("it must give off light"), the same
  for every arm. The prototype bench files were removed; the stall replay is
  `scripts/asset_bench/selftest.cmds`.

## Asset plan 0.2: errors that name their place, a field guide, a leaner schema — 2026-10-12

Row 0.2 of `docs/ASSET_SYSTEM_PLAN.md` (TOOLS-2, TOOLS-3). Format 1 is unchanged; every file
that loaded before still loads with the same revision.
- **`pav_core::issue`**: a Rust port of SpawnForge's blueprint issues (`Issue {severity, path,
  code, message, expected, fix}`, rendered `path: message (expected …) — fix`; the
  optimal-string-alignment distance and `did_you_mean`). The vendored TypeScript is
  untouched.
- **Reading a prop** (`props/read.rs`): strict JSON first (a repeated key is an error with its
  path; serde_json would keep the last one silently), then one check of the whole document
  against field tables, reporting up to 20 problems, each with its path, the valid values and
  a fix: `parts.p.shape.height: unknown key (expected type, radius, half_height) — use
  "half_height":0.5`. Hints cover the usual guesses (colour, rotation, size, height,
  diameter, scale, material, cube/cone/torus, toon, colour names, `#f00`, numbers in
  quotes). The typed model is built only from a checked document; its old validation stays
  as a backstop. Range checks compare in f32, as the engine stores values.
- **Patches** (`props/patch.rs`) apply to the document's JSON and then run the same check, so
  a batch's errors read `ops[1] pad.color: "grey" is not a #rrggbb colour — use a hex colour
  such as "#808080"`; unknown ops, keys and parts suggest the nearest valid one. Batches stay
  atomic. `props.rs` became `props/{mod,read,patch,write}.rs` (the split §5.1 plans).
- **Tools.** Unknown actions, arguments, kinds and tools name the nearest valid one.
  `asset_edit action=schema [topic]` returns the field guide, generated from the same tables
  (`schema_covers_every_field` ties the tables to the typed model and the guide). The
  `asset_edit` ops schema lists only prop ops plus one `kind=creature` item (the merged
  creature ops with `path` are gone); merged creature arguments read "kind=creature only";
  the five asset tools' help is at most 36 words and each argument at most 12. MCP
  `tools/list`: 49,400 → 46,926 chars (11,525 → 11,062 tokens).
- **Tests.** The 23 dogfood probes are `crates/pav_tools/tests/fixtures/asset_errors.jsonl`
  with their exact replies: the 19 that fail on a part or an op name `parts.<id>` or
  `ops[i]`; two are valid input (an upper-case name is normalised, a part without a colour
  takes the default) and two are document-level (stale revision, existing name). Did-you-mean
  cases for actions, arguments, kinds and tools; tools/list ≤ 47,000 chars; no `path` among
  prop ops.
- Decision: the plan's TOOLS-2 check said every probe names a part or an op; four of the 23 are
  not part errors, so the plan now states the 19 that are.

## Asset plan 0.1: compact replies and a canonical prop writer — 2026-10-12

First row of `docs/ASSET_SYSTEM_PLAN.md` (TOOLS-1, TOOLS-4). No format change: every file,
revision and history head stays valid.
- **Numbers.** `pav_tools::reply::tidy` runs once in `tools::call`, so the CLI, REPL, MCP, both
  bridges and the native UI get it. A number that holds an exact f32 prints as that f32's
  shortest decimal (`1.17`, not `1.1699999570846558`) and integral numbers print as integers.
  It is lossless for f32 readers; genuine f64 values (timings) keep their digits.
- **Asset replies** (o200k tokens, before → after): inspect bench 1,463 → 390, inspect lantern
  1,214 → 302, `assets` with 4 rows 425 → 143, copy 341 → ~60 with a relative path, patch
  321 → 50, preview status 143 → 44, `studio_status` 179 → 60. Edit replies keep `name`,
  `revision`, `saved`, `size_cm` (`"220x143x86"`) and undo/redo when there are steps;
  create/copy add `parts` and `file`, other edits `changed_parts`; `refreshed_instances`,
  `history_reset` and `preview_error` appear only when they apply. Inspect leaves default
  fields out. The `assets` listing is `{cols, rows, total, matched, next}` with a new `page`
  argument; descriptions in rows stop at 80 characters. Preview status lists only controls
  that differ from a fresh stage. `studio_status` reports the object stage as name and
  revision, omits empty workspaces, and its feedback omits empty fields and the constant
  `measurement` sentence (ASSET_STUDIO.md states what the times measure).
- **Canonical writer.** `PropAsset::text()` writes a header line, the description, then one
  line per part in a fixed key order (shape, pos, yaw/pitch/roll, color, look, emissive,
  solid), leaving out only fields bit-identical to their defaults (negative zero is kept so a
  saved file always reads back to the same revision). Saved bench 2,772 → 923 bytes; the
  dogfood stall and well files 2,619 and 2,984 tokens (plan targets 2,619 / 2,982).
- **Tests.** Golden `prop1-` revisions of the four templates and the two dogfood files (moved
  to `crates/pav_core/tests/fixtures/props/`; F2 reuses them), writer round trip and
  idempotence, the reply contract, and `crates/pav_tools/tests/reply_budget.rs`: inspect bench
  ≤ 1,100 chars, patch ≤ 220, listing rows ≤ 120, preview status ≤ 160, no f32 noise.
- **Consumers updated** (D11): `asset_ui.rs` classifies replies by `saved`/`asset`;
  `scripts/smoke-asset-studio.py` reads listing rows and the trimmed preview status.
- Decisions: the opt-in `legend=true`/`bounds=true` on inspect (listed under TOOLS-3) landed
  here, because the inspect budget needs the legend out; `action=schema` follows in 0.2.
  Undo/redo counts are omitted when zero, as the plan's prototype did. `size_cm` uses whole
  centimetres from 10 cm up and tenths below.

## Asset system plan (proposal) — 2026-10-11

Planning only; no engine code changed. `docs/ASSET_SYSTEM_PLAN.md` is a self-contained, phased
plan for an LLM-agent-first asset system, written after mapping the engine, dogfooding Object
Studio, prototyping, and measuring public libraries. `docs/asset_plan/` holds its examples,
prototypes and fixtures.
- Verdict: go, with gates. Measured: format 2 cuts authoring tokens 68-71% on assets with a lot of
  repetition and 12-29% on small ones; Phase 0 trims replies 72-86%; procedural materials
  match CPU and GPU on 100% of pixels at about +19% frame time; Kenney Mini Dungeon
  translates at median silhouette IoU 0.959 and about 260 tokens per asset. Photoreal
  libraries only restyle.
- It extends Object Studio format 1 (v1 files keep their revisions), the asset tools, the mocap
  import pipeline and the renderer hooks; Creature Studio is untouched.
- Decisions approved with it (its §3): cm house unit with an explicit `unit`, flat part syntax,
  tool-written readable mesh and material text counts as data under P4, licence tiers, a lean
  benchmark with pinned subagents. Effort to execute: high, xhigh for Phases 2-3.
- During research one subagent sent the owner's email once as a crates.io User-Agent; the plan
  forbids personal data in request headers.

## Creature Studio: pinned SpawnForge creation in the native agent loop — 2026-10-10

The native window now has Animations / Objects / Creatures / Game workspaces. Creature Studio
creates a procedural creature from a theme, one of eight templates, or an existing blueprint.
The human can direct an LLM through the shared MCP bridge and see each accepted build in the
same native renderer. Manual controls call the same tools and keep their source revisions.

How it works:
- `tools/creature-compiler` vendors the production SpawnForge core and modules from commit
  `851880256987ecdb2895c6afd01f84df64199bdb`. Every source hash is checked before bundling.
  The Node worker uses a JSON-line protocol and has no browser or WebGL dependency. The
  catalog lists 81 modules and eight readable templates. The original code remains pinned;
  the new adapter owns the Shardfall conversion.
- Native format 1 carries bind bones, indexed mesh streams, four skin influences per vertex,
  linear vertex colours, bounds, sockets, warnings, and all available motion clips baked at
  30 frames per second. `pav_core` validates it without graphics dependencies. It samples
  local transforms, handles rest rotations and shortest-arc quaternion interpolation, and
  produces skinned native geometry through `pav_view`. Snapshots keep the exact definition.
- `creature_catalog`, `creature_edit`, `creature_preview`, and `creature_status` work through
  the CLI, persistent JSON-line sessions, MCP, and the live bridge. The shared asset tools
  also accept `kind:"creature"`. Named body sections, limbs, parts, palettes, and layers let
  an agent make a bounded change instead of rewriting a mesh. Inspect returns the current
  blueprint and revision.
- Authoring returns a queued job promptly. A persistent Node sidecar performs validation,
  generation, compilation, and motion baking away from the game loop. Ready results are
  validated and published as one change. Latest-request tracking and revision checks at
  acceptance, save, and publication prevent an obsolete build from replacing newer work.
  Failed and superseded jobs leave the last accepted source and visible definition intact.
  Worker transport has bounded replies, a timeout, and restart after transport failure.
- Accepted source lives in `assets/creatures/workshop`. Content-addressed native caches live
  in `.compiled` and the 32-step undo/redo history in `.editor` under the same root.
  `PAV_CREATURES` can move this workspace. Saves are atomic and use an exclusive file lock.
  New sessions can load a validated cache without starting Node. The native watcher queues
  missing caches for rebuild, reloads external changes after 250 ms of quiet, and retries
  transient lock contention.
- The Creature panel provides source search, theme/template/blueprint creation, copy, named
  edits, whole-blueprint edits, undo/redo, motion scrubbing, source-frame stepping, playback,
  turntable, and camera fit. An asynchronous reply cannot discard text typed after submission.
  External edits keep dirty drafts tied to their original revision. Undoing creation leaves
  an empty Creature stage with Redo reachable. Passive slider drawing cannot round and
  overwrite an agent's playhead or playback speed. The workspace bar remains available in Game.
- Each workspace retains its clock and camera. Compatible creature rebuilds preserve paused
  time and the view. Accepted live publications receive the shared `studio_status` ticket;
  a queued, failed, or superseded job does not claim a submitted frame. Native capture uses
  the same creature geometry and pose as the window.
- Palette or material changes compile geometry again because SpawnForge can use those
  fields for part colours or skeleton construction. Layer-only edits can reuse the last
  compiled geometry and motion, then bake new vertex colours. In particular, chitin changes
  invalidate the cache because that material can alter the skeleton.
- Source launchers build the compiler bundle before starting the app. The Windows package
  includes the pinned bundle, portable Node, a saved native demo, MCP configuration, examples,
  and the guide. Runtime lookup works beside the executable and does not need npm installed.

Native material scope: broad palette and surface layers are baked to vertex colours.
Fine relief, roughness maps, shader-only breathing and animated surface patterns are not
reproduced. Baked bone motion, including jaw and lid tracks, is retained. Fur shells are
omitted. Wing membranes are double-sided but opaque, and emissive glow is omitted.
The compiler reports these approximations. This milestone is an authoring and preview
workspace; gameplay spawning of generated rigs is a separate integration.

Verification:
- 117 distinct focused Rust tests pass across the app, core, tools, and view. Six Node
  compiler tests pass. All eight bundled templates pass native asset validation and
  independent rest-pose and baked-motion checks.
- Fifteen workflows pass against a real Linux window using software Vulkan. These cover
  creation, named and surface edits, baked motion, revisions, save/reload, undo/redo,
  invalid input, actual in-flight supersession, workspace state, and frame feedback.
  The packaged demo also opens and submits a native frame with Node unavailable.
- Five warm surface edits take a median 133 ms to return a queued job, 355 ms to build
  and save, and 544 ms from the request to native frame submission. Client confirmation
  with polling takes 690 ms. These software-renderer measurements exclude LLM time,
  GPU completion, and physical display latency; they are not Windows GPU benchmarks.
- Native app/tools and the Windows distribution build pass without warnings. The wasm
  app check passes. Windows PE import checks require only system DLLs for both programs
  and the portable Node runtime. Windows execution and browser execution were not
  available for this release check; the native studio workflow was exercised on Linux.

## Object Studio: reusable assets in the live agent loop — 2026-10-10

The studio now creates and edits reusable objects as well as animations. People give design
direction in their LLM client while the game window shows accepted changes. The first new
asset type is a prop made from named primitive parts. This fits the engine's procedural
renderer and text-asset rule, and lets an agent make precise changes without mesh import or
texture generation. Box, crate, bench, and lantern templates are embedded as readable JSON.

How it works:
- `props.rs` defines a versioned JSON format, named parts, strict validation, scaled bounds,
  and stable content revisions. Parts have a shape, transform, colour, surface, glow, and a
  collision flag. One object can have up to 256 parts. No new dependencies were added.
- `assets`, `asset_edit`, `asset_preview`, and `asset_spawn` work through the CLI, JSON-line
  REPL, and MCP. Inspect gives the full definition and field guide; edit replies stay small.
  Related `set`, `add`, and `remove` operations validate and publish as one batch. Revision
  guards reject stale edits. Atomic saves and 32-step undo/redo use `assets/props/workshop`
  and `.editor` (`PAV_ASSETS` overrides the root).
- A placed prop is one root entity with an embedded definition. Its parts use one compound
  collider. Edits refresh active and sleeping copies, with each root's placement intact.
  Existing physics handles stay stable while collision remains enabled, so room joints stay
  attached. Selection, streaming wake, and navigation use the whole object's bounds.
- Room object records preserve asset references and scale. Full snapshots embed exact
  definitions, so later library edits cannot change an old snapshot. Normal hero saves do
  not store level layouts. Removing a source leaves placed copies intact.
- The native Objects panel calls the same tools as agents. It provides template search,
  create/copy, named-part controls, JSON batches, placement, and undo/redo. Unsaved drafts keep
  their original revision after an external edit. Undoing creation leaves Redo reachable.
- Animations / Objects / Game share one window and bridge. Each preview keeps its subject,
  clock, and camera; the game state stays paused behind the active stage. Existing animation
  startup and tools remain available. `--asset-studio` (or `--studio`) opens the new stage;
  an explicit `--scene` remains behind it.
- Direct tool saves publish immediately. Native file watching waits for 250 ms of quiet,
  retains the last valid definition on errors, and detects recovery. Startup loads authored
  objects once; catalog reads cannot consume watcher updates. A sim-thread revision check
  rejects a queued file update if a newer edit was already published.
- `studio_status ticket=N` reports when the native window submitted a frame containing an
  edit and its camera changes. Tickets are independent of world ticks and content revisions,
  so paused edits and undo work. Replaced pending tickets report `superseded`. The path skips
  interpolation across edits and does not capture an image. Timings end at frame submission,
  not GPU completion or physical display.
- Bridge requests adopt their camera changes in order, including requests from several
  clients. A manual studio command first adopts any earlier bridge result. This stops delayed
  camera changes from overwriting a later human edit. A new ticket cancels old camera blends
  and uses the current focus on its first submitted frame.
- Source launchers, `.mcp.studio.json`, a runnable lantern example, a Windows package script,
  and a real-window MCP smoke script are included. The browser still builds and can show the
  procedural stage; native file editing and the local bridge are desktop features.

Scope: this adds procedural object assets and scene placement. Imported mesh models, bitmap
textures, and a general level editor are separate work. The reusable definition, revision,
preview, and placement interfaces provide a base for that work.

Verification: 100 focused Rust tests passed (63 core, 18 tools, 19 app), including existing
animation and playable-character regressions. The real native window passed 12 object and
10 animation workflow checks through MCP. The 20-edit sample used Vulkan llvmpipe software
rendering at 1600 x 900, with Cargo idle: median apply/save 2.04 ms, RPC return 292 ms, tool
start to frame submission 580 ms, and client-observed confirmation 898 ms. The last measure
includes status polling. These are software-renderer results, not measurements on the
user's Windows GPU. Captures were outside the timing sample.

## Two new playable characters and the Hall of Heroes — 2026-10-10
Shardfall had one hero, the Wanderer, moving with the engine's procedural animation. Now there
are three playable characters (`game/heroes.toml`), each with a look and a way of moving of their
own, chosen in a new Hall of Heroes in Emberwatch:
- **Kestrel the Brawler**: compact and broad, bare-chested and barefoot, white gi trousers and
  hand wraps, a red sash, a black mohawk (the crest part), iron hooks (claws). She fights in
  captured boxing and karate: a boxer's guard for an idle (CMU), a swaggering strut (100STYLE),
  a sprint (Quaternius), a jab, cross and roundhouse kick for the three swings of Slash (two
  Quaternius clips and a CMU take), a two-handed chi blast for Fireball, a ground pound for
  Earthsplitter, an angry outburst for War Cry; the procedural fist and kick moves for the rest
  (a leg sweep for Cleave, an axe kick for Leap Slam, a flying kick for Blade Dash, an uppercut,
  a haymaker, a knee); a captured shoulder roll for a dodge; falls on her face; a fist pump.
- **Ysolde the Stormcaller**: tall and slender, an indigo robe, hood and cape, gold at the
  waist, pale with glowing eyes, three motes of light circling her (orbs), a staff that keeps its
  glow whatever staff she holds. Spellwork in captured motion: a spell held ready for an idle, a
  graceful walk (100STYLE), a light jog, a hand driven forward for Fireball, a two-handed blast
  for Chain Lightning, shards hurled overhand, rising to call a Meteor down; quick staff strikes
  (thrust, backhand, rising cut) for Slash; a forward glide, arms raised in a V, for a dodge; a
  long dramatic fall; a salute when a boss falls.
- **The Wanderer** is unchanged (procedural animation) and stays who a new game starts as.

How it works:
- **Engine (the puppet API)**: `PuppetDef.attack_clips` takes a list per skill (one clip per
  swing of its combo; a string still works); new `attack_moves` (skill -> a move of
  anim/moves.toml in place of the skill's own, or a list per swing; a single move keeps
  alternating sides, a list plays each as written) and `dodge_clip` (a captured dodge played once
  per dodge in place of the procedural tumble, sped up to be done 0.3 s after the roll, on any
  biped: Shardfall's dodge and the committed model's roll). `PerSwing` is the one-or-a-list type;
  `moves::attack_move` / `clips::attack_clip(def, skill, combo)` pick the swing; the game's cast
  animation passes the combo index. Data checks cover moves as well as clips.
- **Characters** (`arpg/data.rs` `CharacterDef`, game/heroes.toml): name, title, about, look
  (puppet fields, so the animation kit lives there), starting weapon, gear and bar, captured
  deaths, level-up and boss gestures, and a showreel. Checked on load (clips, moves, skills, item
  bases, slots). `Hero.character` names one (`""` = the first, so old saves are Wanderers);
  `Hero::new_character` builds a level 1 hero in their kit. `refresh_hero` dresses the
  character's look (not the scene's puppet) in the gear; a character's own cape and weapon glow
  stay under any armour.
- **Separate heroes, shared stash**: `Game.roster` holds the heroes of the characters not being
  played. `hall::switch` (the `Character` game command, in town) parks the current hero and
  brings the chosen one forward (a new one at level 1 the first time), healed, with the stash
  (its items renumbered for the new hero's bags); the vendor restocks. The save file carries the
  roster (`roster`, absent in older saves).
- **The Hall of Heroes** (`arpg/hall.rs`): a pedestal per character along the south side of the
  square, their name on the floor, braziers at the ends. Each character stands on theirs
  performing a showreel built from their kit: every swing of each skill as they strike it (their
  captured clip or move), clips and moves; their idle clip shows between. Using a pedestal opens
  a card (who they are, how they move, where their hero stands) with "Play as ...".
- **Tools**: `hero character=KEY` switches from anywhere; `game_cmd do=character name=KEY` as
  the player would; `turntable character=` / `animsheet character=` show a character in their
  starting kit; `animsheet skill= swing=N` shows a combo's later swings; `hero`/`game` report
  the character and who waits in the hall.
- Tests: `tests/heroes.rs` (the roster and the looks differ, the hall's performers play clips
  and moves, progress kept and stash shared across switches, the roster round-trips through a
  save, Kestrel's jab-cross-roundhouse and sweep, Ysolde's staff strikes, the Wanderer's own
  slash, captured dodges replace the tumble and play once, one-or-a-list parsing).

Decisions:
- **Characters are separate heroes** (own level, gear, passives, waypoints), as in the genre,
  rather than looks on one hero; the stash is shared so loot can go to whoever needs it. A new
  character starts at level 1; `hero character=KEY level=N` jumps ahead for testing.
- **Skills are shared**: any character can use any skill; a character changes how a skill looks
  (their clip or move for it), not what it does. Their starting bar suits them.
- **Worn items colour the look**, as before; the new characters start without gloves or boots so
  Kestrel's wraps and bare feet show until real gear replaces them.
- Rejected: a captured cartwheel or backflip as a dodge (they travel sideways or backwards while
  the dodge faces forward); a levitating idle (the clip reads as a crouch on this rig).

## Animation Studio: shared live editing for people and LLMs — 2026-10-10
The user asked for a tool that an LLM can use to view, alter, and create animations while
the user watches each change in the running engine.
- **One shared stage:** `SimState.animation_preview` holds selection, time, playback speed,
  and pose options. The game, physics, recording, and rewind history stay still while it is
  open. The stage uses the normal puppet sampler, view builder, and wgpu renderer. Closing it
  restores the game and camera. The preview clock works even if the game was already paused.
- **Same API for the UI and agents:** `anim_preview` opens clips and procedural moves, plays,
  pauses, scrubs, steps, and reports poses, named joints, and bounds. `anim_edit` creates clips
  from rest, copies source motion, updates partial or full poses, removes keys, retimes,
  mirrors, and performs undo/redo. Both tools work through the CLI, MCP, and the live bridge.
  Captures and filmstrips use the same rendered stage. REPLs also accept full JSON request
  lines, so nested pose arrays and spaces do not need shell quoting tricks. Batch files can
  use `--stop-on-error` to stop before later edits after a failed create; interactive REPLs
  keep their existing error recovery.
- **Files and history:** editable clips go in `anim/workshop.json`; copies of restricted
  sources stay in `anim/local/workshop_local.json`. Original clips and source credits remain.
  Each edit validates and saves with a file lock and sibling-file replacement. Revisions
  reject stale writes; per-clip history stores 32 undo/redo steps across process restarts.
  External file changes invalidate stale history. The next accepted edit starts from the
  changed file. Undo of creation removes the clip; redo can restore it.
- **Changes appear live:** the preview reads the active library on each frame, including
  while paused. Editing the selected clip keeps its time, controls, and camera. Native file
  watching replaces only the changed set after a 250 ms debounce. Invalid files leave the
  last valid live data in use and show an error. Replacement shares unrelated clip sets,
  which keeps large imported libraries cheap to retain during edits. Playback sliders only
  write when edited: painting a rounded value must not overwrite a newer agent command.
- **Desktop workspace:** `--animation-studio [SET/Clip]` opens the stage and local live bridge.
  Esc → Animation Studio also opens it during a game. The egui controls search, select,
  create, copy, play, scrub, step, edit key channels, retime, mirror, undo, and redo. F6–F9
  control the preview while it is open. Sandbox editing and game input are held during the
  preview. The browser can view the stage; file authoring and the local bridge stay native.
- **Handoff:** `.mcp.animation-studio.json`, Linux and PowerShell launch scripts, a readable
  wave example, a Windows ZIP packager, and `docs/ANIMATION_STUDIO.md` cover setup and use.
  The original `.mcp.json` still starts an independent headless session. Use `mcp --live`
  when an LLM must change the visible window.
- **Scope decision:** this is a biped motion-clip editor built into the existing engine.
  It also previews procedural moves; those remain editable in `anim/moves.toml`. No second
  renderer, hosted LLM service, API-key setting, binary animation format, or dependency was
  introduced. Existing imported interpolation tails are normalized only when copied for
  editing, by keeping the sampled pose at the source clip's exact end time. On Windows,
  image tools try DirectX 12 if Vulkan adapter or device creation fails, matching the
  window's supported graphics paths.
- **Verification:** 70 selected tests pass across core motion/editing, tools, the CLI, and
  the app. The native app/tools build and browser target check pass. The real desktop/MCP
  smoke test passes all 10 checks under Xvfb and Vulkan lavapipe: creation, visible edits
  while paused, revision rejection, undo/redo, batch error handling, file reloads, the wave
  example, filmstrips, reopening saved motion, and closing the preview. Rendered poses,
  the filmstrip, and the actual studio window were inspected. CPU regressions cover safe
  stage IDs through the normal view builder and playback controls that emit no edits when
  painted without input.

## Progress log split, a wider replay check, Pavilion Lite frozen — 2026-10-09
Follow-ups to adopting the doctrine.
- **Startup reading** (principle 1, token efficiency): every session read about 150 KB before
  starting (this journal alone was 100 KB). `docs/PROGRESS.md` is now one page of current state,
  and this journal became `docs/HISTORY.md`. Agents read the doctrine, AGENTS.md and
  PROGRESS.md (about 40 KB); DESIGN.md and GAME.md when the work touches the design.
- **Replay check** (principle 5): `Sim::state_hash` covered only the tick, entity positions and
  rotations and the block count, so a replay could report a match while life, items, gold or
  the random numbers had diverged. It now hashes the random numbers, every entity, rigid and soft
  bodies (pose and velocity), projectiles, courses, signals, crumbling tiles and the whole game
  (the same CBOR as snapshot files; the state keeps its maps ordered, so the bytes repeat).
  `tests/arpg.rs` checks that gold, potions and the random numbers each change it. Replays
  recorded in one process still match in another (arena, playground, world, soft bodies,
  destruction, stress, test).
- **Pavilion Lite frozen** (principle 6): its renderer runs on the CPU, not WebGPU. It stays as a
  finished experiment and handoff package and isn't developed further (`docs/ESCALATIONS.md`).

## Doctrine adopted — 2026-10-09
`docs/DOCTRINE.md` (the user's agent-first engine doctrine) now sits above DESIGN.md and
AGENTS.md. Nothing in the code changed; AGENTS.md says how each principle applies here.
- **Kept as working rules** under it: gameplay first, use tools, run well on a modern PC,
  approximations that feel right, check selectively, token efficiency.
- **Dropped** "never paint the engine into a corner; keep options open": the doctrine says to
  solve problems when they surface, not in anticipation.

## Decisions (doctrine)
- **Mid-development adoption:** existing code isn't rewritten to fit; mismatches are fixed when
  they get in the way. The two known ones (UI invisible to the tools, a replay hash that covers
  only positions) are listed in AGENTS.md.
- **Versions (9):** current pins are kept; the 12-month rule applies to new dependencies and
  upgrades. wgpu, rapier and cpal are internals anyway; glam and egui appear in game code.
- **Platform (5, 10):** the user confirmed their Windows `.exe` and the browser count as part of
  the target. Cross-machine replays aren't promised; the user judged the risk too small to plan
  for, and the change (software maths, rapier's `enhanced-determinism`) is mechanical if needed.
- **No escape hatch (8):** game code reaches internals only through the API; gaps are filled by
  extending the API.
- **API (7, 8):** the 18 engine modules `pav_core/src/arpg/` uses are the API; the rest is
  internals. The game isn't split into its own crate yet.
- **Escalations** go to `docs/ESCALATIONS.md`.

## Mobile: touch controls, a pared-down HUD, swipes and performance — 2026-10-09
The browser build had no touch input at all (winit turns a finger into `WindowEvent::Touch`,
which nothing read, so on a phone neither the game nor its windows responded) and drew the desktop
HUD at full device resolution. Now phones and tablets are a first-class device (`Device::Touch`,
detected from `(pointer: coarse)` at start or from the first finger):
- **Controls** (`pav_app/src/touch.rs`): every finger is routed when it lands: the corner
  buttons first, then windows (egui gets it as its pointer, the first finger only, plus every
  finger as a touch for pinches), then the on-screen buttons, then swipeable things, then labels;
  anything else is the move stick. The stick is invisible until a thumb lands anywhere on the
  open game; a faint ring then shows where, and it follows a thumb that runs past its edge.
  The right thumb has a fan round the corner: dodge (the big button), skills on two arcs (tap:
  at the nearest foe it can reach, or the nearest at all for missiles; drag: aim by hand with a
  ring and dots on the ground, let go to cast, drag back onto the button to cancel; hold: keep
  casting; channels last while held), the potion with its charges, and a "use" pill named for
  what is in reach (Trade, Travel, Descend, Open...). Top right: the menu, the bag (a badge
  counts unspent passive points) and, when the minimap was swiped away, a map button.
- **Auto-attack** (`touch::pick_target`, a setting, on by default): the first skill strikes the
  nearest foe in its reach (`skills::reach`, now shared with the bot; `SlotHud` carries reach,
  range, channel and ground-target) unless the player is running away from it; with the stick
  still, the hero steps in to a foe that is fighting it a little out of reach. Its button is
  hidden; with auto-attack off it takes the corner and dodge moves to the bottom row. All of it
  rides in the input frame, so replays and the simulation are untouched.
- **Less on screen** (`arpg_ui::hud` on touch): slim life, mana and experience bars with a level
  badge in the top left (no orbs, no skill bar, no key letters), the level's name under them, a
  smaller minimap under the corner buttons, banners placed for a short screen. No boot panel, FPS
  overlay, key hints or keyboard guide; a short "Playing by touch" card instead, until swiped.
- **Swipe away** (`touch::Swipes`): toasts, the arrival banner, a level's intro (now with its
  mechanics), the station guide's pad notes, the tips card and the minimap follow the finger and
  fly off when swiped; they stay away until their content changes (the minimap until the map
  button). A tap on the minimap opens the big map; a tap or swipe closes it. A tap on the open
  game closes what is open over it (menu, windows, map, guides), one at a time.
- **Windows for fingers**: bigger hit targets and text (`ui::touch_style`, only while on touch),
  windows that fit the screen below the corner buttons and scroll by dragging; in the bag, shop
  and stash a tap shows the item's card (what it is, what it changes, and buttons: Wear, Wear on
  the right hand, Sell, Stash, Drop, Take off, Buy, Buy back, Take) instead of acting blind; the
  passive tree shows a tapped node with Take / Take the path / Refund / mastery buttons (a second
  tap takes it) and zooms with two fingers. A pause menu made for phones: Resume, Town portal,
  Auto-attack, Graphics (Auto/Low/Medium/High), Show FPS, Full screen, the rest under "More".
- **Performance**: `Renderer::render_scale` draws the scene below the window's resolution and a
  bilinear pass (`pav_render/src/upscale.rs`) stretches it over the window, so the UI stays sharp;
  `max_shadow_lights` caps point-light shadow casters (six depth passes each). `quality.rs`:
  Auto is High on a desktop (unchanged: every pixel, every effect) and Medium on a touch screen
  (about a megapixel, one shadowed lamp, no screen-space GI or sun shafts) with dynamic
  resolution (slower than 50 fps drops a step, a few smooth seconds raise one); Low halves the
  pixels and drops haze, halos, bloom and distortion. Touch screens draw at most 60 frames a
  second. Saved with auto-attack and "tips seen" in `shardfall_prefs.json` / local storage.
- **The page**: no browser zoom, scrolling, callouts or tap flashes over the game; `100dvh` so
  the canvas follows a phone's browser bars; the first tap goes full screen and turns sideways
  where the browser allows it (Android); a web manifest (full screen, landscape) for "Add to
  Home Screen"; a hint to turn the phone sideways that fades. Held upright, the camera's field
  of view becomes the width's, so the sides are not a sliver.
- Checked in headless Chromium with phone emulation (844x390, touch, `pointer: coarse`) driven
  by CDP touch events: the stick walks, the bag opens, a tapped item shows its card, a tap
  outside closes it, the menu, tips, intro banner and minimap swipe away, the map button brings
  the minimap back, auto-attack fights an arena wave, a hand-aimed skill fires where aimed.
  Unit tests: routing, auto-attack targets, swipes, a quick tap clicking in egui, quality scale.
- Not done: no real phone was available (SwiftShader only); Chrome's DPR emulation sizes the
  canvas at CSS pixels (a real phone gives CSS x DPR), so layouts were checked at DPR 1. No
  camera rotation or pinch-zoom of the world on touch (the camera is fixed in the game anyway).

## Animation: every open library through the engine's own tools — 2026-10-09
The follow-up that brings the rest of the libraries in, and the formats they ship in:
- **The whole CMU database, natively** (`mocap/cmu.rs`, a port of cmu.mjs's survey): `mocap
  get=cmu` downloads the site's 1.08 GB archive and unpacks every take (2,514 from it, 32 more one
  by one: 2,548); `mocap survey=ledger` measures each into anim/cmu/takes.tsv (length, where it
  moves, fit, travel, hip heights, flags) and `mocap survey=library` translates them, a set a
  subject, into anim/cmu (10.7 hours of motion, 4,770 clips, about 80 s each). Run over the
  whole database, all 2,548 ledger rows and all 113 sets came out identical to the committed ones
  my-3D2dge's tool made; the files differ only in the legend's line for `speed`, so anim/cmu is
  now the native tool's output.
- **100STYLE's other gaits** (`anim/100style`, on disk, `clips load=100style`): runs, backward
  walks and runs, sidesteps and sideways runs each way, and idles for every style: 780 loops, 9,779
  key poses, 2.8 MB, catalogs `anim/catalogs/100style_*.json` written from the dataset's lists.
  The cutter learned what they need. A loop can go a way (`way=back|left|right|forward`): every
  straight pass of the take going that way of where the hips face, never doubling back, is
  searched, and the loop is cut from the pass that holds the cleanest cycle, the body facing
  forward. A turn inside the cycle costs too, so it is not taken just after the performer comes
  round. Sidesteps swing the legs out, backward walks fore and aft, every body faces forward
  (median turn 0); the four styles that drag the leg they would lead with are left out, with the
  reason in the catalog. The forward walks, CMU and Mesh2Motion sets come out byte for byte as
  before; CMU's Walk_Backwards_Loop now steps back facing forward (`way` in its catalog line).
- **Quaternius' Universal Animation Libraries 1 and 2** fetched from itch.io and translated
  natively from version 2 (June 2026): 102 clips. `rm=` reads each file's root-motion twin: loops
  take their speed from it, clips that travel are added as `<clip>_RM`.
- **FBX** (`mocap/fbx.rs`): binary FBX 7 (Mixamo, Blender, Maya, Unreal exports): the node tree
  (zlib arrays), the skeleton with the SDK's transform (pre- and post-rotation, pivots, offsets,
  six rotation orders, scale), each animation stack's curves sampled into a take, z-up files
  turned y-up. `clip_import from=x.fbx` makes every stack a clip. Quaternius' own FBX of Library 1
  agrees with the glTF translation of the same clips (median 1.4 degrees off; the rest is where
  each route roots and faces a clip). `tests/mocap.rs` writes an FBX file and reads it back.
- **Rigs:** Mixamo's (MotionBuilder names, `mixamorig:` or not) for glTF too; Bandai Namco's;
  Unreal and Rigify names for BVH and FBX. Exporters that key every bone's translation, and
  skeletons whose zero pose is not a body standing (MotionBuilder lays bones along x), are read:
  position channels place a joint outright, and the body is measured in the frame where it
  stands straightest, every take of a library sharing the take that stands best. A bone end the
  file gives no length gets a typical one. A glTF file with more than one skinned mesh measures
  its tips on all of them.
- **Non-commercial libraries, translated for this machine** (git-ignored `anim/local`, `clips
  load=local`; never committed): the Bandai Namco Research motion dataset 1 (`$library: bandai`,
  175 takes in 15 styles: walks, runs, dashes and backward walks looped, gestures, fights and
  dances whole; 13.6 mm), LaFAN1 (`$library: lafan1`, a loop out of each of its 18 walks, runs and
  sprints, read one take at a time out of its 144 MB archive), and Mixamo downloads (.fbx or
  .glb).
- **Tools:** `mocap` describes seven libraries; `mocap get=` fetches CMU, 100STYLE, Bandai Namco
  and LaFAN1 takes; `mocap cut ... way=`; `clip_import` reads .fbx, `log=N` for all its notes,
  `way=` and `whole` (a take that is one cycle already) in catalog picks; a catalog import leaves
  a pick it cannot cut out, with the reason, rather than failing.
- **Monsters move in captured motion** (humanoid ones: the clips are human). A look's `run_clip`
  takes over from its `walk_clip` above the pace between them, so a monster shambles while it
  wanders (at its walk's own pace) and runs when it gives chase, its stride matched to the
  ground either way. `attack_clips` names a captured attack per skill, played over the skill's
  move and timed so the clip's strike (the moment a hand, or the blade's tip, reaches furthest
  ahead; `clips name=` shows it) lands on the hit, at near its own speed. `death_clip` is a
  captured fall: down within about 1.2 s, the body sinking and clearing after it. The ghoul
  sways hunched, shambles, runs, rakes with both hands and is thrown off its feet; the
  bonecrusher struts, brings its maul down overhead or sweeps it low; the Hollow King marches,
  slashes and splits the earth with captured swordplay. Generated bipeds draw a gait (a walk
  and its run), an idle, a fall and their skills' attacks from the genome (`game/genome.toml`),
  out of a stream of their own so every other gene stays as it was. Game data names only clips
  that exist (checked on load); `animsheet skill=` shows the captured attack.

## Animation: the engine translates open motion libraries itself — 2026-10-09
my-3D2dge's raw-capture importer (tools/anim-import.mjs, asf-amc.mjs, cmu.mjs and the encoding
half of readable.js), ported into `pav_tools::mocap`, so the libraries come in through this
engine's own tools instead of through the other engine's conversions:
- **Readers.** glTF binary (`glb.rs`: accessors, node hierarchy, skinned mesh for the tip bones,
  linear/step/cubic-spline tracks; Rigify `DEF-` and Unreal-style rigs), CMU's Acclaim files
  (`acclaim.rs`: the skeleton's axes and degrees of freedom, M = M_parent · C · R · C⁻¹), BVH
  (`bvh.rs`: hierarchy, channels, forward kinematics; bone maps for 100STYLE and the
  MotionBuilder names Mixamo and LaFAN1 use (that one tested on a synthetic skeleton only), as
  tables with fallbacks; units found from the legs).
- **Cutting takes** (`takes.rs`): a stretch of seconds; a loop at its best cycle (pose and speed
  match, a span that keeps moving), played in place facing the way it walked and closed exactly;
  the rest pose stood on the floor the takes stand on. New: a loop with no stretch given finds the
  take's longest straight run (every hip position within 12 cm of a line) or, for an idle, its
  longest still stretch, inside the frames a dataset marks as the style.
- **Encoding** (`readable.rs`): the body's rest measurements and spine shares, key poses from
  captured points, decoding on the captured body, Ramer–Douglas–Peucker keys and the fit that
  adds the frame the in-betweening misses most. Ported step for step: f64 in the reference's order,
  captured points stored as f32 like its Float32Arrays, fdlibm's trigonometry (`libm`, as V8),
  V8's `Math.hypot`, JavaScript's rounding and `toFixed`.
- **Verified number for number.** The three Mesh2Motion GLBs → MESH2MOTION: 177 clips, all
  119,432 numbers identical to my-3D2dge's own run, the rest bodies too (2.3 s against its 5.4 s).
  The CMU catalog → CMU: 60 clips from 25 subjects, the takes downloaded by the tool, all 104,101
  numbers identical. `tests/mocap.rs` keeps it so: a small Unreal-style rig and a CMU take
  (fixtures, with my-3D2dge's output for them).
- **Downloads** (`fetch.rs`, through curl, so cloud proxies just work): CMU takes from
  mocap.cs.cmu.edu, Mesh2Motion's GLBs from GitHub, and single files out of a zip archive on the
  web by ranged requests (100STYLE's 1.5 GB archive: one take costs its own bytes). Into
  .cache/mocap, git-ignored.
- **A new library: 100STYLE** (one performer, 100 styles of walking, CC BY 4.0). Its forward walks
  cut and fitted into STYLE100: 98 styles (the two spins left out: they cannot loop in place),
  1,550 key poses, 12 mm off on average, 440 KB, the dataset's own descriptions. The catalog
  (`anim/catalogs/100style.json`) was written from its Dataset_List.csv; picks play inside its
  Frame_Cuts.csv. A walk's shortest cycle is 0.8 s (a whole stride), so a loop never leads with
  the same foot twice; hops and two-footed jumps repeat after one.
- **Loops know their speed.** A clip's `speed` (percent of standing hip height a second, how far
  the cycle carried the hips) is new in the format (the legend says so; other readers ignore it).
  `walk_clip` on a look plays such a loop while the character heads forward on the ground, at its
  ground speed over the clip's own, so the stride matches the ground (`clips::walk_rate`, `pace`).
  The CMU set was rebuilt by the native importer to add speeds to its loops: nothing else changed.
- **Tools:** `clip_import` reads .glb, .bvh, set files and catalogs (`$pick` cuts from CMU or
  100STYLE, downloading the takes; `list=true` shows a file's rig and clips); `mocap` describes the
  databases, finds takes (CMU's ledger, 100STYLE's styles and descriptions), downloads them and
  cuts one moment into a set (`mocap cut=13_17 at=1.5-2.6 name=Jab set=MINE`). Catalogs for every
  embedded set in anim/catalogs/.
- **Where it shows:** a new station, **Walk Styles** (sixteen walkers on lanes, each in its style
  at its own pace; station guide), and Shardfall's villagers: Tomas strolls with his hands
  clasped behind his back, Elsie bounces along. NPCs can now move as slowly as an old man's
  shuffle (2% of full speed). New field-guide words: gait cycle, foot sliding.
- Not done: FBX (RancidMilk's CMU retargets; convert to glTF first); a Mixamo map for glTF;
  100STYLE's other gaits (backward, sideways, running, idles): `mocap cut=Old_FR loop=true` cuts
  any of them; the whole-database CMU survey (the ledger, anim/cmu's 4,770 clips) is still the one
  my-3D2dge's cmu.mjs made, while single takes and catalogs go through the native tools.
  (All of it done in the follow-up above.)

## Animation: moves as data, and motion clips from open libraries — 2026-10-09
Compared the puppet with my-3D2dge's (the same approach: a skeleton posed by math, two-bone IK,
no animation files) and took what it does better, rebuilt on this engine's foundation (pure pose
functions, state saved with the simulation, tools):
- **One skeleton.** The biped is now a `Skel` (pelvis, chest, head and their frames, shoulders,
  elbows, hands, hips, knees, ankles, toes, weapon direction). `procedural` builds it from the
  walk, crouch, crawl, climb, swim, air, hits and the current move; `clips::over` lays clips on
  it; `dress` turns it into parts (gear, helmets, capes and attachments follow its frames).
- **Moves as data** (`anim/moves.toml`, `moves.rs`): 31 moves, each an arc the hand or foot
  sweeps around the shoulders (from/to degrees, height and reach in arm lengths), timing (wind,
  active, recover, where the hit lands, hold) and body motion (lunge, hop, crouch, lean, twist,
  spin). The nine original actions keep their names and order (slash, overhead, thrust, cast and
  throw now take my-3D2dge's numbers); its other moves were converted to these units (radians to
  degrees, its units to arm lengths, hip heights and metres; its spin is `spinslash` here, ours
  stays the whirlwind); plus stir, stir_back and flick for townsfolk. A skill's hit lands where the skill says; the phases stretch
  around it. `PuppetState::set_action` remembers where the hands were when a new action starts
  (`chain_*`), so chained attacks wind up from there. The whirlwind now turns the body; kicks lift
  the foot through its wind-up; the weapon and its trail follow the arc. `MoveId` is written by
  name in data (an unknown name lists the moves).
- **Legs follow travel** (`PuppetState::travel`), **idle breathing, weight shift and blinks**
  (each character on its own beat: `seed`, from its id on the first tick).
- **Motion clips** (`clips.rs`): the readable key-pose format, kept as is so clips move between the
  engines (hips in percent of standing hip height; body/chest/head turn, lean, tilt; shoulder
  reach and shrug; each limb a direction plus a bend and a twist; feet; blade; root travel).
  Decoding is a port of the reference decoder onto the puppet's own proportions: no source body
  is needed. Checked against it: every limb within a few degrees on sword, dance, breakdance and
  death clips (the spine is one segment here, so a curled spine differs by up to ~14°; lying
  down the thicker torso keeps the pelvis higher). Clips fade in and out over 0.25 s, the old
  one held under the new; `UPPER` keeps the walking legs, `MIRROR`, `TRAVEL`, `ONCE` (fade out at
  the end; any action ends it). State holds only ids and times, so rewind and replays are exact.
- **The libraries, translated with tools.** `clip_import` reads a my-3D2dge set script or a
  readable set (or a folder of them), writes `anim/<set>.json` with the legend and credits,
  checks it reads back and reports the fit. Embedded: QUATERNIUS (88 clips, Universal Animation
  Library 1 and 2, CC0), MESH2MOTION (177, CC0), CMU (60 curated moments, free for all uses):
  325 clips, 6,469 key poses, 1.9 MB. On disk only: anim/cmu/ with every take of the CMU database
  (113 subjects, 4,770 clips, 241,740 key poses, 68 MB, ledger `takes.tsv`), `clips load=cmu`.
  Decision: readable key-pose text counts as data, not an asset file (AGENTS.md updated).
- **Tools:** `clips` (list, find, show as readable text with source and licence, load a folder),
  `clip_import`, `anim_reload`, `animsheet move=` / `clip=` (`mirror`, `upper`, `travel`, `hit`,
  `side`, `def`).
- **Where it shows:** room NPCs perform (`clips = [...]`, `moves = [...]`, `hold`, `mirror`,
  `upper`, `tempo`); any look can have an `idle_clip`; `anim.tempo` and `anim.mirror` settings.
  New stations in the animation wing: **Motion Library** (seven performers: dance, fight, sword,
  everyday, acrobatics, falls, monsters; tempo and mirror pads) and **Action Moves** (blades,
  fists, kicks, magic and more). Shardfall: the hero dies with a captured fall (a different one
  each time) and lies still until rising; cheers on level-up and when a boss falls (upper body,
  never blocking); villagers idle like people when they stop; townsfolk bow when greeted.
  Monsters keep the quick procedural topple (corpses clear in 1.7 s).
- New field-guide words: motion capture, retargeting, key pose, anticipation.
- Tests: `tests/motion.rs` (9), unit tests in moves.rs and clips.rs.
- Not done: a native importer for raw captures (BVH, glTF, ASF/AMC: the sets were translated from
  my-3D2dge's fitted conversions); cloth capes (still three cones); monsters with clips. (The
  importer and monsters in captured motion came after: see above.)

## Fix: slides stopping dead on flat floors, treadmill walkers — 2026-10-08
- **Not floor seams.** Slalom's floor is a single block. Rapier's character controller sometimes
  drops all of a move's horizontal motion when the move presses down into level ground: the
  floor's normal comes back as (0, 0.99999994, 0), which leaves its slope handling no horizontal
  tangent, so it reads the tiny downward remainder as slipping on a non-slip slope and removes
  everything. On the Slalom ICE run that was 8 ticks in 120. The "blocked by a wall" step
  then copied the lost motion into the velocity: an ICE slide on the momentum model stopped dead
  (7.5 to 0 m/s), and the instant model hitched for a tick. Now, when only level ground was hit
  and motion was lost, `character.rs` redoes the move in two parts, across and then down.
  Kinematic platforms still carry the character once: the across part never touches the floor.
- **Treadmills.** The belt's push is subtracted before the blocked check, so walking against a
  belt keeps the walker's own velocity and stride (Walk Cycles' treadmill walker: -0.3 to
  -3 m/s, about 2 steps a second). A belt that shoves the character into a wall stops it rather
  than setting it walking backwards.
- Tests (tests/movement.rs, on an inline flat-floor room with a belt):
  `slides_keep_their_speed_across_a_flat_floor` (momentum with the ICE settings and instant: no
  tick under 95% of top speed, across two floor materials), and
  `walking_against_a_treadmill_keeps_the_stride` (the walker's speed, steps and creep, the
  player's full stride against the belt, and no walking backwards into the wall). Both fail
  without the fix.

## Verticality Tower stairs you can walk up — 2026-10-08
The tower's stairs rose 0.5 m a step, above the character controller's 0.32 m auto-step
(`movement.step_height`), so every step needed a small jump. They were an engine quirk the guide
writers noted, not a design choice. Decision: re-cut them in data rather than raise the step
height (0.32 m keeps crates and curbs as jumps everywhere else). They are now 14 steps of 0.25 m
(the playground's rise) with the same 3.5 m total: five steps west along the lobby's south wall to
a corner, then nine north to the landing, since 14 one-metre treads don't fit in the old 7-row
stairwell. Legend `1`-`9`, `A`-`D` = step n at n x 0.25 m. The station guide's stair line and the
STAIRS sign moved with them. Checked in the REPL: from the lobby floor to the first-floor
checkpoint (y 3.52) with move input only, grounded all the way.

## Effects from the 2D WebGPU showcase, and a station guide in every room — 2026-10-08
Reviewed [michaelcrosato/2d-webgpu-demo](https://github.com/michaelcrosato/2d-webgpu-demo) (about 80
explained 2D GPU scenes, WebGPU and WebGL2). Many of its effects were already in Pavilion (bloom,
outlines, pixel art, dithering and palettes, CRT, grading, chromatic aberration, distortion,
screen-space GI, GPU particles, SDF shapes and text, soft bodies, verlet ropes). Purely 2D tricks
(Mode 7, raycaster, pseudo-3D road, 2D tilemaps, parallax) do not fit a 3D engine and were skipped,
as were GPU-only simulations (fluids, reaction-diffusion, slime, falling sand), which need a
texture-based material path this renderer does not have. Taken, and done the 3D way:
- **Painterly and print styles** (`view.filter.stylize` = paint / halftone / ascii / sketch, with
  `stylize_on` part, `stylize_size`, `stylize_mix`, `stylize_color`), in the composite on the
  finished picture: a generalized Kuwahara filter (8 sectors, polynomial weights; samples from the
  other part of the scene are skipped so paint never bleeds) plus brush streaks and canvas; CMYK
  halftone (four dot screens at 15/75/0/45 degrees, each dot reading its own centre; black only
  when no colour is kept); ASCII (12 characters from 5x7 bitmaps packed in integers); pencil
  sketch (three hatching families by darkness, Sobel contours, lines that redraw 6 times a
  second, coloured-pencil paper). A cheap picture (`base_color`: no GI/outlines/haze) is what they
  sample around a pixel; paint adds back what outlines and GI changed at the pixel.
- **Volumetric light** (`view.haze`, `haze_height`, `shafts`, `shafts_forward`, `halos`): the
  composite marches each pixel's view ray through height haze in 32 jittered steps, asks the
  sun's shadow map whether each bit of air is lit (shadows cut dark shafts), weights it by a
  Henyey-Greenstein phase and dims what lies behind; lamp halos are the closed-form integral of a
  point light along the ray (an arctangent per light). The post pass now binds the shadow map, its
  comparison sampler and the point lights. Pixels with no surface (sky, the void round a level)
  get no haze, and the haze stops a metre under the player's feet.
- **Screen transitions** (`view.filter.transition` = none / fade / iris / diamonds / dissolve /
  mosaic / blinds, `transition_time`, `transition_demo` loops one): a per-pixel mask from one
  number. The app plays the chosen one (default iris, on the player) when you arrive somewhere
  new: another place in Shardfall, or an F2 teleport. Tool captures never trigger it.
- **Wind** (`view.wind`, `wind_angle`, `wind_gusts`, `grass_push`): vertex animation in the scene
  shader for instances flagged `flags::SWAY` (leaves: moves with height above the instance's
  bottom; SDF spheres move whole) and `flags::GRASS` (bends with the square of height, away from
  the player's feet within 0.9 m, and sinks as it bends); gusts roll along the wind as a slow
  wave. Shadows sway too. New `MeshKey::Tuft` (7 two-sided blades). Data: `Sway` (none / leaves /
  grass) on `Visual`, `Decor`, room `[[object]]`s and legend props; legend `grass = { density,
  height, color }` scatters tufts per cell. The wilderness grows grass tufts
  (`terrain.grass_density`, default 0.9 per cell) and its tree canopies sway.
- **Rippling water** (`view.water_ripples`, `water_speed`, `water_fade` = amplitude half-life,
  `water_rain`): `pav_view::water` runs the 2D wave equation on a height grid per water zone
  (cells >= 14 cm, at most 160 x 160, 60 steps/s, reflecting edges, a weak spring back to the
  waterline). Anything crossing the waterline dents it by its speed, splashes and explosions drop
  big dents, rain small ones; dents displace without adding velocity (an early version sank the
  whole pool). Strips of one pool with the same waterline merge into one surface. The mesh's
  vertex colours carry the slope shading and crest foam, so ripples show in flat style too. The
  water's own timestep catches up to 0.5 s (tools render now and then).
- **Teaching (the demo's best idea, extended)**: every room has a station guide: `[learn]` in the
  room file (what you see, how it works step by step, where games use it, phrases to ask for it,
  cost, `knobs` = live settings, field-guide `terms`, `[[learn.code]]` excerpts copied from the
  engine) and a `note` on every pad (shown at the bottom of the screen while you stand on it).
  In the game: H (or the room card's **How it works**) opens the guide window with live sliders
  for its knobs; Esc → **Field guide** has ~85 words (`crates/pav_core/src/field_guide.toml`,
  searchable, cross-referenced) and every room's ask-for-it phrases (click to copy, room name to
  go there). Tools: `room` prints the guide and pad notes, `guide term= / search= / asks=true`.
  `pav_view/tests/learn.rs` keeps it honest: words exist, knobs are real settings, code files
  exist, pads with params have notes. The 34 existing rooms' guides were written by five agents
  from the engine's code (every snippet checked line by line against its file); bloom.toml is the
  model. They also found stale text, now fixed (helicopter spin-up, platform speeds, soft-body
  blasts, NOIR's split, sphere emissives, rain height).
- **World demo rooms** (generated by scripts kept outside the repo, then hand-editable):
  *Light Shafts* (vfx 6: a hall lit through west slits and a slatted roof, a colonnade with
  lanterns and swaying trees; HAZE / BEAMS / SUN pads), *Wind & Water* (vfx 7: a meadow of grass
  legend cells, trees and banners that sway, reeds, a pond with a step, a wading ring and a deep
  middle, a ball dropper; WIND / TOWARD / WATER pads), *Paint & Print* (aesthetic 5: each style
  on OFF / ALL / OBJECTS / WORLD, SIZE and COLOUR rows, the new whole looks; the village diorama),
  *Screen Transitions* (aesthetic 6: a pad per kind that loops it, speeds, STOP, NONE). Open-air
  rooms set `cutaway.height_cut = false` so canopies are not cut near the player.
- **Look & Filters**: new sections *Paint, print & sketch* and *Haze & light shafts* (presets:
  Oil paint, Gouache, Thick impasto, Underpainting, Comic print, Fine print, Newsprint, Terminal,
  Colour ASCII, Pencil, Coloured pencil, Loose sketch; Clear air, Light haze, Dusty sunbeams,
  Morning mist, Smoky hall, Lamplight, Pea soup); the arrival transition is in *Screen*. New whole
  looks: Oil painting, Painted world crisp heroes, Comic book, Newspaper, Hacker terminal,
  Sketchbook, Sketched world painted heroes, Sunbeams, Lamplit fog.
- **Shardfall**: themes have `haze`, `halos` and `grass` (themes.toml): torches glow in the smoke
  of the Ashen Halls and the dust of the Bone Crypts, spores in the Fungal Hollows; the Overgrown
  Ruins grow grass and the Sunken Temple seaweed in patches that part around the hero (placed by
  a hash of level and room, so levels are otherwise built exactly as before); the dusk town has a
  light haze with lamp halos; a gentle draught everywhere; the iris opens on the hero at every
  arrival.
- Checked: captures of every style (town, Mix & Match, Paint & Print), haze/shafts/halos (town,
  Light Shafts hall and colonnade), wilderness grass in wind, the feel-lab pool and the Wind &
  Water pond (wakes, splash rings from dropped balls, rain), each transition mid-close, four
  levels with their themes' air and grass; in the running game under Xvfb: the station guide (H)
  with live sliders, pad notes (STORM), the field guide and the Look & Filters sections.
- Not done: GPU compute simulations from the demo (fluids, sand, slime, reaction-diffusion,
  boids) need a texture material path; halos ignore shadows (a lamp behind a pillar still glows
  in front of it); the haze is a full-resolution 32-step march without temporal filtering, so it
  shows fine grain; the water is drawn opaque.
- Engine quirks the guide writers found (not fixed here): the stealth room's painted cone is cast
  from 0.6 m while sight is checked from 1.3 m. Fixed since (see above): the Verticality Tower's
  0.5 m stairs needed small jumps (auto-step is 0.32 m); an ICE slide on the momentum model stopped
  dead in Slalom (not at floor seams, as first thought); a treadmill walker's legs barely moved
  (belt push counted as blocked).

## Look & Filters: every filter on a part of the scene — 2026-10-08
- **Parts of the scene.** Every drawn instance is either *characters & objects* or the
  *environment*. The view flags `flags::OBJECT` on everything emitted after the static regions
  (characters, props, loot, projectiles, effects, game decals) except fixed scenery:
  `RenderObject::scenery` (from `Sim::frame`) is an entity with no character, a fixed or no
  body, no behaviour, bomb, health, vehicle, soft body or lifetime, and not a game actor
  (town buildings' props, braziers, columns, lava pools, sconces). The scene shader adds 1024
  to the normal buffer's w on objects (groups now fold into 1..1023; still exact in 16-bit
  floats; negative = pixel art as before), so the composite knows each pixel's part.
- **Targets per filter** (`all` / `objects` / `environment`): `view.outlines_on`,
  `view.filter.color_on` (palette, levels, dither), `grade_on` (temperature, tint, contrast,
  brightness, saturation), `scanlines_on`, `grain_on`, `chroma_on`; `pixel_target` gained
  `objects` and `environment`. Shading per part: `view.style_objects` /
  `view.style_environment` (flat / cel / lit; unlit markers and glows keep theirs; the old
  `view.style` still forces one style everywhere). Curvature, vignette, `pixelate` and the glow
  settings stay whole-screen. A pixel's part is read at the pixel-art block centre, so blocks
  agree; the dither pattern now steps with pixel-art blocks.
- **The look layer** (`pav_view::look`): nine sections (pixel art, shading, outlines, palette,
  grading, scanlines, grain & fringe, screen, glow) own fixed view paths; a section that is on
  replaces the scene's own settings (rooms, pads, places, the F1 panel), off hands them back.
  `looks.toml` (embedded) holds 3-8 presets per section (they never change the part a filter
  is on) and 12 whole looks: Pixel heroes, HD-2D, Pixel world crisp heroes, Game Boy world,
  Game Boy, 16-bit, Cartoon, Comic noir, Flat paper, Arcade CRT, Hologram heroes, Posterized
  world. Per-channel posterize shifts the hue of dull colours (the town's grey floor went pink
  and olive at 5-6 levels), so presets use 8+ levels and 24 for pixel-art levels.
- **Menu**: Esc → *Look & filters* (also a button at the top of the F1 panel): whole looks,
  *Scene default*, a before/after *Compare* line, *My looks* (save / use / delete), then a
  collapsible section per filter with an on switch, the part picker (whole scene / characters
  & objects / environment; pixel art also characters only, the hero, other characters, all but
  characters, one entity), preset chips (the matching one is highlighted) and sliders. Moving
  a slider switches its section on, starting from what was on screen. Works with the gamepad
  cursor (B closes). The look is saved to `shardfall_looks.json` next to the exe (browser:
  local storage) a moment after changes and on quit; agent tools over the live bridge see and
  change it.
- **World demo**: new room *Mix & Match* (aesthetic wing, order 4, `rooms/mix_match.toml`,
  generated from looks.toml by a script kept outside the repo): a village diorama with walkers,
  crates and balls and a fixed statue; west, a row per filter (PIXEL ART, INK OUTLINES, GAME
  BOY, NOIR GRADE, SCANLINES) with OFF / ALL / OBJECTS / WORLD pads that stack, then OBJECT
  STYLE and WORLD STYLE rows; east, a pad per whole look (they set every look path) and CLEAN.
- **Tool**: `look` (`name=` a whole look, `section=` + `preset=` / `on=` / `enabled=`,
  `reset=true`, `compare=`, `bench=all` renders this moment under every look, numbered).
  Sessions keep a look layer (`Session::look`) applied in every capture and across `load`.
- Tests: `pav_view/tests/parts.rs` (objects vs environment flags in town incl. a spawned crate
  and fixed scenery, pixel art on either part, styles per part, parts reach the renderer) and
  `tests/look.rs` (each section copies exactly its paths and no path has two owners, presets
  stay in their section and apply cleanly, looks switch on what they name, presets keep the
  part, JSON round trip). Checked visually with `look bench=all` in town, pad stacking and
  whole-look pads in the room, and the window in the running game under Xvfb.
- Not done: bloom is whole-scene (it is computed from the HDR image before the composite);
  a pixel's part comes from MSAA sample 0, so part edges are not anti-aliased.
## Turntable/animsheet frame tall creatures — 2026-10-08
- `turntable` and `animsheet` (`creature_frames` in `game_tools.rs`) cut off tall creatures.
  The Hollow King (5.26 m) lost its head and horns in every frame because the camera aimed at
  the 1.7 m capsule's centre from a distance set by `scale` alone. Now the tool poses every
  frame as the view will (same state, rig and camera direction), takes the box around all of
  them (`agent_tools::pose_bounds`, shared with `anatomy`) and aims at its centre. The distance
  is the old `2.2 + scale * 2.6` unless that would spill a box corner out of the frame (with
  `FRAME_MARGIN` 1.15); then the camera backs off. The camera holds still across frames.
- Checked by eye: all five bosses and generated genomes 164/172/191 now show head to feet in
  both tools, swings and orbiting orbs included. Ghouls, skitterers, spitters, oozes and
  ashdrakes keep the same distance, and the aim moves by a few cm at most.

## Pixel art on part of the scene — 2026-10-05
- `view.filter.pixel_art` (block size, 1 = off) turns part of the scene into pixel art while the
  rest stays sharp; `pixel_target` picks what: `all`, `characters` (every puppet), `hero`,
  `others` (characters but the hero), `world` (everything that isn't a character) or `entity`
  (`pixel_entity` = an entity id). `pixel_levels` posterizes the pixel-art colours and
  `pixel_outline` (on) draws a dark one-block outline just outside pixel-art silhouettes.
  Works with the whole-screen `pixelate`, palettes and the rest of the filter stack.
- How: the view flags the chosen instances `flags::PIXEL` (by outline group: entity id + 2,
  1 for level geometry); the scene pass writes their group negative into the normal buffer's
  w; the composite gives a block its centre's colour when this pixel or the centre is
  flagged, so flagged silhouettes step in whole blocks and nothing else is touched. Cost: a
  few extra texel loads per pixel, only while `pixel_art` > 1.
- The Filter Stack Bench has four new pads (ART OFF / CHARACTERS / HERO / WORLD); RESET
  clears it. Test: `pav_view/tests/pixel_art.rs` (each target flags exactly its instances).
- Not done yet: the block grid is fixed to the screen, so with `world` the level shimmers a
  little as the camera slides (snapping the camera to the block grid would fix it);
  shadows belong to the ground they fall on (pixelated with `world`, sharp with
  `characters`); text labels are never flagged themselves.

## Audit: the bot picks up loot — 2026-10-05
- Audit of the whole repo: fmt, clippy (warnings denied) and every test pass (main
  workspace and `pavilion-lite/`); every room file passes `room_check`. The one real problem
  was in the `campaign` balance runs: the bot needed 52-61 deaths and ~15-20 game-minutes
  for level 4 (the first boss, the Hollow King). The commit before the primary-attack fix
  was worse (boss alive after 30 game-minutes), so the cause was older than that fix.
- Cause: items are only taken by walking over them (the auto-loot filter) or by clicking
  them, and the bot did neither on purpose, so it reached every boss in its starting gear.
  Rift gates were ruled out (blocking them on the nav grid changed nothing).
- Fix (`bot.rs` `fetch_loot`): with nothing to fight, the bot walks to visible items within
  12 m that pass the loot filter and picks them up with `GameCmd::Pickup` (as a click
  would). In levels it follows a nav-grid path and skips items the grid can't reach: a first
  version walked straight and got stuck inside the town portal's ring of pillars. It gives
  up on an item after 10 s. Test: `loot.rs` `the_bot_picks_up_loot_nearby` (fails before).
- Campaign now (levels 1-11, deterministic): 0.7 / 1.0 / 1.4 / 8.0 (19 deaths) / 2.6 / 3.4 /
  6.1 / 8.3 / 0.8 / 10.1 / 6.7 game-minutes, 40 deaths in total, hero level 18 at level 12.
- Open: level 12's Frostbound Colossus stops the bot (47-49 deaths in 50 game-minutes at
  hero level 19 with or without this change; the G6 note that the bot clears all twelve is
  out of date). Retuning the final boss is a design call, so it is left as is.

## Primary attack input fix — 2026-10-03
- Shardfall consumed PRIMARY for the equipped skill, then forwarded it to the character
  controller, which also threw a Pavilion bomb (or fired the demo blaster). Clear PRIMARY
  from both held and pressed movement input after the game handles skills. Left click and
  the controller's primary attack now use only the equipped skill; held attacks still repeat.
- Regression coverage checks repeated sword swings without bomb/blaster events or bomb
  entities, and confirms left click still throws bombs in Pavilion rooms.
- Verified the new combat regression fails before the fix and passes afterward; all 23
  combat, gameplay, genre and skill tests pass. Formatting and pav_core clippy (all targets,
  warnings denied) pass.

## Pavilion Lite: the compact engine for AI agents — 2026-10-02
- New folder `pavilion-lite/`: the essential engine as ONE self-contained Cargo package (its
  own workspace, lockfile and docs; about 7,000 lines) to hand to other AI agents. It builds
  with plain `cargo build` on Rust 1.89+ and needs no system packages for headless use.
  `pavilion-lite/package.sh` makes `dist/pavilion-lite.tar.gz` / `.zip` (~110 KB, source only).
- Kept (compact rewrites of pav_core/pav_tools ideas): fixed 60 Hz deterministic sim with
  snapshots, rewind and input replays + state hash; rapier3d physics; the kinematic character
  controller (instant/momentum models, coyote/buffered/variable jumps, steps, slopes, moving
  platforms, pushing props, knockback, dash, axis lock); procedural puppets (biped, blob,
  beast; held items; act poses); ASCII TOML levels (top-down `xz` and new side-view `xy`
  planes, merged blocks, spawns, triggers, markers, movers, `[params]`); triggers, lightweight
  projectiles with teams/damage/knockback, hp/invulnerability, sparks, screen shake; grid A*;
  `Tunable` params by path; one tool registry as CLI, REPL and MCP (24 tools, incl. `capture
  marks=true`, `filmstrip`, `ascii`, `autoplay` bots, `record`/`replay`, `level_check`).
- Dropped: wgpu renderer, egui panels, audio, gamepad, streaming world, rooms/pavilion, soft
  bodies/joints/vehicles, Shardfall. Games are Rust modules implementing a small `Game`
  trait (setup/update/draw/status/params/bot), registered in `src/games/mod.rs`.
- Sample games with bots and tests: `template`, `platformer` (side view, bot finishes in
  ~13 s), `arena` (twin-stick waves, bot reaches wave 3+ in 60 s).
- Verified: 19 tests (engine units, every game runs/draws/rewinds/replays exactly, every tool
  end to end, bots win); clippy clean with and without the window; MCP over stdio; the window
  under Xvfb; a fresh extraction outside the repo builds and passes on Rust 1.97 and checks on
  1.89. Speed: 15k-80k ticks/s; 640x360 capture ~7 ms, 1280x720 ~18 ms on 4 cores.

- Fresh-agent dry run (another model, only the package and AGENTS.md): it built "Key Hunt"
  (six-room dungeon, keys, gate, slimes, bot, 3 tests; ~580 lines, zero compile errors, bot
  wins 40/40 seeds) in ~25 minutes and listed 13 friction points. All fixed: nav grid no
  longer sees characters as holes (`ground_at` ignores characters/props), nearest walkable
  path start, NPC input resets each tick, unknown tool arguments are errors, REPL quoting,
  `ascii` snaps to cells, `rewind` reports its reach, `marks=` kind filter, `autoplay`
  `until=`/`trace=`/`seeds=` sweeps, hidden level spawns, `player_entered`, fuller API docs.
- Second dry run (a smaller model, a side-view "Tower Climb"): it built and registered a
  working game with passing tests, but its bot couldn't reach the top: platforms stacked
  straight up made the player bump its head, and the level put ledges exactly at the jump
  apex. Added one-way platforms (`oneway = true` / `Spawn::oneway()`), a `reach` readout in
  `status` (jump height, air time, jump length), jump-math and "don't weaken the bot test"
  guidance, and a clearer side-view description (the map reads like a picture). The sample
  platformer now uses one-way planks; its bot predicts landings and brakes mid-air instead
  of hopping into the pit (wins in 11.8 s, 1 death).
- Idle characters on static ground skip rapier's controller (one raycast): 30 idle walkers
  851 -> 5565 ticks/s; buried under 200 crates 80 -> 460 ticks/s.

## Decisions (Pavilion Lite)
- **CPU renderer instead of wgpu**: agent sandboxes rarely have a Vulkan driver; a software
  rasteriser (boxes/cylinders as triangles, spheres and tapered capsules ray-traced per pixel,
  sun shadow map, cel/lit/flat/glow, outlines, fog, 8x8 bitmap font) makes screenshots work
  everywhere and keeps the package dependency-light. The window shows the same images
  through winit + softbuffer (no GPU).
- **One Cargo package**: engine = library, games = modules of the `pav` binary (editing a game
  recompiles only the binary). The package is its own workspace so it builds the same inside
  this repo or alone.
- **Single entity struct + game-owned side tables** (like Shardfall's actors): enemies' brains
  live in the game struct keyed by entity id, so snapshots stay one clone.
- **Events are read one tick later** (`w.events` in `update`), giving game code one simple
  hook instead of pre/post callbacks.
- Characters' `pos` is their feet; colliders become queryable at spawn (`set_aabb`), so
  raycasts work in `setup` before the first physics step.
- MSRV 1.89 (nalgebra/wide via rapier 0.36); no pinned toolchain in the package.

## Shardfall naming and Vercel deployment — 2026-10-01
- Renamed the GitHub repository to `michaelcrosato/shardfall` and updated the local remote.
  `main` remains the default; repository visibility remains private. Shardfall is the app
  and repository title; Pavilion remains the name of the playable tech demo/engine.
- Renamed the game binary/window, browser loader and generated assets, startup settings,
  log and screenshot names, MCP server, documentation, and Linux handoff archive.
- Rebuilt the Windows game and preserved the existing settings and saved hero while
  renaming the game folder to `Desktop\New AI Stuff\Shardfall`. The `Shardfall` desktop
  shortcut points to `shardfall.exe` there.
- Added `vercel.json` and `scripts/build-vercel.sh` for a static WebAssembly deployment.
  The build selects pinned Rust 1.98.1 and a matching wasm-bindgen CLI from `Cargo.lock`;
  the downloaded CLI is checked against the official release checksum. Build output is
  `target/web/`. Vercel metadata and generated environment files are ignored by Git.
- Production: https://shardfall-eight.vercel.app (project `shardfall`, Vercel team
  `michaelcrosato-1122s-projects`). Initial deployment used the verified local static
  build; GitHub is connected for subsequent deployments.
- The GitHub-triggered cold build of `4ff62c3` also succeeded on Vercel and was
  automatically promoted to production, confirming the remote toolchain/bootstrap path.
- Verification: Windows `dist` build, browser/Vercel build, shell lint/format checks;
  browser town/HUD, inventory input, local-storage save, and tech demo rendering. The
  initial production HTML, JS and Wasm returned HTTP 200 and matched the local build
  byte for byte. The subsequent Vercel rebuild serves all three successfully, with Wasm
  as `application/wasm`. Live browser startup has no console errors.
- Linux handoff is now `shardfall-linux-agent.tar.gz`, with a `shardfall/` archive root.

## Linux agent handoff — 2026-10-01
- Added `START_HERE.md` with Debian/Ubuntu prerequisites, Rust setup expectations, CLI
  examples, simulation/rendering checks, MCP usage, and native game launch commands.
- Added `scripts/package-agent.sh`: packages current tracked source (including local edits)
  plus the handoff guide/script under `pavilion/`, with a SHA-256 checksum. Git history,
  build caches, and generated output are excluded. New source files must be added to Git
  before packaging. Updated the design's branch instruction to `main`.
- Verified shell formatting/lint, extracted archive contents and source hashes (199 files),
  executable script permissions, and Cargo workspace metadata from the extracted source.
  This is a source handoff; the receiving agent builds binaries with its Linux dependencies.
- Delivered `pavilion-linux-agent.tar.gz` and its `.sha256` to the Windows desktop.

## Windows desktop build — 2026-10-01
- GitHub's default branch and this local checkout now use `main`.
- Built `main` at `54fa519` with `scripts/build-windows.sh` (Rust 1.98.1,
  `x86_64-pc-windows-gnu`, optimized `dist` profile, six build jobs).
- Verified the Windows CLI natively: 600 town simulation ticks and a 640×360 offscreen
  Vulkan capture (`out/build/windows-town.png`). Inspected the rendered town. The game GUI
  was not launched during validation.
- Copied the self-contained `pavilion.exe` to
  `C:\Users\micha\OneDrive\Desktop\Pavilion\pavilion.exe` and created `Pavilion.lnk` on
  the desktop. Verified the copy's SHA-256 and the shortcut target. Content is embedded;
  the executable imports only Windows system DLLs.

## Status by milestone
| Milestone | State |
|---|---|
| M1 Foundation | ✅ complete (2026-09-30) |
| M2 Core gameplay | ✅ complete (2026-09-30) |
| M3 World & rooms | ✅ complete (2026-10-01) |
| M4 Movement & Feel Lab | ✅ complete (2026-10-01) |
| M5 Physics Lab | ✅ complete (2026-10-01) |
| M6 Procedural Animation Lab | ✅ complete (2026-10-01) |
| M7 Visual Effects Wing | ✅ complete (2026-10-01) |
| M8 Aesthetic & Filter Wing | ✅ complete (2026-10-01) |
| M9 Genre Wing | ✅ complete (2026-10-01) |
| M10 Browser build, live bridge, polish | ✅ complete (2026-10-01) |

## M1 Foundation — done
- Cargo workspace: `pav_core`, `pav_render`, `pav_view`, `pav_tools`, `pav_app` (see AGENTS.md).
- Game window (winit) + wgpu on Vulkan (DX12 via `backend = "dx12"` in `pavilion.toml`).
- Boot diagnostics: 13 numbered, timed stages to terminal, `pavilion.log` and an on-screen panel
  (auto-hides after 10 s, F3 toggles). Windows pop-up with the log path when startup fails.
  Panic hook writes crash reports with backtraces to the log; simulation-thread crashes show a
  red banner in-game.
- Renderer: MSAA 4x HDR scene pass, directional sun with PCF shadows, point lights, flat/cel/
  lit/unlit styles per object, analytic SDF spheres/capsules/rounded cones (per-sample, pixel
  perfect), procedural meshes (cube, rounded box, sphere, cylinder, cone, plane), screen-space
  anti-aliased outlines, tonemapping (soft-knee default), cutaway + occlusion fade (active once
  there is a player).
- Simulation on its own thread at a fixed tick (60/120/240), renderer interpolates; pause, step,
  speed control; rapier3d physics; entities; static blocks in 32 m chunks; test scene.
- `pav` CLI: `scenes load step status entities params set camera capture bench gpu`, one-shot
  or REPL. Captures use lavapipe headless.
- Windows cross-compile (`scripts/build-windows.sh`), self-contained `.exe` (system DLLs only),
  verified booting and rendering under Wine + lavapipe (`scripts/smoke-windows.sh`).

## Decisions
- **Rust 1.98.1** pinned (egui 0.36 needs ≥ 1.95).
- **Math:** glam 0.33 everywhere, same types as rapier 0.36 (which moved to glam).
- **wgpu features:** Vulkan + DX12 only (+ `webgpu` for the future browser build); no GL.
- **Window surface** uses a non-sRGB format; the composite pass encodes sRGB itself (egui wants
  a non-sRGB target).
- **Windows target:** `x86_64-pc-windows-gnu` (mingw) cross-compile; `dist` profile (stripped,
  ~35 MB). Release build is a GUI app that attaches to the parent console when run from a terminal.
- **Files next to the .exe:** `pavilion.log` (fresh each run) and `pavilion.toml` (startup
  settings, created on first run; CLI flags override: `--scene --seed --backend --no-vsync --fullscreen`).
- **Snapshots:** `SimState` is plain `Clone` data (rapier sets are cloneable); the physics
  pipeline is workspace only and lives outside the state.
- **Entities:** one "fat" struct with optional parts in a `BTreeMap` (deterministic order); ids
  are never reused.
- **Level geometry:** axis-aligned blocks ("tiles with heights") stored per 32 m chunk; each
  chunk has a version so the renderer caches instance lists.
- **Parameters:** `Tunable` visitor trait; paths like `camera.tilt`, `view.light.sun_elevation`.
- **Colors:** authored as sRGB hex, stored linear.
- **Temporary keys (M1):** F5 reset, F6 pause, F7 step, F8/F9 speed. M2 finalizes the fixed
  system layer.

## M2 Core gameplay — done
- **Tile levels with heights** (`pav_core/src/level.rs`): ASCII layers + legend (TOML), blocks
  with relative heights, ladders, props, markers; identical neighbours merge into one block.
  First room file: `rooms/playground.toml` (crates, stairs, plateaus with a gap, crawl tunnel,
  two-storey building with ladder and destructible upper floor).
- **Character controller** (`character.rs`): kinematic capsule on rapier's character controller;
  movement models **instant** (with hold-to-slow focus) and **momentum** (accel/decel/skid/air
  control); jump with coyote time, buffering and variable height; crouch and crawl (capsule
  resizes, never stands up into a ceiling); ladder climbing with pull-up at the top; bombs thrown
  at the aim point that remove destructible tiles, throw debris and push things.
- **Puppet v1** (`puppet.rs`): skeleton with two-bone IK, speed-driven walk cycle, arm swing,
  bob, lean into acceleration, squash & stretch spring, crouch/crawl/climb/air poses, eyes that
  tilt toward the camera, optional stepped animation; all proportions/colours are sliders.
- **Camera**: follows the player; "walls down" cutaway lowers geometry near the player and hides
  what is above them (upper floors); occlusion fade tunnel; all parameters live; 8 presets.
- **Input**: keyboard+mouse (physical keys) and gamepad (gilrs), camera-relative movement,
  mouse aim on the ground plane at the player's height, right-stick aim; prompts follow the last
  device used. Fixed system layer (Esc/F1–F12, hold Backspace rewind).
- **Tuning panel** (F1): every tunable (sim, movement, bombs, puppet, camera, view, app) grouped
  by path with filter; presets saved as JSON in `presets/` next to the exe; frame/tick graphs.
- **Time**: pause, step, speed 0.05–8×, hold-to-rewind, timeline scrub slider, snapshot save/load
  (`snapshots/quicksave.snap`), replay save (`replays/last.replay.json`).
- **Agent layer**: new tools `player input spawn despawn teleport rewind snapshot_save
  snapshot_load record_save replay`; MCP stdio server (`pav mcp`, registered in `.mcp.json`).
- **Tests**: `crates/pav_core/tests/gameplay.rs` proves the M2 "done when" list headlessly.

## Decisions (M2)
- Characters are kinematic capsules (radius 0.32 m; stand 1.7 m, crouch 1.15 m, crawl 0.66 m).
  Character gravity (32 m/s²) is separate from prop gravity (9.81) for game feel.
- Rewind = snapshot every 20 ticks + per-tick input log; re-simulation is exact on the same
  build (verified by test). History window default 30 s (`sim.history_seconds`).
- Snapshot files use CBOR (ciborium): rapier and our tagged enums need a self-describing format.
- Replays record inputs from scene start (run-length encoded JSON) plus the final state hash.
- Cutaway lowers whole instances whose footprint touches the cut circle (clean "walls down"
  look) and hides instances entirely above the cut; SDF parts use per-pixel cutting.
- Bombs stop rolling after their throw arc so they land where aimed.
- Startup room setting renamed to `start_room` (M1 files with `scene = "test"` are ignored);
  default room: playground.
- Deliverables are sent zipped (chat upload limit is 30 MB; the .exe is ~40 MB).
- Deferred: live shader editing (M7/M8); per-room key rebinding (M3 room framework).

## M3 World & rooms — done
- **World** (`world.rs`): pavilion hub (plaza with fountain, four corridors with lamps, door gaps)
  at the centre; rooms are auto-placed along their wing's corridor and rotated so the entrance
  faces it; wings: movement/aesthetic → east, physics/genre → north, animation → west,
  vfx/misc → south.
- **Wilderness** (`terrain.rs`): terraced tile terrain from fbm noise (0.3 m steps, water, sand,
  grass, rock, snow), one mesh + one triangle-mesh collider per 32 m chunk, trees, rocks, loose
  props; flattened around the pavilion.
- **Streaming**: regions (terrain chunks, rooms, hub) load around interest points (player +
  agent points), never the camera; far regions go dormant with their entities (positions and
  velocities kept); untouched terrain is dropped and regenerated from the seed; modified regions
  and moved props persist. Budget: 2 region loads per 15 ticks.
- **Room framework**: room files (`room.rs`) with info card (about + try list), wing, primary
  device, movement model, camera defaults, parameter overrides and key remapping applied while
  inside; enter/exit tracking with events; F2 teleport menu, F4 leave, F5 reset room,
  `--room NAME` launch; control guide follows the room's primary device.
- **Room files**: embedded into the exe by `pav_core/build.rs`, overridden by `rooms/` (repo,
  cwd, next to the exe, or `PAV_ROOMS`) and hot-reloaded (notify); errors stay on screen until
  fixed and the broken room keeps its last good version. `rooms/_template.toml` documents it.
- **Sandbox editing** (F10): place / move / delete with the mouse, palette (shape, size, colour,
  physics), ghost preview, "save objects into room" rewrites only the `[[object]]` part of the
  room file (maps and comments kept). New room: `rooms/sandbox.toml`.
- **Synth sound v1** (`pav_audio`): oscillators, noise, ADSR, pitch glide, filter sweep; sounds
  for jump, footsteps, landing (by speed), throw, explosion, room entry; stereo panning and
  distance falloff; runs silently without a device; `audio` tunables (master, sfx, footsteps).
- **Tools**: `rooms room goto room_reset room_check room_reload stream filmstrip audio_capture`;
  CLI output is compact JSON.
- **Renderer**: per-vertex colours, custom meshes uploaded from the scene and evicted when
  unused, distance fog, per-vertex cutaway for large meshes (terrain).

## Decisions (M3)
- Static content is grouped into regions (`RegionKey::Chunk/Room/Hub`) instead of only spatial
  chunks: the region is the unit of streaming and of room resets.
- Rooms are units of streaming (active within 40 m of an interest point); terrain chunks
  within 2 chunks (dormant beyond 3).
- Terrain is one trimesh collider per chunk (shared shape → cheap snapshots/rewind).
- Default start scene is `world`; standalone room scenes stay available for fast agent work.
- Input taps shorter than a frame are never lost (keys and mouse).
- Deferred to later milestones: gamepad remapping per room (keyboard only now), impact
  sounds from physics contacts, signage/in-world text.

## M4 Movement & Feel Lab — done
- **Zones** (`zones.rs`, legend `zone = {...}`): start/finish/gate/checkpoint/kill/water/pad/camera,
  merged into rectangles; floor markings (checkered finish, flags on checkpoints, water surface).
- **Courses** (`course.rs`): leaving START starts the timer, gates in order (missed = +2 s),
  FINISH stores the result and best time per `room/course`; checkpoints; pits respawn; falling
  below -30 m respawns; HUD timer + result card + messages (`pav_app/src/hud.rs`).
- **Pads** apply parameters (restored when leaving the room) and sticky camera cues; **camera
  zones** apply a cue while inside; cues can sweep parameters and flip ortho (camera bench).
  Camera changes blend smoothly (`CameraRig::blend_from_current`); room cameras turn with the room.
- **Behaviours** (`behaviors.rs`): `move` (platforms/doors/crushers, with hold), `rotate`
  (sweepers, pendulums with pivot), `emitter` (aimed/forward/ring/spiral/random, bursts).
  Motion is a function of the tick (exact after rewind).
- **Projectiles** (`projectile.rs`): plain structs, ray-tested against fixed geometry, capsule test
  against characters; cap 6000. Drawn as glowing SDF spheres.
- **Characters**: models instant / momentum / **grid** / **committed** (turn rate, fixed jump arcs,
  crouch-while-running dodge roll); **ledge grab** + shimmy + pull-up, mantle when close to the top;
  **swimming** (float, dive, climb out), wading; **moving platforms** carry, kinematic objects push
  (squeezed against a wall = respawn); **hazards** (knockback/respawn) and hit stun +
  invulnerability flash; **axis lock** (`movement.lock_axis`, for side-view rooms); flat rooms via
  `movement.allow_jump = false`.
- **Feel metrics** (`feel.rs` + app overlay): response ticks, time to top speed, stop time/
  distance, turnaround, jump height/air time/distance, speed graph; **input delay** measured from
  the OS key event to the simulation tick and to the submitted frame. Model / tick rate / vsync /
  smoothing switches in the overlay. Rooms open it with `overlays = ["feel"]`.
- **In-world text** (`pav_render/src/text.rs`): SDF font atlas (Ubuntu Light from egui's fonts),
  alpha-to-coverage glyph quads; room `[[label]]`s, legend labels, zone labels; floor labels turn
  to stay readable for the current camera.
- **Tools**: `course`, `feel`, `camera_bench`; `player` shows hang/swim/roll/stun/model; agent
  sessions apply room camera defaults and cues like the game.
- **Rooms** (movement wing, east corridor):
  - `feel_lab` (model pads, sprint lane with distance marks, jump poles, gaps, ledge wall, pool),
  - `tightrope` (beams 0.6 → 0.15 m over a pit, zig-zag, sliding beam, turning plank, checkpoints),
  - `slalom` (10-gate and 6-gate courses, momentum by default, ICE / NORMAL / GRIP surface pads),
  - `timing_gates` (doors, crushers, sweepers, moving platforms over a pit, pendulums),
  - `gauntlet` (jump / duck / crawl / aimed / bullet-garden turret lanes; ROLL pad),
  - `camera_bench` (one loop course + 9 camera pads incl. auto sweep; camera zone in the tunnel),
  - `tower` (3-floor verticality: stairs, ladders, lift, ledge, crawl vent, duck corridor,
    bombable floor).
  Five of the rooms were built by helper agents (Sonnet) from briefs and reviewed: each was
  verified by driving a full run headlessly; their reports led to engine fixes (walking on
  kinematic objects, zone edges, START handling, label fitting, turret bullets, side views).
- Room names are written on the corridor floor in front of each door.
- Tests: `crates/pav_core/tests/movement.rs` (11 checks) and `tests/rooms.rs` (every room file
  builds standalone; every course has a START and a FINISH).

## Decisions (M4)
- Simulation order: behaviours (set mover velocities) → characters → physics step → bombs →
  projectiles → zones/courses → feel metrics. Rapier's character controller carries and pushes
  characters with kinematic bodies (it expects characters to move before the step); our code
  only adds crush detection (squeezed into a kinematic object = respawn), hazards, and keeps the
  controller's small gap above kinematic floors (without it a character cannot slide on them).
- Ledge grab is off by default; rooms opt in (`movement.ledge_grab`), because a jump plus a grab
  reaches about 3.4 m and would let players climb out of rooms with 2.5–3 m walls.
- Zones are half-open boxes on the ground plane; respawning into a zone doesn't trigger it;
  clipping another course's START never cancels a running timer.
- Low cameras (tilt < 30°) cut away everything in front of the player ("front cut"), so side
  views work in rooms with walls.
- Walking off an edge only grabs ledges higher than where you left the ground; after a jump any
  ledge can be grabbed (so walking into a bombed hole drops you, a short jump is rescued).
- Vehicle (drift car) and flight (helicopter) movement models come with the Genre Wing (M9);
  M4 adds grid, committed, swimming, ledges. Climbing ladders existed since M2.
- Dev builds use line-table debug info and no incremental cache (disk allowance in the cloud).
- Map rows: only a truly empty first line is dropped (a leading row of spaces is a real row).

## M5 Physics Lab — done
Seven rooms in the north corridor (wing `physics`), built by helper agents from data and reviewed:
- **Stacking & Toppling** (`stacking`): 10-box tower, Jenga, pyramid, mixed shapes, curving
  domino line, light vs heavy walls, crate shower pad.
- **Springs & Soft Bodies** (`soft_bodies`): jelly cubes soft/medium/stiff, balloons, tearable
  banner, walk-through curtain, ropes (one tied to a box), spring platforms on sliders, wobbly
  posts on spring joints.
- **Chains & Rope Bridges** (`chains`): 11 m and 16 m bridges over kill pits with checkpoints,
  wrecking ball, hinge door, hanging chains, Newton's cradle, seesaw.
- **Conveyors** (`conveyors`): crate loop, 1/3/6 m/s lanes, upstream course, sorting line into a
  bin, opposing belts.
- **Bounce & Friction Gallery** (`materials`): restitution drop lanes, friction ramps, bounce
  pads, seesaw, ice vs rubber, density lanes.
- **Destructible Floors** (`destruction`): crumble-run course, slow vs fast crumble, glass floor
  smashed by dropped weights, bomb wall, crumbling stairs.
- **Stress Test** (`stress`): spawn pads up to 600 bodies, bullet storm, physics stats overlay
  (~600 ticks/s with 600 bodies).
Engine: soft bodies, joints/chains/bridges, spawners + pad signals, conveyors, bounce pads,
crumbling/breakable tiles, physics overlay, damping, hinge springs, mass-aware pushing, bombs push
soft bodies, `signal` agent tool. Tests: tests/physics.rs (9) + every room builds.

## Decisions (M5)
- Chains default to density 400 and damping 0.3; bridges fix both ends by default
  (`fix_to = Option`), so light links can't fold under a character.
- Characters press on dynamic floors with `movement.weight` (70 kg), and pushing shares momentum:
  speed × push_mass / (push_mass + pushed mass), so heavy props are slow to shove.
- Autostep includes dynamic bodies, so you can walk onto low planks and seesaws.
- Joints to the world measure the object against the world (slider +limit = along +axis).
  `at_b` gives a joint a second anchor (springs that start stretched).
- Glass `strength` is a contact force in newtons; characters never break glass (they are
  kinematic), dropped weights do.
- Conveyors move props whose centre is in the zone; loops need belts that hand over one cell past
  corners (see conveyors.toml).
- Empty meshes are skipped in the renderer (a world capture used to panic on one).
- Helper-agent tips: give each helper its own scratch subdirectory; keep briefs explicit about
  coordinates, tools and what to verify; they work from the prebuilt `target/debug/pav`.

## M6 Procedural Animation Lab — done
Six rooms in the west corridor (wing `animation`), built by helper agents from data and reviewed:
- **Walk Cycles** (`walk_cycles`): stroll/walk/run track, proportions (short/long legs, big head,
  tiny, giant), walk styles (bouncy, stiff, swagger, on twos vs smooth), stairs and slope (foot
  IK), treadmill, pads that change your own stride / legs / scale / on twos.
- **Jointed Limbs** (`creatures`): spider pen over rocks, lizard run, beetles with 4/6/10 legs,
  leg-count line-up, PLAY AS spider / lizard / beetle / blob / giant spider / human, followers.
- **Impact & Recoil** (`recoil`): shooting gallery (knockback 2-14), bomb ring of bipeds and
  creatures, gauntlet corridor, stun vs bounce back, machine gun vs cannon, sizes & bodies.
- **Squash & Stretch** (`squash`): blob pond, squash dial (none/normal/rubber), trampolines,
  high drop, pads for rubber / stiff / blob you.
- **Secondary Motion** (`secondary`): wobble dial, tail lengths, antennae, spinning platforms,
  pets that follow you, pads to grow a tail / antennae / floppy / stiff.
- **Character Style Bench** (`style_bench`): you on a stage with CUTOUT / FLAT / CEL / LIT pads,
  yaw and tilt swing zones, fixed camera pads, cheats (eyes / lean to camera, on twos), and a
  line-up of all four looks plus a cutout and a lit spider.
Engine: body plans (biped/spider/lizard/beetle/blob; creatures are characters with a low capsule),
`rig.rs` (planted feet stepping, follow-the-leader spine, verlet tails/antennae/abdomen with a
wobble-scaled wag), foot IK on steps, hit-recoil spring, cutout look + face-camera lean, NPCs
(`[[npc]]`, `ai.rs`: idle/wander/patrol/circle/follow, separation, hops), `npcs` agent tool.
Tests: tests/animation.rs (5).

## Decisions (M6)
- Creatures reuse the character controller (crawl-height capsule, full speed, can jump) instead
  of a separate mover: they get conveyors, hits, water, platforms and agent tools for free.
- Body plan, proportions and animation are all puppet params, so pads can turn the player into
  a spider (`puppet.body`); NPCs carry their own puppet def (preset + `look` overrides).
- Characters are never sliced by the camera cutaway.
- Text glyphs are drawn without screen-space outlines (they speckled light text).
- Idle NPCs walk back to their spot and face their start direction after a knock.


## M7 Visual Effects Wing — done
Five rooms in the south corridor (wing `vfx`), built by helper agents and reviewed:
- **Lights & Shadows** (`lights`): shadow-casting flickering torches, RGB colour mixing, flicker
  and pulse lamps, a lantern sweeping shadows, a sun dial (dawn/noon/dusk/night), shadow switch.
- **Particle Garden** (`particles`): every preset on a plinth, snow / rain / fireflies, campfire,
  tuning overrides, bomb range, particles on/off.
- **Bloom & Glow** (`bloom`): brightness ladder, neon, bloom dial and threshold, sparkles, day vs
  night, glow balls.
- **Heat & Shockwaves** (`distortion`): lava haze, forge, lenses over checkers, ripple pool,
  repeating shockwaves, bomb range, distortion switch.
- **Global Illumination** (`gi`): Cornell box, contact shadows, colour spill, GI dial (labelled
  as a screen-space approximation, the stretch goal).
Engine: GPU particles (CPU birth, compute integration, premultiplied sprites; presets and
pre-warm), HDR bloom mip chain, distortion buffer (ring/haze/lens/ripple), point-light shadows (4
lights x 6 faces in a depth array), screen-space GI (bounce + AO), object `light` / `particles` /
`distortion`, explosions add sparks/fire/smoke/shockwave, room `[view]` tables and pad `view.*`
params, nearest-64 point lights. Tests: tests/fx.rs.

## M8 Aesthetic & Filter Wing — done
Three rooms in the east corridor (wing `aesthetic`):
- **Pure Styles** (`styles`): the same diorama in flat / cel / lit / unlit, style override pads,
  outline / cel band / rim / tonemap pads.
- **Style vs Filters** (`filters`): split screen (left pure, right filtered) with a pad per filter
  (scanlines, CRT, dither, PICO-8, pixelate, warm, cool, noir, VHS), camera cues aim at the diorama.
- **Filter Stack Bench** (`filter_bench`): rows of stackable filter pads, presets (Game Boy,
  arcade, VHS, noir, PICO-8, 1-bit, amber terminal, sepia), split on/off, reset; F1 has sliders.
Engine: filter stack in the composite (`view.filter.*`: pixelate, curvature, scanlines, dither +
levels or palette gameboy/pico8/cga/1bit/amber, temperature, tint, contrast, brightness, vignette,
grain, chroma, saturation, split).

## Decisions (M7, M8)
- Effects are view-only: lights, emitters and distortion ride on `Visual`, so they survive
  dormancy and edit-mode saves, and never touch determinism.
- Particles: no GPU spawn shader; the CPU writes new particles into a ring buffer (simple, works
  on WebGPU), a compute pass integrates them. New emitters pre-warm so captures and freshly woken
  rooms show them.
- Point shadows sample their six faces with the same matrices used to render them (2D array),
  avoiding cube-map orientation conventions.
- Rooms on neighbouring corridors are placed greedily so they never overlap (they slide along
  their corridor).
- Room `[view]` sun azimuth turns with the room's placement (like camera yaw).
- `view.filter.saturation` (split-aware) for grading; `view.saturation` is the global one.
- Agent `load` re-applies the room's `[camera]` / `[view]`.

## M9 Genre Wing — done
Four rooms in the north corridor (wing `genre`), built by helper agents and reviewed:
- **Bullet Hell** (`bullet_hell`): top-down blaster arena, drone and turret stages, a phased
  boss with a health bar; score, hits, dodgeable patterns (bot-verified 0-hit run, 83 s).
- **Grid Stealth** (`stealth`): a night heist on the grid model; guards with vision cones (cut
  by pillars; tables hide a crouching player), an alert meter, checkpoints, sweeping cameras,
  a crouch-only duct (bot runs reach the vault in 39-49 s with no SPOTTED).
- **Drift Circuit** (`drift`): ~157 m lap with gates, checkpoints, gravel kill traps, a grippy
  and a drifty car, a drift pad and a skid pad (bot laps 12.3-12.4 s).
- **Helicopter Run** (`helicopter`): 9 rings through a small city to a rooftop landing,
  practice pad with a touchdown target (bot run 20.9 s).
Engine: `vehicle.rs` (rapier ray-cast car with handbrake drift, arcade helicopter with a
ceiling; E / pad D-pad right gets in and out), `health.rs` (shootable objects: hp, score,
signal, finish, boss bar for the current room, sway, phases), `stealth.rs` (guard AI with
line-of-sight cones and an alert meter), blaster weapon (`bombs.weapon = "blaster"`,
fire_interval, bullet_speed, shoot_angle, shot_range), small `movement.hitbox`, room `height`.
Fixes from the helpers' reports: car steering sign, characters spawn just outside the
controller skin (they stuck at floor seams for ~1 s), grid steps follow stick strength (NPC
`speed` works in grid rooms), sentries keep their yaw, `player` shows the vehicle, `npcs` shows
guard alert. Tests: tests/vehicles.rs (5), tests/genre.rs (4).

## Decisions (M9)
- Cars use rapier's ray-cast vehicle controller (it serializes, so rewind stays exact); the
  helicopter is velocity-controlled with gravity off while the rotor is up. Riders become
  sensors and are hidden; E gets in and out.
- `VehicleDef` fields default to the kind's preset (a helicopter with only `kind` set flies).
- Projectiles have teams (enemy / player); player shots damage `health` objects.
- A boss with `health.finish` ends the course and stands in for a FINISH tile.
- A fixed `shoot_angle` is in the room's map frame and turns with the room's placement.
- Rooms have a `height` (default 8 m): flying rooms raise it so courses are not cancelled.
- Characters placed by their feet start 0.025 m up (outside the 0.02 m controller skin).
- Grid steps take the stick's strength as their pace (keyboard = full pace; NPC `speed` scales).
- The boss bar only shows for a boss in the player's current room.

## M10 Browser build, live bridge, polish — done
- **Live agent bridge**: the game listens with `--bridge [ADDR]` (default 127.0.0.1:7878) or
  `bridge = "ADDR"` in pavilion.toml. JSON lines over TCP; each request runs a registry tool on
  the simulation thread against the running game (`Session::from_live`), with the game's camera
  and view; camera/view changes come back to the game. Captures use a separate headless device.
  Clients: `pav live [ADDR]` (REPL) and `pav mcp --live [ADDR]` (MCP). Verified on Linux and with
  the Windows .exe under Wine (status, input, set, capture).
- **Browser build**: `scripts/build-web.sh` -> `target/web/` (index.html, pavilion.js,
  pavilion_bg.wasm ~13 MB). Same `pav_app` crate with `cfg(target_arch = "wasm32")`: the sim is
  stepped from the frame loop (no threads), GPU setup is async (finishes in `about_to_wait`),
  egui input via a small adapter (`uiinput.rs`; egui-winit is native-only), Web Audio (resumed on
  first input), `web-time` Instant, room from `?room=NAME&seed=N`, no file watcher / bridge /
  screenshots. Verified in headless Chromium (WebGPU on SwiftShader, flags
  `--enable-unsafe-webgpu --enable-features=Vulkan --use-vulkan=swiftshader
  --use-angle=swiftshader`): boots, renders the world, plays sound, takes keyboard input.
- **Polish**: wing signs over each corridor mouth and a welcome line in the plaza; F2 rooms in the
  hint bar; control guide lists vehicles and room keys; gamepad D-pad right gets in vehicles;
  more glyphs in the world font (dashes, ellipsis, ±, ², ½); bullet-hell hitbox dot; boss bar
  only in the boss's room; `player` / `npcs` tools report vehicle and guard alert; README.

## Known issues and limits
- Browser: needs WebGPU (recent Chrome/Edge); no screenshots, hot reload or file saves
  (sandbox save, presets); the sim shares the main thread, so very slow frames slow the game.
  Not yet tried on a real GPU in a browser (only SwiftShader in the container).
- Distortion has no depth test (shimmer can show through a wall in front of the source).
- The player cannot break glass (bombs and props can); crumble tiles test one centre ray.
- `follow` NPCs have no pathfinding (they walk straight at you and slide along walls).
- The `teleport` tool does not trigger zones (pads, checkpoints) where it lands.
- Drift: no reset-car key (F5 resets the room); grippy and drifty cars differ mostly under the
  handbrake. Helicopter: hitting a tower just stops it (no crash).
- Stealth: a guard that glimpses you stops sweeping (no forgiveness); SPOTTED counts as a fall.
- Bullet hell: score only counts once you leave START; player shots hit in 3D (targets near 1.1 m).
- Determinism across machines, Mac, other browsers: out of scope (DESIGN §16).

## Decisions (M10)
- Bridge requests swap the live `Sim` into a `Session` and back on the sim thread (no copies);
  live sessions skip the session's own room camera/view sync (the game does that).
- Browser build reuses the app crate rather than a separate web crate; wasm-bindgen CLI must
  match Cargo.lock's wasm-bindgen version (0.2.129).


# Shardfall (the showcase game)
Goal: a complete hack-and-slash on the engine (docs/GAME.md has the design and milestones
G1-G6). Work happens on the same branch; each milestone ends with merge to main + a zipped
Windows build.

| Milestone | State |
|---|---|
| G1 Combat core | ✅ done (3423ab6) |
| G2 Loot, items, inventory | ✅ done |
| G3 Passive tree, all skills | ✅ done |
| G4 Monster genome, bosses | ✅ done |
| G5 Town, levels, mechanics, endless | ✅ done |
| G6 Polish, agent tools, final build | ✅ done |

## G1 Combat core — done
- `pav_core::arpg` lives in `SimState::game` (Option<Box<Game>>): `game_pre` (hero input ->
  casts/dodge/potion; monster brains -> movement + casts) runs before characters move,
  `game_post` (casts land, shots, effects, ailments, regen, deaths, rewards, arena waves) after
  physics. Hit-stop scales the whole tick's dt (`Game::time_scale`).
- Data in `/game` (embedded by pav_core/build.rs as GAME_DATA; `data::reload(true)` re-reads
  ./game or $PAV_GAME): `skills.toml` (hero skills and monster attacks share one format),
  `monsters.toml` (families: body plan, archetype, skills, multipliers, puppet look).
- Stats (`stats.rs`, ~75 stats with item-text templates) -> `Sheet`. Damage: per element
  (physical/fire/cold/lightning/poison), armour, resistances, crit, ailments (bleed, ignite,
  chill/freeze, shock, poison stacks), knockback, leech/on-hit.
- Hero skills: slash (3-hit combo), cleave, leap_slam, blade_dash, fireball, frost_nova; dodge
  roll (Space, i-frames), potions (1). Monster skills: claw, bite, smash, stomp, spit, gore
  (telegraphed). Families: ghoul, bonecrusher, skitterer, spitter, ashdrake, bile_ooze.
- Puppets: `ActKind` action poses (slash, overhead, thrust, spin, cast, throw, roar, leap,
  lunge), held weapons (`WeaponLook`), whole-body motion (spin, lunge, leap lift, death topple),
  part glow, frame tint (hit flash, frozen, burning...). `pose_ex` returns the weapon span.
- View (`pav_view::arpg`): telegraph decals, swing arcs, rings, flashes, projectiles with light
  and trails, swing-trail particles, elite auras, ailment particles, screen shake; game event
  particles in fx.rs; synth sounds for the game events.
- App: game mode switches bindings (WASD, LMB/RMB/Q/E/R/F skills, Space dodge, 1 potion, Shift
  stand; gamepad X/Y/B/RB/LB/RT, A dodge), camera preset and look; HUD (`arpg_ui.rs`: orbs,
  skill bar with cooldown sweeps, XP bar, damage numbers, monster bars, banners, death);
  difficulty sliders + presets in the pause menu (`difficulty.*` params).
- Scene `arena` (wave arena). Bot (`arpg::bot`) + tools: game, hero, monster, autoplay, skills,
  game_reload. Tests: tests/arpg.rs (bot clears waves, monsters hurt, mana/cooldowns, dodge,
  rewind exact).

## G2 Loot, items, inventory — done
- Data: `game/items.toml` (114 bases, generated table), `game/affixes.toml` (74 affixes with
  endless tiers), `game/uniques.toml` (19 uniques with powers); loaded and validated in
  `arpg/data.rs` (unknown stats, slots, bases are load errors).
- `arpg/items.rs` (Slot, EquipSlot, BaseDef/AffixDef/UniqueDef, Item, roll_item, unique_item,
  base_scale, local affixes, tooltips `ItemText`, value), `arpg/loot.rs` (drops, ground items,
  gold magnet, auto-loot), `arpg/powers.rs` (16 powers + hooks: on fire, on kill, per tick,
  in `hit`), `arpg/cmd.rs` (`GameCmd`, `Place`, `Spot`, vendor restock), hero equipment (10
  slots), bag (40), stash (120), `refresh_hero` sums gear (weapon stats, armour, powers, blood
  magic) and dresses the puppet (`hero_look`, `PuppetDef::gear` = `GearLook`).
- Town scene `town` (Emberwatch: square, houses, well, lamps, forge, Hilda hammering with
  sparks and turning to greet, stash chest, portal with ripple distortion); arena has a portal
  home. `Sim::game_travel` rebuilds the place at the end of the tick (same tick/rng, entity ids
  continue, region versions bumped so the renderer refreshes).
- `InputFrame::cmd` (one menu command per tick; simhost queues them in `Shared::cmds`).
- View: loot (item shapes, rarity rings, light pillars for rare/unique), coins, burning fields,
  orbiting blades, the usable spot ring; fx/sounds for drops by rarity, pickups, travel.
- App (`arpg_items.rs`): inventory with paper doll, tooltips with tier tags and a compare panel
  (stat-by-stat gains/losses, DPS), green frame on upgrades, context menu (wear, right hand,
  sell, stash, drop), vendor (wares, buy-back, sell all), stash, portal window, character sheet,
  skill bar picker, clickable loot labels (stacked), spot labels with "G: trade" prompts;
  keys I/Tab C K T G; each place has its own light (town at dusk).
- Tools: `loot_roll` (tooltips or distribution summary), `give`, `inventory`, `game_cmd`.
- Tests: tests/loot.rs (drops picked up, equip changes weapon/two-hander/armour/helm look, town
  trade + buy-back + stash + travel both ways, rewind across travel exact, orbiting blades hit
  and vanish when unequipped); items unit tests (every level/rarity rolls, scaling, local).
- Known gaps (later milestones): no saving yet (G5), gamepad cannot drive the menus yet (G6),
  vendor only has the smith (more NPCs in G5), item level requirements are not used.

## G3 Passive tree and all skills — done
- 16 hero skills (game/skills.toml): slash, cleave, leap_slam, blade_dash, fireball, frost_nova,
  rend, ice_shards, war_cry, chain_lightning, whirlwind, blizzard, earthsplitter, blink, meteor,
  toxic_rain (unlocks 1-24). New behaviours: channel (held, pulses, pays per second; cast
  `button`/`pulses`), wave (rolling fissure of quick blasts), buff (war cry: buff mods to user +
  allies, taunt, shove), meteor (`EffectKind::Meteor`, falling rock), field (blizzard, cold
  shards fall), blink (stops short of walls), rain (scattered drops). Skill fields: duration,
  interval, chain, delay, scatter, buff.
- Tweaks (`skills::Tweak`, `TweakField`: damage count radius cooldown cost pierce chain ailment
  duration speed range knockback element) live on actors; `skills::skill_of(actor, id)` gives
  the tuned skill used everywhere (cast, fire, telegraph, HUD cost/cooldown).
- Passive tree (`arpg/tree.rs`, `game/tree.toml`): generated from sectors (road of 8 with
  notables, two lanes with 3 wheels around masteries and 3 skill branches, keystone at the end),
  bridges across gutters between sectors (inner + outer with a keystone), then 30 endless Astral
  rings (stats grow per ring). 265 main nodes (30 notables, 12 keystones, 18 masteries x 4
  options, 48 skill upgrades) + ~4500 Astral nodes. Ids are FNV hashes of layout keys. A light
  relaxation keeps nodes apart. Rules: adjacency to allocated/start, refund keeps connectivity
  (gold), respec (gold), mastery options once per sector. One point per level.
- New powers: `Convert` (Avatar keystones). Stat lines read naturally when negative.
- Monsters keep `base`/`mods` and `Actor::recompute` (buffs work for them too).
- UI: tree window (P): pan/zoom canvas, hover details, click / shift-click path / right-click
  refund, mastery picker, search, reset; "+N passive points (P)" nudge; skills window shows
  tree upgrades; icons for the new behaviours. View: meteors, fields (fire embers / falling ice),
  quick blasts.
- Tools: `tree` (find/take/refund/respec/mastery, what the tree gives), `tree_map` (software
  rasterised PNG of the tree; `Canvas` helper for diagrams). Bot spends points (notables,
  upgrades for its bar skills, no keystones), picks masteries, holds channels.
- Tests: tests/skills.rs (all 16 skills hurt monsters, Twin Flames doubles fireballs, channel
  lasts while held, war cry buff, blink distance, tree rules through commands incl. masteries
  and refund/respec, Avatar of Flame converts, bot spends points and keeps winning); tree unit
  tests (size, connectivity, no overlaps, path/refund rules).

## G4 Monster genome and bosses — done
- Attachments (`crate::parts`): horns, antlers, spikes, crest, tusks, mandibles, plates, eyes,
  orbs, wings on any body plan; body builders report `Anchors` (head, back line, shoulders);
  `PuppetDef::parts`.
- Genome (`arpg/genome.rs`, `game/genome.toml`): body plans (proportion ranges, legs, tails,
  antennae, weapons), parts (which bodies, sizes, counts), palettes per element, archetypes
  (brain + skill pools + stat shape + powers), names. `Genome::generate(data, seed, level,
  opts)` is deterministic; `MonsterSpec` unifies designed families and genomes for spawning
  (`spawn_spec_into` / `spawn_actor`). Element re-colours skills through a `*` tweak.
- New brains: caster, skirmisher (strike and retreat), swarm, bomber (bursts on contact),
  summoner. New powers: death_burst (telegraphed), summon (brood from the summoner's genome,
  same element, capped), enrage.
- Monster affixes (`game/monster_affixes.toml`, 18): stats, powers, `*` tweaks, extra skills,
  size/life/speed; magic 1, rare 2-3 plus a rare name. Monsters keep base/mods and recompute.
- Bosses (`arpg/boss.rs`, `game/bosses.toml`): 5 designed (Hollow King, Mother of Swarms,
  Cinder Wyrm, Frostbound Colossus, Abyssal Bloom) built from genome seeds with overrides
  (body, element, scale, parts, look), phases at life shares (speech, skills, summons, mods,
  powers); generated bosses `gen:<seed>` with three phases. Boss bar in the HUD.
- Arena: every 10th wave a boss (designed in order, then generated); from wave 4 a third of
  packs are generated creatures. Monsters casting big hero skills telegraph; hero spells have
  `effect` values for monster use.
- The Menagerie (`lab` scene, Place::Lab via portals): 20 pedestals (designed families, then
  genomes), genome cards on G, release one to fight, reroll the set.
- Tools: `genome` (seed/body/archetype/element/parts, spawn), `bestiary` (spread of N
  genomes: 487 distinct names in 500), `boss` (list/spawn), `turntable` (multi-angle render
  of any creature), `animsheet` (action frames).
- Tests: tests/monsters.rs (every archetype fights, bombers burst, broods, rare affixes/names,
  every boss through all phases incl. a generated one, wave 10 boss, Menagerie release/reroll,
  rewind exact) + genome variety/determinism unit test.

## G5 World — done
- Layout generator (`arpg/levelgen.rs`): rooms on a 32 m grid (random walk for the main path,
  side branches), sizes snapped to 4 m, five room shapes (plain, pillars, ring, split, cross),
  straight corridors with door gaps; `route()` plans a walk through doors and corridors;
  `place_of()`. Unit test: 200 seeds connect, never overlap, routes reach the exit.
- Themes (`game/themes.toml`, 8) and designed levels (`game/levels.toml`, 12, each one
  mechanic + earlier ones mixed in; bosses on 4, 7, 10, 12). `world::plan(depth)` says what a
  depth is; past 12 the endless Depths are a fixed combination per depth: a theme hue-shifted
  and blended with another's lights, 2-4 mechanics, favoured genome archetypes, monster level
  +2 per depth, a boss every third depth (unused designed ones, then generated).
- Builder (`arpg/world.rs`): floor tiles (2 m and player-only crumbling in crumbling rooms, ice
  colours on ice), walls with door gaps and a darker top course, room furniture by shape, wall
  sconces (theme light), props (rocks, crates, columns, crystals, bones, mushrooms), drifting
  particles per room, the exit gate (sealed by red runes while the boss lives), packs by room
  size (theme families or genomes by the theme's element weights), the boss waiting at the
  exit (not aggro until you arrive).
- The twelve mechanics (`arpg/mechanics.rs`, `Feature`s + a rule per tick):
  shrines (six boons, 15 s, stacking time), powder kegs (Neutral actors; blast hurts monsters
  by a share of their life, the hero a little; chain reactions on a fuse), spike plates (on a
  beat with a telegraph), rift gates (paired, shortcut from near the start to near the exit),
  windways (engine conveyor zones + scrolling chevrons), ward totems (monster actors; -60%
  damage taken to monsters near them), lava (burns everyone; monsters walk into it), ice
  (characters slide via the new `Character::slide`; frozen monsters on ice shatter), crumbling
  floors (engine crumble tiles, new `PLAYER_CRUMBLE` flag; falling monsters die, the hero
  climbs back out hurt), darkness (dark mood, the hero's lantern, wells that flare, burn
  monsters and Kindle the hero), cursed chests (G: three waves of keepers, then rare/unique
  loot), time bubbles (monsters, their casts, cooldowns and projectiles slowed; the hero
  Quickened). Hazards credit the hero for kills.
- `Place::Level(n)` (code 100+n, scene `level/<n>`), the way down (`SpotKind::Exit`,
  `GameCmd::Use`), waypoints (`Hero::max_depth`; the portal lists every depth reached), +1
  passive point for each boss level conquered. HUD: level card, intro banner, minimap turned
  with the camera (fog of war, marks), big map on M; level mood (sky, sun, ambient, fog).
- Town: Odo the gambler (mystery items by slot), Mother Wren the alchemist (more and stronger
  potions), Captain Brannoc at the portal, two villagers walking rounds, Biscuit the dog
  following the hero; greetings, coin flips, stirring, hammering. Hood helm kind.
- New body plan **Quadruped** (hounds, wolves, boars; the dog): legs under a raised body with
  backward joints, chest, neck, snout, ears, tail carried high; in the genome with fitting
  archetypes and parts. All creature bodies now coil and lunge when they attack.
- Bot: fights what is near in levels, otherwise walks the route to the exit (fat-ray steering
  around furniture, unsticking), takes the way down. From level 1 it reached level 4 in five
  game-minutes (hero level 7, 111 kills, no deaths).
- Saving: the hero as JSON next to the executable (every travel, every minute, on quit, before
  scene loads/resets), loaded when a game scene starts; "New hero" in the pause menu.
- Tools: `level` (what a depth is, or the live level: features with positions/state),
  `levelmap` (software-rendered top-down map with every piece), `go` (travel anywhere,
  unlocking waypoints), `goto_feature` (stand next to a shrine, keg, gate...), `game_cmd`
  travel to levels and `use`.
- Tests: tests/levels.rs (all 12 designed levels have their mechanics; endless depths
  combine and stay stable; each mechanic works; boss seals the exit; waypoints; rewind exact),
  tests/town.rs (townsfolk alive, gambling, brewing, portal, save round-trip).

## G6 Showcase polish, agent tools, final build — done
- Navigation (`pav_core::nav`): a walkable grid built from the floor blocks, walls, furniture
  and fixed props (grown by a walker's radius), A* paths smoothed by line of sight, and flow
  fields. Levels build it once (`LevelState::nav_grid`); monsters chase the hero around walls
  along a flow field toward the hero's cell (recomputed when the hero changes cell); the bot
  plans its way to the exit with A*. Both are pure functions of the grid and goal (and the
  grid ignores things that come and go), so rewind stays exact.
- Bot: line-of-sight targeting in levels, fat-ray steering, totems first, backing off when
  nearly dead without potions, never fighting on crumbling floor.
- Balance (`campaign` runs): monster level is now 1 + 2 per depth (23 at level 12), bosses one
  above. The bot clears all twelve designed levels in about 90 game-minutes: levels 1-3 in a
  few minutes each without trouble, boss levels cost it 4-24 deaths (level 12's Frostbound
  Colossus is the wall), the rest 0-6. Humans dodge better than the bot; it's meant to be
  challenging, not punishing.
- Juice: crushing blows (crits, 60%+ of life, shatters) burst monsters into physics chunks of
  their colours (budgeted); kill streaks (Rampage / Massacre / Annihilation) pay bonus xp; a
  boss's entrance (banner, hit-stop, shake, shockwave) the first time it sees you; a pillar of
  light over the way down when it opens; dimmer portals in the dark levels; sconce brackets
  are ghosts (a sliding hero got wedged under one).
- Agent tools (`pav_tools/src/agent_tools.rs`): `see` (screenshot with numbered marks on
  everything that matters and a legend: kind, name, rarity, life, distance, position: visual
  grounding for agents), `campaign` (the bot plays down through levels, a row per level, with
  a wall-clock cap), `theme_swatch` (every theme's palette and the endless blends),
  `turntable`/`animsheet def={...}` (author a creature as JSON on top of any family, boss,
  genome or a new body plan; reports its anatomy), `levelmap nav=true` (walkable grid and the
  planned way to the exit). Tool captures now use each place's own light (`pav_view::arpg::
  place_look`, shared with the app).
- Gamepad: D-pad left toggles the map. Browser saves go to local storage. (Menus: see
  "Gamepad menus" below.)
- Tests: tests/feel.rs (gibs, streak bonus, boss entrance), nav unit test (paths round walls,
  flow points the way).

## Gamepad menus — done
- Every window works on a controller through a virtual cursor (pointer events fed to egui):
  left stick (speeds up when pushed fully) or D-pad steps move it, A / X are left / right
  click, holding Y is shift, the right stick scrolls and zooms the tree, B closes. D-pad down
  opens the hero's panels and LB / RB cycle inventory, character, skills, passive tree. While
  a window or the menu is open the pad doesn't reach the game. Hints in the windows switch
  to button names on a pad (`arpg_items::hint`); the menu lists the game's pad controls.
- `--pad-script FILE` plays a scripted controller (`input::PadScript`), so controller flows
  are testable without hardware: used to check opening the bag and equipping by A, cycling
  to the tree, and taking a path with Y+A, with screenshots.

## Decisions (Shardfall)
- The game is part of the simulation (not a separate crate) so every engine feature works on
  it, including rewind mid-fight and the live bridge.
- One skill format for hero and monsters: archetype brains choose among skills, so procedural
  monsters can use any skill.
- Actors live in a side table (`Game::actors`, keyed by entity) instead of new Entity fields.
- Damage numbers and health bars are egui drawn over the 3D view (crisp); trails are additive
  particles (meshes have no transparency).
- Items store their rolled stat and value (not just an affix id), so data edits never change
  existing items; affix keys are kept for tooltips and analysis.
- Base numbers scale with *item level*, not base tier: endless scaling with one table; tiers
  differ by look and implicit size.
- Menu actions are input (GameCmd in the input frame) rather than direct state edits, so the
  replay/rewind guarantees cover trading too.
- Travel rebuilds the whole SimState in place (not a second Sim): history snapshots hold the
  entire state, so rewinding across a portal just works.
- Powers are on actors, fed by items now and by keystones/monster affixes later.
- The passive tree is generated from a small data file (cluster grammar + lanes/gutters layout)
  rather than hand-placed: one design language, easy to extend, and infinite (Astral rings).
- Skill upgrades are tweaks on the actor applied to the skill definition at use, so monsters
  can carry them too (G4 affixes like "extra projectiles").
- Everything that fights is a genome: designed families and bosses are specs/overrides of the
  same pieces the generator uses, so new content is data and endless content is the same
  language. Parts attach to anchors, not to specific skeletons.
- Levels reuse engine features instead of new systems where they fit: conveyors are the wind,
  crumble tiles are the crumbling floor, Neutral actors are kegs. New engine knobs were small
  and general (`Character::slide`, `PLAYER_CRUMBLE`, prop actors with no character).
- An endless depth's *identity* (name, palette, mechanics, boss) is fixed by its number, its
  *layout* is new each visit: players learn what Depth 20 is, but never memorise it.
- Hazards take a share of a monster's life (paying back resistances) rather than flat damage,
  so exploiting mechanics stays worthwhile at any depth.
- The save holds only the hero; places are rebuilt. Travel is the save point.
- Gamepad menus use a cursor rather than focus-hopping between widgets: it works for every
  window as written (grids, popups, the tree canvas) and costs no per-window code.
- Navigation is derived data (never saved): rebuilt on demand from the level's blocks, so
  snapshots stay small and identical whether or not it was built.
- Balance is judged by a bot campaign, not by feel alone: it's repeatable, and agents can run
  it after every data change.
