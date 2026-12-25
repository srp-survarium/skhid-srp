# State the client patches keep outside the world (audit of 2026-12-05)

The game is lockstep with rollback. Every game simulates the match. After a load the engine has its
own state back from a saved world. Anything a client patch keeps on the side is not in that world,
and the patch has to make it right again itself. This covers statics, locks and cells, registries,
caches, "last" fields, tables keyed by an object's address, and game-object fields that a patch
writes and the engine does not save.

On 2026-12-04 weapon_pickup got this wrong and took down a whole Arms Race match. It kept only the
latest pick of a gun copy. After a rollback it fell back to "the first idle copy of that gun", and
the restored animation tree did not hold that copy. #3230 and the note in `arms-race.md` have the
details.

This note answers two questions:
- Are there other cases like that? (the audit)
- What can make them hard to write? (the design)

The audit covers origin/main 0ec73b63b (#3230 merged). It reads the Rust crate under
`client-patches/rust/patches/src`, the C and NASM arena sources, the late join's native section, and
the byte patches of `patch_026g.py`. It is code reading: nothing in this audit was run in a match.
The forced-rollback check below is the first tool that runs it.

## The engine's loads (what every piece of side state has to survive)

One function loads a world: `game_world_core::deserialize` 0x2D2770. It does so for every kind of
load (`vostok::desync::LoadKind` tells them apart by caller):

| load | caller | how often | what the engine keeps |
|---|---|---|---|
| R1, frame | `move` 0x2D357A: the newest kept world, then a partial step to the frame's time (0x2D3595) | every drawn frame | Everything the partial step did is thrown away at the next frame's load. Side state written in that step stays. Patch 281's duplicate kill-feed lines came from this. |
| R2, rollback | `move` 0x2D2FF0: the kept world before an input for a past tick, then the ticks played again | many times a second in a full match | The player's animation tree is restored from this game's own history, with raw object pointers: `capture_state` 0x395AF0 (at 0x2DB226) clones it, and `deserialize_state` 0x395B50 restores it. |
| R3, server world | 0xE8 → 0x2D0B70 → 0x2D2770 (a late join, a resync) | rare | The tree comes off the wire with no objects. Its holders are bound again (next section). |
| R4, replay key frame | 0x2D0B70 with mode 2 | at each key frame | As R3. |

Facts about the history and the rest of the lifecycle:
- **History depth.** (`max_ping_time_in_ms` + 250) / 50 + 1 items (0x2CBFDC), so 11 items at the
  default 250 ms, and 21 at least from patch 353 on (`resync_line_loss.md`). A rollback reaches
  about 550 ms back for a relayed input (the event horizon, which patch 353 leaves) and up to a
  second back for the server's answer on an own input. `max_ping_time_in_ms` goes up to 1000, which
  is 26 items. `-debug_hash_mismatch` keeps 128 items (6.4 s).
- **Places.** A place is never given to another player: the late join appends places.
- **Players.** A place's three kit players live as long as the place.
- **Match end.** The world core and players are destroyed. The next match can get the same
  addresses.

### Binding the animation tree's objects (PROVEN in the exe, LIKELY in one step)

The engine draws and ticks the gun in the hands through the player's animation tree. The tree's
object holders (holder+80h, and the nodes' +30h) point at objects.

`set_object_transform` 0x39F690 and `get_object_transform` find the holder with
`find_object_holder` 0x392530. When the object is not there, they write or read 64 bytes at the END
of the list (0x39F6D9). That out-of-bounds write is what crashed every game on 12-04.

**R3 and R4.** A server world's tree carries no object at all:
1. The decoder (0x3A99C0, through `deserialize_compressed_state` 0x395D00) fills each holder with
   +80h = 0 and +84h = a link byte (0x3A8D60, 0x3A8D79).
2. `base_player::deserialize` 0x2DB490 then calls `animation_player::resolve_links` 0x395690 at
   0x2DB882. It runs when the fifth argument is set (the test at 0x2DB866).
3. `resolve_links` binds each holder through the resolver that `base_player::set_resolvers`
   0x2D7DB0 installed (`animated_object_resolver` 0x2D7D90). Link 0 is the player. Any other link is
   player+128h, the held object, which the load has just set from the world's registry id
   (0x2DB626, the core's +18B4Ch table).
4. So after R3 the hands' holder is whatever the registry id names now, and it is consistent by
   construction.
5. That the fifth argument is set exactly on this path is LIKELY. The decoded holders would
   otherwise be null. The argument was not traced through 0x2D2770's player loop.

**R1 and R2.** These loads keep the history's clone of the tree, with the addresses it captured.
+128h is still resolved from the registry id. If that id names another object now, the holder and
+128h disagree.

**The invariant every patch that rebinds a registry id must keep:** after a load of time T, an id
names the object it named at T.

The stock game never needed a check here: its registry only grows, and a weapon object keeps its id
for the whole match. Two kinds of patch make an id name different objects over time:
- weapon_pickup's reserved ids 195 to 254: per place, Picked(7), Picked(10) and Pending.
- Arms Race's battery at 120 + place.

## The audit

The Rust crate has 294 statics, and the native sources hold a few more blocks. Most are drawing,
interface, settings, lobby or process-wide state: class g, listed at the end. The pieces a match,
a hit, a pickup, an animation, a sound, the HUD or a crash-safety invariant depend on fall into these
classes:

| class | meaning | count (about) | examples |
|---|---|---|---|
| a, derived | recomputed from the restored world after every load | 22 | the recoil table (rebuilt at each weapon constructor), observer_turn `STEPS`, Spring II reload nodes, Keeper's pool, `srp_modifiers` `TABLE` (relinked as a player is loaded), the presenter rebinding, the late join's random state and kit fields, the byte patches that recount scores |
| b, in the world | saved and loaded by the patch, parsed by srp-validate | 24 | every mode rule (Arms Race, Catch the Battery, Artifact Hunt, Freeze Tag, FFA spawns, Research), weapon_pickup's record, the turn history, lamps, the carry snapshot (**not parsed**: #3 below), the Spring movement, artefact activations and wear, the release record, tank and smoke tails, second sights |
| c, by match time | a ring by tick | 2 | exact_world `RING` (1.6 s, uploads only), weapon_pickup `Served` (2 picks, not ticks: too short, #1) |
| d, latest value | right only for the present | 19 | weapon_pickup `LADDER_WAITED` and `PLAYER_MADE`, the recoil and second-sight tables when full, `second_sights` lives across matches, the ragdoll's `WorldKey`, the phase or message state of every mode's HUD, footsteps, hit-marker rings |
| e, guessed | a fallback after a load picks another object, or a default | 7 | weapon_pickup `let_go` and `ladder_copy`, the carry snapshot's default, Research's reset, the late join's skipped object shift, the box hook, the engine's own `resolve_link` 0x2DDA80 for particle presenters |
| f, drawing only | a wrong value is a wrong picture or sound for a moment | about 70 | ragdoll `STATE`, lamps' pieces, the attachment models, aim pose, every camera, the HUD's told states |

### Ranked by harm

The order is: what can crash every game first, then what splits games, then pictures. Each entry
says the fix to make.

**1. weapon_pickup: which copy a pick names after a load (class e; c, too short).**
- **The state.** `CACHE` holds each copy's `at` and its `served` picks (weapon_pickup.rs:268). It is
  read by `let_go` (:667) and `ladder_copy` (:1373).
- **What it must give.** The copy that the restored tree's holder names. Instead it searches "the copy
  this pick had" (the last two picks since #3230). When that search misses, it falls back:
  1. an ended drop of the same recipe;
  2. any let-go copy of the recipe;
  3. any copy lying in a drop, an open drop last;
  4. in `ladder_copy`: any made copy, then any copy.
- **Effect.** Each fallback installs a copy that the tree does not hold. On the next tick the hands'
  transform is written 64 bytes past the tree's holders, as on 12-04. Every game that rolled back
  the same way crashes alike.
- **Still reachable after #3230.** Two cases:
  - a copy that went to three picks within the history (its third pick pushes out the first);
  - a copy that another place took within the reach, when that place's state is read after the
    first holder's. The copy is `Held` by the other place, so it is not idle, and the fallback takes
    another.
- **How likely.** In the owner's match of 12-04, 30 of 246 rollback reinstalls re-took their own
  copy. Rollbacks across respawns and handovers are ordinary: this is likely in any long Arms Race
  match, and possible in any match with pickups.
- **The fix** (the root-fix PR in progress):
  - an R2 load of time T takes the copy that id X named at T, from a by-tick record of the bindings
    (class c, sized to the history), or from the tree's captured holder;
  - an R3 load needs no guess (the engine rebinds from +128h);
  - a miss is an error with its facts, never another copy.
- **The same mechanism holds for the reserved pending id** (`register_pending`) **and for
  `reconcile`'s re-installs.**

**2. Arms Race's battery across a rollback over a death (class b for the state; the scene is open).**
- `take_out_dropped` takes the dropped battery's body, usable object and models out of the scene
  (vostok/arms_race.rs:209-220).
- A rollback to before the death restores the battery as carried (`set_user` 0x2DB67B).
- It is not proven that the load puts its models back into the scene, or that +2C8h agrees.
- The result could be an invisible battery in the hands, or the `m_in_scene` assert of 2026-11-22.
  That assert would hit every game alike.
- The trigger, a rollback across a battery-rung death, is common. `arms-race.md` lists it as not yet
  verified.
- **Fix:** check it with the forced-rollback run on an Arms Race recording, and make the load
  re-insert what the death took out.

**3. The carry snapshot is in the world but srp-validate does not parse it (class b, unparsed).**
- It is 32 bytes in the player tail (`player_state.rs`, carry_runtime.rs).
  srp-validate checks only its version byte (inventory.rs:1465-1472).
- The game's `Carry::restore` refuses non-canonical bytes, and artefact_carry.rs:215 then reads
  "nothing carried", silently.
- A world that differs there passes the server and patch 87. The games that load it then differ from
  the others, and `player_input::on_input` rewrites that player's actions: a desync in the loading games.
- This breaks the world rule in AGENTS.md. **Fix:** srp-validate parses the snapshot with
  `Carry::restore`, and the load refuses instead of defaulting. The details are in the private note.

**4. Artefact Sight's glows are played into the effect lists of some games only (class a, by
design): checked, harmless.**
- forest_glow.rs:250-299 plays the leg-quarter glows only in games whose local player has Artifact
  Sight, or that have no local player. So the effect lists differ between games.
- That is harmless only if those effects are serialization mode 2, which is rollback-only and not
  hashed. They are (PROVEN in the exe):
  - `OwnedEffect::play` (vostok/effect.rs:198) calls `game_effect_player` add 0x2DE090 with its
    fourth argument 2;
  - 0x2DE100 hands that argument to the node's constructor 0x2DD780, which stores it at node+2Ch
    (0x2DD7C0);
  - `game_effect_player::serialize` writes a node of +2Ch == 2 to the second writer only
    (0x2DDB83..0x2DDB99), which is never sent and never hashed.
- **Fix:** none needed. Say so at `OwnedEffect::play`: the 2 there is what keeps a per-game effect
  out of the world.

**5. Keeper's repair of other kits' slots does not touch their modifier links (class a, partial).**
- `keeper::reconcile` (vostok/keeper.rs:197-254) refills the other kits' artefact slots from the
  world at every load. It neither unlinks nor links the artefact's passive node in those kits'
  modifier lists.
- Suppose a Courier move in a partial step (R1) links a node into kit 2's lists, and the next load
  puts the artefact back into kit 1. Then kit 2's head may still name the node.
- `artefact-skills.md` notes that unlinking a node that is no longer linked empties its list's head.
  That would give wrong modifiers (a desync), or a walk of a broken list.
- Unproven either way. **Fix:** reconcile the links with the slots, or prove that
  `base_player::initialize` resets the heads.

**6. Mode rules whose deserialize returns early without reading (class b, a misread world).**
- catch_battery.rs:270 and arms_race.rs:195-197 return when the side `Lock` has no rule with this
  key. They leave the reader where it was, so the rest of the world is read from the wrong place.
- Their serialize writes nothing in the same case (catch_battery.rs:250, artefact_hunt.rs:514-521).
- It needs the rule cleared at `game_world.deactivate` while it is still saved or loaded. LIKELY
  unreachable.
- **Fix:** a panic with both keys, or the rule held by a type that cannot be absent while its world
  exists.

**7. Research's load resets a state it cannot read (class e).**
- research_arena/src/lib.rs:647-649 resets the state, and :644-646 reads without a bound.
- In a game's own R1 and R2 worlds, that splits the game from the others with no error.
- **Fix:** a panic with the reason, and a bounded read.

**8. The late join's object shift in kept worlds is skipped when it does not fit (class e).**
- `shift_saved_objects` (late_join_install_026g.c:31-41, :86-90) puts the new place's object bytes
  into every kept history item. It skips silently when there is no room or there are 0x2000 nodes or
  more.
- A rollback to a skipped item then reads every object one byte off: that game desyncs.
- Very unlikely: the largest objects section seen is 525 of 8192 bytes.
- **Fix:** grow the buffer as `world_sections` does, or fail the install before it publishes the
  slot, with a log line.

**9. A world refused for a ladder gun that is not ready is not discarded (fallback).**
- world_check.rs:121-123 refuses without `discard()`: no receipt, and the raw reader is not read to
  its end.
- Whether the dispatcher then misreads the bytes left over is unverified. **Fix:** `load.discard()`.

**10. The recoil and second-sight tables, when full (class a, then d).**
- They are keyed by weapon address, and rebuilt and cleared at each weapon's constructor and
  destructor: correct while they have room.
- When full, a weapon silently gets stock recoil (recoil.rs:37, :84, 256 slots) or one sight
  (second_sights.rs:86, 512 slots).
- What fills them includes weapon_pickup's copies, so how full they are depends on each game's
  history: games could diverge.
- LIKELY never reached. **Fix:** an error with the counts, the crash-over-skip rule.

**11. second_sights' lives are never cleared between matches (class b, kept too long).**
- `SIGHTS.lives` (second_sights.rs:77) is restored at every load, but only for current-kit players.
- A next match in the same process with the same player and core addresses, and the same spawn time
  in milliseconds, takes up the old sight state.
- Rare. **Fix:** clear it at `carry.construct`, as observer_turn does (observer_turn.rs:177).

**12. Silent defaults on loads that feed the simulation.**
- vostok/artefact_skills.rs:912: a short wear record returns without setting the state register, so
  the native code reads the tag byte as the state.
- carry_ground.rs:96, :104: a dropped artefact without its release record is saved as `0xFF`×20. It
  then lies invisible and cannot be taken (alike in every game).
- vostok/deserialize.rs: the clamps of indices and counts in world bytes (death and fire animations,
  ammunition ids, magazine, fire queue).
- crates/physics controller/step.rs `stay_somewhere`: a non-finite step end is put back to the start.
- They are deterministic for the same bytes. **Fix:** one log line per clamp, with the object, field,
  value and bound.

**13. weapon_pickup's waits in a tick (class d, a known split).**
- A pickup, spawn or load that waits for a cook gets an outcome that depends on this game's cook
  timing: `Refused::Timeout`, or `LateJoin` from `PLAYER_MADE`.
- `LADDER_WAITED` makes a game that once stalled refuse that ladder gun until it is made.
- That game then differs until a resync brings the pick. This is documented in weapon_pickup.rs:1295.

**Picture or sound only (class d or f).**

None of these can reach the simulation or a pointer the engine writes through.

- The sticky end phase of Arms Race, Catch the Battery and FFA (arms_race.rs:318-326,
  catch_battery.rs:563-571, free_for_all.rs:434-442). An end reached in a partial step and then
  undone shows the wrong end text once.
- Artifact Hunt's and Research's cues fired twice (artefact_hunt.rs:1022-1034, lib.rs:1113-1125).
- Lamps' break effect played again at every partial step and rollback across the break: the patch
  281 pattern.
- The ragdoll's `WorldKey` is the core's address, so a next match at the same address is not seen as
  new (ragdoll.rs:286, :482). A dropped gun can be left over for a frame.
- The weapon_pickup fields:
  - artefact_carry `OWNERS.death`: a late joiner's corpse can show a gun;
  - `HIDDEN` by weapon address;
  - weapon_pickup's `SEEN`, `DRAWN` and `AIMED`;
  - `DEATHS_SAID`, `REMOVALS_SAID`, `LADDER_SAID`, `SIGHTS` and `WORLD_SEEN` (log de-duplication).
- footsteps `STEPS` and contact `TOUCHES`; hit_marker_walls' rings; kill_feed_once.
- The Freeze Tag glow is attached to a player's bones until the next frame (freeze_tag.rs:323-344).
  This is safe while a player is never freed between two frames.

**Engine structures that point at things the patches move.** Each keeps the engine's own invariant,
because the patch acts at the native sites:
- the reload and footstep event channels;
- the third-person presenter, re-pointed at the current kit each tick;
- the attachment models in the scene;
- model_culling's mirror;
- lamps' replaced vtables;
- the late join's slot, players and objects, bound once a match.

The exceptions are #1 and #2, and attachments' `fresh` (vostok/attachments.rs:423-436). `fresh`
drops a weapon's models without taking them out of the scene, which is correct only if a weapon
address is never reused without passing release (0x24B190). weapon_pickup's copies depend on that.

### Every "not found, so take another" fallback

| where | what it serves | what it does now | honest behaviour |
|---|---|---|---|
| weapon_pickup.rs:682-702 `let_go` | the copy a loaded pick names | ended drop of the recipe → let-go copy → lying copy → open drop's | the copy bound at T (by tick); a miss is an error with its facts |
| weapon_pickup.rs:1382 `ladder_copy` | the ladder copy of a start or spawn | had → made → any | the same; a first start takes a made idle copy (deterministic order) |
| weapon_pickup.rs:1523, :1532-1534 `donor` | the player to cook a recipe from | the recipe's kit player → the place's player → kit 0 of the holder | a recipe names its donor; none is a refusal (already logged) |
| artefact_carry.rs:215 | the carry snapshot | nothing carried | refuse (srp-validate parses it) |
| artefact_carry.rs:57 `machine()` | a keyed player's machine | default | log a missing entry for a keyed player |
| artefact_carry.rs:152 | hands at death | "gun" | none (picture) |
| carry_ground.rs:96, :104, :111 | a dropped artefact's place | none (invisible) | log at save, with the id and world |
| vostok/artefact_skills.rs:417, :912 | reached places; wear | nobody; the tag read as the state | refuse or log |
| vostok/technical.rs:232, :363-365 | the tank's boost and use | none; 0 | log |
| vostok/medical.rs:57, :164 | the kit's skills; body pool | none; health 1.0 | log |
| vostok/srp_modifiers.rs:42 | current kit | modifier 0 | log |
| vostok/keeper.rs:147 | deaths | 0 | log |
| vostok/courier.rs:74-79 | donor or inventory | nothing moved | log |
| recoil.rs:37, :84 | a weapon's tuning | stock values when full | error with counts |
| second_sights.rs:86 | two sights | one when full | error with counts |
| weapon_stats.rs:65-90, :174 | the per-weapon block | uncounted, silent | log |
| weapon_kit.rs:8-10, :62, :77 | the kit's records | stock, silent | log |
| attachments.rs:62-66, :95-98 | a gun's fit | stock weapon | already picture; log once |
| vostok/deserialize.rs (several) | indices and counts in world bytes | clamped to 0 or capacity | log each clamp |
| crates/physics controller/step.rs `stay_somewhere` | a non-finite step | the start | log |
| free_for_all.rs:145-147 | spawn history | empty | panic (patch 87 refuses such R3 worlds already) |
| vostok/statistics.rs:526-527, battery_progress.rs:51-53, :60 | a battery's life | empty or new | panic or log |
| research lib.rs:647-649, :886 | the rule state; the config | reset; mode off | panic; refuse the match |
| artefact_hunt.rs:319, catch_battery.rs:193 | the match seed | 0 | refuse the match |
| artefact_hunt.rs:387, catch_battery.rs:399 | a death's or drop's position | skipped, silent | log |
| arms_race.rs:222 | a gun's kind | `Other` | log |
| observer_turn.rs:156, :247 | a life's turn | 0 | tell "no record in the world" (alike everywhere) from a key mismatch (log) |
| ragdoll.rs:228 | the shooter's place | `u8::MAX` sentinel | `Option<Place>` |
| ragdoll.rs:426-430 | a player's skeleton | alive, silent | log once a skeleton |
| late_join_install_026g.c:36, :89 | the kept worlds' object shift | skipped | grow, or fail the install |
| late_join_026g.asm:963 `box_hook` | a NaN box | 2 m at the origin | keep it, and log the object |
| world_check.rs:121-123 | a world whose ladder gun is not ready | refused, not discarded | `discard()` |
| engine `resolve_link` 0x2DDA80 | a presenter entry's effect | the last effect of that resource | the engine's own; patch 117 skips null ones |

Picture-side defaults (faces, lamps' caps, particle rooms, texture pool) are listed in their own
patches and are left out here.

### Class g (not match-related), one line each

- **Settings and HUD options:** hud_options, weapon_view_options, mouse_pitch, key bindings, hold_keys,
  keyboard_layout, key_remap.
- **Rendering and caches:** texture pool and streaming, shadows, sun, god rays, forward effects,
  material, parallax, probes, AO, TAA, geometry, pool upload, scaleform, composition, bake caches and
  GPU bakes (keyed by path or reference-counted).
- **Interface:** room acoustics, voice, music, faces, collision_view, v021d_render, console, text
  input, language, map names, game volume.
- **Lobby:** lobby scene and seeding, profile_kit, item_roll, switch_form, the lobby's asm.
- **Reports and logs:** module, system, memory, input, file check, memory profiler, run logs,
  the game's log (`vostok/engine_log.rs`), quiet_log, ban_time, sign-in cipher.
- **The late join's process state:** `lj_state`, its contexts and `.srpd` cells.
- **Local input shaping:** the input is relayed and authoritative, so nothing is restored: quick
  keys, tank autostart, Dead Man, Return to Sender, shell_reload_aim, corpse_shot_dark's notice.

## The design

### Why the class keeps coming back

Every patch that keeps state chooses on its own, by hand, how that state survives the four loads.
The framework gives it `GameCell`, `Lock` and `YieldingLock`, which are storage with no lifecycle. A
static with a "last" field compiles, passes its unit tests, and works in a replay (which rolls back
almost never) and in a local match (few late inputs). It fails only under live rollback timing.

The fallbacks are the same habit: "not found" is answered with "take another", so the bug shows up
as a different object rather than as an error. The engine's own registry never needed a check
because it only grows. Patches that rebind ids give up that property without saying so.

### What exists today that is close

- `vostok::desync::LoadKind`: it already tells R1, R2, R3 and the history loads apart by caller.
- `sync.world_load` (0x2D2770's entry) and `keeper.world_loaded` (its end), a lohook chain that
  several patches share. Nothing makes a patch use them.
- **The per-player record pattern.** Several patches save a player-tail record and restore it in
  `player_state.rs`, keyed by {object, world, spawn, index}: artefact_carry `OWNERS`, observer_turn
  `LIVES`, second_sights `SIGHTS`, the Spring movement. This is class b done well, but each one is
  written by hand.
- exact_world's `RING`: a by-tick ring, the shape class c needs.
- weapon_pickup's `Served`: a by-pick history whose depth is not tied to the history's.

### The proposal: one home per class, and one owner of the loads

**One owner of the loads, and no load hooks in patches (built: patch 295, `vostok::side`).**
- One count of loads is bumped at 0x2D2770's entry, as the first handler of `sync.world_load`'s
  chain (`side::world_load_began`). It keeps two numbers:
  - every load;
  - every load that starts another timeline: anything but this game's own history
    (`LoadKind::Frame`, `LoadKind::Rollback` and `LoadKind::History`), that is a server world, a
    replay's key frame, or a caller not known. A history load (load_history_state 0x325270, from
    on_hash_mismatch's debug compare and dump_game_state) loads a kept state of this timeline
    (0x325291) and then puts the newest back (0x325300): every tick it passes is one this timeline
    already ran, so it continues the timeline.
- Each home stores the generation a value was written in, and **takes a value written before the
  latest load as gone when it is read.**
- So a patch has nothing to clear at a load, and no registration to forget: it cannot write the
  "forgot to reset at the load" bug, because a stale value is never returned.
- Pushing a reset to every state from one hook would need a table of every state, which a patch could
  still leave out. A check at the read cannot be left out.

**The homes:**

1. **`side::PlayerRecords<T, N>` (class b, per player; built).** One record a place
   (`Slot::Place`) or a place's kit (`Slot::Kit`), by `Key` (object, world, life, index).
   - `loaded(key, Option<T>)` is called at the player's load.
   - `set(key, value)` is called at a tick.
   - `get(key)` gives only a record that the latest load gave, or that a tick wrote since.
   - `constructed(object)` drops a reused address's records.

   This is the pattern artefact_carry `OWNERS`, observer_turn `LIVES`, second_sights `SIGHTS` and the
   Spring movement each wrote by hand. Two of them clear at the load, one at construction, and
   second_sights never: #11 above is what a missed clear does.

   **Still to do:** tie its save and load to the srp-validate view of the same bytes
   (`InWorld<V: srp_validate::View>`). Then a field written into a world without a parse does not
   compile, and the load consumes exactly the view's bytes or refuses: the early returns of #6 cannot
   be written.
2. **`side::FromWorld<T>` (class a; built).** The value the patch derived from the world since the
   latest load, or none: never the last load's.
   - It is derived at the end of the load, `keeper.world_loaded` (game_world_core::deserialize
     0x2D2D5D), which every load passes: `derived` takes a `side::WorldLoaded`, made only at that
     site (a patch's own lohook on it), so it cannot be filled elsewhere.
   - Every load drops it, a frame's too (move loads the newest state again before each frame's
     step, 0x2D357A). Derived at the first tick after a load instead, it would be none during each
     frame's partial step and in drawing code.
3. **`side::ByTick<T, N>` (class c; built).** A ring keyed by `Tick`.
   - `record(tick, value)` is called at a tick's save. Running a tick again replaces it and every
     later one, which the replay writes anew.
   - At a load of T, `at(T)` gives T's value. A tick older than the oldest held, or a tick of another
     timeline (after a server world), is `Missing { tick, held }`: an error with its facts, never a
     neighbour's value.
   - `N` must cover the history: 21 items (patch 353), 26 with the largest `max_ping_time_in_ms`.
     `-debug_hash_mismatch`'s 128 items need a bigger `N`, or a refusal.

   This is the home for weapon_pickup's binding of reserved ids to copies.
4. **`Present<T>` (classes d and f; proposed)**, for drawing, sound and interface. It is a check, not
   a type: such state is reached only from hooks whose site is a draw, HUD or after-move site, read
   from the TOML.

**A check for plain statics (proposed).**
- `hooks_026g.py check_layers` already refuses an address literal in a patch.
- It would also refuse any `static` in `patches/src` whose type is not one of these homes, unless it
  carries `// side: process`, `// side: input` or `// side: drawing` and a reason.
- Today's statics would be marked once, from the list in this note. Every new one is then a decision
  someone writes down, and a plain `GameCell` holding match state fails the build.

**The converted example (built).** artefact_skills' Spring movement samples (`MOVEMENTS`) become a
`PlayerRecords<SharedSpringMovement, 20>` with `Slot::Place`:
- its own `sync.world_load` hook (`on_world_load`) and the vostok reader behind it are gone;
- its three hand-written look-ups are now `get`, `set` and `loaded`.

What it computes is the same:
- before, the load cleared this world's samples, and the players' loads put back what the world
  holds;
- now, every earlier sample is unseen after a load until the player's load gives it again.

The one difference: a load of another world (there is never more than one in a game) also hides a
sample of the first.
### No guesses

A lookup that misses after a load is an error with its facts: what was asked, at which load kind
and time, and what the state held. This is the crash-over-silent-skip rule. The owner's limit on
that rule still holds: when the engine's own bookkeeping disagrees and no one did anything wrong, a
guard skips the broken step and logs a line instead of ending a player's match.

So the honest behaviour is:
- for weapon_pickup's fallbacks: the bound copy, or an error;
- for silent defaults in world reads: a logged refusal;
- for "table full": an error with its counts.

### Keys that survive a load

| use this | not this |
|---|---|
| a registry id (0..254, the core's +18B4Ch table) | an object's address |
| (place, kit, life), where life = spawn time +328h | |
| a `MatchId` | the core's address (`WorldKey`) |

Most per-player records already key by (place, kit, spawn). The exceptions are weapon_pickup's
`PlayerId` in its `Taken`, `History` and `DropOf`, and the ragdoll's and weapon_pickup's
`WorldKey`.

An id the patch rebinds must be bound by tick (`ByTick<[Option<CookId>; 3]>` per place for
weapon_pickup). Then an R2 load of T gets exactly the binding the restored tree holds.

### An invariant check after every load (diagnostic, `SKHID_SIDE_CHECK=on`)

At `keeper.world_loaded` and after each tick, for every place's current player:
- player+128h (hands) and +12Ch (pending) are object holders of its tree. This is the check that
  `find_object_holder` silently fails.
- each reserved id 195 to 254 and 120 + place resolves to an object whose holder place is that
  place.
- every `At::Held { picker, slot }` copy is the object in that picker's slot, and no copy is in two
  places.
- a carried battery is in the scene.

A failure stops the game with the place, the load kind, the times, both objects and the side state's
view. It is off by default, and off it costs one test of a cell.

### The forced-rollback check (built: patch 292, `SKHID_FORCED_ROLLBACK`)

A replay reads its records up to `(frame time / 50 + 1) * 50` and applies each at once, at its own
time (`read_replay_to` 0x1EDEF0). So it rolls back only when a record is late, which since the
writer fix of 2026-11-10 is almost never.

Patch 292 lowers that bound each frame, at the new site `replay.read_until` 0x1EDF11, by a depth
drawn anew each frame in 50 to N ms (N ≤ 400). The records after the bound are applied a frame
later, in the past, through the live game's own path:
1. `change_input` 0x1FAB50 → `insert_impl` 0x2D1100 lowers the valid mark (0x2D12D0..0x2D1328);
2. `move` loads the kept world before it (0x2D2FF0) and plays the ticks again with their events.

Every tick is rolled back across many times, at random depths up to the horizon. The inputs are the
same as in the plain replay. So a tick's world, once all its inputs are in, must be the plain run's:
the last `-dump_hashes` line of each tick is compared with a plain run's, between the same key
frames (private/perf-sim-1204/hdiff.py does this). A difference names the first tick where side
state broke the world, and a crash names what broke an invariant.

Limits:
- Only the depth of a whole frame is forced, not each record's own.
- An R3 world is not forced.
- Inputs at or before a key frame are refused ("older than last resync"), so ticks just after a key
  frame are rolled back less deeply.
- The replay's game is a client with no local player, so the local-player paths are not exercised.

**Cost:** a replay plays in real time, so one forced run costs one plain run: a few minutes headless.

**Would it have caught 12-04?** On Arms Race recordings, yes, almost certainly. Every respawn that
re-takes its own copy is then rolled across many times a second, and #3230's case was 1 in 246 of
the owner's real reinstalls.

**First runs (2026-12-05, headless, silent, no input).** The recording is live Arms Race match
`0x648efcd0`, the one that crashed (rev84, 13 places), fetched read-only. It was converted with
rev84's converter and game data built from the install's patches up to 84.

**The runs.** Every run used the same replay with `SKHID_FORCED_ROLLBACK=400`, on the exes listed
below; each also takes the key frames a long frame missed, `replay.seek_due`. Without that, the replay
skipped key frames and played on as another match.
- The worlds were rolled back about 2.7 times a tick: 11,600 tick hashes over 4,485 ticks, against
  1.0 a tick plain.
- No `input is moved` line: no input was pushed past the horizon.
- The 12-04 sequence was reproduced exactly, over and over: place 11's pick at 176650, its removal at
  190750, its spawn at 190800 taking the same copy back, then rollbacks to 190500, 190550, 190700 and
  190750 that name the old pick.

| exe | result |
|---|---|
| tag 026g-rev84 (before #3230) | no crash. Its `let_go` reached the fallback, since the copy's `last` named the new pick, and the first idle copy of the gun happened to be the right one in this game's order of copies. In the owner's game, place 5's copy came first. The crash depends on the order the copies were cooked in, which differs from game to game. |
| main 0ec73b63b (#3230) | clean; the copy that had the pick is taken back |
| #3239 (`fix/animation-tree-rebind`) | clean. Its rebinding of the tree to another copy ran 35 times, all at key-frame loads (server-type worlds), none at a rollback. |

**Rollback is exact; the first finding was the harness (runs of 2026-12-05, 04:00 to 06:20).**

*The artefact.* With key frames, a forced run differed from a plain one within 50 ms to 7.5 s of nearly
every key frame. The measurements behind this:
- **Without key frames** (`--keep-key-frames 50`), a plain run and a forced run agreed until the
  first input of the match (21,100 ms), then differed.
- **The diff at 21,150 ms** (`SKHID_WORLD_DUMP` and srp-world-diff): place 0's `head.look_pitch` was
  0.015472 in the plain run and 0.004921 in the forced one. That is the sum of the inputs at 21,100
  and 21,150 against the input at 21,100 alone. So the forced run had moved the input of 21,150 into
  the next tick.
- **The cause is the replay's own loop.** read_replay_to moves the world to the time of the record
  it read last (game_world_core::move 0x2D2E40 at 0x1EDF6A) before it reads the next. With the
  records held back, that move takes the world back in time, and the inputs are applied to a
  rewound world. No match ever does this.

*The fix to the harness.* Patch 292 skips that move whenever the switch is on (`replay.move_to_cursor`
0x1EDF57). A record is then applied at its own time, with the world wherever the frame left it, as a
game takes a relayed input. With that fix:
- **Exact over the whole match.** Four runs agree on every one of the match's 4,660 ticks, from
  50 ms to 233,150 ms: two plain runs, one forced run with a fixed depth of 200 ms, and one forced
  run with random depths of 50 to 400 ms. The plain and the forced runs were rolled back 1.0 and
  about 2.7 times a tick respectively, with no input moved or skipped. **A rollback within the
  history computes the same world as the same input applied on time.**
- **The same schedule run twice.** Two runs with the same fixed 200 ms schedule also agree, except
  where one of them hit what is described next.

*What remains: whether a tick is split at a precise input, which depends on frame timing.* Five of
eleven runs left the shared timeline once each: forced runs at 87,500, 106,950 and 140,850 ms
(3 of 6), and plain runs at 67,600 and 163,150 ms (2 of 5). So this happens without forced rollback
too.

At both departures dumped (106,950 forced and 67,600 plain), the worlds differ in the same way.
- **The shared timeline splits every place's tick** at a precise (off-grid) input's time:
  `stamina.last_spending_time_ms` 106938 and 67580, the times of place 8's and place 11's precise
  inputs.
- **The run that leaves does not split it** (106900, 67550).
- **The fields that differ follow from that split**, alike in both runs:
  - the recoil's `last_shot`;
  - the breath's `phase_time`;
  - the controller's `last_pos`;
  - `rest.linear_horizontal_speed`;
  - another place's `head.look_pitch`.
- **Over two parts of a tick these give other floats.** That holds for the x87 stamina spend (the
  2026-11-25 desyncs, `sync-log.md`) and for patch 274's recoil tick alike.
- **The forced departures came right after a long frame**, 0.72 to 0.83 s (`large move(0.833):
  106.900 => 107.733`). The plain ones logged none.

Two games of a match can therefore compute one tick differently when one of them takes a precise
input on a frame timing the other does not. The cause is the engine's step and input path, not a
patch's state.

What a fix needs, still to establish:
- Read the path in game_world_core::move 0x2D2E40 and process_events 0x2D2180 that splits the
  world's step at an input's time, or leaves it whole.
- Make that choice depend on the world alone.
- A test: force a stall in the harness and check that the split no longer depends on it.

*Against live.* Of the first differences tonight's live captures name with a field, 36 are
`head.look_pitch`, 9 `head.rotation_y`, 2 `head.input_rotation` and 1 `stamina.value`; 10 more are in
game objects and 5 in bullets.
- **The look angles** are the signature of an input applied in a different tick in two games, as the
  harness artefact produced. In live this fits the cause `resync-analysis-2026-12-02` gives: relays
  past a game's horizon (downlink loss or a stall) are re-stamped to a tick of its own.
- **The stamina** is the split-tick signature found here.
- So the patches' side state is not what splits these matches. Late relays, and the split-tick choice that
  stalls make more likely (`hitches-before-resyncs`), are.

Rig: `/mnt/hdd/side-state/rig`: the chains `chain3.sh` to `chain12.sh`, `tmat.py` (the first differing tick between runs), `surdump.py` (a `.sur` body's records). The recording, its `.sur` with and without key frames, and the game data are in `/mnt/hdd/side-state/rec`.

## What to convert, ranked

1. **weapon_pickup's bindings of reserved ids to copies** → `ByTick`, keyed by id. Its `RECORDS` →
   `PlayerRecords` (it already is in all but the type), and `PlayerId` and `WorldKey` keys → (place, kit,
   life) and `MatchId`. The root-fix PR in progress does the binding.
2. **Arms Race's battery** at 120 + place, and its scene state → `FromWorld`, with the scene restored
   at each load.
3. **artefact_carry's snapshot and `OWNERS`** → `PlayerRecords`, with srp-validate's parse of the snapshot (the `InWorld` step).
4. **Mode rules' side `Lock`s** (`RACE`, `CATCH`, `HUNT`, Research's rule) → `InWorld`, owned so they
   cannot be absent while their world exists.
5. **keeper's other-kit slots** → `FromWorld`, with their modifier links.
6. **second_sights' lives and observer_turn's lives** → `PlayerRecords` (second_sights then needs no clear of its own). The recoil
   and second-sight tables → `FromWorld` with an error on overflow.
7. **The late join's object shift** → grow or fail.
8. **Picture state** (mode phases, cues, lamp effects, ragdoll `WorldKey`) → `Present`, with a
   `MatchId`.
9. Everything else: mark it `// side: <kind>` once.

Private details (sequences that would be recipes against a live match) are in
`private/notes/side-state-private.md`.
