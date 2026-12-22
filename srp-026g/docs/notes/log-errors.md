# The game log's error lines

The owner, 2026-12-22: "why there is still red in console" (the console draws the game's log, an
error red), "we want to fix all of them in our final release build", "we take no shortcuts". This
is every distinct error-level line of his 100 live games of 2026-12-12..22
(`game/logs/Survarium_<user>.<stamp>.log`, revisions 96 to 112), what writes it, and what was done.
A line that reports a real fault is fixed at its cause or stays, with the reason; only a line that
reports nothing is left out of the log (patch 174).

Counted with the timestamps and numbers taken out. Checked by loads: one headless load a level and
weather of every map the server's game data offers (`scripts/capture/capture.py`, 61 maps, nobody in
them; the 0.69 maps and level 8's night are not offered), with the exe and the files of this change:
no error line in any. The same loads before the material files wrote their lines on levels 1, 2 and 4.
What needs players or the lobby (the vertex pool with ten players, the sounds after a stall, the
lobby's windows, leaving a match) was not run.

| line (channel) | in 100 games | what writes it, and why | what was done |
|---|---|---|---|
| `Don't know how to export Resource 'LevelN_x'` (scaleform) | 2574, 26 a lobby load | the lobby movie's build left out the original's map pictures that `pictures/` replaces and kept their ExportAssets entries | the build exports nothing the movie does not define (`tools/actionscript/flash_tree.py` `exported`) |
| `TypeError: Error #1041 ... ButtonBar/updateRenderers()` (scaleform) | 99, one a lobby load | the shop list's stock sort tabs, taken off the list by code since 2026-11-02, still drew once with no renderer class | `flash/lobby_menu/placements.tsv`: the build places them nowhere |
| `!No enough memory in vertices pool, size:.., stride:..` (render) | 597 in 3 games | the vertex pool (22 chunks of 4 MiB) full: London (v0.42) with 4 and 10 players, a stock map as a session's sixth with 10; each refused buffer a D3D11 buffer of its own. A real shortage of 1 to 8 MiB | patch 491: 28 chunks (`client_patch.md` 3.88) |
| `cook(before erasing)` (render_pc_dx11) | 199: every map load, a lobby with grass | grass_cook::on_layers_loaded's trace, with no condition; 0.21d has it, 0.30a3 dropped it | patch 174 does not write it |
| `--initiating_disconnection` (network_core) | 111, every match's end | udp_match_connection::disconnect: the game closes its match link | patch 174 writes it as information |
| `network_client::close_current_match [disconnected_by_initiator]` (game) | 37 | the player left the match from the menu | patch 174 writes it as information; a lost connection's stays an error |
| `material not loaded: nomaterial`, `material not loaded for <model>/render : <surface>`, `Incompatible model settings`, `Incorrect model LOD settings` (render_pc_dx11) | 82 + 96 | a placed model's surface names no material (the engine asks for "nomaterial" and draws it flat grey), or its settings do not match its surfaces: the level borders' underground stand-ins (levels 2, 4, their v0.21 ports, the v0.11 Vostok and Chemical Plant), level 1's house_2, level 4's background (`terrrain_back`, grey since 0.26), the v0.11 railroad sign and signal, the v0.21 empty lamp, Vostok (v0.21)'s arsenal, Training Camp's campfire logs | `v011e-level-border-1.json`, `missing-materials-1.json`: each its own material (`missing-textures.md`) |
| `material not loaded: ported/v021d/decals/block_decal_rain` (render_pc_dx11) | 1 | School (v0.21)'s rain projects name a material the port never made | `missing-materials-1.json` makes it as the port made its `block_decal` |
| `Texture resources/textures/<t>.dds not found` (render): `debrisstone_bump` 33, `metal_column_05_fmap` 24, `uran_smap` 16, `vehicles_spec` 12 | 85 | materials naming a texture no build ships | `missing-textures-1.json` (the donor builds' own map, or the port's zero texture), pack `unshipped-textures@1` (`missing-textures.md`) |
| `can't allocate sound_propagator, memory pool is empty :(` (sound) | 63, in 22 ms of one game | the scene's 1024 propagators (patch 96; 196 in stock) all taken: the game had stood still for 17.6 s ("eating time: 17.639") and then played 14.75 s of a 10-player match in 0.28 s, every sound of those ticks at once | **stays**: it reports a real event, the stall. No pool holds 15 s of ten players' sounds at once; the fix is not to start sounds that are already over while the game catches up (the weapons' delayed sounds, play_sound_callback 0x297E20, or one gate in emit_sound_propagators_impl 0x5CFF0), and it needs a stall reproduced in a match to be made and checked. Not made |
| `TypeError: Error #1009 ... UpgradeWindow/wheelAttachments()`, `.../finishScroll()` (scaleform) | 58 + 3, on 12-16 and 12-17 | the attachment rows' scroll read its tween's `props`, which CLIK clears on its first tick | fixed in revision 102 (#4211); none since |
| `TypeError: Error #1009 ... Button/handleReleaseOutside()` (scaleform) | 17 in one game | a CLIK button pressed, dragged off and taken off the stage before the release took its listener off its own `stage`, null by then | `flash/lobby_menu/src/scaleform/clik/controls/Button.as`: off the stage the event came from |
| `TypeError: Error #1009 ... InventoryList/ApplyInventoryFilter()` (scaleform) | 1 | the sellers' list, filled again at a sign-in's texts with a seller's tab chosen, filtered without the filter's options | `InventoryList.fillSellers` passes them |
| `old items dictionary format` (game_core) | 17: two at each start on revision 105, one on 112 | items_dictionary_cook::on_configs_loaded, for each items_dict row below the one before it (then it sorts the table itself). Revisions 105 and 112 shipped a pack's rows after the last item; the content build's `client-dictionary-1.json` sorts them | the next content build sorts them; `release/build_content.py` now refuses a dictionary out of order |
| `assertion_failed ... applying several modifiers to the same key: [model]` (debug:) | 4 in one game, 12-13 | item_config_cook::translate_query: two `replace` modifications of one key on one item; the first keeps it | **stays**: no pair the server lets a weapon wear together has it, in today's data or that day's (every upgrade's keys scanned); the query held a record the server would not send (likely a retired scope variant beside an own camouflage), and the logs do not say which. Not seen in the 88 games since. To find it: one run that logs each cook's records at 0x2F1776 |
| `ACCESS_VIOLATION` (debug:) | 2, on 12-16, at a match's end | 0x30949F, physics::release_loose_ptrs_reverse reading outside its holder (`client_patch.md` 3.154); the other game's values do not resolve | fixed by patch 415, in revision 108; none since |
| `Can't change upload speed limit to value 256. Error code: [0]` (network) | 1 | torrent_client::change_upload_speed_limit_impl tests its pipe's error code the wrong way round: the line for a send that succeeded | patch 492 turns the test: the line for a failed send |
| `sign in: invalid user name or password`, `game: cannot connect to login server` (game) | 1 each | the login server's answer 0Ah; a refused connection (the server was being released) | stay: each reports what happened |
| `material not loaded for v069d_rudnya/srp_cluster/...` (render_pc_dx11) | 7 in one game | Rudnya (v0.69), retired 2026-12-12 | no project places it now |

The warnings (`resources <Warning> cook of '' [quid N][class 108] failed`, `lag during polling`,
`unknown command`) are not errors and were not part of this.
