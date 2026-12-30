# Lobby, the frame: the screen's interface and parts

`lobby_menu` is one movie with one document class, `LobbyMenu`
(`flash/lobby_menu/src/LobbyMenu.as`, 5,517 lines; converted
`lobby_menu/symbols.rs` 10339-21618). This note has the calls in and out of
the whole movie, the frame's own parts, and the controls every part shares.
The insides of the other parts are in two other notes: **items** (inventory,
shop, workshop, ammunition, kit, character, shooting range) and **social**
(chat, friends, squad, clan, rooms). Here they are only named, with the calls
that feed them.

Paths of ActionScript files are under `flash/lobby_menu/src/survarium/` unless
they start with `scaleform/` or have no folder. Converted files are under
`client-ui/panels/src/`. Lines are of 2026-12-29.

## Calls in

The whole of this section, and "Calls out", is typed code since package
`F-S1` ("Typed state that exists"): where the two differ, the code is right.
It was read again for that at each sender in the executable, and the rows
below are corrected by it.

Every path starts with `root.`. "Sent by" is the place in the stock
executable that names the method (preferred base 0x10000, as in the re-kit),
or the patch. Argument counts were read at each place. Types are the
ActionScript signature's; numbers reach the host as one `Number` whatever the
game's tag (Int, Uint or Number). For an object the members listed are the
strings its sender refers to, so one that is really a config key may be among
them. Names of two letters (`id`) and the members of a mission were not found
that way and are taken from what the movie reads.

How the calls were found: the executable's 249 `root.` strings against the
document's 227 public functions, then `client-patches`, then the host. 149
functions are named by the game or a patch. Three of them only by tutorial
states no account reaches, so 146 are live. With two calls on children of the
document and two bindings that makes 150.

### Session, state and layers

| Path | Arguments | Sent by | Effect |
| --- | --- | --- | --- |
| `set_localization_data` | object: key to text (`lobby_menu_strings`) | stock 0x2863D1; a language change too | all labels; every part's text callbacks run again |
| `set_debug_items` | none | stock 0x221C8B | a flag for debug lines on item tips |
| `set_sybsystem_enabled` | name: String, on: Boolean | stock 0x22A1BF, eight in a row: false at each entry of a lobby state, true when that is the ordinary one | locks or unlocks a tab or Play. Names: `SkillTree`, `Inventory`, `Shop`, `Clan`, `Rating`, `Quests`, `FriendList`, `PlayButton` |
| `set_sybsystem_active` | name: String, on: Boolean | stock 0x22A0FF, eight in a row, always false | closes the window of that name (sent in the state the lobby starts in) |
| `enable_element` | element, on: Boolean | stock 0x22A6EF; elements `statusPanel.btn_off` and `statusPanel.btn_settings`, true at each entry of the lobby's state, false at a match's loading | the exit and settings buttons above every modal, or back in the bar |
| `clean_highlight` | none | stock 0x2A3EFA, at each entry of the lobby's state | nothing: it clears highlights only the tutorial makes |
| `close_slide` | none | stock 0x2A4279, at each sign-in | plays sound 18 |
| `show_sync` | none | stock 0x221C47, 0x26F985, 0x26F9D5 | black over everything and the connection clip; transient windows close |
| `close_sync` | none | stock 0x26FA8F | takes them away |
| `set_ui_element_lock_state` | element: uint, locked: Boolean, arg: uint | stock 0x2294D8 | 0 kit panel, 1 shop list, 2 inventory list. The third argument is the kit's slot, a byte: 0xFF for all of it, 100 for the inventory. The movie also has 3, the 3D character (black and a spinner), and 4, the character window: none of the 14 callers names them |
| `show_system_message` | id: uint, type: String, data | stock, 18 places from 0x21DAE2 to 0x2A2AF4 | only three types are sent: `debug` (text, an OK box), `ask_system_message` (text, yes/no), `quest_message` (object, a notification) |
| `has_active_window` | none, returns Boolean | stock 0x26CBFA; the shooting range's desk patch; host `Query::ActiveWindow` | whether Esc is the movie's. Also clears the "Esc handled" latch, so it runs once per question |
| `close_active_window` | none | stock 0x26CC33, 0x26CE33; the desk patch | one Esc press |
| `is_typing` | none, returns Boolean | stock 0x26CFBB; the desk patch; host `Query::Typing` | whether a text box has the keys. The host first finishes pending input |
| `get_mouse_over` | none, returns Boolean | stock 0x225256, 0x225285; host `Query::MouseOver` | whether the pointer is on the interface. The host first tests the pointer |
| `toggle_interface` | none | patch 62 (`hide_ui_026g.asm`) | hides or shows the whole root |
| `interface_hidden` | none, returns Boolean | patch 62; host `Query::Hidden` | asked on every key |
| `show_character_toggle` | none | stock 0x26CCF2 | window key: opens or closes Character |
| `show_shop_toggle` | none | stock 0x26CD1B | the same for the shop |
| `show_inventory_toggle` | none | stock 0x26CD41 | the same for the inventory |
| `show_friends_toggle` | none | stock 0x26CD67 | the same for the friends list |
| `srp_scene_fade` | per_mille: uint, loading: uint | patch 81 (`vostok/lobby_menu.rs`) | black over the 3D scene, under every panel, with a spinner |
| `srp_lobby_state` | pick: uint, shown: uint | patch 81 | which card the lobby window frames |
| `srp_lobby_window` | none | patch 81, its diagnostics build | opens or closes the lobby window |
| `srp_faces` | face: uint, count: uint | patch 123 | the account's face; the Face button works only with a count above 1 |
| `srp_offline` | none | patch 389 | the offline notice in the top bar, for good |
| `srp_desk_open` | gun, scope, muzzle, grip, second sight, side, parts, round: uint | the desk patch (`range_desk_menu.rs`) | desk mode: every visible child of the root is hidden, the list and the workshop shown over the match (items) |
| `srp_desk_close` | none | the desk patch | puts back what was shown |

### Top bar, play and the way into a match

| Path | Arguments | Sent by | Effect |
| --- | --- | --- | --- |
| `set_account_name` | name: String | stock 0x223895 | the name in the bar; a sign-in for rooms and for the shop's "Hide owned" box; renames the player in kept reports |
| `set_account_money` | {generic_money, premium_money} | stock 0x223A0B | the server's silver; what shows is that with the unanswered buys and sales (items) |
| `fill_char_info` | {points_available, points_unlocked, experience_current, experience_next_level, nickname} | stock 0x224DC9 | level and experience ring in the bar; the character window's points |
| `set_players_online` | uint | stock 0x225F1E | count in the bar |
| `set_games_online` | uint | stock 0x225EC4 | count in the bar |
| `set_warning_text` | text: String, time: String | stock 0x225FCC | the maintenance notice; an empty text hides it |
| `set_admin_text` | label: String, text: String | stock 0x228E18 | the admin notice; an empty label hides it |
| `show_video_tutorial_link` | Boolean | stock 0x21E7BF; false at each entry of a lobby state, then what the last `9E` said | the link under the player panel. Our server sends every `9E` with false, so nobody sees it |
| `set_disk_query` | uint | stock 0x220ACB | a number beside a disk icon; hidden at 0 |
| `set_active_faction` | faction: uint, name: String | stock 0x225E14 | emblem and name of the player's faction |
| `set_quest_active_faction` | faction: uint, 0 for none | stock 0x225D2F, after the four `setup_player_progress` | the missions window's faction, whose tab it lights again |
| `set_change_name_cost` | uint | stock 0x22501E | the price in the change-name dialog |
| `handle_nickname_validation` | ok: Boolean, name: String, message: String | stock 0x228F9B | the answer in the open change-name dialog |
| `allow_match_making_settings` | Boolean | stock 0x220760 | greys the settings under Play |
| `set_play_button_state` | uint 0 play, 1 leave, 2 ready, 3 not ready | stock 0x21FA45, from 0x21FD40 at each change | Play's label. 1 while a search is on; 2 to a squad's soldier, whose Play says "In squad" instead; 2 and 3 to a soldier of the clan's team |
| `set_play_button_enabled` | Boolean | stock 0x21FB0C, right after the state | Play lit or grey; rooms may keep it their Leave (social). Off in a match, once one is found, and 30 minutes before a maintenance |
| `show_match_making` | Boolean | stock 0x220700 | the search panel; false unlocks the tabs and shows the dialog layer again |
| `set_mm_current_time` | seconds: uint | stock 0x2254BB | restarts the search clock |
| `set_mm_search_properties` | list of {level, value} | stock 0x225644 | the three columns of the search panel |
| `set_mm_search_range` | from: uint, to: uint | stock 0x225744 | which columns are lit |
| `set_mm_sync_state` | text: String, leave: uint | stock 0x225345, 0x22545D; one argument at the first, two at the second | the text replaces the search panel, and the hidden interface shows. Unless `leave` is 1 a match is found: tabs lock, the open dialog closes unanswered, sound 15 |
| `set_loading_level` | picture id: uint | stock 0x2204E6 | the loading screen with the map's picture; everything open closes |
| `set_mm_level` | map: String, mode: String, icon: uint | stock 0x2205E2 | its title line |
| `set_mm_description` | text: String | stock 0x220645 | its text |
| `set_mm_percent` | uint 0 to 100 | stock 0x2209CB | its bar |
| `show_loading_screen` | Boolean | stock 0x2203D0 | shows it, or hides it and lets the picture go. False also ends a shooting range's launch |

### Notifications, invitations, results, missions, rankings

| Path | Arguments | Sent by | Effect |
| --- | --- | --- | --- |
| `add_notification` | {label} | stock 0x220854, for one thing: the clan was disbanded (0x272F37) | a plain line in History and as a popup |
| `add_important_message` | {type, id, sender_name, message_body, ...} by type; reputation: {faction_id, level, reputation, unlock_message}; referral: {nickname, level, reward...}; skill point: {skill_level, reward_id, reward_type, reward_amount} | stock 0x2264AC, 0x226777, 0x226B0E, 0x226D1E, 0x2270B9, 0x2767C3 | type 0 a friend request (social), 1, 3, 4 an invitation (squad, clan, clan team; social), 2 reputation level, 6 referral, 8 skill point: a notification, for 2 and 8 a dialog too. The sixth sender (0x2767C3) writes `type` 7 and nothing else: a premium account began, which the server never causes |
| `remove_important_message` | id: uint | stock 0x28C616 | drops the invitation or friend request |
| `set_daily_bonus_data` | {current_day, completed, data: list of {progress}, reward_item: {dict_id, condition_or_stack, modifiers}} | stock 0x2298B2 | kept for the next call; the movie reads no `reward_item` |
| `show_daily_reward_window` | none | stock 0x229A26 | the daily bonus dialog |
| `show_victory_screen` | none | stock 0x29EDB9, as the game leaves a match (0x27A81A) and again just before the report (0x271960); 0x283543 is the tutorial's | opens the results, waiting for data |
| `fill_victory_screen` | the match's report, below | stock 0x29DAB5 | the results; also a notification |
| `fill_victory_screen_spend_money_detailed` | rounds: list, consumables: list of {dict_id, value}, repair: list | stock 0x2293BE, with every inventory | what was bought in place of the supplies used up, below zero; the first and the third are always empty |
| `fill_victory_screen_drop_item` | {dict_id, item_id, condition_or_stack, rarity_level, modifiers} | stock 0x29F3A4 | the item a drop card gave |
| `fill_victory_screen_player` | list of kits {name, level, state, item_slots, artifact_slots, items: list of {dictId, slotId} with `condition_or_stack` for a stack, `modifiers` and `rarity_level` for anything else}; patch 308 adds `pocket_size`, `additional_medicine`, `heavy_grenades`, `heavy_traps` | stock 0x29ED17 | another player's kits: opens the player window |
| `add_quest` | a mission: {id, dict_id, faction_id, proposal: false from our server, quest_label, quest_icon, text, tasks: list of {text}, the goal with its number at the end (" 6", " 25%"), reward: list of {type, param, amount}, param the item, or the faction of a reputation, time_limit in minutes, rounded up}; `status` only in `quest_message` | stock 0x28DEA1, the object made at 0x28DEE0 | adds it to the missions window |
| `clear_quests` | none | stock 0x28DDF0, before the `add_quest` of each mission in one frame, sorted by goal (0x277250) | empties it |
| `set_quest_reward_multiplier` | reputation: Number, money: Number | stock 0x222E11, by the level of the gear worn | scales the rewards shown |
| `setup_level_data` | list of {faction_id, level, name, reputation} | stock 0x2237DF | names and thresholds of reputation ranks (shop and missions) |
| `setup_player_progress` | faction: uint, level: uint, progress: uint, disabled text: String | stock 0x225CA2 | the player's reputation: the shop's locks, the missions' tabs, the bar's faction ring |
| `shop_list.fillSellers` | list of {name, faction_id} | stock 0x221BB4 | names of the factions |
| `ranking_set_data` | list of {place, nickname, ranking, ranking_diff} | stock 0x22744F | a page of the Players window, and the carrier of our own answers (below) |
| `ranking_set_player` | one such row | stock 0x227681 | the player's own row; `place` 0 for a test bot's account, which the ranking leaves out |
| `ranking_set_players_total_count` | uint | stock 0x227730 | the count of players; clamps the list |

