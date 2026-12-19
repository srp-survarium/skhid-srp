# The shooting range's weapon desk (0.26g)

**Status: designed (2026-12-19). Nothing built, nothing tested, nothing played.** (Updated below as
the parts are built.)

A player at the range walks up to a table, presses Use, chooses any gun with any modules, parts and
ammunition in the menus the game already has, and gets it in his hands in the running match, through
the game's own holster and draw. The range match is `shooting-range.md`'s.

## 1. The owner's words and the rules

His words (2026-12-19), all of them:

- "каб можна было падайці к сталу і змяніць зброю на любую іншую" (to walk up to a table and change
  the weapon to any other); a true in-match swap: the player stays in the match.
- "any one, you can essentially pick up any module"
- "and any ammo"
- "through already existing menus"

Each rule below is **(owner)** when it is his, else **(mine)**: open to his word.

- **Where** (mine): one desk, a table of the range map near the player's spawn (section 2.10). Its
  place is map data (the edit list `range-desk-1.json`), not code.
- **Who and when** (mine): a living player of a range match, in reach of the desk and looking at it.
  The prompt "Change weapon (E)" is the crate's and the artefact's style; what the game's own Use
  takes there goes first (`weapon_pickup.md`'s rule). Dead: no prompt.
- **The choice** (owner): any gun, any modules (scope, muzzle, grip, second sight with its side)
  and parts, each only where it fits the gun and beside the others, and any round the gun fires: what
  the lobby's range sandbox builds (`shooting-range.md` section 1's long form). One definition of the
  fit: the lobby's (`shooting-range.md` code 2), which the sandbox and patch 418 also follow.
