# Weapon lab

Weapon values changed while a match runs, from a text file, for everyone in the match. The
owner's rules (2026-12-01); the code and the tests follow this list.

Status: the shared crate `crates/weapon-lab` (values, file, messages, world record) and the
server are built and tested on the host (`cargo test -p weapon-lab`, the match server's
`tests/weapon_lab.rs`), and the server's bots follow the table (`bots/lab_tests.rs`); the
game's side is being built. Nothing is played yet.

## The owner's rules

- **Why:** balance weapons by feel, together, without a release for each value.
- **How a value changes:** a person opens a text file, changes values, saves. The game finds
  the saved file and applies it. There is no panel and no console command.
- **For whom:** everyone in the match, bots too. The same values in every game at the same
  moment.
- **Who may save:** anyone in the match. The last save wins for everyone.
- **What can change:** every weapon characteristic (the list below), fire rate, magazine size
  and the timings included.
- **Loadable:** a file of values put in place is taken up like a save.
- **Where:** the test server only (`test.skhid.link`, its own accounts). It deploys `main`, so
  the lab is on `main` and does nothing unless a server switches it on.

## Switch

- **Server:** `SRP_WEAPON_LAB=on`. Every match of that server is then a lab match, rooms with
  bots too. Off (the default, and the live server): no lab message is taken or sent, and a
  match's options, worlds and bots are exactly as without this feature.
