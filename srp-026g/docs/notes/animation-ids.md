# Animation ids the registry does not have (the rev47 crash at 0x1F18C8)

What is known of the crash, and the diagnostic (patch 95) that names the missing clip the next
time it happens. The cause (2026-11-05, "The cause" below): a picked-up gun's copy that is not
the recipe's gun, the bug `fix/pickup-state-length` (#1246) fixes; no separate registry bug.

## The crash

- Every report: `player::mt_draw` 0x2476AD -> the held item's `compute_bones_matrices`
  (weapon_core 0x2E2F50, through the item's vtable +44h from 0x2DA6F7) -> 0x2FF643 ->
  `n_ary_tree::compute_bones_matrices` 0x39F77F -> the bone_matrices_computer constructor
  0x3B19A5 -> 0x395D70 -> 0x1F5520 -> 0x1F5650 -> 0x1F18B0, which reads
  `[registry+E044h][id]` with id 0FFFFh. The id is an animation interval's (+8 of a 20-byte
  interval, the player's animation tree): the held weapon is drawn from the player's tree.
- The game log has `animation <ERROR> value[0x0000ffff] - bits[10]` (n_ary_tree_serializer's
  bit writer 0x396180) for some seconds before: the tree held the 0FFFFh and was saved into
  the hashed world (a desync on top of the crash).

## The registry

- One global object, 0x2247D00 (game code writes the address as a constant: 0x2D7E6E,
  0x2D7F2F, 0x1F2680, 0x2DA6D4). A map at +E030h keyed by a pair of resource pointers, each
  entry `{first, second, id: u16}` with its tree node after it; the ids' vector at +E044h /
  +E048h; +10050h set once the entries are numbered.
- `animations_registry::register_animation` 0x2EF130 (registry, &first, &second) inserts a
  pair. Its callers are the animation registrators (the weapon states' 0x24B700..0x24B946,
  0x30D616.., 0x30F2C6.., 0x30FC06.., 0x3300BC, 0x3388DC/0x338911 for the weapon's user
  animations, 0x338ED6, 0x339176, 0x2ADDBD), reached from two places of the world's load:
  `player::register_animations` 0x2D8100, the player's inventory slots 7 and 10 (inventory
  +128h, +134h; vtable +20h of each, `weapon_core::register_animations` 0x2DF720 for a gun),
  and each match rule's vtable +28h (0x2CBE19; the batteries' rule 0x313FD0 registers each
  battery item through its vtable +20h).
- 0x2D8100 runs at the world's load for every kit player of every place (0x2CBF9B), then
  `actualize` 0x2EF280 (0x2CBFD7) sorts the vector (0x2EF490, then 0x2EF530) and numbers
  it, once (+10050h). A late join's install registers the newcomer's kit players and appends
  them without renumbering (`lj_native_animations`, late_join_install_026g.c).
- `~game_world` 0x1F7100 empties it (vector end = begin, the map cleared by 0x2EF590, +10050h
  0). Nothing else removes an entry.
- The lookup 0x2D6590 (EAX the pair, the registry pushed, ret 4; only caller
  `base_player::animation_id_resolver` 0x2D7B90 at 0x2D7C26, a boost function the player's
  animation player holds at +E000h) returns the entry's id, or 0FFFFh for a pair not in the
  map. Nothing checks it.
- A resource's name: `resource_base::m_name_registry_entry` at +B0h, the entry's name at +8
  (0.10b `name_registry_entry { class_id, associated, name, ... }`).

## Pairs (read in the exe, 2026-12-13)

- A gun's clip set (`user_animations`, `[weapon+278h]+48h`) is two blocks of handles: the
  first-person (`_hud`) block at +108h and the body block at +598h, the same 290 slots (stand,
  aimed_stand, crouch, aimed_crouch 54 each, sprint 6, jump 60, stand_hit 8), then the death list;
  the `_hud` block is loaded first (0x2CF11A..0x2CF293).