- **Which guns** (mine): every gun the shop offers for weapon 1's slot (the lobby's "offered by the
  shop"). An owned gun is taken as a shop build of its dict id with the chosen modules: no
  camouflage, decals or rolled modification (the range's local host has no account). An owned gun
  the shop does not offer is refused at the desk (the server says why).
- **Stock** (owner): no rolled modification, unworn, as a shop gun in the sandbox.
- **The menus** (owner): "through already existing menus". My reading: the lobby movie's weapon
  lists (inventory, shop) and the workshop's sandbox, where a range build is chosen today; their Go
  makes the pick in the running match. Section 2.9 says what of them runs in a match.
- **Opening the desk again** (coordinator's rule): starts from the build in hand, so one module
  changed is not a gun built again.
- **The effect** (owner, mine for the details): the build replaces the gun in slot 7 through the
  game's own holster and draw (never a forced swap). Its magazine full, its reserve as many rounds of
  its round as the kit's ammo bags take (the crate's rule, as Arms Race's ladder gun gets). A change of
  only a module is a new pick: the same path as a new gun (a new copy, the holster and draw).
- **Death and respawn** (mine): the build stays through death and respawn: he respawns holding it,
  until his next pick. Any number of picks a match. Nothing outlives the match; the account is never
  written.
- **The targets** (mine): keep what the match started with.
- **Everything is in the world** (mine): what a game needs to put the same gun in the same hands is
  in the world, per place, and the match's builds once: a rollback, a resync, a late joiner's first
  world and the server's world reader all see the same. Built for several players, though one plays a
  range match today.
- **Only the range** (mine): every other mode writes the same bytes as before and behaves as before;
  the request is refused there by the client and the server.
- **Failing loudly** (mine): a refusal is logged with its reason, and the player is told when the
  server refuses his build. No silent skip.
- **Limits** (mine, from the game's own limits, section 2.8): at most 32 distinct builds in one range
  match; and a build whose gun's animations would take the match's animations registry past its 2048
  pairs is refused.

## 2. The design

```text
 the desk (Use)            the match server (local host)              every game, the picker's too
 lobby menus -> Go -----> report kind 9: the build ----> checked ----> profile-input relays of the
 (patch: request)          (srp_validate::report)        (range_desk)  picker's place, at ticks the
                                                         mirror kept    server chooses (0xF3)
                                                                            |
                                    world: rules section, after the  <--- the place tick plays them
                                    respawn rule: range_desk::State        (range_desk::State::step)
                                    head: pickup record's slot-7 pick      |
                                    and pending = Recipe::Desk(k)    <--- desk_arm / desk_spawn:
                                                                           the switch (patch 85's)
```

### 2.1 The build (`range_desk::Build`)

What the lobby's long form names, with the round always explicit (the server makes 0, "the usual
round", the gun's lowest-level round, by the lobby's rule):

| bytes | field | domain |
|---|---|---|
| 2 | `gun` | a dict id, not 0; with game data: a gun of weapon 1's slot the shop offers |
| 2 | `scope` | 0 none, else a dict id; with game data: a scope the gun takes as its kind |
| 2 | `muzzle` | as `scope`, a muzzle device |
| 2 | `grip` | as `scope`, a grip |
| 2 | `second_sight` | as `scope`, a second sight |
| 1 | `side` | 0 left, 1 right; 0 without a second sight |
| 4 | `parts` | a mask: bit i the i-th part of the gun's part set by dict id (patch 418's mask); with game data: no bit past them, a selection the game's rules allow |
| 2 | `round` | a dict id, not 0; with game data: a round the gun fires from slot 8 |

17 bytes (`Build::BYTES`), little-endian. Every field is checked once at the boundary
(`Build::decode`: the structural domain; `Fit` with game data: the lobby's rule, moved into
`survarium::v026g::shooting_range` so that the lobby's ask, the match server's check and the world's
check share it).

### 2.2 The desk state in the world (`range_desk::State`)

A range match's rules section carries it after the respawn rule's bytes, where a free-for-all carries
patch 142's spawn history (sites `respawn.save` / `respawn.load`; a range match is never a
free-for-all). 926 bytes, fixed:

| bytes | field | domain |
|---|---|---|
| 1 | version | 1 |
| 1 | `count` B | 0..=32: the match's builds so far |
| 32 x 17 | `builds` | the first B each a [`Build`]; the rest all zero |
| 20 | `chosen` | each place's build: 0xFF none, else an index below B |
| 20 x 18 | `incoming` | each place's build being received: a byte of values got (0..=22: 0 none), then 17 bytes of the bits so far (zero past them) |

- `builds` only grows (append-only within a match); a build chosen again is chosen by its index.
- `chosen[p]` is the build place p's slot 7 is to hold: set by a commit, kept through death and
  respawn, replaced by the next commit.
- Only the range: the context knows a range match by srp's options block (tag `SRPX_RANGE`, 2.4).

### 2.3 The record: `weapon_pickup::Recipe::Desk(k)`

The 29-byte record keeps its size and versions. A desk pick's recipe byte is `0x80 | 3 << 5 | k`
(kit bits 3 with slot 10's bit: refused by every reader today), k the build's index, 0..=31. It is
slot 7's pick (the build in hands) or the pending pickup's (the switch to it under way); it never
names a drop (a death at the range leaves no drop, as in Arms Race) nor slot 10. A reader resolves k
through the match's builds; a desk recipe outside a range match, or past the world's B, is refused.

### 2.4 The request, the server's check and the commit

- **The request** (the picker's game): a client report of kind 9 (`srp_validate::report`, the carrier
  every report uses: an 0xE0 chunk of its own prefix, resent until acked), its body the build's 17
  bytes. Only in a range match, only from a living player at the desk; the patch logs each.
- **The check** (the match server, `range_desk` and the shared fit): a range match; the place in it;
  the build fits (2.1); B < 32 or the build already listed; the registry's pairs (2.8) with the
  build's gun under 2048. Refused: one relay `REFUSED` (below) to the place, so its game tells the
  player; logged.
- **The commit**: the server sends every game, the picker's own too, profile-input relays (0xF3) of
  the picker's place at consecutive wire ticks from the match clock plus a margin: a listed build
  `CHOOSE + k` (one relay); a new one `NEW`, then its 136 bits in 23 relays of 6 bits (`DATA | bits`).
  The server keeps a mirror of the desk state, stepped by the same function over its own relays, which
  are final (it made them): what it decides is what every game will play.
- **The values** (`range_desk::Value`), none a kit choice (0..2) nor Dead Man's Switch's 0x80 (the
  place's tick keeps the next kit for any value of 3 or more, 0x321790): `NEW` 0x81, `REFUSED` 0x82,
  `CHOOSE` 0xA0..0xBF, `DATA` 0xC0..0xFF.
- **Why the server makes the commit**: a pick registers the gun's animations (2.8), which nothing
  takes back. A commit the picker's own game played ahead (its own input) and the server then
  dropped (late) would leave that game's registry otherwise than the others'. Relays the server makes
  are never taken back: a game that played a tick without one rolls back to it and plays it with it.
  The 0xF3 handler (0x27C980) applies a relay for whatever place it names, its own too, through
  `change_input<profile_input>` 0x1FB730 (PROVEN, read); patch 114 checks only that the place is in
  the match. A client's own 0xDE with a desk value is discarded by the server in every match (a game
  never sends one).

### 2.5 The place tick: the commit played

At `technical.place_tick` (0x321790's place tick, every game, a rollback's replay too; patch 180's
site), the place's profile input of this tick, if a desk value, steps the place's state
(`State::step`, one function, total over the values):

- `NEW`: the place's `incoming` starts empty (an earlier one unfinished is dropped, logged);
- `DATA`: 6 bits more; the 23rd completes the build: `Build::decode`; a build that does not decode or
  is already listed by another index is a fault (the server never sends one): logged loudly, nothing
  chosen; else appended (B + 1) and chosen;
- `CHOOSE + k`: k below B chosen; else a fault, logged;
- `REFUSED`: nothing changes; the place's own game tells its player.

Then, for a new build, every game cooks it (2.6) and registers its animations (2.8) in that tick.
Outside a range match a desk value does nothing (no state), as before.

### 2.6 The cook (`gun_cook::start_desk`)

A copy of the holder's own profile (as the ladder's, `ProfileCopy::duplicate`) whose current kit
holds only the build in slot 7 and its round in slot 8: two item records appended after the
profile's items (the gun: its dict id, condition 1.0, no modification, the modules as its upgrade
records packed by `weapon_kit` as patch 418 packs them, the parts written by patch 418's
`upgrades::set_parts`; the round: its dict id), the kit's slot 7 and slot 8 naming them (slot 8 at
the kit's own slot-8 allowance, as the ladder's). A profile already at 68 items or more is refused
(logged: the range profile has about 15). The cooked inventory makes the gun and its modules' models
from the copy's records as it does a dressed ladder gun (`arms-race.md`, "The guns' dress").

