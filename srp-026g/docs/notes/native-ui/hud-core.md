# HUD, the core: the screen's interface and parts

What the HUD movie shows in every match: the player's body and ammunition,
the quick slots, the two maps, the Tab list, the chat, the kill feed, the
prompts, the kits, the tasks, the death view and the screen effects. Read
2026-12-29 from the ActionScript, the converted panels, the 0.26g executable
(addresses are its VAs, base 0x10000), the patches and the art of
`flash_movies/hud.swf` in revision 116. Nothing was run then. HC1, HC2 and HC4 are
written since, and what they found is corrected here.

**The boundary.** [hud-modes](hud-modes.md) has what depends on the game mode:
the match bar with its time and respawn line, the pre-match countdown, the
rows under the bar, the short messages, the mode notice, Freeze Tag's line,
the round's black, the modes' marks on the maps, the solo ranking and the
faction headers of the Tab list, and the forced interface of Blackout and
Faction Wars. Everything else is here. This note lists the calls of the whole
movie; the modes' ones are short here and full there.

Paths: ActionScript files are under `flash/hud/src`, controls under its
`survarium/controls` unless said, converted files under
`client-ui/panels/src`. `symbols.rs`, `controls.rs` and the like are those of
`panels/src/hud`. The document class is `HUD.as` (3,167 lines), converted at
`symbols.rs` 2776-9041.

## Calls in

94 calls reach the movie: 58 functions the executable calls, 31 more that only
our patches call, the item dictionary, three fields the executable sets, and
the chat's send function. "Frame" is a drawn frame of a match, at the start of
`update_player_icons` (0x23AA10). "Tick" is `update_ui` (0x23B200), at most
every 40 ms. Types are the sender's own: UInt, Int, Number, Bool, String.

### The match and the whole interface

| Path | Arguments | Sent by | Effect |
| --- | --- | --- | --- |
| `root.reset` | none | `initialize_match`, 0x234AE8. Patch 62 wraps this call | Every part back to a match's start. The movie is new then: `game_world::load` asks for one each match (0x1F8F0E), its cook makes one anew for each question (0x1ED880, reuse 0), and `initialize_resources` puts it in (0x233F40, from 0x1F8970). A late join's install tells the reset again to the same one. Read in the code, not watched in a run |
| `root.set_localization_data` | Object, key to String: the dictionary `hud_strings` | 0x2346E0, once when the hud's resources are ready; again after a key is rebound (patch 212) | All texts by key. A shown offer and the countdown are written again |
| `root.itemDescriptor.setItemsDictionary` | Array of item rows | `fill_items_dictionary_impl`, 0x286410, from `initialize_match` | The kit panel's items. Used of a row: `dictId`, `name`, `category`, `icon_row`, `icon_column`, `is_stack`, `additional_slots` |
| `root.set_game_stats` | UInt state 1..3, UInt fps, UInt ping, Bool, Bool, both always false | 0x23D070, each tick when a value changed | The line at the top left. The state is the icon's frame: 1 while the network client counted nothing in the last second (0x3521E0), 2 for one or two, 3 from three on. The flags were for a red number: the game never sets them (0x23D22F, 0x23D270) |
| `root.show_warning_indicator` | none | `game_world::on_resync`, 0x1F97EA | The two resync clips play once from frame 1 |
| `root.show_tutorial_slide` | Bool, UInt | 0x23D2D0, `on_match_ready` and 0x248FE0 | None: the function is empty |
| `root.damage_fill_names` | Array of Object `index`, `name` | `initialize_resources`, 0x23468C | None to see: the panel it fills is never shown |
| `root.hide_interface` | Bool | patch 62, the hide key; `false` after `root.reset` | The interface hides or shows. Ignored while a mode forces it, and undone by a mode's word that it does not |
| `root.interface_hidden` | none, answers Bool | patch 62, on the key. The host asks by `Query::Hidden` | Whether it is hidden |
| `root.srp_hud_options` | 5 UInt: hit markers (0 all, 1 kills, 2 none), hide scores, hide crosshair, map names, minimap names | patch 83, at a change and to a new movie | Those five settings |
| `root.srp_perf_readout` | 8 UInt, 10 with video memory, or none | patch 285, each second while on; none once turned off | The readout: fps, frame time in tenths of a ms, worst frame ms, render %, game %, GPU wait %, Present %, limit code, memory used and its budget in MiB |

### The player

| Path | Arguments | Sent by | Effect |
| --- | --- | --- | --- |
| `root.set_body_part_hp` | UInt part 1..6, Number health 0..1, Number break point | 0x2370E0: all six at first, then each tick a part whose share or break point changed by more than a hundredth | The part's colour on the body |
| `root.reset_damage_indicator` | none | `on_player_killed` 0x237D28, `clear_player` 0x23B59D | The hit marks go. The body keeps its colours |
| `root.hit_player` | Number direction in radians, Number amount | 0x2372F0, on a hit's world event | A red mark round the centre, from that side. The amount is a constant and not used |
| `root.show_stamina` | Bool | 0x23A1A0, with `show_slots` | The stamina bar |
| `root.set_stamina` | Number 0..1 | 0x23C340, at each change | Its length. It flashes when it falls |
| `root.update_current_player_weapon_stats` | Array of Object `icon` UInt, `name` String, `count` UInt; UInt active ammo; UInt fire mode; Bool shown; UInt rounds; Bool crosshair shown; Number crosshair size; UInt selected ammo | 0x23B820, each tick when any of it changed, so every tick while the crosshair moves. `weapon::draw` fills it (0x245022): at most 16 kinds; the fire mode is the entry of `fire_queue_types` as a byte, so 255 for automatic, and 0 without a weapon; the rounds are 0 while the active kind is not the selected one; shown is the player alive | Ammunition and crosshair together |
| `root.crosshair_enemy_hit` | Number 0..1, UInt ms (200), Bool killed, Bool debug (always false) | `draw_damage_collector` 0x23838C, `crosshair_enemy_hit_killed` 0x23D032 (value 1). Patches 167 and 191 decide when | The hit marker |
| `root.srp_hold_charge` | 2 UInt: cell 0..5 or 6 for the crosshair; 0 none, 1..999 filling, 1000 fired | patch 258, while a key with a hold is down | The charge on a quick cell, or round the crosshair, also for a cell without an item |
| `root.add_effect` | UInt effect 0..4, UInt priority, a byte: 2 the grenade, 1 blood, 0 pain in the game's data | 0x23C100, the hud effect presenter: at an effect's start (0x2A98DA), with `update_effect` 0 after it, and for one a corrected world brings back (0x2A9A86), without | 0 pain, 1 to 3 blood drips, 4 grenade. A start comes also while the effect runs |
| `root.update_effect` | UInt effect, Number | 0x23C1F0, each tick of the world while it runs | Strength 0..1 for 0 and 4, a frame number with a fraction, 0 to 110, for 1 to 3 |
| `root.remove_effect` | UInt effect | 0x23C2E0 | |
| `root.set_dead_black` | Bool | patch 196, at a change | The view black while dead |

### Quick slots, prompts, feed and tasks

| Path | Arguments | Sent by | Effect |
| --- | --- | --- | --- |
| `root.show_slots` | Bool | 0x239C60, when the player comes alive, dies or leaves | The quick slots |
| `root.fill_slot` | Object: `slot_id`, `icon_row`, `icon_column`, `count`, `cooldown` (0..100), `timer` (seconds), `is_artefact` (0, 1), all UInt; `enabled` Bool; `hotkey` String, left out without one | `create_slot_value` 0x239CC0 for `update_quick_slot` 0x23A200, at a change, but at every tick for an artefact and for a cell without an item (0x23A275), and for `clear_quick_slot` 0x23A380; cell 6, the worn tank, by patch 254 | One cell. `enabled` is a count above 0 or `is_artefact` (0x239D88), so it says nothing of its own. An empty container is an artefact with icon 0, 0 and count 0 and keeps its cell; a cleared cell is the same without `is_artefact`; a used up stack still sends its icon, for the drug that works on |
| `root.set_quick_slot_activity` | 4 UInt slot, phase, remaining, duration; a fifth, power in millionths, with phases 5 and 6 | patch 77, at every tick for each cell, before that cell's `fill_slot` | 0 nothing, 1 waiting, 2 active, 3 stopped by a bullet, 4 Oxygen Rush, 5 and 6 a worn artefact (remaining: uses, duration: the copy's id), 7 disabled |
| `root.set_context` | String, Int percent, Int ms | 0x23A430 (progress, 500), 0x23A560 (a hint, 0, 1000; also an empty text) | The use prompt. The third is not used |
| `root.show_artefact_offer` | String key, or String key and String value; an empty key for none | patches 78, 85, 180 and the range desk through `artefact_carry.rs`, 171, 270 | A pickup's prompt, over the use prompt |
| `root.set_warning_message` | String, Int ms (1000) | 0x23A720, `network_client::tick` without an answer | "Connection lost", again and again |
| `root.add_log_message` | Object: `action_id` 1..5, `who_name`, `who_team` 0..2, `victim_name`, `victim_team`, `object_icon`, `extra_icon`, `mastery_icon` (always 0); a death also `penetration_icon`, `ricochet_icon`, `pain_icon` (0, 1). A team is 0 an ally's, 1 an enemy's, 2 the player's own name | 0x2381A5 (1 a kill, 2 a suicide), 0x237BE2 (3 to 5, a battery). Patch 67 adds the last three | A row of the kill feed |
| `root.srp_voice_talking` | 0 to 40 String, a name and `"mate"` or `"opponent"` in turn | patch 66, at a change | Who is speaking |
| `root.show_quests_progress` | Bool | 0x233C50, twice a match start | The tasks, a setting |
| `root.set_quests_alpha` | Number | 0x233CC0, the same | Their alpha, a setting |
| `root.set_quests_progress` | Array of Object `faction_id`, `quest_icon` UInt, `current_progress`, `required` Number, `is_ratio` Bool, `tasks` an Array of Object `text` | 0x23C930, from `refresh_quest_ui_data` (0x2A2FD0), at most once a second and only when a checksum of the tasks changed. The first list of a session comes also when it is empty (the checksum begins as -1, 0xACFC98). Four fit the game's table (0x2A35E0), a faction gives three. `is_ratio` is set for two kinds of the fourteen: kills a death (1 to 2.5) and the share of shots that hit, in per cent (15 to 45). All others are whole numbers, 1 to 15 asked for. Each of the 369 quests has one text, with its number after it | The tasks. `faction_id` is not used |

### The maps

