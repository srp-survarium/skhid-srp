# Live equipment lab

The lab is on the revision 98 test build (main of 2026-12-14 with the lab
merged, its content and server game data). All players need the same balance
EXE as the lab server and the test build's `resources.db.patch_98`. The game now saves a shot count in each fired weapon's
state, so mixing builds in a match breaks world loading.

Copy `survarium_balance.exe` beside `survarium_skhid.exe` in `game\binaries\x86` of the
matching game installation. Double-click the balance exe and choose a separate lab account.
Start a room with other players or choose Player vs Bots. Once the match loads, edit
`weapon-lab.txt` beside the exe and save. Anyone in the match can do this.

Your first save in a match shares all nondefault values in your file. Later saves
update just the fields you changed since your last applied save. For instance, if
one player changes aimed recoil and another changes magazine size, both changes
stay active. If both edit the same field, the later edit wins. Restoring a field
to its default removes that override. Saving a **blank file** resets the whole
match and starts each editor's history over.

Each PC keeps its own editable file. Compare `weapon-lab.current.txt` on both PCs
after a switch. It gives the shared version, the player who saved it, and the
active overrides. For each changed weapon it shows how many matching copies
had reached that version on the client when it wrote the file, including other
kits. A count of zero can indicate a different variant. The file also flags
edits that need another recoil mode.

The server and the game agree on a switch tick. The game updates weapons in hand,
worn armour and active set bonuses on that tick. A save usually takes about a
second to be noticed, plus the time for all the games to acknowledge it. Save
during the match even if you prepared the file earlier.

## Lab accounts

New lab accounts start at level 100 with 100 million silver and maximum
reputation with all four playable factions. The pack includes all active
weapons, armour, modules, cosmetics and supplies. Ammo uses the game's starter
quantities and each other supply starts at 100. On lab server startup, existing
accounts get any missing items and amounts. Higher balances, equipped kits and
existing item modifications are preserved. Use a separate database for this lab.

## Switch

- **Server:** `SRP_WEAPON_LAB=on`. Every match of that server is then a lab match, rooms with
  bots too. Off (the default, and the live server): no lab message is taken or sent, and a
  match's options, worlds and bots are exactly as without this feature.
