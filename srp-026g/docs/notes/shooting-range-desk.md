# The shooting range's weapon desk (0.26g)

**Status (2026-12-19): built and compiled, never played.** Built (the crates under `cargo check`,
the exe linked with `tools/test-build`, the lobby movie compiled with `tools/checks/movie.sh`): the
world's desk state and its parser (2.2, 2.11), the desk recipe (2.3), the request and the server's
check and commit (2.4), the commit played at the place tick (2.5), the cook (2.6), the switch, the
spawn and the load (2.7), the registry's order and pool (2.8), the menus over the match and the
movie's desk mode (2.9, its "As built"), the desk's place in the map, its read, its prompt and Use
(2.10), the refusal told, the texts in every language. The hold of the picker's own profile inputs
(2.4, hazard 1) is patch 180's `busy`, which already holds them (read, 2.4). Proven in the exe by
reading: the cook reads only the copy and nothing reads the real profile at the appended index
(2.6); a relay of the local place is played as any other (2.4); the menu's input, show, advance and
hide paths (2.9). Tested: the round-trip proofs of the world's bytes (`range_desk`'s
`a_commit_is_played_and_its_state_survives_the_world`, srp-validate's
`a_range_world_has_its_desk_before_the_tdm_rule`, weapon-pickup's
`a_desk_build_round_trips_in_slot_7_only`). Nothing of it was run in a game; no `tools/check` row,
Unicorn check or Ruffle harness was run (section 6 says what the release's checks lack).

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
- **A relay of the local place** (PROVEN, read 2026-12-19): the game's own inputs and relays go
  through one `change_input<profile_input>` 0x1FB730 (select_profile passes from_network 0, the 0xF3
  handler 1; the reader 0x318540 gives {value, time, place}): a relay is deduped by time in the place's
  network list (core+10330h+place x 190h), refused at or before the last resync, moved when past the
  horizon, inserted in time order into the place's list (core+89D8h+place x 480h), its sent and
  changed bits set and the rollback point lowered (insert_impl 0x2D1100); the one test of the local
  place (core+18FDCh, 0x1FBFD3) chooses only between two values at one time. apply_profile_input
  0x321790 plays it as another place's; a relay is never sent again as an own 0xDE (the sender
  0x27EB90 sends a place whose sent and changed bits differ; a relay sets both).