The report of `fill_victory_screen`: `match_id`, `map_name`, `game_mode`,
`match_result`, `team1_score`, `team2_score`, `team1_param`, `team2_param`,
`team_1_players_count`, `team_2_players_count`, `title_0_player` to
`title_3_player` with their values, `score_components` (name, amount, money,
experience, reputation, profile_name, profile_play_time), `statistics_score`,
`statistics_exp`, `statistics_money`, `statistics_reputation` (with
`faction_id`), `statistics_rating`, `players` (name, color, team, kills,
deaths, score, rank), `dropped_item` (dict_id, value, description,
`allow_drop_card`, which nothing reads, and the item's fields when one
dropped). Every number of a score row and of the bonuses is a list, one a kit
that did something in the match (the mask at 0x29AB80), and so are the kits'
names and times: none in a match that paid nothing, three at most. The score
has three rows always. `dropped_item.value` is a share of one. A player's
`color` comes only for the own row (0x29CD2B, by the name without the tag).
Nothing reads `statistics_score` and `statistics_rating`.
The movie also reads `penalty`, `match_rep` and `loyalty_bonus_rep`, which
nobody sends.

### Calls that only feed the items side

| Path | Arguments | Sent by | Effect |
| --- | --- | --- | --- |
| `_itemDescriptor.setItemsDictionary` | list of item descriptions | stock 0x287C55 | the item dictionary every part reads. The game sends the same list to `itemDescriptor` too (stock 0x287C35), which only the HUD has: the host drops that one |
| `set_props_data` | list of {prop_id, min_value, max_value}, and of prop_name, prop_icon, description, postfix, comparable, direction, modifier_type those its description has | stock 0x221780 | names and formats of bonuses and stats |
| `set_items_compatibility` | list of {first_item_dict_id, second_item_dict_id} | stock 0x288924 | which round, sight or camouflage fits what |
| `set_profile_slots_restrictions` | list of {slot_id, category_id} | stock 0x288B00 | what a kit slot takes |
| `setup_shop_items` | list of {faction_id, level, dictId, cost} | stock 0x223421 | the shop |
| `setup_bundle_data` | list of bundles | stock 0x228D35 | the shop's bundles |
| `setup_inventory_data` | list of {id, dictId, faction_id, condition_or_stack, modifiers, upgrades: list of {id, param}, is_attached_to, rarity_level}, `repair_time` and `reroll_time` only when they run; with our `srp_` and `kit_` members (items) | stock 0x2886DB | the whole inventory |
| `update_inventory_item` | one such row | stock 0x287DF6; patch 294 | one item |
| `on_item_sold` | item id: uint | stock 0x229020 | a sold upgrade leaves its item |
| `setup_player_profiles` | list of {name, level, state, hint_text} | stock 0x222179 | the three kits' tabs (0x2362E0 is the HUD's) |
| `select_player_profile` | index: uint | stock 0x2223B0 | the active kit (0x238423 is the HUD's) |
| `fill_player_profile_items` | {profileId, name, icon, items: list of {itemId, slotId, condition_or_stack, enabled}, item_slots, artifact_slots} | patch 199, in place of the stock call at stock 0x222A1F | the kit shown |
| `update_profile_slots_count` | artefact slots: uint, pockets: uint | stock 0x222CD2, only when patch 199 could not give the kit whole | slot counts |
| `set_ammo_bags_count` | uint | stock 0x2217B8, 0x222B8D | ammunition slots |
| `set_quick_slot_size` | uint | stock 0x221810, 0x222BF1 | a pocket's units |
| `update_player_items_weight` | 2 Numbers from the stock call, or 12 from `weight_ui_026g.c` | stock 0x2222E7, through the patch | weight and its effects |
| `set_kit_modifiers` | 68 Numbers | `weight_ui_026g.c`, before each weight | the kit's own modifiers |
| `enable_second_weapon` | Boolean | stock 0x2247D1 | weapon slot 2 |
| `allow_use_two_double_handed_weapons` | Boolean | stock 0x224767 | two long weapons |
| `set_equipment_level` | uint | stock 0x228EBB | the make-a-room form's level (social) |
| `set_player_region` | x, y, x2, y2: uint | stock 0x21E117 | the box over the 3D character that takes a dragged item |
| `fill_skills_properties` | list of {id, name, branch, row, column, icon, max_value, antiskills, branch_points, description_2: a text a rank} | stock 0x2243D6 | the skill trees |
| `fill_skills` | list of {id, value} | stock 0x2247F5 | the player's skills |
| `fill_skills_progress` | list of {id, points, total_points, name}, each an Array with members | stock 0x224ADF | each branch |
| `fill_item_reroll_data` | {reroll_time, regular_cost, premium_cost, modifiers, each with `reroll_available` and `was_rerolled_before`} | stock 0x29F5FB | the modification window |
| `fill_item_reroll_options` | list | stock 0x29F734 | its offers |
| `fill_crafted_item` | {result, dict_id, rarity_level}, `new_modifier` when it gained one; `result` -2 failed | stock 0x29F922 | the upgrade's result |
| `setup_item_craft_prices_general` | list | stock 0x29FAFF | the upgrade's prices |
| `exit_decal_edit` | none | stock 0x264946; patch 47 | the decal editor closes |

### Calls that only feed the social side

| Path | Arguments | Sent by | Effect |
| --- | --- | --- | --- |
| `set_channels` | ten of {id, color}, the first of no channel (id 0) | stock 0x208313 | chat |
| `set_local_player` | name: String | stock 0x209AFA | chat |
| `add_tab` | {id, name, channels: list, channel_to_send, closable, save_history, icon} | stock 0x209A39 | a chat tab, its window and its button in the bottom bar |
| `remove_tab` | id: uint | stock 0x209529, 0x20957A, 0x209FC3, 0x20A09A, 0x20A171, 0x20A241 | takes them away |
| `add_chat_message` | {type, text}, `name` but for the game's own lines, `abbr`, `tab_id` on the private channel, `color` when not the channel's | stock 0x2091AC | a line |
| `focus_tab` | id: uint | stock 0x209D0E, 0x209E6E | opens a tab |
| `focus_chat` | Boolean | stock 0x209B91, 0x209D6A, 0x209EC9, 0x28C0C7, 0x28C889 | gives or takes the keys |
| `next_tab` | none | stock 0x20890D | |
| `previous_tab` | none | stock 0x2088E5 | |
| `finish_typing_message` | none | stock 0x208940 | sends the line |
| `active_tab_id` | none, returns uint | stock 0x208A35, 0x208F36; host `Query::ActiveTab` | also asked while a line is being sent, nested |
| `set_friends_list` | list of {id, name, abbr, icon, status} | stock 0x28B8AB | friends; the count on the bottom bar's button |
| `set_ignored_list` | list of {id, name, icon} | stock 0x28BB89 | |
| `fill_players_search` | list of {id, name, abbr} | stock 0x28BE82 | the answer to the last search, given to whichever part asked |
| `set_squad_player` | place: uint, name: String, id: uint, ready: Boolean | stock 0x227C50 | the movie's two further arguments are never sent |
| `set_squad_player_type` | place: uint, type: uint, weapon dict id: uint | stock 0x222530, 0x22313B | |
| `remove_squad_player` | place: uint | stock 0x2278FE, 0x22794F, 0x2279A0 | |
| `set_squad_commander_mode` | Boolean | stock 0x221BF6, 0x227A03 | whether the player leads |
| `set_clan_name` | name: String, tag: String | stock 0x2A1158 | also the tag before the name in the top bar |
| `set_clan_window_state` | uint 0 to 4 | stock 0x2A1063 | which clan page; whether the top bar shows the tag |
| `set_clan_players_list` | list of {id, name, rank, default_rank, level, status, online} | stock 0x2A03A5, 0x2A083B | |
| `set_clan_progress` | 5 uint: minimum, maximum, current, players, level | stock 0x2A15C7 | |
| `set_clan_manage_permissions` | {invite_permission, kick_permission, change_rank_permission, daily_message_permission, battle_commander_permission} | stock 0x2A141A | |
| `set_clan_ranks` | list, free slots: Boolean | stock 0x2A0E7E | |
| `set_clan_daily_message` | String | stock 0x2A1648 | |
| `set_clan_reservation_enabled` | Boolean | stock 0x2A10C6 | |
| `set_clan_creation_enabled` | Boolean | stock 0x2A0FFC | |
| `set_clan_registration_paid` | Boolean | stock 0x2A0EF7 | |
| `set_clan_ready_players` | ready: uint, total: uint | stock 0x2A0958 | |
| `set_clan_creation_money_collected` | uint | stock 0x2A0F2E | |
| `set_clan_creation_cost` | uint | stock 0x2250C9 | |
| `handle_clan_name_validation` | ok: Boolean, name: String, message: String | stock 0x2A008B | |
| `handle_clan_abbreviation_validation` | the same | stock 0x2A018B | |
| `fill_clan_team` | list of {name, status, ready} | stock 0x2A18AE | the tournament window |
| `show_clan_match_window` | one Boolean, true | stock 0x2A1921 | the movie's function takes none. AS3 refuses an extra argument, the converted panel ignores it. Which of the two players see was not established |

### Sent, and nothing to do

These arrive in a normal session and the movie's functions are empty (gold,
premium, repair, the tutorial). The screen takes them and does nothing; one
message can stand for all.

`set_autobuy` (stock 0x227793), `set_premium_state` (stock 0x227F0F),
`set_premium_store` (stock 0x228D11), `set_premium_exchange_rate`
(stock 0x225073), `set_reroll_cost` (stock 0x224F93),
`set_profile_cost` (stock 0x224FC9), `setup_item_craft_prices_premium`
(stock 0x29FBBE), `setup_item_craft_chances`
(stock 0x29FA3C), `show_squad` (stock 0x22780C),
`set_tutorial_rewards` (stock 0x22ADC9), `show_notes_tutorial_link`
(stock 0x22AF37).

### Sent to a function this movie does not have

The movie refused them and the game ignores the refusal. The host lets the
first three pass without a trace.

| Path | Sent by |
| --- | --- |
| `set_fps` | stock 0x2251ED |
| `set_viewport` | stock 0x2AF4D2, to every movie |
| `add_chat_recent` | stock 0x20936C |
| `itemDescriptor.setItemsDictionary` | stock 0x287C35 |
| `start_decal_edit` | stock 0x29A7E4; whether it ever runs was not established |
| `set_premium_discount_store`, `show_premium_discount`, `show_premium_post_reward` | stock 0x28A7D6, stock 0x28AFEB, stock 0x28AA07 (premium offers, which our server never sends) |
| `show_slide`, `show_survival_notes`, `show_tutorial_choose_name_message`, `show_tutorial_complete_message` | the tutorial's states |

### Only the tutorial's states send them

Every step is done from the first sign-in ([no tutorial](../no-tutorial.md)),
so these never arrive (`remove_items_filter` also answers `skip_tutorial`,
which the movie does not send): `highlight_element`, `highlight_inventory_items`,
`remove_items_filter`, `questWindow.setControlsEnabled`, `enable_element` with
any element but the two buttons, and the element paths `topMenu.questButton`,
`topMenu.inventoryTab`, `statusPanel.playBtn`, `statusPanel.videoTutorial`,
`statusPanel.survivalNotesBtn`, `player_profile.btnSetAmmo`,
`player_profile.btnShowAmmo`, `player_profile.paperDoll.getSlotAt`,
`ammoShare.getAmmoRenderer`, `questWindow.btnJoin`,
`questWindow.getFactionButton`, `questWindow.noFactionSelected`.

