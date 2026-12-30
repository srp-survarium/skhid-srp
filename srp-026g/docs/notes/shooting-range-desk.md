# The shooting range's weapon desk (0.26g)

**Status, 2026-12-20.** The first local build played two desk switches. Its synchronous
inventory queries for the A-545 and AKMSU took 258 and 226 ms. The revised build separates
preparation from the simulation tick. The movie, native handler, scene calls and handoff are
covered by the checks in section 6. This is local work ahead of release.

Use at the middle table opens a list of weapons. Hover to preview a weapon, drag to turn it,
click to choose attachments and ammunition, then take it. The game returns control at frame
end. The host approves the choice before the regular holster and draw.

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
- **The menus**. The range reuses the lobby movie's weapon data and attachment workshop.
  The existing weapon list keeps its search, category strip and scroll bar.
  The general inventory tabs, account buttons, name editor and sales stay hidden.
  Trial cards show neither the price row nor the shop's lock, unlock text or seller badges.
  The list applies those rules to the weapon browser and the attachment workshop,
  including recycled tiles. The original items keep their prices and purchase conditions.
  Restoring the hidden list redraws the lobby cards before releasing the account guard.
- **Opening the desk again** (coordinator's rule): starts from the build in hand, so one module
  changed is not a gun built again.
- **The effect** (owner, mine for the details): the build replaces the gun in slot 7 through the
  game's own holster and draw (never a forced swap). Its magazine full, its reserve as many rounds of
  its round as the kit's ammo bags take (the crate's rule, as Arms Race's ladder gun gets). A change of
  only a module is a new pick: the same path as a new gun (a new copy, the holster and draw).
- A desk build stays through death and respawn until the player replaces it. Taking a dropped
  weapon into slot 7 supersedes the current desk choice. The ordinary pickup lasts until death
  and the next spawn uses the kit again. A pickup into slot 10 leaves the desk choice alone.
- Targets keep their starting equipment and can drop the gun in their hands.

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
 Take -> ready gun -----> report kind 9: the build ----> checked ----> profile-input relays of the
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
patch 142's spawn history (the end of the respawn rule's save and load; a range match is never a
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
  respawn, replaced by the next commit. An accepted pickup into slot 7 clears this choice
  at the pickup command. This leaves an incoming order intact and lets an order completed
  during the holster win. The index stays listed for a later `CHOOSE`.
- Only the range: the context knows a range match by srp's options block (tag `SRPX_RANGE`, 2.4).

### 2.3 The record: `weapon_pickup::Recipe::Desk(k)`

The 29-byte record keeps its size and versions. A desk pick's recipe byte is `0x80 | 3 << 5 | k`
(kit bits 3 with slot 10's bit: refused by every reader today), k the build's index, 0..=31. It is
slot 7's pick (the build in hands) or the pending pickup's (the switch to it under way); it never
names a drop or slot 10. `Record::death_drop` excludes only desk recipes on the range.
Ordinary weapons on a body or on the ground follow the existing pickup path. A reader resolves k
through the match's builds; a desk recipe outside a range match, or past the world's B, is refused.

### 2.4 The request, the server's check and the commit

- **The request** (the picker's game): a client report of kind 9 (`srp_validate::report`, the carrier
  every report uses, an 0xE0 chunk resent until acked). The body contains a two-byte request
  number and the 17-byte build. Take starts the order at the desk. A later game tick sends
  it once the copy is ready and the transport has room. The player can already move away.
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

Every game registers a new build's animations (2.8) in the listing tick. The requesting
client transfers its prepared copy into the pickup cache before registration. A game without
a matching copy still cooks the build at the listing (2.6).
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

- **The switch** (`desk_arm`, at `player_tick::on_tick` beside `ladder_arm`): a living player whose
  slot 7 does not hold its chosen build (its record's pick and pending pickup) and whose hands are
  settled on slot 7's gun starts the switch as `ladder_arm` does: the copy registered under the
  place's pending id, the record's pending pickup `Desk(k)`, the switch looked at now; the game's own
  switch holsters and `on_switch` installs, then `refill` fills its stack to the kit's bags in its
  round. A switch under way is let finish; the next tick starts the next.
- **The respawn** (`desk_spawn`, in a birth's order in `player_life.rs` after `ladder_spawn`): the removal let the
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

### 2.9 The menus and match preview

The match displays the lobby movie in desk mode. The game keeps the following objects alive
between the lobby and the range.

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

#### The match scene and the local copy

The lobby character and its camera have no active scene here. The movie sends the same eight
build fields as the lobby sandbox through `srp_desk_preview`. The client checks item categories,
module fits and part records before starting the game's inventory query on a private profile.
The match server still decides which builds may enter the player's hands.

- `range_desk/showcase.rs` starts the selection query at `game_world.after_move`. Opening
  the list or choosing a weapon starts preparation. Hover alone waits 140 ms. The gun
  finishes even if the player has already changed a fitting. Switching to a different
  gun during a query prepares the latest selection after the outstanding query finishes.
- `attachments/assembly.rs` resolves the body, carriers, sights and parts with the lobby's
  locator rules. For changes to one gun the preview keeps matching models and requests
  just the missing ones. The old picture stays visible while they load. A cancelled
  callback can release only its own resources. Dynamic ammunition and unsupported
  assemblies fall back to the full inventory query. An exact Take reuses that inventory.
  A layered preview still needs a single final inventory for the build's stats, clips,
  sights and animation. That query runs during play, with the picture's models held.
- `camera.apply` reads the current camera transform and projection. `srp_desk_view` supplies
  the horizontal centre in thousandths of the viewport. The match retains its own camera.
  `range_desk/placement.rs` reproduces the classic bench's viewing angle and perspective
  at that screen position. The wheel changes virtual distance. A different gun reframes
  the view while fitting a part preserves the player's zoom.
- Both views use `weapon_balance.rs`. `scripts/weapon-modules/balance.py` measures visible
  indexed triangles at LOD 0. The game has no internal mass distribution for these models.
  A uniform shell estimates each centre. The assembly combines those centres in the gun's
  frame, using the published weights where available and surface area at the gun's density
  otherwise. The bare body replaces the complete gun in this sum. The exact transformed
  boxes of the layers determine the fit. Missing measurements fall back to model bounds.
- Take hides the preview and retains the order, even while the requested gun is still loading.
  The menu owns input only until the end of that frame. Preparation, sending and the host's
  reply continue during play. Each wait has an eight-second timeout. A failure shows a HUD
  message and the desk becomes available again.
- Only a matching host choice for the local place can transfer that gun into
  `weapon_pickup::desk_prepared`. Animation registration still follows the host's list order.
  Previewing or turning a gun leaves the simulation, account and animation registry alone.
  Closing without an order releases the copy. Removing the project or deactivating the
  world also clears the order and both table models.

#### Input and lifetime

- **One owner** (`range_desk_menu.rs`, `Menu`, one `step`): Use at the desk (`Asked`, with the
  place's chosen build) -> the frame's end shows the menus (`Open`) -> closed (`Closing`) -> the
  frame's end hides them (`Closed`). Shown and hidden only at `game.frame_end` (after the frame's
  input dispatch, world and network ticks, before the draw) and, at once, at `game_world.deactivate`
  (order 0, before the game takes its own handler and menu away: the match's end, the game leaving
  it, a disconnect). The frame's end hides them too when the desk may not stay up: the match's scene
  not active, the local player dead, the hud's cursor shown (kits, Tab) or the main menu shown, or
  no range match (`DeskScene::stays`). Closed by Esc or the main menu's key with no window of the
  movie open, by Use (unless a text box has the keys), by the movie's close button
  (`srp_desk_close`) or by Take (`srp_desk_pick`).
  The menus' close leaves Use's press the desk's (`range_desk::menu_closed`), so Use held as they
  close opens nothing.
- **The handler** (`vostok/desk_menu.rs`): one static object shaped as game_options
  (`survarium::desk_handler`: +0Ch the lobby movie's holder, +10h its cursor's, +30h the game world,
  +34h the game, +3Ch 48h), its vtable a copy of game_options' 0x9FD450
  (`[[vtable]] handler`, `range_desk_menu.toml`) with slot 0 for keys, slot 3 for movement
  and slot 4 for priority 6. Buttons still use 0x2016D0. Movement first goes through the
  lobby camera's actual 0x283D30 with its own drag state. Patch 45 latches a left press
  on the model or the controls until release. The native hit test at 0x225220 checks
  both the lobby movie and the chat handler's movie (game+5398h, then +14h). The same
  handler opens chat in a match at 0x25CF18. A drag begun on the model keeps the
  cursor captured even over the list. The original handler 0x2017A0 gets movement and wheel
  for the movie when the camera releases them. `weapon_bench::Rotation` consumes the native yaw and pitch deltas in
  both views. The game supplies sensitivity and aspect correction. Closing the menu
  discards the drag. For keys the movie is asked `root.has_active_window` at every key, as the lobby's own handler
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
- The handler for `lobby.callback` (0x28C2C0, order -1) consumes the desk's own calls, including
  `srp_desk_preview`, `srp_desk_view`, `srp_desk_pick` and `srp_desk_close`. It suppresses
  unrelated lobby calls while the menu owns input.
- `LobbyMenu.srp_desk_open` passes the existing `InventoryList` and `UpgradeWindow` to
  `DeskMode`. `InventoryList.showDesk` saves the lobby layout, list contents, selection and
  search, then shows the title, close button, native weapon filters, scrollable item tiles
  and search. `deskRows` uses the lobby's sorting and search. Each kind appears once, including
  locked offers. When a copy is owned its saved fittings are the starting point. For the
  weapon chosen during this match the supplied build takes priority.
- Take is in the strip below the model and, at the desk only, over Back at the foot of the
  attachments column (`UpgradeWindow.deskTake`, placed by `sizePane`). Both send the same order.
- Hovering for 140 ms starts a preview. Clicking a gun opens the sandbox directly. Now the
  list shows compatible attachments. Clicking a slot narrows the list and clicking it again
  restores all fitting parts. Back restores the weapons and their search and scroll position.
  Take sends the build and returns control at frame end. Closing restores the lobby state.
- The list's scale is read and set with `actualScaleX`, `actualScaleY` and `setActualScale`,
  never with a component's own `scaleX`: CLIK's getter is the width over the width at
  construction, and the setter takes the width again from the bounds with every row in it, so a
  scale read and set again grows. Until this was fixed each visit to the desk after the first
  left the lobby's inventory larger (about 1.15 times in height, for the rest of the session).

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
- **Risks** not measured: the lobby movie's allocations while it runs in a match (a 32-bit process;
  `memory-profile.md`'s snapshot can measure them); its timers and tweens after hours without an
  advance (they jump once, as the HUD's did after a hide, client_patch.md around line 1670).

### 2.10 The desk in the map and the prompt

- **Its place** (mine): the range's middle office table in front of the spawn, read from players'
  `resources.db.patch_109` (2026-12-19): `render_visuals[229]`,
  `v069d_shooting_range/props/furniture/office_table_01`, pivot (-42.701, 1.004, -0.293), a pure yaw
  (its local +z to world (1.000, 0, -0.014), toward the spawn), collision `collision_objects[361]`
  and `[362]`. Its top: centre (-42.489, 1.966, -0.296), 0.8125 m half across the range (world z),
  0.4875 m half deep (world x), 0.85 m above the floor (1.113). A player uses it from about
  (-41.35, 1.116, -0.30) facing -x, 4 m from the spawn (-37.41, 1.13, 0.44). Two guns lie across
  this table. The other tables (`[231]`, `[232]` in the donor) each hold three artefacts.
- **The list**: `range-desk-1.json` (`scripts/range-069/make_desk.py`, its `--check` in the
  `range-edits` row; its row in `release/content.tsv`) gives the project the root key
  `srp_range_desk { position, half_sizes, rotation_y, display }` with the display pairs
  (AK-74M, 217) and (Remington 870, 22). The other fields define the box from the floor to the top over the
  table's footprint in world axes (the table's 0.8 degree turn left out). The edit also
  maps the prompt and refusal text into `hud_strings`. `built.py`'s rule (no `srp_*` root key) is the pack's project's, run by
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
- A failed preparation, timeout or host refusal displays `st_srp_desk_refused` once on the HUD.
  The server log gives its reason for a rejected request.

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

A copy costs about 80 KiB of the game and render arenas (see `weapon_pickup.md`). There are
two display guns and at most one selection query at a time. Replacing a preview releases the
old model. A matching accepted order hands its prepared inventory to the pickup code. The game
keeps one copy per held or previously held build, up to 32 builds in a match. A late joiner
prepares missing listed builds before its first world.

### 2.13 Other modes and older worlds

- No other match has the options tag: no desk state is written or read, a desk value does nothing,
  the request is never sent, and the server refuses it and a client's desk values in every match.
- The record's bytes of every other mode are as before: no desk recipe is ever written there, and
  every older world reads as before (the desk byte was refused before).

### 2.14 simulation_changes

The `next` entry covers the new artefact locations, cleared collisions and range pickups.
The existing world fields and record lengths are unchanged. The local range host makes no
match recording.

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

## 4. Timing and limits

A new build takes 24 relays, about 1.2 seconds at 50 ms each, plus the normal holster and draw.
A listed build takes one relay. The local game can move and fire its present gun while the host
prepares the change. Preparation may still block a deterministic tick for a missing copy on a
remote game, during rollback or when loading a world. A match can hold 32 distinct builds.

## 5. Implementation

| part | where |
|---|---|
| the build, the desk's state, the one step, the commit's values | `crates/range-desk` |
| the desk recipe in the record (slot 7's pick and pending only) | `crates/weapon-pickup` (`Recipe::Desk`, `DeskBuild`) |
| the options' tag 13, the rules' desk, the walk's desk pick, the relation of a pick to the listed builds, report kind 9 | `crates/srp-validate` (`messages::options`, `world::Range`, `world::desk`, `desk_request`) |
| the tag written for a range map's match; the lobby's range-build rule shared (`desk_fits`, `build_records`, `usual_round`); the desk shapes; the clip count of the guns past the kits; the registry's pool | `crates/survarium` (`static_info`, `shooting_range`, `animation_registry`) |
| the request checked, the commit relayed to every game, the mirror; a client's own desk value discarded; uploads checked with the listed builds | `servers/match-server` (`game/desk.rs`, `game.rs`, `world_validation.rs`) |
| the state saved and loaded with the world, the place tick, the listing's cook and registration, the switch and the spawn, a sent world's builds before its load, the request after preparation | the exe: `range_desk.rs`/`.toml`, `weapon_pickup.rs` (`desk_arm`, `desk_spawn`, `desk_prepared`, `desk_listed`), `vostok/gun_cook.rs` (`start_desk`), `range_desk/showcase.rs`, `range_desk/placement.rs`, `vostok/technical_dead_man.rs` (`desk_tick`), `world_check.rs` |
| the desk's place: the office table in front of the spawn, as the project's `srp_range_desk`; the prompt's text in `hud_strings` | `scripts/range-069/make_desk.py` -> `content-edit/range-desk-1.json`, its row in `release/content.tsv`, the `range-edits` check |
| the desk read at the project's insert, its prompt after the gun's, Use's press there | the exe: `range_desk.rs` (`on_project_insert`, `aims`, `on_input_end`), `artefact_carry.rs` (`Offer::Desk`), `weapon_pickup.rs` (`aims_at`) |
| the menus over the match: the state, the handler and its vtable copy, the show, advance and hide, the keys, the movie's calls and the swallow, the answers | the exe: `range_desk_menu.rs`/`.toml`, `vostok/desk_menu.rs`, `vostok/ui.rs` (`invoke_for_bool`); the rows `survarium::desk_handler`, `game_options_methods`, `game.input_world`, `lobby_menu.cursor`, `movie_view.order` (`fields_026g.tsv`), `desk_menu.*` and `game.frame_end`'s `dt` (`sites_026g.tsv`), five engine rows, the re-kit's ABI rows of 0x3B7D60, 0x3B7E70, 0x201080, 0x2080C0, 0x2015E0 |
| patch 271 told | `raw_mouse.rs`, `vostok/raw_mouse.rs` (`MatchView::desk`), `input_timeline.rs` |
| the movie's desk mode | `srp-026g/flash/lobby_menu`: `survarium/range/DeskMode.as`, `LobbyMenu.as` (`srp_desk_open`, `srp_desk_close`, `srp_desk_refused`), `UpgradeWindow.as` (`openSandbox`'s start, `sandboxGo`), `RangeSandbox.as` (`refuses`, `deskBuild`, `partSet`), `InventoryList.as` (`showDesk`, `deskRows`, `listedByDictId`), `RangeEntry.as`, `SandboxPanel.as` |
| the texts `st_srp_desk_change`, `st_srp_desk_choose`, `st_srp_desk_take`, `st_srp_desk_take_short`, `st_srp_desk_refused` | every `client-patches/localization/*.tsv` |

## 6. Checks and play evidence

- `tools/check range-sandbox` runs the real lobby movie in Ruffle with an owned rifle, a locked
  pistol, a locked grip and saved parts. It checks the visible scroll viewport at 1280 × 720,
  opening the equipped build, filtering, Back, Take, Close and the account boundary. It also
  checks the price, lock, icon brightness and space for the name on the rendered shop offers.
- `tools/check range-desk` runs the linked executable under Unicorn. It drives key dispatch and
  handler removal, model creation and turning, early Take, host approval over 24 ticks, failure
  and scene removal. A target's death and a pickup after an approved order exercise both the
  native switch and the following player tick. `weapon-pickup` and `range-bench` check the
  shared pickup code and the lobby preview.
- The 2026-12-20 local playtest of the first preview build logged both display guns, several
  preview changes, reuse of a prepared AK-74M and completion of the switch. Those logs cover
  the native handoff. The next local run used the lobby list and corrected tables.
  Match `0x01e63ba3` previewed guns 13, 88, 2296 and 4509 and sent its two orders
  11 ms and 6 ms after Take. Both builds completed the normal switch. Several targets
  dropped guns. Those drops were outside pickup reach in the log. The shop overlay
  correction followed this session.
- Match `0x12c91a4d` switched four times. For gun 77 preparation continued through
  2,809 ms of play after Take. This measures the time to request the gun, not frame
  latency. The next local client loaded 759 mesh measurements. Gun 2211 reused three
  models and loaded one, then reused one and loaded none. Gun 89 loaded one missing
  model and the final order went out 183 ms after Take. The shared native mouse path
  was added after that session. Its coverage is the native fixture and the lobby tests.
- The range host records no replay. The rules test parses a range world both with a chosen
  weapon and after a pickup clears the choice. Other recorded worlds exercise existing modes.

## 7. Local testing

Use `tools/test-patch` on a local setup with the lobby movie, the two ordered project edits
and the HUD strings. Supply the resulting project and localization files at their existing
resource paths. Use `--exe` for the patched client. Build the Windows host with
`tools/dev srp-026g/servers/srp/build-offline.sh` and install it in that setup's
`game/binaries/x86`. Its `prepare-range` command can prepare the mounted archives before
a run that bypasses the updater. Start through `scripts/local-clients/run.py`.

At the middle table, preview several guns quickly, change a part, take the build and move
while it loads. Check the target's dropped gun and both other tables, then leave the range
and confirm that the original lobby layout and account equipment are intact.
