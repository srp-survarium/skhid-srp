# The lobby in 0.21's look: design

Status: the design below was approved by the owner on 2026-12-14 with the decisions of H (approach
(b), the main screen first). The work follows section F; what is done is in section I.

## The goal and the rules (the owner's words)

- "same buttons, same style, not look-a-like": 0.21d's own UI elements (its buttons, frames, panels,
  tabs, lists, fonts, their shapes and timelines as they are), not redrawn or recoloured imitations,
  and not 0.26's components dressed up.
- "fully or not at all": every window, and every srp UI decision redone in 0.21's style (the rooms
  window too; golden items' star back). 0.26's functionality and all of srp's features underneath.
- "we need to do it properly", "this is a complex task which we need to design for first".
- "we might need that UI code, then we need to see which features it has, then which features we
  want to add to it": hence the inventories (A, B, C) below.

## Why the attempt of 2026-12-13 failed

It swapped 0.21d's bitmaps into 0.26's movie by character id (brass and silver buttons, the fire
Play button, metal panes), re-cut and recoloured them into 0.26's layouts and 0.26's vector glass
frames, and was judged from FFDec and Ruffle pictures only. The result mixed both styles: 0.21's
textures inside 0.26's shapes, sizes, text styles and layouts. The owner, after one look in game:
"it looks very bad". What makes a window look like 0.21 is not its bitmaps alone but the whole
symbol: its vector frame, its layout (where every child sits), its text fields (font, size,
colour, filters), its scale-9 grids and its timeline (the button states and their animation).
This design therefore moves whole symbols, never single bitmaps.

## In short

- **0.26g's lobby code is 0.21d's code, grown**, on the same Scaleform CLIK, stage and fonts. Of
  0.21d's 139 game classes, 99 are still in 0.26g; 0.26g added about 118 more. What makes the two
  look different is mostly the library (0.26 re-skinned its windows as new `Srv*Reskin` symbols),
  some code-drawn looks, and the layouts inside the window symbols.
- **0.21d's code can't be the base.** Under our exe its movie would load but show no inventory,
  an empty paper doll, no name or money, no skills, a dead Play button and no squad list (B1).
  Bringing it up to the exe's interface means re-porting ~38k lines of stock 0.26g onto it before
  any of srp's ~29k lines of lobby features, then taking 0.21d's gold, premium and repair out
  again. Only ~5-6k lines of 0.21d's code would survive.
- **0.21d's symbols can carry our code.** Each window pairs up by the game class both versions'
  symbols extend (86 classes), the children our code expects differ little where the class is
  shared (0-17 names), and the equipment screen's 23 slot names are identical. A 0.21 window with
  everything it draws is 100-250 characters.
- **Recommended: (b)** our code (stock 0.26g + srp) stays; window by window, 0.21d's own symbol
  and everything it draws is moved into our movie whole and bound to our class, and the windows
  0.21 never had are built from 0.21's own parts. Each step is judged by the owner in game; one
  release ships the whole lobby.
- **Decompiling 0.21d works**: through our pipeline its lobby rebuilt after three small fixes (the
  same kinds as 0.26's) and draws pixel-identical in Ruffle; its main_menu, login, icons and cursor
  compile as exported; its HUD needs the two fixes 0.26's HUD needed.
- **First window to show:** the main screen (top bar with "В бой", tabs, bottom bar). Effort:
  about 9-12 weeks of work plus the owner's test rounds.

## A. What 0.21d's lobby code does

From its decompiled ActionScript, checked class by class against stock 0.26g ("same" = the same
behaviour or at most a few lines; "changed"; "gone" = 0.26g dropped or emptied it).

| window | feature | how 0.21d does it | classes | root methods / ExternalInterface | in 0.26g |
| --- | --- | --- | --- | --- | --- |
| root | window manager | `LobbyMenu.init()` creates every window (`new SrvX()`); the top menu's tab opens one `UIWindow` at a time (`MainScene.activeWindow`); Esc closes text focus, then message, popup, window | LobbyMenu, MainScene, UIWindow, TopMenu | `has_active_window`, `close_active_window`, `is_typing`, `get_mouse_over` | changed (0.26: SubsystemManager; `UIWindow`'s `btn_close` renamed `btnClose`) |
| root | layout | designed at 1920x1080, scale = width/1920 (height/1080 above 1.85), CLIK Layout per window; inventory and doll centred below 1.4 | LobbyMenu | | same idea |
| root | texts, icons, cursor, sounds | `LocalizationData`; 11 icon sheets cut into IconContainers (items 171x83); cursor and click sounds via the exe | LocalizationData, IconContainer | `set_localization_data`; EI `set_mouse_cursor`, `sound_play` | same (0.26 adds camo, decal, bundle, voucher sheets) |
| root | right-click menu, tooltips | `SrvContextMenu.show([...])` on a ContextPattern fill; CLIK tooltips with Vostok's renderers | SrvContextMenu, Srv*TipRenderer | | changed |
| root | drop on the 3D model | an invisible DragRegion over the character: dropping an item equips it | DragRegion | `set_player_region` | changed |
| root | sync overlay | modal spinner | SyncClip | `show_sync`, `close_sync` | same |
| top menu | tabs | Character, Inventory (with a Shop sub-tab), Missions, Map (off), Clan (off), Ranking | TopMenu, WindowTabToggleButton | `show_*_toggle` | changed (0.26: Shop its own tab) |
| top menu | locks, new-items badge | Inventory locked during search; count of items newly unlocked by reputation | TopMenu, StatusPanel, GangShop | `lock_paperdoll`, `lock_play_button` | changed / same idea |
| top bar | Play | centre PlayButton ("В бой"; Ready for a squad member) | StatusPanel, PlayButton | `set_squad_commander_mode`; EI `play_button_clicked` | changed (0.26: play selector, match settings) |
| top bar | game search | takes the centre while queued: place N of M, times, Leave | LobbyGameSearch | `show_match_making`, `set_mm_*`; EI `leave_queue` | changed |
| top bar | player block | nickname, level, XP bar, faction icon and name | panel_info_38, TopPanelPlayerProgress | `fill_char_info`, `set_player_level`, `set_active_faction` | changed |
| top bar | money, premium | silver and gold, "+gold" to the store; premium button and store | ButtonAddMoney, ButtonPremium, MessagePremium | `set_premium_state`, `set_premium_store`; EI `go_to_store`, `accept_premium` | changed (srp removed both) |
| top bar | counters, warning, announcement | players and games online, clock, download queue; maintenance text; announcement (its instance is missing from the symbol: dead) | StatusPanel, LabelMaintence | `set_players_online`, `set_games_online`, `set_warning_text`, `set_status_message` | changed |
| top bar | settings, exit | TopButton1 opens main_menu's settings; TopButton2 confirms and quits | StatusPanel | EI `show_settings`, `power_off_button_click` | same |
| top bar | profiles dropdown | profiles as separate characters with their own XP, "create character" for a price; coded, hidden | ProfilesList, MessageCreateChar | `setup_player_profiles`, `set_profile_cost`; EI `profile_changed`, `buy_new_profile_clicked` | changed (0.26: kit presets) |
| bottom bar | friends, chat tabs, invites | friends count with invite badge; a tab per chat window (blinks, closable); a button per squad invite; support/reports/settings block hidden | BottomPanel, ButtonFriends, ButtonChatTabBottom | `add_tab`, `remove_tab`, `add_squad_invite`, `add_important_message` | changed / same idea |
| **equipment** | composite | inventory (right), paper doll (left) and item card (centre) open together; the inventory resizes by its corners, snapping to tiles | InventoryList < FiltersWindow < UIWindow, PlayerProfile, ItemCard | | changed (0.26: fixed size) |
| equipment | shop and inventory | one window with Shop/Inventory sub-tabs; categories All, Equipment, Weapons, Ammo, Items, Upgrades (off); icon sub-filters, sort tabs, "all traders"; trader tabs (non-faction + up to 4 factions) | InventoryList, FiltersWindow, FilterList, SellerItemRenderer | `shop_list.fillSellers` (member path); EI `trader_changed` | changed |
| equipment | item tiles | 185x133: icon, name, price, trader, condition/stack, lock with level, new glow, equipped, modifier rank | InventoryItemRenderer, TileListSmoothR | `inventory_list.setupInventoryData` (member path) | changed (0.26: root `setup_inventory_data`, ItemRenderer* family) |
| equipment | actions | double-click buys or sells; right-click Buy/Sell; drag to a slot or onto the model | InventoryList, GangShop | `try_buy_item`; EI `buy_ok_clicked`, `sell_ok_clicked` | changed |
| paper doll | slots | 23: 7 worn (head, mask, body, back, legs, arms, feet), 2 weapons with 2 ammo slots each, 6 quick slots, 4 extra ammo; ids identical to 0.26g's | PaperDoll, PaperDollSlot* | `set_profile_slots_restrictions`, `update_profile_slots_count`, `fill_player_profile_items` | changed (same slot ids) |
| paper doll | drag and drop | compatible slots light up; a drop builds a relocate array for the exe's callback | PaperDollSlot, PaperDoll | `set_items_compatibility`; `player_profile._relocateFunction` (set by the exe) | changed |
| paper doll | weight, armour/isolation/speed | weight bar; the other indicators exist but are hidden (labels hard-coded in Russian) | PlayerProfile, LabeledDiffIndicatorValues | `update_player_items_weight`, `fill_player_data` | changed / gone |
| paper doll | ammo panel | "Show ammo" slides out: per-weapon rows with sliders, ammo type, bags, minimum, cost, refill, autobuy | AmmoShareLite, AmmoSlider, ItemsSelector | `set_ammo_bags_count`, `set_minimum_ammo`, `set_quick_slot_size`, `set_autobuy`; EI `apply_profile_items` | changed |
| item card | card and compare | name, description, icon, modifiers as icons with their deltas; 8 property bars of the selected item against the hovered one; buy/sell; consumable count stepper; repair and upgrade buttons without handlers | ItemCard, ItemCompare, LabeledDiffIndicator, ItemCountControl | `set_item_props_data`, `set_item_props_min_max_values` | changed (0.26: upgrade, reroll, craft live) |
| shop | data and unlocks | GangShop (never shown) holds per-faction items by level and reputation thresholds; an item is buyable at its faction level | GangShop | `setup_shop_data`, `setup_shop_items`, `setup_level_data`, `setup_player_progress`, `set_faction_bonus` | changed |
| shop | buy and sell | `try_buy_item` -> MessageAsk (count, price, currency) -> `buy_ok_clicked`; sell at half price; silver in practice | LobbyMenu, MessageAsk, MessageAskSell | EI `buy_ok_clicked`, `sell_ok_clicked` | changed |
| character | window | name, characteristics (current -> preview), achievements strip, perk tree, points earned/available, confirm/cancel/reroll | CharWindow | `fill_char_info`, `set_char_stats`, `apply_char_stats`, `set_achievements` | changed (0.26: skills) |
| character | **perk tree** | one branch per tree (rotated, columns 150 px apart); each branch a chain of slots, a slot one perk or an either/or pair; points spent in order with +; preview, confirm, cancel; reroll (respec) for a price | PerkBranch, BranchSlot*, BranchPerk*, CharButton, PerkIcon, PerkTipRenderer | `create_perk_trees`; EI `unlock_perks`, `on_skills_tree_selection_changed`, `reroll_ok_clicked` | gone (0.26: skills; the perk path left as dead stubs) |
| character | titles, avatars, rename | placeholders, unreachable | EnterName, TitulNameRender | EI `try_change_name` | gone |
| quests | window | reputation list (4 factions: level, progress, bonus) and quest list (tasks, rewards, time limit, Replace) | QuestWindow, ReputationRenderer, QuestItemRenderer | `add_quest`, `update_quest`, `remove_quest`, `show_quest_selector`; EI `accept_change_quest` | changed (replace gone) |
| quests | tracker | side panel of active quests | QuestList | | changed |
| chat | channel windows | each tab its own movable, resizable window; nick links: friend, ignore, message, invite | LobbyChat, LobbyChatTab | `set_channels`, `add_chat_message`, ...; `chat.send_function` (set by the exe) | changed (modestly) |
| friends | window | Friends/Ignored tabs, online filter, search, requests with accept/decline | FriendsMenu, FriendListRender | `set_friends_list`, `set_ignored_list`, `fill_players_search`; EI `add_friend`, `find_players`, ... | changed |
| squad | panel | members (leader, ready), invite, member menu | SquadList | `set_squad_player`, ...; EI `invite_to_squad`, `leave_squad`, ... | changed (0.26 adds a weapon arg) |
| ranking | window | Top-100 / My place, pages on demand | PlayerRanking, RankingItemRenderer | `ranking_set_*`; EI `request_players_range` | same |
| results | window | victory/defeat, team scores, 4 best-player titles, statistics (exp, money, reputation, rating), a player's rank and weapons; drop track with unlock thresholds, found items; premium ad | VictoryScreen, PlayerListz, MCFoundItem | `show_victory_screen`, `fill_victory_screen*`, `set_drop_items_properties` | changed (0.26: drop cards, bonus, spend rows) |
| loading | screen | full-stage level picture (6 levels x day/evening/rain), name, status, progress | LobbyGameLoad | `set_loading_level`, `set_mm_level`, ... | changed (0.26: 8 levels, mode icon) |
| messages | registry | `Message.showMessage(id, ...)` over a modal BackBlack: ask (buy), askr, asks, premium, reroll, anno, apply, exit, char, ok, noclose, quest_selector, sync, quest_message, invite, message_unlock | Message* (17 classes) | `show_system_message`; EI `msgbox_ok_clicked` | changed |
| debug | tools | Logger, FontDebugControl, ~600 lines of `test_*` sample data, the in-match GameChat compiled in | | | partly same |