- **Two hazards of commits ahead** (read, not run): (1) the game appends its own profile input at the
  list's tail whatever its time (0x1FBE10): one made while a desk value of its place lies ahead lands
  after it, is never snapped to the grid nor sent (snap_input 0x2D4F80, the sender skips off-grid
  nodes 0x27EC59), and that game differs (a kit pick, Dead Man's Switch). Fix (built, by patch 180,
  read 2026-12-19): patch 180's `busy` (`vostok/technical_dead_man.rs`) is true while the newest
  node of the local place's profile-input list (core+89D8h+place x 480h, the list the 0xF3 relays
  are inserted into in time order) is in the wire tick of the input about to be queued or later; a
  desk value ahead of the game's time is that newest node, so `select_profile`'s hook holds a kit
  pick (`Action::Hold`) and the frame's end queues it, and Dead Man's Switch, only once the game's
  time has passed the last desk value's wire tick (about 1.2 s after a new build's `NEW`). Held:
  the hud's kit picks and the switch, every profile input this game queues
  (`technical.select_profile`); nothing else. At the range a kit pick changes nothing (the
  profile's other kits are not loaded, 0x3217CC). (2) Two values
  of one place at one tick: the games keep the first that comes, the picker's own keeps the relay's.
  Fix (built): the server puts no desk value on a tick of the place's own profile input it relayed.
  An own input in flight when the server picks the ticks can still meet one (accepted).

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
- PROVEN (read, 2026-12-19): the inventory cook (translate_query 0x2C7250, append_item_query 0x2C6F90,
  on_subresources_loaded 0x2C75B0) reads only its recipe's profile: the slot word
  `[profile+98h+(kit x 1C1h+slot) x 4]`, the record `profile+1568h+word x B4h`, tested only against
  FFFFh, the count (+1564h) never read, no bound of 69, nothing of the match; of a record only its dict
  id (+4), modifications (+14h) and upgrades (+60h) (so the condition and the stack's count written
  have no effect: a stack's count is the slot's allowance, its low byte, 0x2C7080). What it makes keeps
  no index nor pointer of the copy (the weapon request 0x2C73A9; the completion's slots, +184h, +25Ch).
  Every reader of a profile's item records (104 sites in 37 functions) takes its index from that
  profile's own kit words: the statistics' on_fire 0x2D7850 and hit and kill events 0x2D9FCD,
  0x2DA215 read the real record of slot 7, the own gun's id (the kill's dict id is the item's own,
  0x2DA3F7); weapon::initialize reads the kit's modifiers only; unload_to_profile 0x2FD314 writes
  slot 7's gun's wear into the real record (patch 85 has the own gun back first); the crate's,
  the HUD's (0x23B820, 0x23A200) and the world's (inventory_item::serialize 0x2FFDF0: amount,
  place, kit, slot) never use an index; serialize_dynamic 0x2F7CC0 loops the real count.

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

### 2.9 The menus (read in the exe, built; not played)

The owner's "through already existing menus": the lobby movie's weapon lists (inventory, shop) and
the workshop's sandbox (`shooting-range-menu.md`), shown over the running match. What the exe has for
it (read in the exe, 2026-12-19):

- **Kept, not running** (PROVEN). The lobby menu and its movie (lobby menu +690h, the cursor movie
  +68Ch) are made once and released only at exit (`lobby_menu::clear_resources` 0x21D080); a match
  hides the lobby scene but keeps the movie in the lobby's render scene. The movie is advanced only by
  `lobby_menu::update_ui` 0x220A00 (GFx Advance, vtable +5Ch, at most every 16 ms), from
  `lobby_menu::tick` 0x21D5E0, which `game::tick` calls for the active scene alone (0x1ECBC1..
  0x1ECBE1); in a match the active scene is the game world (`switch_to_game_world` 0x1ED170). So the
  movie neither advances nor draws during a match, and showing it loads nothing new.
- **Drawn over the match** (PROVEN, the mechanism): movies are listed per render scene
  (`base_game_scene::show_movie` 0x23DC00 / `hide_movie` 0x23DC70, scene +1DD30h) and presented in
  order (`render_flash_ui` 0x13CED0); the viewport is the output's (0x2AF400), nothing of the movie is
  bound to the lobby's 3D scene. The game's own menu (`game_options`, game +57F4h) is shown over any
  scene this way: `activate` 0x200F50 shows its movies into the scene and adds an input handler of
  priority 5 (0x2080C0), `game::tick` advances it (0x1ECBFA), `deactivate` 0x201040 takes both away.
  The desk does the same with the lobby movie: shown into the game world's scene, advanced each frame
  as `update_ui` does, taken out before the game world deactivates (0x1F9520) or the match ends.
- **Input** (PROVEN): the lobby's own handler (lobby +ECh) is removed while the lobby is hidden and its
  paths require the lobby state (0 or 4), so the desk has a handler of its own, before the game
  world's (7) and the player's (10), as `game_options`' is: moves, clicks and the wheel to the lobby
  movie through the generic calls (0x2AF540, 0x2AF610), keys through `process_keyboard` 0x1FDD70 and
  0x2AF680/0x2AF700, every key and move consumed while the desk is open (the player stands); the
  cursor by `game_world_ui::show_cursor` 0x23A930. Esc goes to the movie's `has_active_window` /
  `close_active_window` (`esc.md`) and closes the desk when nothing is open.
- **Data** (LIKELY): the account's profile, inventory and the shop's lists are kept by the lobby link,
  whose dispatch runs whatever scene is active (0x274B92, 0x274DA3); the lobby link is up during a
  range match (`shooting-range.md` section 6, "The mark").
- **What cannot run in a match**:
  - the sandbox's 3D workbench (patch 418, `srp_range_preview`): it shows the build on the lobby
    character in the lobby scene, which is neither drawn nor ticked in a match. In desk mode the
    sandbox does not call it; the numbers and slots are the same in 2D (`shooting-range-menu.md`: "the
    sandbox is the same in 2D");
  - the Go: `RangeLaunch.start` asks the lobby for a range match (`find_players`). In desk mode the
    sandbox's Go is `srp_desk_pick(<the long form>)`, which the exe turns into the request (2.4).
- **The movie's side**: a desk mode (`survarium.range.DeskMode`, its own class): while it is on, the
  stage shows only the weapons list (the inventory's weapons and the shop's, with their right-click
  "Change weapon" entry) and the workshop's sandbox over a dim; the rest of the lobby's layout (top
  bar, chat, panels) is not on it. Opened by the exe with `root.srp_desk_open(<the build in hand, as
  the long form>)`, which opens the sandbox on that build (the coordinator's rule: opening again
  starts from the build in hand); closed by the sandbox's Close, Esc, a pick, the player's death
  (`root.srp_desk_close()`). The sandbox's rules (`RangeSandbox`, the fits, the round picker) are the
  same classes; nothing of them is copied.
- **Owned guns** (mine): the lists show the account's guns too; at the desk an owned gun is a shop
  build of its dict id (the local host has only the setup's profile): its camouflage, decals and rolls
  are not carried. A gun the shop does not offer is refused by the server (2.4), and the movie greys
  it at the desk (the shop's price list is the movie's).
- **The workbench preview: a stated limit.** The sandbox at the desk shows no 3D build: patch 418
  draws it on the lobby character in the lobby scene, which a match neither draws nor ticks
  (`camera_director::apply` runs from the lobby's tick, 0x21D64F). Its numbers, slots and round are
  the sandbox's own, the same in 2D.

#### As built (2026-12-19)

- **One owner** (`range_desk_menu.rs`, `Menu`, one `step`): Use at the desk (`Asked`, with the
  place's chosen build) -> the frame's end shows the menus (`Open`) -> closed (`Closing`) -> the
  frame's end hides them (`Closed`). Shown and hidden only at `game.frame_end` (after the frame's
  input dispatch, world and network ticks, before the draw) and, at once, at `game_world.deactivate`
  (order 0, before the game takes its own handler and menu away: the match's end, the game leaving
  it, a disconnect). The frame's end hides them too when the desk may not stay up: the match's scene
  not active, the local player dead, the hud's cursor shown (kits, Tab) or the main menu shown, or
  no range match (`DeskScene::stays`). Closed by Esc or the main menu's key with no window of the
  movie open, by Use (unless a text box has the keys), by the movie (its inventory window closed:
  `srp_desk_close`), and by the server's commit of the pick (a `CHOOSE` or a listing of the place,
  2.5). A refusal (`REFUSED` of the place) is told at the next frame's end
  (`root.srp_desk_refused`); the sandbox stays. A second Go while one waits is refused (logged).
  The menus' close leaves Use's press the desk's (`range_desk::menu_closed`), so Use held as they
  close opens nothing.
- **The handler** (`vostok/desk_menu.rs`): one static object shaped as game_options
  (`survarium::desk_handler`: +0Ch the lobby movie's holder, +10h its cursor's, +30h the game world,
  +34h the game, +3Ch 48h), its vtable a copy of game_options' 0x9FD450
  (`[[vtable]] handler`, `range_desk_menu.toml`) with slot 0 (keys) and slot 4 (priority 6) ours.
  Its buttons and moves are game_options' own functions (0x2016D0, 0x2017A0: the button and the
  pointer with the wheel to the movies, every one taken), so no call of 0x2AF610 or 0x2AF540 is
  ours. Keys: the movie is asked `root.has_active_window` at every key, as the lobby's own handler
  does (0x26CB80; the movie's one-press rule, `esc.md`); Esc down (or the `options` key, kinds 2)
  then `root.close_active_window`, or the desk's close when nothing is open; Use down (the `use`
  action, kinds 4) the desk's close unless `root.is_typing`; every other key, and the release and
  hold of those, goes through game_options' own on_keyboard_action (0x2015E0: process_keyboard into
  the lobby movie). Every key is taken: the player stands, the match goes on.
- **Shown** as game_options::activate shows its two: the lobby movie's view's draw order (+18h)
  set to 20 (over the hud's 10, under the cursors' 100) and back at the hide; `show_movie` of both
  holders in the game world's scene; the handler added to the input world (`[game+5358h]`,
  0x3B7D60). Advanced each frame by game_options' tick (0x201080) on our object, with the frame's ms
  (game::tick's EDI, the site's new `dt` hold). Hidden: the handler removed (0x3B7E70), the order
  back, `hide_movie` of both. The state type allows one show and one hide each (the scene's remove
  erases what it finds; a second walks off the list, exe+0x14EE8D).
