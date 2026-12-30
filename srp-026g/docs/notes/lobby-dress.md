# The lobby's character draws the kit shown (patch 300)

The owner, 2026-12-05: switching one armour piece means "having to wait for ~200ms and a freeze",
the idle animation starts over, "I expect immediate results when I switch armor", and "an item
that is not rendered anywhere (medkit, other items) shouldn't affect anything". The design is
`lobby-view.md` (section 5, stage 1); this note says what is built.

## What the stock lobby does for one piece

Proven in the code (`client-patches/README.md`, patch 300; `client_patch.md` §3.45):

1. The movie's drop calls relocate_item (0x288D60), which sends `46 00` through move_item
   (0x2706F0). The lobby link sends only when it is ticked, every 500 ms
   (network_client::tick 0x27B3B9: `now >= [0x2260AE4] + 1F4h`): 0..500 ms, 250 on average.
2. The server answers with the account (`87`); the lobby's refresh (on_profile_changed 0x222330,
   its only caller for the lobby's own character, 0x222A42) calls
   lobby_character::setup_profile (0x284B10) with the account's kit.
3. setup_profile asks for a whole new player (query class 54h, `default.player`): its config,
   its inventory, and its look, which 0.26g makes as **one combined skin** of every piece and the
   head (profile_skin_visual_cook 0x204560, skeleton_combined_model_cook 0x127E50..0x128C00: each
   part's mesh read and made again, its materials, its camouflage and decal bakes). So one piece
   costs a whole new skin; there is no model of one piece to swap.
4. on_player_ready (0x284F20) takes the shown player out of the world (vtable +24h, +28h), lets
   it go and spawns the new one (+1Ch, +20h). The idle lives in the player's animation player
   (+750h, its mixing tree +E850h): the new player's starts from nothing.

The owner's own logs (patch 48's "lobby character's player made in <n> ms", 1343 rebuilds of
his local games to 2026-12-05): median 594 ms, quartiles 374 and 748 ms, from setup_profile to
on_player_ready.

## What patch 300 does

Its first form (revision 85, #3274, and the fix #3289) predicted the kit from relocate_item's
moves. In the owner's test of 2026-12-05 31 of 69 changes fell off that path (`lobby-view.md`,
"The owner's test"): a torso's request carries relocate_item's own pocket and ammunition moves,
the plan was made on the server's last kit, and one look at a time was made, each shown in turn.
That prediction is gone. Now:

**One owner, one transition** (`lobby_dress.rs`: `Stage`, `step`; its tests are the rules below).

- **The target** is the newest kit the character is asked to show:
  - the kit the lobby movie shows, `srp_shown_kit(kit id, slot, item id, ...)`, sent by
    `LocalPlayerProfile.showKit` whenever what the paper doll wears changes: the server's kit
    with every guess still waiting laid over it (the movie's queue, `lobby-prediction.md`). Each
    item's look is the account's own record's (dict id, upgrade records);
  - the server's kit (setup_profile's), while the movie has shown nothing of that kit. With a
    view of the same kit, the server's kit only brings the items' records up to date (a paint).
  An item the account has no record of yet (bought by guess, its answer waiting) leaves the
  target as it was.
- **Of a kit only what is drawn counts**: the look (the armour, slots 0..6, and the account's
  face) and the hands (slot 7's weapon, else slot 10's: base_player::initialize 0x2DADC6..), each
  item by what makes it look as it does (dict id, upgrade records), not by its id. Ammunition,
  pockets, artefacts, grenades and a second weapon behind the first are not in it, so a change
  of them is no change.
- **setup_profile for the account's kit makes no player** (`lobby_dress.setup` 0x284B28, before
  the function writes anything): it becomes the target and returns.
- **Each frame** (`lobby_dress.frame`, lobby_character::update's start, before the player's bones
  are made), for the target:
  - the same hands and the same look as shown: nothing;
  - the same hands, another look, its skin kept: the shown player takes it now, and the skin it
    wore is kept in its place;
  - the same hands, another look, not kept: its **combined skin alone** is asked for (class 55h,
    the player cook's own first request, whose result is the player's model, 0x202E0C..0x202E65),
    one at a time. The old look stays drawn. When a skin ends it is kept (four looks), whatever is
    asked by then;
  - other hands, or no player: one whole player is asked for, the game's own setup_profile.
- **Only the target is ever put on.** A skin that ends when another look is asked is kept and
  not shown; a player made for hands that are no longer asked, or that the shown player already
  has, goes with its query's result (`lobby_dress.ready`'s `dropped`) and the shown one stays.
  There is no queue of looks.
- **Putting a skin on**: the shown player's model leaves the scene (remove_models_from_scene
  0x1F24C0), its material comes off it (remove_model_material 0x25140), the skin enters at the
  player's transform (scene_renderer::add_model 0x21CD0) and the material is appended for both
  passes (0x24FE0), as player::add_model does. The player, its animation player (the idle's clip,
  time and blend), its weapon and its place are not touched; the bones the new model is drawn
  with are the same frame's.