### Reads and bindings

| Path | What | Host |
| --- | --- | --- |
| `root.chat` | read at stock 0x209493, then its `send_function` set to a game function | `Connection::Chat`, `skhidChat` |
| `_root.player_profile` | read at stock 0x2218B5, then its `_relocateFunction` set | `Connection::Relocate`, `skhidMove` |

### Our answers inside `ranking_set_data`

The server answers our own requests with ranking rows whose `place` is in a
reserved range; the row's `nickname` is a line of fields split at `;`.
`PlayerRanking.fillPlayers` (`controls/PlayerRanking.as` 162) offers each batch
to eleven readers in turn, by the first row's place. For the screen this is
one typed router at the boundary, `lobby_menu/ranking.rs`. The order of the
readers does not matter there: every answer has an address of its own, also
the two that start with `R1;`.

| First place | Line | Reader | Part |
| ---: | --- | --- | --- |
| 2,000,000,000 and 2,100,000,000 up | `M1;` `M2;` `J1;` | `BottomPanel.matchesTake` | none: the old "Matches" tab, always hidden. The server answers nothing there since 2026-10-17 |
| 2,060,000,000 to 2,079,999,999 | `S1;...` | `RoomsWindow.take` | social |
| 2,085,000,000 | `R1;<status>` | `RangeLaunch.take` | items (`ui_model::range`) |
| 2,090,000,000 to ..099 | `P2;L;...` with `K;` `Q;` `S;` `T;` `P;` `U;` rows | `LocalPlayerProfile.presetsTake` | items |
| 2,094,000,000 | `N1;...` own item names | `ItemNames.take` | items |
| 2,094,000,001 | `N2;...` names of the kits viewed next | `ItemNames.take` | the player window |
| 2,094,000,002 | `N3;...` loadout names | `ItemNames.take` | items |
| 2,096,000,000 | `H1;1` or other | `InventoryList.ownedTake` | items |
| 2,097,000,000 to ..099 | face, count, what was done | `FaceChoice.take` | frame (faces) |
| 2,097,500,000 | `K1;1` or `K1;0` | `LocalPlayerProfile.answerTake` | items: the oldest guess is answered |
| 2,097,500,001 | `S2...` or `W2...`, 27 characters | `RerollPreview.take` | items |
| 2,097,600,000 | a player's skills | `PlayerSkills.take` | the player window |
| 2,200,000,000 | `R1;<status>;<match in hex>;<size>` | `NotificationListScrollContent.replayTake` | frame (History's replay prompt) |
| under 2,000,000,000 | a real page | the Players window | frame |

### In the old movie, never called

63 public functions of the document that neither the game, a patch nor the
movie itself calls:

`add_mm_player`, `add_report`, `add_squad_invite`, `apply_char_stats`,
`apply_mm_players`, `clear_channel`, `close_system_message`,
`create_perk_tree`, `create_perk_trees`, `fade_in`, `fade_out`,
`fill_craft_data`, `fill_player_data`, `fill_victory_screen_match_bonus`,
`fill_victory_screen_spend_money`, `handle_daily_message_validation`,
`lock_paperdoll`, `name_change_answer`, `remove_highlight`,
`remove_mm_player`, `remove_quest`, `remove_report`, `setBatteryEnabled`,
`setPlayerInfo`, `setTDMEnabled`, `set_achievements`,
`set_add_profile_button_enabled`, `set_add_profile_button_hint`,
`set_admin_message`, `set_change_name_properties`, `set_char_stats`,
`set_clan_players_required`, `set_craft_premium_cost`,
`set_craft_regular_cost`, `set_drop_items_properties`, `set_faction_bonus`,
`set_item_props_data`, `set_item_props_min_max_values`, `set_minimum_ammo`,
`set_mm_average_time`, `set_mm_mode`, `set_mm_place`, `set_mm_players`,
`set_mm_progress`, `set_mm_status`, `set_mode`, `set_ping`,
`set_player_speed`, `set_status_message`, `set_upgrade_slots_restrictions`,
`set_vouchers_data`, `setup_shop_data`, `show_chat`,
`show_choose_faction_message`, `show_disk_query`, `show_loading_wheels`,
`show_quest_selector`, `srp_desk_refused`, `start_message`,
`switch_mm_to_def`, `switch_mm_to_loading`, `update_profile_experience`,
`update_quest`.

(`remove_highlight` is reached only from `highlight_element`.) Twelve more are
public but called only inside the movie: `checkbox_tournament_match_clicked`,
`handleInput`, `has_active_message`, `layerRoomsWindow`, `replacePlayerName`,
`set_log_list` (empty), `set_player_level`, `showHistory`, `show_player_info`,
`show_quests_toggle`, `try_buy_item`, `updateNewItems`. The last three are
`addChild`, `addChildAt` and `setChildIndex`, overridden to keep the top layer
on top.

## Calls out

The game's own list of names it takes from this movie is a table in the
executable at 0x9C56C8 to 0x9C5884 (112 names, by `scaleform_callback`,
0x28C2C0). Ours are read before it by the patches. The host's list is
`METHODS` in `client-ui/src/game/lobby.rs`, plus the calls with rows and the
two bound functions: 125 names in all. 12 of them nobody reads (last table),
so 113 are left.

Rows (`skhidMove`, `apply_profile_items`, `apply_skills`) are read by the game
member by member, some without looking at the tag: every number in them has to
be a whole Uint. `lobby::Row` has the members.

### Of the frame

| Name | Arguments | When |
| --- | --- | --- |
| `sound_play` | sound: uint, 0 to 6, 8 to 10, 13 to 18 | 0 click, 1 pointer on a button, 2 and 3 Play pressed and let go, 4 typing, 5 a chat line, 6 an important message, 8 backspace, 9 and 10 the ammunition panel, 13 a dialog opens, 14 a perk moved, 15 match found, 16 the squad panel, 18 sign-in |
| `set_mouse_cursor` | cursor: uint, 1 to 12 (the host lets 13 pass) | the pointer's shape changes: 1 arrow, 2 over a control, 6 over an input field; chat 7, 8, 9 at a window's edges; ammunition its own |
| `subsystem_activated` | name: String | a top-menu window opened by the player |
| `show_settings` | none | the settings button |
| `power_off_button_click` | none | the exit button, then Yes |
| `go_to_knowledge_base` | none | the knowledge base button, then its dialog's yes |
| `video_tutorial_link_clicked` | none | the replay link in the bar, the History prompt's Download, a shooting range that is ready |
| `video_tutorial_hide_clicked` | none | the replay link's X |
| `play_button_clicked` | none | only if the rooms window does not exist: it always does, so never. Play asks rooms (social) |
| `checkbox_tournament_match_clicked` | clan match: Boolean | the match settings: PvP or clan match |
| `request_nickname_validation` | name: String | a second after the last letter in the change-name dialog |
| `change_player_nickname` | name: String, 0: uint | its Accept |
| `system_message_clicked` | id: uint, yes: Boolean | the game's yes/no dialog. Its ids are 215, 216, 218 and 219, and it acts on a yes alone (0x2A2BA0) |
| `system_message_ok_clicked` | id: uint | any OK box. The game looks for 666 alone, the maintenance's: it ends and starts the launcher (0x28CC70) |
| `important_message_read` | id: uint, 0 accept or 1 decline: uint, type: uint | an invitation's dialog, a friend request |
| `buy_ok_clicked` | dict id: uint, count: uint, seller: uint, false: Boolean | the buy dialog, one item kind |
| `buy_shop_item` | bundle id: uint | the buy dialog, a bundle |
| `sell_ok_clicked` | item id: uint, count: uint | the sell dialog |
| `profile_rename` | kit: uint, name: String | the rename dialog opened on a kit |
| `close_victory_screen` | none | the results close |
| `use_drop_card` | match: uint, voucher item id: uint | the results' card slot, or once a card bought there has come |
| `victory_screen_request_player_data` | who: uint, match: uint | a double-click on a player of the results. Also: 0xFFFFFF01 and a match asks for its replay; 0xFFFFFF02 an account id, 0xFFFFFF03 a place in the rankings, 0xFFFFFF04 a place in the player's room ask for that player's kits |
| `request_players_range` | start: uint, count: uint (one byte) | a page of the Players window; and every request of ours, below |
| `change_quest_faction` | faction: uint | Join in the missions window. Answered by the standings with the new faction, then by its missions; a refusal is silent (our server refuses none of the four) |

`request_players_range` at a reserved start (count 1 unless said):

| Start | Asks |
| ---: | --- |
| 2,060,000,000 and up | rooms (social; the offsets are in `rooms/RoomsWire.as` and `ui_model::rooms`) |
| 2,085,000,000 | the shooting range's state, once a second while it is being made |
| 2,090,000,000 and up; 2,090,100,000 and up; 2,098,000,000 and up; 2,097,500,000 | loadouts, perks, skill builds, their icons, quick keys, the mark after a guessed action (items) |
| 2,095,000,000 + 1 to 5 | that lobby picked in the lobby window |
| 2,096,000,000, + 1, + 2 | the "Hide owned" box: ask, untick, tick (items) |
| 2,097,000,010 + face | that face picked |
| 2,200,000,000 | the replay asked for, once a second: 30 times, or up to 3 minutes while it is being made |

`find_players` (text: String) is the player search of friends, clan, squad and
tournament, and carries two texts of ours: `S1C;...` makes a private room,
`SR1;...` starts the shooting range.

### Of the other parts

| Part | Names |
| --- | --- |
| items | `skhidMove` (1 to 255 rows; answers a Boolean), `apply_profile_items` (rows, at most 241), `profile_changed` (kit: uint under 3), `ammo_container_showed`, `ammo_count_updated` (uint, uint), `handle_drag_start`, `handle_drag_end` (dict id), `start_item_upgrade`, `exit_item_upgrade`, `item_reroll_opened` (item id), `drop_upgrade_item` (host, upgrade), `relocate_upgrade_item` (host, upgrade, slot), `start_decal_edit`, `cancel_decal_edit` (host, decal), `reroll_item_modifier`, `modifier_choosed` (3 uint), `craft_item` (4 uint), `apply_skills` (rows of id and value), `reroll_ok_clicked` (branch, currency) |
| items, our patches | `srp_near_items`, `srp_near_modules`, `srp_shown_kit` (pairs of uint, the last two after a header), `srp_rename_item`, `srp_rename_loadout` (uint, String), `srp_switch_form` (uint), `srp_set_upgrade_value` (3 uint), `srp_set_reticle` (5 uint), `srp_bench_reticles` (3), `srp_inspect_reticle` (1), `srp_inspect_brightness` (1 or 2), `srp_inspect_offer` (5), `srp_inspect_reset`, `srp_end_inspection`, `srp_range_preview` (8), `srp_range_preview_exit`, `srp_desk_view` (1), `srp_desk_preview`, `srp_desk_pick` (8), `srp_desk_close` |
| chat | `skhidChat` (text, channel, for channel 4 the tab; answers a Boolean), `chat_enter_start`, `chat_enter_cancel`, `chat_tab_close` (tab) |
| friends, squad | `add_friend`, `remove_friend`, `add_ignore`, `remove_ignored` (id), `add_friend_name`, `add_ignore_name`, `start_friend_message`, `invite_to_squad` (name), `leave_squad`, `disband_squad`, `remove_from_squad` (id), `comment_about_user` (name, kind, sub-kind; kind 1 a claim, 2 a compliment, from the results only, 254 the chat mute), `find_players` |
| clan | `clan_window_opened`, `clan_members_tab_opened`, `clan_team_window_opened`, `clan_match_closed`, `create_clan`, `create_clan_team`, `leave_clan`, `leave_clan_team`, `disband_clan`, `disband_clan_team`, `oust_commander`, `request_to_join_clan_team`, `cancel_clan_registration`, `buy_clan_registration` (uint), `reserve_clan_name` (2 String), `request_clan_name_validation`, `request_clan_abbreviation_validation`, `invite_player_to_clan`, `invite_player_to_clan_team`, `remove_team_member`, `set_another_clan_team_commander`, `update_daily_message`, `clan_create_rank` (String), `change_status_clan_team_member` (String, uint), `kick_member` (uint, String), `rank_up_member`, `rank_down_member`, `clan_remove_rank` (uint), `update_invite_permission`, `update_kick_permission`, `update_change_rank_permission`, `update_daily_message_permission`, `update_battle_commander_permission` (uint, Boolean) |

### Nobody reads them

The movie sends these and the host lets them through, but they are neither in
the executable's table nor in a patch, or, the last one, in the table without a
reader. The screen does not send them.

| Name | From |
| --- | --- |
| `subsystem_deactivated` | a top-menu window turned off |
| `show_match_result` | a report opened from History |
| `cancel_changes`, `accept_changes` | the reputation dialog's Close, two dialogs never shown (they are the options menu's names) |
| `accept_decal_edit` | the workshop |
| `on_skills_tree_selection_changed` | the character window |
| `announce_ok_clicked`, `leave_queue`, `hide_chat_button`, `ask_join_game`, `cancel_player_clan_ivite` | dialogs and buttons, most never shown |
| `quest_faction_selected` | another faction's tab in the missions window, lit by the player or the game. Only two states of the tutorial take it (0x2A51F3, 0x2A5403); the lobby's own handlers (0x281750) leave its place empty |