| Path | Arguments | Sent by | Effect |
| --- | --- | --- | --- |
| `root.set_minimap_position` | UInt: 0 top, 1 bottom, 2 hidden | 0x233BE0 | Where the corner map is |
| `root.set_minimap_props` | Object `map` String, the project's name | 0x2392B0 | Loads a map's picture on both maps |
| `root.set_rotable` | Bool | 0x239BF0, at a map and when the setting changed | Whether the corner map turns |
| `root.update_local_player` | Number x, Number y, Number radians, UInt team | 0x239A30, each tick | The arrow, the corner map's ground, the hit marks' turn. The team is 0 or 1. The code has a 2 for no player, but returns before it without one (0x239A59) |
| `root.update_players` | Array of Object `player_id` UInt, `team` UInt, `player_pos_x`, `player_pos_y`, `player_rotation_in_rad` Number, `is_local_player`, `is_carrying_item`, `is_squad_player` Bool | 0x239420, each tick | The players' dots, only those listed |
| `root.update_objects` | Array of Object `id` UInt, `type` String, `pos_x`, `pos_y` Number | 0x238530, when the hud's state changed | The objects: `base`, `base_highlighted`, `base_enemy`, `artifact`, `battery_spawn`, `resupply` |
| `root.show_map_names` | Bool | patch 82, at each change of Alt | Names on the Tab map |

In one tick (0x23B477 to 0x23B49F) the game sends the objects, `set_rotable`, the
own player, then the players. Before the own player is in the world (a late
join) only the players come.

### The Tab list and its menu

| Path | Arguments | Sent by | Effect |
| --- | --- | --- | --- |
| `root.player_list.players.team1.text`, `.team2.text` | a field set to a String | `initialize_match`, by `SetVariable` 0x511590 | The team names |
| `root.player_list.players.team2.textColor` | a field set to a UInt | 0x234CF5 | The second name's colour |
| `root.list_set_players` | Array of Object `id`, `team` (1 ally, 2 enemy), `ping` (always 66), `rank`, `artifacts` (both always 0) Int, `name` String, `squad_id` (0 none, up to 255), `squad_state` (1 with a squad, else 0) UInt | 0x23540B, and again after a late join, in the order of the places | All rows, and the names on both maps |
| `root.list_update_player` | Object `id`, `kills`, `deaths`, `rank` (the points, 16 bits signed: they fall below 0), `ping` (always 66), `artifacts` (always 0) | 0x236D30, while Tab is held at each tick for every place, changed or not (0x23B421 to 0x23B475) | One row |
| `root.set_online_player` | String name with its tag, Bool | 0x23A7F0, the same, before the place's scores | A player who left is grey |
| `root.show_player_list` | Bool | 0x2384C0, when Tab goes down or up | The list with its map, and the task texts |
| `root.srp_player_menu` | 4 UInt: place, may befriend, may mute, muted (0 no, 1 hidden, 2 masked) | patch 86, the answer to `srp_player_menu` | Opens the row's menu |
| `root.srp_voice_menu` | 3 UInt: place, offered, muted | patch 66, the answer to `srp_voice_menu` | Its voice entry |
| `root.srp_friend_request` | 2 UInt: place, sent | patch 86 | The menu's answer line |
| `root.srp_chat_mute` | 2 UInt: place, sent | patch 86 | The same |
| `root.srp_voice_mute` | 2 UInt: place, done | patch 66 | The same |

### The kits

| Path | Arguments | Sent by | Effect |
| --- | --- | --- | --- |
| `root.setup_player_profiles` | Array, up to 3, of Object `name` String, `level`, `state` (0 ready, 1 not, 2 premium), `item_slots`, `artifact_slots`, `items`: Array of Object `dictId`, `slotId` Int, `condition_or_stack`, `enabled` on some and then always true | 0x2362E4, `initialize_match` | The tabs |
| `root.select_player_profile` | UInt | 0x238427, just before the next | The chosen tab, without an echo |
| `root.show_profiles_selector` | Bool | 0x2383B0: `true` when dead or before the start, `false` when a kit is chosen or the player lives | The kits |
| `root.select_kit_key` | UInt 0..2 | patch 58, keys 1 to 3 after the kits were up 1 s | As a click on that tab, unless the chat is typed in |
| `root.srp_kit_preview` | 10 UInt: kit, pockets, containers, own artefacts, six dictionary ids | patch 530, the answer to `srp_kit_preview` | The panel's last row |

### The chat

| Path | Arguments | Sent by | Effect |
| --- | --- | --- | --- |
| `root.chat`, member `send_function` | a function of the game | `chat_handler::set_mode`, 0x209430. The host turns it into `Connection::Chat` | Binds the send |
| `root.set_channels` | Array of 10 Object `id` UInt 0..9, `color` String | 0x208170 | The style of each channel's lines: always `White`, but `Red` for 2 and `Green` for 8 |
| `root.add_tab` | Object `id`, `channel_to_send`, `icon` UInt, `name` String, `closable`, `save_history` Bool, `channels` Array of UInt | 0x209710: team, match, squad, clan and private tabs, at any time | A channel to type into |
| `root.remove_tab` | UInt | `set_mode`; the squad's and the clan's news | |
| `root.set_local_player` | String | 0x209AC0 | The own name, for the chat and the Tab list |
| `root.add_chat_message` | Object `type` UInt, `name`, `abbr`, `color`, `text` String, `tab_id` UInt, some left out | 0x208AD0. Patch 58 may drop lines | A line, or a line of the room's history |
| `root.focus_chat` | Bool | `chat_handler::focus`, 0x209B30 | Opens or closes the input |
| `root.next_tab`, `root.previous_tab` | none | 0x208870, the tab key without or with Shift | |
| `root.finish_typing_message` | none | 0x208870, Enter | Sends the line |
| `root.active_tab_id` | none, answers UInt | 0x2089D0, 0x208AD0. The host asks by `Query::ActiveTab` | The tab typed into |

### The modes

Full in [hud-modes](hud-modes.md). They are calls into this same screen.

| Path | Arguments | Sent by |
| --- | --- | --- |
| `root.set_game_type` | UInt 2, 3, 4, 5, 8, 12, 13, 19, 20 | 0x234D6B |
| `root.set_artifacts_required` | UInt, types 2 and 3 | 0x234E4B |
| `root.set_tickets_required` | UInt, type 4 | 0x234DD5 |
| `root.show_game_info` | Bool, always true | 0x23576C |
| `root.show_pregame` | Bool | 0x236B27 |
| `root.set_pregame` | String | 0x236C00 |
| `root.set_match_time` | String | 0x236A9C, 0x235904 |
| `root.set_respawn_time` | String | 0x236D01. The death view here reads it too |
| `root.set_game_progress` | 2 UInt | 0x2365BF |
| `root.set_last_players` | 4 UInt, type 4 | 0x2367D1 |
| `root.set_parameterized_message` | String, UInt size, UInt % down, UInt ms | 0x2376CF, and patches 53, 142, 171, 270, 279 |
| `root.research_update` | 5 + 10n Numbers | patch 53 |
| `root.artefact_hunt_update` | 30 Numbers | patch 171 |
| `root.catch_battery_update` | 18 Numbers | patch 270 |
| `root.catch_battery_held` | 20 UInt | patch 270 |
| `root.arms_race_kills` | 20 UInt | patch 279 |
| `root.freeze_tag_score` | 3 UInt | patch 160 |
| `root.freeze_tag_update` | 7 UInt | patch 160 |
| `root.freeze_tag_rows` | UInt, a bit a place | patch 160 |
| `root.freeze_tag_revealed` | UInt, a bit a place | patch 160 |
| `root.freeze_tag_reveal` | 4 UInt | patch 160 |
| `root.set_ffa_progress` | 3 UInt | patch 142 |
| `root.force_interface_hidden` | Bool, or Bool, Bool | patch 65 |
| `root.srp_faction_wars_teams` | 2 UInt | patch 65 |
| `root.mode_notice` | Bool | patch 214 |