- **Game:** no switch of its own. The lab is on for a match whose options carry the lab entry
  (srp's block after the match options, the next free tag). In any other match the patch
  reads no file, takes no lab message and writes nothing into a world.
- **A lab match** is not recorded as a replay (it would play out with the wrong values). Pay,
  statistics and history are the test server's own and stay as they are.

## The file

- **Where:** `weapon-lab.txt` in the game's folder (where `screenshots` is).
- **Made by the game** at the first lab match when it is missing: every weapon of the game
  data with every value below, as the game data has them. The game never writes it again.
- **Format:** plain text; a weapon's section, then `name = value` lines; `#` starts a comment.

  ```
  [wpn_ak74m]
  damage = 0.42
  rpm = 650
  magazine = 30
  ```

- **Names:** the weapon is its config's name (`gameplay/items/weapons/<name>.options`); a
  value's name is its `weapon-stats.tsv` column, so a tuned file reads straight into an edit
  list for a release.
- **Meaning:** a value is the weapon's base value, before the gun's own modifications, as in
  the game data. A weapon or a value the file does not name keeps the game data's value.
  The file is the whole state: a save replaces everything the last save set.
- **A save is taken** when the file has stood unchanged for two looks in a row (an editor that
  writes in two steps is never read half way). The game looks twice a second.
- **A file that does not parse** changes nothing: the console and the patch log say the line
  and why (unknown weapon, unknown name, not a number, out of the value's range). The whole
  file is taken or none of it.
- **`weapon-lab.current.txt`** beside it: the values in force now, whoever saved, written by
  the game at each change, in the same format (only what differs from the game data). Copy it
  over `weapon-lab.txt` to go on from someone else's values.
- **Told to everyone:** a console line in each game at each change: who saved, the version,
  how many values differ from the game data.

## Values

All of a weapon's match values, by their `weapon-stats.tsv` names:

- damage: `damage`, `pierce`, `stopping`, `stamina_damage`, `near_m`, `far_m`, `far_damage`,
  `melee`;
- fire and magazine: `rpm`, `magazine`;
- timings: `reload`, `reload_start`, `reload_end`, `chamber`, `aim_time`, `show_time`,
  `hide_time`;
- handling: `zoom`, `weight`, `movement`;
- spread: `spread`, `shot_spread`, `max_spread`, `spread_growth`, `aim_speed`, `hip_spread`,
  `aim_spread`, `reload_spread`;
- recoil: `recoil`, `top_min`, `top_max`, `left_min`, `left_max`, `right_min`, `right_max`,
  `pid_p`, `pid_i`, `pid_d`, `shake_min`, `shake_max`, `shake_time`, and patch 274's (`recoil.md`):
  `recoil_delay`, `kick_time`, `recoil_limit`, `first_shot`, `first_shot_after`, `aimed_recoil`,
  `crouch_recoil`;
- sway: `sway_h`, `sway_v`, `sway_period`.

Each value has a range (a closed set of names, each a number in its own bounds; `magazine` a
whole number 1..255, the times, the fire rate, the shake time and the sway period above zero,
chambering from zero: guns that chamber nothing have 0). The bounds are `Stat::domain` in
`crates/weapon-lab`, wide of every gun of the game data. A value outside it refuses the file.
A value equal to the game data's (to the bit) is no override: the template, read back, is the
game data. Numbers are plain decimals (sign, digits, point, digits); the game writes the
shortest that reads back to the same bits.

Patch 274's seven recoil values need not be in a weapon's config. A weapon without one has the
recoil rule's own value (`Stat::unsaid`: delay 0.05 s, limit 63.735, first shot 1 after 0.3 s,
aimed and crouched 1), and the template writes that. `kick_time` unsaid is the shot interval: the
template writes 60 / the game data's `rpm`, and while the file leaves that number as it is the
kick's time follows the fire rate in force; any other number is the kick's time whatever the rate.

Not in the lab, and why:

- `level`, `mm_level`, `rarity`, the `*_bonus` columns: the lobby's and the item's make-up,
  nothing a running match reads.
- `reload_empty`: baked into the reload's clips by the content build; the game reads no
  number for it.
- the fire modes, the weapon's states, whether it chambers a round, its ammunition kinds:
  the shape of the weapon and of its bytes in the world, not a value.
- ammunition's own values (`ammo.tsv`): a later step.

## How a change reaches every game

The games are in lockstep: each simulates the whole match, replays ticks when a late input
arrives, and hashes its world against the others'. So a change is a part of the match's
state, switched at one tick:

- **Version:** a match's weapon values are a numbered table. Version 0 is the game data.
  The version in force is a part of the world (saved and loaded with it, in a lab match
  only), so a replayed tick, a resync and a late joiner use the values of the tick they are at.
- **Order of a change:**
  1. the saver's game parses the file and sends the table to the server;
  2. the server checks it, numbers it (the next version) and sends it to every game of the
     match, again until each has answered;
  3. when every game has it, the server tells the saver's game, which plays "the next
     version" as an input of its place at a tick; the server relays it like any input;
  4. every game switches at that tick, in every replay of that tick.
- **One change at a time:** a save that comes while a change is on its way waits for it, and
  only the newest waiting save is kept.
- **A game that joins or is resynced** gets the tables its world may need before the world.
  A world naming a version the game does not hold is refused, never played with other values.
- **No timers:** each step waits for the answer of the step before; a saver that leaves
  before step 3 ends that change.
- **Numbers travel as bits:** the saver's game is the only one that reads text. The table on
  the wire is (weapon, value name, 32-bit float) entries; the server and the other games
  check and use those bits as they are.
- **A table holds 512 overrides at most** (a few values of a few dozen guns at a time): a save
  goes to the server in 8 carriers at most, a table to the games in one message.
- **A change that ends before its switch** (its saver left) switched nothing: the next change
  takes its version number, announced again with its own table. Each announcement has a
  serial of its own; a game keeps, for a version, the table of the newest serial, and answers
  by serial. So the switch input means "the next version" and never skips one.
- **What the saver is told** besides the switch: its save waits for a change under way; a
  newer save took the waiting place; or the table names an item the server has no weapon of.
- **Kept tables:** the server and each game keep the table in force and the three before it.
  A world for a late join or a resync is seconds old, and each change waits for every game,
  so no world names an older one; a game that joins gets those tables, and the one under way,
  once it has loaded the level.
- **On the wire:** the save goes in 0xE0 carriers of their own impossible prefix
  (`ff ff ff ff ff ff 05 00`), resent until acked, a game's answer that it holds a table too;
  the server's tables, the switch and its answers to the saver are 0xE4s of `ff 'W' 'L' 01`,
  kept until acked (`weapon_lab::wire`). The switch is the saver's profile input 0x81 (beside
  the Dead Man's Switch's 0x80); the server relays it only when it is the one awaited and
  discards any other. A game gets the kept tables when it has loaded the level, before its
  first world; the server checks that a table names weapons of its data
  (`gameplay/items/weapons/wpn_*`).

