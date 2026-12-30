# Lobby, the items side: the screen's interface and parts

Inventory, shop, item cards, the character panel (kits, loadouts, paper
doll, statistics, ammunition), the workshop, the upgrade and modification
windows, the skills window, the shooting range's sandbox and desk. The
rest of the lobby is in the note of the lobby's frame.

ActionScript paths are under `flash/lobby_menu/src/`, those without a
folder under `flash/lobby_menu/src/survarium/`. Rust paths are under
`client-ui/panels/src/lobby_menu/` unless they start with `common/`
(`client-ui/panels/src/common/`). Line numbers are of commit 45007bd0b0.

Sizes: 39,362 lines of ActionScript in 125 files, 2,004 functions, without
the shared CLIK controls and the parts of `LobbyMenu.as` named below.

The movie's root is the document class `LobbyMenu` (5,517 lines,
`symbols.rs:10339-21618`). `root.x` is its member `x`.

## Calls in

Senders were read in the executable: the function that holds the
reference to the path's string, and the field names it writes. Field
lists are complete for the objects the executable builds. A field the
movie reads and nobody sends is listed at the end of this section.

### The catalogue: sent while the lobby is loaded

| path | arguments | sent by | effect |
| --- | --- | --- | --- |
| `_itemDescriptor.setItemsDictionary` | `[item]`: `dictId`, `name`, `descr`, `icon_row` and `icon_column` (from 1), `category`, `level`, `match_making_level`, `cost`, `weight`, `is_stack`, `is_premium`, `repair_cost_ratio`, `rarity_level`, `item_properties: [{prop_id, prop_value}]`, `modifiers: [{icon, name, props}]`, `camo_available`, `decal_available`, `additional_slots: [slot]`; by the category alone, of weapons `double_handed`, of rounds `clip_size` and `required_bags` (bags a clip takes), of vouchers `voucher_type`, of every other stack `fills_whole_pocket`. An item without a picture (the stock scopes) has row and column 0. Nobody reads `match_making_level` | stock, `fill_items_dictionary_impl` 0x286410 | the item dictionary. The same function calls `root.itemDescriptor.setItemsDictionary`, the HUD's name, on every movie: the lobby has no such member and must refuse it quietly |
| `set_props_data` | `[{prop_id, prop_name, description, postfix, prop_icon, max_value, min_value, comparable, direction, mod_type or modifier_type}]` | stock, `on_render_scenes_ready` 0x220B20 | names, units and limits of the item properties: cards, bonus lines, skills |
| `set_items_compatibility` | `[{first_item_dict_id, second_item_dict_id}]` | stock, `fill_compatibilities_and_restrictions` 0x288730 | which round, sight, muzzle device, grip or camouflage goes with which item |
| `set_profile_slots_restrictions` | `[{slot_id, category_id}]` | the same function | which category each kit slot takes |
| `shop_list.fillSellers` | `[{faction_id, name}]` | stock, `on_render_scenes_ready` | the sellers' tabs; the movie adds one for "no faction" and keeps the first four |
| `setup_level_data` | `[{faction_id, level, name, reputation}]` | stock, `fill_reputation_levels` 0x223460 | a seller's level names |
| `setup_shop_items` | `[{faction_id, level, dictId, cost}]` | stock, `on_price_items_arrived` 0x223190 | the shop's entries |
| `setup_bundle_data` | `[{bundle_id, bundle_name, bundle_descr, cost, currency_type, icon_row, icon_column, bundle_properties: [{prop_id, prop_value}], bundle_items: [{dict_id, amount}]}]` | stock, `on_shop_items_arrived` 0x227F60 | bundles in the shop |
| `setup_item_craft_prices_general` | `[silver by the item's native level]` | stock, near 0x29FAFF | the upgrade's price |
| `fill_skills_properties` | `[{id, branch, branch_points, max_value, name, description_2: [text by rank], icon, column, row, antiskills: [id]}]` | stock, 0x223A70 | the skill trees |
| `set_localization_data` | `{key: text}` | stock, also after a language change | every text; see "Texts" under Controls |

### The account

| path | arguments | sent by | effect |
| --- | --- | --- | --- |
| `setup_inventory_data` | `[row]`: `id`, `dictId`, `faction_id`, `condition_or_stack` (units, or the condition out of 100), `repair_time` and `reroll_time` (left out at 0), `is_attached_to` (host item id or 0; never of a weapon's part), `upgrades: [{id, param}]` (`param` the slot; a weapon's kit record has `kit_own`, `kit_camo`, `kit_muzzle`, `kit_grip`, `kit_second`, `kit_side` too, patch 68), `modifiers: [modifier]`, `rarity_level` (the entry's and the modifications, at most 3; a weapon's parts count too, so the movie reckons it again), and ours: `srp_second_item`, `srp_reticle: {pattern, size, colour, brightness, patterns: [name], sizes, colours: [name]}`, `srp_reticle_offers: [srp_reticle + dictId]` on the first row that can have it | stock, `fill_inventory_contents` 0x288520, each row made by 0x287E30; the `srp_` members by patch 396 | the whole inventory. Goes through the guesses, then the list |
| `update_inventory_item` | the same row, never with the `srp_` members: the item keeps the ones it has | stock, 0x287CC0, by the same 0x287E30; patch 294 sends it in place of the whole inventory after a modification is chosen | one item |
| `fill_player_profile_items` | `{profileId, name, icon, items: [{itemId, slotId, condition_or_stack, enabled}], item_slots, artifact_slots}` | stock, `on_profile_changed` 0x222330. Patch 199 drops this call and makes it again, with the two counts in the object, where the stock code calls `update_profile_slots_count` | the kit shown |
| `update_profile_slots_count` | `(artifact_slots, item_slots)` uint | stock, only when patch 199 could not put the counts in the kit | pockets and containers |
| `setup_player_profiles` | `[{name, level, state, hint_text}]`, `state` 0 complete, 1 incomplete (only then `hint_text`), 2 as the game makes a kit | stock, `fill_profiles` 0x221E80 | the three kit tabs |
| `select_player_profile` | uint 0..2 | stock, `on_profile_changed` | the chosen kit |
| `set_kit_modifiers` | 68 numbers | ours, `weight_ui_026g.c`, just before every weight call | the kit's own modifier floats: cards with Alt held, regeneration, skill ranks |
| `update_player_items_weight` | 2 or 12 numbers: current, maximum, then movement, stamina use, sprint state (0 may, 1 too heavy, 2 heavyweight), skills' speed, bear arms (0 or 1), base limit, skills' limit, Packrat, modifiers 19 and 67 | stock 0x2221E0; the ten extra numbers by `weight_ui_026g.c`, left out while its configuration is not loaded | the statistics row |
| `set_ammo_bags_count` | uint | stock, `on_render_scenes_ready` and `on_profile_changed` | room of the ammunition drawer |
| `set_quick_slot_size` | uint | the same two | units in a pocket |
| `set_account_money` | `{generic_money, premium_money}`; the second is unused | stock 0x223840 | silver |
| `set_account_name` | string | the same function | starts a new account: "Hide owned" is asked again |
| `enable_second_weapon`, `allow_use_two_double_handed_weapons` | bool | stock, `fill_character_data` 0x224420, just before `fill_skills`, and on Reset of the first tree (`reroll_ok_clicked` 0x2A5740, before its answer) | the second weapon's slot and its lock |
| `fill_skills` | `[{id, value}]`, every skill of the trees in their order, 0 for one without ranks | stock, `fill_character_data`, on each `8C`: at the start, and as the answer to Confirm, Reset and a build or loadout chosen, taken or refused | the ranks of the build worn that its own points bought, never a set's; the pockets' rules follow them |
| `fill_skills_progress` | `[{id, points, total_points, name}]`, always five, `id` from 0; `points` is the sum of the ranks just sent | the same, right after | the branch bar and tab names |
| `fill_char_info` | `{points_available, points_unlocked, experience_current, experience_next_level, nickname}` | the same, last | free skill points: `points_available` is `points_unlocked`, the level, less the ranks sent; the rest is the top bar's |
| `setup_player_progress` | `(seller, level, progress, text)`, `text` optional | stock, `on_player_reputations_arrived` 0x225AB0 | unlocks the seller's entries up to `level`, marks the new ones |
| `player_profile._relocateFunction` | set to a function of the game | stock, `on_render_scenes_ready`; the host's `Connection::Relocate` | moves of kit items. In a screen this is an action, not a stored function |