- A pair is made in two places with one convention (EAX the first handle, the stack argument the
  second, ESI the pair): `animations_pair` 0x296F60 (the states' getters 0x2DEFA0, 0x336AC0,
  0x335A2D, 0x3377ED, 0x330166, the id resolver 0x2D7C09, `register_animation`'s lookup key
  0x2EF1A6, the registration's walk 0x3388AB, `get_death_animations` 0x338280 at 0x338303), and
  the registry entry's constructor 0x2EEFE0, which `register_animation` calls at 0x2EF257 with the
  two handles it was given. The map is ordered by the two clips' names (0x2EF060), so ids are too.
- The player's own animation player resolves an id to the pair's **first** clip
  (`base_player::animation_resolver` 0x2D7C50, bound by `set_resolvers` 0x2D7DB0): every player's
  tick, on every game, runs on the first clips (their root motion, their events, their `Item` bone
  as the eye, `computed_head_transform` 0x2DA4B0). `player::mt_draw` 0x2474A0 draws a player who is
  not looked through with the **second** (`first_third_person_animations_resolver` 0x1F2640 picks
  `game_world::animation_resolver` 0x1F18B0), and `recompute_damage_collision_bones` 0x2DA5B0 (at
  0x2DA6D4) sets the hit model's bones from the second.
- `mt_draw` pushes the resolver by reference at 0x247684; the bone computer has both the resolver
  and the interval at 0x3B1985 (an empty resolver takes the interval's own clip) and keeps the
  clip at 0x3B19AA.
- The registry's entries come from a pool of 800h (0x1F9A60). Its allocator 0x2EF8D0 gives 0 once
  it is empty, and the insert reads that unchecked (0x2EF764).
- A sprint jump's run-up has a time scale made when its step starts (`jump_logic_state_prepare::initialize`
  0x3425C7 calls 0x3375A0, kept at +28h and saved in the world): a
  `fwd_animation_interval_end_time_calculator` (0x344440) over the player's tree
  (`dump_animation_states` 0x2D78B0) whose list is the **first** clips of 15 pairs (stand and aimed
  stand slots 6, 7, 12, 13, 48, 49 by 0x335990, read at 0x34451D; the sprints 0, 2, 4 by 0x2DEFA0,
  read at 0x3445AA). `dump_state` 0x344640 looks for the clip the tree's node plays among them
  (0x34466D): found, A is the seconds left of its interval and B a float of the node (+234h), and
  the scale is (A / C + B) / 2, C `jump_prepare_interval_length` (0.040 in `startup.cfg`), so the
  run-up lasts 2AC / (A + BC), under 80 ms; not found, the scale is 0.5. The jump's steps:
  `sprint_state.md`, "Not read".
- The gun-stock hit (`weapon_core_melee_state::weapon_and_hands_expression` 0x310B10): on site and
  in a run `kick` is added over the movement clip (the lexeme's layer +54h is 1); in a sprint
  `kick_sprint` is a pose on the bones of mask 3 (layer 0) mixed with the movement clip by weight,
  bone by bone (`computed_local_bone_transform` 0x3B2050). Its weight comes in over 0.1 s
  (`weapon_core::state_transition_time` 0x2E1050), the clip plays in `melee_time` (0.2 s).

## What the dumps show

- The 2026-11-03 full-memory dump (rev44 build, `local-clients-rev43-new-weapons`): 221
  entries, all named; 219 are one resource twice, two are 1st-view/3rd-view pairs (the Uzi's
  hands-only hide and show). Only the families of the guns the kits carried at the load are
  there (the AK rifle user animations, Mosin, SCAR-H, TOZ-34, Uzi, VHS-2, two TT-33 clips,
  the key objects). Every one of the 33 kit players' slot 7, slot 10, held and pending items,
  their registrators run under Unicorn on the dump's memory, asks only for pairs the map has
  (334 to 342 pairs a gun). So in that state no registered object was missing one.
- The owner's report of 2026-11-04 15:42 (rev47, match -521412091, 8 players at the start,
  places up to 17 by the end): the 0FFFFh errors begin at 15:42:14.864, about 602 s of match
  time (the match started at 15:32:36.272 with 23 700 ms on the clock). In
  `srp_patches.log`, place 17 (a late joiner) picked up the gun of place 2 kit 1 slot 7 at
  600 950 ms and the switch installed it at 601 750 ms; rollbacks then re-installed it from a
  second copy (0x7C971D48, then 0x7CD3F7C8). The timing makes the pickup a strong lead, not a
  proof: a picked gun's clips are the donor gun's, and the donor's kit player registered them.

## What was ruled out (2026-11-05)

- **A cooked copy with its own resources** (a clip loaded again under a new pointer, so the
  pointer key misses): no. The cooks share animations by name (`weapon_pickup.md`), the
  registry's entries hold a reference to each, and in the full dump the four live cooked
  copies (0x7CA50C98, 0x7CB560D8, 0x7C88E830, 0x7C8975A8, each named by its cook's
  `srp_patches.log` line) register only pairs the map has (334 to 342 each), as the kit guns do.
- **The user's side** (the picker's animations paired with another gun family's): the player's
  clips while holding a gun come from the gun's own `user_animations` object
  (`[weapon+278h]+48h`, made from the gun's config, 0x30AAE1), registered with the gun: one
  object for every rifle-family gun of the dump (0x7C15C290).
- **Lexemes outside the registered tables**: every lexeme maker (0x31EBD0, 0x31EAB0,
  0x31E960 and their 31 callers: the weapon states, the shotgun and grenade substates, the
  melee state, the battery states 0x344F60/0x345070, the user animations 0x3300E0) takes its
  pair from the same arrays the registrators register (for example the two-clip reload
  0x30FE90: +144h + 8 x (empty + 2 x crouch), registered by 0x24B820 as four pairs from +144h).
  Indices are computed on the spot from the gun's state (ammo, posture). A state's current
  clip, a byte at +134h relative to +130h (0x30FEE4), is saved and loaded raw
  (`weapon_core_animation_end_aware_state::serialize` 0x30DC90, `deserialize` 0x30DBB0) but
  only compared with an ending clip (0x30DB7D, 0x310692, 0x310CF0), never looked up.

So a missing pair needs a clip pointer that is in no registered table: a resource the load
never registered, held by an object the load never saw. Not found statically; the names the
diagnostic logs will say which.

## The cause (2026-11-05)

- **The live crash** (the owner's 15:42 match): place 17's pick at 601 750 ms installed copy
  0x7CD3F7C8, which the owner's `srp_patches.log` shows cooked in the match before (line
  86 178, "the gun of place 2 kit 1 slot 7" of that match) and handed out again by recipe
  alone. That match's gun need not be in this one; when no kit of this match carries it, its
  clips were never registered here (the registry is emptied at each `~game_world`) and every
  lookup of them is 0FFFFh. #1246's "a copy is its match's" frees the copies of the match
  before; a copy of this match is a kit gun of this match, registered at its load.
- **The replay repro** (School 0x71A7A62A, key frame 789 800, #1246's build, full dump
  `SRP-crash-20261105-043142-405`): `convert_to_object_matrices` 0x3B336C reads past a clip's
  bone table. The clip is id 278, `ots14/item/stand/3rd_view/idle`, in the element of place
  6's tree (player +77ACh, 0B0h each, node at +0A8h, its target +30h) whose target is the
  picked VHS-2 copy 0x7CB0D110: an OTs-14 clip on a VHS-2 skeleton. Place 6 has no OTs-14 (its
  guns: the 9A-91, its own SVD parked, the VHS-2). The registry's numbering is the same on
  every client: each kit player's new pairs appended in roster order (the 0x2CBF9B call goes to
  the late join's `register_animations`, which appends and numbers; actualize then finds it
  done), checked on the dump's 545 entries kit player by kit player, and the other held guns'
  elements decode right at high ids (place 10's PKP, 472; place 15's SV-98, 456). So the
  recording's writer, a rev47 game, had an OTs-14 under that pick: a copy holding another gun
  (#1246's "every client installs the recipe's gun"). The reader then puts the writer's tree
  on its own, right, gun. Replays recorded before #1246's simulation change are refused.

## The diagnostic (patch 95)

`rust/patches/src/animation_id_log.rs`, one lohook `animations.id_missing` (0x2D65EE, the
lookup's 0FFFFh exit: `pop edi / pop esi / mov eax,0FFFFh`, replayed). Each distinct missing
pair, at most 8 a run, gives `srp_patches.log`:

```
srp: animation_id: no id for 0x<first> <its name>
srp: animation_id:   paired with 0x<second> <its name>        (a pair of two resources only)
srp: animation_id:   registry of <n> ids; asked from 0x<the resolver's return address>
srp: animation_id:   stack above: <six words above the resolver's arguments>
```

The game's behaviour is unchanged (the lookup still returns 0FFFFh): nothing a match computes changes,
no row in `simulation_changes.tsv`. With the name, the next live crash says which clip (and so
which weapon state or user animation) nobody registered, and the fix is to register it at the
point its object enters the match, the same tick on every client.

Checked: `check_animation_id_log_026g.py` (Unicorn) runs the lookup from its entry in the
original and the patched exe on a made-up registry. **Not run in a game.**

## The registry's count (2026-12-14)

A world names each clip by its id: an index into the registry's ids (+E044h), bounded by their
count. The world check holds every clip id of a world below the pairs its match registered
(`Frame::clips_within`, `snapshot_rules.md` 7.2.1), with the same code on both sides:

- **The game** reads its own registry: the ids' vector of its match (`pvp_match` +19238h), numbered
  (+10050h). Patch 87 bounds a world by it after `weapon_pickup::before_world_load`, which registers
  the Arms Race ladder guns a world names (patch 279). A world naming a pair this game has not
  registered yet (a late joiner it has not installed) is refused and asked for again.
- **The server** counts the same pairs from the game data and the match's kits
  (`survarium::v026g::animation_registry`), for each count of installed late joiners
  (`world_validation::with_contexts`), every ladder gun of an Arms Race match included.

What registers, in order (the batch numbering above):

- the match's rules (vtable +28h at 0x2CBE19): the battery rules' (gather and vi_spawn, 0x313FD0; the
  patches' Catch the Battery and Arms Race rules are gather rules) each battery
  (`victory_item_core::register_animations` 0x3018E0: its set, then each of its
  states, the battery hit's too); TDM's and the respawn rule's nothing (0x75AF0). These have their ids with the first kit's;
- in a mission its own sets (`calm_hold::CLIP_LISTS`, in that order; `calm_walk.md`), right after the rules and so in
  the same batch (patch 607). A server whose data has a mission's map and lacks one of them refuses a mission's match;
- each place in roster order, each kit it has a player for: its slot 7 and 10 guns
  (`weapon_core::register_animations` 0x2DF720): the gun's set (0x3388A0: the 290 slots, the first
  view's clip with the body's, then the deaths), its states (vtable +1Ch: each state's
  `user_animations`, the first half each with the one half after it, then each of its `animations`
  with itself; the round-by-round reload and the grenade throw by their three sub-states), its
  recoil clips (0x330090, the gun's +4BCh: the first twelve of `recoil_animations` each with the one
  twelve after it);
- Arms Race's ladder guns past the kits', each a batch, as a game reaches them (patch 279).

The registry has room for 2,048 pairs (its pool, 0x800, taken once). The server's count, with revision 114's game data
and the calm men's set of 24 December 2026:

| what a match brings | pairs |
|---|---|
| the calm men's set, beyond what the guns bring anyway | 6 |
| 20 places, a gun each, the 20 that bring the most, and the calm men's set | 468 |
| 34 of them and the set: 20 places, 14 with a second gun | 657 |
| 40 of them and the set: 20 places, two guns each | 729 |
| every weapon of the game data (93), the battery and the set | 1,121 |

So no match comes near the end of the room, whatever its kits are.

Patch 219's `animations.registry_entry` makes a pair whose first clip is the 0.21 movement pack's
its body clip twice (#3883). Two configs that name one clip name one resource: a pair is its two
clips' names.

Read against real worlds (the scratch reader of 2026-12-14, the worlds' node records decoded with
the model's numbering): the uploads of 43 live matches of revisions 92 to 94 (19,398 worlds, every
mode, 1.8 million intervals) with revision 94's server data: every id below its match's count, the
highest the count less one in 8 matches, and each id's pair an item's clip exactly where its node
animates the item. The four local matches of `local-clients-rel97` (2026-12-13, written by
test exes without #3883, which numbered the pack's pairs as their own) agree with the model without
patch 219's rule (204 ids in the solo match 0x75b5e2a0, as #3883 logged) and are past main's count
with it: worlds of those exes are no worlds of main's games.