## What a switch does in a game

- **Every weapon object of that kind** in the match gets the new values at the switch tick:
  every place's kits, guns on the ground, guns made later (a late joiner's, a picked one's)
  when they are made.
- **A gun's own modifications stay:** where the gun's built value differs from the base
  (a roll, a module, an upgrade), the new built value keeps the same proportion to the new
  base.
- **Derived values follow:** the fire rate's shot interval and its clips' pace, each timing's
  clip pace, the PID gains' second copy, the carried weight.
- **State that no longer fits:** a magazine holding more than the new size holds the new size
  from the switch tick. A reload, a draw or an aim under way goes on at the new pace.
- **Skills, gear and boosters** apply on top as they do, at their own sites.

## Bots

- A bot's fire pace, magazine, reload and draw times and its recoil model come from the
  match's table: the game data's values with the version in force over them, from the switch
  tick. Their hits are the games' own, like everyone's.
- **Its weapon:** `rpm`, `magazine`, `reload`, `reload_start`, `reload_end`, `chamber`,
  `show_time` and `hide_time`: a value the table names is the bot's number for it; the clips
  that follow the reload keep their proportion to it (a pistol's or two barrels' from empty;
  a tube's one round is the reload over the magazine). A value the table does not name is the
  bots' own as outside the lab (`bots/guns.rs`; some are the clips' lengths, not the data's).
- **Its recoil:** a bot's recoil rule is patch 274's (`recoil.md`), the game data's for its
  gun (`bot_gear::weapon_recoil`; `KickRule::GameData`). In a lab match its gun kicks by
  `bot_gear::weapon_recoil_over`: its config's `recoil` block and `rounds_per_minute` with each
  value the table names in place of its key, loaded the same way (`bots::recoil::Kick::in_lab`).
  So the thirteen kick values (ranges, `recoil`, the three gains, shake) and the seven of patch
  274 (the `recoil::Tuning`) are the table's where it names them, in the units the loader makes
  of a config's numbers; `shake_time` is no part of the rule, so it changes nothing of a bot.
  The shot interval is the fire rate in force. A `kick_time` the table does not name is the
  config's, and with none in the config it follows the rate in force (`KickTime::Interval`);
  one the table names is that time whatever the rate.
- **No modifications:** the games apply a value so that a gun's built value keeps its
  proportion to the base (above); a bot's gun has none (a bot kit is items, slots and
  counts, `SlotItem`; `bot_gear` takes none of a player's modifications), and the bots' rule
  takes no kit modifier (`recoil::Game::modified` is the identity), so for a bot the value the
  table names is its gun's value.
- **At the switch:** a magazine over the new size holds the new size (the ammo carried
  stays); a trigger held, a reload and a bolt's wait go on at the new pace (a
  reload's rest by the ratio of a whole reload from empty), the kick under way by the new
  rule, its climb so far kept (`Recoil::retune`). Its kits get the new values too.
- **Its tick, not the clock:** a bot takes the values in force at each tick it decides
  (`Lab::in_force_at`). It decides up to two ticks ahead of the match clock
  (`encode::LEAD_TICKS`, 100 ms), so ticks it decided before the server relayed the switch
  keep the old values: its count of rounds may differ from the games' by the shots of those
  ticks, until its next reload fills both magazines. It never reads its rounds from a world.
- On the server the match's `weapon_lab::Lab` owns the tables; each bot keeps its weapons'
  values and the version they are of (`Bot::follow_lab`). Outside a lab match the bots never
  call it: their values and code paths are as without the lab.

## Offline lab (the branch of 2026-11-17)

- `feat/offline-weapon-lab` (one commit, not merged) had a separate exe without a server, a
  HUD panel, console commands and target dummies. Its findings of where a weapon keeps its
  values come over; its exe, panel and commands do not. Alone, the lab is a local server
  with bots.