- **The other patches**: patch 271 (raw mouse) counts the desk as a cursor (`MatchView::desk`:
  confined to the window, not pinned at its middle), also for `input_timeline`'s looking. Patches 31,
  46 and 113 are unchanged: their paths act only while the hud's kits or cursor or the main menu
  are shown, and the desk's menus are never up then (they do not open, and close at the next
  frame's end, when one of those comes).
- **The movie's calls** (`lobby.callback`, order -1, before patch 418's 0): `srp_desk_pick(8
  numbers)` (the request, 2.4, through `range_desk::ask`) and `srp_desk_close`; while the menus are
  asked or up, every other call but `set_mouse_cursor`, `sound_play`, `handle_drag_start`,
  `handle_drag_end` and `request_players_range` is swallowed and logged (`range desk: the movie's
  <call> swallowed`), patch 418's `srp_range_preview` too: an allowlist, so a call not foreseen
  reaches neither the account nor the lobby's character. The movie offers none of them in its desk
  mode; the exe's swallow is the second door.
- **The movie's desk mode** (`survarium.range.DeskMode`, `LobbyMenu.srp_desk_open`,
  `srp_desk_close`, `srp_desk_refused`): `root.srp_desk_open(gun, scope, muzzle, grip, second sight,
  side, parts mask, round)` with the place's chosen build, or all 0 for the kit's own gun (the exe
  reads no module of the own gun: the movie opens on its lists then). It hides every child of the
  root but the inventory window, the workshop window and the stage layer (menus, cards, tooltips),
  remembered and shown again at its end, over a dim of 60 % black; opens the inventory window
  afresh on its weapons (`focusCategory(WEAPONS)`, inventory and shop tabs) and, for a build, the
  sandbox on it (`UpgradeWindow.openSandbox(weapon, start)`: the modules in their slots, the side,
  the round; the parts put in as a double click puts them). The inventory's menu on a weapon offers
  only "Change weapon" (`st_srp_desk_choose`: its sandbox). The sandbox's Go reads "Take this
  weapon" (`st_srp_desk_take`) and calls `srp_desk_pick` (`RangeSandbox.deskBuild`); its Close goes
  back to the list. Closing the inventory window (Esc on it, its X) ends the desk mode and tells the
  exe. `RangeSandbox.refuses` refuses while the desk is on, the character panel and the item card
  (its Buy and Sell) are not shown, and `srp_range_preview` is not called.
