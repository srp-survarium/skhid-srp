# 0.21d page routes against the current movies

Companion to the [page design](README.md). The left column names the destination
or decision. The middle column lists names 0.21d already has. **The right column is the
work added since 0.21d**, including stock 0.26g, Skhid and a few internal movie overrides.
A shared name can still need a new implementation. Retired entries have no visible destination.

The comparison uses `flash/021d` at `24878796` in [#4028](https://github.com/srp-survarium/skhid-srp/pull/4028)
and [flash](../../srp-026g/flash) at `cf01b311` under `srp-026g`. Count public instance methods
declared on the four movie roots, including overrides, excluding constructors, accessors,
static methods and fields. These counts describe the source. They do not establish which
calls the executable makes or which services are enabled.

| Root | 0.21d | Shared names | Added | Only in 0.21d | Current |
| --- | ---: | ---: | ---: | ---: | ---: |
| [LobbyMenu](../../srp-026g/flash/lobby_menu/src/LobbyMenu.as) | 123 | 117 | 107 | 6 | 224 |
| [MainMenu](../../srp-026g/flash/main_menu/src/MainMenu.as) | 11 | 11 | 9 | 0 | 20 |
| [LoginMenu](../../srp-026g/flash/login_menu/src/LoginMenu.as) | 2 | 2 | 1 | 0 | 3 |
| [Cursor timeline](../../srp-026g/flash/cursor/src/cursor_fla/MainTimeline.as) | 2 | 1 | 2 | 1 | 3 |
| Total | 138 | 131 | 119 | 7 | 250 |

## Routing before drawing

- The six visible tabs are separate from the subsystem identifiers. Preserve
  `set_sybsystem_enabled` and `set_sybsystem_active` exactly as spelled. In
  `LobbyMenu.initSubsystems`, `SkillTree` opens Character, `Inventory` and `Shop` select
  different modes of one window, `Quests` opens Missions, `Clan` opens Clan, `Rating`
  opens Players, `FriendList` opens Friends and `PlayButton` controls Play. Rooms has its
  own path. Bots opens its creation form with the **With bots** option selected. The faction panel
  opens Factions, which contains missions. Preserve the external Shop and Quests routes when the
  centre tabs change. Keep activation acknowledgements, active mode and availability distinct.
  `InventoryTab.SHOP` is 0 and `INVENTORY` is 1. Never select by visual order alone.
- [PlayerRanking.fillPlayers](../../srp-026g/flash/lobby_menu/src/survarium/controls/PlayerRanking.as)
  uses `ranking_set_data` for multiple kinds of reply. Dispatch before looking at a
  rankings page. A consumed reply must never replace a ranking row. Keep this order
  through relogin, even if the destination window hasn't been created.
- When a new account signs in, refresh account-specific data such as room creation
  defaults and Hide owned. Clear previous searches, pending selections and cached
  inspection details. Reopening a window reads the latest accepted state.

| First handler to recognize the reply | Who gets it |
| --- | --- |
| `GangShop.takePrestige` via `LobbyMenu.ranking_set_data` | Extended faction reputation totals before dispatch to Players |
| `ItemNames.take` | Names on owned and viewed equipment |
| `LocalPlayerProfile.answerTake` or `RerollPreview.take` | Pending equipment operation or preview of possible modifiers |
| `PlayerSkills.take` | The inspected player's skills. Pair once with the following player detail. |
| `RoomsWindow.take` | List, membership, offer, vote and create state |
| `NotificationListScrollContent.replayTake` | History replay availability and progress |
| `MatchMakingSettings.pvbTake` | Consume replies for the old bot queue without opening a selector or changing quick play |
| `LocalPlayerProfile.presetsTake` | Loadout chooser, saved contents and build associations |
| `InventoryList.ownedTake` | Shop's Hide owned preference |
| `FaceChoice.take` | Face choice answer |
| `BottomPanel.matchesTake` | Recognize legacy Matches traffic without restoring that tab |
| Remaining ranking rows | Players |

`fill_victory_screen_player` stamps names, consumes the pending skills, and offers the
detail to inspection before handing it to results. Inspect a player with Players closed,
then open a different result with no skill block. There must be no carryover.
`fill_players_search` delivers to the requesting search component. Room creation also
uses the player-search transport. Preserve its routing separately from ordinary names.

Check nested targets and function fields separately when connecting the original movie,
including `_itemDescriptor.setItemsDictionary`, `shop_list.fillSellers`, `ammoShare`,
`chat.send_function`, `player_profile._relocateFunction`, `try_relocate_item`,
`try_relocate_perk` and `shop_ready`. Keep the externally addressed objects stable during
a tab switch. Trace actual use before removing any compatibility field.

## Changed signatures

Comparing argument types, count and defaults, ignoring parameter names, gives nine
changes in the lobby and one in the menu. Use the current signature at the boundary.

| Method | Adaptation from 0.21d |
| --- | --- |
| `set_autobuy` | Boolean became uint. Accept and ignore. |
| `set_mm_current_time` | String became uint. Format at display time. |
| `set_mm_level` | Map name now comes with a mode string and icon ID. |
| `set_reroll_cost` | Additional optional premium value. Both values are obsolete for free skill reset. |
| `set_squad_player` and `set_squad_player_type` | Additional optional dictionary ID for the squad member's icon. |
| `set_warning_text` | Additional optional time string for maintenance. |
| `try_buy_item` | `BuyOrigin` before seller and optional completion and purchase callbacks after seller. Retain the originating slot. |
| `update_player_items_weight` | Additional movement, spending, sprint, skills, capacity and breakdown fields. Keep absent values distinct from zero. |
| `MainMenu.set_options` | Optional promo flag. Only expose the input when explicitly enabled. |

## LobbyMenu

### [Home](README.md#home)

| Destination or decision | Present in 0.21d | Added since 0.21d |
| --- | --- | --- |
| Name and sign-in, seed the shared balance | `setPlayerInfo` | `set_account_name`, `replacePlayerName` |
| Level and XP on the left, faction badge on the right | `setup_player_progress`, `set_player_level`, `setup_level_data`, `set_active_faction` | — |
| Name field, price and validation | — | `set_change_name_properties`, `set_change_name_cost`, `handle_nickname_validation` |
| Portrait → Face | — | `srp_faces` |
| Portrait → Lobby, scene shown, open and fade | — | `srp_lobby_state`, `srp_lobby_window`, `srp_scene_fade` |
| Under Play, players online and matches | `set_players_online`, `set_games_online` | — |
| Connection and busy indicator | `set_status_message`, `set_ping`, `set_disk_query`, `show_disk_query` | — |
| Warnings, maintenance, admin and offline notices | `set_warning_text` | `set_admin_text`, `set_admin_message`, `srp_offline` |

### [Play and loading](README.md#play-and-loading)

| Destination or decision | Present in 0.21d | Added since 0.21d |
| --- | --- | --- |
| Play state and permission | — | `set_play_button_state`, `set_play_button_enabled` |
| Search when supplied by the mode | `show_match_making`, `set_mm_current_time`, `set_mm_average_time`, `set_mm_place` | `set_mm_search_properties`, `set_mm_search_range` |
| Transition and loading artwork | `set_mm_sync_state`, `set_loading_level`, `switch_mm_to_loading` | `show_loading_screen` |
| Map, mode and progress | `set_mm_level`, `set_mm_status`, `set_mm_percent`, `set_mm_progress` | `set_mm_mode`, `set_mm_description` |
| Team rosters | `set_mm_players`, `add_mm_player`, `remove_mm_player`, `apply_mm_players` | — |

### [Equipment and Shop](README.md#equipment-and-shop)

Keep [the current balance update](../../srp-026g/flash/lobby_menu/src/LobbyMenu.as)
active even when equipment is closed. Route the prediction to the shared list header
and open payment dialogs. Preserve the updates to affordability and clan contribution
limits when removing the call that draws the amount on Home.

| Destination or decision | Present in 0.21d | Added since 0.21d |
| --- | --- | --- |
| One frame, two independent shortcuts | `show_inventory_toggle`, `show_shop_toggle` | — |
| Balance for Inventory, Shop, payment dialogs and clan registration | — | `set_account_money` |
| New marks, owned list and item updates | `updateNewItems` | `setup_inventory_data`, `update_inventory_item`, `on_item_sold` |
| Item definitions and comparison scale | `set_item_props_data`, `set_props_data`, `set_item_props_min_max_values`, `set_items_compatibility` | — |
| Sellers, stock and supported offers only | `setup_shop_items`, `setup_shop_data`, `set_faction_bonus` | `setup_bundle_data` |
| Purchase and destination | `try_buy_item` | — |
| Drop card data shared with results | — | `set_vouchers_data` |
| Kit selector and contents | `setup_player_profiles`, `fill_player_profile_items` | `select_player_profile` |
| Slots, limits, scene drag area | `lock_paperdoll`, `set_profile_slots_restrictions`, `update_profile_slots_count`, `set_player_region` | `enable_second_weapon`, `allow_use_two_double_handed_weapons` |
| Allocation and shortcuts | `set_ammo_bags_count`, `set_quick_slot_size` | — |
| Effects and weight breakdowns | `update_player_items_weight` | `set_kit_modifiers` |

### [Item actions and dialogs](README.md#item-actions-and-dialogs)

| Destination or decision | Present in 0.21d | Added since 0.21d |
| --- | --- | --- |
| Customization and decal editor | — | `set_upgrade_slots_restrictions`, `exit_decal_edit` |
| Upgrade prices and result | — | `setup_item_craft_prices_general`, `set_craft_regular_cost`, `fill_crafted_item` |
| Modifier change and available choices | — | `fill_item_reroll_data`, `fill_item_reroll_options` |

### [Character and skills](README.md#character-and-skills)

| Destination or decision | Present in 0.21d | Added since 0.21d |
| --- | --- | --- |
| Open, character stats and progression | `show_character_toggle`, `fill_char_info`, `set_char_stats`, `apply_char_stats` | — |
| Ranks, tree properties and committed skills | — | `fill_skills_progress`, `fill_skills_properties`, `fill_skills` |
| Legacy perk inputs, no second editable tree | `create_perk_trees`, `create_perk_tree` | — |

### [Missions and factions](README.md#missions-and-factions)

| Destination or decision | Present in 0.21d | Added since 0.21d |
| --- | --- | --- |
| Open from the faction panel, first choice, active faction and rewards | `show_quests_toggle` | `show_choose_faction_message`, `set_quest_active_faction`, `set_quest_reward_multiplier` |
| Mission list in the faction window | `add_quest`, `update_quest`, `remove_quest`, `clear_quests` | — |
| Old selector call, see dialog gap below | `show_quest_selector` | — |

### [Rooms](README.md#rooms)

| Destination or decision | Present in 0.21d | Added since 0.21d |
| --- | --- | --- |
| Gear level for Rooms, window under results and above side panels | — | `set_equipment_level`, `layerRoomsWindow` |

### [Clan and team](README.md#clan-and-team)

| Destination or decision | Present in 0.21d | Added since 0.21d |
| --- | --- | --- |
| Identity, state, roster and progress | — | `set_clan_name`, `set_clan_window_state`, `set_clan_players_list`, `set_clan_progress` |
| Permissions, ranks and daily message | — | `set_clan_manage_permissions`, `set_clan_ranks`, `set_clan_daily_message` |
| Reserve and validate | — | `set_clan_reservation_enabled`, `handle_clan_name_validation`, `handle_clan_abbreviation_validation` |
| Registration and cost | — | `set_clan_creation_enabled`, `set_clan_registration_paid`, `set_clan_players_required`, `set_clan_ready_players`, `set_clan_creation_money_collected`, `set_clan_creation_cost` |
| Team and tournament | — | `fill_clan_team`, `checkbox_tournament_match_clicked`, `show_clan_match_window` |

### [Players and inspection](README.md#players-and-inspection)

| Destination or decision | Present in 0.21d | Added since 0.21d |
| --- | --- | --- |
| Dispatch replies first, then rankings | `ranking_set_data`, `ranking_set_player`, `ranking_set_players_total_count` | — |
| Inspect a player | — | `show_player_info` |

### [Friends, squad, chat and History](README.md#friends-squad-chat-and-history)

| Destination or decision | Present in 0.21d | Added since 0.21d |
| --- | --- | --- |
| Friends, ignore and shared search | `show_friends_toggle`, `set_friends_list`, `set_ignored_list`, `fill_players_search` | — |
| Invites, unlocks and rewards | `add_squad_invite`, `add_important_message`, `remove_important_message` | — |
| Squad, leader and member slots | `set_squad_commander_mode`, `set_squad_player_type`, `set_squad_player`, `remove_squad_player` | — |
| Chat panel and input | `show_chat`, `set_mode`, `start_message`, `finish_typing_message`, `focus_chat`, `set_local_player` | — |
| Tabs and channels | `active_tab_id`, `focus_tab`, `add_tab`, `remove_tab`, `set_channels`, `next_tab`, `previous_tab` | — |
| Chat lines | `add_chat_message`, `clear_channel` | — |
| Notifications, History and reports | `add_report`, `remove_report` | `add_notification`, `showHistory` |

### [Results](README.md#results)

| Destination or decision | Present in 0.21d | Added since 0.21d |
| --- | --- | --- |
| Results, player detail and bonuses | `show_victory_screen`, `fill_victory_screen`, `fill_victory_screen_player` | `fill_victory_screen_match_bonus` |
| Supply spend only | — | `fill_victory_screen_spend_money_detailed`, `fill_victory_screen_spend_money` |
| Drop and card | `set_drop_items_properties` | `fill_victory_screen_drop_item` |

### [Input, drawing and integration](README.md#input-drawing-and-integration)

| Destination or decision | Present in 0.21d | Added since 0.21d |
| --- | --- | --- |
| Localization and subsystem activation | `set_localization_data` | `set_sybsystem_enabled`, `set_sybsystem_active` |
| Busy state, sync and locks | `show_sync`, `close_sync` | `set_ui_element_lock_state`, `show_loading_wheels` |
| Focus, mouse and input | `is_typing`, `get_mouse_over` | `handleInput` |
| Messages, active layer and Esc | `has_active_window`, `close_active_window`, `show_system_message`, `close_system_message` | `has_active_message` |
| Interface visibility and transitions | — | `toggle_interface`, `interface_hidden`, `fade_in`, `fade_out` |
| Display-list overrides, internal to the movie | — | `addChild`, `addChildAt`, `setChildIndex` |

### Retired and compatibility calls

| Destination or decision | Present in 0.21d | Added since 0.21d |
| --- | --- | --- |
| Premium state, store and exchange, empty | `set_premium_state`, `set_premium_store` | `set_premium_exchange_rate` |
| Accept without a calendar or popup. Keep awarded totals in Results | — | `set_daily_bonus_data`, `show_daily_reward_window` |
| Accept without creating a mode selector. Bots and Rooms share the room creation form | — | `allow_match_making_settings` |
| Obsolete prices, chances and paid skill reset, empty | `set_reroll_cost` | `setup_item_craft_prices_premium`, `set_craft_premium_cost`, `setup_item_craft_chances` |
| Paid profile, XP and obsolete name response, ineffective | `set_profile_cost`, `set_add_profile_button_enabled`, `set_add_profile_button_hint`, `update_profile_experience`, `name_change_answer` | — |
| Unused values and legacy list setters, ineffective | `set_autobuy`, `set_achievements`, `switch_mm_to_def` | `set_player_speed`, `set_log_list` |
| Legacy squad, kit, supply and craft inputs, empty | `show_squad`, `fill_player_data`, `set_minimum_ammo` | `fill_craft_data` |
| Unused mode flags, empty | — | `setTDMEnabled`, `setBatteryEnabled` |
| Daily message validation, trace only | — | `handle_daily_message_validation` |
| Tutorial hooks, no tutorial page | — | `show_notes_tutorial_link`, `show_video_tutorial_link`, `set_tutorial_rewards`, `close_slide`, `highlight_element`, `remove_highlight`, `clean_highlight`, `highlight_inventory_items`, `remove_items_filter` |
| Keep Settings and Exit enablement independent of tutorials | — | `enable_element` |
| Debug switch, no player control | — | `set_debug_items` |
| Old allocation and social inputs, remove | `fill_auto_buy_items` (old only), `set_friends_info` (old only) | — |
| Old top bar and Play inputs, replace | `set_fps` (old only), `set_account_info` (old only), `set_status_info` (old only), `lock_play_button` (old only) | — |

## [Other movies](README.md#esc-settings-login-and-cursor)

### MainMenu

| Destination or decision | Present in 0.21d | Added since 0.21d |
| --- | --- | --- |
| Menu, settings and option availability | `show_settings`, `set_options`, `set_labels`, `set_values`, `set_value`, `set_data_provider`, `set_settings` | — |
| Bindings, reassignment and capture | `set_keybindings`, `set_keybind`, `show_reassign_message`, `end_keybind` | `srp_keys` |
| Language, HUD and view settings | — | `srp_language`, `srp_hud_texts`, `srp_weapon_view_texts` |
| Shared checkbox and slider values | — | `srp_check_option`, `srp_slider_option` |
| Sound input and test | — | `srp_mic_test`, `srp_microphone` |
| Conditional promo entry | — | `handle_promo_key_validation` |

### LoginMenu

| Destination or decision | Present in 0.21d | Added since 0.21d |
| --- | --- | --- |
| Login, agreement and status | `show_eula_wnd`, `set_localization_data` | `set_status` |

### Cursor timeline

| Destination or decision | Present in 0.21d | Added since 0.21d |
| --- | --- | --- |
| Cursor frame, motion and scale | `setCursor` | `onMouseMove`, `onStageResize` |
| Old movement handler, replace | `onMouseMoveF` (old only) | — |

## Dialog keys

These are distinct literal `Message.registerMessage` keys in the roots. A registration
can outlive the action that once opened it. Repeated registration of `debug` counts once.

- A user answering `ask_system_message` calls `system_message_clicked(id, answer)` once.
  Acknowledging a live `ok` calls `system_message_ok_clicked(id)`. Dismissal by the game
  must not send either answer. Preserve [Esc semantics](../../srp-026g/docs/notes/esc.md) on invites, locked choices
  and forced messages over results.
- `show_quest_selector` still asks for `quest_selector` but the current lobby root has no
  matching registration. Check for a live caller before restoring any replacement flow.
  Keep ordinary mission details on `quest_message`.
- The old `reroll` was paid skill reset. Today's `upgrade_item` is the item modifier
  choice. Today's `craft` is the item upgrade. Wiring by visible label would cross them.

### LobbyMenu

| Dialog | Present in 0.21d | Added since 0.21d |
| --- | --- | --- |
| Purchasing, moving, selling | `ask`, `askr`, `asks` | — |
| Information and live refusals | `debug`, `ok` | — |
| Notices, confirmation, exit | `anno`, `apply`, `exit` | — |
| External yes or no, waiting, sync | `noclose`, `sync` | `ask_system_message` |
| Missions and faction choice | `quest_message` | `no_faction` |
| Invites, unlock, faction rank, level | `invite`, `message_unlock` | `message_unlock_rank`, `message_unlock_level` |
| Upgrade, modifier change | — | `craft`, `upgrade_item` |
| Item, kit or loadout name and separate account name | — | `rename`, `change_name` |
| Read-only inspection | — | `player_info` |
| Omit the daily popup | — | `daily_reward` |
| Legacy character creation, keep off the page | `char` | — |
| Remove paid account and paid skill reset | `premium` (old only), `reroll` (old only) | — |
| Resolve the old selector gap | `quest_selector` (old only) | — |

### MainMenu

| Dialog | Present in 0.21d | Added since 0.21d |
| --- | --- | --- |
| Menu confirmation, binding conflict, settings change, capture, optional promo | `apply`, `reassign` | `applySettings`, `enterKeyBind`, `promo` |

### LoginMenu

| Dialog | Present in 0.21d | Added since 0.21d |
| --- | --- | --- |
| Exit confirmation and agreement | `ask`, `eula` | — |