A `modifier` is `{id, state, fix_cost_gold, fix_cost_general,
fix_time_general, icon, name, props: [{prop_id, prop_value}]}`
(`build_modifier_object` 0x229A40), the `id` by our patch
(`item_roll.describe`). `state` is a Boolean: false is a modification, true
a defect, and the three `fix_` members come only with a defect. A
weapon's fitted parts come in the same list: `PartMods` tells them apart
by gun and modification id (`item/WeaponParts.as:137`).

### Answers and windows

| path | arguments | sent by | effect |
| --- | --- | --- | --- |
| `fill_item_reroll_data` | `{reroll_time, regular_cost, premium_cost, modifiers: [modifier]}` | stock, near 0x29F5FB | fills the modification window |
| `fill_item_reroll_options` | `[modifier]` | stock, near 0x29F734 | the offered modifications |
| `fill_crafted_item` | `{result, dict_id, rarity_level}`, `new_modifier: modifier` when it gained one; `result` -2 failed | stock, near 0x29F922 | the upgrade's result |
| `on_item_sold` | uint item id | stock, near 0x229020 | an attached item was sold: the movie answers with `drop_upgrade_item` |
| `exit_decal_edit` | none | stock, `on_decals_baked` 0x2648E0, and `weapon_decals_026g.asm` when an edit is refused | the decal editor ends. The click that accepts a place is on the 3D scene, never in the movie |
| `set_ui_element_lock_state` | `(element, locked, slot)`: 0 paper doll (`slot`, 0xFF for all), 1 shop, 2 inventory, 3 the character's model, 4 skills | stock 0x229400 | a panel waits for the server's answer |
| `set_sybsystem_enabled`, `set_sybsystem_active` | `(name, bool)`; here `"Inventory"`, `"Shop"`, `"SkillTree"` | stock, after 0x22A0FF | allows or opens a window; `Shop` and `Inventory` also switch the list |
| `show_inventory_toggle`, `show_shop_toggle`, `show_character_toggle` | none | stock, `on_keyboard_action` 0x26CB80 | the window keys. Not over a message, nor over a list whose search takes the letter |
| `set_player_region` | four uints, screen pixels | stock 0x21DF00 | where the drop area over the character's model is |
| `set_debug_items` | none | stock, `on_render_scenes_ready`, under a condition that was not established | tiles show item ids |
| `srp_desk_open` | `(gun, scope, muzzle, grip, second sight, side, parts mask, round)`, dict ids, 0 none | ours, `range_desk_menu.rs` | the lobby movie shown over a match as the range desk's catalogue |
| `srp_desk_close` | none | ours, the same | leaves the desk mode |
| `ranking_set_data` | `[{place, nickname, ranking, ranking_diff}]` | stock, `fill_players_rating_page` 0x2271B0 | carries our own answers, next table |
| `get_mouse_over`, `is_typing`, `has_active_window`, `close_active_window` | none; the first three return bool | stock 0x225220 and 0x26CB80, the host's `Query`, the desk | owned by the frame. The items side must answer for: the drop area, the reticle page and the desk's background, which count as "not over the interface"; the search box, which has the keys; the drawer, the loadout list, the icon picker, cards, windows and menus, which Esc closes first |

### Rows of the ranking that are ours

`PlayerRanking.fillPlayers` (`controls/PlayerRanking.as:162-200`) hands a
list to the first taker of its first row's `place`. The text is in
`nickname`.

| `place` | text | taken by | meaning |
| --- | --- | --- | --- |
| 2090000000..2090000099 | `P2;L;<done>;<preset>;<active>;<blocks>;<minutes>`, then rows `<preset>;<saved>;<level>;<build>`, `K;<kit>:<container>:<weapon>,..`, `Q;<kit>:<code>,..`, `S;<build>;<icon>;<skill>.<points>,..`, `T;..`, `P;..`, `U;<item>:<bits>,..` | `LocalPlayerProfile.takePresets` (`:2712`), `SkillBuilds.parseRows` (`:241`) | `P` numbers the trees from 1, `fill_skills_properties` from 0; loadouts, why no match may be entered, perk slots, quick keys, skill builds, armour sets' skill points, which loadouts and kits use an item |
| 2097500000 | `K1;1` or `K1;0` | `LocalPlayerProfile.answerTake` (`:1550`) | the oldest guess is answered; 0: none will be |
| 2097500001 | `S2` or `W2`, 24 hex digits (item, seed, cost), then 0 or 1 | `RerollPreview.take` (`:15`) | an item's next modifications; `W2` also names the item the next result is for |
| 2094000000 / 2094000002 | `N1;<kind>;<page>;<pages>` / `N3;..`, then rows id and name | `ItemNames.take` (`:70`) | the account's names of items / of loadouts |
| 2094000001 | `N2;<page>;<pages>`, rows `kit << 8 \| slot` and name | the same | names in another player's kits, before `fill_victory_screen_player` |
| 2096000000 | `H1;1` ticked, anything else not | `InventoryList.ownedTake` (`:2939`) | the shop's "Hide owned" box |
| 2097600000 | `G1;<count>`, rows `<skill>.<points>,..` | `PlayerSkills.take` (`:15`) | another player's ranks, before `fill_victory_screen_player` |
| 2085000000 | `R1;prepare`, `R1;starting`, `R1;none`, `R1;no;<code>` | `RangeLaunch.take` (`:179`) | the shooting range's start |

### Accepted, with no effect

`set_autobuy`, `set_reroll_cost`, `setup_item_craft_chances`,
`setup_item_craft_prices_premium`, `set_premium_exchange_rate`,
`set_premium_state`, `set_premium_store`, `set_tutorial_rewards`,
`clean_highlight` (every lobby state calls it; nothing is ever
highlighted). A screen parses them and does nothing.

Fields the movie reads that nothing sends: `equipped`, `camo_item`,
`decal_item`, `rerolled_modifier`, `double_handed` and `cost` in an
inventory row; `condition_or_stack` and `modifiers` in an upgrade's
result; `condition_or_stack`, `seller` and `double_handed` in a
shop entry; `enabled` in a skill; `trees`, `perks` and
`experience_delta` in the character's data; `sellers`, `clips_in_bag`,
`quick_slot_item_size` and `upgrades_available` in the dictionary (the
movie fills these itself).

In the old movie, never called:

- `set_item_props_data`, `set_item_props_min_max_values`,
  `set_upgrade_slots_restrictions`, `set_vouchers_data`,
  `set_player_speed`, `set_char_stats`, `apply_char_stats`,
  `set_achievements`, `create_perk_trees`, `create_perk_tree`,
  `set_faction_bonus`, `setup_shop_data`, `set_craft_regular_cost`,
  `set_craft_premium_cost`, `fill_craft_data`, `fill_player_data`,
  `set_minimum_ammo`, `setPlayerInfo`, `lock_paperdoll` (only a test of
  the panels), `srp_desk_refused` (the match HUD shows the refusal).