- **The workbench preview: a stated limit.** No 3D build in a match (the lobby scene is neither
  drawn nor ticked): the sandbox's slots, numbers and round are shown in 2D over the dimmed match,
  where the lobby shows its workbench; no preview hint, no empty frame is drawn there.

#### How the exe shows the menus (read in the exe, 2026-12-19)

- **Its input handler** (PROVEN): an input handler is a `thiscall` object whose vtable has +00
  `on_keyboard_action(input world, DIK key, kind)` (`ret 0Ch`; kind 1 down, 2 up, 3 held each frame),
  +04 gamepad, +08 `on_mouse_key_action(world, 151h..158h, kind)` (kind 0 down, 1 up, 2 held), +0C
  `on_mouse_move(world, dx, dy, dz)` (`ret 10h`, dz 120 a notch), +10 `priority()` (EAX), +14/+18
  before/after (`ret 4`), +1C its deleting dtor; AL non-zero consumes the event. The input world is
  `[game+5358h]`: add vt+10h 0x3B7D60, remove vt+14h 0x3B7E70 (`thiscall`, the handler at
  `[esp+4]`, `ret 4`; both assert on a double add or a missing remove). game_options (0x1FFAF0, vtable
  0x9FD450) is its own handler, priority 5. The desk's: a copy of 0x9FD450 by the arena's vtable-copy
  mechanism (as `artefact_hunt.toml`'s), slots +00 and +10 ours, priority 6 (after the menu, chat and
  console, before the game world's 7 and the player's 10); +08 and +0C stay stock if the object is
  game_options-shaped (+0Ch the lobby movie's holder, +10h the lobby cursor's, +30h the game world,
  +34h the game, +3Ch 48h). Every key and button consumed while open (the player stands).