CLIK's own `__handleEvent` is dropped by the host. The executable's table also
has 20 names this movie never sends (gold, premium, repair, the store, the
tutorial, and names the game queues for itself).

## Parts

Sizes are lines of ActionScript, then of the converted file. A symbol's
linkage name is the class the document makes.

The document puts everything in the root, scaled by the stage's width / 1920
below an aspect of 1.85, else by its height / 1080. Over the root's children
is one layer at the stage's own scale: messages and full-screen covers, then
transient windows, then the corner buttons, item cards, the dragged icon and
tooltips. `setlayout` (4573) anchors each window: 123 units from the top and
112 from the right for the inventory, character, missions and clan windows;
the kit panel 112 from the left; results and rankings in the middle; the two
notification lists at the bottom right.

### 1. Shell: layers, windows, Esc and keys

- Shows: nothing of its own but black, the spinner, the "connection" clip and
  the fade.
- From: `LobbyMenu.as` (layers 497-572, windows 831-946, Esc 3148-3249, window
  keys 3252-3347, sync 3091-3140, layout 4573-4775, scene fade 4859-4913,
  hidden interface 5078-5143, keys 5145-5211), `controls/Modals.as` 121,
  `controls/Transient.as` 283, `controls/UIWindow.as` 121,
  `managers/SubsystemManager.as` 36, `MainScene.as` 123.
- Converted: `lobby_menu/symbols.rs` 10339-21618 and 21837-21992,
  `lobby_menu/controls.rs` 26618-26766, 43089-43569, 43571-43749,
  `lobby_menu/managers.rs` 3-63.
- In: the first table of "Calls in", but `srp_faces`, `srp_offline`,
  `srp_lobby_*`, and the two desk calls (items).
- Out: `sound_play` 18, `subsystem_activated`, `set_mouse_cursor`.
- Art: `BackBlack`, `LoadingIndicator`, `SrvSyncClip`.
- Rules: [Esc](../esc.md), [transient windows](../transient-windows.md),
  [the hide key](../hide-ui-key.md), [lobby keys](../lobby-keys.md) (R rooms,
  Enter Play). A window is one of Character, Inventory, Shop, Clan, Rooms,
  Players, Missions, or none; the results replace it. Any of them closes the
  one before.
- Dead: `highlight_*` and `SpriteHighlight` (tutorial), `_front_container` and
  `_top2_container` (always empty), `FadeBackground` with `fade_*`,
  `LoadingWheelsShared` with `show_loading_wheels`, `BackWhite`,
  `get_temp_players`, the M key, `onProfileIndexChange`, `showIM`,
  `toggleInvites`, `getItemTopParent`.

### 2. Top bar

- Shows: the player's name with the clan tag, level (a badge from 100), the
  experience ring, silver, a clock while an answer is awaited, the Lobby, Face
  and knowledge base buttons; seven tabs; Play with the match settings' arrow;
  players and games online; the faction's emblem and progress; exit and
  settings; under it the offline, replay, maintenance and admin notices.
- From: `controls/StatusPanel.as` 1016, `controls/TopMenu.as` 483,
  `controls/OfflineNotice.as` 102, `buttons/TabToggleButton.as` 138,
  `buttons/ButtonClickPlay.as` 223, `buttons/ButtonQuestFaction.as` 134,
  `controls/ProgressIndicator.as` 218, `controls/PanelButton.as` 127,
  `face/FaceButton.as` 39, `controls/LevelInsignia.as` 35,
  `player/ReasonsTip.as` 279, `top_fla/topPanelLeftContainer_56.as` 213,
  `top_fla/top_panel_right_78.as` 99.
- Converted: `lobby_menu/controls.rs` 39200-41320, 42309-43087, 30387-30623,
  34756-35108, 31021-31215, 25703-25822; `lobby_menu/buttons.rs` 4113-4309,
  464-779, 1972-2262; `lobby_menu/player.rs` 12535-13131; `lobby_menu/face.rs`
  3-60; `lobby_menu/top_fla.rs` 557-1080.
- In: `set_account_name`, `set_account_money`, `fill_char_info`, the online
  counts, notices, faction, `set_change_name_cost`, `set_play_button_*`,
  `set_sybsystem_enabled`, `setup_player_progress`, `set_clan_name`,
  `set_clan_window_state`, `srp_offline`, `enable_element`.
- Out: `show_settings`, `power_off_button_click`, `go_to_knowledge_base`,
  `video_tutorial_*`.
- Art: `SrvTopMenuContainer`, `SrvTopMenu`, `SrvTopMenuBar`, `SrvTopPlayBtn`,
  `LabelMaintenceTops`, `LabelMaintenceTopsAdmin`, `League028Newcomers` to
  `League028Legendary`, `LobbyMenu_TopPanelIcons`. The Rooms tab's icon and
  the clock are drawn in code.
- Play and the Rooms tab are driven by the rooms window every frame
  (`showRoomsPlay` 900, `followClanTab`, `paintRoomsTab`). In the screen they
  are read from the state.
- State, `lobby_menu/top_bar/` (`F-P1`): `TopBar::apply(Event, Around) ->
  Vec<Action>`. `Around` lends it the rooms, the search and the clock; what
  those know it does not keep.
  - `play(around)` is what Play says, whether it can be pressed, and why not:
    `LeaveRoom`, `LeaveQueue`, `InSquad`, `Go` with the game's word, or `Grey`
    with `Why`. The reasons, a line each of the tip, are the rooms'
    (`Rooms::reasons`), for Join, New room and Player vs Bots too.
  - `chosen(rooms)` and `allows(tab, search)` are the tabs. The bar keeps which
    of the six windows is open, and nobody else does: a window's cross and key,
    the emblem and Esc are its `Input`s, and its `Action::Open` and `Close` say
    what to show. Whether the rooms are open they know themselves. A tab is
    locked by its subsystem, the Rooms tab by the clan's; a found match locks
    Character, Inventory and Shop and closes the one that is open.
  - The Rooms tab's word and yellow are `Rooms::tab` and `is_marked`.
  - `notices()` are all that hold, from the top: offline, the replay's link,
    maintenance, the administrators' line.
  - The player's name, level, ring and faction are in `Account` and `Factions`;
    the bar has only the faction's name, which has a word for none.
  - Told by parts without a state yet: `Event::NewGoods`, the shop's count, and
    `Event::Unanswered`, the clock beside the silver. The count is of the goods
    that a rank gained since the sign-in unlocked (`GangShop.setPlayerProgress`:
    a seller's first standing counts none, each call that comes a frame or more
    after the last begins from none) less those whose whole tile was on the
    screen in the shop (`InventoryItem.updateGlow`). The silver shown is the
    kits' part's: the server's with the unanswered buys and sales.
  - The Lobby and Face buttons open the windows of `F-P12`: they are no event
    here.
- Nobody sees the replay's link (above). Its notice and calls are in the state.
- Dead: the gold box and its button, `panel_message` and its announcement,
  `panel_ping_block`'s value, `setProfileCost`, `setupProfiles`,
  `selectProfile`, the daily strip's button, `notesTutorial`. The shop tab's
  count of new items is live: it shows when a faction rank unlocks some.
  Whether `panel_time_block`, `panel_ping_block` and `panel_message` still
  draw something was not established.

### 3. Match settings and the search panel

- Shows: under Play, the PvP, Player vs Bots, PvE, clan and training rows; in
  the middle of the bar, the search clock, three level columns, or the text
  of a found match.
- From: `gsearch/MatchMakingSettings.as` 289, `gsearch/LobbyGameSearch.as`
  332, `top_fla/` sections 126, 126, 68, 68, `buttons/CheckBoxIcon.as` 59,
  `controls/UnfocusedCheckBox.as` 99.
- Converted: `lobby_menu/gsearch.rs` 1171-1880 and 502-1169,
  `lobby_menu/top_fla.rs` 3-273, 355-527, 1124-1216.
- In: `allow_match_making_settings`, `show_match_making`,
  `set_mm_current_time`, `set_mm_search_*`, `set_mm_sync_state`.
- Out: `checkbox_tournament_match_clicked`. Player vs Bots opens the rooms'
  form (social).
- Art: `SrvTopMatchSelection`, `ColumnSearchProgress`.
- The panel is not shown to a room's member: rooms decide (`hidesSearch`).
- Players see one thing in it: "match found", on the way to the shooting range.
  Nobody sees the clock and the columns, nor the text that the squad is not
  ready. The server tells a wait only to a clan's team that waits for another
  (`play.rs`, `queue_status`). A team waits after `49 21`, which the game sends
  after `83 30`, the answer to `30`; and `30` has one sender (0x26FDD0, called
  at 0x28C3E4), in `play_button_clicked`, which the movie never calls.
- State, `lobby_menu/matchmaking/` (`F-P2`): `Matchmaking::apply(Event, Around)
  -> Vec<Action>`; `Around` lends it the rooms, the squad, the account and the
  clock.
  - The search is none, a `Wait`, a blocked squad's text or a found match's.
    `panel(around)` is what the middle of the bar shows, if anything;
    `is_found()` and `is_on()` hold for a room's member too.
  - `Action::Found` is for the shell: the message that is up closes unanswered,
    a drag ends, a hidden interface shows, and the bar gets
    `Event::MatchFound`.
  - `held(row, around)` is why a row of the settings is grey, `None` for one that
    can be pressed. PvE, training and the two boxes under the chosen row are
    grey in the art and stay so.
  - Player vs Bots is `Action::Rooms(Input::NewWithBots)`. PvP and the clan match
    turn each other: `OpenTeam` and `CloseTeam` are for the window of the clan's
    team, which tells back `Event::TeamLeft`.
  - Whether the settings are open is here; what closes a transient window
    (`transient-windows.md`) sends `Input::Dismiss`.
- Dead: `leaveQuenue`, `averageTime`, `setPlace`; the ranked, tournament,
  charge, team, PvE and training boxes do nothing when pressed.

### 4. Bottom bar

- Shows: Friends with the count online, the chat tabs with arrows when they do
  not fit, History.
- From: `controls/BottomPanel.as` 1694, of which about 250 live (203-208,
  293-445, 1640-1694), `controls/ButtonBarBottom.as` 279,
  `buttons/BottomTab.as` 233, `buttons/ButtonFriends.as` 64.
- Converted: `lobby_menu/controls.rs` 3-3140 and 3142-3701,
  `lobby_menu/buttons.rs` 3-327 and 805-922.
