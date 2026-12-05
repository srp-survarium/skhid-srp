# An armour change in the lobby (patch 300)

The owner, 2026-12-05: switching one armour piece means "having to wait for ~200ms and a freeze",
the idle animation starts over, and "I expect immediate results when I switch armor".

## What the stock lobby does for one piece

Proven in the code (`client-patches/README.md`, patch 300; `client_patch.md` §3.45):

1. The movie's drop calls relocate_item (0x288D60), which sends `46 00` through move_item
   (0x2706F0). The lobby link sends only when it is ticked, every 500 ms
   (network_client::tick 0x27B3B9: `now >= [0x2260AE4] + 1F4h`): 0..500 ms, 250 on average.
2. The server answers with the account (`87`); the lobby's refresh calls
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

- **At the click** (`lobby_dress.asked`, relocate_item before `46 00` leaves): moves that only put
  on or take off armour (slots 0..6) of the kit shown are applied to a copy of the account's
  profile (the server's rule: an item leaves every slot it was in; a take-off of an item not worn
  there changes nothing), under a revision of ours (`3 << 30 | n`), before the request leaves:
  the send tick and the round trip are off the path. Then, for a character that shows a player
  and makes none, when the shown kit and the new one differ in armour only:
  - **a look worn lately** (one of the last four the character took off, their combined skins
    kept referenced, keyed by the armour they show): its skin goes on the shown player at once,
    in the click's own frame;
  - **any other look**: the copy goes into the character's next copy and only its combined skin
    is asked for (class 55h, `combined_skin`, the player cook's own first request, whose result is
    the player's model, 0x202E0C..0x202E65; its user data, vtable 0x9FD7F4, the profile, the kit
    and the part records' byte). The old look stays drawn; at the query's end (dispatch_callbacks,
    the lobby's thread) the skin goes on the shown player. The character's query field holds the
    query meanwhile, so setup_profile waits for it as for a player.
  Otherwise setup_profile gets the copy and makes a whole player, as the game does.
- **The answer** (`lobby_dress.compare`, setup_profile before its early return): the account's
  kit that draws as the character's copy of the same kit shown or being made (its armour, slots
  0..6, and the weapon in its hands with its upgrades: slot 7, else slot 10, as
  base_player::initialize 0x2DADC6..0x2DAE05 takes it; mt_draw draws the held item alone) gives
  that copy its revision. setup_profile's early return (no player being made) or patch 48's
  `again` (one being made) then makes nothing again. That is the server confirming a click dressed
  at once, and any change of what is not drawn: ammunition, a pocket (a medkit), an artefact, a
  grenade, a second weapon behind the first (the game made a whole player for each, owner
  2026-12-05: "medkit shouldn't even affect anything"). A refused move comes back as the
  account's own kit: rebuilt, as before. The copy keeps its old pockets: the player shown is the
  pair of it and its inventory, and the next player made copies the whole account again.
- **A whole player made** (`lobby_dress.replacing`, on_player_ready with a player shown): when the
  kit made holds the same weapon in its hands as the one shown (what it draws differs in armour
  only),
  the shown player stays: it takes the new player's model and material, and the new player, never
  inserted, goes with the query's result as a cancelled one does. The kept looks are let go then
  (such a player may show what they do not know, a face).
- **Putting a skin on** is the same in every way: the shown player's model leaves the scene
  (remove_models_from_scene 0x1F24C0), its material comes off it (remove_model_material 0x25140),
  the new model enters at the player's transform (scene_renderer::add_model 0x21CD0) and the
  material is appended for both passes (0x24FE0), as player::add_model does. The player's
  animation player, the idle's clip, time and blend, the held weapon and the place are never
  touched.
- **Its profile stays the one it was made from**: the player's inventory (+10Ch) was made with
  it, and base_player::remove(1), on the game's next swap (0x284F46) or the lobby menu's unload
  (0x21D119, going into a match), runs inventory::unload_to_profile (0x2FD2D0) over the two: it
  reads the inventory's item of every armour piece the profile's kit wears (slots 0..6, no null
  check). So the kept player is put on a profile of ours (made once from the game's allocator,
  out of the character's three copies that setup_profile writes), a copy of the one it was made
  from, and stays on it while it is kept again; only the shown copy moves on. Revision 85 put it
  on the new copy: an armour piece put in an empty slot, then any change the game swaps for (a
  weapon, a medkit, the attachments window) or a match, read [0+260h] (0x2FD926, 0x2FD6ED; two
  crashes on 2026-12-05). The copy costs one operator= (about 6000 instructions) at a player's
  first keep; nothing waits for it. The profile is never let go (0x4634 bytes for the game's
  life): a player taken out may still be read until its last reference goes, at a time the game
  decides, so a fixed lifetime is the one no reader can outlive. It is written again only for
  the next player kept, when the one before it has been taken out (the game's swap, the lobby
  menu's unload); sign-out and a lost link leave the lobby through that unload too.
- The lobby menu's unload (`lobby_dress.unload` 0x21D106) lets the kept looks go (the match needs
  the memory). A skin being made keeps the character's query (+D2C4h): its cook reads copy
  shown+1, which a setup_profile with no query held would write. Its end clears the query; the
  character let go (+D2C9h), it puts nothing on, as the game's own player query ends.
- A skin not put on (none made, the player gone, no profile of ours) leaves setup_profile to make
  the player the game's way: a setup_profile that came while it was made (waiting, +D2C8h) from
  its own copy (shown+2), else the dressed copy (shown+1); nothing for a character let go.
- Anything else (another held weapon, a kit switch, the workbench, a squad panel, a made player
  let go) takes on_player_ready's own way.

## Measured (headless bench, 2026-12-05)

A local game in a headless display (Xorg dummy, 1920x1080, about 14 frames a second on that
display: frames of 60 to 90 ms), its own local server, the account `BonusTest`. A local driver
(not in the patch) swaps one kit slot every 4 to 6 s between two items through move_item, as
relocate_item sends it, and gives the click to patch 300 as relocate_item does. Times are
`SKHID_LOBBY_TIMING`'s; armour = helmet, mask, torso, back, legs, gloves, boots, each changed four
times (25 to 30 changes a run).

| | click to the new piece drawn, median (min..max) | longest frame from the click to 1 s after, median (max) |
|---|---|---|
| main (patch 300 off) | 1454 ms (1075..2161) | 123 ms (201) |
| whole player made at the click, put on the shown player | 1129 ms (365..1858) | 127 ms |
| its skin alone made at the click | 950 ms (588..1390) | 97 ms (134) |
| a look worn lately (toggling helmet and torso) | 0 ms: the click's frame (27 of 30 changes) | 110 ms (160) |
| a weapon (the game's own way, all builds) | 1055..1397 ms | 102..121 ms |

Where the stock wait goes (main, per change): the request waits for the lobby link's tick
(click to the player asked: 50..510 ms, about 260); the player's cook: its config 15..25 ms, the
kit items' configs about 50 ms, the skin made from about 70 ms, its part meshes read by about
130 ms, its materials and textures loaded at 150..790 ms (the new piece's textures: the others are
the shown skin's, still referenced), the whole player made at 840..1900 ms (the rest: the
inventory's items and the player's other subresources). on_player_ready's own time is 0.1..0.2 ms:
the swap itself is no freeze. With the skin alone, the skin is finished 300..1060 ms after the
click (its textures) and shown about 300 ms later: the query's end passes through the resource
queries' dispatch (several frames on this display).

What stays: a look not worn lately waits for its new piece's textures (and, the first time an
item with a camouflage or decals is worn, its bakes; patch 121's cache keeps them after) and the
dispatch. To make every change the click's frame: the combined skin draws its parts by tag
(scene_renderer::set_model_visible 0x253E0 hides tags 0, 5, 6, 7 for first person,
player::set_head_visibility 0x1F37A0), so the old piece can be hidden at once; a skin of the new
piece alone, cooked ahead (when the inventory shows the item), skinned to the player's bones each
frame (after mt_draw's bones, `player_draw.post_bones`), would show it in the next frame while the
combined skin is made behind it. Not built.

## Timing

`SKHID_LOBBY_TIMING=on` (with patch 294's movie calls): `lobby timing:` lines in
`srp_patches.log`: the click and what was done with it, the player's query, the cook's stages on
the resource threads (the player's config, the kit items' configs, a skin made, its part meshes,
its materials), the character shown (ms after the click, the cook, on_player_ready's own time, the
model put on or the players swapped), the longest frame from the click to a second after, and any
lobby frame of 50 ms or more.

## Checks

`check_lobby_dress_026g.py` (`lobby-dress`, Unicorn): the game's on_player_ready in the built exe
and the original; an armour change in the middle of an idle clip keeps the shown player byte for
byte but its model, material, profile and boots' materials (the clip, interval, time and weight
the same), the scene calls (remove, add, material twice); a weapon change, a cancelled player and
a squad panel the game's swap; the original's swap. The kept player's profile is its own, the kit it was made with, and
the game's unload_to_profile, run for real, walks it with the inventory at the next swap and at
the lobby's unload, in the two crashes' shapes (revision 85's code faults at 0x2FD926 and
0x2FD6ED there). The skin path and the kept looks are measured
in the game (above), not emulated. The pure rules (`planned`, `armour_only`, the
character's states) are the crate's unit tests.
