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
  there changes nothing), and setup_profile gets it at once under a revision of ours
  (`3 << 30 | n`). The player is asked for before the request leaves: the send tick and the round
  trip are off the path.
- **The answer** (`lobby_dress.compare`, setup_profile before its early return): the account's
  kit, its items (id, dict id, upgrades) those of the character's copy made from our revision,
  gives that copy its revision. setup_profile's early return (no player being made) or patch
  48's `again` (one being made) then makes nothing again. A refused move comes back as the
  account's own kit: rebuilt, as before.
- **The new player** (`lobby_dress.replacing`, on_player_ready with a player shown): when the kit
  made differs from the one shown in armour only (the same weapons, ammunition and pockets), the
  shown player stays: its model leaves the scene, it takes the new player's model and material
  (the new skin), the new model enters the scene as player::add_model puts it there, and the new
  player, never inserted, goes with the query's result as a cancelled one does. The animation
  player, the idle's clip, time and blend, the held weapon and the place are never touched.
- Anything else (a weapon, a pocket, a kit switch, the workbench, a squad panel, a made player
  let go) takes on_player_ready's own way.

What stays: the new skin's cook on the resource threads (the old look stays shown meanwhile),
and the first time an item with a camouflage or decals is worn its bakes (patch 121's cache keeps
them after).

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
a squad panel the game's swap; the original's swap. The pure rules (`planned`, `armour_only`, the
character's states) are the crate's unit tests.