**0.21d's exe interface in one paragraph.** 121 root methods (global, top menu, status bar,
profiles, paper doll, item data, shop, character and perks, quests, ranking, chat, social, squad,
matchmaking and loading, results), 46 ExternalInterface names, member paths
(`_itemDescriptor.setItemsDictionary`, `shop_list.fillSellers`, `setPlayerInfo`,
`inventory_list.setupInventoryData`) and Function members the exe sets
(`player_profile._relocateFunction`, `chat.send_function`, `try_relocate_item`,
`try_relocate_perk`, `shop_ready`). The data shapes match 0.26g closely for the paper doll's
slots and compatibility, item properties, shop levels, quests, ranking, chat tabs and friends;
they differ most for the item dictionary (0.26 adds icon rows and columns, rarity, premium,
camo/decal fields, upgrades, repair, vouchers, additional slots), profiles (characters vs
presets), the results screen, perks vs skills, and squads.

**0.21d's visual kit** (321 bound symbols; 108 names also in 0.26g, mostly framework skins and
icon sheets; same name does not mean same art):

- dialogs are assembled in code from exported parts: `McMeesageBackground_01`, `SvButton1`
  (primary), `SvButton2` (secondary), `CoinsIcon2`, `ContextPattern`, `OptionStepperBtn`,
  `ButtonCloseWindow2`, a Calibri 18 field: the ready kit for new windows;
- buttons: `SvButton1..4`, `SvButtonWide`, `SvButtonBuySell`, `SvButtonHint`, `SvrToggleButtonBig`,
  `EqButton(Big)`, `PlayButton`, `TopButton1/2`, `ButtonCloseWindow2`, `ButtonHideWindowSv`,
  `ButtonFilter*`, `ArrowButton`, `CharButton`...;
- tabs and bars: `SrvTopMenuBar` with `WindowTabToggleButton`, `SrvInventoryTabButton`,
  `SrvCategoryTab`, `UniTabButton(Small)`, `SellerItemRenderer`, `ButtonChatTabBottom`,
  `ButtonBarPages`, `SrvCheckboxBar`;
- lists, renderers, scrollbars (`SrvScrollBar`, `s_ScrollBar_*`), steppers (`OptionStepperSrv*`),
  checkboxes (`CheckBoxSkinned`, `SrvFiltersCheckbox`), inputs (`TextInputSkinned*`), labels
  (`FixedText*`), tooltips, indicators (`TopPanelPlayerProgress`, `LabeledDiffIndicator*`),
  paper doll and perk parts (`PaperDollSlot*`, `BranchPerk*`);
- **the big window frames are unbound sprites inside each window symbol** (the inventory's, the
  character window's, the quests'...): they cannot be created by name today, so the build has to
  be able to bind a 0.21 sprite by its character id, not only by linkage name.

Present in 0.21d's code but off or dead: the profiles dropdown, Map and Clan tabs, the Upgrades
filter, repair and upgrade-slot buttons, autorepair, the armour/isolation/speed readouts, the
faction-set indicator, titles and renames, the bottom-right button block, ping and FPS, the
announcement line. 0.21d lacks clans, craft, upgrades, item reroll, skills (it has the perk
tree), daily rewards, tutorials, the notification log, match settings and modes, camo and
decals, vouchers and bundles, another player's info window, renames, kit presets.

## B. What our lobby does today

### B1. Stock 0.26g's lobby, with C against 0.21d

"l." = lines of stock 0.26g ActionScript; "diff a/b" = lines changed / 0.21d's lines of the same
class.