Sent, and no function of the movie: `root.set_viewport` (two values,
`movie_view::set_viewport` 0x2AF4D2, to every movie) and
`root._itemDescriptor.setItemsDictionary` (the lobby's spelling, sent after
the hud's). The host drops both today. A screen must refuse them without
stopping.

In the old movie, never called (50):

- the interface: `create_bitmap_data`, `interface_forced`,
  `show_players_list_button`, `show_premium_players`, `show_debug_damage`,
  `part_hp`, `set_teams_names`, `setTeams`, `set_capture_progress`,
  `set_match_time_progress`, `freezeNotice` (a check harness reads it);
- the player: `add_blood_drip`, `set_player_hp`, `crit_part`,
  `set_radiation`, `set_toxic`, `set_bleeding`, `show_radiation_indicator`,
  `play_radiation_hit`, `set_radiation_progress`, `set_oxygen`,
  `crit_player_body_part`, `set_body_part_state`, `heal_player_body_part`,
  `on_hit_v`, `set_crosshair_size`, `set_crosshair_damage`,
  `set_crosshair_position`, `set_weapon_fire_queue_size`,
  `set_weapon_ammo_size`, `set_weapon_ammo_type`, `set_ammo`, `fill_slots`;
- the texts: `show_context`, `hide_context`, `show_context_message`,
  `set_context_message`, `hideContext`, `hideParameterized`, `add_points`,
  `show_container_icon`, `hide_container_icon`;
- the chat: `show_chat`, `set_mode`, `clear_channel`, `start_message`,
  `actualInput`, `tab_channel` (its target does not exist),
  `set_friends_list` and `focus_tab` (the executable sends both to the lobby
  only: 0x28B540, 0x209C20 from `find_players`).

Called by the movie itself only: `set_fps_stats`, `set_latency_stats`,
`updateStatsWarning`, `show_oxygen`, `show_crosshair`, `show_ammo`,
`clear_minimap`, `hideWarning`, `set_artifacts_progress`, `on_hit`,
`onRender`. Tests call `set_fps_stats`, `show_chat` and `focus_tab` from
outside.

## Calls out

| Name | Arguments | When |
| --- | --- | --- |
| `profile_changed` | Number 0..2 | Another kit's tab is chosen by a click or a kit key. The game answers with `show_profiles_selector(false)` |
| `srp_kit_preview` | String `"0"` to `"2"` | The pointer comes onto a playable kit's tab |
| `srp_voice_menu`, then `srp_player_menu` | String place | A right click on another player's row |
| `srp_add_friend` | String place | The menu's entry |
| `srp_chat_mute` | String place, String `"1"` hide, `"2"` mask, `"0"` neither | The same |
| `srp_voice_mute` | String place, String `"1"` or `"0"` | The same |
| `sound_play` | Number: 0 click, 1 hover, 5 message, 12 frozen | The kits' tabs; a private message in a tab not shown; Freeze Tag |
| `skhidChat` (the movie's `chat.send_function`) | String, Number channel, and for channel 4 Number tab | A line typed. Also the ask for the room's last lines: `"#room-chat:"` and a token, channel 10, up to 3 times 2 s apart once the chat has a tab and the binding |
| `chat_enter_start`, `chat_enter_cancel` | none | The input gains or loses focus by a click. The host drops them: the game has no such action |
| `__handleEvent` | CLIK's | A component made. The host drops it |

Nine of these twelve reach the game. `src/game.rs` has their exact domains
and is the specification of the typed action. `skhidChat` waits for its answer: Bool,
whether the game took the line. While it waits the game calls
`add_chat_message` for the line's echo, and `active_tab_id` for channel 4,
which the host answers from the third argument.

## Parts

HUD units are pixels at 1920 x 1080. The root's scale is width / 1920 below an
aspect of 1.85, else height / 1080. Three things are in screen pixels
instead: the effects, the death view and the fps line with the readout under
it.

The drawing order, bottom to top: the screen effects, the death view, the
round's black, then the interface: hit marks, corner shades, corner map,
quick slots, body and ammunition, tasks, task texts, chat, kill feed, match
bar and rows, speakers, countdown, notice, crosshair, warning, short messages,
use prompt, Tab list with its menu, kits, and last the fps line. The warning
and a short message come above the kits each time they are told.

### The frame

- **Source:** `HUD.as` 318-600, 644-693, 850-985, 1142-1250, 1894-1943,
  3123-3164; `scaleform/clik/layout/Layout.as` (591),
  `scaleform/clik/layout/LayoutData.as` (55), `HUD_overlay.as` (28),
  `survarium/data/LocalizationData.as` (121).
- **Converted:** `symbols.rs` 3254-3972, 4064-4085, 4402-4482, 4553-4569,
  4814-5318, 6307-6374, 8756-9041; `controls_layout.rs` (1,066),
  `controls.rs` 2855-2899, `common/data.rs`.
- **Calls in:** `reset`, `set_localization_data`, `hide_interface`,
  `interface_hidden`.
- **Art:** `SrvHudOverlay`: a shade at the top left, `top_c` at the top
  centre, `top_cr` at the top right, `bottom_cr` at the bottom left.
- **Places**, by anchor and offset in HUD units (positive is right and down).
  A part is placed by its measured box, hidden children counted:

| Part | Horizontal | Vertical |
| --- | --- | --- |
| Corner map | left +78 | top +36 or bottom -36 |
| Body and ammunition | right -26 | bottom -51 |
| Quick slots | centre | bottom -15 |
| Chat | centre | bottom -150 |
| Kill feed | right -56, its width 200 | top +120, or under the tasks once they came |
| Speakers | right -56 | centre +50 |
| Use prompt | centre +289 | centre |
| Warning | centre | top +145 |
| Tab list | centre -40 | centre -100 |
| Tasks | right +44 | top +25 |
| Task texts | right -126 | top +22 |
| Match bar, countdown, two messages | hud-modes | |
| Kits | x = int(W - 594) / 2 | y = int(H - 120) |
| Crosshair | the centre pixel's middle, drawn 1:1 | the same |
| Fps line | 20 screen pixels | 8 screen pixels |

- **Behaviour:** places are worked out again at a resize, at a changed
  content and at most calls that change a part's size.
- **Dead:** five laid-out parts that never show: `warning_indicator`
  (`SrvAsyncSymbol`, stopped at a frame of alpha 0), `container_icon`,
  `oxygen_count`, `contextInfo2`, `damageDebug`. Of the shared style
  sheet's 14 tags all but `highlight`, a premium kit's label. `toggleMinimap`,
  `create_grid`.

### Body, stamina and hit marks

- **Source:** `CriticalIndicator.as` (189), `DamageIndicator.as` (172),
  `fpsHUD_fla/progress_stamina2_110.as` (44),
  `fpsHUD_fla/thumb_progerss_113.as` (25), `DirectionHitMark.as` (21),
  `HUD.as` 1554-1581, 1860-1892, 2002-2012, 3030-3036.
- **Converted:** `controls.rs` 945-1228, 1596-1888; `fps_hud_fla.rs` 417-473,
  612-648; `symbols.rs` 2122-2149, 5780-5799, 5812-5822, 6230-6241, 6266-6306,
  8601-8616.
- **Calls in:** `set_body_part_hp`, `show_stamina`, `set_stamina`,
  `hit_player`, `reset_damage_indicator`, `update_local_player`.
- **Art:** `HUDPlayerInfo` with `criticalInd` (`SrvCriticalIndicator`:
  `lHand`, `rHand`, `lLeg`, `rLeg`, `head`, `body`, parts 1 to 6 in this
  order) and `statminaProgress` (`background`, `progress_thumb`, `glow_thumb`,
  40 frames); `DirectionHitMark`, 49 frames.
- **Behaviour:** a part is one colour, red 255, green min(180, 180 x health /
  break point), alpha 0.5 below the break point and 0.5 x (1 - health) / (1 -
  break point) above. The body shows while any part is below 1. The flash
  starts at its second frame and is over before its last. A hit mark
  sits 230 units from the centre at its direction, turned to it, and moves
  round as the player turns: its place is the direction at the hit, plus the
  turn at the hit, less the turn now. It ends before its 49th frame, which is
  empty. A resize does not move it, the next turn does.
- **Dead:** `radInd`, `toxInd`, `bleedInd`, `tempTx`; `crit`, `heal`,
  `showCrit`, `hideCrit`; the whole picture of `SrvDamageIndicator` (its
  `BloodEffect` is hidden at the start and stays so), so only the marks and
  the body are left of it.

### Ammunition

- **Source:** `survarium/ammo/AmmoIndicator.as` (280),
  `survarium/ammo/AmmoRenderer.as` (163), `queueSize.as` (47), `HUD.as`
  1252-1270.
- **Converted:** `ammo.rs` 3-680, `symbols.rs` 5319-5348, 10682-10767.
- **Calls in:** `update_current_player_weapon_stats`.
- **Art:** `SrvAmmoIndicator` (`ammoAmmount` size 54, `clipAmmount` and
  `clipAmmount2` size 38, `cQueueSize`), `ResAmmo` (`background`, `textField`,
  `ammoTypeIcon`, 9 frames), `queueSize` (5 frames).
- **Behaviour:** the rounds; the stock with its missing digits as zeros at
  alpha 0.4 before it; a tab an ammunition kind, laid out from x 234 leftward
  2 apart. The chosen kind opens in 200 ms then 300 ms (width 15, then the
  text's width + 37), the others close in 300 ms then 200 ms (to 15 x 23, the
  icon at 0.8), both easing out by a square, each from where the tab is. A
  chosen kind with another name opens again. The tabs' places follow their
  widths only when the game sends the state again. The fire mode is a frame:
  1, 2, 3 or 4 rounds, and the fifth for any more, which is what automatic
  fire's 255 comes to; frame 2, two rounds, is drawn by code. The mark stands
  left of the tabs by the longest name. Every motion counts from the movie's
  frame before the call, but the movie's very first tween from the call.
- **In the art:** `ResAmmo` has two fields named `textField` in one place. One
  stays a space.
- **Dead:** `primIndicator`, `setIndicator`, `secIndicator`,
  `statminaProgress` here (never placed by the art).

### Crosshair, hit marker, held keys

- **Source:** `Crosshair.as` (229), `HoldCharge.as` (126),
  `fpsHUD_fla/bars_container_130.as` (24),
  `fpsHUD_fla/DamageCrossHair_132.as` (26), `HUD.as` 1486-1495, 1610-1629,
  1797-1804.
- **Converted:** `controls.rs` 1230-1594, 2590-2853; `fps_hud_fla.rs` 41-75,
  136-195; `symbols.rs` 5634-5669, 5862-5908, 6173-6181.
- **Calls in:** `update_current_player_weapon_stats`, `crosshair_enemy_hit`,
  `srp_hold_charge`, `srp_hud_options`.
- **Art:** `SrvCrosshair` (`crosshair_mc`, 500 frames of spread; `bars`, 20
  frames, with `damage1` to `damage4`, 4 frames each of up to three parts of 2
  frames).
- **Behaviour:** the spread's frame is ceil(500 x min(size, m) / m), m =
  25.390625. A hit shows ceil(3 x value) parts for the given time, then fades
  over 20 frames; a value above 1 shows three. A kill's outermost part is on its
  second frame, and hits after it show nothing until the fade ends or another
  kill; a match's start leaves it too. The setting may keep kills only, or none;
  a change of it clears the marker, a kill's too. A held key fills a cell's frame
  and top bar, or a ring of radius 15, from 30 % to full; a fired one flashes 12
  frames, which a word of no charge does not end. A cell without an item leaves
  its charge to the ring; one with an item keeps it also while the quick slots
  are hidden.
- **Dead:** `hitEnemy`, `resetVideoOptions`, the debug number (`HitText`):
  the game always sends debug false.

### Screen effects and the death view

- **Source:** `HUD.as` 193-217, 1272-1343, 3067-3074, `BloodEffect.as` (35),
  `GrenadeEffect.as` (30), `DeathEyes.as` (268).
- **Converted:** `symbols.rs` 215-320, 2466-2504, 5349-5461, 8512-8529,
  8673-8701; `controls.rs` 1890-2419.
- **Calls in:** `add_effect`, `update_effect`, `remove_effect`,
  `set_respawn_time`, `set_dead_black`.
- **Art:** `BloodEffect` (`layer_1` to `layer_4`), `Blood_drip1` to
  `Blood_drip3` (110 frames), `GrenadeEffect` (`mud_layer`, `flare_layer`),
  all made for 1280 x 720 and stretched to the screen.
- **Behaviour:** ordered by priority, the highest at the back. Pain and drips
  multiply the scene; the grenade's mud multiplies and its flare adds (the
  art's own blend modes). The four pain layers come in one after another as
  the strength passes 0, 0.25, 0.5 and 0.75. Until its first value an effect is
  as the art has it: at full strength, a drop running by itself. A match's start
  leaves the effects. The death view runs over the
  countdown's text: a wash of 0x161616 to 0.6, a vignette that narrows, three
  dims; it waits when a second's tick is late by 1100 ms.
  `set_dead_black` is opaque black over it.
- **What the host needs:** `client-ui/src/render/effects.rs` takes the effects
  out of the frame as planes of the scene. They must be the first things
  drawn, each in a multiply or add group; a bitmap with only an alpha keeps
  its own small plane, anything else is drawn to one of the whole screen. The
  screen gives it the same: `Slot::Effects` is the bottom of the first layer,
  the root has nothing under its layers, and `Scene::multiply` makes a node such
  a group.

### Quick slots

- **Source:** `QuickSlots.as` (400), `QuickItemRenderer.as` (548),
  `survarium/data/IconContainer.as` (79), `survarium/core/Icon.as` (80),
  `SrvQuickSlots.as` (76), `HUD.as` 537-562, 1498-1521; under them
  `TileList.as` (767), `CoreList.as` (621), `DragSlot.as` (277) of CLIK.
- **Converted:** `controls.rs` 7824-9696, `data.rs` 3-220, `common/core.rs`,
  `symbols.rs` 5670-5728, 12805-12989, `fps_hud_fla.rs` 3-39, 475-574.
- **Calls in:** `show_slots`, `fill_slot`, `set_quick_slot_activity`,
  `srp_hold_charge`.
- **Art:** `SrvQuickItemRenderer` (80 frames; labels `default`, `cooldown`,
  `down`, `disabled`; `background`, `artifact_background`, `contentCanvas`
  with `container` and the labels `glow` and `glow_container`, `keyBind`,
  `count`, `count_timer`, `timerBack`, `overCooldown`), the sheet `hudItems`
  (cells of 171 x 83, counted down its columns) and four single pictures:
  `HudItemDoubleCylinder`, `HudItemMilitaryMedkit`,
  `HudItemBlackMarketMedkit`, `HudItemScienceMedkit`.
- **Behaviour:** up to seven cells 85 units apart, in slot order, only those
  with an item. The icon's cell comes from a table of icon ids (`QuickSlots.as`
  158-175), id = (column - 1) x 22 + row - 1. Artefacts, tanks, the backs of
  exoskeletons and our four own items have a grey copy (each channel a third of
  the sum, drawn without smoothing); the game's medicines, grenades and traps
  have none. It shows while the slot cools down, for a disabled artefact, and
  for the game's four tanks and two exoskeletons without air left; our double
  cylinder without air keeps its colours. The cooldown is a pie of radius 34 at
  alpha 0.3, 10 degrees a step. The game's row and the activity are kept apart
  and combined: a waiting drug is at half brightness, a stopped one red, a
  running Oxygen Rush has its seconds light blue in a glow, a disabled artefact
  is grey. A used artefact shows its old power until its cooldown starts, then
  "100% -> 80%" until the first word of its activity after 1200 ms. The key and
  the count grow out of their box to 83 units, then shrink to 8 points, to stay
  on one line. A changed count lights the icon for 10 frames, and so does each
  second of an artefact's timer.
- **Dead:** `fillSlots`, `glow` (stopped at frame 1), `background` and
  `timerBack` (alpha 0; the first is the square a held key's charge is drawn
  in), the states `down` and `disabled` of the art, the check for a row like the
  last one (it compares an icon id the game does not send and is never true),
  the selection of the list, dragging a cell (a press and a move with the
  cursor up start a drag of CLIK's, which fails at once and moves nothing: it
  wants a `dragIcon`, which a cell's data does not have). So the part takes no
  pointer and asks nothing of the game.

### The maps

One corner map and one in the Tab list, the same class.

- **Source:** `Minimap.as` (1,219), `MinimapObject.as` (32),
  `MinimapObjectPlayer.as` (233), `survarium/constants/MinimapPosition.as`
  (24), `HUD.as` 1051-1083, 1677-1697, 1964-2017.
- **Converted:** `controls.rs` 3178-5420, `symbols.rs` 4652-4716, 5982-6005,
  6408-6505, 9655-10306.
- **Calls in:** the seven of "The maps", `list_set_players`,
  `srp_hud_options`, `show_player_list`; the modes' marks.
- **Art:** `SrvMinimap` (`compass`, `compass_border`, `minimap` with
  `map_ground`, `_players` and `player`), `MineMinimapTab`; the dots
  `PlayerBlue`, `PlayerSquad`, `PlayerCarry`, `PlayerSquadCarry`, `PlayerRed`
  (12 empty frames: an enemy's dot has no picture); `Base`,
  `BaseHighlighted`, `BaseEnemy`, `ArtifactArrow`, `SpawnIcon`,
  `ResupplyIcon`; 24 map pictures (`minimap_*`, `Map_06` to `Map_09`); the
  name's font from `FixedTextPlayerName`.
- **Behaviour:** `Minimap.as` 70-99 names each map's picture and 216-343 its
  half size and centre in metres. An unknown map is London's. The corner map
  keeps the player in the middle and may turn; objects past 105 units sit on
  the edge, players are clipped. The Tab map stands still, centred in a
  square of 460 by the picture's part that is not black. Names are 13 points,
  white, an enemy's red, with a dark edge. A map that is not shown keeps only
  the last players and the last own place and draws them when it shows.
- **What the art hides:** `sizeBitmap` is a black of alpha 1/255 that the script
  stretches to 1725 units, so with a map loaded it lies over most of the
  screen's left half. `compass_border` and `PlayerLocal` have no picture, nor
  has the glow in `_players`. The Tab map has no `sizeBitmap`. The map's bitmap
  is drawn without smoothing.
- **Dead:** the types `flag` and `container`; a player's `type` (the game
  never sends it, so the class icons' other frames never show); the player's
  own direction; `playerX`, `playerY`, `changeObject`, `angle_diff`.

### The Tab list

- **Source:** `PlayerList.as` (618), `PlayerListRenderer.as` (267), root
  `PlayerListRenderer.as` (95), `PlayerListz.as` (114), `SrvPlayerList.as`
  (192, of which nothing but two children is used), `FixedTextDots.as` (82),
  `HUD.as` 1649-1716; under them `ScrollingList.as` (585) and `Button.as`
  (877) of CLIK.
- **Converted:** `controls.rs` 5424-6860, `common/controls.rs` 138-277,
  `symbols.rs` 5480-5490, 5570-5580, 5924-5942, 5970-6041, 10348-10633,
  12569-12803.
- **Calls in:** those of "The Tab list and its menu", `set_local_player`,
  `srp_hud_options`; the modes' rankings.
- **Art:** `SrvPlayerList` (`players`, `minimap`), `PlayerListz` (`team1`,
  `team2`, `team1list`, `team2list`, the column icons), `PlayerListRenderer`
  (40 frames; labels `up`, `over`, `down`, `disabled`; `ui_name`, `ui_rank`,
  `ui_kills`, `ui_deaths`, `ui_artifacts`, `squad_icon` with 5 frames,
  `background`).
- **Behaviour:** two columns of ten rows of 30. A column is sorted by the
  points (`rank`), then kills, then deaths, highest first, so more deaths go
  before fewer. The own row is lit white at 0.15 with a yellow name; of the
  others every second is darkened at 0.25. Squad: a letter, A, B, G, D
  and E for 1 to 5 (the art has no more: past 5 it shows E), green for the own squad with its
  names, brown for another's, red for an enemy's. A player who left has a grey
  name. Nothing shows who is dead. A name too long ends in "..". A setting
  shows names only, across the whole row, sorted by clan.
- **Equal rows:** the original sorts a column's last order again, with the sort
  at 0x72B4A0 (`ui::order`). Up to nine rows it moves no equal ones, so they
  keep the order they had. A full team of ten it parts first, and equal rows
  change places at each change of any score of the team. The order comes from
  the places anew at each list and when the setting changes.
- **Dead:** the 30 made-up players of `SrvPlayerList.as`, `ui_artifacts` (never
  written), `ui_score` (not in the art) and the `score` sorted by first (the
  game sends none), `ui_sqad`, `autoSizeLists`, choosing a row (it changes
  nothing to see), the second frame with the exit button.

### The Tab list's menu

- **Source:** `PlayerRowMenu.as` (370), `HUD.as` 1718-1733, 1952-1962.
- **Converted:** `controls.rs` 7039-7822, `symbols.rs` 6042-6081, 6381-6407.
- **Calls in:** the five answers. **Calls out:** `srp_voice_menu`,
  `srp_player_menu`, `srp_add_friend`, `srp_chat_mute`, `srp_voice_mute`.
- **Art:** none but the font of `team1`, 15 points.
- **Behaviour:** five states: closed, asking, open, sending, told. A right
  click on another player's row asks; the menu opens at the pointer with what
  the answers offer; an entry sends and the answer's line takes the menu's
  place. An answer for another place, or in another state, is ignored. A
  press elsewhere or the list hiding closes it.

### The kits

- **Source:** `survarium/player/ProfileSelector.as` (170),
  `survarium/player/KitPanel.as` (331), `HUDProfileSelector.as` (19),
  `survarium/buttons/ButtonStyledLabelProfile.as` (91),
  `ButtonStyledLabel.as` (62), `ButtonClick.as` (169) of the same folder,
  `survarium/item/ItemFactory.as` (645, about 80 lines used),
  `survarium/data/ItemDescriptor.as` (107), `HUD.as` 602-643, 942-994; under
  them `ButtonBar.as` (632) and `Button.as` of CLIK.
- **Converted:** `player.rs` 5-375, `player/kit_panel.rs` 12-547, `buttons.rs`
  3-194, `common/buttons.rs` 3-240 and 533-623, `item.rs`, `data.rs` 222-626,
  `symbols.rs` 3973-4063, 4483-4529, 4561-4569, `common/symbols.rs` 1526-1627,
  1696-1765.
- **Calls in:** the five of "The kits", `setItemsDictionary`. **Calls out:**
  `profile_changed`, `srp_kit_preview`, `sound_play` 0 and 1.
- **Art:** `HUDProfileSelector` (`profileSelector`, `textField`),
  `SrvProfileSelectorHUD` (`tabPage`, `selectedTabGlow`),
  `SrvPlayerProfileTabHUD` (80 frames of 10 a state; labels `up`, `over`,
  `down`, `disabled` and the same with `selected_`; `textField`,
  `textFieldLevel`, `iconDisabled`, `invalidOverlay`, `btnChangeName`), the
  sheets `KitWeaponIcons` (128 x 62 a cell), `KitEquipmentIcons` and
  `KitItemIcons` (86 x 42).
- **Behaviour:** tabs 187 units apart. Only a kit of state 0 can be picked.
  The preview panel, 632 x 252 over the tabs, shows the hovered kit: two
  weapons, eight ammunitions, seven clothes, six quick places (pockets with an
  item, empty pockets, containers); it is drawn at once from the kit and its
  last row again when the answer comes. A piece that covers other slots shows
  there dimmed. An artefact that Courier brings has a yellow frame. Texts
  wrap and shrink from 15, 14 or 12 points down to 8 until they fit.
- **Dead:** the tabs' tooltips (`SrvTextHintRendererTip` is not in this movie,
  so none can be made), the rename button (hidden: every kit has `enabled`),
  `premium_profile_hint`, all of `ItemFactory` but an item's name, category,
  sheet, cell, stack and covered slots.

### The chat

- **Source:** `survarium/chat/Chat.as` (551), `GameChat.as` (340),
  `MessageLogList.as` (338), `RoomHistory.as` (69) of the same folder,
  `SrvGameChat.as` (76), `MessageRenderer.as` (51), `HUD.as` 733-752,
  875-891, 1359-1460; under them `TextInput.as` (630) and `Tween.as` (336) of
  CLIK.
- **Converted:** `chat.rs` 3-2541, `symbols.rs` 4086-4139, 4374-4401,
  5491-5598, 9751-9799, 11542-11640, `controls_controls.rs` 1331-2329,
  `controls_motion.rs`.
- **Calls in:** those of "The chat". **Calls out:** `skhidChat`,
  `sound_play` 5.
- **Art:** `SrvGameChat` (`text_inpput`, `textFieldName`,
  `messageContainer`, 540 x 90), `TextInputSkinnedChat_low` (labels
  `default`, `over`, `focused`, `disabled`), `MessageRenderer` (a field 540
  wide, Open Sans 16).
- **Behaviour:** a line fades in over 500 ms at the bottom, wraps, and the
  first line leaves when 90 units are full. The oldest goes 7 s after the last
  new line, the next each 3 s, 500 ms each, up by 10 units, and the rest slide
  up. Typing (or Tab in a forced interface) brings the last lines back and
  holds them. The input shows the tab's name and a colon before it, 120
  characters at most; its text goes when the game took the line and stays when
  it did not. A line is "name: text": own name yellow, squad green, enemy
  red, others grey, bold, 15 points; the text 0xF2F2F2. A line without a name
  is in its colour's style. The names and texts are escaped. The room's last
  lines are asked once a match and shown in every tab.
- **Dead:** the time given to each line, `addIntroduction`, links,
  `setNewAdress`, `srartMessage`, `setText`, `reset` of the log, eight styles
  (`Pink`, `GM`, `VG`, `GMText`, `VGText`, `WhiteNickname`, `WhiteTime`,
  `PlayerText`),
  the "updated" marks (no tab bar here). The input's own Enter waits for key
  code 150.

### Kill feed

- **Source:** `CombatLogList.as` (95), `CombatLogRenderer.as` (47),
  `CombatLogItem.as` (236), `SpongeLogIcon.as` (70),
  `survarium/constants/CombatAction.as` (18), `CombatLogTeam.as` (19).
- **Converted:** `controls.rs` 264-943, 11492-11580; `symbols.rs` 381-1719,
  5835-5840, 11187-11241.
- **Calls in:** `add_log_message`.
- **Art:** `SrvCombatLogList` (its box is 200 x 300), `SrvCombatLogRenderer`
  (120 frames, fading from 97), `CombatLogItem` (labels `kill`, `suicide`,
  `found`, `lost`, `bring`; `who_name`, `victim_name`, `object_icon` with 53
  frames, `extra_icon` 5, `mastery_icon` 7), the bitmaps
  `CombatLogWeapon<n>` past icon 52, `CombatLogBatteryIcon` for icon 200,
  `CombatLogWallIcon`, `CombatLogRicochetIcon`, `CombatLogPainIcon`; the
  Sponge's 29 x 21 picture is written in code.
- **Behaviour:** rows of 30 units from the top, a new one under the others,
  ten at most: the eleventh takes the first away. A row lasts its clip's 120
  frames, 4 s, and all last the same, so it is always the first that ends. In a
  row, 5 units apart and each at a whole unit: name, weapon, wall, ricochet,
  pain, cause, victim; the row ends at x 190, and a long one goes out of the
  list's box to the left. Names white, red for an enemy, yellow for the player.
  A mark stands in the middle of the weapon, not above the row; in a suicide's
  row, which has no weapon, of the cause. A battery's row is the name and the
  art's own picture of what became of it. The game sends 0 for its weapon and
  its cause (0x237AFB, 0x237B56).
- **What the art hides:** a weapon with a bitmap of its own hides the clip on
  its last frame, and that frame still counts in the row's width. A number past
  the clip without a bitmap shows the last frame. `mastery_icon` plays its seven
  cups by itself unless it is stopped.
- **Dead:** the mastery: the game always sends 0.

### Who is speaking

- **Source:** `VoiceSpeakers.as` (226). **Converted:** `controls.rs`
  11690-12062, `symbols.rs` 6375-6380.
- **Calls in:** `srp_voice_talking`.
- **Art:** the font of `DefaultLabel3`, 16 points; the speaker is drawn by
  code.
- **Behaviour:** rows of 25 units, the newest talker on top, ten at most. A
  name fades over 1 s from 0.5 s after its player stops, and comes back at
  once. The speaker is 0x73B9FF, an opponent's 0xFF8080.

### Use prompt, offers and the warning

- **Source:** `HUD.as` 148-185, 2374-2400, 2469-2474, `SrvContextInfo.as`
  (27), `ArtifactStatusIndicatorLine.as` (27), `SrvWarningMessage.as` (31),
  `mc_text_warning.as` (48).
- **Converted:** `symbols.rs` 113-153, 3125-3240, 7290-7352, 7465-7481,
  11271-11302, 13066-13096, 13163-13206; `controls.rs` 3108-3176.
- **Calls in:** `set_context`, `show_artefact_offer`,
  `set_warning_message`, `show_profiles_selector`, `focus_chat`; Freeze Tag's
  line comes first.
- **Art:** `SrvContextInfo` (2 frames; `contextText`, `progress_indicator`
  with `mask_`), `SrvWarningMessage` (17 frames, the label `hide`;
  `mc_text.mc_text_w` is `SrvTextWarning`: `contextText`, `icon`).
- **Behaviour:** one owner decides what the prompt says: Freeze Tag's line,
  else an offer, else the game's own text, which is kept while covered. An
  offer waits while the kits are up or the chat is typed in; the game's own text
  does not. Without a word the prompt still shows its ground. A percent shows a
  bar 10 longer than the text; the game never sends 0 of a use (0x23A43C). The
  warning fades in over 9 frames, holds until 1 s after it was last told, fades
  out over 8. Told while it goes, it goes to its end and comes back at the next
  word. Its box is 40 wider than its text, and it hangs by the width it had when
  the parts were last laid out: a game's first warning by that of the art's
  sample, so left of the middle. Each word brings it over the kits.
- **Dead:** `textPoints` and its timer.

### Fps line, resync mark, performance readout

- **Source:** `GameInfo.as` (52), `fpsHUD_fla/syncShowContainer_174.as` (23),
  `PerfReadout.as` (246), `HUD.as` 996-1044, 1631-1643, 3055-3059.
- **Converted:** `symbols.rs` 2426-2464, 4570-4645, 5909-5923, 8643-8656;
  `fps_hud_fla.rs` 576-610; `controls/perf_readout.rs` 6-261.
- **Calls in:** `set_game_stats`, `show_warning_indicator`,
  `srp_perf_readout`.
- **Art:** `GameInfo` (`container` with `textFieldFps` and `textFieldPing`,
  `icon` with 4 frames, `syncIcon` with 58 and its `arrowsContainer` with
  25); the readout only the font of `DefaultLabel3`.
- **Behaviour:** the resync mark's last frame is never seen. The readout is four
  or five lines, the last of them what limits the frame rate, then two of the
  worst of the last 60 seconds, then a bar a second up to 50 ms with lines at
  16.7 and 33.3. It stands 4 pixels under the fps line's box at that second,
  which the arrows of a resync make higher while they turn. A match's start
  leaves it, with its seconds.

### Tasks

- **Source:** `HUD.as` 1046-1049, 1085-1140, `HudQuestsTileList.as` (77),
  `HudTasksTileList.as` (77), `survarium/quest/QuestListRenderHUD.as` (92),
  `TaskRendererHUD.as` (62) of the same folder, `SrvQustListRenderer.as` (40),
  `SectionIndicator.as` (185).
- **Converted:** `symbols.rs` 4646-4651, 4717-4813, 9197-9371, 12991-13054;
  `quest.rs`, `controls.rs` 10906-11146.
- **Calls in:** the three of the tasks, `show_player_list`.
- **Art:** `SrvQustListRenderer` (`questIcon` with 15 frames, `textField`,
  `sectionIndicator` with `track`), `SectionRenderer` (made by code),
  `TaskRenderer` (`textField`, `selectSprite`).
- **Behaviour:** a task a row of 85 units: its icon, its progress cut to one
  decimal, a percent sign for a share of 10 or more, sections or one bar.
  A finished task has no look of its own. With Tab the texts stand left of
  them, right-aligned and centred on the row, not in a forced interface. The
  alpha is the tasks', not the texts'. The setting that shows them is on unless
  the player turns it off (0x2338BE).
- **Before the first list** of a session the movie's list has the four empty
  rows its art's box has room for: four dark blots beside each other at the top
  right. The game sends no list before the match's state is 2 (0x2A2FFF), then
  also an empty one, and they are gone for good. The screen does not draw them.

### Dead panels

Made by nothing, or never shown, and not ported: the paper doll and its items
(`survarium/paperdoll`, `PlayerProfileBase`, `SmallPdRenderer` and
`SmallPdRendererQSlot`, `ItemRendererHUD`, `ListDragSlot`), the lobby's kit tab
(`SrvProfileSelector`, `SrvPlayerProfileTab`, `profiles_fla`), the damage debug
panel, the oxygen counter, `SrvTutorialSliders`, `HitText`, `hitMark`,
`hitMarkContainer`, `CaptureBar`, `ListButton`, the scroll bar's skins,
`ModeIntroduction`, `PropertiesDescriptor`, `Flag` and a few empty symbols: 47
classes, 2,671 lines. The sprite `HUDPlayerProfile` names four assets the
movie does not have (`src/movie.rs` lets them pass).

## Controls

| Control | Uses | Behaviour relied on |
| --- | ---: | --- |
| Tab bar of buttons | 1 (kits) | Up to 3 buttons 187 wide. States up, over, down, disabled, each also selected, 10 authored frames each. A disabled one takes no click but is still hit. Hover sounds 1, release inside sounds 0. Choosing by code does not report; choosing the chosen one does nothing. A plate slides under the chosen one. Left and Right move the choice while it has focus |
| Hover to preview | 1 (kits) | Enter and leave of a button, also without a press |
| Fixed list of rows | 2 (Tab) | 10 rows of 30, no scrolling, no wheel. A hovered row's lit frame. Right click gives the row. Rows are filled from data and keep their nodes |
| Row of tiles | 3 (quick slots, tasks, task texts) | Fixed cell size, as many as the data, no scrolling, no pointer |
| Context menu | 1 (Tab) | At the pointer, over the list. Rows of 24, at least 140 wide, as wide as the longest text. Lit under the pointer, left click chooses, a press outside closes and still acts. One line of text without a choice |
| Text input | 1 (chat) | One line, 120 characters, no placeholder. The game's focus calls open and close it; a click into it also focuses it. The caret at the end when it opens. Selection, copy, paste, Ctrl with arrows by words. Characters come from the game as UTF-16 units and must go nowhere while it is closed |
| Styled text | 3 | Chat lines (a colour, bold, size 15, over the field's own), kit labels (one colour), task texts (a small gap between lines). All made from typed runs: no markup is needed |
| Scrolling log | 1 (chat) | Bottom-up lines of their own height with timed leaving, a slide of the rest, a hold |
| Drop-down, check box, slider, scroll bar, window, dialog, tooltip | 0 | |
| Drag and drop | 0 wanted | |
| Tween | 9 kinds | By time, not frames. Ammunition tabs: 200 and 300 ms, easing out by a square, one after the other, stopped and started again from where they are. Speakers: 1 s after 0.5 s, the same ease, can be stopped. Chat: 500 ms easing out by a fifth power: in, out and the slide |
| Authored animation | 9 | Played once and then stopped or removed: hit marker's fade (20 frames), stamina's flash (40), resync (58 and 25), hit mark (49), kill row (120), warning in and out (9 and 8), item glow (10 and 10), the tabs' states. The screen must learn that one ended |
| Authored frame as a value | 14 | Crosshair 500, drips 110, fire mode 5, ammunition icon 9, squad 5, weapon 53, cause 5, mastery 7, line state 5, task icon 15, server state 4, hit parts 4 and 2, prompt 2 |
| Fit a text | 5 | Cut with ".." (a name). One line, wider from its anchor, then smaller to 8 points (a cell's key and count). Wrapped and smaller to 8 without breaking a word (the kit panel). A box as wide as its text (warning, prompt bar, menu) |
| Text by its own size | 8 | Kill row names, speakers, map names, menu entries, chat lines, task texts (from the right), readout, graph labels |
| Several colours in one text | 1 (readout) | Two ranges |
| Icon sheet | 4 | A cell of a big bitmap by row and column, smoothed, cut once and kept; a grey copy |
| Picture effects | 6 | A colour over a part with its own alpha; a brightness (0.5) or red (1, 0.3, 0.3) multiplied into a picture; black and coloured glows, two on one text |
| Drawing by code | 7 | Pie, ring, bars, frames, the speaker, radial and linear gradients (death view) |
| Layout | 11 parts here, 4 in hud-modes | The table in "The frame"; a part measured by its box; again at a resize |
| Clock | all | The view's own, in ms |

What `ui::Scene` and `ui::Screen` have had since HC2: the screen's size and a
call when it changes (`Scene::window_size`, `Screen::resize`), a field written by
the game (`Screen::set`), a node's measured size, two scales, order among its
siblings, a clip played from a frame and its frame now
(`ui/display/scene/layout.rs`, `order.rs`, `timeline.rs`). The queries are
calls that answer. Since HC6: a node's turn, a bitmap's size and the box of its
pixels that are not black, a bitmap without smoothing, a text in the letters of
an art label, a glow of any strength, the box of a node's siblings (`turn.rs`,
`bitmaps.rs`, `captions.rs`, `glow.rs`, `siblings.rs`). Since HC3: the window's
middle in a node's units (`layout.rs`), the art's unnamed pieces on a frame
(`pieces.rs`), an art label's look kept for later text (`captions.rs`). Since
HC4: a node that multiplies what is under it, and in `Pen` a rectangle and two
gradients (`blend.rs`, `fills.rs`). Since HC10: a field that grows to the right
with its text and runs of colour in one text (`text.rs`), the symbols that a
word and a number name (`series.rs`), a bitmap on whole pixels (`bitmaps.rs`),
and the room between lines of a caption (`Letters::spaced`). Since HC5:
pictures the screen makes and keeps, a part of a bitmap, a grey copy or pixels
that are in the code (`cutouts.rs`), a text on one line in smaller letters
(`lines.rs`), some of a node's colours (`shade.rs`), and a node's shadows with
a glow added and taken off (`shadows.rs`). Since HM4: a column of centred text
(`columns.rs`) and a shadow (`shadow.rs`). Since HM5: the art's own colour in
place of a tint (`authored.rs`), a node under all its siblings (`order.rs`),
and the box of the art's pieces in a clip (`pieces.rs`). Since HM3: a place in
one node seen from another (`Scene::point_in`), a label given other letters
(`Scene::write_in`) and the ascent of a text (`Scene::ascent`). Since HC7: a
text cut to its room with two dots after it (`shortened.rs`). Tweens, waits, anchors and a clip that plays
a label's frames to their end are shared by all screens
([how to use them](../native-ui.md#motion-waiting-and-layout)).

Since the login they have the pointer over typed targets, keys, letters and
editing commands (`Screen::input`, `Scene::pick`), actions for the game with
their answer and what it told meanwhile (`Scene::ask`), the places for
`Stage::controls` (`Screen::controls`), a text's measured size and lines
(`Scene::text_size`, `Scene::lines`) and the text input
([the parts](../native-ui.md#the-screens-parts)).

What they do not have yet and these parts need:

- the chat's binding: `View::dispatch` refuses `Request::Connect` and
  `Request::Observe` to a screen;
- a text's line breaks; alignment.

## Building a part into the frame

Since HC1 and HC2 the screen exists beside the panels
(`client-ui/src/native/hud.rs`, `Program::InWork`): players see the panels, a
test opens both. It parses every call of this note and of the modes', keeps the
state of the match's mode, draws the parts that are written, and has a place for
every part. `hud/unwritten.rs` lists what is missing.

- **Its file** is there with its messages: `hud/<part>.rs` (`player`, `weapon`,
  `crosshair`, `effects`, `quick_slots`, `maps`, `tab_list`, `row_menu`,
  `speakers`, `chat`, `feed`, `prompt`, `warning`, `readout`, `kits`, `tasks`).
  The part's struct goes into the same file, or into a folder beside it:
  `new(scene, &Frame) -> Reply<Self>`, `handle(scene, &mut Frame, Message)`, and
  `resize`, `frame`, `tick`, `new_match` where it needs them.
- **Its place** is a slot (`hud/frame/slots.rs`): a group the frame has made, put
  in order, hung and hidden. The part draws into `frame.slot(Slot::X)` and never
  moves or hides that group. What it hides for itself is inside.
- **Its lines** in `hud.rs`: a field in `Hud`; its `new` in `open`; its arm in
  `handle`, where `Unwritten::X.take(message)` stands now. The other
  `Unwritten::X.take(..)` lines are the calls of other parts it reacts to (the
  kits for the use prompt). Then its row in
  `unwritten.rs` goes. `open` hangs every slot again once the parts are in:
  the frame hung them empty.
- **What a mode shows of it:** the screen owns the modes' state (`Modes`,
  `hud/modes.rs`), and `Hud::step` alone changes it: at `root.reset`, at each of
  the modes' calls, when the texts came, and at each frame of the movie before
  the parts' own `frame`. What a step changed comes to the part in
  `Hud::draw_mode`, one arm a `modes::Part`, where an `Unwritten::X.take(..)`
  stands now. A part puts its own line there, as the match bar did
  (`self.bar.draw(scene, &mut self.frame, modes)`), and reads what it shows from
  `mode()`, `bar()`, `times()`, `forced()`, `notice()`, `said()` and `black(now)`.
  `Part::All`, another match or another mode, calls every arm. A part whose times
  run reads the state again in its `frame(scene, &self.modes)`: a step names it
  only when the state changed. In `hud/tests.rs` its stub then goes out of the
  lists of who is told what.
- **What a mode's hold leaves of it:** `Hud::change` is the one way the interface
  changes (the key, Tab, the kits, the chat, a mode's word, a new match). The bar
  is drawn again there when `interface().bar()` changed, and the chat asks
  `interface().holds_chat()` in the place of `Unwritten::HeldParts`.
- **What it asks of the game** is a `Request` (`hud/request.rs`), sent by
  `Hud::ask`, which also applies what the game tells the HUD meanwhile. Sounds
  are `native/game.rs`'s.
- **Values two parts have in common:** `hud/ids.rs` (places, teams, kits, items,
  cells), `hud/read.rs` (every reader of the game's values) and `maps::Spot`, for
  the modes too. `modes/values.rs` has only what no other part has: goals, sets
  of places, counts and times.
- **What the frame gives:** `metrics()` (the screen, the HUD's unit),
  `texts()`, `interface()` (typing, the kits, a mode's hold),
  `reflow(scene)` after a change of its box that must move it, `hang(scene,
  slot, Hang)` for another place (the corner map's setting, the feed under the
  tasks), `raise(scene, slot)` for the warning and the short message.
- **The box:** the frame measures the slot's group, hidden children counted, as
  the movie measured the part. A part whose class said another width than it
  draws (`CombatLogList.as`, `Minimap.as`, `Chat.as` override it) hangs its slot
  with `Hang::Sized`, as the corner map does.
- **The Tab slot** has three parts. Its art, `SrvPlayerList`, is made once
  (`tab_list::Art`): the map's clip goes to `maps.rs`, the teams' to `TabList`.
  Its transparent ground (character 802) is larger
  than both, so the slot does not move with what they draw.
- **When the movie moves things:** its layout places every part again at each
  reflow, whoever asked, and nothing between. Ask where the movie asked, or a
  part that grew jumps a frame early. Each word on the match's points is such a
  reflow (`Effect::LayOut`).
- **Its region:** `compare::against_panels_in` with `compare::hud_area`: a
  rectangle in HUD units from an edge or the middle, right at every size:
  `|screen| vec![hud_area(screen, (End(-380.), 380.), (End(-360.), 360.))]`.
  `compare::around(screen, &holes)` is the whole screen but the boxes of parts
  not written. Start the script with an `Advance`: the movie lays its parts out
  at its first frame only, and the screen at once. The planes for the scene
  (`Frame::effects`) are compared at every step, whatever the region.
- **What lies over it:** the use prompt covers the middle of the screen, the chat
  and the feed their boxes. Where a part is compared there and they are not
  written, `compare::against_panels_without(.., &["contextInfo"], ..)` keeps such
  panels off the movie's picture.
- **Its test's clock:** a `Tween` from `Scene::tween_start` counts its seconds
  as the movie's did, to the last bit, when both began their first one
  together. So no tween of a part that is not written may run before in the
  script. Where it must, step by 37 ms and not by 40, which falls on the middle
  of a motion.
- **What is never empty:** the art of the feed, the chat and the use prompt
  fills their boxes with a black of hardly any alpha, also without a word in
  them. Spawn the art's symbol, or every pixel there is one level off. The
  chat's box is still a hole in `tests/hud_frame.rs` (`never_empty`),
  `hud_map.rs` and `hud_body.rs`: take it out when the chat is written. The
  prompt's stays one in `hud_body.rs`, whose scripts speak before the movie's
  first frame, when it has not laid out anything.
- **What `tests/hud_frame.rs` already holds:** where every slot hangs
  (`every_part_hangs_where_the_movie_hung_it`) and when it shows
  (`the_player_sees_the_parts_the_movie_showed`,
  `a_forced_interface_shows_the_parts_the_movie_kept`), read off the live movie
  at each size, in each state and in each game type, for the unwritten parts
  too.

## Typed state that exists

In `client-ui/model`:

- `model/src/kit.rs` (250 lines): the kit preview: which kit is shown, its
  pockets, containers and own or brought artefacts, the order of the last
  row, and which answers count. Used by the converted panel. It names items
  by the old view's node handle (`Id`), which a screen replaces by an item id.
- `model/src/slots.rs` (95): the 23 slots of a kit and their groups. Its
  bindings to names are the lobby's.
- `model/src/performance.rs` (180): a reading parsed from the call's numbers,
  the limit's codes, the 60 seconds and the worst of them.

Outside the model: `src/game.rs` has the calls out as closed types
(`Channel`, `TabId`, `Function::Chat`) and the domain of each notification.
Everything else of these parts is a new type.

## Tests that exist

In `client-ui/tests/movies.rs`, on the live movie:

| Test | Line | What it exercises here |
| --- | ---: | --- |
| `match_chat` | 1513 | Two tabs, focus, typed Unicode, switching, sending twice, one ask for the room's lines. Through the layers, so with the game's threads |
| `mounted_movies` | 2626 | Opening, `setItemsDictionary`, `hide_interface`, the resizes of `reflow` (3213) |
| `damage_effects`, called by it | 3420 | The pain effect's four planes, also while hidden |
| `revealed_player` | 3463 | Both maps, names, a held Tab map; a mode's mark |
| `scoreboard_rows` | 3618 | The rows, the menu's states, each entry and each answer |
| `performance_readout` | 3779 | The readout's texts, on, off, unknown limit |
| `match_controls` | 3843 | Offers, kits, the preview and its late answers, the kit keys, the chat's focus, Tab, the hide key |
| `scene_effects` | 4055 | All five effects, their order, blends and boxes |

They read the panels by member paths (`root._kitPanel._pockets`), which a
screen does not have. Their calls, clicks and expected calls out carry over;
their looks inside become `Stage::node` or pictures.
`client-ui/tests/support/compare.rs` (`against_panels`) runs one script on the
panels and a screen in work and compares a region of every frame.

There, no test calls `update_current_player_weapon_stats`, `set_body_part_hp`,
`hit_player`, `set_stamina`, `crosshair_enemy_hit`, `srp_hold_charge`,
`fill_slot`, `set_quick_slot_activity`, `add_log_message`,
`srp_voice_talking`, `set_quests_progress`, `set_context`,
`set_warning_message` or `add_chat_message`. The movie harnesses under
`srp-026g/scripts` do, on the old movie, and their steps can be copied:
`hud-quick-icons`, `quick-slots`, `consumable-activity`, `medical-skills`
(cells), `kill-feed-icons`, `voice-speakers`, `hud-options`, `minimap-names`,
`tab-row-menu`, `kit-panel`, `chat-names`, `death-eyes`, `blackout-kits`,
`hud-rewrites`.

## Work packages

Sizes are lines of ActionScript to read and of Rust to write, estimated. HM
packages are those of hud-modes. Regions are x, y, width, height at
1920 x 1080, worked out from the art's boxes and the anchors and rounded
outward, not measured in a picture. Compare each at 1280 x 720 and
1920 x 1080, and once at 2560 x 1080.

1. **HC1, the messages.** Written: `client-ui/src/native/hud/message.rs` and
   each part's file, 65 calls and the three fields, with unit tests of every
   call, every field of every row and every kind of refusal. The modes' 25 calls
   are HM1's, the last parser of the router. Not the chat's binding: it is no
   call.
   Planned as 1,200 / 900. One closed enum for the 94 calls, the
   modes' as one nested enum that HM1 fills, with typed ids (place, part, cell,
   kit, item, tab, channel) and unit tests on the shapes above. Depends on
   nothing. Compare: none. Could go wrong: a domain too strict. A refused call
   is a part that stops, so take each domain from the sender. Known edges:
   `count` and `rank` may be large; `selected ammo` and the parts' arrays may
   not agree for a tick; `hotkey` and `tab_id` may be missing; a name may be
   empty or hold any character.
2. **HC2, the frame.** Written: `hud/frame.rs` with `slots`, `layout`,
   `interface` and `texts`, `hud/shades.rs`, `hud/status.rs`. Proof
   ([hud_frame.rs](../../../client-ui/tests/hud_frame.rs), 2026-12-29): 642
   frames equal to the panels' byte for byte at 1280 x 720, 1920 x 1080 and
   2560 x 1080, over the whole screen but the three boxes named above and, while
   they are open, the Tab list's and the kits', through the opening, eleven
   resizes, the numbers, the resync mark, the hide key and a match's start; the
   places of 15 slots at five sizes; what shows in every
   state of the key, Tab, the kits and typing. Six breaks were each caught.
   With the modes joined: 612 more frames equal at the three corners the frame
   draws in, over 17 matches' starts a size (Blackout, Faction Wars, and each
   game type after a hidden or a forced interface), and what shows in every one
   of those states in all nine game types. Four breaks of the join, two effects
   sent wrong and two events not fed, were each caught, the lost hold by the
   pictures and the rest by `hud/tests.rs`. Not proven: anything in a game.
   Planned as 1,300 / 700. The opening, the layers in their order, the scale,
   the anchors, one function from the interface's state to what shows, `reset`,
   the texts, the corner shades, the fps line and the resync mark. Depends on
   HC1, layout, the size event, the queries, the set fields. Compare: opening,
   resizes, the hide key, `set_game_stats`; region 0, 0, 1920, 60 and the four
   corners with nothing else shown. Could go wrong: a part's box counts hidden
   children and children off its picture; the fps line is in screen pixels
   while its parent is scaled.
3. **HC3, body, stamina, hits, ammunition.** Written: `hud/player.rs` with
   `body`, `stamina` and `hits`, `hud/weapon.rs` with `tabs`. One symbol of the
   art holds the body, the stamina and the ammunition: the player's part makes
   it, the ammunition takes its clip of it. Proof
   ([hud_body.rs](../../../client-ui/tests/hud_body.rs), 2026-12-29): 3,354
   frames equal to the panels' byte for byte at 1280 x 720, 1920 x 1080 and
   2560 x 1080, 3,141 of them with something drawn, over the block at the
   bottom right and the ring of the marks without the boxes of the prompt and
   the chat: every part of the body over its range, falls that flash to their
   end and falls in the middle of a flash, hits from every side to their end
   while the player turns, tabs chosen in the middle of a motion, with the
   game's word each other frame and without one, every fire mode, other weapons
   with fewer and more kinds, the hide key, a death, a match's start and
   resizes in the middle of all of them. Seven breaks were each caught. Not
   proven: anything in a game, and what the frames leave out: the four
   differences in the [engine plan](../../PLAN-RUST-ENGINE.md#differences).
   Planned as 1,050 / 750. Went otherwise than planned: a break point of 1
   divides by zero in the movie only for a whole part, which shows nothing
   either way; the block's box is the art's own unless the tabs are wider than
   234 together, which with three kinds takes a name wider than 163.
4. **HC4, crosshair, held keys, effects, the death view.** Written:
   `hud/crosshair.rs` with `marker.rs` and `charge.rs`, `hud/effects.rs` with
   `overlay.rs` and `death_view.rs`. The marker is clear, held or fading, a hit's
   or a kill's; a charge is none, filling or a flash; an effect lives from its
   start to its end as one overlay, bottom to top; the death view is a countdown
   with its last number, and the black over it. Proof
   ([hud_sight.rs](../../../client-ui/tests/hud_sight.rs), 2026-12-29): 6,291
   frames equal to the panels' byte for byte at 1280 x 720, 1920 x 1080 and
   2560 x 1080, and all 6,378 planes they hand to the scene: 13 spreads, a
   marker's whole life at seven strengths, hits and kills over each other, each
   change of the setting, the ring filling, let go and flashing, every effect by
   its key frames, all five in three orders, effects without a value, two deaths,
   a late number, the black, the hide key, a mode's hold, resizes and matches'
   starts. Breaks, each caught by its own test: hits written
   over a kill, the priorities turned round, a flash ended by a word of no charge, a
   spread cut instead of rounded up, a drop a frame on, 200 ms more patience.
   Not proven: anything in a game; a charge on a cell, which is HC5's.
   Found on the way: a hit left the outline of its marker on the screen, because
   the painter forgot a picture's fading at edges that cut a pixel
   (`Target::fade`, `render/target.rs`).
   Planned as 1,000 / 750. Depends on HC2, blend groups, gradients, clip playback.
   Compare: spread over its range, hits, a kill then hits, each marker setting,
   the ring; the effects through `scene_effects`' script and `Frame::effects`; the
   death view with ticks on time, late and gone; the lines reach 270 screen
   pixels from the middle, and the whole screen. Could go wrong: an effect that is
   not drawn first stays in the interface's picture, and one that is not a plain
   bitmap costs a plane of the whole screen; the crosshair stands on the middle of
   a pixel; the kill's hold ends with the fade's last frame.
5. **HC5, quick slots.** Written: `hud/quick_slots.rs` with `state` (what a cell
   shows, of the game's row and the activity, in plain Rust), `cell` (one cell's
   picture and the light of its icon), `icons` (the sheet and the grey copies),
   `line` (a key's name or a count on one line), `list` (the art's list, which
   gives the slot its box) and `hold` (a held key's charge on a cell;
   `QuickSlots::has` says whether it goes there or round the crosshair). A cell's
   picture is made when the cell shows and goes with it. Proof
   ([hud_slots.rs](../../../client-ui/tests/hud_slots.rs), 2026-12-29): 3,048
   frames equal to the panels' byte for byte at 1280 x 720, 1920 x 1080 and
   2560 x 1080, 2,889 of them with something drawn, over the strip under the chat
   and, with the holds, the middle of the screen: drugs that wait, work, are
   stopped and use up their stack, told before and after their cell; artefacts
   through two uses with their loss, their climb, another copy and one switched
   off; every icon of the sheet and of ours, coloured, grey, boosted and without
   air; the cells filled in both orders, taken out and put back, through resizes,
   the hide key, a death, a match's end and Blackout's hold; names of keys of
   every length and counts to five digits; a charge that fills, is let go and
   flashes on three cells, on one that is gone, and for a cell without an item.
   Owed: the comparison's two breaks on purpose, and no more frames. Its first
   run caught the cells a few millionths too narrow, by some 20 pixels of an
   icon, each one level off. Not proven: anything in a game, and what the
   frames leave out, a light that runs while cells come or go: the difference in
   the [engine plan](../../PLAN-RUST-ENGINE.md#differences).
   Planned as 1,450 / 900. Went otherwise than planned: a row with `enabled`
   false is no empty cell, the drug of a used up stack works on in it; the grey
   icon that stays after a cooldown is a tank's without air; the cells are
   1.000005 as wide as drawn, because the movie stretched the list and took the
   scale off its cells again in rounded numbers. Between
   `set_quick_slot_activity` and the `fill_slot` after it a cell can have the
   activity of another kind of item. The game never paints then; the screen
   shows the item as if it did nothing.
6. **HC6, the maps.** Written: `hud/maps.rs` with `ground` (metres, pixels, the
   table of pictures and frames), `map` (one map, corner or Tab), `player` (the
   dots and names) and `crowd` (what stands on a map by the game's last list).
   Planned as 1,600 / 900. Proof
   ([hud_map.rs](../../../client-ui/tests/hud_map.rs), 2026-12-29): 1,229 frames
   equal to the panels' byte for byte, over the whole screen but the boxes of
   the feed, the chat, the prompt and the Tab list's two columns, at 1280 x 720,
   1920 x 1080 and 2560 x 1080: a match on the corner map, still and turning
   once round, at its three places, with names, under the hide key; the Tab map
   let go by and caught up, names by the setting and by Alt, the view going over
   to a teammate, eight resizes; a match joined late, a reset with everything
   open and the next match in the other team. Every map's picture in its frame
   at 1920 x 1080. Six breaks were each caught: an object past the edge, dots
   that turn with the ground, a map that does not catch up, objects left by a
   match, one map a metre off, an enemy's name in white. Not equal:
   a name on the Tab map under the prompt's box, which the test leaves out.
   Compared once with HC10, that part was equal until a teammate's dot came anew
   on the open map: the name over it differs by hairs (199 pixels at 1280 x 720).
   Not traced to its end. The movie names a new dot where it first puts it and
   moves it after, the screen moves it first, and the box a name is placed by is
   rounded to twentieths of a unit where the dot stands. Not proven: anything in
   a game.
   The modes' marks are HM5's, in `maps/marks.rs`.
7. **HC7, the Tab list.** Written: `hud/tab_list.rs` with `roster` (the rows,
   who is who and the order, in plain Rust: one function from an event to the
   next rows), `column` (a team's ten rows drawn) and `name` (a name in its
   room). A row is a player's place, name, squad and score, whether they
   are still there, and who they are to the one who looks: the own player, a
   squadmate, an ally or an enemy. The list shows scores or names only, by the setting and by a mode
   that holds the interface. Planned as 1,350 / 800.
   Proof ([hud_tab.rs](../../../client-ui/tests/hud_tab.rs), 2026-12-30):
   a smoke script of 29 steps at 1920 x 1080 is equal to the panels byte for
   byte: the teams' names, ten allies and four enemies all equal, the own name
   after the rows and before them, scores that change the order, equal ones,
   points below 0, a player gone and one back, names only by the setting, one
   resize, the hide key, and a second match with fewer players. Names only in
   Blackout has a test of the screen alone: there the letters of the names,
   and nothing else, differ from the panels' by hairs (1,246 pixels for five
   names). Not traced: the movie hangs the list in another layer then, and its
   controls measure themselves anew. `tests/hud_map.rs` compares both columns
   now too: its 1,229 frames are equal, most of them at three sizes, with nine
   players without scores.
   Each step of the script has a frame of the movie after its call. What the
   movie shows between the two, and the width of its letters just after the
   scores are hidden or shown, are left out (the
   [engine plan](../../PLAN-RUST-ENGINE.md#differences)).
   Owed: the comparison, at 1280 x 720 and 2560 x 1080 too, over the region
   280, 90, 1360, 800: twenty players over a loaded map, a whole match's scores
   told place by place as the game does, with ten equal rows in both teams
   sorted again and again, the setting turned with Tab held, squads 1 to 5 and
   past them on both sides, names of every length in both widths, a list that
   comes again after a late join; and two breaks on purpose. Not proven:
   anything in a game.
   For HC8: a line is `column.rs`'s `Line`, at 30 units a row in its column.
   The art's frames 10 to 19 (`over`) light it; the screen stays on frame 0. The
   row under a pointer is `Roster::column(side)` at the line's number, and its
   place is `Row::place`.
   For HM6: `TabList::mode(scene, &Modes)` is called for `modes::Part::TabList`
   and at the setting, and does the names only of a forced match. `Shows` gets
   what else the points' column can mean, `Roster` one ranking over both
   columns, `name_colour` the frozen, `TabList::titles` the factions or nothing.
   Until then a solo mode shows the own player alone at the left, and of the
   others the first ten.
8. **HC8, the row menu and the speakers.** 600 / 500. Depends on HC7, the
   context menu, actions out, the tween. Compare: `scoreboard_rows`' script
   with pictures; `srp_voice_talking` with talkers coming, going and coming
   back; regions as HC7 and 1500, 520, 420, 300. Could go wrong: the voice's
   answer comes before the menu's and must be kept; a press outside closes the
   menu and may be the next right click.
9. **HC9, the chat.** 1,550 / 950. Tabs, lines, the log, the input, the room's
   lines. Depends on HC2, text input, runs of styles, the action with an
   answer. Compare: `match_chat` with pictures, long and wrapped lines, every
   colour, ten lines at once, a refused line, tabs added and removed while
   typing; region 640, 760, 640, 200. Could go wrong: the echo comes while the
   send waits, so the screen must not be held then; the token has a random
   part, so the comparison must allow it; the input is drawn from the opening
   until the chat first closes, in the movie by accident; a removed tab leaves
   the choice on another or on none.
10. **HC10, feed, prompt, warning, readout.** Written: `hud/feed.rs` with `row`
    and `sponge` (the picture the art lacks), `hud/prompt.rs`,
    `hud/warning.rs`, `hud/readout.rs` with `words`. Planned as 1,150 / 900.
    A row's life is its clip's frame and nothing beside it. What is told of the
    prompt is kept, and one function picks the line that shows. The warning is
    four states with one transition function. The readout is
    `ui_model::performance::History` drawn.
    Proof ([hud_feed.rs](../../../client-ui/tests/hud_feed.rs), 2026-12-29):
    the test keeps a smoke script of 30 steps at 1920 x 1080, every message of
    the four once and one resize, equal to the panels. Longer scripts, not kept,
    ran once at 1280 x 720, 1920 x 1080 and 2560 x 1080, 3,111 frames equal byte
    for byte: the feed's every weapon from 0 to 119, every mark with every
    cause, suicides, batteries, eleven rows, rows to their end alone and
    together, a match's start (2,205); the prompt through each of its states, a
    use, offers with and without a value or a text, the kits, the chat, keys
    bound anew, a mode's hold (423); the readout through 75 seconds, off and on,
    under a resync mark (483). Each part also under the hide key and at other
    sizes on the way.
    The warning differed there at its second coming, where the screen hung it
    anew and the movie does not. Corrected, 132 frames at 1920 x 1080 were equal:
    told while it comes, is up and goes, back from its end, in other words, a
    resize and a match's start.
    Owed: the comparison of the four in one match, with the Tab list held over
    the prompt once HC7 is in, and two breaks on purpose. Not proven: anything in
    a game.
    For HM4: `Prompt::mode(scene, frame, Some(line))` puts a mode's line over
    the game's and an offer, with a bar of 120, and `None` takes it back; it
    waits while a line is typed and not under the kits. A match's start leaves
    the mode's line to the mode. For HC12: `Feed::hang(scene, frame, top)` moves the
    feed, by its own box and not by what it draws; the movie's `top` is 25 + the
    tasks' height + 20, and it stays from match to match.
11. **HC11, the kits.** 1,500 / 950. The tab bar, the panel on
    `model/src/kit.rs`, the items' table, the kit keys. Depends on HC2, tab
    bar, icon sheet, fit a text, actions out. Compare: `match_controls`'
    script with pictures, a full kit with an exoskeleton, two kits of Faction
    Wars, the disabled kit; region 540, 680, 840, 400. Could go wrong: the
    panel must keep an earlier answer out; the panel's texts change size by
    whole points and by the same line breaks; `mouseEnabled` stays on for a
    disabled tab.
12. **HC12, the tasks.** Written: `hud/tasks.rs`. A task is an icon, a goal in
    words and a progress of one kind: a count (a section of the bar each), a
    ratio of kills to deaths, or an accuracy in per cent (a length of the bar).
    None to four of them, drawn anew at each list. `Hud::handle` hangs the feed
    under them at each list, also an empty one and while they do not show
    (`Tasks::below`, `Feed::hang`), and it stays there from match to match.
    Planned as 650 / 350.
    Proof ([hud_tasks.rs](../../../client-ui/tests/hud_tasks.rs), 2026-12-30):
    a smoke script of 34 steps at 1920 x 1080 is equal to the panels byte for
    byte: hidden by the setting, shown, at an alpha, one to three tasks, counts
    from nothing to all, a ratio and an accuracy under and past what is asked,
    texts of one and two lines with Tab, the feed under none to three, an empty
    list, the hide key, a match's start and one resize. The four empty rows
    before the first list are left out of it (the
    [engine plan](../../PLAN-RUST-ENGINE.md#differences)).
    `List::fit` keeps a rounding of the movie's lists, a ten thousandth of their
    size, for this comparison. It goes with the panels.
    Owed: the comparison, at 1280 x 720 and 2560 x 1080 too, over the region
    1200, 0, 720, 480 without the Tab list's columns until HC7 is in: every
    icon, counts to 15, a ratio and an accuracy from nothing past what is
    asked, texts of one to four lines, the feed's ten rows under three tasks,
    Tab over a loaded map and in a forced interface, two matches; and two
    breaks on purpose. Not proven: anything in a game.
13. **HC13, whole matches and the end of the panels.** 0 / 700 of tests. The
    game's real order from the resources to the second match's start, for the
    types 2 and 4 here, a late join, a death and a respawn; the tests of
    `movies.rs` on the screen; then `HUD` leaves `panels`. Depends on all, and
    on HM7 and HM8. Could go wrong: `root.reset` does not clear what the game
    sends once (names, items, texts, map position, tabs come again; tasks'
    visibility does not change); a call may come before the opening's first
    frame.

Differences to decide once:

- The lit row under a plain click and the input shown at the start are
  accidents of the old movie. A screen leaves them out.
- A full team's equal rows change places at each change of a score (HC7). The
  screen does as the original. Rows that stay are one line in
  `tab_list/roster.rs`: a stable sort in the place of `ui::order`.

Not established:

- how each part looks in the game: no picture was made or compared;
- whether the game ever sends key code 150 to this movie, and which other keys
  it sends while the kits are up;
- the greatest values of `quest_icon`, `mastery_icon` and `extra_icon`, and
  what the states of `set_game_stats` past 2 mean;
- what 0x248FE0, the other caller of `show_tutorial_slide`, is;
- whether the live server's matches ever bring tasks.