- **Never add or remove it inside a mouse dispatch**: the mouse loop caches the list's end
  (0x3B9DA2); a movie's `ExternalInterface` call from a click runs inside it. Open and close are made
  at the frame's end (`game.frame_end` 0x1ECC47).
- **Shown** (PROVEN): `engine_show_scene_movie` 0x23DC00 (EAX the scene, ESI the slot holding the
  holder: lobby menu +690h, its cursor +68Ch), the scene the game world (`game+18h`); hidden by
  0x23DC70 (EAX the slot, EDX the scene); no dedupe, so one state shows once. Views are drawn by
  their +18h byte (hud 10, lobby movie 10, cursors 100): the lobby movie's set to 20 while shown in the
  match and back to 10 before its hide. The hud's cursor (gw+208h) withdrawn while it is up (patch
  113's `CursorMovie`). Closed at `game_world.deactivate` 0x1F9520 too, where the game closes its menu.
- **Advanced** each frame at `game.frame_end`: `[[holder+108h]+4]` vt+5Ch (MovieImpl::Advance
  0x51F1C0, `thiscall(float s, 0, 1)`, result in ST0) for the lobby movie and its cursor, by the
  frame's dt (not `update_ui`: its first call in a match would advance by minutes, lobby+30E0h).
- **Input into it** (PROVEN, as game_options'): keys through `swf_input_translator::process_keyboard`
  0x1FDD70 (ECX the input world; game+5290h, the key, the kind, the view, `[game+5854h]`; `ret 14h`);
  buttons through 0x2AF610 (ECX the kind, XMM0 x, view, button, y: hand-written, XMM); moves through
  the game world's handler's move (it reads the cursor into gw+8Ch/+90h) then 0x2AF540 into the
  cursor movie and the lobby movie.
- **Esc** (PROVEN): the game world's key handler opens the game's menu at 0x25CDAD; the desk's
  handler, before it, takes DIK 1 down and closes the desk (`root.close_active_window` first when the
  movie has a modal up, `esc.md`).
- **Other patches that must see the desk as a menu**: patch 271 (raw mouse) keeps the pointer at the
  centre unless its `MatchView` says a cursor or the menu is up (`vostok/raw_mouse.rs`); patches 31
  and 46 treat moves as camera drags unless `game+5838h` (the menu shown, `hud_input.rs::under_menu`,
  `death_camera_026g.asm`). Both get the desk's state beside the menu's.
- **The movie's calls** (`lobby.callback` 0x28C2C0, before `lobby_menu_logic::call`): `srp_desk_pick`
  and `srp_desk_close` answered there; while the desk is up every stock call that reaches the lobby's
  character, camera or account (`start_item_upgrade`, `start_decal_edit`, `relocate_item`, buys, sales)
  is swallowed there and logged, as patch 418 swallows the workshop's while the sandbox is open; the
  movie's own `RangeSandbox.refuses` guard is the first door. Calls in: `root.srp_desk_open(<the
  build in hand: gun, scope, muzzle, grip, second sight, side, parts mask, round>)`,
  `root.srp_desk_refused()`, `root.srp_desk_close()` through `engine_movie_invoke` 0x511600, as
  `vostok/lobby_menu.rs` calls `root.srp_scene_fade` (the lobby menu `game+5390h`).
- **The movie's side**: `survarium.range.DeskMode` (its own class): while on, the root's panels but
  the inventory list (weapons only, inventory and shop) and the workshop's sandbox are hidden, and
  shown again at its end; `RangeSandbox.refuses` also refuses while it is on (no account door, a list
  item's drag, Sell or Buy does nothing); the inventory's "Go to shooting range" entry reads "Change
  weapon" and opens the sandbox; the sandbox's Go calls `srp_desk_pick` and closes; no
  `srp_range_preview`. Its timers (`LocalPlayerProfile`'s presets retry, the maintenance watch) run
  again while it advances: their `request_players_range` goes to the lobby link, which is up.
- **Risks** not measured: the lobby movie's allocations while it runs in a match (a 32-bit process;
  `memory-profile.md`'s snapshot can measure them); its timers and tweens after hours without an
  advance (they jump once, as the HUD's did after a hide, client_patch.md around line 1670).

### 2.10 The desk in the map and the prompt (built, not played)

- **Its place** (mine): the range's empty office table in front of the spawn, read from players'
  `resources.db.patch_109` (2026-12-19): `render_visuals[229]`,
  `v069d_shooting_range/props/furniture/office_table_01`, pivot (-42.701, 1.004, -0.293), a pure yaw
  (its local +z to world (1.000, 0, -0.014), toward the spawn), collision `collision_objects[361]`
  and `[362]`. Its top: centre (-42.489, 1.966, -0.296), 0.8125 m half across the range (world z),
  0.4875 m half deep (world x), 0.85 m above the floor (1.113). A player uses it from about
  (-41.35, 1.116, -0.30) facing -x: 4 m from the spawn (-37.41, 1.13, 0.44), 6 m clear of the
  artefacts' row at x = -35.4. The firing line's two other tables hold boxes (`[231]`, `[232]`); a
  graffiti decal (`client_objects[87]`) lies on this one's top.
- **The list**: `range-desk-1.json` (`scripts/range-069/make_desk.py`, its `--check` in the
  `range-edits` row; its row in `release/content.tsv`) gives the project the root key
  `srp_range_desk { position, half_sizes, rotation_y }`: the box from the floor to the top over the
  table's footprint, in the world's axes (the table's 0.8 degree turn left out), and maps the prompt's
  text into `hud_strings`. `built.py`'s rule (no `srp_*` root key) is the pack's project's, run by
  `build.sh` before any edit list; the edit lists come after it (`release/build-content`), and only the
  desk's reader takes this key. `test_built.py` builds its own projects and never sees it.
- **Its read** (`range_desk.rs`, `project.insert` / `project.removed`): a project with the key gives
  the desk's box; one with it unreadable is logged; the prompt asks it only in a range match.
- **The prompt**: artefact_carry's `on_hud` after patch 85's own targets, as a pickup's: the eye's
  2.2 m segment into the desk's box (padded 15 cm), patch 78's ray clear up to it, the player alive
  with slot 7's gun or nothing in hands; what the game's own Use takes there first (`use_scan`). The
  text `st_srp_desk_change` "Change weapon ({USE})" in every `localization/*.tsv`, mapped into
  `hud_strings` by the same edit list.
- **Use**: opens the menus (2.9) with the build in hand (`root.srp_desk_open`); the press stays the
  desk's until Use is let go (as a pickup's press), and again when the menus close.
- **Told**: a `REFUSED` value of the local place (2.5) while its pick waits shows
  `st_srp_desk_refused` over the open sandbox (a message box); the server's log has the reason.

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

## 5. As built (2026-12-19)

| part | where |
|---|---|
| the build, the desk's state, the one step, the commit's values | `crates/range-desk` |
| the desk recipe in the record (slot 7's pick and pending only) | `crates/weapon-pickup` (`Recipe::Desk`, `DeskBuild`) |
| the options' tag 13, the rules' desk, the walk's desk pick, the relation of a pick to the listed builds, report kind 9 | `crates/srp-validate` (`messages::options`, `world::Range`, `world::desk`, `desk_request`) |
| the tag written for a range map's match; the lobby's range-build rule shared (`desk_fits`, `build_records`, `usual_round`); the desk shapes; the clip count of the guns past the kits; the registry's pool | `crates/survarium` (`static_info`, `shooting_range`, `animation_registry`) |
| the request checked, the commit relayed to every game, the mirror; a client's own desk value discarded; uploads checked with the listed builds | `servers/match-server` (`game/desk.rs`, `game.rs`, `world_validation.rs`) |
| the state saved and loaded with the world, the place tick, the listing's cook and registration, the switch and the spawn, a sent world's builds before its load, the request at the next frame | the exe: `range_desk.rs`/`.toml`, `weapon_pickup.rs` (`desk_arm`, `desk_spawn`, `desk_listed`), `vostok/gun_cook.rs` (`start_desk`), `vostok/technical_dead_man.rs` (`desk_tick`), `world_check.rs` |
| the desk's place: the office table in front of the spawn, as the project's `srp_range_desk`; the prompt's text in `hud_strings` | `scripts/range-069/make_desk.py` -> `content-edit/range-desk-1.json`, its row in `release/content.tsv`, the `range-edits` check |
| the desk read at the project's insert, its prompt after the gun's, Use's press there | the exe: `range_desk.rs` (`on_project_insert`, `aims`, `on_input_end`), `artefact_carry.rs` (`Offer::Desk`), `weapon_pickup.rs` (`aims_at`) |
| the menus over the match: the state, the handler and its vtable copy, the show, advance and hide, the keys, the movie's calls and the swallow, the answers | the exe: `range_desk_menu.rs`/`.toml`, `vostok/desk_menu.rs`, `vostok/ui.rs` (`invoke_for_bool`); the rows `survarium::desk_handler`, `game_options_methods`, `game.input_world`, `lobby_menu.cursor`, `movie_view.order` (`fields_026g.tsv`), `desk_menu.*` and `game.frame_end`'s `dt` (`sites_026g.tsv`), five engine rows, the re-kit's ABI rows of 0x3B7D60, 0x3B7E70, 0x201080, 0x2080C0, 0x2015E0 |
| patch 271 told | `raw_mouse.rs`, `vostok/raw_mouse.rs` (`MatchView::desk`), `input_timeline.rs` |
| the movie's desk mode | `srp-026g/flash/lobby_menu`: `survarium/range/DeskMode.as`, `LobbyMenu.as` (`srp_desk_open`, `srp_desk_close`, `srp_desk_refused`), `UpgradeWindow.as` (`openSandbox`'s start, `sandboxGo`), `RangeSandbox.as` (`refuses`, `deskBuild`, `partSet`), `InventoryList.as` (the menu's entry, `listedByDictId`), `RangeEntry.as`, `SandboxPanel.as` |
| the texts `st_srp_desk_change`, `st_srp_desk_choose`, `st_srp_desk_take`, `st_srp_desk_refused` | every `client-patches/localization/*.tsv` |

What a release or a check may object to:

- An older exe refuses a range match's options with tag 13 (srp-validate's options check): the
  range's local host (`srp_offline.exe`) and the exe ship in one release, and the offline server too.
- `check_arms_race_026g.py` and `check_weapon_pickup_026g.py` run the refactored slot-7 paths
  (`start_slot_7`, `spawn_slot_7`, `idle_copy`); the ladder's log lines are kept. Not run here.
- `world-check` / `world-drift`: no recorded world has the desk (no range match is recorded); a
  local range match's worlds would be the first.
- The server panics on a fault of its own commit (`game/desk.rs`): it steps its mirror with the
  values it made from that mirror, so a fault there is a bug of this code.
- **The self-test's vtable rule** (`selftest_026g.py`, `check_driven`): the copy's two slots name
  `check_range_desk_menu_026g.py` and their proof labels, and the self-test wants a case of that
  script reaching them through the game's own caller (the input world's dispatch, add_handler's
  priority). The script is not written: the release's self-test fails on it until it is.
- `game.frame_end` gained a hold (`dt=EDI:u32`) and patch 180's hook there an explicit order (0);
  `MatchView::now` takes the desk's state (its two callers pass it).
- `check_localization_026g.py` (not run): the new key `st_srp_desk_choose` is in every file, in key
  order.

## 6. To finish (the branch's state, 2026-12-19)

1. A played local range match (section 7): the menus at the desk, a pick, a refusal, death and the
   match's end with the menus up; its worlds checked (`world-check`).
2. The release's checks: `check_range_desk_menu_026g.py` (above: the self-test's rule for the
   vtable copy), and the Unicorn checks of the pickup and Arms Race paths this refactors
   (`check_arms_race_026g.py`, `check_weapon_pickup_026g.py`), the movie's Ruffle harness for the
   desk mode.
3. Open questions for the owner: the kit's own gun opens on the lists, not on a sandbox of it (the
   exe reads no module of the own gun); the dim's 60 %; the swallow's allowlist (a call the desk
   mode needs that is swallowed shows in `srp_patches.log` as `range desk: the movie's <call>
   swallowed`).

## 7. A local test (put together from the code, not tried)

No tool builds the range's local host for a local test: `tools/test-build` and `tools/test-patch`
make the exe, the debug server and content, never `srp_offline.exe`, and `run.py` never touches the
updater. The way the code gives (W the worktree, M the main checkout, S a setup of its own, G the
owner's install's `game`):

1. A setup at revision 109: a copy of an existing `private/local-clients-*` config and its
   `server/certs`, its own ports; `$S/game/` with G's `resources.db` and `resources.db.patch_97..109`
   linked, `resources/` copied, and in `binaries/x86/` G's `bugtrap.dll d3d11.dll dxgi.dll
   skhid_torrent.dll skhid_voice.dll updater_skhid.exe` (the updater needs no rebuild: nothing of it
   changes) and `updater_skhid.url` = `http://127.0.0.1:<the setup's web port>` (plain HTTP is taken for
   127.0.0.1, `client/updater/logic/src/url.rs`).
2. The exe, the lobby movie and the texts: `cd W && tools/dev tools/test-patch S
   srp-026g/flash/lobby_menu --exe desk --revision 110` (the movie tree brings the dictionaries
   along); the accounts' `executable` `survarium_skhid.desk.exe`.
3. The desk's content: the project and `hud_strings` with `range-desk-1.json` applied
   (`content_edit.py` over the files patch_109 has), handed to `tools/test-patch` as
   `<file>=projects/v069d_shooting_range/day_4/client_project` and
   `<file>=localization/flash_movies_localizations.options`, in the same `tools/test-patch` call as
   step 2.
4. The debug server: `cd W && tools/test-build 110 S/build server`; `server.binary` `S/build/srp`,
   `SRP_GAME_DATA` the data test-patch made, `SRP_MIN_PATCH_REVISION=110` (the range's least revision is
   the data's newest patch; its log says "The shooting range: map 251, for games of patch revision 110 on").
5. The local host: `cd W && tools/dev srp-026g/servers/srp/build-offline.sh` (i686-pc-windows-msvc
   release, `srp_offline`), its output copied to `S/game/binaries/x86/srp_offline.exe`; its first start
   makes its game data (about two minutes under Wine).
6. On the owner's go: `nix shell nixpkgs#python3 -c python3 srp-026g/scripts/local-clients/run.py
   --config S/config.json start --count 1`; logs `S/runtime/server.log`, `S/game/logs/updater_skhid.*`,
   `S/game/logs/srp_offline.*`, `srp_patches.log` (`range desk:` lines).
7. What to try at the range: Use at the office table in front of the spawn ("Change weapon (E)"):
   the inventory window (weapons) over the dimmed match, the player standing; right-click a weapon,
   "Change weapon": its sandbox; put modules and parts, step the round, "Take this weapon": the
   menus close and the gun comes through the holster and draw. Use again: the sandbox on that build.
   Esc closes the top window, then the desk; Use closes it; dying or the match's end with it up
   closes it; a build the server refuses shows "This weapon cannot be given now." Nothing of the
   account changes (`srp_patches.log`: `swallowed` lines, never a buy, sale or equip).
