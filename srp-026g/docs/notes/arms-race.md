# FFA: Arms Race (mode 20)

The owner, 2026-12-03 (his words, all of them): "let's also implement new гонка вооружений mod for
FFA. The players get to play 15 weapons from stronger to weaker (randomized though the same per
match), with each they have to make 2 kills and final one is 1 kill with battery in hands, this is
battery that cannot be removed and which doesn't drop when you die".

Every bullet below is marked **(owner)** when it is his word above, else **(pick)**: mine, open to
his. Status: spec and design (2026-12-03); what is built is said at the end.

## Picks that need the owner's yes

1. The ladder's rule: five classes in a fixed order, guns drawn at random inside each (below).
2. A gun changes at once on the second kill, with the game's own switch (holster, draw).
3. Only the rung's own weapon advances; grenades, traps and other kills score as in Free for all
   and do not advance. A stock strike of the rung's gun counts as that gun.
4. No grenades and no traps in the kits; medkits and the other pocket items stay.
5. Its share of the free-for-all cards: 15, and Racket, Roulette and Catch the Artifact 15 each
   (from 20), plain Free for all 20, Pistols 10, the Saloons 5 and 5.
6. A mode of its own, 20, with its own 49 configs on the Free for all projects (why: "Mode").
7. The time limit's winner: the most ladder progress, ties share.

## Rules

- **Who:** everyone for himself, as Free for all (`ffa.md`): his own side, its spawns, respawn wait
  and 0.5 s protection, voice for all, no team chat. **(owner: "for FFA")**