- **The skin put on counts as seen.** player::mt_draw makes a player's bones only when the
  renderer saw its model in its last frame: the model's render instance keeps the renderer's
  frame count of its last draw (+110h, written by stage_visibility for every surface kept in the
  camera's list, 0x1B6AAE..0x1B6ABB), and a player with an item whose model's is below the count
  gets no bones and its weapon at its root (0x2474F0..0x247519, 0x24757C..0x24758C, 0x247811). A
  kept skin was last seen when it was last worn, a parked one never (its surfaces are in no
  view), so the frame of the swap, and the next when the renderer was a frame behind, drew the
  new skin in the pose it was left in (a new one: its bind pose, the instance's matrices are 1
  from 0x15A320) with the weapon at the feet. The owner, 2026-12-07: "switching helmets makes the
  character jitter a bit", "sometimes switching body sets also adds jitter" (how far the pose
  left in the skin is from the idle's, and one frame or two). The swap now writes all ones into
  the new model's +110h: seen until the renderer's first look writes its own count. Read in the
  code and run in Unicorn; not played yet. **Not changed:** a new player (a weapon change, a kit
  with another weapon, the stock lobby's every change) has a model never seen and is drawn the
  same one or two frames without bones. What its mixing tree gives in its first frame (the
  idle's first pick comes in its spawn or its first tick) was not read: a change of its own.
- **An upgrade window** open on the character (its +D515h): setup_profile, the players and the
  swap are the game's, as before. A window that asks for what the character shows has the shown
  copy made its kit, so setup_profile's early return makes nothing. When it closes, the target
  is shown again.
- A cook that fails is tried once more for the same look, then left (the old look stays), with a
  line in the patches' log.

## The crash of revision 85, and the rule that replaces its fix

base_player::remove(1), on the game's swap (0x284F46) and the lobby menu's unload (0x21D119), runs inventory::unload_to_profile (0x2FD2D0) over the player's profile (+6B8h) and
its inventory (+10Ch): it reads the inventory's item of every armour piece the profile's kit wears
(slots 0..6, no null check). Revision 85 put a kept player on a newer copy of the character's: an
armour piece put in an empty slot, then any swap or a match, read [0+260h] (0x2FD926, 0x2FD6ED).
#3289 pinned a kept player, at its first keep, on a profile of ours.

Now the rule is one, held in `vostok/lobby_dress.rs` alone: **no profile is written while a living
player is on it.**

- Every player made for the lobby's own character (the first, a weapon's, a window's) is put,
  in on_player_ready before it is spawned, on a profile made for it: a copy of the character's
  copy it was made from. Nothing writes that profile again. There is no moment before the pin
  and no kind of player without it.
- The patch holds one reference of each such player and looks each frame (and at the lobby's
  unload): when its reference is the last, the player goes and its profile after it. A profile
  is freed only then.
- A look change touches the player's model alone.
- The character's shown copy is what the game's own readers take for "the kit shown":
  start_decal_edit (0x263747) and enter_decal_edit (0x265DE7) read its kit's slots, item ids and
  part records (+4608h, a byte a slot, written by a cook with the skin variant's +0Dh), and
  setup_profile's early return its kit id and revision. A skin put on writes it: the target's kit
  and that skin's part records; a target the shown player already draws by other items (two that
  look the same, another kit wearing the same) writes it too, the part records kept. So it names
  the target's armour and held weapon whenever the target is drawn. It is written only while the
  shown player is not on it (a player
  that could not get a profile of its own stays on it: then nothing is written and no skin goes
  on).
- A skin is made from a profile of ours alone, alive until its query's end, never a copy of the
  character's.

## In a game (headless, 2026-12-06)

One game on a headless display (Xorg dummy, 1920x1080) with its own local server, an account
that owns every armour piece, real pointer input into the lobby movie (drags and double clicks on
the inventory's tiles). The machine was shared with other games and builds: about 20 frames a
second (a frame is about 50 ms), so times here are long; what matters is what is done at each
change. Times are `SKHID_LOBBY_TIMING`'s.

| the change | what the character did | click to shown |
|---|---|---|
| a torso, legs or a helmet never worn in that combination (12 changes; a torso with another ammunition bag and one pocket fewer among them) | its skin alone asked for at the next frame (35..52 ms), put on the player shown; no player made, the idle not touched | 978..2513 ms, median 1619 (before the threads' waits were shortened, below: 626 and 643 ms after) |
| back to a look worn before (3) | the kept skin put on at the next frame | 37 ms each |
| three torsos one after another, the last a look never made | the first's skin kept and never shown, the second's too, the third shown | 3515 ms after the third click (two cooks ended before it) |
| a drink dragged onto a pocket (2), a pistol put behind the first weapon | nothing asked for, nothing moved, at the click and at the server's answer | - |
| another first weapon | one player asked for at the next frame, the players swapped once; nothing made again at the answer | 1205 ms |
| the attachments window opened and closed (twice) | no player made (the shown copy took the window's kit) | - |
| a helmet into the empty slot, a pocket change, the attachments window, then the link lost and a new sign-in | the game at its sign-in screen and back in the lobby with the same character, nothing made again (a lost link does not unload the lobby menu) | - |
| the crash sequence of revision 85, with a second game on the same display: a torso, a helmet into the empty slot, a pocket change, the attachments window, then Play on both | both games in the match (a room of two), no crash | - |
| that game then left the match; in the lobby again, a torso and a helmet into the empty slot | the lobby showed the player of before the match (a match does not unload the lobby menu, `client_patch.md` 3.59; nothing was made again), and both skins went on it | - |
| then the game's own close button and Yes | the game exited in about 3 s, no crash report (the exit is where lobby_menu::clear_resources 0x21D080 runs, from game::clear_resources) | - |

## Where a skin's time went: the resources' threads sleep 300 ms

In the owner's run of 2026-12-06 (the build before this one) a piece not worn lately had its
combined model made 225 to 746 ms after the click and was on the character 556 to 690 ms after
that; and the model itself waited about 640 ms between its part meshes and its materials. Both
waits were sleep, found with the timing's probes (`lobby_timing.translated`: each cook's query as
it is translated, with its class and thread):

- "the skin made" is the combined model's end (class 22). The skin query (class 17, the model
  instance) goes on: the piece's camouflage and decal baker (class 108, camouflage_decal_baker_cook
  0x134020), its four type queries a surface (class 107), and their baked textures (class 5, the
  files of `game/user/streamed_textures`), then ends.
- The texture queries are translated by the **resources thread**. That thread and the cooker
  thread each sleep between their turns on an event, up to 300 ms (the resources thread's loop
  0x1BD58..0x1BE35 waits what is left of 300 ms, 0x1BE2B; engine_world::cooker_thread 0x1BEA0
  waits 300 ms). Measured, 307 ms of nothing between the type queries and their textures. (This
  note first said the threads are woken only when a query they asked for ends; they are woken
  for nearly everything queued for them. What wakes no one is a query whose data is ready being
  sent to the resources thread to create: patch 402, `performance-026g.md`, "The resources
  thread woken for what it is to create".)
- The other stages are callbacks of one thread, one a frame (five frames from the model's end to
  the skin query's end).

Patch 300 now makes the two threads' waits 2 ms for 3 s from the start of each cook of the
lobby's character (`lobby_dress.timed_wait`, the engine's timed wait 0xED210, for the two events
0x1B5A688 and 0x1B5A678 alone; every other wait and every other time is the game's). On the same
bench (about 18 frames a second) the same two torsos, click to shown: 1592 and 1362 ms before,
626 and 643 ms with it; the textures are translated 9 ms after they are asked for. What is left
is frames: the cook asked for at the next frame, about three frames to the part meshes, the
materials (160 to 240 ms here), five frames after the model, one to put it on. At 50 frames a
second that is about 250 to 300 ms for a piece never worn (not measured on a fast machine yet).

**To a cook's end, not for 3 s.** The owner, 2026-12-07: "sometimes it takes more than 10
seconds to switch visually from PPSh to AKM". His log has that switch: the players swapped
9489.6 ms after the click.

| when (the game's log) | what |
|---|---|
| 04:59:37.07 | the swap before; 25 ms later a player ahead is asked for (another weapon near) |
| 04:59:38.77 | the click (other hands); nothing is asked for: the game makes one player at a time |
| 04:59:43.88 | the player ahead is made, 6.79 s after it was asked for (its skin was given at 870 ms); the click's player is asked for, 5109.3 ms after the click |
| 04:59:48.26 | it is made 4380.2 ms later (its skin was given at 62 ms) and shown |

Not a skin's cook (62 ms), not a full pool (none was: 2048 x 1024 BC1 11 of 20, BC3 5 of 20;
1024 x 512 BC1 45 of 48, grown by 18 of the lobby's own), not a look or a player let go (36 looks
of 320, 7 players of 20), not the server (the movie's kit asked for it at the click), not patch
282 (on_player_ready took 0.3 ms). The time is the player's cook after its skin: its inventory's
items (player_cook::on_config_loaded 0x202500 asks for the skin and the inventory; the player is
made when both are). Of the players of that run whose making the logs time, the three still in
the making 3 s after they were asked for took 4.55, 6.79 and 4.38 s (one after another, 04:59:32
to 04:59:48); the others took 0.15 to 2.1 s. The waits were short for 3 s from a cook's start
only, so what was left of those three went on at up to 300 ms a turn. They are now short until the cook ends: each frame of the character that sees
a player or a skin in the making renews the 3 s.

Not known yet: why those players' inventories were not made in their first 3 s (others of the
same run took 0.1 s after their skin). The timing now says each cook's query translated from a
player's skin to the player (as it did from the combined model to the skin), and "the player
made" counts from that player's own asking (a click in between made it say 0.0 ms). The click
that waits for a player ahead of another weapon is patch 300's own (below, "Weapons and kits made
ahead"): a player ahead now has a query of its own, beside the character's, and holds no click back.

Before (the commit before this one, #3289's patch 300, the same bench under a heavier load):
the torso with another ammunition bag was "not the lobby's own character" at the click; a whole
player was made and the players swapped 2126 ms after the click, the idle starting over (the
next torso: 1553 ms, swapped again).

Not run: a kit switch, a face change, a refusal, a match that ends by itself (its results
screen), a fast machine.

## Looks made ahead

The owner, 2026-12-06: a change "only makes sense ... if we can make [the] swap on character
instantaneous", "on player it only appears in a second or two", "and lowpoly too"; "loading all
in memory and switching to it once is fast", "depends on how much we can preload".

- **The pieces near.** The movie tells the exe the armour pieces the player is near:
  `srp_near_items(slot, item id, ...)`, the piece under the pointer first, then the tiles in
  view, then the list shown, at most 256 (48 until the kept-looks step; `InventoryList.tellNear`, at each fill of the list and
  each tile the pointer enters; owned pieces only; the same list is not told twice).
- **Made ahead.** While the target is shown and no cook runs, the frame asks for the skin of
  "the kit shown with that piece on", the nearest first whose look is neither shown nor kept,
  and keeps it: 320 looks (32 until the kept-looks step), a new one taking a free place or the oldest look the player is no
  longer near (`Stage::ahead`, `Stage::room`). A click always comes first: a look asked for is
  cooked before any look ahead and may take any place. A piece whose look cannot be made is
  near no more.
- **Parked.** A kept skin that was never drawn has its textures as they were loaded (128 x 64
  for a 2048 x 1024 one). It is put in the lobby's scene at the shown player's transform with
  every surface hidden from every view (scene_renderer::set_model_visible 0x253E0, surface ids
  0..15, views 0: the surfaces' +44h, which a view's draw tests, 0x15A487). The scene's texture
  streaming asks for each texture the most any instance of it wants by its distance and size
  (update_wanted_mips 0x1C2120, 0x1C8640) and never asks what is seen, so the parked skin's
  textures are loaded to the size the shown player's have. One skin a frame is parked, and only
  while every pool of large streamed textures (a slot of 512 KiB or more) has six slots free,
  or half its slots when it has fewer than twelve (`textures_room`): a look parked takes free slots of the engine's table, which are textures
  made at the game's start, and never makes patch 182 grow a pool. Without room it waits as it
  is and, worn, sharpens after it shows, as a look not made ahead.
- **Worn.** A click on that piece finds its look kept: the skin leaves the scene, is seen in
  every view again (views 3) and goes on the shown player at the frame's start, as any kept
  skin. A skin taken off was drawn: it is kept out of the scene, its textures as they are
  (nothing streams a texture no scene holds).
- **Let go.** A match connected to, the lobby's hiding and its unload take every parked skin
  out of the scene and let every kept skin go; from the connect until the lobby is back no
  look is made ahead.

### Measured (headless, 2026-12-06)

The bench of "In a game" (a headless display, the account that owns every armour piece, the
inventory's Equipment list, 1920x1080), on a machine shared with other games and builds: 15
frames a second in the first run, far fewer and with stalls of seconds in the later ones (they
came with the looks kept out of the scene too). `SKHID_LOBBY_AHEAD` chose how the looks waited.

**A click on a piece made ahead** (parked at full size, nine clicks in two runs): on the
character 9.5 to 21.8 ms after the click, that is at the next start of the character's update,
in the click's own frame. The frame 0.25 s after the click shows the piece as sharp as the one
3 s later. The same pieces without it (the table above): 626 to 1600 ms, then their textures.

**A look made in the background** (107 cooks, the first run): 0.5 to 1.1 s each at 15 frames a
second, about 12 frames: its stages are one frame apart (the skin asked for, its part meshes, 5
frames to its materials and textures, the model, the bakers' queries, the skin given), the work
between them a few ms. The longest lobby frame while one was made: 53 to 95 ms, against the
bench's ordinary 60 to 75 ms: a cook costs no frame.

**What 32 kept looks hold** (the looks kept go from 1 to 32; the lobby alone, with its
character, holds 309 MiB of the streamed textures' slots):

| | kept out of the scene | parked at half size | parked at full size |
|---|---|---|---|
| streamed textures' slots | +0.5 MiB (0.02 a look) | +57 MiB (1.8 a look) | +117 to +210 MiB (3.8 to 6.8 a look, two runs) |
| vertex pool (88 MiB) | 6.8 to 9.2 MiB used: 80 KiB a look | the same | the same |
| index pool (20 MiB) | 1.2 to 1.9 MiB used: 21 KiB a look | the same | the same |
| render arena (320 MiB) | 112 to 115 MiB: about 90 KiB a look | the same | the same |
| managed resources' arena (512 MiB) | 165 to 168 MiB: about 100 KiB a look | the same | the same |
| free address space | 1.29 to 1.33 GiB before and after: no change seen | the same | the same |

- A look's meshes cost almost nothing: the parts' meshes are shared between the skins.
- The textures are the cost, and they are slots, not new memory: the engine makes its table of
  streamed-texture slots at its start, 932 MiB of textures in this game, whatever is loaded; a
  texture streamed up takes a free slot of its size. The limit is each size's free slots:

  | pool | slots | the lobby alone | with 32 looks at full size |
  |---|---|---|---|
  | 2048 x 2048 BC1 | 60 | 30 | 37 |
  | 2048 x 2048 BC3 | 30 | 19 | 23 |
  | 2048 x 1024 BC1 | 20 | 4 | 23: full at about 28 looks, three slots made (4 MiB) |
  | 2048 x 1024 BC3 | 20 | 2 | 8 |
  | 1024 x 1024 BC1 | 120 | 53 | 84 |
  | 1024 x 1024 BC3 | 120 | 41 | 50 |
  | 1024 x 512 BC1 | 30 | 3 | 15 |
  | 512 x 512 BC1, BC3 | 128, 128 | 39, 33 | 59, 41 |

  In those runs nothing held the parking back, and the fullest pool was grown by patch 182
  (three slots of 2048 x 1024 BC1, 4 MiB, kept for the game's life). The rule built after them
  (`textures_room`, else a look waits unparked) stops before that. Its first form asked six
  free slots of every large pool and parked nothing at all: the table has a pool of five
  (1024 x 2048). With the rule as it is, a run with 32 looks kept held 403 MiB of slots (94
  more than the lobby alone), no large pool full (2048 x 1024 BC1 10 of 20, 2048 x 2048 BC1 34
  of 60, BC3 22 of 30), and 2.7 MiB of slots of small sizes made by patch 182, which the rule
  does not look at (a pool of ten 512 x 256 slots would stop every parking). At half size the
  2048 x 1024 pool filled all the same (those textures keep their size at half the scale), so
  half size saves memory, not that pool.
- Kept out of the scene, a look's textures stay as loaded (128 x 64 for a 2048 x 1024 one):
  worn, it is on the character at the click and its textures come after it shows.

**Into a match with the looks kept** (two games, a room of two; the first with 32 looks kept,
most of them parked): revision 85's crash sequence first, on pieces made ahead: a torso on the
character 22.2 ms after the click, a helmet into the empty slot 18.8 ms, a drink onto a pocket
(nothing asked for), the attachments window opened and closed (no player made), then Play on
both: both games in the match, playing, no crash report.

- The lobby is hidden at the end of the match's load, not at its start: the map's geometry was
  in the vertex pool before the hiding (41 MiB used against 9 in the lobby). Letting the looks
  go at the hiding held them through the load, and their textures' slots were still taken at
  the match's first world, 0.1 s after it (403 MiB before and after).
- So the looks are let go when the match is connected to (`unplayed.connect`,
  network_client::connect_to_match 0x21C07C: the load begins after it), and none is made until
  the lobby is shown again or the match closes. Measured (two games, the first with 32 looks
  kept): 402 MiB of slots at the connect, 309 MiB at the first frame after it, 0.26 s later,
  which is the lobby alone: all 93 MiB back. The lobby was hidden 4.3 s after the connect with
  no look kept, and the map's textures took their slots after that (to 428 MiB over the next
  seconds). The other game (7 looks): 352 MiB at the connect, 321 MiB at its first frame after.
- The lobby's own scene keeps its textures through a match (the menu is not unloaded): in a
  game that kept no look, a request of the match found 18 of the 30 slots of 2048 x 2048 BC3
  held by textures its scene does not stream, and patch 182 made two (10 MiB). That is as it
  was before this patch.

**A kit switch with 32 looks kept**: the other kit's weapon is another, so a player is made
(696 and 808 ms on the bench, there and back) and the players are swapped, as before; the kept
looks stay. A face change was not run (the bench's click did not choose a face).

### More looks: 320 kept, and the lobby's own texture slots

The owner, 2026-12-06: "why preload only 32? cannot we do more? cannot we allocate more memory in
lobby? We don't load big maps".

- **What limits it.** A look's meshes cost about 80 KiB of the vertex pool and about 190 KiB of the
  render and managed arenas, which are fixed reserves made at the start (no address space taken
  as they fill). The textures of a parked look take free slots of the streamed textures' table,
  whose sizes are fixed (2048 x 1024 BC1: 20 slots), and patch 182 grows a pool for good. So the
  cap of 32 was the state's size (a look is 600 bytes there) and the pools, not memory.
- **320 kept.** A kept look is now a 64-bit key of what it is made of (`LookKey`, FNV-1a over each
  armour piece's kind and upgrade records and the face), 16 bytes a place, so 320 fit where 32 did.
  The movie tells up to 256 pieces near (48 before). Looks beyond what can be parked wait out of
  the scene, their meshes ready and their textures as loaded (0.02 MiB a look).
- **Sharp first, nearest the pointer.** A fresh look is parked in the order of the pieces near.
- **The lobby's own slots.** While the lobby is shown and a large pool is full, patch 182 makes a
  slot of the lobby's own for a texture that wants one (192 MiB of them at most; its own budget is
  apart). They go when a match loads (next).

### The slots belong to what is on screen (2026-12-22)

The owner, of a UAZ two metres away on Vostok Radar Station (v0.11): "I remember that red insignia
being high quality", "now it is very pixelated"; "many textures didn't load completely/fully";
then "why cannot we fix lobby?", "we need proper fix, not just if somewhere".

- **What was wrong.** From revision 88 a match made no slot while one of the lobby's own was still
  counted, and one stayed counted to the match's end whenever a texture that lives through the
  match sat in its pool's last slot. The lobby's scene stays loaded through a match and kept its
  textures at the sizes its last view asked. His game's memory 1 s after a connect (2560x1440,
  the Room, an AK-74N; a crash dump of 12-22 12:39, another fault's): the lobby's textures in
  all 31 slots of 2048 x 2048 BC3 and 45 of the 60 of BC1, 457 MiB of slots in all, none of it
  drawn in a match; the one lobby slot the 31st of BC3 with `weapons/assault/ak_74n/ak74n_nmap`
  in it; the state "let the lobby's go", nothing made for requests. A local game of 12-18 with
  the timing on: "made for requests 0 KiB" through two matches, the lobby's own 10922 KiB, then
  35669, then 45226, and at a match's end 13 textures at 2048 x 2048 beyond the lobby's 89. So
  every texture of the match that wanted a size with no free slot stepped down to one that had,
  the car's 2048 x 2048 body to about 256 x 256 by the picture's texels.
- **One owner** (`texture_pool::SLOTS`: a phase and the bytes of the made slots that stay; one
  transition, `texture_pool::step`, total over its events). The phases are what the player sees:
  | phase | entered at | the scene streamed is asked | a slot made is |
  |---|---|---|---|
  | lobby | the start; `lobby_menu.activated` from any match phase; `match_recovery.close` under a loading screen | its view's sizes | the lobby's own (192 MiB), past that one that stays |
  | leaving | `level_loading.ui` from the lobby: lobby_menu::switch_to_level_loading (0x220400, process_static_match_info's call at 0x27BEA0) has shown the loading screen (show_loading_screen 0x2203A0 at 0x220433: the movie's `lobbyGameLoad` and its background) | every texture's smallest size | none |
  | entering | `match_start.built` (the match is built and its scene streamed under the loading screen, patch 499); a replay, or the login menu: `lobby_menu.deactivate` (the lobby is no longer drawn) | its views' | the match's (256 MiB for the game, stays) |
  | filling | the match scene's first batch | its views' | the match's |
  | match | a later one with nothing to load: the map has loaded, and patch 499 shows it | its view's | the match's |
- **Leaving frees.** The lobby is still drawn under the loading screen, and until the match is
  built its own process_streaming runs each frame. Its launch
  (`streaming.launch`, patch 137's hook) gives the worker an eye 1e8 m up: every instance's
  screen size (calculate_needed_texture_mip_levels 0x1C8640) falls with the distance and the
  wanted mips are each texture's least, 5 (0x1C89A0: a 2048 x 2048 becomes 64 x 64). The next
  batch gives every lobby texture a small slot and loads its small mips, the engine's own way
  down, and each big slot is free when its small load is made. The scene's own switch for its
  first loads (+2AE1B8h, 0x154A92) is set each of those frames, so every loaded texture is made
  that frame, not four. Each batch then lets go the lobby's own slots that are the last of
  their pool and free. A request for fewer mips whose small size has no free slot takes the
  nearest larger size that has one (it stayed as it was).
- **Hidden hands over.** What the lobby could not give back before the match was built stays where it
  is: its scene is no longer streamed. Its own slots still counted are the match's from then
  (their bytes go to the match's count; the patches' log says how many MiB). A lobby load still
  on its way then is made when the lobby is shown again, and its promise is gone (each batch of
  any scene clears every pool's promises, 0x3D3510): texture_pool::take (0x3D3220) would make
  the pool a new slot for it (0x3D3259), in a room of 1024 that asserts when full. Now take
  gives any free slot of the pool first (`texture_pool.take_none`), for a made texture too.
- **The match takes.** Its textures find the table's slots free and make more to 256 MiB as
  before; no state of the lobby's is read by a request.
- **Back in the lobby** its streaming asks its view's sizes again: the same loads as the lobby's
  first at the game's start (every texture from 64 x 64 up, four made a frame, about 300 above
  the least in the Room: some 75 frames and the read of up to 457 MiB from resources.db). The
  Room is drawn soft for that long after a match; the character and the gun too.
- **Not covered.** A replay shows no loading screen (it never passes switch_to_level_loading):
  the lobby is hidden as it is, as before. A lobby left before its small loads came keeps the
  big slots of those textures through the match.
- **Said in the game's log** (the console shows it; no switch): a texture left below the size it
  asks is a warning, once while what it asks and gets stays the same, `texture <path> asks
  2048x2048 BC1, has 512x512: all 60 slots taken (38 this scene's, 22 a hidden scene's, 0 baked,
  0 promised); no new slot: 256 of 256 MiB used`; and when the map has loaded
  `textures: the map has loaded, 12 below the size they ask (9 one size down, 2 two, 1 three or
  more); new slots 112 of 256 MiB`, a warning when any is, else `every one at the size it asks`.
  The patches' log has both, and each turn of the phase.
- Read in the code, that dump and that log; the unit tests of the transition; not run in a game.

### The limit: a look is the whole kit

0.26g draws a character as one combined skin of the whole kit, so a look made ahead is "the kit
shown with one piece changed". After a click on a piece, the kept looks of the same slot's
other pieces are still one piece away from the new kit and stay good; those of every other
slot are of the old kit and are made again, one at a time, the piece under the pointer first.
A cook is about 12 frames (its stages are a frame apart, the work between them a few ms), so
at 60 to 75 frames a second a look takes 160 to 200 ms and a small account's 12 pieces of other
slots 2 to 2.4 s. In that time a click on another slot's piece whose look is not made yet is as
without this patch's keep: on the character about 12 frames later, its textures after. A piece
under the pointer waits for the cook that runs and its own: at most 24 frames, 320 to 400 ms
after the pointer reached it.

What would close it (not built):

- **A look of parts.** A combined skin's surfaces carry their part's slot, and
  set_model_visible hides by it. The kit shown could be drawn as two skins of the same pose for
  the frames the right one is cooked: the skin worn with the changed slot's surfaces hidden,
  and the kept skin of "the old kit with that piece" with only that slot's surfaces seen. Every
  kept look then stays good as the giver of its piece, whatever else changes. To prove first:
  that a second skin can be given the shown player's bones each frame (update_skeleton is
  called for the player's model alone, mt_draw 0x247804), that two skins' skeletons are the
  same, and which pieces change another slot's mesh (a helmet and the head, a closed helmet and
  the mask).
- **Several cooks at once.** The machine holds one cook. If the stages of two queries advance
  in the same frames, four at once make the 2 s about half a second.

## Weapons and kits made ahead

The owner, 2026-12-06, playing #3323: "first weapon switched here are very slow, can we make them
faster?" (a weapon put on built a whole player at the click; a kit switch with another weapon took
0.7 to 0.8 s).

- **A weapon near.** `srp_near_items` names the first weapons of the list too (slot 7). While the
  game makes no player, the frame asks for the player of "the kit shown with that weapon in the
  hands", one at a time, by **a query of its own** (below). Made, it is kept unspawned on the
  profile it was made of.
- **A query of its own.** The player ahead is the request setup_profile makes (class 54h,
  `default.player`, 0x284BDF..0x284CB7: its user data 30h bytes, vtable 0xA09F90, type id 0x205BA0,
  the profile, the menu, the character's +D2C0h, the items dictionary, the kit and 1 for the part
  records), with a profile of ours (`build`, alive until the player goes: the cooks read it on the
  resource threads, extract_creation_data 0x2058A0 into creation data +9Ch, 0x2025C5, 0x2026CB,
  0x20284C) and a callback of ours instead of on_player_ready. The callback takes one reference of
  the player; the next frame keeps it or lets it go (then its last reference is ours: the query's
  result is gone). Until 2026-12-07 a player ahead was the game's setup_profile on the character's
  one query, and a click for other hands waited behind it: in the owner's log of that day the
  click's player was asked for 5109 ms after the click, behind a player ahead made in 6.79 s. Now
  the character's query is free for the click at once; the player ahead goes on beside it and is
  kept. A click for the hands the player ahead draws waits for that one and shows it (no second
  cook of the same weapon). A query of a lobby that let its players go (a match's connect, the
  unload) ends alone: its player is let go at the next frame or the unload.
- **Nearest the pointer.** 20 places: a weapon's player takes a free one, else that of the kept
  weapon farthest from the pointer (in the list told), when it is farther than this one's. Before,
  a place was taken only from a weapon no longer near, so in a list of more than about 18 weapons
  one pointed at past them was never made ahead.
- **The account's other kits.** setup_profile for the account's kit reads all its kits. Each kit
  that is not the one shown is made ahead after the piece nearest the pointer and before the rest
  of the list: a kit with another weapon as a player (it may take the place of a list weapon, not
  the pointed one's), a kit with the weapon shown as its look's skin (kept as a look near is).
- **The click or the switch.** A kept player that draws the kit asked is shown in the click's
  frame: the next copy becomes its profile and the game's on_player_ready is called with a result
  of ours holding it (it reads only its first resource, +12Ch). A kit with the weapon shown wears
  its kept skin: the player and its idle stay.
- **A player's skin is not made again for the same look.** player_cook::on_config_loaded
  (0x202500) asks, in one query (0x202A38), for the skin (class 55h, `combined_skin`) and the
  inventory (class 41h); the player is made when both are (0x202DD0). The skin is four cooks: 55h
  (profile_skin_visual_cook), 11h (the skin instance, 0x129340), 16h (its render instance,
  0x129070) and 17h (skeleton_combined_model_cook, 0x127DD0), and only 17h is reused (its
  constructor's reuse 1, 0x127DF8): by its name, seven "%d_" of the armour slots' dict ids
  (0x2051AB, "0_" an empty slot, 0x204A7A). "A combined skin made (not cached)" is a 17h cook that
  found no living model of that name. A player for a weapon change has the shown look, whose 17h
  model lives: in a release 88 bench (`private/lobby-hover-bench/runs/r88-m`) such players had no
  "not cached" line, their skin given at 227 and 952 ms and the player made at 4142 ms. So a
  weapon change's time is the inventory's cooks, not the skin's (camouflage and decals are baked
  a skin instance each, 0x129830, cooks 6Ch and 6Bh, never shared). Handing the new player the
  shown player's skin instance instead was read and left: an instance is one player's
  (add_models_to_scene 0x1F2300 adds it at that player's transform and appends that player's
  material, +F294h, for both passes; remove_models_from_scene 0x1F24C0 takes the model out, never
  the material), so a shared one would keep a pointer into a player let go; and it would save
  only the instance's cooks.
- 20 players kept at most (8 at first); the kits are made first, then the pieces near, nearest the pointer first; every kept player is let go at a match's connect and at the unload.
- **The idle.** A weapon change starts the new weapon's idle from nothing. The idle is the
  weapon's own: its hold clips are the item's (another weapon has its own), so carrying the old
  player's mixing tree over (below) would pose the new weapon with the old one's clips until its
  state machine played another. Where the weapon stays (a kit with the weapon shown), the switch
  is a skin and the idle goes on.

## The attachments window

The owner, 2026-12-06: "how we are going to make attachment swap insta?", "so all of them can be
loaded the moment you open Attachments. | asynchronously, so you can still rotate weapon in
attachments, etc."

In the window (patch 32's upgrade window on a weapon, +D515h) every module change is a whole
player: patch 48 queues the change and calls setup_profile, patch 32's find gives it its scratch
(the account's profile, the queue applied to the weapon's record), and the game makes a player
(class 54h) and swaps it in. A module is in the weapon's upgrade records, so it is in the hands'
look (`Hands`: the weapon's dict id and records), not the armour's: no skin can carry it.

- **The modules told.** While the window is open for a weapon the movie tells
  `srp_near_modules(weapon id, module id, slot, ...)` in place of `srp_near_items`: each owned
  module the list shows that a double click would put in a slot (`UpgradeWindow.nearSlot`, its
  `slotFor`), the one under the pointer first. The exe reads each into the change patch 48 queues
  for that click. Each change carries the module's item id, its own dictionary id and the slot.
  Scopes have used their own dictionary ids since revision 69. The preload and the click must
  agree for the window to reuse the prepared player. The list holds up to 24 modules.
- **Made ahead.** After a frame that made no player (patch 45 draws the window's weapon at the
  bench only at such a frame; a cook asked at every frame would keep it under the floor), the frame
  asks for the player of "the window's kit with the nearest module put on", then each item the
  weapon holds taken off (weapon_kit's `Logical`, as patch 48's apply makes the click's), one at a
  time, those neither shown nor kept. It is the game's setup_profile with a copy of the character's
  shown copy whose weapon record holds those records. Made, the player is kept unspawned on a
  profile of its own (12 at most; a new one takes a free place or one whose player draws no change
  the window could make now).
- **The click.** The click's setup_profile (patch 48's) finds a kept player that draws the kit
  asked: the character's next copy becomes the scratch (its kit's revision patch 48's, so the
  server's answer finds it shown and makes nothing) and the game's on_player_ready is called with
  a result of ours, as for a first weapon; setup_profile returns by `skipped`. Not kept: the game
  makes it, as before.
- **A click while a player is made** (one made ahead, or the game's for an earlier click): the kit
  is held (a copy of ours) and setup_profile returns by `skipped`, so no call waits behind the
  query (stock setup_profile would make it after that player, and a kept player leaves
  on_player_ready by `dropped`, past that). The player made is kept; then the held kit is shown by
  a kept player, made the game's way, or, when the player made is it, only copied into the shown
  copy. The server's answer that asks for what is shown while a player is made returns at once.
- **Let go.** The window's close (the first frame without +D515h) lets every kept player go, and
  a match's connect and the lobby's unload as before.
- The character in the window is drawn in the decal editor's bind pose 10 m under the floor and
  its weapon at the bench by patch 45, turned by patch 45's own spin and tilt (its state, not the
  player's): a swap does not move it, and there is no idle to keep.

## The idle over a swap (patch 282)

The owner, 2026-12-06: "why reset animation, most of them are the same, and maybe they can
continue, also maybe for ones that cannot (some weapons have different ones), we can make a smooth
transition"; "we actually had this a bit". What we had: the lobby's own idle changes clips with a
0.3 s blend (player_logic_preview_state::selected_animations 0x296D00; the content edit
`lobby-idles-1`, 2026-10-23), and an earlier, unmerged patch 282 carried the clip over a
rebuild when the new weapon had it. This is that patch, on patch 300's swaps.

- **What a player plays.** Its tree mixes the body's clip (the weapon's preview list, e.g.
  `weapons/ak/player/stand/3rd_view/on_site/idle_wpn_loby_6`) and the held item's
  (`weapons/hk_mp7/item/stand/3rd_view/idle`), and during a blend the idle before; their nodes
  say nothing of which is which (+5Dh FFh on both). The idle is the clip the preview state picked
  last, kept at each pick.
- **The lists.** By file: the AK family (rifles, SMGs, shotguns: `weapons/ak/...` nine files, of
  which the PPSh's `idle_wpn_loby_6` is a copy in its own folder), the TT-33's four
  (`weapons/tt33/...`), the PKP's two. A kit switch or a weapon change inside one family keeps
  the file.
- **The carry.** on_player_ready before the shown player goes: the body's clip, its interval and
  the time into it. Until the new player's first frame is over, each pick of its is that clip
  when its list has it, and its lexeme starts in that interval at that time.
- **Measured** (headless bench, 2026-12-06, `SKHID_LOBBY_TIMING=on`): six swaps of a run (three
  kit switches, three first weapons dragged). Mosin to PPSh: "the clip playing goes on, 12931 ms
  into its interval" (`ak/.../idle_wpn_loby_1`); the TT-33 to or from an AK-family weapon: the
  new weapon has not the clip and picks as the game does.

### Two selections a new player

The owner, 2026-12-07, with the first pick alone carried: "animations are still reset". His log
(21 swaps between an AKM, a PPSh, a TT-33 and a PKP): every swap carried its clip ("the clip
playing goes on", 15 times; the cross-fade of the next section, 6), and at each of the 20 swaps
that followed one, the old player's idle was another clip than the one just carried, as far into
it as the time since that swap (`idle_wpn_loby_8` carried at 1186 ms; the next swap, about 1.7 s
later, found `idle_wpn_loby_2` at 1694 ms; `idle_wpn_loby_5` carried at 11182 ms, the next found
`idle_wpn_loby_7` at 3656 ms). Clips of 5 to 15 s were replaced at once, from their start.

The game selects a new player's animations twice before it is drawn:

- player::initialize (0x1F2540, on_player_ready's vtable+1Ch call) sets the player's logic and
  selects (0x1F25EA, base_player::select_animations 0x2D9690): the pick the carry took.
- Its first tick: base_player::tick (0x2DAA60) sets need_to_select_animations (+33Eh, at
  0x2DAABA) when inventory::update_weight (0x2FC6E0) summed a changed inventory, which a new
  player's is, and tick_animations (0x2D8EE0) selects again at 0x2D8F42, with the time the first
  selection had: a random clip from its start, blended in over the first in 0.3 s.

So the carried clip played for no frame and the character faded to another clip's start: the
reset. Both selections are carried now (every pick of the new player's until the character's
second update after the swap begins): two lexemes of one clip at one time, whose blend shows
nothing. An idle with no more than the blend's 0.3 s left is not carried (a lexeme started that
close to its end would end and be picked again within the tick): the new player picks as the game
does, where the old idle was about to change.

**A player made ahead, shown at the click.** The owner, 2026-12-07, testing #3395: "not all
animations are preserved still". In his log every one of 17 swaps was a player made ahead shown
16 to 27 ms after the click, and after each the carried pick ("the clip playing goes on, 3989 ms
into its interval") came a pick that nothing carried ("the shown player picks an idle, the one
before 3989 ms into its 13200 ms"): the first tick's selection, a random clip from its start
blended in. Patch 300 shows a kept player at the start of an update of the character
(lobby_dress.frame, order 1, before this patch's hook, order 5), so that update's hook took the
player's first frame as begun, the next as over, and the tick's selection came after. A player
put in between an update's start and this patch's hook of it (`on_update`, order 0, marks it) now
counts its first frame from the next update: the tick's selection is carried. A swap of the
game's own query (on_player_ready from the query's callback, between updates) is as before.

The timing also says every pick of the shown player's that nothing carries, with how far the idle
before was and how long its interval is ("the shown player picks an idle, the one before N ms into its M ms": at its end, the game's next;
far from it, a selection of the game's in the middle of a clip).

### A clip is its curves

The owner, testing: "many weapons reuse the same animation, but it is reset for them too" (a PPSh
put on in place of an AKM). The weapons' folders keep their own copies of the AK family's clips
and the copies' files are not the same bytes, so neither the file's name nor a hash of the file
tells one motion. A `.b-spline` is `u16` bones, `u8` events and a byte; a record of 48h bytes a
bone and 10h an event; the curves (nine channels a bone, each a `u32` count and that many keys of
a knot and a value); then the events' data. Over the 18 lobby idle files (all of 70 bones):

| clips | file bytes | file bytes differing | curves |
|---|---|---|---|
| `ak/idle_wpn_loby_6` and the `ppsh`, `mp153`, `rem870` copies | 189292, 189300, 189312, 189284 | 2292 against the PPSh's (1.2 %) | the same 184080 bytes: 630 channels, 22695 keys, CRC-32 f206437b |
| `ak/idle_wpn_lobby_5`, `ak/idle_wpn_loby_5` | 276356 each | 972 (0.35 %) | the same 271144 bytes, 33578 keys, CRC-32 04b51504 |
| `ak/idle_wpn_loby`, `ak/idle_wpn_loby_3` (the two still clips) | 32924 each | | both 27720 bytes and 3150 keys, other knots (400 and 450 frames) and values |
| `ak/idle_wpn_loby_1`, `tt33/idle_wpn_loby_1` (one name) | 42780, 42340 | | 37576 and 37136 bytes; of the 3822 keys in channels of one length, 800 differ, by up to 0.999 |

What differs between copies: four of every eight bytes of a bone record (what the exporter left
there: text in the AK's file, 3 and 0 in the PPSh's) and the events, which are each weapon's own
(`left_hand_corrector`, `right_hand_ik`: 25 to 131 in the AK's file, 62 to 134 in the PPSh's). No
two other files of the 18 have the same curves. So a clip is its channels' length and 64-bit hash
(`Clip`, `animation::clip::Clip::motion` of the pinned resource; the hash only when the length is
the same): the same motion in any file, and never two motions. The resource is the cooked clip, not
the file: how long it is and its channels, which are made of the curves alone and lie in the order of the bones' names, so
equal curves of the same bones give equal bytes. (Until
2026-12-29 the patch looked for the file's layout in the cooked clip, found no curves there, and
took each resource for a clip of its own, so a copy in another folder did start anew.) The carried idle plays
the new weapon's own file, so its hands' events after its start are the new weapon's (those before it:
below).

### The hands over a carried idle

The owner, 2026-12-07: "if I switch from Dusk to FN SCAR-H the idle animation gets a bit broken".
Both weapons' preview lists are the AK family's nine files themselves (`wpn_vssk_camo.options`,
`wpn_scar_h.options`), so the swap carries the clip playing at its time, the new weapon's own
(the same) file. What it did not carry is where the clip's events had put the hands.

- The hands are the held weapon's state, not the mixing tree's: the object at a weapon's +1820h
  (portable_interactive_object_with_finger_correction, vtable 0xA04C34) has a hand IK solver
  (+200h, two hands of 33Ch: the target +330h, the one before +334h, the change's end +320h) and
  a finger corrector (+8D0h, two hands of 130Ch: +1304h, +1308h, +12FCh). The weapon subscribes to
  its holder's `left_hand_ik` / `right_hand_ik` (0x295800, callback 0x2959A0 to on_ik_event
  0x392D90) and the corrector's channels (0x298840 to 0x390AC0); a knot's value picks the target
  (IK: 10 the lobby locator, 0 the hand's own place, 2 the gun's hand bone; fingers: 8 the lobby
  set). A world saves and restores them apart from the tree (deserialize 0x2988A0, 0x393C20,
  0x390D20).
- The lobby's idles set them at their first frames: the knots of the nine AK files are at frames
  0 to 12 (`idle_wpn_loby_1`, `_7`, `_loby`: 0; `_2`: 6 and 7; `_3`: 9 to 12; `_5` and
  `lobby_5`: the right hand at 2 to 9, the left hand let go at 28 to 30 and taken again at 300
  to 302; `_6`: the left hand let go at 25 and taken at 131; `_8`: taken at 1, let go at 78,
  taken at 318).
- A lexeme started inside its clip passes none of the knots before its start (the event iterator
  skips a knot before the start time, n_ary_tree_animation_event_iterator::
  get_nearest_animation_interval_event_time in the 0.10b source; a knot at the start itself only
  for a lexeme started there). So a carried idle left the new weapon's hands as its constructor
  made them (IK 4, the gun's hand bone, 0x392889; fingers 0, the idle set, 0x390210) until the
  clip's next knot or its end: up to the rest of a 5 to 15 s clip with the left hand off the
  lobby locator and the fingers in the idle grip. Weapons whose hand bone lies near their lobby
  locator show little; a longer gun such as the SCAR-H shows it.
- Now the carried lexeme's start (`lobby_idle.start`, after player::initialize set and activated
  the held item, 0x1F25B9..0x1F25E1) gives the new weapon's both hands the old player's targets,
  read at the swap (`lobby_idle.replacing`): each target, the one before it the same, no change
  running, as a world's restore writes them. The old player played the same clip to the same time,
  so its hands are where the clip's knots put them. A cross-fade's lent clip does not take them
  (below, "The hands are not lent").
- `SKHID_LOBBY_TIMING=on` says "the new weapon's hands take the old player's: left IK a -> b, ...":
  a = 4 and fingers 0 is the constructor's (what the swap left before this), b the old player's.

### Between families: a cross-fade

A swap to or from the TT-33's or the PKP's list has no common clip. The owner: "either cross fade
or go to a beginning of animation smoothly". The cross-fade is the game's own blend between two
idles, started from the old one:

- At the swap the old idle's clip is held (one reference ours: the old player may go before the
  new one picks).
- The new player's first pick lends the held clip the place the game's pick chose in its list,
  for that pick only: the lexeme is made of the old clip, started at the old time, so the new
  player stands in the old pose and goes on with it (a clip of the body; the character's skeleton
  is the same whatever it holds). The list's own clip is put back in the same call, before
  anything else reads it, and the held clip goes back once the lexeme holds its own references.
- The new player's next selection is its first tick's (above): the preview state picks its
  weapon's own clip and blends it in over 0.3 s, as it blends every next idle. Until that pick,
  each update of the character (`lobby_dress.frame`, after patch 300's) also sets the player's
  +33Eh, so base_player::tick_animations (0x2D8EF1) selects whatever the inventory says.

So the new weapon's idle comes in over 0.3 s from the old pose instead of a cut.

**The hands are not lent.** Until 2026-12-07 the lent clip also gave the new weapon the old
player's hand targets, as a carried clip does. The owner, playing release 89: switching to the PKP
from another weapon "sometimes" left it held low and sideways at the hip, the hands off its idle
pose, and a pistol's left hand "often goes behind the body". The targets are the old clip's
knots': the AK family's put both hands on the lobby locators (`left_hand_ik` 10, the target 3 of
on_ik_event 0x392D90, whose table is v/2: 5 the hand's own place, 4 the gun's hand bone, 0 to 3
the idle, reload, pivot and lobby locators), or the left hand at its own place inside `_5`, `_6`
and `_8`'s let-go spans. Another family's clips set other targets, or none:

| list (weapons) | `left_hand_ik` | `right_hand_ik` | fingers |
|---|---|---|---|
| AK family (nine files) | 10 (or 0 in a let-go span) | 10 | 8 |
| TT-33 (all pistols): `_loby` | 0 at frame 4 | 0 at frame 4 | 0 |
| TT-33: `_1`, `_2`, `_4` | 0 at frames 4, 5 | 10 at frames 4, 5 | 0 left, 8 right |
| PKP (the PKP, the Fort-401): both files | none | none | 0 at frame 0 |

So the PKP, whose clips never send an IK event, kept the AK's lobby locators for as long as it was
shown (stock leaves its hands on the gun's hand bones, the constructor's 4), and a pistol's left
hand went to its lobby locator until its own clip's knot at frame 4 or 5 and that knot's 300 ms
blend. Which targets the old player had (the clip and the time into it) made it "sometimes". Now
the lent clip leaves the new weapon's hands as constructed, as before patch 282: the new weapon's
own clip, picked at the next selection from its start, sets its own.

Not done, and why: carrying the old player's whole mixing tree over (capture_state,
deserialize_state, then resolve_links, below). resolve_links binds a tree's clips again by their
16-bit ids through the new player's own clip resolver (+E080h, 0x3958D0..0x395926), so the old
tree's clips would become the new weapon's clips of those ids, and its objects would be the new
weapon's; the lent clip goes through the game's own lexeme instead.

Measured (the bench of PR #3353, `SKHID_LOBBY_TIMING=on`): of six swaps, the four between the
TT-33 and AK-family weapons say "the old clip goes on in the new player, 518 ms (1901, 2378,
9002) into its interval" and then "the new weapon's own clip picked, blended in over the old one";
Mosin to PPSh "the clip playing goes on". The game ran to the end of the bench.

## Not built

- **A mixing tree carried over a swap.** Patch 282 (above) carries the idle clip instead. Read in
  the code, not tried: the engine can hand a mixing tree from one
  animation player to another with a time shift. animation_player::serialize_state (0x395A90)
  clones the tree (clone_tree 0x392420) with its times moved to a base of 1 000 000 000 ms less
  the tree's own time (+2Ch); deserialize_state (0x395B50) clones such a tree into the player's
  own buffer at a given time and makes it the player's tree (+E100h of the animation player, the
  player's +E850h); resolve_links (0x395690) then binds each node's object and drivers to the
  holder's (the nodes' +8, +10h, +30h are the old player's weapon's until then). A node's times
  can be shifted (0x3A6CB0, as the player's own clock change does, 0x3916A3..0x3916D2). What is
  missing: when two players' trees play the same clips (another weapon has its own item clips),
  and a game to try it in. The calls, read: capture_state 0x395AF0 (EAX the animation player, EDX
  a clone context whose +14h is a linear allocator {0, buffer, 7000h, 0}, [esp+4] the out pointer;
  `ret 4`) as base_player::serialize calls it at 0x2DB226; deserialize_state (EAX the animation
  player, [esp+4] a pointer to the state, [esp+8] the time, the player's +324h; `ret 8`) at
  0x2DB7EE; resolve_links (ECX the tree pointer, [esp+4] the animation player; `ret 4`) at
  0x2DB882. The attachments window needs none of it: its character is in the bind pose
  and its weapon is turned by patch 45 (above).
- **A closed helmet over a mask.** The movie's guess does not take the mask off (the server and
  relocate_item do), so the character may show the mask under the helmet until the answer, as the
  paper doll does. The shared rule of `lobby-view.md`'s stage 4 ends that.
- **An item bought into a slot** shows on the character at its answer.
- The queue in the exe: `lobby-view.md`, stage 4.

## The movie's calls

`ExternalInterface.call("srp_shown_kit", kit id, slot, item id, slot, item id, ...)`: the kit's id
(`profileId`), then a slot (0..22) and the item's id for every item the kit shown wears; uints.
An item bought by guess is told as id 0 (a guessed id never leaves the movie,
`lobby-prediction.md`): the character keeps its target until that item's answer.
The exe takes it at `lobby.callback` (order 4) and answers handled. A call it cannot read (no kit
of that id, an odd count, a slot that is none) changes nothing and is logged. The exe keeps what
it was last told; the movie may tell it the same kit again.

`ExternalInterface.call("srp_near_items", slot, item id, slot, item id, ...)`: the armour pieces
the player is near, the nearest first (above). The exe reads each item's look from the account's
record when it is told; a slot that is no armour's and an item the account has no record of are
left out. No argument: no piece is near.

## Timing

`SKHID_LOBBY_TIMING=on` (with patch 294's movie calls): `lobby timing:` lines in
`srp_patches.log`: the click (relocate_item), a skin or a player asked for (ms after the click),
the cook's stages on the resource threads with their thread, each cook query translated from the
combined model's end to the skin query's end and from a player's skin to the player (its class),
the player made (ms after that player was asked for), the skin's callback (ms after it was
asked for), the skin put on or the players swapped (ms after the click), on_player_ready's own
time, the longest frame from the click to a second after, and any lobby frame of 50 ms or more.
After a skin put on: "the renderer last saw that skin at its frame N, the one taken off at M"
(their +110h as the swap found them; 0 never, 4294967295 put on before and not seen since): N
below M is a swap the game's draw would have left without bones.

## Checks

- The crate's tests (`lobby_dress::tests`): the rules as sequences of events: what is not drawn
  does nothing; a new look is a skin, kept and put on at a frame; only the newest target is put
  on; the players are swapped only for other hands; a stale player is let go; the first player
  and a window's are the game's; the view is the target while it is of the server's kit; a look
  that fails twice is left.
- `check_lobby_dress_026g.py` (`lobby-dress`, Unicorn): the game's own lobby callback,
  setup_profile, on_player_ready, update's start and the lobby menu's unload run in the built exe
  through those sequences; a skin put on keeps every byte of the shown player but its model (its
  animation player and mixing tree in the middle of an idle clip); the scene calls; the skin
  put on seen (+110h all ones, the one taken off as it was; mt_draw's compare and the renderer's
  write as read); the player's profile not written; the shown copy's kit and part records; and the game's unload_to_profile,
  run for real over each player taken out, in the two crashes' shapes; a profile freed only
  after its player.