- In: `add_tab`, `remove_tab`, `next_tab`, `previous_tab`, `set_friends_list`,
  `add_notification` (History's button is grey until the first).
- Out: `chat_tab_close`.
- Art: `SrvBottomPanel`, `ButtonChatTabBottom`.
- Dead: the whole "Matches" tab and window (210-262 and 446-1634, its tab is
  always hidden), `barInvites` (only `add_squad_invite` fills it), `debugLine`.
- It also makes the rooms window (`makeRoomsWindow`); a screen makes it from
  the shell.

### 5. Dialogs

- Shows: one dialog at a time over black, the next one after it; a tenth of a
  second of growing and fading in and out.
- From: `controls/Message.as` 364 and `messages/` 4,008, with `controls/SilverPrice.as`
  75 and `buttons/DailyDropRenderer.as` 121; of these `MessageCraftItem` 687 and `MessageRerollItem`
  592 are the items side's.
- Converted: `lobby_menu/controls.rs` 25967-26616, `lobby_menu/messages.rs`,
  `common/messages.rs`.
- The document registers 24 names. What each is:

| Name | Class, lines | Opened by | State |
| --- | --- | --- | --- |
| `apply` | `MessageApply` 199 | exit, links, closing a clan match, a replay, the range, an item already owned | live |
| `ok`, `debug` | `MessageBox` 88 on `MessageNoClose` 94 | refusals; the game's own texts | live |
| `ask_system_message` | `MessageApplyExternal` 33 | the game's yes/no | live |
| `change_name` | `MessageEnterName` 258 | the pen beside the name | live |
| `rename` | `MessageRename` 155 | a kit, a loadout, an item | live |
| `ask` | `MessageAsk` 418 | every purchase (`try_buy_item`, `LobbyMenu.as` 2661) | live |
| `asks` | `MessageAskSell` 155 | every sale | live |
| `askr` | `MessageAskRelocate` 43 | a stack dragged into a slot (items) | live |
| `invite` | `MessageAskInvite` 94 | an invitation in the list | live |
| `message_unlock_rank` | `MessageFactionRank` 120 | a reputation level; its notification | live |
| `message_unlock_level` | `MessagePlayerRank` 79 | a player level | live |
| `daily_reward` | `MessageDailyReward` 118 | `show_daily_reward_window` | live |
| `player_info` | `MessagePlayerInfo` 142 | the results, the rankings, rooms | live; holds a kit panel and a skill window (items) |
| `upgrade_item` | `MessageRerollItem` 592 | the item's menu | items |
| `craft` | `MessageCraftItem` 687 | made directly, not as a message | items |
| `quest_message` | `MessageQuestInfo` 40 | nothing: a row passes a press on only with a `type` of 2 (`ButtonNotificationLog.onClicked`), and a mission has no `type` (0x28DEE0, 0x28E8C1) | dead |
| `sync` | `SyncClip` 28 | made directly by `show_sync` | not a message |
| `anno`, `no_faction`, `exit`, `char`, `noclose`, `message_unlock` | 54, 32, 118, 128, 94, 113 | nothing that runs | dead |

- `quest_selector` is asked for and never registered: dead.
- In: `show_system_message`, `handle_nickname_validation`,
  `add_important_message`, `set_daily_bonus_data`, `show_daily_reward_window`,
  `fill_victory_screen_player`, `set_mm_sync_state` and `set_loading_level`
  (close it unanswered).
- Out: as in the table of the frame's calls.
- Art: `MessageSmallBackground`, `CloseButtonDef`, `SrvButtonSkinned`,
  `OptionStepperBtn`, `SrvCostLabelShared`, `ContextPattern`,
  `SrvMessageEnterName`, `SrvMessageEnterNamePlayer`, `SrvMessageInvited`,
  `SrvMessageFactionRank`, `MessageLevelUnlocked`, `SrvMessageDailyReward`,
  `SrvMessagePlayerProfile`.
- Rules the queue keeps: a forced dialog hides the one shown, and as one closes
  the oldest of the others comes; while the results are up dialogs wait, except a
  refusal and what is asked for on them, which are drawn over them; one that
  cannot be closed now ignores Close, Esc and a match. Forced are `apply`,
  `invite`, `ask`, `asks`, `askr`, `upgrade_item` and `player_info`. A box of the
  game's with an id takes the place of the last one with it.
- Without an answer (a match found, then its loading) the one shown closes and the
  next comes, so each of the two calls closes one. The game hears nothing of it.
- Esc closes a dialog by `close_active_window` alone. As a key it comes to the movie
  as well (0x26CB80): its press while a text box has the keys, which takes it, and
  its repeats and release always. So a screen takes no Esc of a key for a dialog.
  With the results up the game does not look whether the key goes down or up
  (0x26CC0E), so it asks again at the release: `Question::ActiveWindow` has to say no
  once after an Esc it told, or the release closes what is under the dialog.
- Sound 13 is played as a dialog is asked for, also when it has to wait. `ok` and
  `debug` have none.
- State, `client-ui/src/native/lobby_menu/dialogs/`:
  `Dialogs<T>::apply(Event<T>, Around) -> Vec<Action<T>>`. `Around` is what it reads
  of the lobby: the silver shown, the squad, the team, the clan, the clock. `T` is
  the shell's own type for what a yes or a no of a part's question does.
- A part wants a box by an `event::Request`, and hears of it by an `Action`. The
  shell joins them:

| From | The box | The answer goes to |
| --- | --- | --- |
| the top bar's `Ask(question)`, the match settings' and the team's question, items | `Request::Question` with the labels and what a yes and a no do | `Action::Answer(T)` |
| the top bar's `ChangeName(price)` | `Request::ChangeName` with `Account::name` | the game |
| a kit's, an item's, a loadout's rename | `Request::Rename`, the name empty when it is the stock one | `Action::Rename`, for the kits' part or the items', which show it at once |
| an invite pressed | `Request::Invite` | `Action::AnswerInvite`: `invitations::state::Event::Answer` |
| the notifications' `Rank` (once the shop knows its goods) and `Level` | `Request::Rank`, `Request::Level` | `Action::Shop` and `Character`: a window of the top bar |
| the notifications' `prompt()`, after each of their events | `Event::Replay` | `Action::AcceptReplay`, `CloseReplay`: their `Input` |
| `ui_model::range::Launch` | `Event::Range` | `Action::CancelRange`: its `Cancel` |
| buy, sell, a stack moved, another modification, a player's kits | `Request::Guest` | `Action::Enter`, `Closed`; the guest says `Event::Done`, and `Event::Hold` while it may not be left |

- `shown(around)` is the box that is up: a number that is another one with each new
  box (it grows anew then), its kind with what it carries, its text by key, and its
  buttons by key with whether they are lit. `is_any()` is why R, Enter for Play and
  the item search do nothing.
- A text the game tells without an id may be a refusal. The clan and the results
  want to hear of it too.
- The name's sign (`Check::Bad`) grows for 1 s, stays 3 s and goes in 0.7 s while the
  player types on: that is the picture's.

### 6. Notifications and History

- Shows: popups at the bottom right that go by themselves; History, the same
  lines kept, with a replay button on a match's.
- From: `controls/NotificationList.as` 397,
  `controls/NotificationListScrollContent.as` 1514,
  `controls/ScrollContent.as` 420, `buttons/ButtonNotification*.as` 451 without
  the unused `ButtonNotification.as`.
- Converted: `lobby_menu/controls.rs` 26768-27479, 27481-30318, 37243-37974;
  `lobby_menu/buttons.rs` 1137-1844.
- In: `add_notification`, `add_important_message`, `fill_victory_screen`,
  `show_system_message` (`quest_message`), `ranking_set_data` (`R1;`).
- Out: the replay's ask and polls, `video_tutorial_link_clicked`.
- Art: `SrvNotificationList`, `SrvNotificationListSC`,
  `NotificationRendererSkinned`, `NotificationQuestRendererSkinned`,
  `NotificationInvitedRewardRenderer`, `NotificationMatchRenderer`,
  `FactionRankNotif`, `PlayerRankNotif`.
- State, `client-ui/src/native/lobby_menu/notifications/`:
  `Notifications::apply(Event, now) -> Vec<Action>`. A line is a `Notice`: plain,
  an item bought, mission, referral, match, reputation, level. History keeps
  every line since the game was started, the newest last; the old list had no
  limit either, and a match does not unload the lobby.
- Popups stand the newest at the bottom, and come only while History is closed.
  5 s on the screen, 15 s for missions, levels, reputation and referrals; a press
  anywhere else sends them all away; no time runs under the results, and all have
  their whole time again as those close. What does not fit into 1,020 units sends
  the oldest away. Only the picture knows the height of a text, so it says so
  (`Event::Crowded`).
- A press on a match's line opens its report, on a reputation level's its dialog
  (its popup goes then). On the others it does nothing.
- The replay prompt (`replay::Prompt`): waited for (asked, or being made with a
  place in the line), ready, ended, started. A poll a second: 30 without an
  answer, or 3 minutes while it is made. Enter closes a prompt that is not ready.
- The results (`F-P7`) keep the reports by their match, tell when they open and
  close, and make a match's line of the report: `PastMatch::new` with
  `results::totals::Totals`, whose costs came before it. The game tells the
  costs with every inventory (0x270555), and only the one just before a report
  is of a match.
- The inventory tells what was bought (`Event::Bought`): the movie said so for an
  item that is no stack, bought from its card, at the next whole inventory with
  one more of its kind (`InventoryList.as` 1459). Whether Scaleform got that far
  is not established: the dialog calls a function without parameters with one
  (`MessageAsk.as` 404, `ItemCard.onItemBuyAccept`).
- Our server sends no referral.
- History finds and moves the rows' unnamed children by size
  (`historyWiden`, `historyRing`): a screen draws a row 100 units wider.
- Dead: about 230 lines of `REPLAY_DEMO` (off), `clear`'s caller path,
  `ButtonNotification.as`.

### 7. Results

- Shows: victory or defeat with the score, four best players, both teams, the
  rewards by row and column, the dropped item and its chance, the drop card.
- From: `controls/VictoryScreen.as` 1564, `controls/PlayerList.as` 474,
  `controls/PlayerListRenderer.as` 224, `controls/TipVictoryScreenColumns.as`
  99, `item/ItemRendererReward.as` 99, `vs_fla/` 265.
- Converted: `lobby_menu/controls.rs` 43878-47056, 31643-32363, 32365-32692,
  42099-42307; `lobby_menu/item.rs` 4166-4329; `lobby_menu/vs_fla.rs`.
- In: `show_victory_screen`, `fill_victory_screen*`, `setup_inventory_data`
  (the cards owned), `show_system_message` (a card refused).
- Out: `close_victory_screen`, `use_drop_card`,
  `victory_screen_request_player_data`, `add_friend_name`, `add_ignore_name`,
  `comment_about_user`; `buy_ok_clicked` through the buy dialog.
- Art: `SrvVictoryScreenReskin`, `VSScrollingList`, `VSPLayerListRenderer`,
  `SrvColumnsTip`, `InventoryItemHint`.
- State, `client-ui/src/native/lobby_menu/results/`:
  `Results::apply(Event) -> Vec<Action>`, read by `Results::view`: closed,
  waiting for the report, or a report shown. The one just over and one of
  History are shown the same. Every report since the game was started is kept
  by its match, with its costs and its card slot.
- A report is read once and whole (`message::Report`). Its players are two
  teams, or one ranking in three modes, each with its own score: points, the
  time held, the ladder's kills (`listing::Listing`). A ranking is the server's
  order, ten rows in the left column and the rest in the right one.
- The card slot (`card::Slot`): shut (grey), open, buying, held, asked, done with
  its item. One waits at a time, for neither an item nor a refusal says which
  match it is for. A card used goes the way of every call that names an item of
  the account (`UseCard`, then `CardCall` back).
- A double press on a row asks nothing itself: it hands the player window whose
  kits to ask (`Information`), which asks for one at a time. An answer for a
  player of a report stays good, as the match is over: the movie kept it with the
  report and did not ask again.
- For the view: the reputation in the corner showed only when missions or the
  gear gave some, for the movie looks at `match_rep` too, which nobody sends; the
  table has it always. With two kits the bonuses' percents are added up: 3 and 3
  show as 6. Both are the movie's, and whether to keep them is open.
- Dead: premium pieces, `setDropUnlockPositions`, `setSpendMoney`, `setBonus`, Share and Save, the repair and
  ammunition rows, the rating score.

### 8. Missions

- Shows: the factions' tabs, a faction's description with Join, the active
  faction's missions with time left, tasks and rewards.
- State done: `missions/state.rs`, `apply(Event, &Factions, now) ->
  Option<Action>`. The factions are the shared ones, told the message before.
  - `page()` is what the window shows: `First` (none joined: the two `FIRST` to
    choose from, no tab lit, no button), `Missions(faction)`, or `About(faction,
    Button)`, a description over Back to the missions, Join or a grey Join.
    `Page::faction()` is the tab lit.
  - `rows(now)` are the missions, in the game's order, with rewards multiplied and
    `left` as `23:59`. It writes nothing in the place of none.
  - Inputs: `Open` (the window, by any way; gives `subsystem_activated`), `Look` (a
    tab, or a button of the `FIRST`), `Turn` (the button between the missions and
    what their faction is), `Join`.
  - The page stays as it was left while a faction is joined. A telling of the
    player's faction brings its tab back. After Join the description stays until
    the missions come.
- For the view: `TABS` with `Factions::progress` (percent, rank, `gained` of
  `needed`) and `ranks` for a tab and its hint; a tab whose `refusal` is set is
  grey and takes no press; the mark on a tab is `Factions::active()`. The list
  starts at its top when another tab is lit. The shop's button, there with every
  lit tab, sends nothing: the shell opens the shop at `Page::faction()`, its
  filters reset (`LobbyMenu.showFactionInShop`).
- A task has no progress. The game tells the lobby the goal alone; the wins
  counted towards `win_x_games` come from the server (`quest_instance` + 8) and
  only the HUD's list shows them.
- Every mission gives silver and reputation with its own faction. Only these two
  are multiplied, as in the game's notice (0x28E7A1); the movie's other kinds,
  which no mission gives, went by the silver's.
- Time: whole minutes of the movie's clock, one step for all missions, whenever
  each was told (`QuestWindow.timerStep`).
- From: `controls/QuestWindow.as` 781, `controls/QuestItemRenderer.as` 251,
  `controls/ReputationRenderer.as` 110, `controls/TaskRenderer.as` 49,
  `lobby_quest_fla/questContent_7.as` 110; the reputation numbers from
  `controls/GangShop.as` `draw` (items).
- Converted: `lobby_menu/controls.rs` 35631-37063, 35110-35629, 37065-37241,
  41552-41619; `lobby_menu/lobby_quest_fla.rs` 31-205.
- In: `add_quest`, `clear_quests`, `set_quest_active_faction`,
  `set_quest_reward_multiplier`, `setup_level_data`, `setup_player_progress`,
  `shop_list.fillSellers`.
- Out: `change_quest_faction`, `subsystem_activated` (`Quests`).
- Art: `SrvQuestWindowSkinned`, `SrvScrollingListQw`, `SrvQuestItemRenderer`,
  `SrvQuestFactionTab`, `SrvQuestItemInfo`, `LobbyMenu_FactionItemIcons`.
- Its `y` setter also moves the squad list (`QuestWindow.as` 512): the layout
  should own that.
- Dead: `dummy` and `onAddQuestClick` (a test form), proposals, `updateQuest`,
  `removeQuest`, `setControlsEnabled`, the external renderer,
  `quest/QuestList.as` 158 and `quest/QuestListRender.as` 73.

### 9. Players (rankings)

- Shows: the top 100 and "my place", each player's favourite weapon, the count
  of players, the player's own row.
- From: `controls/PlayerRanking.as` 493, `controls/RankingItemRenderer.as`
  158, `controls/FavouriteWeapon.as` 23.
- Converted: `lobby_menu/controls.rs` 32921-33898,
  `lobby_menu/controls/favourite.rs`.
- In: the three `ranking_*` calls. Out: `request_players_range`,
  `victory_screen_request_player_data` and the social calls of its right-click
  menu (`LobbyMenu.showPlayerInfoMenu`, 5312, shared with rooms).
- Art: `SrvPlayerRanking`, `SrvScrollingList`, `SrvRankingRenderer`,
  `SrvRankingRendererPlayer`, `SvButtonWide2`.
- `ranking` is the kills with the favourite, `ranking - ranking_diff` its dict
  id.
- The movie matched a page to a request only by order (`_requestList`), so
  one answer that never came shifted every later row. To put that right the
  server sends a page nobody asked for at each sign-in: the first hundred, then
  the first player again up to 255 rows (`push.rs`, `ranking_flush`). A page's
  rows name their places; an empty one names none.
- State done: `players/state.rs`, `apply(Event) -> Vec<Action>`.
  - `page()` is the tab's list: `Unasked` (closed, or nobody ranked), `Waiting`,
    or `Shown`, a line for each place, `None` where the row has not come. A row
    is a `Player` and whether it is the own one, by the name: no two players
    have the same. `own()` and `count()` are the boxes, `Tab::ALL` the tabs.
  - A row stands at the place it says, whichever ask it answers. Nothing is
    kept when the window closes, but which tab is chosen; an answer then is
    dropped.
  - Asked: the first hundred at each opening, whatever the tab, for the server
    answers that one with the count and the own row too. In "my place" the 20
    rows in sight and 5 more on each side, once the list has moved by more than
    3 rows. One page holds all that is neither told nor on its way.
  - A menu is `Action::Menu` with `Who::Listed`, for a row or for the own place.
- For the view: `Input::Scroll` is the first row in sight, `Action::Scroll` where
  the list goes as a tab is turned to. `Favourite::icon(catalogue)` is the
  weapon's picture; the kills stand without one too. A left press on a row does
  nothing: the row's art has one frame. `subsystem_activated` is the top bar's.
  The server sends no clan's tag with a name here.
- Dead: the clan ranking button, the change of rating.

### 10. Loading screen

- Shows: the map's picture between two bands, the map, mode and its icon, a
  text, the bar.
- From: `gsearch/LobbyGameLoad.as` 235, `rooms/MapPictures.as` 49,
  `Picture.as` 61, `SrvGameModeIcons.as` 89.
- Converted: `lobby_menu/gsearch.rs` 3-500, `lobby_menu/rooms.rs` 595-685,
  `lobby_menu/symbols.rs` 31014-31148.
- In: `set_loading_level`, `set_mm_level`, `set_mm_description`,
  `set_mm_percent`, `show_loading_screen`; the room's mode variant (social).
  Out: none.
- Art: `SrvLobbyGameLoad`, `LoadingTop`, `LoadingBottom`, the pictures of
  `MapPictures` (JPEG bytes, decoded only while shown), `SrvGameModeIcons`.
- Dead: every player and status setter.

### 11. Lobby and face windows

- Shows: cards with a picture and a name; the chosen one framed gold.
- From: `rooms/CardWindow.as` 229, `lobbypick/LobbyWindow.as` 92,
  `face/FaceWindow.as` 143, `face/FaceChoice.as` 168. They draw with
  `rooms/RoomsLook.as` (social).
- Converted: `lobby_menu/rooms.rs` 8-496, `lobby_menu/lobbypick.rs`,
  `lobby_menu/face.rs`.
- In: `srp_lobby_state`, `srp_lobby_window`, `srp_faces`, `ranking_set_data`
  (faces). Out: `request_players_range`.
- Art: `SrpLobbyRoom`, `SrpLobbyBasement`, `SrpLobbyBunker`, `SrpLobbyHangar`,
  `SrpLobbyChapel`, `SrpFace0` to `SrpFace9`.

### 12. Right-click menu

- `controls/SrvContextMenu.as` 339, `controls/ContextList.as` 116; converted
  `lobby_menu/controls.rs` 38226-38905, 4255-4446. Art: `ContextMenuLobby`,
  `SrvContextList`, `ButtonBarContext`, `ContextPattern`.
- Eight classes open it: the document (a kit's tab, a player of the rankings
  or of a room), results, inventory, chat, a friend's row, a squad member's
  row, clan management, the tournament.
- One submenu level, opened by the pointer. Closes on a press outside, the
  wheel, Esc, and with the window it was opened for. An entry can be added
  while it is open (`addItem`, a friend's room).

### 13. Tooltips

- `scaleform/clik/controls/ToolTip.as` 289 and the renderers
  `controls/TextTipRenderer.as` 74, `TextTipRendererSized.as` 44,
  `TextTipRendererData.as` 17, `ProfileTipRenderer.as` 49,
  `ItemTipRenderer.as` 24, `TipVictoryScreenColumns.as` 99. Converted:
  `lobby_menu/controls.rs` 41808-42307, 34648-34754, 24971-25002;
  `ToolTip` itself is `panels/src/tooltip.rs`.
- Named in code 58 times: `SrvProfileTipRenderer` 18,
  `SrvProfileTipRendererStyled` 18, `SrvTextHintRenderer` 15, five others
  seven times.
- Weight and perk tips have their own renderers (items).

### 14. Item card

- Shows: an item's name, level, stats, bonuses and comparison, beside a list
  row, a kit slot, a round, an attachment or the results' item. Two at once
  when compared.
- From: `controls/ItemInfoRenderer.as` 762, `controls/ItemCompare.as` 606,
  `controls/DiffIndicator.as` 266, `controls/LabelDiffIndicator.as` 280,
  `controls/ButtonBarDynam.as` 125, `controls/FixedText.as` 233,
  `item/WeaponDetails.as` 454, `item/ItemDetailsView.as` 131,
  `item/ModificationRolls.as` 373 and smaller ones. Placing and timing are the
  document's (`LobbyMenu.as` 1322-1721): 0.3 s of rest before it is built, 0.4 s
  to reach its bonus lines after leaving the row, 0.2 s of fading.
- Converted: `lobby_menu/controls.rs` 22339-24279, 20035-21397, 4448-4852,
  25064-25701; `lobby_menu/item.rs`.
- Shift shows all rows, Ctrl plain colours, Alt the values in a match.
- Art: `InventoryItemHint`.
- It is used by the frame, the items side and the results. This note takes it
  as one package of its own so that nobody writes it twice.

### 15. Shared data

Written (`F-D1`) but for the labels, in `client-ui/src/native/lobby_menu/`.
`shared.rs` holds it: `Shared::told(message)` changes it, says what is new as
one `Change` and gives the message back for its own part. The parts get
`&Shared` and only read.

- Labels: `data/LocalizationData.as` 122 (host side `client-ui/src/ui/labels.rs`),
  with `F-C2`.
- Items, `catalogue.rs` (from `data/ItemDescriptor.as` 113,
  `data/PropertiesDescriptor.as` 71, `data/ItemData.as` 285,
  `item/ItemFactory.as` 656): `entry(dict)` is an item with a `Kind` that has
  only that kind's members, `category()`, `group()`, `equipment_level()`,
  `stacks()`, `step()` and `decal_places()`; `property(id)` a bonus's name with
  `unit()` and `bonus(value)`, its text; `partners(dict)`, `goes_with(a, b)`,
  `takes(slot, category)`; `icon(entry)` and `slot_icon(entry)`.
- Icon sheets, `catalogue/icons.rs`: `Sheets::place(icon)` is the cell of an
  `Icon`, `None` where the sheet has none, and `Scene::lay_cell` makes a picture of
  it. The cell alone is copied. Twelve sheets of eleven bitmaps are drawn
  from. `LobbyMenu.parseSpriteSheets` (4688) cuts five more that nothing
  shows: `LobbyMenu_ProfileIcons`, `LobbyMenu_TopPanelIcons`,
  `LobbyMenu_FactionIcons`, `LobbyMenu_FilersIcons`, `LobbyMenu_FilersOverIcons`.
- The account, `account.rs`: name, server's silver, level and experience,
  the gear's grade, the clan's standing and tag. Of the static fields of
  `controls/PlayerInfo.as` 319 the squad stays with the squad's part, pockets
  and vouchers with the kit's and the inventory's, the missions' multipliers
  with the missions.
- The factions, `factions.rs`: names, ranks, the player's standing, whose
  missions are done; `progress(faction)` once all three calls came, in any
  order.
- An equipment level has one type, `ids::Grade`, as the server and the
  dictionary count it (0 to 16 today). `Grade::equipment_level()` is the 1, 2
  or 3 players see. A player's or a clan's level is `ids::Level`.
- `samples.rs` draws every icon of the dictionary in rows, for
  `client-ui/tests/lobby_data.rs`. The first part that draws an icon takes it
  away.

## Controls

Counts are of the whole lobby: typed fields in the classes plus `new` in code,
with subclasses. "Family" is the number of classes derived from the control.
Fields the art places without a name are not in them, and
the places do not add up to the total where a field sits in a symbol's own
class that several parts use.

| Control | Fields + new | Family | Lines | Where |
| --- | ---: | ---: | ---: | --- |
| `Button` | 224 + 25 | 215 | 881 | everywhere: top bar 36, clan 33, messages 33, workshop 28, inventory 23, missions 9, ammunition 9, friends and squad 8, bottom bar 8, kit 7, results 7, character 6 |
| `ToolTip` as the base of buttons and slots | 270 + 37 | 255 | 289 | everywhere |
| `ButtonBar` (tabs, bonus lines) | 28 + 2 | 14 | 632 | inventory 7, missions 4, messages 3, item card 3, bottom bar 2, one each in clan, character, chat, kit, squad, menu, top bar, rankings |
| `ScrollingList` | 18 | 17 | 585 | clan 5, missions 3, friends and squad 3, results 2, rankings 1 |
| of these `ScrollingListSmooth` | 10 | 9 | 714 | clan 4, missions 2, friends and squad 2 |
| of these `ScrollingListSmoothDynam` (rows of own height) | 5 | 6 | 227 | missions 2, clan 1, squad 1 |
| `TileList` | 4 | 7 | 767 | inventory 2, the reputation dialog 1 |
| `ScrollBar` | 5 | 3 | 341 | inventory, workshop, squad invites |
| `ScrollContent` (own, for History) | 1 | 0 | 420 | notifications |
| `TextInput` | 14 + 2 | 9 | 632 | clan 4, chat 3, messages 3, inventory 2, friends 1; rooms draws its own |
| `TextArea` | 2 | 2 | 441 | clan's message, chat history |
| `StatusIndicator` (progress) | 11 | 14 | 113 | top bar 2, results 2, clan, character, item card, kit |
| `NumericStepper` | 4 + 1 | 7 | 372 | the buy and sell dialogs, a clan's payment, ammunition |
| `Slider` | 2 | 4 | 358 | ammunition only |
| `DragSlot` | 19 + 2 | 15 | 277 | workshop 11, kit, craft window, the box over the character |
| `Label` | 2 | 4 | 283 | ammunition |
| `ListItemRenderer` | rows | 58 | 87 | rows of every list |
| `DropdownMenu` | 0 | 3 | 433 | none: nothing opens one since the match settings lost theirs. Not ported |
| `ButtonGroup` | 0 | 0 | 186 | inside `ButtonBar` only |
| `TopMenuBar` | by linkage | 1 | 258 | the top tabs |
| Check box | a `Button` that toggles | 4 | 42 to 100 | match settings, inventory, filters, craft and modification windows |

What one typed control has to do, from what the parts rely on:

- **Button.** Up, over, down, disabled, and the same four selected (frames
  `up`, `selected_up` and so on; a missing selected frame falls back to the
  plain one). Three behaviours: `ButtonOver` and `ButtonClick` return to up
  or over after a press and play sound 1 on entering and 0 on letting go;
  Play plays 1, 2, 3; plain ones are silent. A disabled `ButtonClick` still
  shows its tip; a disabled Play takes no pointer, so its reasons are a tip on
  a box laid over it (`ReasonsTip`). A click counts
  when pressed and let go on it, with the left button; the right button and a
  double-click are for the part that asks for them. `toggle`, `selected`, a label
  centred in its field, a label that sizes the button. Focus does not change
  its look in most of them. Enter presses a focused one.
- **Tabs.** One or none chosen; a tab can be locked; keys left and right (or
  up and down) move the choice; the chosen index can be set without counting
  as the player's act (`setByUser`). The bottom bar's scroll by one with two
  arrows when they do not fit.
- **Lists.** Rows made once and refilled; the wheel moves one row a notch
  whatever its size; the smooth kind slides 0.5 s with a strong ease-out (0.25 s
  without a scroll bar), in steps of a twentieth of a row; a held thumb moves
  freely; keys move the choice; a row can be right-clicked, double-clicked and
  dragged. The wheel acts once a frame (`onMouseFnx`, `LobbyMenu.as` 4653).
- **Scroll bar.** Arrows one step, the track one step, a thumb sized by the
  page and at least 10 units, hidden or grey when everything fits.
- **Text input.** A grey default text while empty and without the keys; a
  length limit; select all on open; sounds 4 and 8 while typing; caret,
  selection, copy, cut and paste by the host's clipboard. The game asks
  `is_typing` on each key, before the movie sees it. Esc first takes the keys
  away.
- **Tooltip.** One at a time, 0.3 s after entering, 20 units right and below
  the pointer, turned to the other side at the screen's edge, scale never
  under 1; never during a drag; gone when the pointer leaves or the control
  does. Texts are styled (below), some in rows and columns.
- **Dialog.** The queue of part 5. Enter accepts, Esc cancels.
- **Menu.** Part 12.
- **Drag and drop.** One dragged picture over everything, start and end told
  to every target, the target lit; the game is told by `handle_drag_*`.
  12 files use it, all on the items side; the frame gives the layer. It and
  the slider are written with that side.
- **Tweens.** 57 lines in 21 files, besides the lists: place, scale and alpha
  over 0.1 to 1 s, some with a delay, ease-out strong or none; starting one on the same thing
  replaces the last. `delayedCall` is used as a timer.
- **Timelines.** Spinners and the level ring play frames; most other clips are
  sets of still frames chosen by number or label.
- **Text.** Styled spans (`current`, `highlight`, `highlight_big`, `blue`,
  `yellow`, `gray`, `beige`, `beige_bright`, `descr`, `gold`, `small`,
  `green`, `red`, `white`, `gray_highlight`, a weight warning: colours and two
  sizes, `LobbyMenu.init` 950-1005) in 18 classes; user text inside is escaped.
  60 classes let a field grow to its text and lay out by `textWidth` and
  `textHeight`. `FixedText` shrinks or scrolls a name that does not fit.
  Text centred vertically in ten classes. Drop shadows on code-made fields.
- **Layout.** Anchors to the stage (`setlayout`) and, inside the top bar, the
  bottom bar and buttons, parts held to the left, right or middle
  (16 classes). Positions of windows are rounded to whole pixels.

## Typed state that exists

`client-ui/model` for this movie:

- `Lobby { range: range::Launch }`: the per-lobby owner.
- `range`: the shooting range's launch (`Event`, `Action`, `Answer`,
  `Request`, `PAGE` 2,085,000,000). Used by
  `lobby_menu/range/range_launch.rs`.
- `rooms`: requests, PIN, offers, polls, creation, the schedule of questions
  (`rooms.rs`, `rooms/offer.rs`, `rooms/schedule.rs`), with the ranges `FIRST`
  to `LAST`. Used by `lobby_menu/rooms/requests.rs` and `offer.rs`.
- `slots::Slot`: the kit's slots by number, from `lobby_menu.rs`.
- In the host: `game/lobby.rs` (`Move`, `Row`, `Kind`, the closed list of
  calls out), `game.rs` (`Channel`, `TabId`), `screen.rs` (`Query`, `Answer`).
- `client-ui/src/native/lobby_menu/` (package `F-S1`), all that passes between
  the lobby and the game: `message.rs` with a variant a part and each part's
  calls in `<part>/message.rs`; `ranking.rs`, whose answer an address is;
  `question.rs`; `action.rs` with each part's calls out in `<part>/action.rs`;
  `ids.rs`, `item.rs` and `wire.rs`, which they share. An `enable_element`
  comes by `shell::message::Message::element`; a `Screen` has no way to get
  one yet.
- Shared by the parts (package `F-D1`): the items, the account and the
  factions, "15. Shared data".
- The states of parts without a picture: the top bar with the windows' tabs
  (part 2), the search with the match settings (part 3), the dialogs (part 5),
  the notifications (part 6), the results (part 7), the missions (part 8,
  `missions/state.rs`), the Players window (part 9), and those of the two
  other notes.

Nothing typed exists for the rest of the frame: the shell with its windows and
Esc. `kit`, `settings`, `video`, `performance`, `languages` and `choice` are
other movies'.

## Tests that exist

In `client-ui/tests/movies.rs`, on the movie players have (they need the
mounted archives):

| Test | What it exercises here |
| --- | --- |
| `mounted_movies` (2626) | the lobby from its first frame: labels before sign-in, locked tabs, `set_fps`, the settings button by pointer and one `show_settings`, `get_mouse_over`, results opened, filled with a report and closed, exit with No and Yes, the interface hidden and shown by Esc, the two corner buttons moved out and back |
| its helpers `lobby_icons`, `weight_warning`, `weight_tooltip`, `ammunition`, `lobby_skill_picker`, `lobby_rooms`, `skill_rows` | icon sheets, a tooltip's timer, and the other sides' parts; `skill_rows` also answers `Query` and carries a move out |
| `lobby_chat` (1440), `scrolling_chat` (1323) | chat; the right-click menu by button; a nested `active_tab_id` |
| `room_pin_press` (4120) | rooms; keys and typing under polls |
| `shooting_range` (4580) | the range's dialog, polls and results closed at once; a small item dictionary, inventory and kit that can be reused |

`tests/support/compare.rs` runs one script (`Step`: a call, a set, the clock,
input, a new size) on the panels and on a screen in work, and compares answers,
calls out and pixels, over the whole picture or one `Region`: a part can be
proven before the ones around it exist. `Stage::controls` names points of the
lobby (Settings, Power, the tabs, Confirm, Cancel, CloseResults, MatchSettings,
VersusBots, Friends, Notifications, ContextMenu...).

Several of them call functions the game never does (`lock_paperdoll`,
`show_chat`) or read members by name: a screen's test sends
`set_sybsystem_enabled` and `show_match_making` instead of the first. None of
them covers notifications, missions, the ranking pages, the loading screen, the
cards, the replay prompt or any dialog but exit; the state of the first and the
prompt has unit tests (`lobby_menu/notifications/tests.rs`).

`client-ui/src/game/lobby.rs` has three tests of the calls out.

## Work packages

Lines: ActionScript to read, Rust to write (an estimate from the size of the
live code; no lobby part is converted to a screen yet, so the ratio is a
guess). "Compare" is at 1280 x 720 and 1920 x 1080 with `compare.rs`; regions
are in the lobby's units (1920 wide). The native lobby is built beside the
panels and mounted only when all three sides are in: a movie has one program.

| Id | Covers | Read | Write | Depends on |
| --- | --- | ---: | ---: | --- |
| `F-C1` | pointer, press, hover, focus, wheel and keys for screens; `Button`, check box; sounds and cursor as typed actions. **Built** with the login: [the parts](../native-ui.md#the-screens-parts) | 2,600 | 1,200 | the scene |
| `F-C2` | text for screens: styled spans, growing fields, fitted names, shadows, labels by key. **Built**: shadows, `Words`, a made paragraph | 1,000 | 900 | `F-C1` |
| `F-C3` | tweens and timers on the movie's clock; layout by anchors. **Built**: [how to use it](../native-ui.md#motion-waiting-and-layout) | 2,200 | 700 | the scene |
| `F-C4` | lists: rows, choice, wheel, keys, smooth scrolling, rows of own height, scroll bar | 2,800 | 1,200 | `F-C1`, `F-C3` |
| `F-C5` | tabs (`ButtonBar`, top tabs, bottom tabs with arrows, bonus lines) | 1,300 | 600 | `F-C1`, `F-C2` |
| `F-C6` | text input, stepper. **Built**: `TextInput`, one line | 1,300 | 800 | `F-C1`, `F-C2` |
| `F-C7` | tooltips and their renderers, the reason over a disabled button | 900 | 600 | `F-C1`, `F-C2`, `F-C3` |
| `F-C8` | tiles (`TileList`, the smooth one of the inventory) | 1,600 | 600 | `F-C4` |
| `F-S1` | done: the closed set of messages for the whole movie, parsed; the router of `ranking_set_data`; calls out as a typed enum; queries | | | |
| `F-S2` | shell: scale, layers, windows, Esc stack, transient windows, keys, hidden interface, sync, scene fade | 1,500 | 1,200 | `F-S1`, `F-C1`, `F-C3` |
| `F-D1` | done: shared data: item dictionary, bonus names, icon sheets, the account, the factions | | | `F-S1` |
| `F-P1` | top bar with notices. State done, 2 above. Open: the picture | 2,850 | 1,400 | `F-S2`, `F-C5`, `F-C7`, `F-D1` |
| `F-P2` | match settings and search panel. State done, 3 above. Open: the picture, of the panel the text alone | 1,200 | 600 | `F-P1` |
| `F-P3` | bottom bar | 850 | 450 | `F-S2`, `F-C5` |
| `F-P4` | dialogs: the queue, `apply`, OK, the game's yes/no, rename, change name, daily bonus. State done. Open: the boxes' look, buttons and fields | 1,750 | 1,200 | `F-S2`, `F-C3`, `F-C5`, `F-C6` |
| `F-P5` | dialogs: buy, sell, move a stack; invitation, reputation, level. State of the last three done, with `F-P4`. Open: their look; all of the first three, which have their turn in the queue as a `Guest` | 1,100 | 1,000 | `F-P4`, `F-C8`, `F-D1` |
| `F-P6` | notifications, History, the replay prompt. State done. Open: the popups, History's list and its buttons | 2,800 | 900 | `F-P4`, `F-C4` |
| `F-P7` | results. State done. Open: the window, its lists, tips and the item's card | 2,850 | 900 | `F-S2`, `F-C4`, `F-C7`, `F-P5` (a card bought), `F-P10` |
| `F-P8` | missions. State done. Open: the window, its tabs and its list | 1,500 | 900 | `F-S2`, `F-C4`, `F-C5`, `F-D1` |
| `F-P9` | Players window (SO14 is the same). State done. Open: the window, its tabs and list | 700 | 400 | `F-S1`, `F-C4`, `F-C5`, `F-P10` |
| `F-P10` | right-click menu, and the menu on a player (its entries are done: `lobby-social.md`, SO8) | 550 | 500 | `F-S2`, `F-C1` |
| `F-P11` | loading screen | 450 | 350 | `F-S2` |
| `F-P12` | lobby and face windows | 650 | 450 | `F-S2`; the look of rooms (social) |
| `F-P13` | item card: frame, bonuses, comparison, placing and timing | 2,700 | 1,500 | `F-D1`, `F-C2`, `F-C3`, `F-C5` |
| `F-P14` | item card: rows of a weapon, a round, an attachment; match values | 1,900 | 1,200 | `F-P13` |

The player window's state is done (`player_info/`, `lobby-social.md`, SO15). Its
picture waits for the kit panel and the skill window of the items side.

How to compare each, and what can go wrong:

- `F-C1` to `F-C8`: no part of the lobby shows a control alone. Write a test
  screen on the lobby's own art and compare states with the panels' frames at
  known places (exit button, tabs, History, the missions list). Risk: a control
  shaped after the first part that uses it. The needs above are the whole list.
- `F-S1`: a table test: each call of this note with the types given is taken,
  each name of the "never called" list is refused, wrong counts are refused.
  Risk: `has_active_window` changes state, `set_mm_sync_state` comes with one
  or two arguments, `show_clan_match_window` with one, numbers in rows must
  stay whole.
- `F-S2`: `srp_scene_fade`, `show_sync` and `close_sync`, `set_loading_level`,
  `toggle_interface`, sizes 1280 x 720, 2560 x 1080, 3840 x 2160; keys R,
  Enter, Esc. Risk: one Esc press handled twice (the game's call and the key),
  or an old latch swallowing the first Esc after a match.
- `F-D1`: an icon of each sheet equals the panels' at 1920 x 1080, and an id
  without a place draws nothing (`client-ui/tests/lobby_data.rs`). Owed: the
  same at 1280 x 720, where icons are smoothed; every entry of the live
  dictionary read by `Entry::read` (its categories, icons and values were
  looked through once, on 2026-12-29, not by a test).
- `F-P1`: state done, by unit tests alone, on the game's calls and the server's
  rows with the rooms, the squad and the search beside it. Owed: the comparison,
  once the bar is drawn, as `tests/lobby_top_bar.rs`, region 0, 0, 1920, 150,
  then to 330 for the notices:
  - The eight `set_sybsystem_enabled` false, then true; `set_account_name` short
    and long, with a clan's tag; `fill_char_info` at level 99, 100 and 105 and at
    the last one; `set_account_money`; `set_active_faction` 0 and 3 with
    `setup_level_data`, `shop_list.fillSellers` and `setup_player_progress`;
    `set_players_online`, `set_games_online`, `set_disk_query` 0 and 4.
  - Play with each `set_play_button_state`, on and off; before the loadouts'
    list, with the blocks 0, 8, 32 and all, its tip; as soldier and as leader; a
    press and its 6 s; `S1;N` with a queue and `S1;R`, a press on each Leave.
  - Each tab pressed, pressed again, and from one to the next; the emblem; the
    four window keys and R; a room entered with the shop open; the Rooms tab in a
    vote, in a match, in a queue and with members, its window hidden.
  - `show_match_making(true)`, `set_mm_sync_state` with the shop open, and
    `show_match_making(false)`.
  - The notices one by one and all four, `show_video_tutorial_link(true)` for the
    link; its cross. Exit, the knowledge base and the link, with No and Yes.
  - Not in it: the two rows of the Differences.
  Risk: the exit and settings buttons live in another layer while the lobby is
  active.
- `F-P2`: state done, by unit tests alone, in the order of 0x21D750 and
  0x2252D0. Owed: the comparison, once it is drawn, as
  `tests/lobby_match_settings.rs`, the region under Play and the bar's middle:
  - `show_match_making(true)`, `set_mm_sync_state("..")` in no room and in one,
    `show_match_making(false)`. The clock and the columns only if they are drawn.
  - The arrow, twice; a press outside; Esc; each row's tip.
  - `set_clan_window_state` 0, 1, 3 and 4, with a squad and without. The clan
    match pressed, PvP pressed, No, PvP again, Yes; `show_clan_match_window`; a
    squad joined while it is chosen.
  - Player vs Bots lit, with a kit that cannot play, before a maintenance and
    with a list of maps none of which is the bots';
    `allow_match_making_settings(false)`.
  - Not in it: the row of the Differences.
  Risk: the window of the clan's team opens and closes with the choice, and is
  drawn by its own package.
- `F-P3`: the lowest 50 units, whole width. Tabs added until arrows appear,
  removed, switched by `next_tab`. Risk: the room's tab stands right after the general
  one whatever its id.
- `F-P4`, `F-P5`: the middle of the screen; `show_system_message` twice and once
  over the results; a name checked, refused and accepted. Risk: a dialog that
  is closed by a match answers nothing, while Esc answers No; buttons grow with
  the language. State done, by unit tests alone. Owed: the comparison, once the
  boxes are drawn, as `tests/lobby_boxes.rs`:
  - `show_system_message`: `debug` with 0 twice and `ask_system_message` with 216;
    OK, Yes, No, Enter, and Esc by `has_active_window` and `close_active_window`;
    frames at 0.05 and 0.1 s of growing and fading. `debug` with 666 twice while
    another waits.
  - Exit over a text, No, the text again; Exit, Yes.
  - A text, `show_victory_screen`, a second one over it, OK, closed.
  - Two boxes, `set_mm_sync_state`, `set_loading_level`.
  - `set_account_name`, `set_account_money`, `set_change_name_cost`, the pen: typed,
    1 s, refused with a text and its sign to the end, typed on, accepted; 6 s without
    an answer; Esc in the field, then Esc; accepted without the silver.
  - The rename of a kit: 2, 3 and 16 letters, Enter; of an item with a name of its
    own, emptied.
  - `set_daily_bonus_data` and `show_daily_reward_window` on days 1, 3 and 7.
  - An invitation: put away, declined, accepted, in a squad already; a level; a rank
    with three goods, its arrows, the shop.
  - Not in it: the rows of the Differences. The replay's prompt is `F-P6`'s.
- `F-P6`: state done, by unit tests alone. Region 1480, 540, 440, 490 for History;
  popups stack up from 1030 in the 290 units left of 1880. Risk: the rows' art has
  unnamed children that the panel finds by size; a match's row shows the clock on
  the wall, whose minute may turn between the two sides. Owed: the comparison,
  once the rows are drawn, as `tests/lobby_notices.rs`:
  - `add_notification`, `show_system_message` `quest_message` with the statuses 2
    and 3, `add_important_message` 6, 2 and 8 with their dialogs closed; the clock
    at 0.6, 5, 5.5, 15 and 15.5 s.
  - Three lines, the cross of the middle one, a press elsewhere; fifteen
    reputation levels at once.
  - A line, then a match as the server tells it: `setup_inventory_data`,
    `fill_victory_screen_spend_money_detailed`, `show_victory_screen`,
    `fill_victory_screen`, a reputation level; 20 s under the results, a press on
    them, closed, 5 and 15 s.
  - History opened over popups that stand and go, a line of each kind, more than
    fit and the wheel; a line while it is open; closed by its button, Esc, a press
    outside; a press on a match's line and on a reputation level's.
  - The replay's button and answers at 2,200,000,000: `none`, another match's,
    `preparing` with 0, 2 and 1, `ready`, Download, Close; each refusal; 31 s
    without an answer; 180 s of `preparing`; Enter while it waits.
  - Not in it: the row of the Differences; an item bought (above).
- `F-P7`: state done, by unit tests alone. Region 360, 175, 1200, 730. Risk: the
  panels change the report they are given and share it with History. Owed: the
  comparison, once the window is drawn, as `tests/lobby_results.rs`, with a small
  dictionary that has the drop card (`shooting_range` has one without it):
  - `setup_inventory_data` with two cards, its costs, `show_victory_screen`, a
    second of the spinner, `show_victory_screen`, `fill_victory_screen` of a won
    battery match: eight players a team, two kits, a bonus of the gear and of the
    day, missions, all four titles, an item dropped. A lost one with no title, no
    kit and nothing dropped. A Team Deathmatch at 0:0.
  - Each mode that ranks (8, 19, 20) with 11 players.
  - The tips of a row of the score, of the gear, the day, the costs and the chance;
    the cards of both items.
  - A row pressed, pressed twice, right-clicked, with the menu's entries.
  - The slot: pressed, its item; pressed, a refusal; with no card, the dialog's no
    and its yes, then the inventory with one card.
  - Closed by its button, by Esc, by another tab; opened again from History, the
    slot with its item.
  - Not in it: the rows of the Differences.
- `F-P8`: state done, by unit tests alone, in the game's order of calls. Owed: the
  comparison, once the window is drawn, as `tests/lobby_missions.rs`, region 1228,
  123, 580, 902:
  - `shop_list.fillSellers`, `setup_level_data`, four `setup_player_progress` (a
    first, a middle and the last rank, one with a refusal),
    `set_quest_active_faction` 1, three missions with one and two tasks; the
    window opened by its button.
  - The clock over two minutes, not within a frame of either: the movie's timer
    starts with its window. `set_quest_reward_multiplier` with the window open.
  - The button to the faction and back, by the button and by the tab; each tab;
    Join, the answer (`set_quest_active_faction`, `clear_quests`, `add_quest`);
    closed and opened on another faction's description.
  - Three missions (the server gives no more) with texts so long that the list
    scrolls, the wheel and the bar, then another tab and back.
  - `set_quest_active_faction` 0: both buttons of the first choice, closed and
    opened, Join.
  - Not in it: `quest_faction_selected` among the calls out, and the two rows of the
    Differences.
- `F-P9`: state done, by unit tests alone. Owed: the comparison, once the window
  is drawn, as `tests/lobby_players.rs`, over the middle, with a small dictionary
  that has the weapons:
  - `ranking_set_players_total_count` with 5,000, `ranking_set_player` at 500, the
    window opened, the count and the own row again, then 100 rows: with and
    without a favourite, one whose weapon the dictionary lacks, a long name.
  - "My place", its 30 rows, the list moved by 3, by 4, back by 14, then to both
    ends by steps of 20 at most, each page answered before the next step.
  - Back to the top, which asks nothing; closed and opened in "my place".
  - The same with 30 players, with 105 and the own place at 100, and with the own
    place in the first hundred.
  - A right click on a row, on the own row, on an empty line and on the own place,
    the first entry pressed for its call.
  - Not in it: the rows of the Differences.
- `F-P10`: open near each edge and with a submenu.
- `F-P11`: the whole picture for a wide and a tall size. Risk: the picture must
  be let go when hidden, it is large.
- `F-P12`: the middle; pick a card, answer with another.
- `F-P13`, `F-P14`: beside an inventory row; needs `setup_inventory_data` and a
  dictionary (`shooting_range` has a small one). Risk: the height of the card
  drives its place, and Shift, Ctrl and Alt change it while it is shown.

Order: `F-C1`, `F-C3`, `F-S1` first, together; then `F-C2`, `F-S2`, `F-D1`;
then `F-C4` to `F-C8`; then the parts. The items and social sides can start
once `F-S1`, `F-S2`, `F-D1` and the controls they use are in.