- The copy is read only by the cook (the inventory cook builds the items from the copy's records,
  0x2C764C; nothing of the copy is bound to the world). The place's real profile is never written:
  its item count, which the player state's head counts (`M`), is unchanged.
- At remove(1) the own gun is back in slot 7 before the unload (patch 85's restore), so the unload
  never sees the copy's item.
- LIKELY, not traced: that nothing else of the match looks the copy's appended item up by index in
  the place's real profile. The ladder's items are in every profile, so Arms Race never met it.

### 2.7 The switch, the respawn, a world's load

Arms Race's path, with `Recipe::Desk(k)` where it has `Recipe::Ladder(n)`, the place's `chosen` where
it has the rung:

- **The switch** (`desk_arm`, at `freeze.player_tick` beside `ladder_arm`): a living player whose
  slot 7 does not hold its chosen build (its record's pick and pending pickup) and whose hands are
  settled on slot 7's gun starts the switch as `ladder_arm` does: the copy registered under the
  place's pending id, the record's pending pickup `Desk(k)`, the switch looked at now; the game's own
  switch holsters and `on_switch` installs, then `refill` fills its stack to the kit's bags in its
  round. A switch under way is let finish; the next tick starts the next.
- **The respawn** (`desk_spawn`, at `arms_race.spawn_gun` beside `ladder_spawn`): the removal let the
  pick go; the chosen build is installed in slot 7 before anything is in hands (`Mode::Spawn`), and
  the spawn takes it in hand. He respawns holding it.
- **A world's load**: patch 85's `reconcile`, the copy the pick had, else an idle one of the same
  build, else cooked from the holder. Before a sent world (0xE8) `before_world_load` reads the world's
  desk state from its rules section (patch 87 parsed it), makes it this game's, cooks and registers
  the builds this game lacks in their order (2.8), then the named picks, waited for as the ladder's
  (6 s).
- **Copies**: one copy a build a place holds, kept to the match's end (the engine keeps raw pointers
  to a gun its bullets flew from); a build chosen again takes its idle copy.

### 2.8 The animations registry

- A world names each clip by its id, the rank of its pair in the match's registry
  (`animation-ids.md`). The kit guns' pairs are registered at the load; Arms Race registers its ladder
  guns in ladder order from the first frame. A build's gun is registered when the build is first
  listed, in list order, in every game: the order is the world's (`builds`), so a late joiner
  registers the list in order before its first world and gets the same ids. A build of a gun already
  registered adds nothing (a pair met again is the same entry).
- **The pool**: the registry's entries come from a pool of 2048 (0x1F9A60: 0xE000 bytes of 0x1C each,
  PROVEN, read); its allocator gives 0 when it is empty and the insert reads that unchecked
  (`animation-ids.md`). So the server refuses a build whose gun's new pairs would pass 2048, counted
  by `survarium::v026g::animation_registry` from the game data, the match's kits and the listed
  builds. A late joiner's kits add pairs too: whoever builds joining the range checks the pool there.
