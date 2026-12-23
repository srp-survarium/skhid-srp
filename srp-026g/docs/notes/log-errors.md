# The game log's error lines

The owner, 2026-12-22: "why there is still red in console" (the console draws the game's log, an
error red), "we want to fix all of them in our final release build", "we take no shortcuts". This
is every distinct error-level line of his 100 live games of 2026-12-12..22
(`game/logs/Survarium_<user>.<stamp>.log`, revisions 96 to 112), what writes it, and what was done.
A line that reports a real fault is fixed at its cause or stays, with the reason; only a line that
reports nothing is left out of the log (patch 174).

Counted with the timestamps and numbers taken out. Checked by loads: one headless load a level and
weather of every map the server's game data offers (`scripts/capture/capture.py`, 61 maps, nobody in
them; the 0.69 maps and level 8's night are not offered), with the exe before patches 493 and 494 and the files of this change:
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
| `can't allocate sound_propagator, memory pool is empty :(` (sound) | 63, in 22 ms of one game | the scene's 1024 propagators (patch 96; 196 in stock) all taken: the game had stood still for 17.6 s ("eating time: 17.639") and then played 14.75 s of a 10-player match in 0.28 s, every sound of those ticks at once | patch 494: while a frame after a stall catches up, a one-shot sound played by one of its steps is stamped with how late it is played (the frame's clock less its step's end); on the sound thread a layer whose delay and length are both past gets no propagator, any other starts that far into its life (README, "Sounds already over are not started after a stall"). The stall itself is #4585 (likely the whole machine held on 12-18: the compositor and the audio server were late too). Reproduced on a replay stopped 30 s with the stock pool of 196 (987 lines); not yet run with the patch |
| `TypeError: Error #1009 ... UpgradeWindow/wheelAttachments()`, `.../finishScroll()` (scaleform) | 58 + 3, on 12-16 and 12-17 | the attachment rows' scroll read its tween's `props`, which CLIK clears on its first tick | fixed in revision 102 (#4211); none since |
| `TypeError: Error #1009 ... Button/handleReleaseOutside()` (scaleform) | 17 in one game | a CLIK button pressed, dragged off and taken off the stage before the release took its listener off its own `stage`, null by then | `flash/lobby_menu/src/scaleform/clik/controls/Button.as`: off the stage the event came from |
| `TypeError: Error #1009 ... InventoryList/ApplyInventoryFilter()` (scaleform) | 1 | the sellers' list, filled again at a sign-in's texts with a seller's tab chosen, filtered without the filter's options | `InventoryList.fillSellers` passes them |
| `old items dictionary format` (game_core) | 17: two at each start on revision 105, one on 112 | items_dictionary_cook::on_configs_loaded, for each items_dict row below the one before it (then it sorts the table itself). Revisions 105 and 112 shipped a pack's rows after the last item; the content build's `client-dictionary-1.json` sorts them | the next content build sorts them; `release/build_content.py` now refuses a dictionary out of order |
| `assertion_failed ... applying several modifiers to the same key: [model]` (debug:) | 4 in one game, 12-13 | item_config_cook::translate_query: two `replace` modifications of one key on one item; the first keeps it. No pair the server lets a weapon wear together has one, in today's data or that day's (every upgrade's keys scanned). Revision 96 put a scope's retired variant (it sets `object/model`) into a window weapon's record, in patch 48's click preview and the lobby dress's modules made ahead; beside the weapon's own camouflage (`object/model`, `data/srp_gun`) that is a second replace of `model` alone, as the lines say: most likely the modules made ahead (`client_patch.md` 3.159) | the variant lookups went in revision 100 (every record holds the upgrade item's own dict id); none since. Patch 493: should it come again, the lines before it name the item, the key and every modification the cook applied, where each came from (default, own record, upgrade with its slot), the one that stays and the one dropped |
| `ACCESS_VIOLATION` (debug:) | 2, on 12-16, at a match's end | 0x30949F, physics::release_loose_ptrs_reverse reading outside its holder (`client_patch.md` 3.154); the other game's values do not resolve | fixed by patch 415, in revision 108; none since |
| `Can't change upload speed limit to value 256. Error code: [0]` (network) | 1 | torrent_client::change_upload_speed_limit_impl tests its pipe's error code the wrong way round: the line for a send that succeeded | patch 492 turns the test: the line for a failed send |
| `sign in: invalid user name or password`, `game: cannot connect to login server` (game) | 1 each | the login server's answer 0Ah; a refused connection (the server was being released) | stay: each reports what happened |
| `material not loaded for v069d_rudnya/srp_cluster/...` (render_pc_dx11) | 7 in one game | Rudnya (v0.69), retired 2026-12-12 | no project places it now |

## The yellow lines

The owner, 2026-12-23: "and often yellow too", "this confuses not just me but other players and they
send reports". Every distinct warning of his 100 games of 2026-12-12..22 and of 8 local test games.
Left out: Scaleform's own (empty lines, `ExternalInterface.call`), `out of rt pool` and `baked occlusion`,
which are other changes'.

| line (channel) | in 100 games | what writes it, and why | what was done |
|---|---|---|---|
| `cook of '' [quid N][class 108] failed` (resources) | 8577 in 75 games, up to 459 a game, the most in one run of them 172 in half a minute | camouflage_decal_baker_cook::on_type_textures_baked (0x134450): a bake whose four textures all failed. bake_decals (0x129830) asks for one of every part whose item has `camo_available`, worn plain too, for the surface's own camouflage; 104 of the 504 torso and leg parts have none (the premium looks, the STK2 outfits, the exoskeleton bodies, Black Market 5's jacket). Once a part for each character made (the lobby's looks, every player of a match), not a loop. The player lost nothing: the part is drawn with its own textures. The cost: five queries, the part's textures and its missing masks loaded for them, the character's model waiting some frames. Stock code; no file is missing | patch 497: the bake is not asked for. Should the line come for a real fault, it names the bake: `(camouflage bake of <name>)`, still yellow |
| `cook of 'resources/textures/<diffuse>_aoac.dds' [quid N][class 5] failed` (resources) | 291 | two causes. The 32 helmets that take a decal have no camouflage of their own; their bakes asked for its mask, which nothing would read. And the 14 Metro workshop guns take a camouflage and had no masks: 69 textures, and the short magazine of the retired premium AK-74N. A camouflage on one showed nothing | the exe asks for no mask without a camouflage layer (`weapon_camo.rs`), nor for a bake of a gun's glass; packs `metro-weapons-camo@1` and `metro-weapons-hard-camo@1` are the 70 masks |
| `cook of 'unused string' [quid N][class 116] failed` (resources) | 137, each match's start | game_world::set_game_project (0x1F83D0) asks for the map's portal system; portal_sector_structure_cook::translate_query (0x1390C0) fails it for a project with none, 282 of 292. Nothing is wrong | patch 498: the query says it may find nothing, the engine's own flag for that (0x1F85BC) |
| `unknown command [deserialize_player_state]` (core) | 15 | the key P, push to talk, is also the default of a developers' action whose console command this build does not have (0x23FE00, and the free camera's 0x2494D0) | patch 498: the action and its twin run nothing |
| an empty line after `error during connecting: ...` (login) | 6 | eight texts of the login and lobby links end with a line break of their own | patch 498 ends them without it; the line itself stays |
| `material not found ...` (render_pc_dx11) | 18 | cook_intermediate_data::find_material_index (0x122D50): the surfaces of the red table's `material not loaded` rows (level 4's background, Rudnya (v0.69)) | the material files of that table; Rudnya is retired |

## Stay, and why

Each reports something that happened to this player's connection or match, or to what they typed.

| line (channel) | in 100 games | what it means |
|---|---|---|
| `change input (client <name>): input is moved N => N` (net_sync) | 3724 in 7 games | game_world_core::change_player_input (0x1FAB50) and change_input (0x1FB730): a player's input came later than its tick and was put at a later one. The owner, 2026-12-23: "those are fine since those are real" |
| `inconsistency in acknowledgements bits - skipping (very old packet?)` (network_core) | 348 in 2 games | udp_match_connection::update_local_acknowledgements (0x3FD7E0): a packet older than one already read came after it; its acknowledgements are skipped, and nothing is lost by that |
| `lag during polling : N` (network) | 218 in 49 games | network_world::tick (0x110B80): the network was polled 100 ms or more late: the game or the computer stood still |
| `--- FULL RESYNC ---` (net_sync) | 52 in 22 games | game_world_core::deserialize (0x2D0B70): the whole match was taken again from another's world |
| `big time lag (N) => skipping animation events` (animation) | 37 in 18 games | animation_player::skip_time_if_needed (0x3915F0): the animations jumped over a stall |
| `cannot discard local player input: too new` (game_world_core) | 16 in 4 games | game_world_core::discard_player_input (0x27D820): an input to take back is newer than the history held |
| `request REJECTED, reason: older than last resync` (net_sync) | 3 in one game | change_player_input: an input from before a resync, refused |
| `error during connecting: Connection refused` (login) | 6 in one game | the login server did not answer |
| `unknown command [...]` (core) | 2, and 3 in the tests | a command typed in the console that this build does not have |

Not solved: in the lobby's decal editor two games asked for a head's mask
(`ported/faces/stk2_neutral_01_head_aoac`, `renesanse_novice_combat_head_aoac`), and one of them made a
2048x2048 bake of it with the helmet's decal: for some kit the decal's surface is the head's, not the
helmet's. The line is gone with the needless mask; the misplaced decal is not looked into.