- Only the tutorial's lobby states, which are not entered any more:
  `highlight_element`, `highlight_inventory_items`,
  `remove_items_filter`, `ammoShare.getAmmoRenderer`,
  `player_profile.paperDoll.getSlotAt`, `player_profile.btnSetAmmo`,
  `player_profile.btnShowAmmo`, `topMenu.inventoryTab` (the host's trace
  still reads the last one's `enabled`).

## Calls out

The host's closed list is `METHODS` and `parse` in
`client-ui/src/game/lobby.rs`. The executable dispatches 112 names (the
table at 0x9C56C8); ours are taken by patches before it. "Item" is an
item id of the account, "dict" a dictionary id.

Every call that names an item goes through `LocalPlayerProfile.itemCall`
(`:262`): an item bought a moment ago has an id the movie made up
(0x70000000 and up), and the call is held until the server's id is known,
or dropped. In the screen that is `holdings/` (part 1), whose `ThingId` tells
such a thing from one the server has named; the game's calls take an `ItemId`,
so no made-up id can leave.

| name | arguments | when |
| --- | --- | --- |
| `skhidMove` (stock `relocate_item`) | list of `{profile, id, dict_id, sourceSlot, targetSlot, count}`, slots 0..22, 100 inventory, 200 shop; returns bool | an item put on, taken off or moved; a set put on; a buy dropped on a slot (id 0, from 200) |
| `apply_profile_items` | the same rows with `count_in_inventory`, at most 241 | the drawer's Refill, the drawer closed with changes, a pocket's count changed, two pockets swapped |
| `ammo_container_showed` | none | the drawer opens. The stock handler outside the tutorial was not established |
| `ammo_count_updated` | value, total | each step of an ammunition slider. As above |
| `buy_ok_clicked` | dict, steps, seller, `false` | the buy dialog's OK, into the inventory |
| `buy_shop_item` | bundle id | the same, for a bundle |
| `sell_ok_clicked` | item, steps | the sell dialog's OK; each item of Sell duplicates |
| `profile_changed` | 0..2 | a kit tab |
| `profile_rename` | kit index, name | the kit tab's Rename |
| `start_item_upgrade`, `exit_item_upgrade` | item | the workshop opens and closes on an owned item |
| `relocate_upgrade_item` | host, item, slot (0..2 decals, 3 camouflage or a weapon's scope, 4 muzzle, 5 grip, 6 second sight, 7..13 parts) | something put into a workshop slot; a camouflage dropped on the character |
| `drop_upgrade_item` | host, item | a slot emptied; the answer to `on_item_sold` |
| `start_decal_edit`, `cancel_decal_edit` | host, decal | a decal's Edit; the editor's Cancel |
| `item_reroll_opened` | item | the modification window opens |
| `reroll_item_modifier` | item, modifier, 0 | the change is paid. `modifier` is `0x80000000 \| id`, or the row when no id is known |
| `modifier_choosed` | item, modifier, choice | an offer chosen; 3 keeps the old one |
| `craft_item` | item, donor, 0, shown | the upgrade; `shown` 1 when the result is on the screen already |
| `apply_skills` | `[{id, value}]`, ranks bought with set points under 1000 + id; at most 255 | the skills window's Confirm, the build's whole set: the skills in the trees' order (not that of their ids), own before set; then the set ranks of trees no set worn gives points to. Empty when all is taken back |
| `reroll_ok_clicked` | branch, 0 | Reset of a branch, no question asked. The server refuses it without own points in the branch |
| `request_players_range` | start, 1 | the requests below |
| `find_players` | `SR1;<weapon>;<item>;<scope>;<muzzle>;<grip>;<second>;<side>;<round>;<parts>` | Go to shooting range |
| `video_tutorial_link_clicked` | none | once a launch, on `R1;prepare` |
| `handle_drag_start`, `handle_drag_end` | dict | a drag from the list starts; it ends on nothing or on the list |
| `subsystem_activated` | `"Inventory"`, `"Shop"`, `"SkillTree"` | the window opened by the player |
| `set_mouse_cursor` | 1 arrow, 10 add, 11 remove here | over a slider's cells, off the list |
| `sound_play` | 0 click, 1 hover, 4 type, 8 backspace, 9 and 10 the drawer, 13 a dialog, 14 an item sent back by a perk slot | |
| `srp_shown_kit` | kit, then slot and item for each | each kit drawn; 0 for an item with no id yet (patch 300) |
| `srp_near_items` | slot, item, .. up to 256 pairs | the list drawn or a tile pointed at, when the text differs from the last |
| `srp_near_modules` | weapon item, then item, slot, .. | the same while the workshop is open on a weapon |
| `srp_rename_item`, `srp_rename_loadout` | item or 1..5, name | a rename accepted (patch 312) |
| `srp_switch_form` | item | the menu's Close visor / Open visor (patch 276) |
| `srp_set_upgrade_value` | host, sight, 0 left or 1 right | the second sight's side (patch 207) |
| `srp_bench_reticles` | gun dict, scope item or 0, second sight item or 0 | the workshop shows a weapon (patch 396, as the next six) |
| `srp_inspect_reticle` | item | the reticle page shows an owned sight |
| `srp_inspect_offer` | dict, pattern, size, colour, brightness | it shows a sight on sale |
| `srp_inspect_brightness` | item, level; or item alone when a drag ends as it began | brightness dragged |
| `srp_set_reticle` | item, pattern, size, colour, brightness | a choice saved |
| `srp_inspect_reset` | none | a double click on the page's background |
| `srp_end_inspection` | none | the page closes |
| `srp_range_preview` | gun, scope, muzzle, grip, second, side, parts mask, item | the sandbox opens or changes in the lobby (patch 418) |
| `srp_range_preview_exit` | none | it closes |
| `srp_desk_preview`, `srp_desk_pick` | the eight numbers of `srp_desk_open` | the build shown at the desk; Take |
| `srp_desk_view` | the model's centre, thousandths of the width | the desk opens |
| `srp_desk_close` | none | the movie closed the desk itself |

`request_players_range` starts of the items side:

| start | meaning |
| --- | --- |
| 2090000000 | the loadouts' list: on a kit from the server, at most every 2 s, every minute before a maintenance, every 2 s until the first answer |
| 2090000010 + n | loadout n, 1..5 |
| 2090000020 + kit x 10 + perk x 2 + state | a perk's slot taken or declined |
| 2090000050 + n | skill build n, 1..5 |
| 2090100000 + n x 1000 + skill | build n is shown by that skill's icon, 0 none |
| 2096000000, +1, +2 | "Hide owned": ask, unticked, ticked |
| 2097500000 | the mark sent after every guessed request |
| 2097500001 | the modifications' states, after `K1;0` |
| 2098000000 + kit x 7529536 + code | a kit's quick keys |
| 2085000000 | the range's poll, once a second, 210 at most |

Dead calls out: `accept_decal_edit` (its button is hidden and its handler
is not connected), `on_skills_tree_selection_changed` (needs the perk
trees that never come), `subsystem_deactivated` (sent, but the executable
has no such name). None of the three needs a typed action.

## Parts

### 1. Account state and guesses (no picture)

Written: `client-ui/src/native/lobby_menu/holdings/`, one owner,
`Holdings::apply(Event) -> Vec<Action>`. A move, buy, sale, upgrade or
modification is shown at once and made again on the server's state until
its mark is answered. Everything below draws from this state.

- `state.rs`: the server's last word, and beside it what waits: the state at
  the last answer, the guesses asked, and what is held back. What is shown is
  made of these anew after every event, and the difference to what was shown
  before is what the views are told (`Change`). Nothing goes by time.
- The rule of the queue, for everything the items' windows ask of the account:
  it goes out in the order it was asked, up to the first that names a thing
  whose purchase is not answered. A guess is followed by its mark, and by the
  panels the game locked inside the call opened again; a request
  (`ask::Request`) by nothing.
- An answer says only that the oldest guess was handled. Whether it was done is
  read from the server's state (`Known::did`), and one that was not comes back
  as `TakenBack`. The reason is in the game's own box, which came before the
  answer.
- Nothing is held for a queue or a room, in the movie neither: the game locks
  the kit then (`set_ui_element_lock_state`), and takes a move without sending
  it, whose mark is answered all the same.
- `rolls.rs`: where the changes of an item's modifications stand
  (`Ready`, `Rolling`, `Offered`), and the server's draw.
- `shown.rs`: a thing with its marks: worn or on what, painted or with which
  scope, the loadouts that use it, its own name. No tile of a thing the account
  has reads "new", and the game has no favourites: "new" is a mark of the
  shop's goods that a seller's rank just unlocked (`GangShop.setPlayerProgress`),
  and belongs with the shop's data in `items-panel`. The tick on goods the
  account has is `inventory().of_kind(dict)`.
- Not here: the drawer's Refill, which names a stack just bought by none
  (`ThingId::known`); what a window shows of a `Request` before its answer (the
  workshop's slots); a kit held back while a perk is switched (`kit-perks`
  gives the kit's message on when it is time).
- A sign-in clears the rolls and asks for them. The server sends only those it
  has not sent on this connection, so a lobby movie started again without a
  sign-in knows an item's roll once its window was opened, and until then an
  upgrade of it waits for the server. The old movie had the same.

- `data/Guesses.as` 663 lines (`data.rs:3-1255`), `data/Relocation.as` 87
  (`data.rs:2041-2178`), `player/LocalPlayerProfile.as:200-325, 514-770,
  1165-1455, 1550-1600` (`player.rs:4480-5063, 6068-6665, 6854-6947`),
  `item/ItemNames.as` 320 (`item.rs:2906-3485`), `item/RerollPreview.as`
  121 (`item.rs:6114-6512`), `controls/PlayerInfo.as` 319 (its statics;
  `controls.rs:31217-31641`).
- In: inventory, one item, kit, silver, `K1`, `S2`/`W2`, `N1`, `N3`.
  Out: every item call, the mark, `srp_shown_kit`.
- Rules that must stay: a server push that comes while guesses wait is
  kept and adopted at the answer; the same kit or inventory again draws
  nothing; a guess unlocks the panel the executable locked.
- Dead: `Relocation.signature`, `PlayerInfo.setVouchers`,
  `registerRelocateItem`, the whole `PlayerInfo` clip (only its statics
  live).

### 2. Items, tables and their numbers (no picture)

Written, but for the numbers. With the frame's `F-D1` ("Shared data" there),
in `client-ui/src/native/lobby_menu/catalogue/`: the dictionary, categories,
properties, pairs, slots, sheets and icon ids. With `items-catalogue`:

- `catalogue/attachment.rs`: an attachment's kind, in its entry's `Kind`. The
  tables name muzzle devices, grips and parts. Of the rest a sight that is an
  item has a picture and a weapon's built-in one has none (all five paired on
  the live data); the movie went by the ids 2101 to 2199.
- `catalogue/filter.rs`: the lists' tabs and filters, and what each lists.
- `catalogue/fit.rs`: the workshop's places (`Place`, by the game's numbers),
  what goes in them, what a part stands in the way of, the second weapon.
- `catalogue/tables.rs`: the tables below as typed statics, written by
  `client-ui/build_items.rs`.
- `inventory/owned.rs`: a row joined with its entry (`Owned`), once;
  `inventory.rs`: all of them (`Inventory`), and what is on a weapon.

Where the lobby knows less than the server, which then refuses: two
attachments a weapon takes but not together (66 pairs of a muzzle device and
a grip, `docs/notes/attachments.md`), the side of a second sight beside
another attachment, and an upgrade of a thing worn while waiting for a match
or with an unanswered change. Places, pairs, looks, decals, donors and the
second weapon are the same rules. No item of the dictionary is a container:
containers are places a kit gets by a bonus (property 9), and hold nothing in
the lobby.

- The dictionary and items: `data/ItemDescriptor.as` 113
  (`data.rs:1768-1927`), `data/PropertiesDescriptor.as` 71
  (`:1929-2039`), `data/ItemData.as` 285 (`:1480-1766`),
  `item/ItemFactory.as` 656 (`item.rs:1558-2904`),
  `controls/InventoryList.as:804-1130` (`controls.rs:9827-10679`),
  `item/WeaponParts.as` 188 (`item.rs:9062-9600`). `InventoryList` and
  `ItemFactory` build an item twice, with the same code: one is enough.
- What fits what: the statics of `upgrade/UpgradeWindow.as:100-300,
  456-1045` (`upgrade.rs:5424-7082`).
- Bonuses and shots: `item/ModificationRolls.as` 373
  (`item.rs:4545-5339`), `item/WeaponDetails.as` 454 (`:6654-8864`),
  `AmmoDetails` 64, `PierceLine` 76, `WeaponMovement` 73, `ArmourSet`
  143, `player/MatchEffects.as` 467 (`player.rs:9944-11237`),
  `KitModifiers` 187 (`:680-1131`), `KitItems` 74, `ArmourProgress` 98.
- Icons: twelve sheets cut into cells by `data/IconContainer.as` 101
  (`data.rs:1257-1478`), column by column (`LobbyMenu.as:4688-4715`).

| sheet | art symbol | cell |
| --- | --- | --- |
| weapons, equipment, consumables, vouchers | `LobbyMenu_WeaponIcons`, `_EquipmentIcons`, `_AmmoIcons`, `_VoucherIcons` | 171 x 83, 8 apart |
| decals, bundles | `LobbyMenu_DecalsIcons`, `_BundleIcons` | 82 x 82, 171 x 92 |
| camo, camo_big, camo_paint | `LobbyMenu_CamoIcons`, `_CamoIconsBig` twice | 72, 140, the middle 140 x 76 of the 140 cell |
| modifiers | `LobbyMenu_ModifierIcons` | 38 x 38 |
| factionItemIcons, factionIconsBig | `LobbyMenu_FactionItemIcons`, `_FactionIconsBig` | 20, 66 |

Tables compiled into the UI: `client-ui/build_data.rs` writes them for the
panels (`client-ui/src/ui/data.rs` hands them out as dynamic rows), and
`client-ui/build_items.rs` as statics of `catalogue/tables.rs`, every cell
read at the build.

| table | made from | typed as | read by |
| --- | --- | --- | --- |
| ShopFilters | `flash/lobby_menu/tables` | `FILTER_BUTTONS` | the filter buttons |
| BonusOrder | `flash/lobby_menu/tables` | `BONUS_ORDER` | the order of bonus lines; a property with no row is an error |
| PairedReload | `flash/lobby_menu/tables` | `PAIRED_RELOADS` | the paired magazine's card |
| ModuleKinds, AttachmentStats | `scripts/weapon-modules/ids.py` | `ATTACHMENTS`, `MODULE_LINES` | slots and cards of attachments |
| ItemCopies | `scripts/content-edit/item_copies.py` | `OTHER_FORMS` | other forms of an item |
| ModificationValues | `scripts/content-edit/modifications.tsv` | | no class of this movie reads it |
| ItemRolls, RollKinds, RollRows | game data | `ITEM_ROLLS`, `ROLL_KINDS`, `MODIFICATIONS` | what an item can roll, a guessed roll |
| PartSlots, PartMods, PartExcludes | game data | `ATTACHMENTS`, `PART_SLOTS`, `WEAPON_PARTS`, `PART_RULES` | a weapon's parts |
| SecondSights | game data | `SECOND_SIGHTS` | second sights and their sides |
| ArmourSets, Sets, SetBonusLines | game data | `SET_PIECES`, `ARMOUR_SETS` | sets |
| BulletPierce, WallTiers, ShotReach, Regeneration | game data | `WEAPON_PIERCING`, `ROUND_PIERCING`, `WALL_TIERS`, `SHOT_REACHES`, `BODY_REGENERATION` | the cards' shot rows, regeneration |

"Game data" tables come from `srp-lobby-tables` over the published
archives (`client-ui/prepare-data.sh`), schemas in
`flash/lobby_menu/movie.json` under `derived`.

### 3. The list window: inventory and shop

Right side: 123 from the top, 112 from the right edge of the 1920 x 1080
layout. Title, five category tabs, filter buttons, sellers' tabs with
"All factions", the grid of tiles, search box, item panel, "Compare
items", "Hide owned" (shop), "Sell duplicates" (inventory).

- `controls/InventoryList.as` 5,087 lines (`controls.rs:8802-19527`) over
  `controls/FiltersWindow.as` 293 (`:6347-6963`); `FilterList` 419
  (`:5488-6345`), `FilterItem` 290 (`:5033-5486`), `OptionFilterControl`
  259 (`:30625-31019`).
- Art: `SrvInventoryReskin`, `SrvInvRenderer`, `CategoryTabButtonIL`,
  `SrvSellerTabIL`, `FilterItemCatRenderer`, `FilterIconScope`,
  `FilterIconMuzzle`, `FilterIconGrip`, `CheckBoxShared`,
  `SrvButtonSkinned`, `TextInputFriendName` (the search box).
- In: inventory, shop, bundles, sellers, `setup_player_progress`, locks,
  `H1`, silver. Out: `skhidMove`, buys, sales, `srp_near_*`,
  `subsystem_activated`, `srp_switch_form`, the "Hide owned" requests.

| piece | ActionScript | Rust in `controls.rs` |
| --- | --- | --- |
| open, close, lock | 348-560, 745-800 | 9126-9424, 9733-9822 |
| whole inventory, one item | 1168-1294, 1384-1510 | 10705-10918, 11106-11348 |
| bundles | 1296-1382, 2274-2306 | 10919-11095, 12942-13019 |
| sellers | 1524-1550 | 11366-11444 |
| names and rename | 1853-1922 | 12152-12339 |
| linked hovers | 1982-2085 | 12447-12625 |
| near items | 2218-2272 | 12793-12941 |
| put on, whole set, buy | 1551-1592, 2334-2486 | 11445-11510, 13056-13356 |
| tabs, sell duplicates, hide owned | 631-699, 2747-3028 | 9531-9661, 13772-14418 |
| search | 3048-4123 | 14469-17015 |
| double click, menus | 4132-4495, 4903-5064 | 17016-17705, 18721-19066 |
| filter and order | 4499-4900 | 17706-18720 |
| desk | 1725-1832 | 11719-12115 |

The one order of the grid: buyable first, then level, super category,
category, dict id, rank, value, price, faction. The searched order is by
score.

Dead: `enableControls`, `ignoreNextAttach`, `getItemRank`,
`registerRelocateItem`, `scrollToCategory`, the list's own `sellAll`
handler, `addFakeItems`, `fillRewardItems`, the weight and total fields,
`mainTabBar` as a picture (always hidden, still the shop/inventory
switch), `OptionFilterControl`'s show button and two unused boxes.

### 4. A tile of the grid

Picture, name in the rank's colour, level, seller, price, count, worn
mark, painted or scope badge, reticle badge, loadout numerals, owned
tick, rename icon, lock line, new-item glow.

- `item/InventoryItem.as` 416 (`item.rs:490-1246`),
  `item/ItemRendererInv.as` 333 (`item.rs:3518-4164`),
  `controls/ItemRendererBase.as` 105, `ItemRendererCore` 62,
  `IconRenderer` 69, `LabelCost` 47, `ListDragSlot` 178
  (`common/controls.rs:342-547`).
- Art: `SrvInvRenderer` with `itemRenderer`, `glow`, `lockedText`;
  `BtnRenameProfile`.
- Dead: `brokenIcon`, `damageIndicator` (items do not wear), `hideContent`,
  `removeGlow`.

### 5. The item panel and the shop's data

The row of buttons under the grid: Upgrade, Modification, Attachments or
Appearance, Sell, or Buy in the shop; the two-button row for stacks.

- `controls/ItemControlPanel.as` 405 (`controls.rs:21399-22337`),
  `controls/ItemCard.as` 356 (`:19529-20033`), `controls/GangShop.as` 741
  (`:7282-8656`), which draws nothing.
- Art: `InventoryItemController` (nine placed buttons).
- Dead: `btnAccept`, `btnCancel`, `btn_show_use`, `rerollTimer`;
  `setupShopDataLevel`, `setFactionBonus`, `forEachItem`, `selectTrader`,
  `callTrader`, `getAciveSeller`, `getItemsBySellers`; seven functions of
  `ItemCard`, among them a test filler. `SrvSelectedItemControl` itself is
  an empty clip that only holds the selected item.

### 6. The item card and comparison

One card, or two side by side: name, seller, level, description or fitting
weapons, eight bars, detail rows, built-in and rolled bonuses, reticle
badges. Colours show better and worse against the other card.

- `controls/ItemInfoRenderer.as` 762 (`controls.rs:22339-24279`),
  `ItemCompare` 606 (`:20035-21397`), `LabelDiffIndicator` 280
  (`:25064-25701`), `DiffIndicator` 266 (`:4448-4852`),
  `item/ItemDetailsView.as` 131, `WeaponDetailCaption` 51,
  `buttons/ModificatorListRenderer.as` 131 (`buttons.rs:3329-3527`),
  `LobbyMenu.as:1322-1721` (`symbols.rs:13304-14300`).
- Art: `InventoryItemHint` (used twice), `SrvModifierLabeledRenderer`.
- Shown by: a grid row after 0.3 s, a kit slot, an ammunition row, a
  workshop slot, an upgrade slot, the modification window's item. It goes
  0.4 s after the pointer leaves, unless it is on the bonus lines, which
  have explanations of their own.
- Held keys change it: Shift more rows, Ctrl no colours, Alt the numbers
  in a match with the kit's skills. The window losing the keyboard clears
  all three.
- Dead: `orangeOverlay`, `criticalModifiersList`, `ItemCompare.setIcon`,
  `getPrimaryData`, `setItemsMaxValues`.
- The results window and the player information window use the same card.

### 7. The character panel: kits and loadouts

Left side, 580 x 902 at (112, 123): the title that names the loadout and
opens the list of five, three kit tabs, then parts 8 to 10.

- `player/LocalPlayerProfile.as:330-490, 1630-2510, 2712-2822`
  (`player.rs:6976-9032, 9437-9747`), `player/ProfileSelector.as` 130
  (`:12284-12533`), `controls/PlayerProfileBase.as` 152
  (`controls.rs:32734-32919`), `LobbyMenu.as:1257-1290`.
- Art: `SrvLocalPlayerProfile`, `SrvProfileSelector` (tab
  `SrvPlayerProfileTab`, 187 wide), `BtnRenameProfile`.
- In: kits, `P2;L` rows, `N3`. Out: `profile_changed`, `profile_rename`,
  `srp_rename_loadout`, loadout requests.
- The list's reasons ("why no match may be entered") also grey the Play
  button and the rooms: this state is shared with the frame and Rooms.
- Dead: `checkbox_autobuy`, `checkbox_autorepair`, `changeIndexByFilter`,
  `ProfileSelector.getProfileData`, `acceptCreateProfie`.

### 8. The paper doll

23 slots by name (`model/src/slots.rs`): seven armour pieces, two weapons
with their rounds, six quick places. Quick places are pockets and
artefact containers, each with a key badge that opens a picker.

- `paperdoll/PaperDollBase.as` 479 (`paperdoll.rs:1223-2177`),
  `ItemPaperDollSlot` 250 (`:729-1221`), `ItemDragSlot` 450 (`:3-727`),
  `QuickKeyPicker` 147, `QuickOrder` 135, `player/LocalPaperDoll.as` 1,134
  (`player.rs:1983-4207`), `PerkSlotMark` 455 (`:11239-12128`),
  `PerkSwitch` 122, `SlotLock` 121, `controls/ItemRendererFull.as` 127,
  `ItemRendererQSlot` 84, `PocketRules` 81, `DragRegion` 91.
- Art: `SrvPDRenderer`, `SrvPDQSlotRenderer` (placed by the panel's own
  art), `PDSliderCell`, `SkillLockSpriteRed`, `SrvDragRegion`.
- Out: `skhidMove`, `apply_profile_items` (a pocket's slider and swap),
  perk and quick-key requests, `relocate_upgrade_item`.
- `PerkSwitch` is already one transition function: an answer that brings
  the kit and the perk's word is drawn at once, never half; 3 s without an
  answer ends the wait.
- Dead: `getSlotByName`, `drawMultilineType`, `selectAvailableSlot`.

### 9. The kit's statistics

Weight, speed and regeneration above the drawer's button, and the
nearest armour set's badge beside the helmet, each with a table of
sources in a tip.

- `player/WeightIndicator.as` 59, `WeightEffects` 86, `WeightTip` 43,
  `WeightTipRenderer` 402 (`player.rs:15088-16229`), `KitStatIndicator`
  95, `KitSetBonus` 108, `SpeedParts` 54, `SpeedExplanation` 50,
  `LimitParts` 67, `StaminaParts` 72, `RegenerationExplanation` 102,
  `RegenerationParts` 51, `BodyRegeneration` 73, `SourceRows` 34;
  `LocalPlayerProfile.as:862-1130` (`player.rs:5199-6003`).
- Art: `WeightFrame`, `SetBonusMark`, `SkillTreeEmblem3..5`, `KillFeedWeapon<n>`.
- In: `set_kit_modifiers`, `update_player_items_weight`, the kit.

### 10. The ammunition drawer

Slides down inside the panel. A row for each round the two weapons take,
with a slider of cells; Refill and Cancel.

- `ammo/AmmoShareLite.as` 1,239 (`ammo.rs:822-2527`), `AmmoShareElement`
  422 (`:118-820`), `AmmoSlider` 438 (`:2529-3324`), `AmmoShareControll`
  389 (`ammo/ammo_share_controll.rs`), `AmmoContainer` 72,
  `controls/ScrollContent.as` 420 (`controls.rs:37243-37974`).
- Art: `SrvPDAmmoContainer`, `SrvAmmoElement`, `ItemRoundCell`,
  `SrvProfileTipRendererStyled`.
- Rounds are free: no price, no storage. The drawer closed with changes
  applies them.
- Dead: `selectNewAmmo`, `getItemsList`, `getShared` (a test reads it),
  `getSlotData`, `clearElements`, `clearData`, the two highlight
  functions, `AmmoSlider.required`, the storage stepper, the cost row.

### 11. The workshop

A column of slots left of the list, whose tabs are locked to what fits.
Armour: up to three decals and a camouflage. A weapon: two pages turned
by arrows, attachments (scope, second sight, muzzle, grip, up to seven
part slots, four rows visible) and appearance (decals, camouflage).

- `upgrade/UpgradeWindow.as` 2,995 (`upgrade.rs:5159-12021`),
  `UpgradeSlot` 620 (`:4217-5157`), `PageArrow` 180, `SightButton` 103,
  `SecondSightPanel` 53, `SightPlace` 50, `PreviewHint` 34,
  `LobbyMenu.as:1982-2034, 2224-2332`.

| piece of `UpgradeWindow.as` | lines | Rust in `upgrade.rs` |
| --- | --- | --- |
| open on an item, its slots | 1057-1380 | 7098-7935 |
| column, scroll, pages, title | 1381-1760 | 7936-9161 |
| which slot takes what | 1761-1935 | 9162-9505 |
| set-up, decal editor, clicks | 1936-2296 | 9506-10475 |
| put, buy into, drop | 2297-2505 | 10476-10847 |
| sandbox and range strip | 2508-2942 | 10848-11801 |
| Confirm and Cancel | 2944-2995 | 11802-11930 |

- Art: `SrvModifiersControlReskin`, `SrvModifierRendererSk`,
  `SrvButtonSkinnedSk`, the four `button_*_bitmap` faces.
- Cancel sends drops first (parts last), then puts (parts first); the
  server takes each in that order.
- Dead: `acceptChangesItem`, `completeRelocate`, `dropElement`,
  `setScaleMode`, `onAcceptDecalPosition` with its hidden button.

### 12. The reticle page

Over the character's place while the grid shows every sight with a mark:
pattern, size, colour, brightness, Buy for one on sale.

- `upgrade/ReticlePanel.as` 495 (`upgrade.rs:1130-2988`), `ReticleChoice`
  200 (`:682-1128`), `ReticlePreview` 175 (`:2990-3429`),
  `InventoryList.as:2487-2604`. Drawn in code, but for `CloseButtonDef`.
- Dead: `ReticleChoice.stepped`, `canStep`.

### 13. The sandbox, the range's launch and the desk

- The sandbox is the workshop for any weapon, owned or not, with nothing
  sent to the account; round, Reset, Go. `range/RangeSandbox.as` 321
  (`range.rs:645-1171`), `SandboxPanel` 71, `RangeStrip` 48, `RoundPicker`
  56. While it is open every item call, buy, sale and move is refused.
- The launch: `range/RangeLaunch.as` 373 lines, already an adapter of
  `model/src/range.rs` (`range/range_launch.rs`, 231 lines).
- The desk: `range/DeskMode.as` 234 (`range.rs:3-571`). It hides every
  other child of the root, dims the match, narrows the list to weapons,
  then to what fits, and puts all back at the end.

### 14. The upgrade window (a donor item)

`messages/MessageCraftItem.as` 687 (`messages.rs:2460-3726`),
`item/PossibleModifiers.as` 228 (`item.rs:5618-6112`),
`controls/SilverPrice.as` 75, `LobbyMenu.as:1788-1827, 2136-2222`. Art:
`SrvMessageCraftItemSkinned`, `SrvBasePDRenderer`. Two slots, the price,
the result with its new modification, Continue. Dead: the chance fields,
`checkBoxPremiumCost`, `labelGoldMoney`, `craftTimer`.

### 15. The modification window

`messages/MessageRerollItem.as` 592 (`messages.rs:6412-7500`),
`ItemCard.as:60-125`. Art: `SrvMessageRerollItemSkinned`,
`SrvModifierLabeledRendererSlectable`, `SrvItemRendererFull`. The item's
modifications as a radio list, the price, then the offers beside "keep".
It cannot be closed while a choice is due. Dead: `lockedHint`,
`buttonReroll`, `buttonCraft`, `checkBoxPremiumCost`.

### 16. Buy, sell, relocate and rename dialogs

`messages/MessageAsk.as` 418 (`messages.rs:657-1638`), `MessageAskSell`
155, `MessageAskRelocate` 43, `MessageRename` 155 (`:6132-6410`),
`LobbyMenu.as:2661-2844` (`symbols.rs:16048-16360`). Art:
`MessageSmallBackground`, `OptionStepperBtn`, `SrvCostLabelShared`,
`CloseButtonDef`, `SrvMessageEnterName`. A stack of a match's supplies
starts at 30. Selling an item a loadout uses asks with a warning line.
"Already owned" asks first, for a buy started in the shop only.

### 17. The skills window

In the list's place. Five branch tabs, five builds with icons, the tree,
a branch bar, free points and armour sets' points, Confirm, Cancel, Reset.

- `char/CharWindow.as` 2,088 (`char.rs:3-4131`), `SkillBuilds` 332
  (`:4404-5000`), `SkillIcon069` 150, `SkillProgressIndicator` 110,
  `PerkTipRenderer` 81, `PlayerSkills` 77, `TreeEmblem` 38, `SkillNames`
  20, `buttons/SkillListRenderer.as` 268 (`buttons.rs:3529-4111`).
- Art: `SrvCharWindow`, `SkillBranchTabCh`, `SrvSkillRendererCh`,
  `SelectedTabGlow`, `PerkIconContainer`, `SkillProgressIcon`,
  `SrvPerkTipRenderer`, `MedicalSkill069*` (16), `TechnicalSkill069*`
  (18), `ArtefactSkill069*` (18), `SkillTreeEmblem3..5`.
- The same window shows another player's ranks, read only
  (`CharWindow.othersWindow`), for the results and player information.
- Dead: 16 functions: names, titles, avatars, statistics, achievements and
  perk trees, and with them the avatar and title lists, `btn_change_name`
  and `btn_change_titul`.

Dead in all parts together: at least 91 functions, 864 lines, counted by
name from the calls above. A name shared with a live function hides a dead
one, so the count is a lower bound.

## Controls

Uses are counted in the 125 files, by field or construction.

| control | uses | what is relied on |
| --- | --- | --- |
| Button | 41 placed, 4 kinds made in code | frames `up`, `over`, `down`, `release`, `out`, `disabled`, with `selected_` prefix; click on release; hover and click sounds; greyed buttons still show tips; label field, some with a second shadow field. `SightButton` and `PageArrow` are drawn from the four button faces or by code |
| Check box | 3 in use | Compare, All factions, Hide owned; the silver box is replaced by a price |
| Tab and radio bar | 11 | one chosen, a new data list keeps the chosen row, tabs disabled one by one (workshop, branches). Widths: 114 categories, 98 sellers, 187 kits, 112 branches. The modification lists are the same control, vertical |
| Grid | 1 | columns 185, rows 135, height 560; how many columns follows from the authored width, which was not read here. A step of the wheel is one row (20 bar units), 500 ms, strong ease-out; steps add up from the target, not from the place reached. The track moves one row and does not page. Letting the thumb go snaps to the nearest row. New data stops the motion at its target. A row half in view keeps its tile |
| List | 1 | the bundle's contents, tiles of the same kind |
| Scroll bar | 2, and the drawer's | thumb sized by the page, never below 10; hidden with nothing to scroll; arrows repeat after 500 ms, then every 200 ms |
| Slider of cells | 2 | ammunition row and pocket. Steps of a clip, or a unit; cells show filled, free, closed, and what the pointer would add or take; blocked cells red, a skill's cell in its colour; Left, Right, Home, End |
| Number stepper | 1 in use | the buy, sell and relocate dialogs: least, most, step; an arrow greys at its end |
| Text input | 2 | search box and rename. Grey hint with a dimmer second part, all text chosen on focus, 16 characters and at least 3 in a rename, Enter accepts on key up, Esc cancels |
| Tool tip | 12 owners, 17 kinds set | 300 ms, one timer and one tip in the lobby, 20 px right and below the pointer, turned over at the edges, none during a drag; an anchored variant with a two-column table |
| Context menu | 4 openings | rows of 24 px, a submenu, closes on a press outside, on Esc, and when its window closes; kept 4 px inside the screen; takes the focus |
| Dialog | 17 openings | one shared stack with the frame: dim, 0.1 s grow, centred, Esc is Cancel or nothing while an answer is due |
| Transient panel | 2, and one of its own kind | loadout list, icon picker: a press outside or Esc closes them, a window opening closes them all. The key picker only knows the press outside: Esc goes past it |
| Drag and drop | 5 slot kinds | starts after 3 px with the left button; the icon follows the pointer, at most 30 px from its middle; targets that take the item light up; the target hears the drop before the source hears the end; a kit item dropped on nothing, or on anything that is no kit slot and refuses it, comes off; a slot in error must not keep the drag |
| Double click, right click | 10 and 16 references | double click wears, buys or fits; right click opens the menu, takes a skill point back, opens the icon picker |
| Timeline animation | 37 frame jumps | tiles and slots (12 labelled states), glow, round cells, progress marks |
| Tween | 6 | drawer 250 ms, grid and workshop column 500 ms, cards and the workshop slot's frame 200 ms, perk mark 130 ms |
| Rich text | 43 marked strings, 8 fields | tags of one style sheet: `green`, `red`, `gold`, `gray`, `beige`, `highlight`, `highlight_big`, `small`, `tutorial_highlight` and others (`LobbyMenu.as:948-1010`); colour and size only |
| Text that fits | 5 calls, 14 automatic sizes | a name shrinks a pixel at a time to 80 % of its size and never below 9, then `FixedText` treats what is still too wide (`controls/FixedText.as`); labels grow to the text; wrapped descriptions push what is below them |
| Texts | 280 lookups | by key with `%1$s` inserts; every part redraws when the dictionary comes again |
| Layout | 5 anchored windows | list and skills top right, character panel top left, workshop bottom left, in a 1920 x 1080 layout scaled by width / 1920 below an aspect of 1.85, else by height / 1080 (`LobbyMenu.as:4735`). Cards follow that scale, in a layer over every window; tips, menus and the dragged icon do too, but never below 1 |
| Shape drawing | 49 fills | panels, badges, ticks, magnifier, reticles; one radial gradient (the desk), one bitmap fill (menus) |

The search box also takes the keyboard without focus: a letter typed over
an open list goes to it, Ctrl+F chooses its text, Ctrl+W and Ctrl+U delete
a word and the line, and the key that opened the window is not typed.

What the scene lacks for these parts today: pointer and keys, focus, text
input, clipping by a mask, a bitmap cut from a sheet, rich text and text
measuring, colour transforms other than one solid colour, size other than
one scale for both axes, child order, actions to the game.

## Typed state that exists

| in `client-ui/model/src` | owns |
| --- | --- |
| `range.rs` (289 lines) | the shooting range's launch: requests, polls, refusals, the results it closes |
| `slots.rs` (95) | the 23 kit slots, their children's names and groups |
| `kit.rs` (250) | the match's kit preview; the kit index 0..2 is the same |
| `rooms.rs`, `rooms/` | Rooms; reads "why no match may be entered" from part 7 |

In `client-ui/src/native/lobby_menu`, without a picture: `skills/`, the
trees and the builds (`state.rs`, `board.rs`); `catalogue/`, the items;
`inventory.rs` with `inventory/owned.rs`, the account's (2. above); and
`holdings/`, what is shown of them before the server answers (1. above).

`client-ui/src/game/lobby.rs` types the calls out: `Move`, `Row` and the
argument kinds of each name. A screen should make these values directly.

Nothing yet owns: the kits' tabs, the loadouts but for their names and what
they use, the workshop, the shop's goods.

## Tests that exist

In `client-ui/tests/movies.rs`, over the published movie
(`SKHID_PATCHES`), with made-up rows:

| test | what it can give a script |
| --- | --- |
| `mounted_movies`, its lobby branch (`:2626`) | the start: dictionary, icons, texts, lock, empty inventory before the first frame |
| `lobby_icons` (`:350`) | cells of three sheets, compared with the sheet's pixels |
| `weight_warning` (`:396`), `weight_tooltip` (`:441`) | weight numbers and colours, one timer for all tips |
| `ammunition` (`:492`) | compatibility pairs, rounds, four kits through the drawer. Reads members by name: rewrite for a screen |
| `lobby_skill_picker` (`:629`) | three skills, the icon picker |
| `skill_rows` (`:682`) | arrays with named members as the game makes them; `skhidMove` through the host and its answer |
| `shooting_range` (`:4580`) | the longest one: dictionary, pairs, inventory, slots, kit, menu, sandbox, launch, polls, results |

`client-ui/src/game/lobby.rs` tests every call out's shape.
`client-ui/tests/support/compare.rs` runs one script on the panels and on
a screen in work and compares answers, calls out and pixels, in a region
if given.

No test covers: guesses, buying and selling, the workshop, the craft and
modification windows, search, filters, cards, loadouts, perk slots, the
desk. The movie's own scripts for these run outside this workspace's
tests, against the ActionScript: `lobby-prediction`, `item-search`,
`quick-slots`, `sell-duplicates`, `range-sandbox`, `reticle-steppers`,
`set-skill-points` and `set-bonuses` under `srp-026g/scripts`. Their
cases are worth carrying over. They are built with the movie's classes,
so none runs on a screen as it is.

## Work packages

Shared controls are named `button`, `tabs`, `grid`, `scrollbar`, `slider`,
`stepper`, `input`, `tip`, `menu`, `dialog`, `transient`, `drag`,
`richtext`, `layout`; they are not in these packages. Regions are in the
1920 x 1080 layout. "AS" is what to read, "Rust" an estimate of what to
write, tests included.

| id | covers | AS | Rust | depends on |
| --- | --- | ---: | ---: | --- |
| items-wire | done with `F-S1` (`catalogue`, `inventory`, `shop`, `kits`, `workshop`, `skills` and `player_info` of `native/lobby_menu/`) | | | the frame's message enum |
| items-catalogue | done, with `F-D1`: the dictionary, properties, categories, sheets and icon ids; fit rules, filters, kinds of attachments, typed tables, an item from an inventory row; its comparison is owed, below | | | `F-D1` |
| items-account | done: server state, guesses, marks, held calls, names, roll states (`holdings/`); its comparison is owed, below | | | items-catalogue |
| items-numbers | bonuses, shots, sets, match effects as rows of text and verdicts | 2,300 | 1,500 | items-catalogue |
| items-tile | the tile and its badges | 1,300 | 800 | items-catalogue, button |
| items-list | window, tabs, filters, sellers, order, grid data, boxes, sell duplicates, near items | 2,900 | 1,400 | items-tile, items-account, tabs, grid |
| items-search | query, scores, words, the box and its tip | 1,100 | 900 | items-list, input, tip |
| items-panel | shop data, item panel, menus, put on, whole set, bundles | 2,300 | 1,100 | items-list, menu |
| items-card | card, comparison, delays, held keys, placing | 2,900 | 1,400 | items-numbers, richtext, tip |
| items-dialogs | buy, sell, relocate, rename, already owned | 1,300 | 700 | items-account, dialog, stepper, input |
| kit-panel | title, loadout list, kit tabs, reasons | 1,500 | 900 | items-account, tabs, transient, menu |
| kit-doll | slots, quick places, keys, drops, the drop area | 2,900 | 1,500 | items-tile, items-dialogs, drag, slider |
| kit-perks | perk marks, red locks, the switch | 1,100 | 600 | kit-doll |
| kit-stats | weight, speed, regeneration, set badge, their tables | 1,700 | 1,000 | items-numbers, tip |
| kit-ammo | the drawer | 3,000 | 1,300 | items-card, slider, scrollbar |
| shop-state | workshop state: slots, put, buy into, drop, what blocks what, side, Confirm, Cancel | 1,700 | 1,200 | items-account |
| shop-view | workshop column, pages, scroll, slots, decal editor | 2,300 | 1,300 | shop-state, items-card, drag, scrollbar |
| shop-reticle | the reticle page | 1,000 | 800 | shop-view, items-panel |
| shop-range | sandbox, range strip, launch box, desk | 1,900 | 1,000 | shop-view, items-search |
| shop-upgrade | the donor window, possible modifications | 1,300 | 800 | items-card, dialog, drag |
| shop-reroll | the modification window | 900 | 600 | shop-upgrade |
| skills-state | done: builds, ranks, own and set points, take back, conflicts, Confirm's list (`skills/state.rs`); its comparison is owed, below | | | items-wire |
| skills-view | the window, tree, picker, bar, tips; another player's | 1,900 | 1,100 | skills-state, tabs, transient, tip |
| items-join | opening and closing windows against each other, linked hovers, Esc and pointer answers; the panels deleted | 1,100 | 600 | all |

Order: the four without a picture first (`items-wire`, `items-catalogue`,
`items-account`, `items-numbers`), then `items-tile`, `items-list`,
`items-card`; from there the kit, shop and skills groups can go side by
side, `items-join` last.

How each is compared with the panels, and what could go wrong:

- **items-wire**: feed the rows of `shooting_range` and `skill_rows`.
  Traps: arrays that carry named members (skill progress), numbers that
  arrive as floats, optional tails (12 or 2 weight numbers), elements 1
  and 2 (shop, inventory) in the lock call, a list of the ranking that is
  an ordinary ranking page.
- **items-catalogue**: written, with a test of each kind of owned item from
  its row, each refusal, each fit rule both ways and each filter. Owed: the
  comparison, over the whole live dictionary, its pairs and a live account's
  inventory (`F-D1` owes the first two their parsing):
  1. every row of the inventory joins; its rank, bonuses and card values are
     the panels' `ItemData.rank`, `modifiers` and `properties`;
  2. for every weapon and piece: `places` against the slots the panels'
     `UpgradeWindow.setData` shows, `fits` against `fits` and
     `camouflageGoesOn` for each attachment and camouflage, `hosts` against
     `weaponsFor`;
  3. for every entry: the tabs and the filter that list it against
     `ItemFactory.filterGroup` and `UpgradeWindow.filterCategory`;
  4. for every weapon with a row in PartExcludes: `obstacle` against
     `inTheWay`, each place with and without the other thing;
  5. a weapon with a scope, a camouflage and two sights of one kind, one with
     only a second sight on the right, and one with all its parts:
     `Inventory::fitted` against `kitUpgrades`, sides included.

  Traps: a weapon's movement (property 105) is no value of the entry but
  `Kind::Weapon`'s own, shown as a bonus with icon 11; a dict id with another
  form keeps the item id; a part is a modification, so it is in no `modifiers`
  and its item is not told to be on anything; a second sight's side comes with
  the kit's record also when the sight is that record's own item; the sets'
  table numbers the skill trees from 1, `BranchId` and the calls from 0.
- **items-account**: written, with a test of each request, guess, answer,
  refusal and mark (`holdings/tests.rs`, many of them the old movie's own from
  `scripts/lobby-prediction`). Owed: the comparison of the calls out, word for
  word, on one script over the account of those tests:
  1. the helmet off, the server's kit, `K1;1`; the pistol on, the kit without
     it, `K1;1`;
  2. two moves, then the two kits and two answers;
  3. a pistol bought; the inventory with it before `K1;1`; a clip of rounds
     bought, and refused; the worn helmet sold and a clip before its answer;
  4. a helmet bought and put on: the move, its mark and `srp_shown_kit` with 0
     in the slot, then with the id; the workshop opened and closed on it by the
     old id;
  5. a rifle bought and refused, sold and switched to its other form meanwhile:
     neither call goes out;
  6. a modification changed (`S2` row, 0x82f2c5b2), the second offer taken, `W2`
     rows and native answers, two `K1;1`; then an upgrade;
  7. `K1;0` in the middle of a purchase with a call held on it;
  8. two renames, the first refused; a loadout's.

  Kept out, by the differences in the engine plan: a second request while the
  first is held, a stack just bought and moved, an upgrade that cannot be drawn.
  Traps: `srp_shown_kit` goes out when the kit shown changes, not at each push;
  a push between a request and its mark draws nothing; the words of the
  modification window name no item, the `W2` row before them does.
- **items-numbers**: compare every row's text for all weapons and rounds
  of the dictionary. Traps: rounding, float noise, a property without an
  order, best-roll colours.
- **items-tile**, **items-list**: `setup_inventory_data`,
  `setup_shop_items`, tabs, filters, wheel; region of the grid. Traps:
  the half-visible row, the order of equal items, the new-item glow that
  starts only when fully in view, the shop's entry hidden behind an owned
  one.
- **items-search**: a table of words and expected ids from the panels in
  every language. Traps: keys that act as window keys, characters typed
  before the box has the focus.
- **items-panel**: right click on each kind of item; compare the menu's
  rows and the call each sends. Traps: the menu's item is not the selected
  row; a kit's item in the shop.
- **items-card**: hover each kind with Shift, Ctrl and Alt; region left of
  the list. Traps: 0.3 s and 0.4 s, two cards sharing a header height,
  cards near the bottom edge.
- **items-dialogs**: whole screen. Traps: 30 at the start, silver that
  changes under an open dialog, a sale of a loadout's item.
- **kit-panel**: `P2;L` lists, kit calls; region 112, 123, 580 x 120 and
  the open list. Traps: greyed until the reasons are known (10 s at most),
  a choice shown before its answer.
- **kit-doll**, **kit-perks**: kits with holes between pockets, 0 to 6
  places, both perk states; drags from the list. Region 112, 123, 580 x
  902. Traps: an occupied pocket stays where it is; one pocket a type;
  covered slots; answers that come in two parts.
- **kit-stats**: weight calls with 2 and 12 numbers; the row and its tips.
- **kit-ammo**: the script of `ammunition`; the drawer half open and open.
  Traps: rows made only when the drawer is seen; two weapons with one
  round; swaps without opening the drawer.
- **shop-state**, **shop-view**: an armour piece, a weapon with four and
  with eight slots, blocked parts, Cancel; region left of the list. Traps:
  a weapon's scope is slot 3 and its camouflage slot 2; a slot kept while
  its buy waits; a refused put comes back with the inventory.
- **shop-reticle**: choices, a drag of brightness, a sight on sale. Traps:
  an answer during a drag; the list's old rows and scroll come back.
- **shop-range**: the script of `shooting_range`; then `srp_desk_open`
  with 0 and with a build. Traps: nothing may be sent to the account;
  everything hidden must come back; 140 ms before a hovered gun is asked.
- **shop-upgrade**, **shop-reroll**: with and without a known roll state,
  refused, repeated. Traps: an answer after Continue belongs to the
  earlier upgrade; the window that must not close.
- **skills-state**: written, with a test of each state, transition and
  refusal (`skills/tests.rs`, on the trees players have). Owed: the
  comparison with the panels' calls out. Its script, on the account of
  those tests (level 32, 22 points spent, a set for each of three trees)
  with the first and the second build in the list:
  1. the technical tree: left click 411, 413, then 414, which 413 locks;
  2. right click 404 twice: the second is refused, for 411 and 413 hang on
     it;
  3. the survival tree: right click 324, a point of the set's back;
  4. Confirm: one `apply_skills`, its rows in this order: 201 x 3, 204 x 3,
     208 x 5, 209 x 4, 1302 x 2, 1324 x 2, 342 x 1, 1501 x 3, 502 x 5,
     512 x 1, 1513 x 1, 1534 x 1, 1401 x 3, 1404 x 1, 411 x 1, 413 x 1;
  5. `fill_skills`, `fill_skills_progress`, `fill_char_info` with those
     ranks, then the list with the new `T` row;
  6. left click 412, Cancel, Confirm: nothing goes out;
  7. the second build's button: `request_players_range(2090000052, 1)`,
     its answer (`8C`, then the list `7;2`), then a left click on 201 and
     Confirm: 101 x 2, 102 x 3, 104 x 1, 201 x 1.
- **skills-view**: a tree, five builds, set points; clicks and right
  clicks. The window reads `Skills::board`, `buttons`, `refusal`, `names`
  and sends `event::Input`. Traps: a skill's red lock is `Lock::Excluded`,
  `Refusal::holds`, or the pointer over the skill it excludes; every way of
  closing the window is `Cancel`; the bar's marks are the rows' points
  (`CharWindow.indicatorPoints`), not five apart.
- **items-join**: open and close every pair of windows, Esc at each step,
  each `Query`. Traps: the list's shop mode after the workshop closes; the
  model takes the mouse only where no part is.