- **The world check**: the server's count of a range world is the match's kits' and its listed
  builds' guns' pairs; the game's own (patch 87) is its registry's after `before_world_load`.

### 2.9 The menus

To be filled from the investigation of the lobby movie in a match (in progress).

### 2.10 The desk in the map and the prompt

To be filled.

### 2.11 srp-validate and the server's world reader

- The options: tag `SRPX_RANGE` `{13, 1, 1}` in srp's block (the range's map, `SrpBlock::Range`);
  srp-validate's options and the exe (patch 142's options read) take it; a range world's context has
  the desk.
- The rules: a range world's respawn rule is followed by `State` (2.2), read with its domains; a
  world of a range match without it, or another mode's with it, is refused.
- The walk: a player state's desk pick puts its build's gun in slot 7 (`Inventory::desk`, the
  server's shapes of the listed builds' guns from the game data, as `Inventory::ladder`), its round's
  stack the gun's loaded one.
- The server's own readers (`match_msgs::players`, the range's target driver) decode the record with
  the desk recipe and read a desk pick as the slot's own gun, as they read a ladder pick.

### 2.12 Memory

A copy costs about 80 KiB of the survarium and render arenas (`weapon_pickup.md`, "Kept copies"),
and its gun's and modules' meshes and textures load once by name. Cooked when chosen, not ahead.
Kept: one copy a build a place holds or held, to the match's end; at most 32 builds. A late joiner
cooks one copy a listed build before its first world.

### 2.13 Other modes and older worlds

- No other match has the options tag: no desk state is written or read, a desk value does nothing,
  the request is never sent, and the server refuses it and a client's desk values in every match.
- The record's bytes of every other mode are as before: no desk recipe is ever written there, and
  every older world reads as before (the desk byte was refused before).

### 2.14 simulation_changes

What a match of any other mode computes is unchanged. A range match is never recorded (the local host
records nothing, the real server makes no match), so no replay of an older range match exists to be
refused. Decided: no `simulation_changes.tsv` row. (Revisit if range matches are ever recorded.)

## 3. The old incidents and the desk's recipe

- **rev41** (a record carrying bytes each game filled from its own objects): the desk adds no such
  byte. Its recipe is an index into the world's builds; the builds come from relays only; the
  ammunition at the switch is the crate's rule from the synced kit and the build's round.
- **rev42** (records surviving their owners): records are by place and world, destruction forgets
  them, as before; the desk state is the world's rules section and goes with the match; a copy is its
  match's (`MatchId`).
- **rev47** (one record, two guns): a copy holding another gun is never handed out (`stray`); a desk
  copy is found by its build index, which names one build in the match; a rollback naming a pick takes
  back the copy that pick had (`Served`).
- **rev57** (a joiner's pick not installed, the world misread): the joiner reads the builds from the
  world it loads and cooks them before the load (6 s, as the ladder's); a cook not made then is still
  the risk it was.
- **rev75** (a load's weapon call on a fresh cook): a load makes no weapon call, unchanged.
- **83Lb41** (the forced swap): never: the game's own switch, or before anything is in hands at a
  spawn.
- **rev84** (0x648efcd0, the restored animation tree naming another copy): the tree is bound to
  whichever copy is in the hands at every load (`on_animation_restored`), unchanged.
- **New for the desk**: the registry's order (2.8: the world's list), its pool (2.8: the server's
  count), and an own input taken back (2.4: the server makes the commit).

## 4. Accepted limits

- A new build costs every game its cook in the tick that lists it (about 50 ms median, 0.4 s at p99,
  `weapon_pickup.md`): a hitch at the desk, for everyone in the match.
- A pick takes about 1.2 s from Go (24 relays at one a wire tick) plus the holster and draw.
- 32 builds a match; past them the server refuses with its reason.