- **Game:** no switch of its own. The lab is on for a match whose options carry the lab entry
  (srp's block after the match options, tag 13). In any other match the patch
  reads no file, takes no lab message and writes nothing into a world.
- **A lab match** is not recorded as a replay (it would play out with the wrong values). Pay,
  statistics and history are the lab server's own and stay as they are.

## The file

The balance EXE creates `weapon-lab.txt` beside itself at startup if it is
missing. It never replaces an existing file. To regenerate it, move the old
file out of the game folder and start the EXE again. The build reads the lab
server's game data and includes the resulting text in the EXE. The installed
game still supplies the models, sounds and runtime values.

The file lists **Weapons**, **Armor** and **Sets** in that order. Each group
is sorted alphabetically. Armour keys include their directory, so
`[helmet/duty_exo_026]` and `[gloves/duty_exo_026]` refer to different items.
Older short names work where they identify one item. Revision 96 has 46 sets.
Five have editable bonuses. The rest have empty sections.

### Copying values from the simulator

The file opens with a commented H&K 416A5 example. It pairs each setting
with its simulator label and units. For example, **Taper** maps to `recoil`.
Leave the example commented and make changes under `# Weapons`.

Find the weapon by its section name or its English simulator name. The **Fire rate and V1 recoil**
and **Way back** blocks follow the order of the simulator's **Custom gun**
panel. Copy the number in the input box into the matching line, leaving the
key unchanged. For Up and Climb limit the adjacent degree readout is a preview.
The default Kick time follows Fire rate. The file keeps the full value even
when the simulator rounds it to the nearest millisecond.

| Simulator field | File key | Meaning |
| --- | --- | --- |
| Fire rate | `rpm` | Rounds per minute |
| Up min and max | `top_min`, `top_max` | Vertical range in simulator input units |
| Left and Right min and max | `left_min`, `left_max`, `right_min`, `right_max` | Horizontal ranges |
| Up, Left and Right growth | `top_growth`, `left_growth`, `right_growth` | Change in each multiplier per shot |
| Up, Left and Right growth limit | `top_growth_limit`, `left_growth_limit`, `right_growth_limit` | Ceiling for an increasing multiplier or floor for a decreasing one |
| Side limit | `side_limit` | Distance from centre in Left/Right units where further sideways kick reaches zero |
| Taper | `recoil` | How much of the next kick remains as each offset builds |
| Climb limit | `recoil_limit` | Climb in Up units where further upward kick reaches zero |
| Shake limit | `shake_limit` | Hip shake strength where further shake reaches zero |
| Kick time | `kick_time` | Seconds to reach full kick |
| First shot and First shot after | `first_shot`, `first_shot_after` | Multiplier and reset time in seconds |
| Aimed and Crouched | `aimed_recoil`, `crouch_recoil` | Multipliers |
| Delay | `recoil_delay` | Seconds before recovery |
| Pull, Build-up and Brake | `pid_p`, `pid_i`, `pid_d` | Recovery controls |
| Camera wobble Up and Side | `camera_wobble_up`, `camera_wobble_side` | Signed peaks in degrees, −10 to 10 |
| Camera wobble shape | `camera_wobble_profile` | 0 uses the weapon's own shape or the simulator fallback. 1 uses the HK416 shape |
| Gun kick Back | `gun_kick_back` | Signed peak in millimetres, −100 to 100 |
| Gun kick Up and Side | `gun_kick_up`, `gun_kick_side` | Signed peaks in degrees, −10 to 10 |

### V1 limits

**Growth limits** apply to the individual multipliers for Up, Left and Right.
For each direction with nonzero growth, the multiplier starts at `first_shot`
and changes by `growth` per shot. All three use the same shot count. Reloading,
drawing the weapon or waiting at least `first_shot_after` seconds resets it.
The following examples use `first_shot = 1` and show the multipliers before taper.

| Growth | Growth limit | First four multipliers |
| --- | --- | --- |
| 0.25 | 1.5 | 1, 1.25, 1.5, 1.5 |
| 0.25 | blank | 1, 1.25, 1.5, 1.75 |
| 0.25 | 0 | 0, 0, 0, 0 |
| −0.25 | 0.5 | 1, 0.75, 0.5, 0.5 |

A blank growth limit removes the stop. The multiplier can never go below
zero. Growth accepts −100 to 100 and its limit accepts −1000 to 1000.
With growth set to 0, the first shot uses `first_shot` and later shots use 1,
regardless of the growth limit. Shake always uses that rule.

**Taper limits** apply to the accumulated offsets. As an offset approaches
its limit, each new kick contributes less. For example, with `recoil = 1`
and `recoil_limit = 20`, a climb of 10 leaves half of the next up kick.
At 20 it contributes nothing. The same calculation uses distance from centre
for `side_limit` and hip shake strength for `shake_limit`. Each accepts
0 to 1000. Zero disables taper on that axis. The animation still stops at
63.735 Up units, 21.48 Left/Right units and 1 full shake. Limits above those
values let the kick keep more strength as it approaches the animation limit.

### Animation

**Camera wobble** moves the view during the shot, including while aiming.
**Gun kick** moves the model and its sights relative to the view.
**Hip shake** is a separate recoil effect that plays while firing without aiming.

To try the HK416 wobble on the AK-12, change these three lines in the existing
`[wpn_ak_12]` section under `# Weapons` and save. Use `[wpn_ak_12_premium]`
if that is the variant equipped.

```ini
camera_wobble_up = -0.892
camera_wobble_side = 0.91
camera_wobble_profile = 1
```

The profile selects the shape only. Keep both signs when copying the peaks.
For a visible model movement, try `gun_kick_back = 12` and `gun_kick_up = 1`.
Return the values to their original numbers to restore the stock pose.
The first actual edit of each type to reach a firing animation logs
`weapon_lab: sampled Camera wobble` or `weapon_lab: sampled Gun kick` once per match.

### Editing the file

Use a section per item or set with `name = value` lines. A `#` starts a comment.

  ```
  [wpn_ak_74m]
  damage = 0.42
  rpm = 650
  magazine = 30
  ```

- **Names:** the weapon is its config's name (`gameplay/items/weapons/<name>.options`); a
  config value uses its column name in `weapon-stats.tsv`. The six animation controls are lab-only.
- **Meaning:** a value is the weapon's base value, before the gun's own modifications, as in
  the game data. A weapon or a value the file does not name keeps the game data's value.
  The file is the whole state: a save replaces everything the last save set.
- **A save is taken** when the file has stood unchanged for two looks in a row (an editor that
  writes in two steps is never read half way). The game looks twice a second.
- A rejected save leaves the previous version in force. The console and patch log
  identify the line and the valid range. For example, `rpm = 6500` reports
  `0 < rpm <= 6000`. Magazine size must be a whole number from 1 to 255.
  The game checks every line before sending any changes.
- **`weapon-lab.current.txt`** beside it: the values in force now, whoever saved, written by
  the game at each change, in the same format (only what differs from the game data). Copy it
  over `weapon-lab.txt` to go on from someone else's values.
- **Told to everyone:** a console line in each game at each change: who saved, the version,
  how many values differ from the game data.

## Values

The lab has six animation controls, four [recoil version controls](#recoil-versions)
and the following settings from `weapon-stats.tsv`.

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
  `recoil_delay`, `kick_time`, `recoil_limit`, `side_limit`, `shake_limit`, `first_shot`,
  `first_shot_after`, `top_growth`, `top_growth_limit`, `left_growth`, `left_growth_limit`,
  `right_growth`, `right_growth_limit`, `aimed_recoil`, `crouch_recoil`;
- sway: `sway_h`, `sway_v`, `sway_period`.

Each value has a range (a closed set of names, each a number in its own bounds; `magazine` a
whole number 1..255, the times, the fire rate, the shake time and the sway period above zero,
chambering from zero: guns that chamber nothing have 0). The bounds are `Stat::domain` in
`crates/weapon-lab`, wide of every gun of the game data. A value outside it refuses the file.
A value equal to the game data's (to the bit) is no override: the template, read back, is the
game data. Numbers are plain decimals (sign, digits, point, digits); the game writes the
shortest that reads back to the same bits.

Patch 274's extra recoil values need not be in a weapon's config. A weapon without one has the
recoil rule's own value (`Stat::unsaid`: delay 0.05 s, limits 63.735, 21.48 and 1, no growth or growth stops, first shot 1 after 0.3 s,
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

### How a shot is posed

The balance build generates per-item profiles from the lab dictionary's fire
clips and the calculator samples measured by `scripts/wiki/shot_motions.py`.
Version 1 uses the signed aimed peaks as file defaults. A missing curve has a zero
reference peak. Leaving a value at its default passes the native sample through.
An edited axis uses its clip's 33 samples or the simulator's fallback shape,
which peaks at 6/32 of the pass. The HK416 profile substitutes its two
camera curves. Clip timing, blending and events remain in the engine.

When the lab version includes motion changes, patch 296 calls the lab after
evaluating a bone and before mixing it. Only a configured fire clip of the
matching player or gun qualifies. The hands' `Item` bone controls the eye
used by the game. The gun's `offset` bone controls its visual pose. Changes
are relative to frame zero of that clip. Other axes and shared assets stay
untouched. Each client poses all players, including bots, using the active
table restored with the world. The server bot planner has no animation rig.

V2 embeds the 0.69d fire clips as cubic segments. Each matching joint
takes its translation and rotation from the host clip's first frame plus
the donor's movement since frame zero. The game still supplies the skeleton,
phase, clip duration and blending. A sorted list of the host fire paths
keeps other layers out of the gun lookup. The mixer selects the matching
shot variant, including empty shots and the alternate pair on guns with a
sight attached. A missing joint keeps its host animation. Explicit simulator
peaks override their individual axes on `Item` and `offset`.

At full aim, V2 follows the current sight mount. On the AK-12 the
default rear sight sits on `offset`, bone 1. The model's own `aim` sits on
the root, bone 0. With the eye held at the idle pose, the sight moves
past the eye when the offset turns or translates. After the native
alignment call and before the aim blend, the client applies
`inverse(current mount) × idle mount × alignment` in row-vector order.
The user's sight distance adjustment still applies. This changes only
the first-person alignment for that frame. The camera, numerical recoil
and hip animation still run. V1 keeps patch 172's idle alignment.

The mount comes from the current modules table. A fitted eye names
its own bone. The default rear sight can have its eye baked into the
model, so its slot identifies the mount. If a matrix is unavailable
the original alignment remains in effect. The reference build also
computes eye relief against its live `body_aim` plane. The lab uses
the installed eye relief and the host's blend.

## Reticle during fire

Both versions use main's patch 386. The renderer draws first-person dots,
rings and scope grids once after distortion. The separate lens and paint
keep their original passes. See [the draw order](renderer-026g.md#92-other-passes-one-line-each).
It needs no setting in the text file.

## Recoil versions

Set `recoil_version = 2` under the weapon's existing heading and save.
The change uses the usual synchronized lab switch, including the weapon in
hand. A new EXE creates the full template at startup if the file is absent.

```ini
[wpn_ak_12]
recoil_version = 2
v2_vertical = 1
v2_horizontal = 1
v2_randomness = 1
v2_camera = 1
v2_arms = 1
v2_gun = 1
v2_aim[1] = 1.25, 90, 4
```

Save **after the match loads**. The first file check records the file already
on disk, so joining a room with an old file never overwrites another player's
settings. Confirm a change in `weapon-lab.current.txt`.

For aimed fire, `aimed_recoil` only applies with `recoil_version = 1`.
To change `v2_aim[n]`, set `recoil_version = 2` under that same heading.
The first row controls the first shot after recovery. The aimed pattern
takes over once the aim is complete. A row for the inactive version stays
in the table so switching versions preserves a player's other settings.
The client warns once per affected weapon on the console and marks the
individual rows in `weapon-lab.current.txt`. For diagnosis the lab server
logs the first 16 changed weapon entries, including mode and index.

Version 1 is the default. Version 2 uses this item's 0.69d hip and aimed
sequences. Each multiplier accepts 0 to 5. Start with 1 for the original
pattern, or use 0 randomness to follow the centre of each step. With 0
vertical or horizontal, that axis gets no new movement. The last three
multipliers control the camera, player joints and weapon joints. A still
source track stays still at any multiplier. The AK-12 has a still camera
track. For visible camera movement on it, edit the camera peaks above.

- `v2_hip[n]` and `v2_aim[n]` set strength, angle in degrees (90 points up)
  and the spread added by shot `n`. Counting starts at 1. The last row
  repeats. Each weapon has its own number of rows.
- `v2_hip_zoom[n]` and `v2_aim_zoom[n]` set extra recoil and extra spread
  for zoom slots 1 through 8. A value of 0.25 adds 25 percent.
- Each mode has `pid_p`, `pid_i` and `pid_d` for the proportional, integral
  and derivative terms of the return controller. `cooldown` delays return
  and `recovery_per_shot` controls how fast the sequence resets, both in
  seconds. Higher `accuracy` reduces the random variation.

Only changed columns count toward the limit. `weapon-lab.current.txt`
writes those columns separately, for example `v2_aim_strength[1] = 2`.
Use either form for a given column. A save replaces the whole active table.

Both versions use the current fire rate. The V1 ranges, taper, growth, limits, first shot,
kick time, hip shake and return settings apply only to version 1. Switching
versions resets the active recoil controller. Adjusting the multipliers
preserves the current burst. A saved world restores its own controller.
See [how the pattern advances](recoil.md#lab-version-2). The wiki simulator
still shows the version 1 calculation.

## Armour and sets

Use the section names in the generated file. An armour piece can expose `armor`
for its main protection, `arms` for forearms, `back` for the back, `ano` for anomaly
protection and `weight` for carried weight. Protection is a fraction from 0 to 1.
The match recomputes affected totals from the original contributions of the
pieces currently worn. It repeats that step after inventory relinking on a spawn
or world load. Other protection totals stay untouched.

The server sends set membership and existing values from its game data in lab
options (tag 14 after tag 13). A complete set counts copies and covered slots.
The game applies the difference to the kit's original modifier block, preserving
the other skills and bonuses. Removing a line you previously changed restores
its original value. Changes affect the match. Lobby cards still show the release data.

| Section in revision 96 | Editable lines |
| --- | --- |
| `[set.duty]` | breath_vibration, movement_speed_when_aiming |
| `[set.freedom]` | movement_speed, dispersion |
| `[set.heavy_armour]` | blast_damage |
| `[set.nomad]` | quiet_steps |
| `[set.zubr_um4]` | max_carried_weight, artefact_synergy |

`quiet_steps` and `blast_damage` use steps of 0.005. Pocket size, artefact slots,
set membership and item types stay fixed for a running inventory. The Pilgrim
bonus grants a slot, so there is no numeric Pilgrim line. A file can override up
to 768 values across the three kinds of sections.

## How a change reaches every game

The games are in lockstep: each simulates the whole match, replays ticks when a late input
arrives, and hashes its world against the others'. So a change is a part of the match's
state, switched at one tick:

- **Version:** a match's weapon values are a numbered table. Version 0 is the game data.
  The version in force is a part of the world (saved and loaded with it, in a lab match
  only), so a replayed tick, a resync and a late joiner use the values of the tick they are at.
- **Order of a change:**
  1. the saver's game parses the file and sends the table to the server;
  2. the server checks the table and applies the differences from that player's
     last applied file to the shared settings, keyed by item, field and row index.
     It numbers the combined table and sends it to every game of the match
     until each has answered;
  3. when every game has it, the server tells the saver's game, which plays "the next
     version" as an input of its place at a tick; the server relays it like any input;
  4. every game switches at that tick, in every replay of that tick.
- **One change at a time.** Each player can have one waiting file. A newer
  save from that player replaces only their own waiting file and goes to the back
  of the queue. A rejected or cancelled save leaves the player's history unchanged.
  An early switch request waits until the game has played the preceding version.
  If the combined table exceeds 768 overrides, the server refuses the entire edit.
- **A game that joins or is resynced** gets the tables its world may need before the world.
  A world naming a version the game does not hold is refused, never played with other values.
- **No timers:** each step waits for the answer of the step before; a saver that leaves
  before step 3 ends that change.
- **Numbers travel as bits:** the saver's game is the only one that reads text. The table on
  the wire includes the item ID, field, row index (zero for a scalar) and
  32-bit float. Clearing a configured growth limit uses index `0x80` and a
  zero payload, distinct from a numeric zero and an unchanged field.
  Every participant checks the same bits.
- A table holds up to **768 overrides**. A save goes to the server in up to
  16 carriers of 48 entries. The games receive the table in one message.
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
  (`ff ff ff ff ff ff 05 01`), resent until acked, a game's answer that it holds a table too;
  the server's tables, the switch and its answers to the saver are 0xE4s of `ff 'W' 'L' 02`,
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
  base. Exactly (`weapon_lab/apply.rs`): each gun's values as it was built are kept once, the
  first time the lab sees it, and every version is applied from them, never from the version
  before (a rollback applies an older one the same way). A value the table does not change
  keeps the gun's bits. A changed one is built / base x new, in the exe's own unit (a recoil
  range kept / 21.48, a pace kept as a clip's length over a time: the same proportion); with
  a base of 0 (most guns' `movement`, `pid_d`) the gun's difference to it is kept (built +
  new). `magazine` is rounded to a whole number, 1..255. A time of 0 (chambering on a gun that
  chambers) leaves that pace as it was.
- **V1 tuning** keeps milliseconds for timing and fractions of each animation
  range for taper. Fractions above one remain valid. Live growth and limit edits
  replace the selected axis values while retaining its current shot count.
  A `kick_time` the table changes becomes a
  fixed time, from the gun's own (its shot interval while it followed the fire rate); one it
  does not change stays as built, so a gun whose config has none follows the fire rate in force.
- **Derived values follow:** the fire rate's shot interval (which patch 274's rule reads at every
  shot and tick: the way back's start, and a kick's time while it follows the fire rate) and its
  clips' pace, each timing's clip pace, the carried weight.
- **State that no longer fits:** a magazine holding more than the new size holds the new size
  from the switch tick. An aim under way goes on at the new pace (its time is read each tick).
  A reload, a draw or a chambering takes the new pace from its state's next pick of its clip
  (`get_weapon_lexeme`): whether a clip already playing follows is the animation's, not
  proved; the first play test looks at it.
- **A double barrel holds two at most:** its idle state has a clip for 0, 1 and 2 rounds
  loaded and picks it by the count with no bound (0x30F274), so its magazine stays at most 2
  whatever the table says. A world's load bounds a weapon's loaded rounds by that alone in a
  lab match (patch 115 bounds it by the magazine elsewhere): a world of an older version may
  hold more than the magazine in force before its version is set.
- **`movement` and the weapon-penalty skill:** a gun's movement value is a node of its user's
  kit list, linked when the gun is taken out (and at a world's load) unless the kit's
  `move_speed_weapon_penalty` is above 0 and the value is not. The switch changes the node's
  value in place (and has the list sorted again); a value whose sign it changes under that
  skill is linked or not as it was until the gun is taken out again.
- **Skills, gear and boosters** apply on top as they do, at their own sites.

## In the game (patch 330)

- **When guns change:** at the switch's tick (the saver's place tick, `technical.place_tick`,
  every game, every replay of it); at every world's load's end (`keeper.world_loaded`: the
  world's version); a gun bound to the match (`weapon.bound`, bind_to_game_core 0x2E30F0: a
  place's guns, a late joiner's) at once; a gun in the registry the lab has not seen (a picked
  copy, which patch 85 binds itself) at the next tick's first place.
- **The world's record** is right after the respawn rule's own bytes, before a free-for-all's
  spawn history and Freeze Tag's rule (`respawn.save`/`respawn.load` order -1).
  `srp-validate` reads it in a lab match's world (`world::Context::weapon_lab`), refuses a
  lab match's world without it and any other world with it; the receiving game (patch 87)
  refuses a world of a version it does not hold, the existing refusal of a world (the server
  sends another).
- **The game data's value** of a gun is its items dictionary entry's config with the exe's
  defaults: `reload_start` and `reload_end` the reload's time when absent (0x30B393,
  0x30B3CB), `aim_time` 0.2, `hip_spread` and `aim_spread` 1, `movement` 0, patch 274's defaults
  from `Stat::unsaid`; `chamber` only for a gun whose states chamber (0x30B42B), none for another
  (the file refuses it there).
- **A gun's recoil tuning** is patch 274's (`recoil.rs`'s table, by the weapon's address): made
  from its config at its constructor, before the lab first sees the gun. The lab reads it into
  the gun's baseline then (`recoil::tuning`) and sets each version's through `recoil::tune`,
  the table's one way in besides the constructor; the destructor drops both (patch 274's hook
  first, then the lab's). The table holds 512 tuned weapons (`recoil.md`): every gun of a lab
  match may be tuned, and a gun left without room in one game and not in another would play
  otherwise.
- **The balance build** reserves up to 5.25 MiB for the arena, including
  the embedded file, pattern bank, motion samples and runtime tables.

## Bots

- A bot's weapons come from the match's table: the game data's weapon rows with the version in
  force over them, from the switch tick. Their hits are the games' own, like everyone's.
- **One way in:** the bots make their guns and kicks from weapon rows
  (`survarium::v026g::weapons::WeaponParams`: `bots::guns::Table`, `bots::recoil::kicks_of`), the
  game data's in every other match. In a lab match the rows are the game data's with each value
  the table names put in (`bots::lab::tuned`, one arm for each lab value), and the same code
  makes the guns and kicks of them (`bots::lab::Weapons::under`, one set per distinct table).
- **What follows:** every lab value the bots read: the fire rate, the magazine, the reload and
  its start and end, chambering, the aim, draw and holster times, an iron sight's zoom, the
  damage and its distances, piercing, stopping, the stamina hit, the spread's seven, and the
  28 recoil values (the kick's thirteen and patch 274's fifteen). A `kick_time` the table
  names stays fixed when the rate changes. A default kick time follows the rate in force. The
  other clip of a two-clip reload keeps its proportion to the first.
- **What does not:** `melee`, `weight`, `reload_spread`, `shake_time` and the sway's three: the
  bots read nothing of them (the games apply them to a bot's body like anyone's). `movement`
  is in the row, but the bots' reckoning of their own pace does not read a weapon's.
- **Modifications:** a bot's gun with its kit's modifications and factors is made from the
  table's base values the way it is made from the game data's (`guns::arms_in`). The games keep
  a built value's proportion to its base; for a modification that adds instead of multiplying
  the two differ by that addition's share.
- **At the switch:** a magazine over the new size holds the new size (the ammo carried stays);
  a trigger held, a reload and a press's wait go on at the new pace (a reload's rest by the
  ratio of a whole reload from empty). `Reflex::retune` keeps the climb so far when
  tuning the same model and resets it on a V1/V2 change. Bots use the centre of
  each V2 step. Each kit keeps its rounds left and a new life keeps the settings.
- **Its tick, not the clock:** a bot takes the values in force at each tick it decides
  (`Lab::in_force_at`). It decides up to two ticks ahead of the match clock, so ticks it decided
  before the server relayed the switch keep the old values; its ledger of rounds is set right
  by the next world it reads its gun from.
- On the server the match's `weapon_lab::Lab` owns the tables; each bot keeps the version its
  weapons are of (`Bot::follow_lab`). Outside a lab match the bots never call it: their values
  and code paths are as without the lab.
- **Memory:** a table's guns are kept for good (a `Gun` is a `&'static`), about 40 KB a
  distinct table: a lab server's cost, a save being a person's.

## How to (balancing with it)

1. Everyone copies `survarium_balance.exe` into `game\binaries\x86` of their Skhid folder,
   starts it and signs in with a name of their choice (`deploy/lab-server/README.md`).
2. Find `weapon-lab.txt` beside the EXE. Create or join a room and start a match.
   Bots can fill the other places.
3. Open it in any text editor (the game can stay open: Alt+Tab), change numbers, save. About a
   second later every game in the match has them, the bots too; the console (`~`) says who
   saved, the version and how many values differ. A line the game cannot read changes nothing
   and the console says which line and why.
4. Read `weapon-lab.current.txt` to compare the applied version and settings
   with the other players. The first save shares your overrides and later saves
   merge your edits. A blank file resets all players' settings. The game leaves
   the file alone on entry, so save once during the match.
5. What a save does not change, and what does it later: "What a switch does in a game" above
   (a reload or a draw under way takes the new pace at its next clip; a gun's modifications keep
   their proportion).
6. Keep a session: send `weapon-lab.current.txt` to whoever makes the retune.

## A session as a retune

The retune script accepts only weapon config columns. Copy those lines with their weapon
headings into a separate file, leaving out the six animation keys, armour and sets.

```
python3 -I srp-026g/scripts/content-edit/weapon_lab_retune.py weapon-lab.current.txt            # what differs
python3 -I srp-026g/scripts/content-edit/weapon_lab_retune.py weapon-lab.current.txt --write    # into the table
```

The first prints each value with the table's (`wpn_ak_74m rpm 650 -> 700`); `--write` puts the
numbers into the table's cells and changes nothing else, so `git diff` of the table is the
proposed retune, reviewed and released as any other change of it. A value the table leaves empty
is compared with the game's default for it. Run on a copy of the table and one sample file
(2026-12-07); not yet on a file a game wrote.

## The balance exe

`survarium_balance.exe` is the game's exe built for the lab server
(`deploy/lab-server/build-balance-exe`, three options of `patch_026g.py`): the lab server's
login address inside (`--server=`), its login server's public key (`--sign-in-key=`,
`SRP_SIGN_IN_KEY` of `vostok/build.rs`, Skhid's in every other build), and a user folder of its
own, `Documents\survarium_balance` (`--user-folder=`).

- **Why a folder of its own:** the game keeps the account it last signed in with, its settings
  and its logs in `Documents\survarium`. A second exe signing in elsewhere would put the lab's
  account where Skhid's exe reads its own. With its own folder it never reads or writes
  Skhid's, at the price of settings that start anew (a copy of `user.cfg` carries them over).
- **How:** `engine_world::get_user_data_directory` (0x18BD0) makes the folder's path once: the
  Documents folder (SHGetFolderPathA, lower-cased), a backslash and the product's name, which it
  asks 0xE4390 for (`call` at 0x18C61, a C string in EAX, "survarium"). The build makes that call
  `mov eax,<SRP_USER_FOLDER>`, a text of the arena's. Everything that asks for the user folder
  asks that function (the mount of `user_data`: `user.cfg`, the log, `crashes`,
  `streamed_textures`; the patches' `engine_user_data_directory`). The players' build has the
  call as it was (the self-test's check of the default build).
- The revision 94 build started under Wine using the installed resources and
  the separate Documents folder. Two-player edits to held equipment still
  need a play session. Scripted clients exercise the server and protocol.

## Offline lab (the branch of 2026-11-17)

- `feat/offline-weapon-lab` (one commit, not merged) had a separate exe without a server, a
  HUD panel, console commands and target dummies. Its findings of where a weapon keeps its
  values come over; its exe, panel and commands do not. Alone, the lab is a local server
  with bots.

## Where a weapon keeps each value (the exe)

A weapon reads none of these from its config in a match: its object holds them, set when it is
built (the ctor `weapon_core::weapon_core` 0x2DF0D0 and its loaders, `load_config_parameters`
0x30AB40, the states' constructors from the block of `query_weapon_states` 0x30B2B0). Rows of
`fields_026g.tsv`; every one below is read live where the match uses it (the addresses there).

| values | where | encoding |
|---|---|---|
| damage, pierce, stopping, stamina_damage, near_m, far_m, far_damage | weapon +51Ch..+534h | as in the config |
| melee | +544h (the stock's bullet data +53Ch, its +8) | as in the config |
| spread, shot_spread, reload_spread, aim_speed, spread_growth, max_spread, hip_spread, aim_spread | +3D8h..+3F4h | as in the config |
| left_min/max, right_min/max | +430h..+43Ch | config / 21.48 |
| top_min/max | +440h, +444h | config / 63.735 |
| shake_min/max, recoil | +448h, +44Ch, +454h (patch 274's rule) | as in the config |
| shake_time | +450h (the camera shake's time scale while the weapon fires, get_camera_shake_lexeme 0x2E13EA; patch 274's rule does not read it) | as in the config |
| pid_p, pid_i, pid_d | +458h..+460h (patch 274's rule) | as in the config |
| sway_h, sway_v, sway_period | +27Ch..+284h | as in the config |
| aim_time | +5F8h | as in the config |
| zoom | +5B4h | 1 / config |
| rpm | +464h (60 / rpm, patch 274's rule); each fire state's clip scale +138h (len / 30 x rpm / 60) | |
| reload | the reload state's +138h (len / 30 / time); a tube reload's one-round substate +14Ch (len / 30 x magazine / time) | |
| reload_start, reload_end | a tube reload's start and finish substates +14Ch | len / 30 / time |
| show_time, hide_time | the show and hide states' +150h | len / 30 / time |
| chamber | the chamber state's +138h | len / 30 / time |
| magazine | +5E4h (u8); a tube reload's one-round scale | |
| weight | the weapon's inventory item +218h; its inventory's weight is recomputed when +184h is set | as in the config |
| movement | the item's modifier 4 (+118h) and the weapon's node value +61Ch, linked into its user's kit list 4 | as in the config |
| recoil_delay, kick_time, first_shot, first_shot_after, aimed_recoil, crouch_recoil | Patch 274's `recoil::Tuning` | Milliseconds and multipliers, with optional interval-based kick time |
| recoil_limit, side_limit, shake_limit | `recoil::Limit` | Divided by 63.735, 21.48 and 1 respectively, or off |
| top_growth, left_growth, right_growth and their _limit fields | `recoil::Growths` | Signed steps with optional stops |

The game's copy of the PID gains at +4B0h..+4B8h (the constructor's, 0x2DF37E) is read only by the
game's controller 0x3321E0, whose one caller is the tick patch 274 replaces: the lab leaves it.

A weapon's states are the list at +328h (next at +4), each known by its vtable (the image rows of
`fields_026g.tsv`, a plain class and its sound handler's); a tube reload holds its three
substates at +130h..+138h.