| window | feature (stock 0.26g) | main classes | in 0.21d | to add on 0.21's code |
| --- | --- | --- | --- | --- |
| shell | top menu: Character (skills), Inventory, Shop, Clan, Map (off), Ranking, Missions, quest button; tabs lockable by the exe | TopMenu 283 | different: 6 tabs, no Shop tab, no locking | ~130 |
| shell | subsystems: the exe enables windows by name, windows answer `subsystem_activated` | SubsystemManager, UIWindow | missing | ~185 |
| shell | Esc order, UI locks with a spinner while the server answers, fades | root, LoadingIndicator, FadeBackground | same idea, fewer cases / missing | ~220 + symbols |
| shell | texts, cursor, scaling, icon sheets (adds camo, decal, bundle, voucher sheets; icons by row and column) | LocalizationData, IconContainer | same (5 fewer sheets) | ~40 + sheets |
| top bar | player block (nickname, level, XP, clan, rename), money and exchange, premium, faction panel with daily reward, server info, warning and admin labels, settings/exit/knowledge base, tutorial links, new-items mark | StatusPanel 891 | different (name via `setPlayerInfo`, no clan, rename, exchange, admin box, daily reward) | ~400 + symbol parts |
| Play | Play button states (Play / Leave / Ready / Not ready) | StatusPanel, ButtonClickPlay | different (`lock_play_button`) | ~30 |
| Play | match settings drop-down under Play (PvP, PvE, clan match, training) | MatchMakingSettings 223 | missing | ~320 + symbol |
| Play | search panel (times, place, per-level columns of the search range) | LobbyGameSearch 325 | different (144 l., text only) | port whole |
| Play | loading screen (26 pictures, mode name and icon, description, teams) | LobbyGameLoad 169 | different (18 pictures, no mode) | ~60 + bitmaps |
| social | bottom bar (friends, notification log, chat tabs) | BottomPanel 205 | different (invites there) | ~130 |
| social | chat (tabs, private, player menu incl. clan invite and comment) | LobbyChat 910, LobbyChatTab 670, Chat 499 | same base | ~400 |
| social | friends (lists, requests, search) | FriendsMenu 728, FriendListRender 396, PlayerSearchComponent 350 | different (diff 578/498) | port whole (~1.5k) |
| social | squad panel (members, ready, weapon icon) | SquadList 363 | different | port whole (~500) |
| social | invite list (squad, clan, match) | SquadInviteList | different (bottom bar) | ~210 |
| social | notifications (toasts and log; a result toast opens the results) | NotificationList 392 + 8 renderers | missing | ~1.3k + 7 symbols |
| social | ranking | PlayerRanking 334 | same (diff 14/326) | none |
| social | another player's kits, read-only | MessagePlayerInfo | missing | ~200 + symbol |
| **kits** | kit tabs over the doll, premium slot, rename | ProfileSelector 127, MessageRename 142 | different concept (0.21: characters with their own XP in a top-bar list) | ~430 + tab symbols; 0.21's list dropped |
| **equipment** | worn slots, two weapons with ammo, quick slots, drag and drop | LocalPaperDoll 719, PaperDollBase 301, ItemPaperDollSlot 273, ItemDragSlot 324 | **same layout: the same 23 slot instance names**; 0.21's slots hold full records, 0.26's references into the inventory | port 0.26's classes (~1.8k) onto 0.21's slot symbols |
| equipment | ammo sharing panel (clip sliders, bags, autobuy, weight, cost) | AmmoShareLite 1269, AmmoShareElement 520, AmmoSlider 450 | same family, near-full diffs | port whole (~2.8k) |
| equipment | weight bar | LocalPlayerProfile | different (also armour/isolation/speed, which the 0.26 exe no longer sends) | weight only |
| equipment | item card (Buy, Sell, Fix, Use, Upgrade, Reroll, Craft) | ItemCard 520, ItemControlPanel 441 | different (Buy, Sell, empty Fix) | port whole (~960) |
| equipment | hover card and compare with the equipped piece | ItemInfoRenderer 317, ItemCompare 377 | different (compare inside the card) | ~600 |
| equipment | item data: modifiers, rarity, upgrades | ItemFactory 653, ItemData 253 | different (inline, no rarity) | ~900, every item window needs it |
| equipment | camo and decal window | UpgradeWindow 677, UpgradeSlot 590 | missing | ~1.27k + symbol |
| inventory | tile list, Shop/Inventory tabs, categories, sort, sell all, states | InventoryList 2529, ItemRenderer* ~520 | different (1181 l.; diff 2574/1181) | port whole (~3.7k) |
| inventory | filters (adds camo, decal, voucher), context menu | FiltersWindow, FilterList, ContextList | different (0.21's floats and resizes) | ~400 |
| shop | inventory in shop mode, seller tabs, faction ranks, prices, bundles, vouchers | GangShop 788 (data), InventoryList | different (0.21: GangShop its own list) | ~790 + ~220 |
| shop | buy/sell dialogs | MessageAsk 446, MessageAskSell | same family | ~580 |
| workshop | craft, item reroll, repair | MessageCraftItem 554, MessageRerollItem 448, MessageRepair 312 | missing | ~1.5k + symbols |
| **character** | **skills**: 5 branch tabs, a grid of skills with ranks, left-click adds and right-click removes, a row every 5 points, antiskills lock each other, Confirm / Cancel, reset | CharWindow 1197 (~700 live), SkillListRenderer 240, SkillProgressIndicator 102 | different concept: 0.21's perk tree | port ~1.1k + tab symbols; 0.21's perk tree dropped |
| character | level-up message | MessagePlayerRank | missing | ~180 |
| missions | factions, quests, rewards, faction join, tracker, rank-up with unlocked items | QuestWindow 776, MessageFactionRank 120 | different (diff 685/405) | port whole (~1.6k) |
| clan | clan window (create, members, ranks, rights, daily message), clan team and tournament | ClanWindow, CreateClanWindow 472, ManageClanWindow 561, TournamentWindow 523 | missing (tab off) | ~2.0k + symbols |
| results | score components with hints, elo, kit play time, team lists with actions, drop card, money spent, premium offer | VictoryScreen 1352, PlayerList 368 | different (602 l.) | port whole (~1.9k) |
| premium, daily, tutorial, rename | premium buy/post-match/discount, daily reward chain, tutorial slides and highlights, nickname change | MessagePremium*, MessageDailyReward, TextSlide..., MessageEnterName | partly / missing | removed by srp (premium, tutorial); ~0.5k for the rest |
| messages | registry with a new base hierarchy; the exe's keys `ask_system_message`, `ok`, `apply`, `invite`, `sync`... | Message 337, MessageBase/InfoBase/AcceptBase | different (`showMessage` signature; `ask_system_message` not registered) | port whole, every caller changes |

What a 0.21d movie would show under the 0.26g exe (the method-by-method reading): no inventory
(the exe feeds `root.setup_inventory_data`, which 0.21d lacks), an empty paper doll (0.21 expects
full item records), wrong icons and handedness (0.26's item dictionary fields), no nickname or
money (`setPlayerInfo` is never called), an empty character window (the exe never sends perk
trees), a dead Play button, no squad list and no maintenance warning (AS3 throws on the extra
arguments of `set_squad_player`, `set_squad_player_type`, `set_mm_level`, `set_warning_text`,
`set_reroll_cost`), wrong results numbers, junk invites for notification types 6-8, and the exe
waiting forever on an `ask_system_message` box 0.21 never shows.

Sizes: stock 0.26g's lobby is 216 classes, 43.8k lines, plus a 5,753-line root (934 of it test
functions). 118 of its classes (17.0k lines) do not exist in 0.21d. **If 0.21d's code were the
base, about 5-6k lines of it would survive with small edits (chat, ranking, filters, sync,
layout, the message base, the top and bottom bar shells); about 38k lines of stock 0.26g would
be ported whole or rewritten onto it before the first srp feature.**

### B2. srp's equipment and item features (lobby_menu), with C

Size = ActionScript and TSV lines the PR merges added/removed. "own" = classes srp wrote;
"0.26-only" = stock classes 0.21d does not have.

| Feature (what the player sees) | Origin | Size | Tied to (0.26 classes / symbols) | In 0.21d | To carry onto 0.21's code |
| --- | --- | --- | --- | --- | --- |
| Buy on owned (modified) items in the right-click menu | #215 (rev24) | ~5 | `InventoryList.showContextMenu` | different: 0.21's menu is only Sell or Buy (`InventoryList.onMouseItemClick`) | trivial once a 0.26-style menu exists |
| Craft window: Buy/Sell from its slots, Continue to Upgrade | #216 (rev24), #327, #329 | 126 | `MessageCraftItem` (0.26-only) | missing (no craft) | with the craft window |
| Optics entry in a weapon's menu (now Attachments) | #217 (rev24), #2307 | 19 | `InventoryList`, `UpgradeWindow` | missing | with Attachments |
| Player gear: right-click in Rankings opens that player's kits | #232 (rev24) | 209 | `show_player_info`, `MessagePlayerInfo` (0.26-only) | missing | with the info window |
| **Alt card**: hold Alt over a card to see its stats as in a match (kit armour, skills, attachments), "orig -> cur" green/red; medicines, grenades, traps, isolation, rounds | #1033 and 13 more (#689 ... #3578, 11-02..12-11) | +1127/-156; own MatchEffects 471, KitModifiers 187, PlayerModifier 92 | `LabelDiffIndicator`, `ItemCompare`, `ItemInfoRenderer` (0.26-only hover card), WeaponDetails; root `set_kit_modifiers` (srp exe) | missing (0.21's compare is only against the equipped weapon) | own ~750 as is, ~250 glue into ItemCard/ItemCompare/LabelDiffIndicator |
| **Weapon card details**: Shift rows (draw, zoom, kicks, spread, sway, falloff, chamber/reload), Pierces per round, best round per stat, ammo cards, "shot heard / clearly heard up to", values past the scale | #727 and 9 more (#424 ... #3984, #4006; 10-29..12-14) | ~+1200/-300; own WeaponDetails 445, ItemDetailsView 133, PierceLine 76, AmmoDetails 63, ...; build tables BulletPierce, WallTiers, ShotReach | `ItemInfoRenderer`, `ItemCompare`, `LabelDiffIndicator`, `DiffIndicator`; symbols `SrvModifierLabeledRenderer`, `InventoryItemHint` | different: ItemCard + ItemCompare/PropsGrid bars of base properties only | own ~840 as is, ~250 glue |
| **Bonus lines on cards**: best roll in gold, roll range, built-ins in gold, one order, hover explanations, armour by zone | #291 and 12 more (10-22..12-10) | +790/-265 AS, +134/-67 TSV; own ModificationRolls 374, BonusOrder.tsv | `ItemInfoRenderer`, `ModificatorListRenderer` (0.26-only), `ItemCompare`, `LobbyMenu` | different: ItemCard's modifier list, tile `modifierRank` | as is, ~200 glue |
| New rolled kinds (14) and their icons | #2867 and 12 more (11-29..12-09) | +56/-26 AS, +33 TSV, 12 PNG | build paints cells into the atlas `LobbyMenu_ModifierIcons` | missing kinds; 0.21d has an atlas of that name | redraw cells into the kept atlas; ~0 AS |
| Possible modifiers panel beside the modification and upgrade windows | #3088, #3159, #3185, #3432 | +556/-123; own PossibleModifiers 228 | `MessageRerollItem`, `MessageCraftItem` (0.26-only) | missing | needs those windows; ~270 as is |
| **Modification (reroll) window** srp rules (keep old, no wait, choices up to three) | #268, #292, #309, #326, #328, #334, #1375, #3173 | +152/-44 | `MessageRerollItem` (0.26-only, 448 lines) | missing (0.21's `MessageAskReroll` is the perk respec) | carry the stock window, then ~150 |
| **Upgrade (craft) window** srp rules (buy from slots, failed craft keeps, golden donor, compare, loadout badges) | #216, #294, #295, #298, #327, #329, #356 | +503/-89 | `MessageCraftItem` (554), `InventoryList`, `ItemRendererBase/Full`, `LocalPaperDoll` | missing | carry the stock window, then ~450 |
| Golden and premium items (golden = plain's upgrades + silver bonus; premium armour retired to plain; premium copies violet; bundles gone; Keeper set in preset 2) | #263, #290, #293, #1520, #3176, #3440 | +339/-100 | `ItemFactory` (0.26-only), ItemCopies table, `ItemRendererFull/Inv`, `GangShop` | missing | ~250 into an ItemFactory equivalent |
| Silver only: gold, exchange, Get Gold, repair, premium prices gone | #1523 (shared) | +646/-4473; own SilverPrice 75 | `LobbyMenu`, `InventoryList`, `ItemCard`; MessageRepair/MessageMoneyExchange deleted | different: two currencies, gold respec, Fix/repair | ~300 of removals on 0.21's side |
| **Shop**: owned mark, Hide owned (remembered), ask before buying an owned item, right-click Buy, buy by dropping on a slot, consumables at 30, kit item menu with Sell, filters from one table, reputations after prices | #324, #332, #739 ... #2767 (10-23..11-27) | +660/-425 AS, +31 TSV; own BuyOrigin, ShopFilters.tsv | `InventoryList` +347, `ItemCard`, `ItemRendererInv`, `FiltersWindow`, `GangShop`; symbols `CheckBoxShared*` | partly: shop is an InventoryList tab + GangShop sellers; FiltersWindow/FilterList same lineage | ~400 glue |
| Sell duplicates button where Fix was; the stock Fix button out of the movie | #1816, #1823, #3155, #3814 | +269/-66 | `InventoryList`, `MessageApply`; `SrvButtonSkinned`; placements.tsv | missing (0.21 has Fix, repair, autorepair) | ~220, button in Fix's place |
| **Item search** box under the grid (fuzzy, levels, kind/faction/bonus words, 12 languages, R/Enter/Esc) | #283, #1370, #1382, #2398, #3092 | +1708/-212 | hooks `InventoryList.ApplyInventoryFilter` (same signature in 0.21d); `TextInputFriendName` | missing | move ~1.1k into its own class, ~200 glue |
| **Kit presets / loadouts**: 5 loadouts of 3 kits, list in Character with build icons, I..V badges, sell warning, Play greyed with reasons, preset offer when joining a room | #314, #338 (shared with rooms) | +1655/-120; own ReasonsTip 245 | `LocalPlayerProfile` +1156, `ItemRendererInv`, `MessageAskSell`, `StatusPanel`; srp channel: ranking rows via `request_players_range` | different: ProfilesList (priced character profiles) | ~900 of preset logic into its own class, ~300 UI on ProfilesList |
| Own names for weapons, armour and loadouts | #3342, #3412 | +758/-120; own ItemNames 320 | `InventoryList`, `LocalPlayerProfile`, `MessageRename` (0.26-only); exe `srp_rename_*` | missing (only the character name) | as is, ~250 for dialog and menu |
| Kit boxes Regen / Speed / Weight with breakdown tips; Autobuy gone | #727, #789, #947-949, #1118, #1128, #1605, #1621, #3156 | ~+1650/-320, plus 87 silhouette bitmap classes; own WeightTipRenderer 377 and ~600 more | srp symbol WeightFrame; `LocalPlayerProfile`, `AmmoShare*` | different: PlayerProfile has weight/speed/armor/isolation bars and autobuy/autorepair boxes | tips as is, ~150 onto PlayerProfile's indicators |
| Armour sets: set line, bonus mark, masks, Equip whole set | #3305, #3376, #3409, #3431 | +664/-254; own ArmourSet 118, KitSetBonus 90 | `InventoryList` menu, `ItemInfoRenderer`, `PlayerProfileBase` | missing | ~210 as is, ~200 glue |
| **Quick places and keys**: six places incl. the oxygen tank, key labels, picker per kit and preset, tap/hold | #2569 and 7 more (11-23..12-09) | +776/-186; own QuickKeyPicker 147, QuickOrder 135 | `PaperDollBase` +237, `ItemDragSlot`, `LocalPaperDoll`; exe patches 199/212/256 | different: PaperDoll quick slots with pocket units; no keys, no tank | ~280 as is, ~350 glue |
| Pocket rules on the doll (one type per pocket, RGD-5 = 2 units, trap/smoke 1.5, full stays full) | #277, #304, #1276, #1601, #2493, #2500 | +583/-219 | `LocalPaperDoll`, `ItemCompare`, `AmmoSlider`, `DragManager` | same mechanism in another class (`PaperDollSlot.initPockets`) | ~250 into PaperDollSlot |
| Skill slots switched by a click (container/pocket, Deep Pockets: pocket or second weapon) | #2440, #2476 | net ~+800; own PerkSlotMark 455, PerkSwitch 122, SlotLock 121 | `LocalPaperDoll`, `LocalPlayerProfile` | missing | ~700 as is, ~300 glue |
| **Medical tree** (15 skills, combos, either/or) | #1177 and 7 more | +600/-164; 18 icon classes, own SkillIcon069 | `CharWindow`, `SkillListRenderer`, `SkillProgressIndicator`; exe `fill_skills*` | different: 0.21's CharWindow perk branches, no tabs or points | icons and effects as is; the tree needs the skills window re-hosted |
| **Technical tree** (18 skills) | #2380, #2480 | +484/-67; 18 icon classes | as Medical; exe patch 180 | missing | as Medical |
| **Knowledge of the Forest** (14 artefact skills incl. Courier, Coil) | #1392, #2330, #3967 | +230/-25; 14 icon classes | `CharWindow`; placements.tsv fixes a tab icon | missing (no artefacts in 0.21d) | as Medical |
| **Skills window UI**: right click takes a point back, builds per loadout (5 tabs, icon picker), branch tabs, another player's skills read-only | #2735, #3328, #3339, #3433 | +1287/-80; own SkillBuilds 281, PlayerSkills 77 | `CharWindow` +620, `ISkillRenderer`, `SkillListRenderer`; symbol `SkillBranchTabCh` | different: CharWindow with Set/Cancel and gold respec | SkillBuilds as is, ~400 glue once a skills window exists |
| **Weapon attachments**: scope, muzzle, grip slots, filters, Appearance, stats in Alt, unowned fitting attachments as shop tiles | #217, #299, #312, #2307, #2362, #3277 | +1056/-124 AS, +191 TSV | `UpgradeWindow` +434 (0.26-only), `InventoryList`, `ItemInfoRenderer`; `SrvModifierRendererSk` | missing | carry the stock UpgradeWindow (677), then ~900 |
| **Camouflage and decals** on weapons (pages, workbench, preview, 0.69 paints) | #273, #302, #893, #895, #1004, #2766, #3322/#3344/#3350, #3404 | +835/-118; own PageArrow 164 | `UpgradeWindow` +491; exe patches 48/68 | missing | with UpgradeWindow, ~650 |
| Second sights (side optic, Y) | #2662 | +655/-45; own SideButton 211 | `UpgradeWindow` +350; exe `srp_set_upgrade_value` | missing | with UpgradeWindow ~600 |
| Keeper visor Close/Open in the helmet's menu | #3069 | +55/-3 | `InventoryList`; exe `srp_switch_form` | missing | ~60 plus a menu |
| Info window about another player (pockets by their skills, read-only skills) | #232, #3278, #3339, #3179 | +422/-52 | `MessagePlayerInfo` (0.26-only), `PaperDollBase`, `SrvBasePaperDoll` | missing | carry the stock window, then ~350 |
| **Lobby prediction**: buy/sell/equip/reroll/craft/kit change shown at the click, undone on refusal; only what changed is redrawn | #1080, #2831, #3186, #3225, #3235, #3242, #3311, #3329, #3400 | +2462/-404; own Guesses 663, RerollPreview 121 | `LocalPlayerProfile` +733, `InventoryList`, `LobbyMenu`, `PaperDollBase`, `IconContainer` | missing (0.21 draws only on the server's push) | own ~870 as is, ~800 rewritten: the most entangled |
| 3D character at once (the movie tells the exe the kit shown and items near) | #3323, #3331, #3332, #3334 | +108/-4 | `InventoryList`, `LocalPlayerProfile`, `UpgradeWindow`; exe `srp_shown_kit`, `srp_near_*` | missing | ~110 |
| Item tables of ported equipment, made at build | #750, #806, #3097 | +140/-424 | `ItemFactory`; movie.json data tables | n/a | the pipeline works with any tree |

Totals (equipment domain): about 170 PRs, +24.1k/-5.1k lines; srp's own equipment classes today
~7.4k lines in ~60 files plus 12 tables made at build; the stock classes srp edited grew by ~8.4k
(`InventoryList` 2529 -> 4654, `LocalPlayerProfile` 559 -> 2813, `UpgradeWindow` 677 -> 1963,
`CharWindow` 1197 -> 1830, `LocalPaperDoll` 719 -> 1134, `ItemInfoRenderer` 317 -> 689). About 46 %
of the added lines are srp's own classes, which work over the exe's item data and move as they
are; 29 % sit in stock classes 0.21d does not have; 24 % in classes 0.21d has by name (mostly
`InventoryList`; 0.21's `CharWindow` is another window, the perk tree).

### B3. srp's other lobby features (rooms, Play, results, modes, chat, pickers...), with C

"Now" = lines in origin/main today; "churn" = lines the PRs added/removed.

| Feature (what the player sees) | Origin | Size | Tied to (0.26 classes / symbols) | In 0.21d | To carry onto 0.21's code |
| --- | --- | --- | --- | --- | --- |
| **Rooms window, list**: Rooms tab in the top menu (yellow in a room or queue), rooms with map and weather, level, humans + bots + free places, PIN/BOT tags, member panel, join with PIN, queue for a full room, My/All tabs | rev24 SrpRooms (#203 server; #209, #211, #212, #219, #229, #233, #234, 10-19/20), port #238, #250; #300, #793, #1493, #1780, #2374, #3957, #3974 | rev24 2,782; now RoomsWindow 1583, RoomsList 586, RoomsLook 720, RoomsText 95, RoomsWire 163, constants 180 | own package `survarium/rooms`, drawn by its own code; 0.26 symbols used: `SrvButtonSkinned`, `SrvButtonSkinnedRed`, `SquareVloseBtnChIL`, `check_checked/unchecked`; hooks in `TopMenu` (the Map tab's slot), `BottomPanel`, `PlayerRanking.fillPlayers` (the wire: ranking rows over `request_players_range`), `LobbyMenu` | missing (0.21 matches through a queue); the transport exists | package as is (~4.5k); `RoomsLook` reskinned onto 0.21 parts (~150); hooks re-done (~220) |
| **Room view**: map vote cards (2, then 4 #2683, then 8 #3830), the FFA room's cards (#3442), level rooms with "With bots"/"PvP" rows (#3835, #3862, #3963), wider previews (#3179), countdown, teams, private owner arranges/kicks/starts (#527), "(owner)" (#2061), switch room with reason (#257), Join match, Leave (#841, #793) | 10-21..12-14 | RoomsRoom 641; churn +739/-305 | as above; map pictures via `RoomsLook` | missing | comes with the rooms |
| **Create window** (private rooms): PIN, map x weather pool (512 tiles), mode ticks with FFA twists, With bots, team size, saved per account, one request | #229, #422, #569, #694, #1347, #1837, #2066, #2263, #2272, #2374, #2836 | RoomsCreate 662; churn +658/-505 | `RoomsLook`; rooms.tsv shared with `MatchMakingSettings` | missing | comes with the rooms |
| **Play, queue and room lifecycle**: Play goes into a room; red "Leave room / Leave queue"; greyed with a reasons tip; other bracket's room offered; loadout offer for a full room; members stay or leave after a match; a restarted game learns its room; results stay; match pop-up over the room | #254, #255, #276, #321, #314 (rooms side), #852, #876, #982, #1480, #2756, #2855 | churn +401/-122 (+~340 of #314); `StatusPanel` 188 | `StatusPanel` (Play tinted), `LocalPlayerProfile`, `ReasonsTip`, `NotificationList`, `LobbyGameLoad` | different: 0.21's `playBtn` + `LobbyGameSearch` queue, `lock_play_button`, no `set_play_button_state` | Play hooks rewritten on 0.21's StatusPanel (~200) |
| Room chat tab, Join room from a friend's menu, match all-chat kept | #253, #1411 | +364/-36 | `LobbyChat`, `LobbyChatTab`, `BottomPanel`, `FriendListRender`, `SrvContextMenu` | same base | ~200 |
| Squads of two (Play/Join take the mate) | #884 | +206/-27 | `SquadList`, `StatusPanel`, `RoomsLook` | same base | ~60 + rooms |
| **Player vs Bots chooser** under Play: team size, mode, map, reasons | rev24 (#133 server), #862, #1732, #721 | `MatchMakingSettings` 223 -> 1,602 | stock radios, `top_fla.trainingGame_44`, `SrvDropDownMenuP` | missing (no match-settings pop-up, no DropdownMenu in 0.21d) | logic ~600 reusable; UI re-hosted (~400) |
| "Matches now" tab: **dead** since rooms (built and hidden) | rev24, #924 | ~1,420 dead lines in `BottomPanel` | | missing | **delete, do not carry** |
| **History**: wider rows, "Watch replay" with progress, transient, rating gone | rev24 (#134 server), #862, #721, #3443 | `NotificationListScrollContent` 157 -> 1,514 | stock History list (exe `set_log_list`, `add_notification`) | different: 0.21 has Reports (`add_report`), no History, no replays | port 0.26's History (~550) + srp (~1,360), or a new list on 0.21 parts |
| **Results screen**: drop card greys when used, map item always usable, card held until bought, room window under results, Esc closes results first, premium/repair rows gone, FFA standings, a room with bots takes a card, right-click a player's gear | #219, #232, #261, #276, #350, #876, #1477, #1549, #1732, #2855, #3225 | srp ~330 in `VictoryScreen`/`LobbyMenu` | `VictoryScreen` (`SrvVictoryScreenReskin`), drop slot, `fill_victory_screen*` | different: 0.21's VictoryScreen 602 vs 1,352 lines; no drop card, bonus or spend rows | keep 0.26's results logic on 0.21's symbol, or add 0.26's parts (~600) + srp (~300) |
| **Game modes and icons**: Research, Blackout, FFA (solo spawns, standings), FFA on STALKER maps, twists (Racket, Saloon, Cowboy, Roulette, Pistols), Freeze Tag, Artefact Hunt, Catch the Battery/Artifact, Arms Race, Close Combat | #297, #537, #1732, #1744, #1827, #1828, #1837, #1854, #1860, #2066, #2363, #2381, #2759, #3105, #3129, #3139, #3587 | churn +809/-179; GameMode 43, SrvGameModeIcons 89, 10 icon bitmaps, Modes.tsv, ModeIcons.tsv | `SrvGameModeIcons` (the stock loading-screen icon clip), `LobbyGameLoad`, `PlayerList` | missing (0.21's loading screen shows only the level name) | tables and bitmaps carry; label + icon on 0.21's loading screen (~90), standings (~120) |
| Maps: names, card and loading pictures of every ported map, decoded only while shown | rev24, #805, #1744, #1802, #1860, #2157, #2168, #2178, #2346, #2357, #2415, #2420, #2793, #2942, #3740 | Picture 61, MapPictures 49, ~40 tile stubs, LoadingPictures.tsv | `set_loading_level`, `LobbyGameLoad`; bitmaps added by the build | same idea (LevelN_* classes) | ~140 |
| Offline notice (OFFLINE badge, what works offline) | #3838, #3841 | +149; OfflineNotice 102 | `StatusPanel` notice column, `LabelMaintenceTopsAdmin` plate; `root.srp_offline` | missing (no admin notices) | ~150, the plate from 0.21 parts |
| Face choice (FACE button, face cards) | #1544, #2303 | +899/-133; face 350, CardWindow 261, PanelButton 127, SrpFace0-9 | `CardWindow` (rooms look), `PanelButton` (0.26 money-box backs), `top_fla.topPanelLeftContainer_56` | missing | window ~600 as is, re-placed in 0.21's top bar with 0.21 art (~80) |
| Lobby scene picker (LOBBY button in the premium button's place, 4 scenes, fade) | #778, #913 | +553/-38 | as above; `srp_lobby_*`, `srp_scene_fade` | missing (0.21's `btn_premium` slot exists) | ~150 |
| Players page: favourite weapon in place of the rating | #3443, #3450, #3968 | +257/-125 | `PlayerRanking`, `RankingItemRenderer` | same base (with rating) | ~150 |
| Another player's gear and skills from rankings and rooms | #232, #233, #3278, #3339 | +422/-52 | stock info window (`MessagePlayerInfo`, `PaperDollBase`...) | missing | with the info window (B3) |
| Chat: mute in the player menu, no markup, bottom tabs raise/hide windows, chat under the inventory, times on last lines | #878, #1652, #1653, #1763, #3373 | +398/-67 | `Chat`, `LobbyChat`, `FriendsMenu` | same base | ~300 |
| Esc closes the topmost modal (results first) | #349, #350, #1549 | +405/-192; Modals 121 | 8 message classes, `SrvContextMenu`, `FriendsMenu`, `close_active_window` | different (no modal stack) | Modals as is + hooks (~150) |
| Transient windows close on an outside press | #862 | +387/-208; Transient 283 | CLIK `DropdownMenu`/`PopUpManager` | hosts missing | ~60 per host |
| F11 hides the whole lobby | #368 | +269/-112 | root `toggle_interface`/`interface_hidden` | missing | ~250 |
| Lobby keys (R rooms, arrows and Enter in the list, Enter = Play) | #283 (keys part) | ~130 | `LobbyMenu.lobbyKey`, `TopMenu`, `RoomsList` | missing | ~130 |
| UI at 4K | #279 | +85/-37 | `LobbyMenu`, CLIK ToolTip/DragManager/PopUpManager | same CLIK and stage | as is |
| Top bar: wide screens, level-100 star, LOBBY for premium, silver only | #778, #1582, #1603 | +48/-37 | `StatusPanel`, `top_fla.*` | different (0.21: money and premium buttons) | redo ~80 |
| Texts in 12 languages as dictionary keys; Portuguese; glyph lists | #721, #2398, #2904 | ~230 `st_srp_*` keys here | `LocalizationData` | same mechanism | keys carry; glyphs from our fonts |

Not touched by srp: clans, tournaments, daily rewards, daily/admin messages, notifications,
quests. srp's Ruffle demo switches are compiled in and off. The lobby has no wiki links.

**Removed by srp: must stay removed.** Gold (balances, Get Gold, exchange, gold prices, vouchers;
#1523, #1541), premium (buy/discount/post-reward windows, buttons, results rows; #1561, #778),
premium copies and bundles (#3176, #3440), the tutorial (#923, #1541), the debug test harness
(#1541), repair (Fix, Autorepair, wear; #1823, #338, #1541), reliability (#3174), the Autobuy box
(#1605), rating (#3443), the stock PvP queue (rooms, #203), the stock Map tab (now Rooms). 0.21d
still has gold, premium, repair, autobuy, rating and 22 debug `test_*` functions: a 0.21-based
code tree would have to remove them all again (about 7,000 lines in 0.26).

Totals: about 13,000 lines today (6,200 in srp's own classes: rooms 4,780 with CardWindow, face
350, Transient 283, Modals 121, OfflineNotice 102...; 7,000 inside 0.26 classes, 1,420 of which is
the dead Matches tab), from 94 player-visible PRs plus the four rev24 features. The rooms window
is not a CLIK window and has no symbol: a Sprite redrawn whole on each answer from a 1280x720
design, its frame a hand-drawn imitation of the inventory frame's colours. "Same buttons, same
style, not look-a-like" therefore means hosting it in 0.21's frame symbol and 0.21's buttons, not
recolouring its vectors.

### B4. The other movies: settings, HUD, login, replay, icons, cursor

**main_menu (Settings, Esc menu).** 0.26g's is 0.21d's with the same `Settings` function set, the
same four tabs and option maps and the same root API (plus the promo key). It differs in skins
and layout (0.26: inline gamma, monitor dropdown, a preset panel `bottomContainer`; 0.21d: gamma
in its own panel, a cyclic monitor stepper) and 0.26g greys options 0.21d had live (invites,
messages, chat in battle, spam, music and game volume...). It opens over the lobby (Esc,
Settings), so a 0.21 lobby beside a 0.26 Settings would clash.

| srp feature (main_menu) | origin | size | tied to | in 0.21d | to carry |
| --- | --- | --- | --- | --- | --- |
| FOV slider | rev24 `SrpFovSlider`, #1323, #1367 | `SrpFieldOfView` 112 | `SrvOptionSlider`, EI `uro_fov` | missing (dead slot in both) | place the row |
| Language list | #721, #863, #1341 | +253; `SrpLanguage` 217 | `DropdownMenuSkinned`, `root.srp_language` | missing | re-place |
| Renderer DirectX/Vulkan, Vulkan options window, frame limits, borderless, input lag, supersampling | #1323, #1341, #1367, #2916, #3055, #3195, #3563, #3584 | +1953/-397; `SrpRendererChoice` 302, `SrpVulkanOptions` 690, `SrpBorderless` 132, ... | `DropdownMenuSkinnedLabel` (0.26-only), absolute positions on 0.26's Video frame | missing | re-place onto 0.21's Video frame |
| A hint on every Graphics row; distance detail following presets | a3af060, #3467, #3493, #3826 | +152/-42 | `ProfileTipRenderer` (the same 49 lines in 0.21d) | missing | copy edits, re-place |
| Game-tab HUD options (crosshair, hit markers, scores, names on maps, chat in match, tank on respawn, performance readout) | #863, #1288, #1967, #3160, #342, #2887, #3211 | +1007/-68; `SrpCheck*`, `SrpCrosshairChoice`, `SrpHitMarkerChoice` | `CheckBoxSkinned`, `DropdownMenuSkinned`, `root.srp_check_option` | missing | re-layout |
| Lock vertical sensitivity | #1328, #1354 | +436/-56; `SrpMouseVertical` 226 | `SrvOptionSlider`, `root.srp_slider_option` | missing | re-layout |
| Microphone test, device list, voice volume, disable voice | #357, #1803, #1822, #1839, #2112 | +477/-63 | Sound tab rows | different: 0.21's voice rows are live, no test/devices | re-layout |
| Music and game volume re-enabled | #881, #1887 | +4/-9 | 0.26's greyed frame | same (live in 0.21d) | nothing |
| Key bindings window (keyboard/mouse picture, tap/hold, hold time, voice keys) | #2592, #2596, #2662, #2905, #2938, #3382 | +1825/-153; `SrpKeysWindow` 1444 | self-drawn on `SrpSettingsGround`; `root.srp_keys` | missing (three lists only) | restyle its art |
| Weapon view window (held-gun FOV, sight distance, previews) | #2736, #2807, #2940, #3823, #3891 | now `SrpWeaponView` 846, `SrpWeaponPreview` 332, 44 pictures | self-drawn, `CheckBoxSkinned`, `SrvOptionSlider` | missing | restyle its art |
| UI at 4K; focus back after a message | #279, #1339 | +40 | `MainMenu`, 0.26's `Message` | missing / different | small |

srp in main_menu: ~5.6k lines in 21 `Srp*` classes plus ~1.1k in stock files, 44 PRs.

**hud (in match).** 0.26g's HUD is 0.21d's extended: the same 20 named components in the same
layout order, all 95 of 0.21d's root methods with the same signatures, plus 16 (kits in match, the
TDM frame, FPS/ping readout, tutorial). The difference players see is art. srp's HUD is large
(~3.8k lines in 32 classes, ~2.6k in stock files, 57 bitmap classes, 102 PRs: kill feed icons,
minimaps of ported maps, Research, Blackout, mode notices, F11, Freeze Tag, Artifact Hunt, FFA,
Catch the Battery, Arms Race, Tab menu, voice list, death view, performance readout, quick-slot
work, names on maps, crosshair options) and depends on 0.26-only parts (the TDM frame of
`SrvMatchProgress`, the in-match kit screen, `DefaultLabel3`, an edit of CLIK's `Layout`). The
exe calls 141 HUD root methods (111 stock, 30 srp); a missing one fails silently. **It is not
lobby UI; this design keeps it out of scope.**

**login_menu.** 0.21d's is simpler (positions in code, no register button, no status API); srp's
changes are tiny (account hint, person icon, focus, wide background). Seen before the lobby: it
belongs with the lobby's look.

**replay_player** has no 0.21d counterpart (keep). **player_icons** (markers over heads): 0.21d
lacks 0.26's batched API srp builds on (~840 lines of srp); not lobby UI (keep).
**cursor**: the code is 0.21d's; only the art differs (swap with the lobby). **debug_animations**:
byte-identical in both.

## C. The comparison in short

| | stock 0.26g lobby | srp's additions |
| --- | --- | --- |
| already in 0.21d (same or nearly) | ranking, chat base, sync, layout, top/bottom bar shells, filters, the paper doll's 23 slots and two-handed rule, the message base: ~5-6k lines | chat additions, room chat, squads of two, Players page, Esc, 4K, F11, lobby keys, texts (85-300 lines each) |
| in 0.21d, another form | status bar, Play and search, loading, friends, squad, quests, results, item card and compare, inventory list, shop, ammo, paper doll code, premium; same name but another concept: character window (perk tree vs skills), profiles (characters vs kit presets), shop (own list vs inventory in shop mode) | Play states, results rows, presets/loadouts, kit boxes, quick keys, pocket rules, item search, shop rules, Sell duplicates |
| missing in 0.21d | item data layer, craft, reroll, repair, camo/decal window, clans, notifications, kit tabs, player info, match settings, daily reward, subsystems: ~17k lines in 118 classes | rooms (~5.4k), PvB chooser, History/replays, Alt card and detail rows, bonus lines, attachments, camo/decals, second sights, skills trees and builds, prediction, armour sets, renames, face and scene pickers, offline notice, mode icons |

Sizes to carry, if 0.21d's code were the base: ~38k lines of stock 0.26g ported or rewritten,
then srp's lobby code (~13k non-equipment + ~16k equipment, of which ~13.6k in srp's own classes
that move as they are and the rest glue into older classes), then 0.21d's own gold, premium,
repair, autobuy, rating and test code removed again (it took ~7k lines in 0.26). If our code is
the base, none of that moves: the work is per window, on the symbols and the code that lays them
out.

## What 0.21d's UI is made of

Sources: 0.21d's `resources.db` (2014), its seven movies cut out and decompiled with FFDec 25.1.3;
the same done for stock 0.26g and 0.20e for comparison. Numbers are the movies' own.

| | 0.21d | stock 0.26g |
| --- | --- | --- |
| lobby_menu.swf | 16.5 MB, SWF 21, stage 1180x702, 60 fps, one frame | 39 MB, SWF 21, 1180x702, 60 fps, one frame |
| its library | 428 sprites, 979 shapes, 667 bitmaps, 315 text fields, 18 fonts, 321 symbols bound to classes | 846 sprites, 1185 shapes, about 710 bitmaps, 447 text fields, 26 fonts, 553 bound |
| its code | 553 scripts in one DoABC: 139 game classes (`survarium.*`, 31k lines), root `LobbyMenu` 2.5k lines | 872 scripts: 216 game classes (44k lines), root 5.8k lines |
| main_menu / hud / login_menu | 136 / 222 / 75 scripts, stage 800x600 | 182 / 285 / 85 scripts |
| UI framework | Scaleform CLIK (AS3) + Vostok's own lists, TweenLite | the same CLIK: its 76 files differ from 0.21d's only by compile metadata (0.26g kept `[Inspectable]`/`[Event]`), plus Vostok's smooth lists, which 0.26g reworked |
| fonts | Arial, Arial Black, Calibri (B, I), Impact, Open Sans (B, Condensed, Extrabold), Tahoma, Verdana, Arial_12pt_st | the same faces without Verdana, plus Exo 2 (0.26's titles) |
| glyphs | Calibri 495 glyphs, Cyrillic and Latin-1 only, no Latin Extended | Calibri 1081-1516 glyphs with Latin Extended-A (Polish, Czech, Croatian, Hungarian, Serbian need it) |

How the lobby is built, in both versions:

- The root timeline places nothing. `LobbyMenu` (the document class) creates every window in code
  (`new SrvInventoryList()` and the like): a window is a library symbol bound to a class (`Srv*`)
  that extends a game class (`survarium.controls.InventoryList`). The window's look is the symbol:
  its timeline places the children (frames, backgrounds, buttons, lists, text fields) under
  instance names the game class declares (`public var btnClose:...`), CLIK-style.
- Buttons, tabs, list renderers, scrollbars and steppers are CLIK components whose states are the
  symbol's frame labels (`up`, `over`, `down`, `selected_up`...): their animation is the symbol's
  timeline. A 0.21 button symbol bound to the same CLIK class is 0.21's button, animation included.
- Some looks are code: colours and text formats set in code, `graphics.draw*` (srp's rooms window
  draws most of itself), TweenLite moves and fades, positions set in code.
- The exe drives the movie in three ways: it calls root methods by name (`root.set_squad_player`,
  `root.setup_inventory_data`: the stock 0.26g exe names 223 such paths across the movies, 146 of
  them lobby root methods), a few named instances (`statusPanel.playBtn`, `topMenu.inventoryTab`,
  `questWindow.btnJoin`, `player_profile.paperDoll.getSlotAt`, `shop_list.fillSellers`,
  `ammoShare.getAmmoRenderer`...), and three Function members it sets on the root
  (`shop_ready`, `try_relocate_item`, `try_relocate_perk`, the same in both). The movie calls the
  exe with `ExternalInterface.call(name)`: 46 names in 0.21d's lobby, 120 in 0.26g's.
- srp's exe patches add 69 more root calls (`root.srp_lobby_state`, `root.srp_places`,
  `root.srp_offline`, `root.srp_language`, `root.set_keybindings`, the HUD's `root.freeze_tag_*`,
  `root.artefact_hunt_update`...).

**0.26g's UI code is 0.21d's, grown.** Of 0.21d's 139 game classes, 99 are still in 0.26g under
the same name (7 identical, 31 nearly so); 40 were dropped (the old paper doll `PaperDoll`, the
shop's `ShopItem`, the perk tree `char/PerkBranch`, `BranchSlot*`, the old profile list...), about 118 are
new in 0.26g (skills, craft, reroll, clans, weapon upgrade and decals, tutorial, daily rewards,
matchmaking settings, interfaces). 116 root methods are shared, 6 of them with another arity;
0.21d has 5 that 0.26g dropped (of them the 0.26g exe names only `set_fps`); 0.26g has 103
that 0.21d lacks. The window symbols
pair up by the game class they extend: 86 game classes have a symbol in both movies (0.21's
`SrvInventoryList` and 0.26's `SrvInventoryReskin` both extend `InventoryList`; `SrvStatusPanel`
and `SrvTopMenuContainer` both `StatusPanel`; `SrvVictoryScreen` and `SrvVictoryScreenReskin`...).
Where the class survived, the children it expects differ little: `InventoryList` 3 instance names
new in 0.26 (and 3 of 0.21's gone), `StatusPanel` 6, `FriendsMenu` 3, `QuestWindow` 5,
`LobbyGameSearch` 7, `VictoryScreen` 17, `ItemCompare` and `PlayerRanking` none. 0.26's "look"
is mostly a new library (183 `Srv*` symbols, the `*Reskin`/`*Skinned` windows), not new code.

A 0.21 window symbol with everything it draws (its closure of sprites, shapes, bitmaps, text
fields, fonts) is small: the status bar 220 characters, the inventory 117, the paper doll 109,
the item card 146, the results screen 245, a button 7-12. Pictures of 0.21d's own window symbols
and of the 0.26g ones that replaced them: `private/renders/ui-021-look/` (local).

## The decompilation: how 0.26's went, and the spike on 0.21d

**0.26g (October 2026).** The eight movies were exported with FFDec from revision 24 and first
corrected until every script compiled back to revision 24's bytes (the byte-exact
reconstruction: 491 correction files, mostly compiler encodings of loops, comparisons and
initializers, none of them behaviour). On 2026-10-21 the owner dropped byte-matching ("we don't
need anything for decomp matching now"): since then a tree only has to compile with Flex in one
run and work in the game. What that needed beyond FFDec's text: [Embed] metadata off the bitmap
and font classes, FFDec's unstructured `§§goto` in `AmmoShareControll` written as the loop exit
it is, and three HUD fixes (`Minimap`'s `§default§`, a field initializer, `CombatLogRenderer`'s
ambiguous `CombatLogItem`). Then the names (`_loc2_` and `param1` renamed by use), named
constants and dead tutorial code went out as ordinary edits.

**The spike: 0.21d's lobby through the same pipeline, unchanged** (`flash_tree.py build`, one
Flex run, the code put into 0.21d's own movie):

| step | what it took |
| --- | --- |
| FFDec export | 553 scripts, 9 s |
| [Embed] metadata | 319 bitmap and font classes: stripped mechanically, as for 0.26 |
| `§§goto` | one, in `AmmoShareControll.findAviableItems` (the same place as 0.26's): written as `break` |
| non-ASCII class names | 3 symbol classes are named `Символ37..39`: Flex's compc writes a DoABC tag of a non-ASCII name with a wrong length (the next tags come out garbled). Renamed `Simvol37..39` in the source and in the movie's SymbolClass. A real pipeline would rename them in the tree and bind the new names at build, or fix the tag length in `flash_tree.py` |
| compile | then 0 errors: 552 classes in 553 ABC blocks over 0.21d's graphics |
| result | loads in Ruffle and draws pixel-identical to 0.21d's shipped movie (the root's start state, no game data) |

The other 0.21d movies: `main_menu`, `login_menu`, `player_icons` and `cursor` compile as
exported (embeds stripped); `hud` stops at the same two places 0.26g's HUD did (`Minimap`,
`CombatLogItem`). So decompiling 0.21d is a day's work, not October's month: the byte-exact proof
is not needed, and every fix it needs is one 0.26 already made.

## Would 0.21d's movie run under our exe?

Read from the movies and the stock 0.26g exe's strings (no game was started):

- **It would load.** Same SWF version, stage, CLIK and root class name; the exe loads
  `flash_movies/lobby_menu.swf` by path.
- **Most of the lobby would stay empty or dead.** The exe calls 146 lobby root methods; 0.21d's
  movie has 72 of them. The 74 it lacks include `setup_inventory_data` and `update_inventory_item`
  (the inventory), `fill_skills*` (skills), `set_play_button_state`/`_enabled` (the Play button),
  `set_account_money`/`_name`, `show_loading_screen`, `select_player_profile`, every clan,
  craft, reroll, daily-reward, matchmaking-settings and results-detail call. Of the shared
  methods, 6 take other arguments (`set_squad_player`, `set_squad_player_type`, `try_buy_item`,
  `set_mm_level`, `set_reroll_cost`, `set_warning_text`); AS3 refuses a call with more arguments
  than the method declares, so the squad list, the map name and the maintenance warning would
  never fill.
- The other way, 13 of 0.21d's 46 `ExternalInterface` names are unknown to the 0.26g exe (6 of
  them only 0.21 had: `accept_change_quest`, `buy_new_profile_clicked`, `msgbox_ok_clicked`,
  `trader_changed`, `try_change_name`, `unlock_perks`); 0.26g's movie uses 81 names 0.21d's lacks.
- The exe reaches into `ammoShare`, which 0.21d's root does not have.
- None of srp's 69 exe-side root calls (`srp_*`, keys, kits, the HUD modes) exist there.

So 0.21d's code can't be the lobby as it is: it would first have to be brought up to 0.26g's
interface, which is most of 0.26g's UI code (B1, C).

## The approaches

Three ways were weighed. What decides between them: 0.26g's UI code is a descendant of 0.21d's,
the exe dictates the interface (0.26g's, plus srp's), and the look lives in the library symbols.

### (a) 0.21d's decompiled movie as the base, our features ported onto it one by one

0.21d's tree becomes `srp-026g/flash/lobby_menu`; 0.21d's movie is the original whose graphics the
build keeps; then every feature is moved over.

- **What has to move:** first 0.26g's own interface, or the exe drives a dead lobby: the 74 root
  methods and 81 ExternalInterface names 0.21d lacks, 118 game classes 0.21d does not have
  (17k lines: item data, skills, craft, reroll, clans, the camo/decal window, match settings,
  notifications, kit tabs) and the shared classes brought to their 0.26g form: about 38k lines of
  stock 0.26g in all (B1), while about 5-6k lines of 0.21d's code survive. Then every srp feature
  (~29k lines of lobby code, B2 and B3), each re-applied to classes older than the ones it was
  written against. Then 0.21d's own gold, premium, repair, autobuy, rating and test code taken out
  again. Then the art 0.21d's movie lacks: the item, camo, decal, faction
  and modifier icon atlases, the map pictures, srp's bitmaps, and the content packs' lobby icons
  (release/build-content draws them into the movie's graphics: they would have to target the new
  movie).
- **Effort:** the largest. The result converges back to 0.26g's code, class by class, because the
  exe asks for exactly that code's interface; what is kept of 0.21 is its library, which (b) keeps too.
- **Risk:** high. Nothing works in game until the inventory, Play, profiles and skills paths are
  back; a long branch that conflicts with every lobby PR meanwhile.
- **The player sees:** nothing until it is all done (one release).
- **Tested:** in game only once the base runs at all; before that, Ruffle harnesses fed made-up data.

### (b) Our tree as the base, 0.21d's own symbols moved in window by window (recommended)

Our code (stock 0.26g + srp) stays; for each window, the window's symbol and everything it draws
come from 0.21d's movie, whole: its timeline, vector frames, bitmaps, scale-9 grids, text fields,
button states and animations. Not bitmaps swapped into 0.26's shapes (12-13's mistake): the 0.26
symbol is unbound and 0.21's takes its class.

- **How, per window:** the build gets a second source movie, 0.21d's lobby (cut from 0.21d's
  resources.db, pinned by sha256 in `movie.json` like the original), and a table beside
  `placements.tsv`, e.g. `symbols021.tsv`: `<our class> <- <0.21d symbol>` (`SrvInventoryReskin <-
  SrvInventoryList`). The build copies the 0.21 symbol's closure into our movie under new character
  ids and binds our class to it. Text fields keep 0.21's face, size, colour and filters but use our
  movie's font of the same name (0.21d's Calibri lacks the Latin Extended letters of five of our
  languages). Children 0.26 renamed (`btn_close` -> `btnClose`) are renamed in the moved symbol;
  0.21's frames that are not exported (each window's big frame) are taken by character id; the
  parts srp removed (gold, premium, repair) are left out. Then the code: the window class's 0.21d
  and 0.26g versions are diffed (the same class, two years apart) and the hunks that are look (positions, sizes, colours, text formats,
  0.26's own drawing) go back to 0.21's; the logic stays ours. Children 0.26 or srp added that
  0.21's symbol lacks are made from 0.21's own parts (its buttons, tabs, lists, labels), placed in
  0.21's layout.
- **Windows 0.21 never had** (skills, craft, reroll, clans, weapon upgrade, rooms, votes...):
  composed from 0.21's frames, panels and components (the character window's frame and points
  header for skills, the inventory's frame for the upgrade window...): section D.
- **Effort:** proportional to the windows (about 30, D) and to their instance gaps, which are
  small where the class is shared; the transplant tool once.
- **Risk:** moderate. Every step leaves a working lobby (only one window changed), so each can be
  judged in game by itself; the exe interface never moves. The risk is the code-drawn parts
  (rooms, srp's cards) that need rewriting onto 0.21's parts, and keeping "fully": a census in the
  build lists every symbol the lobby instantiates and whether it is 0.21's, so nothing of 0.26's
  look is left by accident.
- **The player sees:** nothing until the whole lobby is done ("fully or not at all"): the work
  lives on one branch, the owner tests each window locally; one release ships it all.
- **Tested:** each window with `tools/test-patch <setup> srp-026g/flash/lobby_menu` in the owner's
  game (in-game beats Ruffle); the movie's existing Ruffle harnesses of that window (rooms, face
  picker, weapon details...) still have to find their controls.

### (c) A merge of the two decompiled codebases

A three-way merge needs two lines of development from a common base; here 0.21d is not a second
line but the ancestor of 0.26g, so a merge of 0.21d's tree with ours is, file by file, the diff
"0.26g minus 0.21d" applied or refused. Done mechanically over the whole tree it decides nothing
about the graphics (the symbols are not in the code) and leaves nothing usable until every
conflict of 99 shared and 118 new classes is settled. Its useful part, the class-by-class diff
that says what 0.26 changed in code (logic vs look), is how (b) does each window's code.

### Comparison

| | (a) 0.21 code base | (b) our code, 0.21 symbols | (c) merge |
| --- | --- | --- | --- |
| look | 0.21's library | 0.21's library, whole symbols | undecided (code only) |
| 0.26 and srp features | re-ported, all | kept | conflicts, all |
| exe interface | rebuilt | unchanged | rebuilt |
| works in game | only at the end | after every step | only at the end |
| owner judges | at the end | window by window | at the end |
| effort | largest | moderate | large, then (b) anyway |

## D. Every window, built from 0.21's own parts

The 0.21 part named is the symbol the window takes from 0.21d's movie (whole, with what it draws)
or the 0.21 component a new part is made of. Kept = our code as it is.

| window / srp feature | from 0.21d | notes |
| --- | --- | --- |
| **top bar** | `SrvStatusPanel` whole: player block (`panel_info_38`, `TopPanelPlayerProgress`), `PlayButton` ("В бой", its fire animation), `TopButton1/2` (settings, exit), counters | 0.21's money and premium blocks left out (`placements.tsv`); srp's LOBBY (scenes) in the premium button's place and FACE beside it as 0.21 buttons (`SvButton2Small` or `TopButton*` family); silver only |
| Play states (Leave room / queue, greyed with reasons, Ready) | `PlayButton`'s own frames; reasons tip in 0.21's `SrvProfileTipRenderer` | srp's Play code kept; 0.26's ColorTransform tint replaced by 0.21's frames |
| search panel | `LobbyGameSearchPrepare` | 0.26's per-level columns drawn with 0.21's progress parts |
| PvB chooser (under Play) | a panel of 0.21's `McMeesageBackground_01` with `OptionStepperSrv` steppers (team size, mode, map) and `SvButton1` Start | 0.21's lobby has no drop-down skin; 0.21d's main_menu has `DropdownMenuSkinned` (the same 0.21 style) if drop-downs are wanted |
| offline notice, maintenance, admin text | `LabelMaintence` (0.21's warning label) | |
| **top menu** | `SrvTopMenu` + `WindowTabToggleButton` | tabs Character (skills), Inventory, Shop, Rooms (in Map's slot, as today), Ranking, Missions (Clan: open question) |
| **bottom bar** | `SrvBottomPanel` whole: `ButtonFriends`, `ButtonChatTabBottom`, invite buttons (`SvButtonInvite`), the support/reports block | 0.26's notification log and srp's History go on 0.21's Reports button (`ButtonBottomReports`), which 0.21 had for that |
| chat windows | `SrvChatTab`, `LobbyChat` (0.21's floating, resizable windows) | same code base |
| loading screen | `SrvLobbyGameLoad` + `LevelLoadOverlay` | mode name and icon added in 0.21's text style; srp's map pictures kept |
| **equipment screen** | 0.21's composite: `SrvPaperDoll` ("ИНВЕНТАРЬ": the slot grid, the same 23 slot names), `SrvInventoryList` (frame, category tabs `SrvInventoryTabButton`/`SrvCategoryTab`, filters `SrvFilterList`, trader tabs `SellerItemRenderer`, tiles `SrvInventoryItem`, `SrvScrollBar`), `SrvSelectedItemControl` (the item card in the centre), `SrvItemCompare`, `ammo_container`/`SrvAmmoShareControll`, `SrvSliderAmmo` | our LocalPaperDoll / InventoryList / ItemCard / AmmoShare* code on 0.21's symbols (instance names renamed where 0.26 renamed them) |
| kit tabs, loadouts I..V | `UniTabButton` / `UniTabButtonSmall` row over the doll | 0.21's own profile list (characters) is not used |
| Regen / Speed / Weight boxes | 0.21's `LabeledDiffIndicatorValues` bars (the doll's own weight bar; armour/speed bars it had hidden) | tips in `SrvProfileTipRenderer` |
| quick places and keys, pocket rules, skill slot switches | `PaperDollSlotQuick`, `PaperDollSlotAmmo`, 0.21's lock and glow states | key labels in 0.21's slot text style |
| hover card: Alt card, detail rows, bonus lines, set lines | 0.21's `SrvInventoryTipRenderer` frame with `LabeledDiffIndicator` rows and `SrvPropsGrid` | srp's WeaponDetails/MatchEffects/ModificationRolls kept, drawn into 0.21's rows |
| golden items' star, rank colours | 0.21's `modifierRank` mark on tiles and doll slots (a frame per number of rolled modifiers: the star of a fully modified item) | 0.21's own code drew it from the modifiers count; ours sets the same frame |
| Sell duplicates | in `SvButtonFix`'s place (0.21's Fix button) | |
| item search, Hide owned | `TextInputSkinnedChar` under the grid, `SrvFiltersCheckbox` | |
| armour set mark | 0.21's `ItemPropIcons`/`PerkIcon` size icon | |
| **shop** | `SrvInventoryList` in shop mode with 0.21's Shop/Inventory sub-tabs and trader tabs, or 0.26's separate Shop tab: open question | buy/sell dialogs: `MessageSmallBackground` + `OptionStepperSrvBig` + `CoinsIcon2` + `SvButton1/2` (0.21's own ask dialog) |
| **skills** (stock trees and srp's medical, technical and Knowledge of the Forest) | `SrvCharWindow`'s frame ("ПЕРСОНАЖ", the points earned / available header, the bottom Confirm/Cancel buttons, the reset slider), the perk tree's parts (`BranchPerk*`, `PerkIcon`, `CharButton` "+", `PerkTipRenderer`), branch tabs as `UniTabButton` | 0.26's grid of rows and ranks and srp's either/or pairs (0.21's perk slots had either/or pairs too), builds per loadout (`UniTabButtonSmall` row), right-click take-back; the skill icons kept (they are content) |
| **rooms** (list, room, create, vote cards, level rooms) | a 0.21 window frame (the inventory's or the quest window's inner frame sprite, bound by id), `UniTabButton` (My / All), list rows in 0.21's list renderer style with `SrvScrollBar`, `SvButton1/2/Wide`, `ButtonCloseWindow2`, `TextInputSkinnedChar` (PIN), `CheckBoxSkinned`, vote cards as 0.21's map pictures in `LevelLoadOverlay`'s frame, team lists as `PlayerListz` rows | today's hand-drawn frame and its colours go; RoomsWire, RoomsText, the logic kept; RoomsLook rewritten onto these parts |
| face and scene pickers (CardWindow) | `McMeesageBackground_01` dialog, cards in `SrvInventoryItem`-like cells | |
| **results** | `SrvVictoryScreen` whole: `VictoryTittleVs`, `PlayerListz`, `VSItemButton`, `MCFoundItem`, `VictoryScreeenSlotWeapon` | the drop card in 0.21's found-item slot; score components in 0.21's statistics rows; FFA standings in `PlayerListz` |
| friends, squad, invites | `SrvFriendsMenu`, `SrvSquadList`, `SrvSquadListRenderer`, `SrvInviteMessage` | same base |
| ranking, Players page (favourite weapon) | `SrvPlayerRanking`, `SrvRankingRenderer` (the weapon in the rating's place) | |
| another player's kits and skills | 0.21's `SrvPaperDoll` read-only in a `McMeesageBackground_01` frame, skills as above | |
| missions, factions, rank-up with weapons | `SrvQuestWindow`, `SrvReputationRenderer`, `SrvQuestItemRenderer`, rank-up as 0.21's `MessageUnlock` card with `SrvInventoryItem` tiles of the weapons unlocked | |
| History, notifications, Watch replay | a list window of 0.21's quest list background and renderers, opened from the Reports button | |
| workshop: attachments, camo, decals, second sights, craft, reroll, possible modifiers | 0.21's item card backs (`item_control_back`, `item_control_back2`), `PaperDollSlotMain`-style slots for item, donor and attachment slots, `ModificatorButton` for modifiers, `SvButtonUpgrade`/`SvButtonFix` (0.21 had them, unused), `ArrowButton` for pages | |
| messages and dialogs (apply, exit, ok, rename, sell warning...) | `McMeesageBackground_01`, `MessageThinBackground`, `MessagePaperBackground`, `SvButton1/2` | the dialog kit 0.21 itself assembled in code |
| clans, tournaments | composed from the above (frame, tabs, lists, inputs) | only if kept (question) |
| Settings, key bindings, weapon view (main_menu) | 0.21d's main_menu: its settings window, tabs, steppers, checkboxes, sliders; srp's rows re-placed; srp's own windows on a 0.21 frame | if in scope (question) |
| login, cursor | 0.21d's login and cursor art; srp's hint, icon and wide background re-placed | if in scope |
| HUD, markers, replay player | not changed | not lobby UI; 0.21d's HUD differs mostly in art |

## E. What can't be done the 0.21 way, and the options

| problem | options (first = proposed) |
| --- | --- |
| 0.21d's fonts have no Latin Extended letters (Polish, Czech, Croatian, Hungarian, Serbian) | 0.21's text fields keep their face, size, colour and filters but use our movie's font of the same name (Calibri, Tahoma, Open Sans, Arial): the same outlines (section I), more letters / add the missing glyphs to 0.21's fonts / leave those languages broken (no). The owner compares first (decision 5) |
| 0.21's big window frames are not exported (inside each window symbol) | the build binds a 0.21 sprite by its character id, not only by linkage name |
| 0.26 renamed some child instances (`btn_close` -> `btnClose`, ...) | the build renames the children of a moved symbol to our names (a column of the table); the art is untouched |
| windows and controls 0.21 never had (skills grid, rooms, workshop, clans, notifications, drop-downs) | composed from 0.21's own parts (D); drop-downs from 0.21d's main_menu library, or steppers |
| the rooms window and srp's cards draw themselves in code | rewritten onto 0.21's symbols; the logic stays |
| 0.26's code-side look (tweens, colours, positions set in code) | per window, the 0.21d -> 0.26g diff of the class shows which hunks are look; those go back to 0.21's |
| item, camo, decal, faction icons; map pictures; skill icons; kill-feed silhouettes | content, not UI style: kept as they are (0.21 never had most of these items) |
| 0.21's gold, premium, repair, autobuy, rating parts inside its symbols | left out of the moved symbols (`placements.tsv`), as srp removed them |
| the 3D character and lobby scenes | the exe's, unchanged (0.21 also showed the character behind its windows: its DragRegion) |
| very wide screens | 0.21 scales the same way (1920x1080 design); srp's wide-screen fixes re-applied to 0.21's top bar |
| "fully": nothing of 0.26's look left behind | the build lists every symbol the lobby can instantiate and where it comes from (0.21, srp-composed of 0.21 parts, or 0.26); the release needs no visible 0.26 entry |

## F. The order of work, what the owner sees at each step, and how it is tested

Nothing ships to players until the last step ("fully or not at all"): the work is one branch,
and each window goes in front of the owner in his own game locally (`tools/test-patch <setup>
srp-026g/flash/lobby_menu`, plus the dictionaries when a step adds texts), before/after, judged
in game. A step is done when he says so; the next starts then.

| step | what | the owner sees in game | tested by |
| --- | --- | --- | --- |
| 0a | 0.21d's movies decompiled into `srp-026g/flash/021d/<movie>` as a reference tree, built by the same `flash_tree.py` (the spike's four fixes made in the tree and the tool); never shipped | nothing | it compiles and the rebuilt movie draws as 0.21d's (the spike's Ruffle check) |
| 0b | the build learns to move 0.21 symbols in: `movie.json` names 0.21d's lobby (and main_menu) as a donor pinned by sha256; a table `<our class> <- <0.21d symbol name or id>` with child renames; text fields onto our fonts; the census of what the lobby can instantiate | nothing (an empty table builds today's movie byte for byte) | the empty-table build equals today's; one moved symbol shows in a Ruffle harness |
| 1 | **the main screen** (the owner's pick): top bar (player block, "В бой" Play with its states, settings, exit, LOBBY and FACE in 0.21 buttons), search panel, top menu tabs, bottom bar (friends, chat tabs, invites, Reports = History), loading screen | the lobby's frame in 0.21's look with today's windows inside | the owner's game; the localization harness (every language's words fit 0.21's fields) |
| 2 | **the equipment screen**: doll, inventory, tiles, item card, compare, hover card with the Alt rows, ammo panel, kit tabs and loadouts, kit boxes, quick keys, search, Sell duplicates, golden star | the screen players use most, whole | the owner's game; weapon-details harness (cards, Alt/Shift/Ctrl, every language) |
| 3 | shop and the dialogs kit (buy, sell, apply, rename, exit, ok) | buying and selling | game |
| 4 | **skills**: all trees in 0.21's character window | skills | game |
| 5 | **rooms**: list, room, create, vote cards, level rooms, PvB chooser | rooms | game; rooms-start harness |
| 6 | results | after a match | game (one bot match) |
| 7 | friends, squad, chat, ranking and Players page, another player's kits | social | game; face-picker harness for the pickers |
| 8 | missions, factions, rank-up with weapons; History, notifications, replays | | game |
| 9 | workshop: attachments, camo, decals, second sights, craft, reroll, possible modifiers | | game |
| 10 | the rest: clans (if kept), every remaining message; the census shows no visible 0.26 symbol | the whole lobby | game, a full walk through |
| 11 | Settings and srp's settings windows, login, cursor (if in scope) | | game; mic-test, language-option, distance-detail harnesses |
| release | one revision with all of it | | the release's checks |

The HUD, the markers over heads and the replay player stay as they are.

## G. Effort (rough)

| part | estimate |
| --- | --- |
| 0a reference decompile of 0.21d's movies | 1 day |
| 0b the symbol move in the build, renames, fonts, census | 2-3 days |
| 1 main screen | 3-4 days |
| 2 equipment screen | 1.5-2 weeks (the most code tied to 0.26's layout: LocalPlayerProfile, InventoryList, the cards) |
| 3 shop and dialogs | 2-3 days |
| 4 skills | 4-5 days |
| 5 rooms and PvB | 4-5 days |
| 6 results | 2-3 days |
| 7 social | 3-4 days |
| 8 missions, notifications, History | 3-4 days |
| 9 workshop | 5-7 days |
| 10 the rest | 2-4 days |
| 11 settings, login, cursor | 4-5 days |
| total | about 9-12 weeks of work, plus the owner's test rounds (1-3 per window) |

For scale: (a) would first move ~38k lines of stock 0.26g onto 0.21d's older classes and then
~29k of srp's lobby code, with nothing testable in game until the inventory, Play, kits and
skills paths are back: several months before the first window can be judged.

## H. The owner's decisions (2026-12-14)

| # | question | decision |
| --- | --- | --- |
| 1 | the approach | (b) approved: our code stays, 0.21d's own symbols are moved in window by window, the windows 0.21 never had are built from 0.21's parts, one release ships it all |
| 2 | the first window | the main screen: the top bar with the battle button, the tabs, the bottom bar |
| 3 | the shop | 0.21's way: Shop and Inventory as sub-tabs of one window |
| 4 | the inventory window | "at first fixed, maybe later resizable" |
| 5 | fonts | "I need comparisons": the same windows and texts in 0.21's styles, with 0.21d's own Calibri and with our fonts, in several languages (Russian, Polish, Hungarian...), side by side, for him to choose |
| 6 | Settings, login, cursor | all of them get the 0.21 look |
| 7 | clans | restyled from 0.21's parts |
| 8 | the Alt rows | "need to have both versions for comparison": the equipment screen with the Alt rows on the centre card and on the hover card, side by side |

## I. Progress

### Step 0: the tools (done)

- **The reference trees.** `srp-026g/flash/021d/<movie>` (lobby_menu, main_menu, login_menu, cursor):
  0.21d's movies as FFDec exports them, their [Embed] metadata stripped, the lobby's one `§§goto`
  written as the loop exit it is, its three `Символ37..39` named `Simvol37..39` (`movie.json`
  `class_names` renames the original's bindings at build: Flex's compc cannot write those names).
  Each builds with `tools/checks/movie.sh 021d/<movie>` over 0.21d's own movie (`movie.json`
  `"build": "0.21d"`: the original comes out of 0.21d's resources.db, `SKHID_DB_021D` in
  `private/release/release.env`). They are never shipped (`release/content.tsv` lists the trees of
  `srp-026g/flash/*` only, not `021d/`).
- **The symbol move.** `tools/actionscript/moved.py`, run by `flash_tree.py` (build, graphics) and
  `tools/test-patch`: the tree's `symbols.tsv` names, a row each, our class and the donor's symbol
  (`movie.json` `symbols_from`: `021d/lobby_menu`). The donor's symbol is copied in with everything
  it draws (sprites, shapes, morph shapes, bitmaps, text fields, fonts, scale-9 grids) under new
  character ids, our class bound to it in place of its 0.26 symbol. A donor symbol it draws that the
  donor binds to a class comes with it under that class, whose source the tree must have (copied
  from the reference tree); a class both movies bind needs its row (`<class> <class>` 0.21's, `-`
  ours, `=` 0.21's art bound to nothing). Edits per row: `<name>-` places nothing there (srp's gold,
  premium), `<old>><new>` renames an instance, `<name>/<edit>` inside one. Text keeps 0.21's size,
  colour and filters with our font of the same name and style (`symbol_fonts`).
- Shapes are read whole (every fill and line style, every record) so a bitmap fill's id is moved
  exactly; every shape of both movies reads to its last byte.

### Step 1: the main screen (built, in front of the owner)

`symbols.tsv`'s first rows: 0.21d's top bar (`SrvStatusPanel` for our `SrvTopMenuContainer`, its
gold, premium and character profiles left out), its tabs (`SrvTopMenu`, `SrvTopMenuBar`,
`WindowTabToggleButton` and 0.21's medallions, `LobbyMenu_TopPanelIcons`), the bottom bar
(`SrvBottomPanel` and its parts), the maintenance label (`LabelMaintence`) and the 0.21 buttons srp's
parts are made of. The code (StatusPanel, TopMenu, TabToggleButton, BottomPanel, BottomTab,
ButtonFriends, ButtonClickPlay, OfflineNotice) drives 0.21's children:

| part | 0.21's | srp's, redone with 0.21's parts |
| --- | --- | --- |
| player panel | avatar corner, name, level ring, XP bar with its hint, "LEVEL", the faction's icon and name | the rename: 0.21's pencil (`NameEditButton`) after the name; the faction's rank and progress its hint; a press on it opens the missions (the seventh tab, past the bar until the shop step) |
| Play | "В бой" (`PlayButton`), its frames | srp's Play states (Leave room/queue, greyed with reasons, in squad) on it; the match settings under it from 0.21's small silver button (the settings panel itself: the rooms/PvB step) |
| tabs | 0.21's tiles and medallions, three, Play's room, three (0.21's 220 px) | Rooms in the map's place with the compass medallion, its label yellow in a room; Shop keeps a tab (the backpack) until the shop step puts it in the inventory's window |
| money corner | 0.21's corner, its silver row | silver alone (no button); LOBBY and FACE as 0.21's brass buttons in the premium tile's place; the welcome back (daily bonus) in the gold row: 0.21's `ButtonInfoHint` and the day's "1/3" |
| settings, exit | 0.21's `TopButton1`, `TopButton2` | |
| notices under the player panel | 0.21's maintenance label | offline (OFFLINE in red), the replay link, maintenance with its time, admin: each on that label |
| bottom bar | 0.21's bar, friends button, chat tabs, invites | History and notifications on 0.21's Reports button (its other block buttons off, as 0.21 had them) |
| gone | | the knowledge base button (0.21 had none; its link is the old site's) |

The match settings' boxes are now taken when it is made (`MatchMakingSettings.takeBoxes`), so its
texts may come before or after it.

Seen in Ruffle (`srp-026g/scripts/main-screen/shots.sh`, before and after, English, Russian,
Polish, Hungarian, the notices, 2560 wide): `private/renders/ui-021-look/main-screen/`. Ruffle
ignores scale-9 grids: 0.21's stretched buttons (LOBBY, FACE, the settings button under Play) show
there at their own width; the game stretches them. The face picker's harness checks the face button
in its new place (passes).

### The owner's comparisons (decisions 5 and 8)

- **Fonts.** 0.21d's fonts and ours have the same outlines: Calibri 492 of 0.21d's 495 glyphs are
  identical to ours (regular and bold), Arial Black 324 of 324, Tahoma 734 of 735, Open Sans 790 of
  790; ours add the Latin Extended letters (Calibri 1081-1516 glyphs). So in Russian and English the
  two draw the same text; in Polish, Czech, Hungarian, Croatian and Serbian 0.21d's lack letters
  (Polish `ę ą ś ń`, Hungarian `ő ű`, Czech `č ř ě š ž`). `private/renders/ui-021-look/fonts/`:
  the main screen's texts in both, drawn from each movie's glyph outlines. (In the movie a text field
  finds its font by name, so with ours in the movie 0.21's own copies would not be drawn anyway.)
- **The Alt rows.** Two mock-ups of the placement, from 0.21d's own symbols:
  `private/renders/ui-021-look/alt-rows/`: A on 0.21's item card in the middle of the equipment
  screen, B on its hover card by the tile. Built at the equipment step after his pick.