- **The ladder:** 15 guns, the same for every player of the match **(owner)**, strongest first,
  weakest last **(owner)**, drawn at random for each match **(owner: "randomized")**.
  - The rule **(pick)**: by class, in this order, drawn from the game data's guns (never a list of
    ids: a new gun of a class joins by itself): machine guns 2, assault rifles 3, sniper rifles 2,
    shotguns 2, submachine guns 3, pistols 3. Inside a class the drawn guns go by their
    `match_making_level`, highest first. A class with fewer guns than its count gives what it has
    and the next class gives the rest (the pistols the last ones).
  - The guns **(pick)**: those Roulette deals from (`roulette::Pool`): whole items, no golden or
    premium copy of another; a pistol is held in one hand (the Kashtan is no pistol). Bare: no
    attachment, no bonus, unworn; a sniper rifle keeps the scope its config names.
  - The draw **(pick)**: by the match server at the match's creation, from the match's seed (the
    options' seed), written into the options (below): every game, a late joiner and a replay read
    the same ladder; nothing is drawn in the game.
- **A rung:** the player's only firearm is the rung's gun, in weapon slot 7; slot 10 is empty
  **(pick)**. Its ammunition is the highest the gun fires (Roulette's), a shotgun's buckshot, as
  many clips as the kit's ammo bags take, from a store that lasts more lives than a match has
  (`twist::STORE_LIVES`); the ammo crate refills it as any gun **(pick)**.
  - His armour, backpack, skills, artefacts and pocket items stay his **(pick)**; his grenades and
    traps are left out of the kits **(pick: they never advance him, and a ladder is about guns)**.
  - The three kits of a profile are armed alike (the first gun, the kit's own armour and pockets).
- **Two kills a gun** **(owner)**: a kill counts for the ladder when it is made with the rung's
  own gun, a shot or its stock **(pick)**, of another player, in play. Anything else (a grenade, a
  trap, an anomaly, a bullet of the gun before still in flight) is a kill as in Free for all (Tab,
  score, pay) and does not move him **(pick)**.
- **The change of gun, at once** **(pick)**: the second kill's tick puts the next gun in his
  hands with the game's own switch (the old one holstered, the new one drawn), in every game at
  the same tick. A rung's gun is the one he respawns with.
- **The last rung, the battery** **(owner)**: the fifteenth gun's second kill puts the battery
  (the battery modes' own, native) in his hands at once.
  - It cannot be put away: weapon keys, the quick slots and the Drop key do nothing while it is
    held **(owner: "cannot be removed")**.
  - It does not drop at his death **(owner)**: it goes with him and he respawns holding it
    **(pick)**; a leaver's battery leaves with him.
  - It cannot be shot with (a carrier never shoots, as in every battery mode); it strikes
    (`battery-hit.md`, patch 143).
  - **One kill by its strike wins** **(owner)** and ends the match, after the usual end delay
    **(pick)**. A kill by anything else on this rung does not count **(pick)**.
  - Nobody else can take it **(pick: it is never on the ground)**. Others see who is on the
    battery: his rung on Tab, and the battery in his hands; no marker through walls **(pick: the
    owner's rule for carriers, Artifact Hunt 2026-11-26)**.
- **No demotion** **(pick)**: being killed changes nothing. Offered, not built: "killed by a
  battery strike loses a rung" (cheap: one more arm of the rule's step).
- **Suicides, falls and deaths** change nothing **(pick)**.
- **Late joiners** start at the first gun **(pick)**; a player who leaves and returns is a new
  place (places are never reused), so he starts there too.
- **Time:** Free for all's 15:00 and its respawn wait **(pick)**. When it runs out the leaders win:
  the most ladder kills made (the rung, then the kills on it), at least one; ties share **(pick)**.
- **Ranking** (Tab, results): rung, kills on it, then Free for all's order (kills, score, fewer
  deaths, place) **(pick)**.
- **Score and pay:** Free for all's (a kill 10, an assist 5), no score of its own; Free for all's
  pay and rating, with the winners above **(pick)**.
- **Bots:** none. The server's bots play the battery modes and Team Deathmatch only
  (`pvb::bots_play`), and the match server refuses them in any other mode
  (`bots::objective::Mode::of_match`): mode 20 is refused the same way **(pick)**.
- **Dropped guns:** no pickup in this mode (a picked gun would be a second firearm) **(pick)**.

## Where it is played

- **An FFA card's version** **(owner: "for FFA")**, "FFA: Arms Race": dealt as Catch the
  Artifact is (`twist::Pick`, `twist::SHARES`): an open room's free-for-all card draws it by its
  share and then plays this mode's map of the card's level and weather. **(pick)** Shares: plain
  20, Racket 15, Roulette 15, Catch the Artifact 15, Arms Race 15, Pistols 10, Saloon (Winchester)
  5, Saloon 5.
  - Never twice in one vote (`twist::Version`). Military Warehouses (a twist only) may draw it,
    Station (Racket only) not, as Catch the Artifact.
  - No private room plays it (their free-for-all is plain), no plain Play, no clan match, no bots.
  - `SRP_MATCH_MODES` may name 20 for a local test: its maps become a pool's, as mode 19's.
- **Mode** **(pick, as mode 19)**: mode 20, rule class 483, lobby number 20, its own configs
  `game_modes/arms_race/<map>_20.options`, made by `scripts/mode-maps/make.py --arms-race` from the
  49 Free for all configs, on their projects unchanged, maps_dict 650-698. Why a mode and not a
  twist on Free for all's configs: the rule's state must be in the world, and a world's rules are
  the ones its config lists (the rule's cook); Free for all's `kills_to_win` 30 would end a match
  before anyone could finish a ladder (31 kills at least); the loading screen, the welcome and the
  end messages are the mode's own.
- **Names** **(owner: "гонка вооружений"; the rest mine)**: "FFA: Arms Race", "FFA: Гонка
  вооружений", and in the other ten languages (the table in "Names").

## The player's screens

- **Top bar:** the match timer alone, as Free for all's **(pick)**.
- **Under the timer:** a short line: the rung and what is left, "7/16 · 1 kill", on the battery
  "16/16 · battery" **(pick)**.
- **Tab and results:** one ranking (above); each row's rung, n/16, in the score column's place
  **(pick)**.
- **Messages:** at the start "FFA: Arms Race. Two kills with each of 15 guns, then one with the
  battery"; at a step nothing (the gun in hands says it); at the end Free for all's victory or
  defeat line **(pick)**.
- **Loading-screen icon:** `SrvGameModeIcons` frame 13, drawn from the lobby's own bitmaps
  **(pick: three variants, `private/renders/arms-race/`)**.

## The design

### The options and the profiles (server)

- The match server draws the ladder (`survarium::v026g::arms_race::Ladder::draw`, from the match's
  seed) and arms every profile (`arms_race::arm`): the profile's items begin with the ladder's
  guns (gun `n` its item `n`) and then their ammunitions, each once (guns of one calibre share
  one stack), then the kits' own items; each kit's slot 7 the first gun, slot 10 empty, its
  ammo slots the first gun's ammunition, grenades and traps out.
- A profile holds at most 69 items and the game does not check it (`static_info.md`): the
  ladder takes 15 guns and at most 15 ammunitions; the kits' own items (armour, pockets,
  artefacts) go after them, and a profile that would pass 69 leaves out the third kit's, then
  the second's pocket items that no other kit holds, until it fits **(pick)**. The server refuses
  to start a match with a profile it cannot fit (never happens with 7 armour pieces and 6 pocket
  kinds a kit).
- The options' srp block carries `{11, 91, [1, (gun dict id u16, ammo dict id u16, gun item u8,
  ammo item u8) x 15]}`: the ladder, which the exe and srp-validate parse once (a profile whose
  items at those indices are not those dict ids is refused by both).

### The rule in the world (exe, patch 279)

- **Class 483**, a copy of the client gather cook as mode 19's 482 (its batteries are the native
  objects the battery rung needs: `victory_items_count` 20 in the configs, one a place, cooked at
  the match's load). Slots 11, 13, 15, 16 and 20 ours as 482's; no battery is put in the world
  except into a battery rung's hands.
- **The state:** `arms_race_rule::Rule` (the crate `crates/arms-race-rule`, one transition
  function `Rule::step` from (state, event) to (state, action), total over its one event): each
  place's rung and the outcome, 21 bytes and `m_size` in the rules blob between the respawn rule
  (and Free for all's spawn history) and the kd stats.
- **The kill:** at `player.killed_event` (0x2DA3DF, the site Ragdoll's and Scavenger's hooks use:
  simulation, once a death, in every game; a rollback re-runs it, a world load sends none). The
  hook turns the death into an `Event::Kill`: the killer (the frame's +48h), the victim (ESI's
  place), the weapon: the bullet (the fifth argument) of a gun whose dict id is ladder gun `n`,
  shot or stock, is `Weapon::Ladder(n)`; the melee bullet of a killer holding his battery
  (`battery::struck_by_battery`) is `BatteryStrike`; anything else `Other`. On the battery rung a
  player never holds anything but the battery, so the strike's test is exact there.
- **Arm:** `Action::Arm` puts the rung's gun or the battery in the killer's hands at once (below).
  `Action::Won` ends play: the kd rule takes no kill after it (patch 142's freeze, by our
  outcome), the server ends the match on the trusted world that shows it.
- **Spawns:** patch 142's, as a match of own sides without a kill target (`Goal::Ladder`).

### A gun in the hands (patch 85's machinery)

- A rung's gun is a **cooked gun** (`vostok::gun_cook`, patch 85: an inventory cooked from a copy
  of the place's profile in which one kit keeps one weapon slot): its recipe here is the ladder's
  item `2n` in slot 7 with its ammunition, of the killer's own profile (`gun_cook::Recipe::Ladder`).
- **Ahead of time:** at the match's load every game cooks each of the 15 guns once (so every mesh,
  texture and animation of the ladder is loaded before play, and every later cook makes only the
  instance); in play, a place entering gun `n` has gun `n + 1` cooked for it in the background. A
  gun let go goes back to its rung's pool and is reused by the next place that reaches it (keep and
  reuse, never freed in a match: the engine keeps raw pointers to a gun its bullets flew from).
- **The swap:** patch 85's install with its switch (`install(Mode::Switch)`): at the kill's
  tick the rung's gun becomes the pending held item, the old one is holstered (its own
  `is_ready_to_be_deactivated`, as a pickup's), then the new one is drawn: about the holster's
  time, in every game the same tick. Never a forced swap in the middle of a shot: that crashed
  the game twice (`weapon_pickup.md`, 83Lb41). At a world load (rollback, late join, resync,
  replay) the install without the switch (`install(Mode::Load)`), the gun in hands derived from
  the rule's rung (no pickup record holds it: the records stay empty in this mode). A cook not
  made in a game when its gun is due is waited for, at most 2 s, as the pickup's; the cooks
  ahead make that wait the exception (measured: a cook of a gun already loaded is 59 ms at the
  median, 170 ms at p90).
- **A respawn:** the kit's own gun is the first; a place on a later rung has its rung's gun
  installed at the spawn (after `initialize`, before the player enters the world, 0x316EA0: no
  put-away, `set_user`, `initialize`, `activate`), and the gun let go at the death (patch 85's
  `on_remove`) goes back to its rung's pool.
- **Pickups off:** in this mode a death leaves no drop (`weapon_pickup::died`), no prompt is
  offered and the server refuses a pickup command (`sane`).

### The battery in the hands

- **Given:** the place's own battery (registry id 120 + place: no state of its own) is put in
  his hands by replaying the switch as the pickup's install does (`deactivate(1)` of the gun,
  `forget_active_object`, held = pending = the battery, `set_user`, `initialize` (its take: the
  native 0.5 s take state, then the carry), `activate(1)`), at the kill's tick, or at the
  spawn. It never lies in the world.
- **Kept:** at `tick_active_object`'s entry (0x2D7650, before the carry's fsm tick), while a
  living player on the battery rung holds his battery, his pending item is set back to it:
  the Drop key, a fire press, the weapon keys, the quick slots and a broken hand only ever set
  the pending item, so none of them starts the put (`is_user_switching` 0x301B30). At his death
  the native let-go runs (`on_holder_death` 0x2FCA50), and the battery, dropped, is taken out of
  the world at once (`remove` 0x300690) instead of lying there; at his respawn it is given again.
  A leaver's is taken out the same way. (A dead player keeping it in his hands would fail the
  world check's held-object test.)
- **The strike:** patch 143's, unchanged.

### srp-validate

- The options' entry 11 (`messages::options`): the ladder (15 pairs, every gun a gun, every
  ammunition one it fires), and every profile's first 30 items the ladder's.
- The world: `ModeRule::ArmsRace` reads the rule (`Rule::read_back`): each rung 0 to 30, a
  winner on the battery, every place past the match's untouched. Batteries: mode 20 has 20 in
  its registry (`CARRIED_BATTERIES`), each carried only by its own place (id 120 + place), and
  only by a place on the battery rung; none lies in the world.

### Memory

- **Models:** every gun of the match is one of the ladder's 15: the meshes, textures and animations
  of 15 guns, loaded once (shared by name, `weapon_pickup.md`, "What a cooked gun holds"). A Free
  for all of 16 players holds up to 32 different guns (two a kit) in the same arenas: a ladder
  match holds fewer different models than such a match, never more.
- **Instances:** a cooked gun costs its own objects (weapon, states, pose, ammo, model instances),
  about 54 KiB each in the 32 MiB survarium arena (patch 85's 180 copies, 9.5 MiB). A place holds
  one gun and has one cooked ahead; a gun let go goes to its rung's pool and the next place to
  reach that rung takes it, so a match of 16 holds at most 16 held + 16 ahead + 15 warm-up +
  what the pools keep: under 100 copies, about 5 MiB, inside patch 85's 192 tickets (without
  reuse 16 x 14 = 224 would pass them).
- **Meshes:** 15 guns' meshes go into the static geometry pool (88 MB, maps use 43 to 48 MiB) as a
  Free for all's players' own guns do.
- **Batteries:** 20 battery objects cooked at the load (the battery mesh once).
- To measure in the first local match: the arenas' use at the load and after a full ladder
  (`SKHID_MEMORY_PROFILE=on`, the cook's log lines), on the largest Free for all map with 16
  players.

## Release

- The exe (patch 279), the match server and lobby (card, shares, kits, results), srp-validate, the
  content (the 49 configs, the texts in twelve languages, the hud and lobby movies, the icon)
  together; a `next` row of `simulation_changes.tsv` (a new mode: no older match plays otherwise,
  but the exe's world format grows a rule).
- **Other modes do not change:** every hook passes on a match whose options have no entry 11; the
  shares change (the owner's yes); nothing else of the twists, Free for all or mode 19.
- A local match must be played, its worlds recorded and checked by `world-check` and
  `world-drift`, before it is merged.

## Names

| language | name |
| --- | --- |
| English | FFA: Arms Race |
| Russian | FFA: Гонка вооружений (the owner's) |
| Ukrainian | FFA: Гонка озброєнь |
| Belarusian | FFA: Гонка ўзбраенняў |
| German | FFA: Wettrüsten |
| Polish | FFA: Wyścig zbrojeń |
| Czech | FFA: Závody ve zbrojení |
| Croatian | Svatko za sebe: Utrka u naoružanju |
| Serbian | FFA: Trka u naoružanju |
| Hungarian | FFA: Fegyverkezési verseny |
| Finnish | FFA: Asevarustelu |
| Portuguese (Brazil) | FFA: Corrida armamentista |
