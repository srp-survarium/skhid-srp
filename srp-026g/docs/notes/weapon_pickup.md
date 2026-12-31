# Dropped weapon pickup

## Spec (the owner's rules, 2026-10-27..31; my picks marked)

- A player picks up the gun a dead player dropped: Use (the crate's and the
  artefact's key and prompt style, "Pick up <gun> (E)") while looking at that
  gun's bounding box on its own ragdoll, within the artefact's reach (2.2 m).
  Each client decides from where the gun lies on its own screen; nothing
  checks positions.
- A drop can be taken once, until that player dies again (the owner,
  2026-11-02): at most one a player, its next death's drop (or none, if it
  held no gun) replaces it; no time cap. The removal of its player from the
  world (base_player::remove(1), through player::remove 0x1F2870: its
  respawn, a snapshot's kit change, or its leaving the match) takes the body
  out and leaves the gun alone where it lay (a pickup of it then gets a full
  magazine). A departed player's drop stays too, but its place is out of
  the world (game_world_core::on_player_left_match 0x2D2040 clears its bit
  of core+18FD8h at 0x2D214E, before the tick's players), so a pickup of it
  is refused (no player for the place, `peer`), the same in every game,
  and no prompt is offered for it (the offer asks the same: never a silent
  refusal; a player who rejoins on another place leaves the old one's drop
  so; the owner, 2026-11-02: nothing more). All synced, the same tick on
  every client. From the death on, the gun seen falling is the drop's copy
  (below, "The drop's gun is its copy"), drawn until the drop ends and
  offered where it lies on this client; a late joiner (no pose) draws and
  offers none, and every game plays a pickup sent.
- A player's own drop can be taken too (the owner, 2026-11-05): back from
  a respawn into another kit, the old body's gun.
- The picked gun has the bullets left in its magazine (chamber included) and
  one full magazine in reserve.
- A picked gun starts unworn (condition 1.0), whatever the dropped gun's wear
  (my pick, 2026-11-02: every game must agree on it, below).
- "Your ammo is replaced" (the owner, 2026-10-31): the borrowed gun's
  ammunition goes into the slots of the gun it replaces (the picker's own
  stacks there are set aside and come back with the own gun as objects);
  the own kit set aside is neither charged nor refunded (the owner,
  2026-11-02: "too complicated for something that doesn't cost anything";
  its counts are no game's own, below); more
  stacks than those slots: free ammunition slots, then the gun binds the
  ones placed. A pickup is never refused for room.
- The picker's own ammo crate refills the borrowed gun by the game's own
  refill rule (the owner, 2026-11-01), for free (nobody's storage is
  charged), never lowered; its own guns as before. No minimum: the extra
  magazine is the pickup's alone. The game's rule (the lobby's
  process_default_relocate_item 0x288D60, read below): a kit has `bags` =
  `player.ammo_bags_count` of default.player (lobby+311Ch, 0x22112B) with
  the kit's modifier 16 (`ammo_bags`, apply_kit_parameter 0x2F7660,
  0x288E4B); a weapon put on gets one ammunition item it pairs with (the
  original game prefers the lowest entry+384h, patch 397 prefers the
  [active kit's equipment level](equipment-levels.md#changing-levels-with-ammo),
  at least a clip owned), `(its bags
  div required_bags) x clip_size` rounds of it (capped by what is owned),
  into one slot: slot 7's weapon slot 8, slot 10's slot 9; both weapons
  with different ammunition split the bags, slot 7's `min(int(0.7 x bags
  + 0.5), its clips owned)` (0x28A0B2..0x28A0CE), slot 10's the rest; one
  weapon, or the same item for both, all of them in slot 8. The ammo
  window lets the player share the bags otherwise; the kit keeps each
  slot's rounds, and the crate (resupply_from_profile 0x2FDC10) fills each
  slot to them, the magazine and chamber of its weapon inside. So the
  bags of a weapon slot are those of its own gun's ammunition in the kit:
  `rounds x required_bags / clip_size` (rounded down) of each slot its
  own gun binds. The borrowed gun gets them in whole clips of its loaded
  ammunition, its magazine and chamber inside, in its loaded stack; its
  other stacks are not refilled. The owner's 83f41 test: the own slot-7
  gun's ammunition 70 (50 a clip, a bag) had 100 rounds in slot 8, 2 bags
  (int(0.7 x 3 + 0.5) = 2 of the default 3); the borrowed gun's
  ammunition 7 (30 a clip, a bag) in slots 8, 9 and 11, 13 rounds in it:
  2 bags are 60 rounds, slot 8 gets 47, slots 9 and 11 nothing.
- One rule per weapon slot (the owner, 2026-11-01): weapon slots 7 and 10
  each have a hidden twin, and a pickup acts on the slot of the gun in
  hands only. Holding its own gun: that gun and its ammunition go hidden,
  the picked gun takes the slot (a normal gun there: switching, the hud,
  weight and reload are the game's). Holding a picked gun: it is let go
  and the new one takes the slot; the own gun stays hidden. Both slots may
  hold picked guns. On the picker's respawn (base_player::remove(1)) each
  slot gets its own gun and ammunition back and the picked guns go. A
  stack both own guns share (one calibre) stays with the gun that still
  binds it and is hidden with whichever own gun goes last; each slot's
  restore gives back what its own pickup hid. No donor is tracked: a drop
  is its body's, and a picked gun is the picker's.
- A player who dies holding a picked gun drops that gun (the owner,
  2026-11-02): its drop is a copy of the pick's recipe (the place, kit and
  slot it was first cooked from, which the dead player's record keeps until
  its respawn; `Record::death_drop`), a kept idle copy of that recipe
  re-used, else cooked from the recipe's place. Its body draws the gun in
  its hands, the prompt's box is the copy's (the same gun), and it is taken
  as any drop: A's gun goes from B's body to C, or back to A (A's own gun
  then hidden as for any pickup). Dying holding its own gun: its own gun
  drops, as before.
- The carry rule, exactly (the owner, 2026-11-01): two pistols yes; two
  two-handed guns only with the terminator skill
  (`use_two_double_handed_weapons`); `disable_second_weapon` keeps guns to
  slot 7.
- The hud always says why a gun aimed at (in reach, in sight) cannot be
  taken (the owner, 2026-11-01), in the pickup prompt's place, Use doing
  nothing: a second two-handed gun "Can't carry a second rifle"
  (`st_weapon_cannot_carry`); `disable_second_weapon` "You can carry one
  gun only" (`st_weapon_one_gun_only`); no gun of its two in hands (a
  battery, an artefact, a grenade, a medkit, nothing) "Hold a gun to swap
  it" (`st_weapon_no_gun_in_hands`); a weapon switch under way "Wait for
  the weapon switch" (`st_weapon_switching`); taken already "Already
  taken" (`st_weapon_already_taken`; only while the gun is still drawn at
  its spot: once hidden, the empty spot shows nothing); anything else (a body that is not
  the drop's, no drop in its record) "Can't pick this up"
  (`st_weapon_cannot_pick_up`). A gun not made yet on this client is
  offered all the same (the pickup waits for it, at most 2 s). Not aimed at, out of
  reach or out of sight: no prompt, as for the crate and the artefacts. A
  dead player has no prompt.
- What the game's own Use takes goes first (the owner, 2026-11-07, from a
  player: a battery lying by a body's gun was missed for the gun): while the
  game's use scan (patch 23's, `use_scan::detect`) finds an object whose
  can_use says yes (a battery, a battery container, an artefact container,
  the ammo crate, a trap), no gun prompt is shown and Use goes to the game;
  one that refuses (a battery while already carrying one) leaves the gun's
  pickup as it was. One rule, not a battery's: any usable object in reach
  wins (my pick).
- The replacement rule (Codex's, approved): the gun in hands is replaced,
  never the other slot's; any gun for any gun; the carry rules after the
  skill modifiers hold: `disable_second_weapon` (modifier 64) keeps guns to
  slot 7 (a gun held in slot 10 is not replaced), and without
  `use_two_double_handed_weapons` (modifier 25) a double-handed gun is
  refused while the other slot holds one. Handedness is the item's
  `double_handed` (weapon+5E9h). Nothing in hands but a gun of its two
  slots: no pickup.
- Synced: only each player's record (its drop: open with its kit and slot,
  or taken, its kit and slot kept for a cancelled pickup to open it again;
  for each weapon slot the gun picked into it: the pickup's tick and the
  recipe, the profile kit slot it was cooked from, read only to
  cook it anew on a client without it; the pickup waiting for its switch,
  with the place whose drop it was taken from;
  each pick's own gun's wear at the swap; the drop's recipe, the slot it
  was held in and whether its body left), 29 bytes at the start of its
  state; nothing else of the own kit a pick sets aside. The command rides in the input (patch 78's bit 29 with a pattern of
  two or more quick bits naming the place); the server drops an input whose
  pickup names no place of the match, and the client never sends one.
- My picks for stage 2a (the owner: "just don't overcomplicate the
  feature", smallest version everywhere):
  - the records are kept by place, not by kit player object: a state is a
    place's (its current kit's player); base_player::remove(1) of the
    place's player clears its record (its drop and its picks);
  - the magazine and chamber are those of the donor's gun in its slot when
    the donor's current player is of the drop's kit, else a full magazine;
    the reserve is one magazine; any other bound stack of the gun is empty;
  - the modifiers are read as the native code sums them: apply_modifier
    0x2D5AE0 of 0 with weight 1 on the current kit's container (both are
    additive), above 0 is the skill;
  - a refused pickup changes nothing and is logged; the client cannot
    install a gun its cook failed to make (logged loudly: that client
    then differs);
  - the crate's checks say "available" while the borrowed gun's loaded
    stack is below its refill;
  - a picked gun let go (its picker's death, respawn, destruction, another
    pickup into its slot) stays cooked (keep and reuse, below: a rollback
    can take it back, the next drop of its recipe re-uses it); a rollback
    undoing a pickup puts its gun back in its body's drop; an untaken
    drop's gun is kept 10 s after its drop ended (the place's next
    death) for its recipe's next drop ("Kept copies", 2026-12-17; freed
    then before).
- My picks for stage 2b (the same rule):
  - the prompt shows only when the pickup would be taken now (the drop open,
    its gun made on this client, the picker alive with a gun of its own in
    hands, the carry rules), as patch 78's take prompt; patch
    78's own targets (a teammate's offer, a ground artefact) come first; the
    nearest gun wins;
  - the target is the gun's model box as the renderer has it, padded by
    15 cm (the owner, 2026-11-01: "a bit bigger"; 5 cm before), along the eye's 2.2 m segment; the level's ray (patch 78's) must
    be clear up to it;
  - a client that did not see the death (a late joiner) shows no prompt
    for that drop (it has no body for it and no cooked gun); it still plays
    a pickup another client sends;
  - Use's press sent as a pickup stays the pickup's until Use is let go (the
    crate or a battery under the body is not used by the same press);
  - the gun of a drop taken is hidden on its body's ragdoll; a picked gun
    in its dead holder's hands is drawn there (it is that body's drop);
  - a gun whose config has no name shows the text without one.
- Status (2026-10-31): the shared rules (`crates/weapon-pickup`), the
  server's check and record shift, the instance (a gun cooked at each
  death), the record, the pickup, its restore and the crate (stage 2a), the
  ragdoll's gun, the prompt and the input builder's encoding (stage 2b) are
  built and checked under Unicorn; not run in a game yet.

## Paired models and equip defaults (2026-12-16)

The [AK-74 pair](weapons-stk2.md) keeps the next reload and pose on
the dropped gun, including after the body leaves. The pending switch
copies it to the new holder's slot. The record stays 29 bytes in
versions 8, 9 and 10. The last two distinguish which magazine is
visible and whether it is empty.

Patch 397 changes the lobby's automatic fill in both slots. Among
compatible owned stacks with at least one clip, it chooses the highest
matchmaking level up to the kit's new level, excluding ammunition. If
none fit, it takes the lowest available level. Equal levels keep inventory
order. The ammo dialog, bag split and pickup refill rules stay the same.

## Kept copies (2026-12-17, built, not run in a game)

The owner (2026-12-17) reversed part of his 2026-10-31 pick, "one cooked gun
per death": an untaken drop's copy is kept for the next drop of its recipe
instead of freed. The owner's 100 logs had 9,519 asks against 330 re-uses;
the newest log's three matches cooked 35, 98 and 101 guns of 12, 12 and 10
recipes. A cook makes a weapon, its states and a profile copy (the
survarium arena) and its model, material-effects and particle instances (the
render arena) on the frame thread's dispatch; ask to made 47 ms at the
median, 413 ms at p99 (time to completion, not a frame's).

- **The rule** (`weapon_pickup.rs`: `At::Kept`, `after_move`, `reuse`). An
  untaken copy (`History::Fresh`) stays its drop's 10 s after the drop ended
  (`KEEP_GONE_MS`, past any rollback), the moment it was freed before; then
  it is kept (`At::Kept`) when its gun is made, freed otherwise (a failed or
  running cook, as before). A death of the same recipe from the same donor
  takes it as its drop's gun (`reuse`: today's idle copies once in hands
  first, then a kept one), else cooks. Logged as before: `re-using a kept
  copy of ...`.
- **Why one gun per death, and why this is safe.** On 2026-10-30 the spike's
  spares (patch 83: a weapon inventory per kit player, cooked at its load)
  made a drop available only while its kit's spare was free (`decide` took
  `spare_free`): a match rule that depended on how many instances existed,
  and "don't overcomplicate". One gun per death removed it. Nothing of that
  comes back: a death always gets a copy (a kept one or a cook, as before);
  `decide` never looks at copies. The re-use troubles met since (copies once
  in hands are re-used since 2026-11-01) are each fixed for every copy: a
  re-used copy's seed (rev41; the switch gives any copy a spawn's state:
  `new_life`, the seed, condition 1.0, the granted magazine), a copy holding
  the picker's own gun (rev47; `stray`: a kept copy was never installed), an
  earlier match's copy (rev47; `MatchId`), the restored animation tree
  naming another copy (0x648efcd0; bound at every load), and a copy handed
  on inside a rollback's reach not drawn after it (the 10 s rule).
- **Rollbacks and loads.** `revive`, `body_drop`, `dropped`, `let_go`,
  `before_world_load` and Arms Race's copies look at copies in drops,
  pending, held or let go: never at a kept one, so every rollback, resync
  and late join plays as before, when that copy was already freed. The only
  way out of `At::Kept` is a death's `reuse`: the copy is that drop's gun as
  a fresh cook would be (made at once); the death replayed, or rolled back
  across and replayed, finds it by its body and life (`body_drop`) before it
  looks for a spare. A copy is in one place at a time (`At`): never two
  live drops' gun.
- **The same recipe** is the match, place, kit and weapon slot: the profile
  kit slot a copy is cooked from, fixed for the match ("A recipe's source
  can't change mid-match"). The item there is the dict id that already
  names its fitted parts (the AK-74's pair, barrel, bipod and stock, the
  RPD's bipod: `weapons-stk2.md`); its modules, camouflage and decals are
  that profile item's. What varies by drop is not the copy's: the pair's
  turn (`PairReload`) is the drop's record, posed at each placement; reticle
  designs are keyed by the drop and the pick (`reticle::live`). The profile's
  changing part (wear, counts) is never seen: the switch sets condition 1.0
  and grants the magazine and reserve; a loaded record reads the world's.
- **What a kept copy holds, and what resets it.** Its cooked inventory (one
  reference ours) with the weapon and ammunition the cook made, never bound
  to the world (+4, +0Ch, +258h, +5A0h as cooked: never registered nor
  installed), never ticked; its profile copy; `Report::Logged` with its
  model box (the same gun); an empty pick history (`Served`). In the scene:
  nothing (`Drawn::Hidden`: `draw_drops` hides every copy not drawn each
  frame, and its drop ended 10 s before). A new placement puts the model in
  as a world model (+114h, +115h), skins the bind pose and the drop's pair
  turn anew, places the scope at its locator and the fitted parts (patch
  161) at their bind-pose frames (cached once a weapon: the gun's own
  locators, on bones the pair pose does not move), their aimed models out.
  Second sights' tables (`two`, `paired`) are the weapon's from its cook.
  The game's state at a pickup comes from the switch (above); sounds,
  particles and the animation tree are made for a gun in hands and it never
  was.
- **Bounds and frees.** At most 32 kept (`KEPT`), about 80 KiB each (the
  927 s match's memory profile, the 10 copies alive at its close: the
  weapon 18, the profile copy 18 and its states 7 KiB in the survarium
  arena; the skinned model instance 25 and its material-effects, particle
  and static model instances 13 KiB in the render arena): 2.5 MiB at most,
  in arenas committed at the start (9,611 of 9,644 logged cooks moved the
  address space by 0 MiB). Freed: the longest
  kept past 32 (at the frame), one whenever a cook finds no ticket (a kept
  copy never costs a cook its ticket: `TICKETS` stays 192), every one at its
  donor's destruction (its departure; every player at the match's end), and
  the next match's first frame (`forget_other_matches`).
- **The gain, counted.** The logs' deaths replayed through the rule
  (`private/perf-search-20261217/first-use-scripts/gun_reuse_rule.py`, picks
  not modelled): 9,364 deaths' cooks become 2,903 over 131 matches (per
  match median 54 to 21, p90 165 to 44, worst 255 to 64; the newest log 35,
  98, 101 to 22, 22, 20); kept at most 32 (11 at the median); copies alive
  at once at most 27 before, 52 now. A frame's cost of a cook was never
  measured: a Player vs Bots match of 15 minutes with "Measure performance"
  and `SKHID_MEMORY_PROFILE=on`, the worst frame of seconds with a `pickup:
  asked for the gun` line against those without, before and after, would.
- **What a player may see.** A kept copy is made at once: the drop's copy is
  drawn (and offered) from the frame after the death, where a cook took
  about 50 ms, the body's own gun shown meanwhile at the same place. What a
  match computes is unchanged (no `simulation_changes` row).
- **Checked**: `check_weapon_pickup_026g.py` `kept_copies` (an untaken
  copy kept 10 s past its drop's end, another recipe cooks, the same recipe
  takes it with no cook while B holds the next copy, the death replayed and
  rolled back across finds it, B dying with the held copy gets its own
  cook; 40 copies past the margin keep 32, the 8 kept longest freed; the
  donor's destruction frees all), `replaced_by_the_next_death` (kept, not
  freed); unit tests of `At::past_reach`, `At::spare` and `longest_kept`.

## The drop's gun is its copy (built, not run in a game)

The owner (2026-11-02): the gun that drops from a player is the drop's copy at
once, with its ragdoll, and stays drawn until that player dies again or it is
picked up (a respawn, a timer or a ragdoll slot given up change nothing; the
match's end frees it); a departed player's is hidden (the owner). Visual only and
local: nothing synced, no `simulation_changes` row.

- **Where the gun is** (`crates/ragdoll`: `Corpses::gun`). The ragdoll's
  dropped gun is a body of its own that meets only the level: on its ragdoll
  while the body is drawn, and alone once the body goes (`corpse::Lone`,
  `LoneGun`: its player's respawn, or its slot given to another death), the
  same gun body stepped by the ragdoll's own rules (the level's query, the
  contacts, friction, the near-rest slowing, the rest rules for one body)
  until it rests, kept until the place's next death. No hand-off: the same
  body throughout. A body with no ragdoll (still dying, or canned: the pool
  full at its death) has no gun body: the game draws its own gun, as before.
- **The drawn copy** (`weapon_pickup::draw_drops`, each frame from ragdoll's
  `game_world.after_move` after the corpses' step). A place's copy, once
  made (the cook asked at the death on every client, as before: no new
  cook), is drawn at its gun's `Weapon` bone (where the game draws the held
  item) while its drop is open, or taken with its pickup waiting for the
  switch, of the death this client saw. The body's own gun is then hidden as
  patch 78 hides a carrier's (`ragdoll_gun`), in the same frame: the copy's
  model goes in at the same transform before the body's goes out, so the
  textures they share keep their streaming instance throughout, and again at
  the switch (the copy out just before its own on_show). The prompt's pose
  is the copy's. Every other copy is hidden. One transition
  (`gun_cook::Drawn::to`: Hidden, or Lying with the models placed),
  reconciled each frame: a rollback just reconciles.
- **The engine calls** (patch 78's `Scene`, as weapon::on_show and
  weapon::draw place a held gun, 0x243EC7..0x243F37, 0x244F27..0x245012):
  add_model 0x21CD0 of the copy's model (+1810h) at the transform, as a
  world model (its render instance's +114h foreground 0, +115h movable 1, as
  on_show does for a gun not in first person, 0x243F54..0x243F6A: the cook
  leaves +114h set, and a foreground model is drawn after the world, over
  it: the gun through grass and walls in 1096's first test), then
  update_model 0x22280 each frame as weapon::draw does; update_skeleton
  0x22490 once with its bind pose (each bone the inverse of its model's
  inverse bind, render model +140h..+144h: the mesh as authored); the scope
  (the optic's +108h) at calculate_locator 0x243BC0 of the copy's +744h with
  the transform, those bones and the identity (`engine_weapon_locator`), as
  weapon::draw puts it at +660h: the scope's model is in its own frame, so
  at the gun's transform it would float off the gun. A model the game has in
  the scene is never touched.
- **Lifetime.** The copy's ticket keeps which models it placed (`Drawn`): they
  leave the scene, each only while in it (a second removal does nothing), at
  the start of `install` (the pickup's switch, a loaded record: before the
  game shows the gun) and in the cooked inventory's drop before its reference
  is given back (every free: a kept copy's, the match's end). The next
  death and a rollback are the next frame's.
- **A departed player's drop** is hidden (the owner, 2026-11-02), from the
  frame its place leaves, by the offer's own test (`peer`: core_active_player
  refuses a place out of the world's active mask, core+18FD8h); not offered,
  its pickup refused, the same in every game; drawn again if the place comes
  back. The refusal is needed: a departed place's player state, and the record
  in it, is in no world a game saves or loads any more, so a pickup's change
  of it (the drop taken) could not reach a rollback, a resync or a late
  joiner, and the games would differ.
- **Late joiner:** no ragdoll of that death, nothing drawn, no prompt (as
  before). No cheap pose exists (the ragdoll is local).
- **How fast a respawn can be:** `respawn_time` 8 s in Team Deathmatch, 10 s
  in the battery modes (battery_respawn.md), times `1 + modifier 60`: the radio
  (`respawn_booster`, -20 %) and a back piece with -20 % (the Antiradar Veil):
  4.8 s and 6 s, against a ragdoll's 5 s at most to settle (a shot wakes a
  settled one for up to 5 s more): the gun body goes on alone.
- **Checked:** `cargo test -p ragdoll` (a lone gun sliding on the ground
  stops; the corpses: the gun on the body is the one it draws, a respawn
  while it falls leaves it falling until it rests, kept, ended by the next
  death only (not by a rollback that brings the body back); a settled body's
  slot given to another death leaves its gun, through the canned body and its
  respawn; none without a gun or a ragdoll). `check_weapon_pickup_026g.py`
  (`drawn_alone`: the donor falls as patch 76's ragdoll, respawns 0.3 s after
  its death, the renderer's calls recorded): from the ragdoll's start its
  copy at the ragdoll's drawn `Weapon` bone in its bind pose, the body's gun
  out of the scene; the respawn changes nothing; moved each frame until it
  rests, offered there; a pickup drawn on through the holster (not offered),
  a rollback undoing and replaying it changing nothing, out at the switch,
  once; the next death takes it out, a rollback across it and the replay
  draw nothing stale; a departure hides it at the next frame (no prompt, its
  pickup refused), the place back draws it again, the free then has nothing
  to remove; a scope at its locator, out with the gun.
  Not run in a game.

## The live desyncs of rev41 (match 0x1c0ebd31, 2026-11-01) and their fixes

- **The own kit set aside** (late joiners from 138 s on; one game's store 14,
  in another pick 120 rounds apart at a pick's end). Rev41's record carried
  a 28-byte block of the own kit each pick set aside (the own gun's magazine
  and stacks), written from each game's own objects: a client that loaded
  the record (a late joiner, a resync) wrote zeros or its own made-up kit
  there, and at a pick's end the native unload (inventory::unload_to_profile
  0x2FD2D0, from base_player::remove(1)) refunded whatever counts that game
  had, or the borrowed ones where its restore was refused. In the live
  worlds every differing player-state byte between a joiner's or a wrong
  world and the checked one of the same tick was in that block (offsets 23,
  25), in a profile item's store at a pick's end (82..83) or in a re-used
  copy's seed (239..242). Now (version 5) the block is gone, and the own kit
  set aside is no game's own: hidden, the own gun has no magazine and no
  chambered round and each own stack is as the kit gives it (its slot
  word's allowance), in every game (`set_aside`, at every install); at a
  pick's end the own kit comes back as the kit gives it, neither charged nor
  refunded (`give_back_the_kit`): the unload finds the pick's slot gun empty
  (its wear the record's), each slot an own stack was set aside from at its
  kit allowance and each slot only a borrowed stack went into empty,
  whatever object is there, in every game; the store is the same life's
  without a pickup (the spawn's 108 in the harness: 30 in the gun, 78 in the
  slot). (7c26df867 and before emptied the own slots too: 99 rounds lost a
  pick, while the match server read a pick held at the match's end as the
  kit gives it; it does still, so they agree now.) Why the two live cases
  cannot happen: the store a pick's end leaves is the store before plus what
  the unload refunds, and the unload now reads only counts the patch wrote
  from the synced kit in every game, not counts any game kept on its own;
  the record has no byte a game fills from its own objects. Unicorn
  (`the_end_gives_back_the_kit`): hidden 90 against 76 and 120 against 0,
  and a restore refused against one done, end with the baseline's store;
  rev41's build (#1024) on the same scenario: 14, 120 and 51 rounds apart.
- **A recipe's source can't change mid-match.** A pick names its gun by its
  recipe (place, kit, slot): a game without a copy cooks it from that
  place's profile. That profile is the same in every game for the whole
  match: a late join never reuses a place (the install takes only the next
  one, `options[577B5h] == place`, late_join_install_026g.c); a departure
  keeps the place and its profile (the match server's PLAYER_LEFT; the
  games that stay destroy its players, the profile stays in the match
  options); a returning player gets the same place and the same profile
  (the static info is fixed per match, extended only for new places); a
  late joiner has every place's players from the static info, a departed
  one's too (query_players makes each place below the count; the match
  server's `Formed`, its static info and profiles, is fixed per match). So
  a place reused with another profile cannot happen, and no Unicorn case
  builds one. But the lookup by place (core_active_player 0x2D0AB0, under
  get_active_player and patch 78's peer) refuses a place whose bit of
  core+18FD8h is clear, a departed one, in every game: a late joiner's or a
  resync's cook of a departed donor's recipe found no player and the pick
  was not installed there. The cook now takes the recipe's place's player
  of its kit from the core's place table (core+18458h, 30h a place, the kit
  players at +0/+4/+8; `Player::kit_player`), which keeps them
  (`a_departed_donors_gun_is_cooked`). Before a world's load the table is
  read in the client's match (`NetworkClient::kit_player`): a late
  joiner's first world comes before its local player and before any
  place's bit (the core's constructor clears them, 0x2D00D7; the load sets
  them, 0x2D2862). Rev57 read it through the local player: the joiner
  cooked nothing, the reader's cook inside the load was not made in 2 s,
  and the native reader read the picked gun's bytes into the own gun, 2
  bytes short; the next slot's item read garbage and crashed (report of
  2026-11-13, exe+0x2EFF87). Only the profile's changing part differs: the world carries it for
  the places in it, so a joiner has a departed place's from the static info
  (its items' wear 1.0). A held gun's wear comes with the world; a pickup
  waiting for its switch is not in the world, so at the swap the picked gun
  takes condition 1.0 in every game (`donor_left_then_a_late_join`; without
  it the joiner had 1.0 and the others the donor's 0.7).
- **A re-used copy** (seed 1 against 0x442aa381): at the switch the picked gun
  takes a spawn's state: `as_new` of `vostok/respawn.rs` before the initialize,
  the spawn's seed (`game_core::respawn::gun_seed`: the picker's place, kit,
  slot and the switch's time) after it.
- **No cook in a tick**: an untaken drop's copy is kept 10 s past its body's
  removal (`KEEP_GONE_MS`, past any rollback) and a loaded record with its drop
  open puts it in the world again, so a pickup replayed across the donor's
  respawn finds it; a world loaded with an open drop this client has no copy of
  has it cooked before the load (`before_world_load`). A copy lying in a
  drop the world has open is that drop's gun, never counted idle for a
  pick of the same recipe (a holder's pick of D's gun while D's next drop,
  same kit and slot, is open): the joiner cooks another before the load, and
  the reader (`let_go`) takes copies in an open drop only as its last resort
  (`an_open_drops_gun_is_not_idle`). A pickup still cooks in
  its tick only for a death a client neither saw nor loaded (none known), or
  when the death's cook is not made by the pickup (milliseconds against the
  walk to the body).
- **The general check:** `check_world_roundtrip_026g.py` (client_patch.md,
  "World round trip") has games load each of the match's 501 worlds and save
  it at once. With rev41's build, 421 of them differ (record bytes 20..23,
  the own kit set aside) and 36 departed donors' picks are not installed.
  With #1045's build, none differ.

## Rev47's crash: one record, two guns (match 0x5bfde2e7, 2026-11-04)

Place 19 picked place 5's kit-2 primary (taken 854400 ms, switched 855100).
Every client that later loaded place 19's state (the resync at 860050, the
rejoins at 885450 and 909300) misread its inventory and asserted in
body_part_parameters::deserialize ("affects_count buffer overflow"): 7
clients and every joiner crashed while place 19 held the gun.

- **What differed.** Not a field of one gun's codec: two different guns. In
  the majority's worlds (the server's snapshots) place 19's slot 7 has a
  chamber byte (has_chamber, weapon+5F0h, a config constant; weapon_core
  serialize 0x2E3209) and a 4-round magazine; the recipe's gun (place 5's
  own kit-2 primary in the same worlds, the minority's copy, every fresh
  cook) has none and 20 rounds. weapon_core's codec is symmetric only for one
  weapon: has_chamber, the user (+8h), ammo_count (+5B0h) and the two state
  machines (vostok::ai::fsm 0x38CC90/0x38CCF0 over the weapon's +320h and its
  controller's states, weapon_controller_core 0x2FF930/0x2FF970) are the
  reader's own. The resync reader (its kept copy, the recipe's gun) ended
  place 19's inventory 4 bytes early; the joiners (a fresh cook) 116 late.
- **How a copy held another gun.** The only code that puts anything but the
  cooked gun in a copy's weapon slot is the install, which parks the
  picker's own gun there until the restore. Unpick moved a copy to an idle
  state (let go, or back in its drop) even when its restore was refused, and
  re-use, drops and loaded records chose copies by recipe alone: such a copy
  handed out the picker's own gun as the recipe's (check_weapon_pickup's
  one_gun_a_copy reproduces it on main: the refused copy is re-used for its
  donor's next drop). An install also parked whatever gun its slot held,
  a copy's too.
- **The split at 855100.** The owner's client rolled back into the holster
  (855000) and re-registered an older idle copy of the recipe (let_go
  preferred ended drops and other pickers' let-go copies to the copy back in
  its drop); the clients that did not roll back kept the drop's copy.
- **The fix.** gun_cook keeps the gun each copy was made with
  (`made_gun`); a copy whose slot holds another (`pickup::stray`) is never
  handed out (let_go, reuse, body_drop, revive, before_world_load's idle
  count); an install refuses a slot whose gun is any copy's
  (Refusal::NotOwnGun); and a copy remembers the pick it last went to, which
  a rollback naming that pick takes back first.
- **Where the other gun came from: an earlier match.** The recording's key
  frames show it for every pick of the recipe (place 5, kit 2, slot 7) in
  the match, from place 11's at 291550 ms on: a chamber gun, while place 5's
  kit 2 primary is an ASh-12 (dict 364, 20 rounds; its kit 1 a VSSK). The
  owner's log (one process for a day of matches) has it: at 292400 ms place
  11 got copy 0x7cfa44a8, cooked in the match before for that match's place
  5 kit 2 and kept past its end (on_destroy moved its holder to a body
  destroyed before it, so nothing freed it). Copies were matched by recipe
  alone, never by match: a client that had played the match before took
  that match's gun for this one's place 5. Now each copy keeps its match
  (`MatchId`, the options' seed, the 0xE4's match id): the next match frees
  the copies of the one before wherever it first reaches them (its frames, a
  world's or a record's load, a death, a pickup).
- **The replay repro** (test/crash-repros, key frame 294650 of
  0x5bfde2e7): the world was written by those rev47 clients (place 11 with
  the earlier match's gun, a chamber byte); the replay's own copy is the
  ASh-12 (weapon+5F0h 0 in its dump), so the native reader ends place 11's
  weapon early and inventory_item::deserialize reads a place and kit of
  garbage (0xFA) and a null kit player (read of 10Ch at 0x2FFF87). A world
  of rev47's clients with such a gun stays unloadable.

## The switch: holster, then draw (option (b), exp/pickup-holster-b, built, not run in a game)

The owner (2026-11-01): a pickup is a normal weapon switch, the gun in hands
holstered and the new one drawn; committed at Use, the holster only its
animation; weapon keys ignored until the swap; only the picker's death
cancels; a switch that never comes is asked for again each tick, never
forced (the forced swap at a deadline crashed 83Lb41); never alive with
nothing in hands.

- **The registry** (core+18B4Ch, read in the exe, re-kit rows): an inline
  buffer_vector of 255 active-object pointers (core+18B58h; end +18B50h,
  capacity +18B54h = begin+3FCh; game_world_core 0x2CFFEE..0x2D000B), a byte
  id each, FFh none. Appended only by bind_to_game_core 0x2E30F0 (each
  place's six weapons at place x 6, the late join's bind_slot_reserved,
  the end then at least begin+120) and the victory items'
  gather_victory_items_rule::set_game_world_core 0x313F50 (once, after the
  places); never erased; reset only by ~game_world_core (0x2D0330). No
  serialize, deserialize, history capture or rollback touches it: the states
  carry ids only (held 0x2DB626, pending 0x2DB796, inventory+178h 0x2FE578),
  resolved through it when read. So an entry is the same on every client as
  long as each client writes it at the same tick, and a loaded state needs
  its ids' entries set before the native readers.
- **Reserved ids**: the top 60, 195..254, three a place: its slot 7's
  pick, slot 10's, its pending gun (`vostok::pickup::RegistryId::reserved`).
  A registration refuses when the game's own ids reach 195 or the entry holds
  another object. The own gun keeps its id and entry throughout (stage 2a
  gave the picked gun the own gun's id).
- **The command** (player_input::on_input): the rule, the gun, then every check the
  install makes (`can_install`: both reserved ids, the own gun held in its
  slot, the cooked binding, a replaced pick restorable); then the drop is
  taken, the gun registered under the pending id and made the pending
  object (+12Ch), the record's `pending` set (the weapon slot, the pick, the
  donor's magazine and chamber, fixed now), and m_need_to_select_animations
  (+33Eh) set, as set_input does for changed actions (0x2D899D: a weapon
  key's press). Nothing of the slots moves. That tick's tick_animations runs
  select_animations (0x2D8F42) and tick_active_object: the held gun starts
  its hide on the command's tick. (83Lb41 lacked the flag: the command is
  filtered out of the actions, which so did not change, and the switch was
  looked at only at the next animation event or a shot, about a second.)
- **While holstering** (`player_tick::on_hands` 0x2D7650, each tick): a pending
  object other than the gun (a weapon key: inventory::action 0x2FCAA0 ->
  set_target 0x2D8210, +170h the selected slot) is put back, with +170h, and
  logged. The swap is always the game's own, when the gun in hands is ready
  to be put away (is_ready_to_be_deactivated): a gun firing is not (the
  fire -> hide transition waits for the trigger and its animation, 0.10b
  weapon_core.cpp 193/210, the switch looked at before fire in its tick),
  so the switch waits for it. E interrupts the firing (the owner,
  2026-11-01): from the command to the swap the fire (0x20) and reload
  (0x40) bits are cleared from the actions as they are applied
  (`hold_fire`, at player_input::on_input after patch 78's filter, which writes the
  whole mask; keyed on the synced record's pending pickup, so every client
  and replay alike): as if the trigger were let go, the gun ends its current
  shot (fire -> hide waits only for the shot's animation), starts no other
  and no reload (reload -> hide does not wait, 0.10b line 185: a native
  switch interrupts a reload once it is looked at), and the game's switch
  follows; after the swap the actions are the player's again. 3 s after the
  command (`SWITCH_DEADLINE_MS`, simulation time) the input's apply point
  sets m_need_to_select_animations each tick (logged once), so the game
  looks at the switch; never a forced swap. (83Lb41 forced it at 3 s: twice
  a gun put away mid-fire or mid-draw kept animation intervals that
  forget_active_object does not drop, and their sound events then read
  its cleared user: the crashes at 0x298252.) The donor's body leaving the
  world does not cancel it.
- **Putting a gun away** (the 83Lb41 crash, 2026-11-01): an animation
  interval's event reached a weapon_sound_effect (0x297C50 -> 0x2981A0) whose
  weapon had no user: deactivate(1) clears +8 (0x2E2EE0) and the event read
  user+116h (0x298252), in the player's tick_animations (0x2D8F7D, the
  animation player). Our code deactivated guns out of the native order: the
  switch restored a replaced pick and moved the slots before deactivate and
  forget; a rollback's restore and base_player::remove(1)'s moved the held
  pick out before the native reader or remove deactivated it, which never
  forget it (0x2DB662, 0x2DA7FD), and the cache frees a let-go gun 3 s
  later. Now every pick leaves the hands as the native switch takes a gun
  out: deactivate(1) then forget_active_object (dropping its intervals by
  pointer, 0x3A1BF0), in its slot, bound as it was, before anything moves;
  for the reader and remove the held object is then none (they skip it).
  After a rollback's put-away the reader loads the animation player anew
  (0x395B50 releases the old tree, +E100h, and builds the snapshot's), so
  nothing of the gun's animations survives the load.
- **A gun re-installed by a loaded record** (the owner's option A,
  2026-11-01, after three 83Lb41 crashes that all followed a rollback
  re-installing a replacement pickup's old gun): a gun already in hands on
  this client gets no weapon call of ours; the game's reader set_users and
  activates it once the animation player is loaded (0x2DB662..0x2DB67B,
  0x2DB7F3..0x2DB80D), as for any of its own guns, and never initializes
  it. A fresh cook (a late join's) gets none either (below).
  83Lb41 set_user'd and initialized the used gun too: initialize resets its
  logic to the initial state and enters it (0x2E2A88, 0x2E2A97) outside any
  switch. Not proven the crash's cause (the dumps had no heap); the fallback
  is a fresh cook on re-install. Logged for the next crash (D): every picked
  gun's object address at its cook, registration, install, put-away, let-go,
  re-install and free, with its registry id and slot (`gun 0x...:` lines).
- **A fresh cook set_user'd by a load** (the 2026-11-28 rev75 crash, and
  likely the 11-07/11-08 rev50/53 ones at the same assert): a late joiner's
  record install set_user'd and initialized the gun it cooked. weapon_core::
  deserialize reads a gun's hands' block (ammo switch, recoil, dispersion,
  aim, its logic's state, the portable object) only when the reader's own
  gun has a user (+8h, 0x2E35B1); where the state was written a gun not in
  hands has none (a switch away deactivate(1)s it, 0x2E2EE0). Place 6 held
  its own slot 7 (active objects 39/39, active slot 7) with a pick holstered
  in slot 10: the writer saved that gun in 12 bytes, the joiner read 238
  (patch 115 skipping the state id 153 it found), slots 13 to 15 and the
  damage model from 226 bytes past their place, the fifth body part's
  health -4.06e31, affects 67 at state byte 0x31B. A load now makes no
  weapon call for any gun: the reader set_users the held one, as for a
  stock gun never in hands, and binds every gun's retained stack (0x2E3513).
- **The switch** (`player_tick::on_hands` 0x2D76D0, reached once the held gun is
  ready to be deactivated): every check first, the gun in hands put away
  (above), then the install (the stage 2a moves; the gun under
  the slot's reserved id, the pending id emptied; the switch's calls:
  deactivate, forget, held = gun, set_user, initialize, the magazine,
  activate), exit to 0x2D7724 (the new held gun's update). A refusal before
  the put-away cancels and lets the native switch run: it draws the held
  gun again; one after it draws the gun put away again itself.
- **The cancel**: the picker's death (`died`), and its removal or
  destruction (cleanup): the gun unregistered (its id as cooked, the entry
  emptied, pending = held), back in its drop, the drop open again while its
  body is in the world. The drop is open again
  from synced state alone, the same in every game: the record of the place
  the pending pickup names (the drop it came from) still taken, of the
  pick's recipe (`a_cancel_reopens_the_drop_everywhere`; it was decided
  by where this game's copy was marked to lie, gone in a game whose copy came
  from a loaded record, where the drop stayed taken).
- **A loaded record** (rollback, late join): a pending gun the record does
  not name is unregistered and back in its drop; one it names is found (or
  cooked) and registered under the pending id before the reader resolves
  0x2DB796; picks as before, under the slot's id.
- **The record** is 20 bytes (version 3): the 12 of stage 2a, then the
  pending pickup: its slot (0 none, 1 slot 7, 2 slot 10), the pick's byte and
  tick, the magazine, a byte (bit 0 known, bit 1 chamber).
- **Logged**: `took (the gun in hands holstering): slot S's pending gun
  (...), registry id N`; `ignored another weapon switch while holstering
  for`; `still waiting for the gun in hands to be put away (no switch within
  the deadline; ...)`; `switched (the gun in hands holstered)`; `CANCELLED the switch to: ... (why)`; `a
  loaded record: registered`.
- **Checked** (`check_weapon_pickup_026g.py`, `holster`): the command's
  registration and the switch's install, a weapon key ignored, the donor's
  body leaving, the deadline, the death, a rollback to before the command
  and from after the switch back into the window, a defensive refusal at the
  switch and at the command, a pickup over a picked gun; a gun in hands
  asserted on every path.

## How a pickup is installed (patch 85, stage 2a, built, not run in a game)

`rust/patches/src/weapon_pickup.rs` (the records, the decision, the log)
over `vostok/pickup.rs` (the native moves) and `vostok/gun_cook.rs` (the
cooked gun).

- **The record** (`weapon_pickup::Record`, 12 bytes) after the two kit
  indices of each player state (`player_state.rs`, patch 520), written with the
  native byte writer (0x1F3DE0); a record that does not decode (bad bytes, a
  short state) is logged and read as empty. Kept by place of the match
  (its world core): the death sets the place's drop (open with kit and
  slot when it held one of its own two guns; none when it
  held a picked gun, which vanishes, or anything else), a pickup the
  picker's slot's pick and the donor's drop taken, base_player::remove(1)
  the whole record empty (the drop ends with the body, the picks with the
  life), the player's destruction the picks none. Its bytes (28, version
  6): the version, the drop (tag, kit << 2, slot << 4), then for slot 7 and
  slot 10 a byte (0 none, else the recipe's place + 1, kit << 5, slot << 7)
  and the pickup's tick (u32); the pending pickup (8 bytes, "The switch"
  above); for slot 7 and slot 10 the own gun's wear its pick hides (the
  condition's f32 bits, weapon+270h, read at the swap while the world
  still carried it; 0 without a pick). The pick's end gives it back to
  the gun in the slot, whatever gun is there, before remove(1)'s unload
  adds it to the profile item (0x2FD375); a loaded record puts it on the
  hidden own gun (a joiner's own one is made up from the static info).
  (Version 4 had 28 bytes of the own kit's counts, written from each
  game's own objects: the rev41 late joins, below; version 5 had no wear:
  a joiner and a refused restore unloaded 990000 and 1000000 where the
  picker's game unloaded 930000, `the_own_wear_comes_back`.) The
  server reads the native fields from `FIELDS_AT = 2 + Record::BYTES`; for
  a player holding a pick it reads the kit's stacks it does not find (set
  aside) as the kit gives them, so autobuy charges nothing for them.
- **The pickup**, at `player_input::on_input` (0x2D876F; artefact_carry's handler
  calls `weapon_pickup::on_filter` before patch 78 filters the actions):
  the command (`weapon_pickup::command` of +330h); the rule
  (`weapon_pickup::decide`: alive, a gun of its two slots held and pending
  in slot 7 or 10, an open drop (its own place's too), the carry rule: the other
  slot's gun's +5E9h and the kit's modifiers 64 and 25 through
  apply_modifier 0x2D5AE0) first without the gun's handedness; the gun from
  the cache (a cook of that place, kit and slot nobody holds, whatever its
  death's time: a rollback replays a death at another time), or (a death
  this client did not see) cooked
  from the donor's profile, waited for if not in; the rule again with the
  cooked gun's +5E9h; then the install:
  - every check before the first write: the own gun a client weapon in its
    slot, held and pending; the cooked slot a client weapon; its binding
    (+5ACh, +5B0h at most 8, +5B1h below it) and each placed stack there;
  - the gun bound to the world: +4 and +258h the core (player+120h), +0Ch
    the own gun's registry id, +5A0h the own gun's bullet manager, +5F4h 0;
    core+18B4Ch begin[id] = the gun (bind_to_game_core 0x2E30F0 never
    called: it appends);
  - each stack moved, the selected one first, into a slot of the own gun's
    binding that the other slot's gun does not bind, the own stack there
    parked in the cooked slot it came from (two set_items, one reference
    more on each across), else into a free ammunition slot (remove_item
    0x2FC680, set_item 0x2FC620); its +248h the core; the gun's +5ACh
    indices rewritten to the slots, +5B0h the stacks placed, +5B1h 0 (the
    cooked binding saved for the restore);
  - the guns swapped by set_item (the borrowed one into the picker's slot,
    the own one into the cooked slot; both held by one reference more
    across), each owner set by the item's own set_owner (vtable+28h);
  - the switch replayed as tick_active_object 0x2D76D0..0x2D772F does it:
    the own gun's deactivate(1) (client 0x244860), forget_active_object
    0x3919E0 (EAX player+750h, EDX the own gun), held +128h = pending +12Ch
    = the gun, set_user 0x2445E0, initialize 0x2449E0 (binds +538h), the
    magazine (+5E5h, the chamber +5F1h) and the reserve (the retained
    stack's +260h = the capacity +5E4h), activate(1) 0x244610.
- **The restore** (`vostok::pickup::restore`): everything back as cooked
  (the gun's saved +4, +0Ch, +258h, +5A0h, its stacks back in the cooked
  inventory and the own parked stacks back in their slots, +5ACh, +5B0h,
  +5B1h as cooked, the own gun in its slot and its registry entry); the
  held object is left as it is. At base_player::remove(1) (`player_life.rs`,
  patch 519; flag 0, a snapshot's same-kit removal, is left alone) remove
  then deactivates the picked gun itself and unloads the own loadout into
  the profile; at the player's destruction (`player.destroy`) the
  destructor sees the own gun.
- **A loaded record** (rollback, late join, resync): in `player_state.rs`,
  before the native readers, each weapon slot is made what the record says:
  a picked gun the record does not name is restored and its gun put back
  in its body's drop (a rollback undoing the pickup); a pick the record
  names and the slot lacks is installed without the switch (its gun the
  one let go, else an untaken drop's of the same recipe, else cooked from
  the recipe's profile kit slot and waited for; no weapon call, held left:
  0x2DB62B deactivates the old held object and set_users the new one when
  they differ, and the inventory reader then finds the slots and the users
  as the snapshot has them).
- **The crate**: `pickup.can_use` 0x2F809C and `pickup.use_hint` 0x2F80E4
  (before check_resupply's `mov ecx,[eax+10Ch]`): a borrowed stack below its
  refill exits to "available" (0x2F80B3, 0x2F8116); else ECX is a 188h
  view of the inventory with the own gun in its slot and the own parked
  stacks where the borrowed ones are (a free slot's empty), the loadout the
  profile names (what check_weapon_pickup.py proves check_resupply and
  resupply_from_profile read). `pickup.resupply` 0x2F81B8 and
  `pickup.client_resupply` 0x2954EF (before resupply_from_profile's
  inventory): the borrowed gun's loaded stack (its +538h) to
  `weapon_pickup::crate_refill`: the weapon slot's bags, those of each
  slot the parked own gun binds (its +5ACh, the picker's slot indices),
  the kit's allowance there (profile +98h + kit x 704h + 4 x slot +2, none
  for an item FFFFh or an allowance 0, as resupply_from_profile
  0x2FDD56..0x2FDD71) in bags of the own ammunition (the own stack there,
  parked where a borrowed one is), in whole clips of the borrowed
  ammunition, less the gun's magazine and chamber, never lowered, free;
  its other stacks left; each config's `parameters/clip_size` and
  `parameters/required_bags` (integers; the stack's dictionary entry
  +25Ch, its config +114h, the root +108h; the lobby's
  process_default_relocate_item 0x289EB2..0x289EF3 reads the same); the
  real inventory's weight marked, EAX the view (the own stacks set aside
  are as the kit gives them, so the native refill charges nothing for
  them). Logged: `place
  P crate: the weapon slot's own ammo: slot S, the kit's N of ammo O (clip
  C/B) = bags` for each, then `place P crate: slot S ammo A before ->
  after; the weapon slot's bags = total (clip C/B) less in-gun` for the
  loaded stack and `(not the gun's loaded stack: left)` for the others.
- **The copies' lifetime: keep and reuse** (the owner, 2026-11-01, after
  83Lb41 crashed on a bullet whose gun we had freed: a bullet keeps raw
  pointers to its weapon item and ammunition, +0Ch and +40h, 0x32BDAE, and
  writes the weapon's slot and ammunition ordinal at each capture,
  0x32C0B5/0x32C0EE; the engine never expects a weapon to die while its
  player lives). A copy that was ever registered or in hands is never freed
  mid-match: only when its last holder is destroyed (its departure, the
  match's end). An idle one (let go, or back in a drop whose body left) is
  the drop's gun of the next death that drops its recipe, cooked from the
  same player (no cook; the switch grants that death's magazine and the
  reserve): its donor's next death with the same kit and slot, or the death
  of a player holding a pick of it. One it held last that lies in another
  body's drop when its holder leaves is that drop's (its body's player its
  holder now), not freed. A copy
  never registered nor in hands (an untaken drop) is kept 10 s after its
  drop ended (the place's next death; past any rollback) for its recipe's
  next drop, at most 32 ("Kept copies"). No timed free remains.
- **A bullet's record after a swap** (the 85a crash, 2026-11-01, proven
  from a full heap dump): a record names its weapon by its shooter's slot
  and the ammo's ordinal (bullet::serialize 0x32C0B5, 0x32C0EE); the loader
  takes the gun now in that slot (0x32BDA1) and its ammo by the ordinal
  (0x2E2750). The quiet byte (+80h) was written only for an ammo of more
  than one pellet (0x32C148) and read only for the loading gun's such ammo
  (0x32BE15): a rifle's bullets in flight across a swap to a shotgun
  (+44h = 10) were read one byte out of step, then a slot of 0 (a helmet)
  and an ordinal of 16 into a null table. Now (patch 495, `bullet_flight`)
  the byte is always written and read, and an ordinal at or past the loading gun's ammo
  count is that count, its own none (+53Ch). A record is one byte longer
  for a one-pellet ammo; the server keeps the bullets' section opaque.
- **A record whose slot is empty** (the 0x2E2753 crash, rev62,
  2026-11-17): the slot a record names is the gun's own (+254h) at the
  save, so a bullet in flight when a swap moved its gun into a cooked
  inventory names that inventory's slot (the donor's 10), which the shooter
  may have empty; the loader read a null gun. `loads_bullet` (asked before each
  record by patch 496's load, 0x321C50) looked the record's shooter up as the loader
  does (the engine's get_player, 0x1F7660) and passed a record with no gun
  in its slot over (69 bytes, no bullet made, a log line). That game then
  lacked one bullet the others had until it landed, so its world hash might
  differ for that while (a resync). Since the bullets are rows of the match's
  state (`bullet_flight.md`), a bullet holds its gun's config since its shot
  and flies by it whatever its shooter's slot holds later; a world names it
  by the slot it was shot from, and a game that reads it there binds it to
  the gun that slot holds then, or ends it when the slot has none
  (`lost_gun`'s log line). The gun itself outlives its bullets: a
  copy once in hands is kept until its holder is destroyed; a bullet's shell
  names a live copy, and one of a gun that is destroyed is over.
- **The bound** (the owner's): 20 places x 3 kits x 2 weapon slots = 120
  recipes at most (40..60 in practice); another copy of a recipe only while
  all of its copies are in use, at most 60 at once (two held a player, one
  drop a body): 180 kept at most; `TICKETS` = 192, so a pickup is never
  refused for want of a ticket. About 9.5 MiB of the survarium arena (32 MiB,
  0x1E8D67) at 180 copies; a diagnostics build logs the survarium and ai
  arenas' allocated bytes (0xE5270) and the copies kept at a match's load,
  each cook, and the last copy's free (with dump_statistics(0) 0xE1370).
  The profile copy stays with its inventory: the inventory cook builds the
  items from its item records (0x2C764C), so it is not freed earlier. The
  weapon cook alone (46h) is not enough: the install moves the gun's
  ammunition stacks, which the inventory cook makes.
- **For stage 2b**: `borrowing(thread, player)`; the death's body (player
  object and life) kept with the place's record (below).
- **Checked**: `check_weapon_pickup_026g.py` (Unicorn, the built exe, the
  game's own set_item, remove_item and set_owner; the switch's calls and
  the byte writer recorded): the records written at a death and read back;
  a rifle for a held pistol taken; a second double-handed gun refused, then
  taken with modifier 25; a gun held in slot 10 refused with modifier 64
  (the game's apply_modifier); a second command, a
  command after the donor's remove(1) refused with nothing changed, one 60 s
  after the death with the body there taken; the pickup's slots (the
  borrowed stack in the own gun's slot 8, the own stack parked), owners,
  references, bindings, switch calls, magazine and reserve; the crate's
  view, its "available" exits and its refill with real configs (90 rounds
  of 7N10 in the slot, 3 bags: a PKP's 7N13 100 - 18 = 82; 4 bags 182; 1
  bag none; the same ammunition 72; no storage charged, never lowered, the
  line logged) at both finish_use sites; a loaded record without
  and with the borrow; remove(0) and remove(1) (the own ammunition back);
  a record that does not decode; a lent gun kept past its body's end and
  kept after it was given back until its holder's destruction; no branch
  into the new spans.
  `check_artefact_carry_026g.py` (the composed filter), cargo test and
  clippy of `client-patches/rust`, `weapon-pickup`, `survarium`,
  `match-server`, `session`.
- **Risks, not covered**: the native weapon calls (deactivate, set_user,
  initialize, activate, forget) are recorded, not run; a cooked gun's
  inventory item header names the donor's place and kit in snapshots (the
  inventory reader was not traced for it); a client whose cook failed, or
  whose wait was refused (a pickup in the tick after its players were made,
  a replay's key frame), refuses a pickup the others accept and then
  differs.

## How the local client offers and sends a pickup (patch 85, stage 2b, built, not run in a game)

`rust/patches/src/weapon_pickup.rs` (`ragdoll_gun`, `aim`, `on_input_end`)
over `vostok/pickup.rs` (`drawn_gun`, `gun_name`) and `vostok/ui.rs`
(`GameWorldUi::translate`, `places`). Nothing a match computes.

- **The ragdoll's gun** (`carry.weapon` 0x2477C8, mt_draw before the held
  item's draw; artefact_carry's on_weapon calls `ragdoll_gun` for a dead
  player): a borrowed gun on its dead holder, and the gun of a taken drop on
  the body whose death this client saw last at that place (player object and
  spawn time +328h, kept with the place's record, not synced), are hidden
  as patch 78 hides a carrier's (out of the scene, the native draw skipped;
  native on_hide gets them back). For an open drop the gun's pose is kept by
  place (a Lock: mt_draw may run in tasks): the site's transform (EAX, row
  vectors) and its cooked gun's model box. Nothing of the body's own
  objects is read on the draw path (83b and 83c froze reading the body's
  model chain there about 0.2 s after a death): the box is read once, on
  the logic thread, when the cook is logged made (`after_move`), from the
  cooked gun, whose model is the same resource (weapon+1810h, set by
  load_weapon 0x243A9A at the weapon's cook, 0x24B0DC -> +108h the render
  reference -> +0 its skeleton instance -> +62B4h its resource -> +108h, 6
  f32, turned by Y(pi): [-maxx, miny, -maxz] .. [-minx, maxy, -minz];
  refused when not finite, inverted or a side over 4 m). Eight gun models
  of the data (A-545, AK-74U, AKMN, IZh-27, Mosin, TOZ-34, TOZ-122, Vepr)
  had the exporter's default box, +-1 m, so their target was a 2 m cube
  (83f41: "too big", offered off the gun); the content edit list
  `weapon-boxes-1.json` gives them their vertices' box (the skinned
  vertices are on the GPU only: the game has no other box of them). A new
  drop's box is logged once by the viewer: `place P: the gun box of place
  T at (x, y, z), half sizes (a, b, c) mm`, world, along its own axes.
- **The prompt** (artefact_carry's on_hud at `player_icons.update_start`,
  after patch 78's own targets): for each kept pose, the eye's (player+44Ch:
  position m[12..14], forward m[8..10]) 2.2 m segment into the box padded by
  15 cm (the box's frame from the transform's rows, taken as orthogonal);
  the nearest whose drop a pickup would take now (the body still the
  drop's, the drop open, its cook made here, `decide` with the carry rules
  yes) and with patch 78's ray (group
  0x24, mask 2) clear up to it, and a place the server allows
  (`weapon_pickup::allowed` with match_options +577B5h). The hud is told
  `root.show_artefact_offer("st_weapon_pick_up", name)`: the name key from
  the cooked gun's dictionary entry (+114h its config holder, +108h the root,
  ui_desc/text_descriptions/name, each table's key asked first:
  engine_cfg_child reads past the end for a missing one), translated by the
  game's text translator (0x1FF0F0); `Pick up %1$s ({USE})`, `{USE}` the
  bound key (the localizer's), `%1$s` the name (the movie's
  `LocalizationData.format`). The target is remembered for Use. First of
  all (when any drop is seen) the game's use scan (`use_scan::detect`, the
  Rust detect_usable_object): an object Use takes now there means no prompt
  and no target (`use_scan::rule::use_owner`).
  Each kept pose's verdict is logged once per drop body and kind of
  verdict (a refusal by its reason; never per frame, and a viewer turning
  to and from a drop says each once; the last 4 bodies of a place are
  remembered, with the box line at a body's first verdict):
  `pickup: place P sees the gun of place T: offered`, or `out of reach (2.2 m)` (the box's centre farther than the
  reach and its padded half diagonal), `in reach, not aimed at its box`,
  `not offered, no line of sight`, `already taken`, `no drop in its
  record`, `the body drawn is not its drop's`, `its gun not made on this
  client`, or the carry rule's refusal with `held <slot> <its gun's
  handedness>, other <the other slot's gun's>, gun <the drop's>, rule <the
  kit's>`.
- **The pickup's log**: after `took`, `place P pickup: the donor's magazine
  M, chamber C` (or a full magazine, the donor's gun not there) and a line
  for each borrowed stack placed: `slot S ammo A x N (cooked slot F); own
  ammo O x K parked` (or `no own stack there`).
- **The command** (artefact_carry's on_input_end at `input_builder.end`,
  after patch 78's chord step): on Use's down edge while a gun is the
  prompt's and the input has no carry command, the mask becomes
  `weapon_pickup::encode(actions, target)` when `weapon_pickup::sane`
  passes it (the server's check: a place of the match); the press
  then stays the pickup's (Use cleared) until Use is let go. Logged:
  `pickup: place P sends a pickup of the gun of place T`.
- **The text**: `st_weapon_pick_up` in the ten `localization/*.tsv`;
  `scripts/content-edit/weapon-pickup-hint-1.json` maps it into
  `hud_strings`; the hud movie's `show_artefact_offer(key, value = "")`
  shows `LocalizationData.format(key, value)`. An older hud movie (one
  argument) refuses the two-argument call: the prompt is then not shown,
  the pickup by Use still works.
- **Checked**: `check_weapon_pickup_026g.py` (Unicorn, the built exe): the
  donor's gun drawn on its ragdoll is offered to the picker looking at it
  with its translated name; Use's press becomes the pickup command, held it
  stays off the game; the command played takes it, its gun is then out of
  the scene and the prompt gone; no prompt looking away, beyond 2.2 m,
  behind a wall, a second double-handed gun, modifier 64 with the gun in
  slot 10 or a place the match lacks; offered 60 s after the death, gone
  with the body's remove(1); the 15 cm padding. Unit tests of the segment test and the press.
  `check_artefact_carry_026g.py`, `check_ragdoll_026g.py`,
  `check_blackout_026g.py` (the composed handlers),
  `check_localization_026g.py`, the carry Ruffle harness
  (`scripts/artefact-carry/check.sh`) on the rebuilt hud movie.

## The hands' animation tree (2026-12-05)

The engine's animation needs, after every load, the object in a player's hands to be one of the
objects its mixing tree animates. set_object_transform (0x39F690) and get_object_transform (0x39F360)
find an object's holder with a plain search (find_object_holder 0x392530) that returns the end when
there is none: tick_animations' write of the hands' transform each tick (0x2D902A, an identity from
0x33390) then lands 64 bytes past the holders, over the tree's first animation state and node, and a
read copies 64 bytes from there (the live 0x648efcd0, read of 0 at 0x3B19B2, `arms-race.md`).

- **A world's tree** is bound by the game: base_player::deserialize calls resolve_links (0x395690,
  at 0x2DB882) when its fifth argument is set, which is the history item's +C0BB9h, set by
  game_state_history_item::deserialize (0x325134) and cleared by clear_buffers (0x324BCB): an item
  read from a world. resolve_links binds every holder (+80h, by its role +84h), every node's posed
  object (+30h, by +5Dh) and its time and weight drivers (+8h/+0Ch by +5Eh, +10h/+14h by +5Fh)
  through base_player's resolvers: role 0 the player, else the held object (0x2D7D90), the drivers
  from the held object's vtable +8Ch and +90h (0x2D7D00, 0x2D7D40). It also re-resolves the clips,
  thresholds and clip times, which a local tree does not need.
- **A rollback's tree** (an item of this game's own) is not bound: capture_state (0x395AF0) cloned
  it with the objects' addresses, deserialize_state (0x395B50) restores the clone. Stock never needs
  more: a registry id names one object for the match. Patch 85 makes the reserved ids name copies,
  and a load installs the copy its rules give: the one its pick had ([`Served`], the latest two
  picks), else the first idle copy of the recipe, else a fresh cook. So the held copy can differ
  from the one the history's tree names: a respawn retaking its own copy (the live crash), a copy
  another place took within the history's reach and whose player state is read after (places are
  read in order), a copy's third pick, a stray copy, no idle copy. In each the tree animated a copy
  nobody holds (no user), and the hands' transform went past its holders.
- **The bind** (`weapon_pickup::on_animation_restored`, called by `player_state.rs` once the tree and the held
  object are read, before that is activated), for a tree of this game's own, by what it
  has of the hands against the held object:
  - the held object is one of its holders (or nothing is held and it names nothing): untouched;
  - another object, or 0, in its holders of the hands' role: bound as resolve_links binds a world's,
    by role: every holder of the hands' role and every node posing the hands (+30h) set to the held
    object, every time and weight driver (+8h/+0Ch, +10h/+14h; FFh none) to what the held object's
    vtable +8Ch and +90h give for its role ({0, 0} for role 0), as base_player's resolvers call them
    (the weapon's 0x2E4300: role 1 its core's user, 2 and 3 the gun's recoil drivers, 4 and up a part
    of its core, +278h + 18h x role, 0x340BC0; 0x2E4380: the gun's shake). No clip, threshold or
    time is touched. Pointers only, never in a world: every game computes the same;
  - nothing in hands while the tree names an object for them: a reinstall refused
    (LoadedNotInstalled: no copy had or made in time, an install refused, a record that does not
    decode), whose reserved registry entry the restore emptied. Left as restored and logged: the
    per-tick write of the hands' transform skips an empty hand (0x2D9030), the game is out of step as
    the log of the refusal says, and a resync's world (bound by resolve_links) repairs it;
  - a held object of a class without a gun's drivers: left as restored and logged. Only the client
    weapon (0xA04174) and the weapon core (0xA11094) have the getters 0x2E4300 / 0x2E4380 at +8Ch /
    +90h (the exe's only two vtables holding them); another class's slots are other functions (the
    battery's +90h is an int3), and only guns' copies change under a registry id;
  - a held gun and no holder of the hands' role at all: while it is animated (+0Dh, tested at
    0x2D9034) its transform would be written past the holders. A load of this game's own never makes
    it (the held id it reads was saved with that tree: no hands in the tree, no held object), so the
    game stops with a log line rather than write there; not animated, nothing is written: logged.
- **Pick history** (`Served`) no longer keeps the engine safe; it keeps the copy every client
  that did not roll back has (rev47's 0x5bfde2e7: another copy split the clients).
- 83Lb41's three crashes (2026-11-01, 0x298252: a weapon sound event read a cleared user's +116h,
  each after a rollback re-installed a replacement pickup's old gun, before any pick history): a
  re-installed copy that was not the history tree's left the tree animating a copy with no user,
  which fits; the route from the tree's events to that copy's sound handler is not traced and the
  dumps had no heap: likely the same class, not proven.
- Checked in `check_arms_race_026g.py` (Unicorn, the reconcile and the hook run whole over
  made-up trees): after each load the held gun is the tree's (the game's own find_object_holder
  finds it, every driver is what the held gun's own vtable gives) for a copy's third pick, a handover
  read in place order, a hands holder of 0, a fresh cook; a refused reinstall (empty hands) goes on
  with the tree untouched; a world's tree is left to resolve_links; a held battery is left alone (no
  driver called); a held gun with no hands holder stops the game when animated and goes on when not. The held object is read through the registry as the reader does. Without the hook
  the binding cases fail. Not run in a game.

## The facts the install was built from (read in the exe)

- **Snapshot record.** A 12-byte record (`weapon_pickup::Record`) after the
  two kit indices of each player's state: written at 0x2DAF70
  (`base_player::serialize`, thiscall `ret 10h`; EBX the player, ESI the
  writer), read at 0x2DB4CF (`deserialize`, `ret 1Ch`; EBX the player, ESI the
  reader) before the held/pending IDs (0x2DB626, 0x2DB796) and the inventory
  (0x2DB7D8). The history capture (0x3218E0), the wire writer (0x324BE0), the
  hash (0x3251D7), rollback (0x2D2AA0) and the 0xE8 load all go through them.
  The server's `players.rs`/`motion.rs` parse `2 + 4 x items`: they shift by
  the record (`PlayerState::head_len`, `read`, `state_bytes`, `motion.rs`).
- **The switch.** No native call switches at once: `tick_active_object`
  0x2D7650 does it over ticks once the hide animation ends. Replay its steps
  through the objects' vtables at `player_input::on_input` (0x2D876F): old +1Ch(1)
  deactivate, `forget_active_object` 0x3919E0, held = pending = new, new
  +10h(player) set_user, +14h initialize, +18h(1) activate.
- **What a cooked gun lacks**: active+4 and +258h (the core), the
  registry ID +0Ch (a reserved one of its own, above: core+18B4Ch is a fixed
  buffer_vector, `bind_to_game_core` 0x2E30F0 would append), and +5A0h, the
  bullet manager (set only by 0x2D7570 for roster weapons; `instant_fire`
  passes it to `emit_bullet` 0x322830: zero crashes the first shot). Clear
  +5F4h (load on initialize) to keep the magazine.
- **Ammo** binds by the config's (weapon, ammo) pairs to any of slots 8, 9,
  11, 12, 19..22 (0x2C7855..0x2C79E5), absolute indices at +5ACh into the
  owner inventory; use free slots or the encoded external offset
  (`check_weapon_pickup.py`).
- **Inventory set** 0x2FC620 adds a reference to the new item and releases
  the old: add one to the outgoing first.
- **Death**: `on_player_death` (0x2D77C0, client 0x1F28E0, thiscall, now at
  [esp+4]; called at 0x2DAA87 at that tick's player+324h) changes no slot;
  `base_player::remove` 0x2DA790(1) unloads into the profile: put the own gun
  back at its entry.
- **Crate**: `resupply_from_profile` 0x2FDC10 (stdcall inventory, profile,
  kit; called at 0x2F81C1 and by the client at 0x2954F8) and `check_resupply`
  0x2FDF50 (AL kit; 0x2F80AA, 0x2F80F2) read only slots +10Ch..+167h and
  write +184h: hand them a copy of the inventory with the own items in place
  of the borrowed ones, then set the borrowed stack (+260h) to the capacity
  (+5E4h). A slot the profile names must hold an item (no null check).
- **The prompt**: `artefact_carry::on_hud` (site `player_icons.update_start`)
  and `root.show_artefact_offer`; a key `st_weapon_pick_up` = `Pick up %1$s
  ({USE})` in the ten `localization/*.tsv` and an edit list for hud_strings;
  the gun's name from its dictionary entry (`ui_desc/text_descriptions/name`).
- **The gun on the ragdoll**: `carry.weapon` (0x2477C8; EAX its world
  transform) and the cooked gun's model box (weapon+1810h -> +108h -> +0 ->
  +62B4h -> +108h, 6 f32, turned by Y(pi)); hide a taken one there as patch
  78 hides a carrier's gun.

## The instance: one gun cooked at each death (patch 85, stage 1, built, not run in a game)

The owner's pick (2026-10-31): one cooked gun per death; no hold of the
simulation ("don't overcomplicate": the cook takes milliseconds, walking to
the body seconds), a plain wait in the rare case it is not in. The kit-load
spares of the spike are gone. `rust/patches/src/weapon_pickup.rs` (the
policy, the cache, the log) over `vostok/gun_cook.rs` (the cook).

- **The cook.** At the death (`player_life.rs`, patch 519, on every client
  at the same tick; `weapon_pickup::died` comes first), when the held active object (+128h) is a client weapon
  (vtable 0xA04174) whose inventory item (+10h) is in slot 7 or 10, a copy
  of the record's recipe for that slot (`Record::death_drop`: the gun
  picked into it, else its own), cooked from the recipe's place: one
  query (`query_resources` 0xE5B60) of one request, the player cook's own
  {"inventory" 0x9FD55C, 41h}, its user data an inventory variant (vtable
  0x9FD808, type 0x205C60) and a recipe as the player cook fills it
  (0x20284C..0x2028A6): a deep copy of the player's profile (+6B8h) whose
  kit (+115h) keeps that weapon slot and the ammunition slots 8, 9, 11, 12,
  19..22 (the others FFFFh), the dictionary game+53A4h, the spatial tree
  match+130h (game_world+4D4Ch), the game world (+F474h), the seed
  options+577B0h, flag 0. The inventory cook makes the weapon and the
  ammunition its config binds; nothing of it is bound to the world, so
  nothing a match computes changes (no `simulation_changes` row).
- **Inside the tick, harmlessly.** `query_resources` (0.10b
  `resources_manager::query_resources_impl`) translates the inventory query
  at once (inventory_cook::translate_query, which reads only our profile copy
  and recipe and queries the weapon and ammunition with a parent) and may
  finish synchronously; it runs no other query's callback (that is
  `dispatch_callbacks`'). Our completion only records its result; no lock of
  ours is held across the query.
- **The completion.** A boost member callback made by the game
  (0x27D280, as late join's query_players makes its own): manager 0xA09374
  | 1, invoker 0x202300, which calls the member thiscall with ECX = the
  object (our ticket's number) and the queries_result pushed. The member is
  `gun_cook::cooked_entry`, a naked thiscall entry that aligns the stack
  (as RUST_THISCALL) and calls `cooked_shim`: one reference to the result's
  inventory kept (count 1 checked), the recipe freed. It runs where the game
  dispatches the querying thread's callbacks: between frames, or in a wait.
- **The cache, by donor body**: a death's copy is its body's drop; a
  rollback that replays the death finds it and cooks nothing. Each entry owns a ticket of
  `gun_cook` (192): dropping it gives back the inventory and the profile copy;
  a cook still running is abandoned and its completion frees everything.
  Freed only as "The copies' lifetime" above says: an untaken drop's
  with its body's or (kept) its donor's destruction (`player.destroy`
  0x1F2100), past the kept bound or for a cook's ticket ("Kept copies");
  a copy ever registered or in hands with its last holder's
  destruction (its departure; every player at the match's teardown). A
  holder's inventory keeps its own native reference.
- **The wait** (`wait_for`, for the pickup's tick and a loaded record): when the cook
  is not in, the game's `dispatch_callbacks` (0xE5AB0) runs until it is,
  query_resources_and_wait's loop (0xE5C20); at most 2 s, then refused
  (logged). The callbacks it runs are those of every query the logic thread
  made: our other guns' (harmless), the UI's and sounds' (not the
  simulation's), and a late joiner's. **That one must not run in a tick**:
  its completion (late join's query_completed -> lj_complete -> install)
  binds the newcomer's slot, puts its objects in front of the saved states'
  game-objects bytes and renumbers the animation tables, "between simulation
  updates" (late_join_install_026g.c). It comes only after its players are
  made, each by a player cook's completion (0x202DD0, the next dispatch at
  the earliest). So `player_cook.ready` marks "a player was made" and the
  frame's `after_move` clears it (a frame's own dispatch lies between); a
  wait while it is marked does not dispatch and refuses (logged). A true
  deferral would need the late join's C completion to look at it: not done.
  The mark is any player made (a match's own kit players too), so it is up
  from a joiner's player cooks (inside its 0xE4 load) until the first
  game_world::tick after on_match_ready's set_match (0x27AB6E) reaches the
  join 0x1F7C3C. A frozen move does not keep it (both early-outs of the
  move call, 0x1F7C24 and 0x1F7C2D, jump to that join; the freeze is checked
  inside move, 0x2D2E4A), but nothing orders such a tick before the 0xE8:
  an 0xE8 handled in the frame of the last player cook (a server answering
  0xDA at once, a replay's first key frame) found the mark up, and a record
  naming a gun this client never cooked was refused and logged "NOT
  installed": that client then differed.
- **A loaded world** (a late join, a resync; follow-up of 2026-11-01): the
  guns its records name are cooked before the world is installed, never in
  its load. Patch 87's sites (`world_load.unpacked` 0x27C0D0,
  `world_load.raw` 0x27C0FF: process_dynamic_match_info before
  game_world_core::deserialize 0x2D0B70, a network handler outside any tick
  and any load) call `weapon_pickup::before_world_load` once the world
  parses: each player state's record (its bytes 2..50, `world_frame`'s
  `Frame::states`) names its picks and its pending pickup; a pick the
  place's player holds (or has pending) as named is kept by the reader; for
  each recipe, as many copies as the rest name, less its idle copies (in a
  drop or let go), are cooked from the recipe's place's player of its kit
  (the client's match's place table, `NetworkClient::kit_player`; else
  get_active_player 0x27A9C0) and waited for. That wait is
  not refused on the mark: here the game's own frame dispatch could have
  run every callback, a late join's install among them (it then binds its
  slot before the world is installed, between simulation updates); the game
  itself dispatches in a network handler (process_static_match_info
  0x27BEE7 loops on 0xE5AB0). The record's reader (in `player_state.rs`) then takes each named gun from what this
  client has: the copy the picker let go, else a drop's of the recipe (one
  cooked here among them), else any copy of the recipe let go, and never
  waits for one. Only a load with no such site before it (a replay's key
  frame, 0x1EE377) or a cook that failed here cooks at the reader and waits
  there, refused on the mark as before. A loaded world's gun nobody holds
  is freed at the next frame, or at its donor's destruction.
- **The log** (`srp_patches.log`, each line with the process id): `pickup:
  asked for the gun of place P kit K slot S (death at T ms): address space A
  MiB`; at the next frame `cook of ...: made, inventory 0x..., N ms after it
  was asked for (the death), address space A -> B MiB` or `FAILED`; a wait:
  `pickup: waited W ms for the gun of place P kit K slot S: made` or why not.
  `death hook: place P life L at T ms` and `its body left the world: ...` are
  said once for each death and removal: a rollback runs both hooks again at
  each tick it simulates again (the owner's log of 2026-11-09: 13 064 and
  7 977 such lines in its last 3 MB). Once a life (2026-11-21): keyed by the
  time as well, a rollback that replays the removal at other ticks said it
  again at each (a local match of 2026-11-21: 106 lines for one respawn).
- **Checked:** `check_weapon_pickup_026g.py` (Unicorn) runs the death, the
  frame's step and the destruction of the built exe with the game's own
  profile code, match_options, boost binder and invoker: the query and its
  recipe and profile copy, a replayed death, no gun, the completion through
  the game's invoker, the body's end (remove(1)) and the next frame, an empty result, a donor destroyed
  while its gun cooks; every allocation freed once; a dead holder's picked
  gun dropped (`death_drop`: its copy of the pick's recipe, the ragdoll
  and the box, C taking it, the slot-7 variant, an own gun unchanged, a
  late joiner, and the owner's A -> B -> A -> C chain with rollbacks and
  late joiners, two copies in all); a drop lasting (`linger`: taken after
  the respawn with a full magazine, rollbacks across the respawn, into the
  holster and undoing the pickup; replaced by the next death, the old copy
  freed past the margin, a rollback across that death; a late join after
  the respawn; a departed player's drop staying and refused, in the holster
  too; `one_tick`: a leave through the rule's on_player_left_match and
  player::remove and a pickup in one tick, a death and a pickup both ways).
  `check_artefact_carry_026g.py`
  and `check_ragdoll_026g.py` (the composed handlers), `check_engine_026g.py`,
  cargo test and clippy of `client-patches/rust`. No new site
  (player_cook.query removed).

What a cooked gun holds and shares (from the spike's reading of the cooks):

### What a cooked gun holds, and what it shares

From the cooks' constructors in the exe (each cook: +8 its class, +0Ch its
reuse policy; 1 is looked up by name in the resource registry,
`query_result::consider_with_name_registry` 0x108A00; 0 is made anew for each
query):

- **Made per cooked gun:** the inventory (41h, inventory_cook 0x2C716A), each
  weapon (46h, weapon_core_cook 0x30A7FA), its state objects (12Ch..141h),
  each ammo stack (48h, items_cook 0x31F2DA), and the model *instances*: the
  pose and bones (skeleton_model_instance 10h, skeleton_render_model_instance
  15h, static 0Fh, 14h) and material_effects_instance (0Eh).
- **Shared by name:** the meshes (render_model_cook, ctor 0x1231C0 writes
  reuse 1), skeleton_combined_model (17h), materials (1Eh), skeletons and
  animations (2Ch..32h, 200h, 202h), configs (binary_config 1Fh, 205h;
  item_config 43h), sounds (27h, 28h), texture options (34h). A material is
  shared, so its textures load once.
- **Camouflage and decals:** the baker (camouflage_decal_baker_cook 6Ch) is
  asked per instance, but patch 70's bake cache answers a second query of the
  same baked texture with the texture already held (count +1, no bake, no
  load; `baked-textures.md`). So a cooked painted gun shares its baked
  textures.
- **Expected:** a cooked gun costs the per-instance objects (weapon, states, pose,
  ammo) and not the mesh or textures. The cook's log measures it.

## Revision 42 resyncs: records surviving their owners (2026-11-02)

The reported first match of rambalbi, `0x30e6dd21` (15:39:38–15:55:05 UTC),
had 78 out-of-sync resyncs across 17 places; his place 11 had six. Several
groups disagreed from the same tick (six places from about 400550 ms).
Victorianbeauty's place 2 in `0x17dde519` had eight resyncs, with a final
round trip of 9 ms. The profile selector appearing was a resync symptom.

The saved equal-tick worlds of `0x30e6dd21` and `0x67ea552c` isolate the
difference to the pickup record: state offsets 3 and 30, its drop tag and
recipe. At 100550–100950 ms in the former, rambalbi's own world has no drop
for place 11; the accepted world has an open, detached slot-7 gun of place
11, kit 0. All other bytes agree. This also occurs at later joins. At
3750 ms, before combat, clients already disagree over several places'
drop recipes (kit 0, 1 or 2).

Victorianbeauty's own rejected worlds in `0x17dde519` have the same
two-byte difference: at 36250–36700 ms and 38100 ms, the accepted world
has a detached slot-7 drop of place 8, kit 1, and his world has none.
At 38700 ms the difference moves to newly joined place 9's drop, and at
54550 ms to place 10's. Other saved pairs also have broader differences;
this finding isolates the stale-drop failures, not every disagreement.

`on_destroy` used to clear only `picks`, leaving the drop and body in
`RECORDS`. Its `WorldKey` is the native core's address, which does not
identify a new allocation at that address. Proven with the built patch
under Unicorn: a death, respawn, destruction, then a new player and world
at the same addresses saves the old drop; a fresh client saves none.
This mechanism matches the live stale-drop differences. The server logs
and snapshots do not contain the clients' native addresses.

Destruction now forgets the whole place record for that world. Respawn
and departure still use `on_remove` and retain their drop. The regression
`a_destroyed_places_record_does_not_reach_the_next_match` runs those hooks,
including serialization, and checks that address reuse starts empty.
The fix requires a client release; the live observations alone do not
prove every reported close-range frame stall has this cause.

## 83b's and 83c's freeze (2026-10-31, fixed in 83f)

The test builds keep the name they had while this was patch 83 (main took 83 for the HUD options in
rev40; the pickup is now patch 85). 83b and 83c froze about 0.2 s after a death whose cook was in
flight: 83c's per-step trace (removed in 83f) ended each time at `ragdoll_gun: place N, drawn_gun
reading`, on the draw path (`carry.weapon`), which walked the dead body's own gun model chain
(weapon+1810h -> +108h -> +0 -> +62B4h -> +108h) every frame while the body went to ragdoll. 83f
reads the box once from the cooked gun on the logic thread (above) and takes only the site's
transform there. (The 704-byte allocator's out of memory 19.6 min later in 83b's log is the network
match client's packet pool, `match_client_impl` 0x385910, filling while the game was frozen: a
symptom.)

A frozen game's backtrace (winedbg) shows arena addresses (the `.srpx` arena at 0xA42D000). The
block is the one `python link_026g.py` prints whose VA and size hold it; it prints only global
symbols (`--symbols`), so for the function link the arena again (the same sources give the same
bytes: compare its SHA-256 with the release's record) and take the nearest symbol below, locals too:

    cd srp-026g/client-patches && nix develop .. --command python -c "import sys, link_026g as l, \
    patch_026g as b; x = l.link(b.ARENA, b.ARENA_VA, b.ARENA_LIMIT); a = int(sys.argv[1], 16); \
    v, n, h, _ = max(s for s in ((v, n, h, g) for n, v, h, g in x.every) if s[0] <= a); \
    print(hex(v), n, h, '+%#x' % (a - v))" 0xA457123

(SRP_026G_EXE set; the names are Rust's v0 mangling: `rustfilt` or `c++filt` reads them.) The
exe's own addresses: `tools/re-kit/v026g/lookup.py`.
