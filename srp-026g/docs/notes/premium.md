# 0.26g: premium, the shop's offers, daily bonus, tutorial, nickname, autobuy

> **Since 2026-11-09 there is no premium account** (the owner: "let's do the same with premium" as
> with repair, "it should be on by default", "no premium state anywhere should exist", "essentially
> we should just increase numbers premium does"). The rules:
>
> - **Pay**: what premium added, half again of a match's three rows (silver, experience,
>   reputation), is in srp's rates for every account: `pay::MONEY_RATES` 150..220 % -> 225..330 %,
>   `SRP_EXPERIENCE_RATE` default 2 -> 3, `SRP_REPUTATION_RATE` default 120 -> 180. The live server
>   sets none of the three (checked 2026-11-09). The daily bonus and the premium items' bonus are
>   counted from the rows, so they grow with them; the quests' reputation shares the reputation rate
>   and grows too (premium never paid it). A match against bots pays its share of the new rows.
> - **No state**: the account has no premium time (`Account::premium_until` is gone; the
>   `g26_accounts.premium_until` column stays in the schema unused, dropped with the gold column);
>   a new account gets no premium days (`new-account.tsv`); the admin page has no premium hours.
> - **Nothing sells or offers it**: the shop's records (0x95) are the seven item bundles only (the
>   premium-time bundles 1..7 are no record); `47 02` of a premium time is refused
>   (`st_cannot_buy_item`); `A8` / `A9` are never sent and `47 05` / `47 06` are not read;
>   `SRP_PREMIUM_PRICES`, `SRP_PREMIUM_DISCOUNT` and `SRP_PREMIUM_OFFER_SECONDS` are gone.
> - **The wire**: `94` lists no service; every kit goes out as state 0 (never 2); the results
>   screen's premium bonus block goes out empty and its premium drop part is 0.
> - **The lobby movie** shows no premium anywhere: no premium button, timer, offer or discount
>   window, no premium row or "activate premium" button on the results screen (whose totals are the
>   rows, the daily and the items blocks), no premium-only kit; the HUD's pregame "premium players"
>   box is gone.
> - **Kept**: premium items (decals, camouflages) are items and stay. The golden weapons and the
>   premium armour are gone ([golden_weapons.md](golden_weapons.md)), the bundles too (below).
> - Release: no compensation; an account with premium time left loses nothing it was paid (every
>   account is now paid as premium was). Replays are not affected (pay is not the simulation).
>
> The rest of this note is the client's reading as it was found.

> **Since 2026-11-08 there is no gold** ([silver-only.md](silver-only.md)): every gold price and
> amount below is paid or given in silver at 100 silver a gold, the shop's records carry money type 0,
> and the exchange is gone. What follows is the client's reading as it was found.

Version scope: client **0.26g build 2777**. Read from the exe (VAs of that build), the decompiled `lobby_menu.swf` (class names given) and the game's data, 2026-10-12. Nothing here was tried against a running client. Tags: **PROVEN** (read at the place named), **LIKELY**, **GUESS**, **[srp]** = srp's own choice where the client does not say.

Code: `crates/survarium/src/v026g/{shop_offers,awards}.rs`, `crates/session/src/v026g/{premium,bonus,tutorial,names,autobuy,notices,extras}.rs`, `servers/lobby-server/src/v026g/shop.rs`.

## The bundles: gone (2026-12-04)

The owner: "we need to also get rid of sellable bundles". srp sends 0x95 with no record and refuses
every `47 02` (`st_cannot_buy_item`). A bundle was never an item: buying one put its contents into
the inventory, so no account holds one. What they held and cost, and how each content is sold now
(the owner: "if something is not sellable, we should sell it for the normal silver price from that
bundle", "if a bundle contains body/legs the price is split"):

| bundle (id, silver) | held | now |
|---|---|---|
| Bandit (8, 200,000) | Bandit jacket and trousers (premium copies), Uzi (premium copy), 2000 × 9x19 | the copies are retired: the plain jacket and trousers (Black Market, 9,450 / 4,730), the Uzi and the rounds, as sold before |
| AK-74N (9, 150,000) | AK-74N (premium copy), 2000 × 5.45 7N6M | the plain AK-74N, sold one by one at 150,000 as before |
| Lancaster (10, 30,000) | MP-27M (premium copy), 1000 × 12x70 buckshot | the plain MP-27M, as sold before |
| SR-3M (11, 500,000) | SR-3M golden copy (own camouflage, kept), 2000 × SP-6 | the golden copy one by one at its own price, 250,000 |
| Vityaz (12, 70,000) | Vityaz (premium copy), 2000 × 9x19 | the plain Vityaz, as sold before |
| VSS (13, 500,000) | VSS (premium copy), 1000 × SP-5 | the plain VSS, sold by no shop until now: everyone at its own price, 112,000 (`shop.tsv`) |
| Survivor (14, 200,000) | Survivor jacket and trousers (premium copies), Kiparis (premium copy), 1000 × 9x18 | the plain jacket and trousers, one by one at the bundle's 200,000 split by their prices (475,000 : 238,000): 133,200 and 66,800 (`items.tsv`); the Kiparis and the rounds as sold before |

## 1. The shop record of 0x95 (corrects lobby.md §2.18)

Record 0xD0 bytes, reader of the UI 0x227F60. PROVEN:

| off | use |
|---|---|
| +0x00 u32 | id: what `47 02` / `47 05` / `47 06` send back |
| +0x04 u32 | **a bundle id of `shop_bundles_dict`**: 0x2CAC10 looks the bundle's config up by it (name, description, icon) and the result is used unchecked. So every record is one of the dictionary's 14 bundles |
| +0x0C u32 | kind: 0 = premium time (an entry of `root.set_premium_store`), 1 = a bundle (`root.setup_bundle_data`), anything else is skipped |
| +0x10 u32 | price |
| +0x14 u8 | item count, at most 5 |
| +0x18 + j·0x24 | item: +0x00 dict id, +0x0C amount, +0x04 / +0x14 / +0x18 three u32 of the discount label, +0x1C u32 (== 1: counted for the label), +0x20 u32 (== 0: an inventory item, listed as the bundle's content) |
| +0xCC u32 | money type: 1 = gold (`isPremium` in the lobby) |

- The discount label of a premium entry (0x228280): `sum` = Σ over items with +0x1C == 1 of `trunc(item[+0x14] / item[+0x18] * item[+0x04])`; shown as `"%d%%"` of `(price - sum) / sum * 100` when that is above 0. What the original server put there is not known. **[srp]** sends premium entries with no items: no label.
- `LobbyMenu.set_premium_store` reverses the list, so srp sends the longest time first and the window shows the shortest first.
- A bundle's contents shown: `InventoryList.setupBundleData` makes an item of each dict id (an unknown one is the usual NULL dictionary entry).

**What the 14 bundles are** (PROVEN, the localization's own texts): ids 1..7 premium time: 3 days "(72 hours)", a week, a month "(30 days)", 3 months "(90 days)", 6 months "(180 days)", a year "(365 days)", a day "(24 hours)". Ids 8..14, by their descriptions: Bandit (jacket, pants, enhanced Uzi, 2000 × 9x19 Parabellum), AK-74N (2000 × 5.45x39 7N6M), MP-27M Lancaster (1000 × 12x70 buckshot), SR-3M Vikhr (2000 × SP-6), PP-19-01 Vityaz (2000 × 9x19), VSS (1000 × SP-5), Survivor (jacket, pants, improved Kiparis, 1000 × 9x18 PM). That "improved" means the dictionary's `*_premium` copies is LIKELY. Their weapons are golden weapons ([golden_weapons.md](golden_weapons.md)), the Bandit and Survivor jackets and pants premium armour ([premium_armour.md](premium_armour.md)): srp gives them their bonuses as modifications of their own.

**Prices are not in the client.** From the sources of the time (`progression_sources.md` §6; changed 2026-10-12):
- Bundles, PROVEN (the wiki's `Bundles` page of 2015-01-22, revision 7866, 0.26h): AK-74N 1,500, Bandit 2,000, Survivor 2,000, MP-27M Lancaster 300, Vityaz 700, SR-3M Vikhr 5,000, VSS Vintorez 5,000 gold (`shop_offers.rs`; `Bundle::silver` since gold went, 2026-11-08). Until 2026-10-12 srp charged the premium copies' `base_cost` (1,200 / 1,500 / 1,500 / 500 / 1,000 / 2,500 / 2,500); that `base_cost` is still what the lobby shows for selling such an item back.
- Premium for 90 days: 2,500 gold, LIKELY (official sale news of January 2015: three months at 40 % off save $10, so $25; 1,000 gold was $10).
- The other premium times are srp's own choice (0.21d srp's; no source found; the owner confirmed them 2026-10-12): 250 a day, 600 for 3 days, 1,200 a week, 3,000 a month, 13,500 for 6 months, 24,000 a year (`SRP_PREMIUM_PRICES`). So 90 days cost less than 30 by default.

**Premium items one by one** [srp]: a 0x95 record cannot be a single item, so every premium item with a price that no bundle holds (vouchers, premium camouflages and decals, the AK-74N) is in the price list 0x8A under seller 0 at its gold `base_cost`; `47 00` for one takes gold. The lobby's shop list takes any category from 0x8A and its buy dialog pays gold for a premium item (`MessageAsk`: `_money_type = isPremium`). PROVEN for the window.

**Not sold: the Russian and Belarusian flags and coats of arms, the flag of the USSR and the red star** (the owner's decision, 2026-10-18; `scripts/content-edit/shop.tsv` `not_sold`):
- `decals_4_1` (dict 266) Flag of USSR, `decals_4_2` (267) Flag of Russia, `decals_4_4` (269) Flag of Belarus, `decals_5_1` (282) Red star, `decals_5_2` (283) Coat of arms of Russia, `decals_5_4` (285) Coat of arms of Belarus: premium decals, 300 gold each until then.
- In no price record (0x8A), silver or gold; a `47 00` for one is refused (`st_cannot_buy_item`).
- The Russian and Belarusian ones: found by name in all six localizations of stock 0.26g with patches 12..=20 and checked against their icons; nothing else names Russia or Belarus. The two Soviet ones: the owner's word. The coat of arms of Lithuania (`decals_5_7`, the Vytis) stays on sale, the owner's word too.
- They drop nowhere (`drop_weight` 0) and are in no bundle.
- srp leaves owned copies alone: they are still worn and sold back like any decal. The owner removes them from accounts by hand (`g26_items` rows by `dict_id`, and the `upgrades` entries of other items that name them).

**The third kit is not premium's in srp** (the owner's choice, 2026-10-17): every account uses all three kits, premium or not, and no kit is sent with the client's premium state 2 (`Account::kit_usable`; lobby.md §2.5). The client locks a kit only by that state (`ProfileSelector.setupProfiles`, `LobbyMenu.onProfileContextMenu`: the buy-premium box opens for a state-2 tab), not by the account's premium. The original game's third kit was premium's (PN 0.26g, `progression_sources.md`). Premium's other benefits are unchanged. OPEN: the client's premium windows (`MessagePremium`, `MessagePremiumDiscount`) still list `st_premium_bonus_profile` ("Профиль экипировки", an equipment profile) among premium's bonuses; that text is the game's localization in `resources.db`, which a server change does not reach.

**Gold has no real-money source in srp**: level rewards, a new account's 150 (`no-tutorial.md`), the daily bonus (50 a week), drops, the operator's web page.

## 2. Buying: requests and answers

| request | meaning (PROVEN in the UI) | srp's answer |
|---|---|---|
| `47 02 <id> 0 0.0` | `accept_premium(id)` (the premium window) or `buy_shop_item(uid)` (a bundle) | `83 47 02`, `94`, `89`, `87`, `8B` |
| `47 02 <id> <match> 0.0` | `accept_premium_victory_screen(id, matchId)`: the results screen's button | the same, then the match's premium half (`rewards::Results::claim_premium`): `89 87 8B 8C 8E` and notices |
| `47 05 <id> <f32 discount> <money> <exp> <rep> <u8 faction>` | `accept_premium_with_bonuses` (`MessagePostPremium`), the answer to `A8` | `83 47 05`, then as above. The amounts are the client's echo; the server gives its own |
| `47 06 <id> <f32 discount>` | `accept_premium_with_discount` (`MessagePremiumDiscount`), the answer to `A9`; closing the window sends id −1, discount −1 | `83 47 02` and the pushes; nothing for −1 |
| `46 04 <item>` | `item_use`: sent only for a voucher of type 3 (`usable = category == 27 && (type == 3 \|\| type == 0)`; type 0, the rename voucher, opens the rename window instead). [srp] Not read since the vouchers but the drop card are gone (silver-only.md): refused | (was `83 46 04 <item>`: the client takes one off its copy) |

- `83 47 02` and `83 47 04` read nothing; `83 47 05` shows the lobby's "premium activated" notice with the three amounts of the last `A8` (`LobbyMenu.add_important_message`, its type 7). After none of them does the client ask for anything, so `94` is pushed.
- **`A8`** (0x274FF8 → 0x28A400, PROVEN; corrects social.md §5): `u32 premium seconds` (÷ 3600 → `hours`, which the window does not use), `u32 money`, `u32 experience`, `u32 reputation`, `u32 time left` (seconds, counted down on the premium button), `f32 discount`. The client lists every kind-0 record at `floor(price * (1 - discount) + 0.5)` (`root.set_premium_discount_store`) and opens `root.show_premium_post_reward(money, exp, rep, hours, timeLeft, discount, faction)`. The window preselects the fourth entry.
- **`A9`** (0x274FBA → 0x28AB20): `f32 discount`; the same list, and `value_old = floor(value / (1 - discount))` in the lobby: a discount of 1 divides by zero.
- When the original server sent `A8` / `A9` is not known. **[srp]**: only when the operator sets `SRP_PREMIUM_DISCOUNT` (percent, 0..90, default 0): `A9` after the sign-in of an account without premium, `A8` with the results of a match whose premium half was not paid, standing for `SRP_PREMIUM_OFFER_SECONDS` (3600).
- The one-day voucher's time was its config's `ttl_in_hours: 24` (the voucher is gone, silver-only.md).

## 3. Autobuy: always on, no setting (corrects lobby.md §2.7, lobby_requests.md `49 01`)

The owner, 2026-11-10: "internally autobuy is always on". The stock kit window had two boxes, and `49 01 <u8>` carried their state: **0 neither, 1 autobuy, 2 auto-repair, 3 both** (PROVEN in the stock UI). The same number is the byte after the active kit in `87` and the byte of `83 49 01`, which the client stores (lc+0x1EA974) and hands to `root.set_autobuy` (0x227760); nothing else in the exe reads it (its only references are the two stores, 0x2702CB and 0x275CC7).

- **Auto-repair is gone** (the owner, 2026-10-23: wear is gone; no repair at all since 2026-11-08). The results screen's "Repair cost" row stays hidden.
- **Autobuy has no box and no setting**; it works for every account.
  - **After a match** (`session::v026g::autobuy`): what the match used is taken off the stacks (the player's block of the last trusted snapshot when the match server read it, held to what the counters and the kit allow; else the bullets counter for a kit with one kind of ammo; `SRP_AMMO_USE=off` takes nothing) and bought back in whole steps of the shop (a clip of ammo, one of anything else) at the shop's price, from the silver the account has then, the match's pay included.
  - **Too little silver:** it buys the whole steps the silver pays for, item by item in the order they were used, and the rest stays used up (the stack shrinks; a stack at 0 leaves the stash and its slot). With no silver nothing is bought. No debt, no notice beyond the results screen's rows.
  - **What the account may not buy** (an item of a seller whose level it lacks) is not bought.
  - **For nothing:** a stack the game prices at nothing (the starting pistol's ammo) is refilled without silver.
  - **The results screen** lists the silver spent ("Spent", "Ammunition", "Special equipment"), from the three lists that end `89` (the third, repairs, always empty); its money total is net of them.
- **The lobby:** the box is gone from the character panel. The original movie's graphics still place it and the auto-repair box, so `LocalPlayerProfile.init` hides both (their fields stay for the placed instances); the Regeneration box has their place ([regeneration-box.md](regeneration-box.md)). `LobbyMenu.set_autobuy` stays as the exe's call and does nothing. The ammo window no longer sets `auto_buy` on its moves and `fill_auto_buy_items` is out: the exe has neither string, so it never read the one or called the other, and ticked or not the lobby behaved the same but for the box.
- **The exe** is unchanged; `autobuy_changed` (0x288CD0, the sender of `49 01`) has no caller in the movie now, so the request is never sent.
- **The server:** `87` carries 1 (autobuy on, no repair), as it did for an account with the box ticked. No `49 01` (`ClientMessage::SetAutobuy` is out; such a request would be logged as unread, as any unknown one) and no `83 49 01`. `Account::autobuy` is out.
- **Stored data:** the column `g26_accounts.autobuy` stays in the schema with what each account had; it is neither read nor updated, and a new account's row gets 0 (as `premium_money`, `g26_extras.auto_repair`). An account that had unticked the box is bought for again.

## 4. The daily bonus (`99`, adds to results.md §4.1)

The game's own texts: "Play everyday and get x2 experience and reputation for the first three victories", "On 7th day you will get" the reward, "Complete". The window shows 7 days with a progress of 3 each; a day before the current one is shown done (`LobbyMenu.show_daily_reward_window`); the status bar shows the current day's progress. PROVEN. The reward came from the data's `daily_bonus_drop` table (always 50 gold); [srp, the owner's of 2026-11-08] there is none now: `99` carries silver x 0, the run of days and the doubled victories stay (silver-only.md, `session::v026g::bonus`).

[srp]: a day is a UTC day; the run grows by one on the first day after the last day the account was seen (sign-in or a finished match), a missed day or the day after the seventh starts a new run; the run is complete with the seventh day's third victory (no reward); a victory counts when the team won and the player stayed; the first three of a day pay the match's experience and reputation once more (the results screen's "daily" block, bytes 100 = "+100%"). `99` goes out at every sign-in (its window opened once a day), after a match's results, and for `43 00`.

## 5. The tutorial (`9D`, corrects lobby.md §2.21)

`9D`: `bool show, u32 a, u32 b`. With `show`, the tutorial leaves its disabled state by `a` (0x283190, PROVEN): bit 0 clear → `tutorial_state_choose_nickname`; bit 0 set → `tutorial_state_click_inventory` (`b` == 0) or `tutorial_state_equip_drop` (`b` != 0); `a & 0x22` → `default_state`.

**Bit n of `a` is the step n the client reports with `4B 01 <n>`** (PROVEN: step 3 / bit 3 the "prepare to battle" notes 0x2832EF / 0x2833F1, step 2 / bit 2 the "items" notes, step 4 / bit 4 the match's own tutorial 0x24921D / 0x27AE46, step 1 / bit 1 where the tutorial ends 0x21D461 / 0x28E9AD). Bit 0 = a nickname chosen, bit 5 = skipped (`4B 02`): LIKELY.

The awards are the game's `gameplay/awards/unique_awards.options` (PROVEN data; answers data.md question 8: `type` is the lobby's `Reward` constant, 0 experience, 1 reputation, 2 money; for money `param` 0 silver, 1 gold, LIKELY): `tutorial_completed` 1000 silver + 250 experience (step 1), `survival_item_notes_completed` 25 gold (step 2), `survival_prepare_to_battle_notes_completed` 25 gold (step 3), `game_world_tutorial_completed` 50 gold (step 4), `tutorial_change_name` nothing. That the server paid them for these steps is LIKELY.

[srp] **No tutorial since 2026-10-19 (the owner's):** it took a new player through Play into a match, and with rooms nobody is sent into a match they did not choose. Every `9D` has `a` = 0x3F, every step done (`session::v026g::tutorial::ALL_DONE`): `a & 0x22` puts the lobby in `default_state`, bit 4 skips the match's own tutorial, bits 2 and 3 hide the notes' rewards; `b` = 1. The sign-in's has `show` on, the ranking's recounts off. A step a client sends anyway (`4B`, `46 0A`) is not answered. **A new account starts with** (at its first sign-in, before its client hears of it: no window) 15 000 silver, 150 gold, a month (30 days) of premium, the steps' 250 experience (read from the awards file), 1000 rounds of every ammo, the Scavengers at level 5 and three worn starter kits (`no-tutorial.md`); its quests are the Scavengers' (the tutorial ended in `state_choose_faction`; never neutral). A player counts as new for the first match's drop table while it has no more experience than that. The video link (`9E`) stays hidden. §5.1 and §5.2 are what the tutorial was, kept as knowledge of the client.

### 5.1 The lobby tutorial's states, and the one step the server has a part in (2026-10-12)

The tutorial is a state machine in the exe (state objects 0x2A4240..0x2A5320; each has a name, an enter function and up to two `{UI event, next state}` pairs at +0x30). Entering a state (0x2A3EA0) calls `root.clean_highlight` and **clears every UI handler of the lobby** (0x281580: 112 slots of 0x20 bytes at lobby_menu+0x1C00, in the order of the name table 0x9C56C8), then switches on only the ones the state names (0x219470, which copies a default from lobby_menu+0..0xE00). `root.show_slide(text1, text2, closable)` (0x22A350) puts a sheet over the stage and makes the highlight layer the modal clip (`LobbyMenu.show_slide`: `tutorBack`, `FocusManager.setModalClip`). So in a tutorial state **only what the state highlights can be clicked or dragged** (`highlight_element` / `enable_element` -> `InteractiveObjectEx.setTopmostLevel`), besides "Skip tutorial". All PROVEN from the exe and the lobby SWF.

| state (enter) | what it does | leaves on |
|---|---|---|
| `tutorial_state_choose_nickname` 0x2A43C0 | `root.show_tutorial_choose_name_message` | `tutorial_nickname_ok_clicked` -> click_inventory |
| `tutorial_state_click_inventory` 0x2A44E0 | slide `st_tutorial_click_inventory_message_1/_2`; highlights `root.topMenu.inventoryTab` | `subsystem_activated` -> choose_wpn |
| `tutorial_state_choose_wpn` 0x2A45D0 | slide `st_tutorial_choose_wpn_message_1/_2`; **sends `49 02 <active kit>` and `46 0A`**; registers 0x283470 for `inventory_content_filled` (slot 63, +0x23E0) | `handle_drag_start` -> drag_wpn |
| `tutorial_state_choose_wpn_no_check` 0x2A4840 | the same step without the two requests: calls `root.highlight_inventory_items([106, 107])` itself | `handle_drag_start` -> drag_wpn |
| `tutorial_state_drag_wpn` 0x2A4730 | highlights and enables `root.player_profile.paperDoll.getSlotAt(7)` (weapon slot 1); filters `relocate_item` (0x2A3F70: only a list with dict 106 or 107 reaches the real 0x288D60) and `apply_profile_items` | `relocate_item` -> click_ammo; `handle_drag_end` -> choose_wpn_no_check |
| `tutorial_state_click_ammo` 0x2A4940 | slide `st_tutorial_click_ammo_message_1`; highlights `root.player_profile.btnShowAmmo` | `ammo_container_showed` -> choose_ammo |
| `tutorial_state_choose_ammo` 0x2A4A20 | slide `st_tutorial_choose_ammo_message_1/_2`; highlights `root.ammoShare.getAmmoRenderer(..)`; **sends a `46 00` itself** (0x2A4BB9): the stack in slot 8 of the active kit `{id, dict, src 8, dst 100, its count, 1000}` then `{id, dict, src 100, dst 8, clip_size (twice that for dict 50, the 7.62x25), 1000}` | `ammo_count_updated` -> apply_ammo |
| `tutorial_state_apply_ammo` 0x2A4C40 | slide `st_tutorial_apply_ammo_message_1`; highlights `btnShowAmmo`, `btnSetAmmo` | `apply_profile_items` -> press_play |
| `tutorial_state_press_play` 0x2A4D40 | `root.remove_items_filter`; slide `st_tutorial_press_play_message_1`; highlights the play and the notes buttons; leaves a squad (`4A 01` / `4A 04`) | `play_button_clicked` -> disabled_state |
| `tutorial_state_equip_drop` 0x2A4F70 | after the first match (`9D`'s `b` != 0): slide `st_tutorial_equip_drop_message_1/_2`, the quests button | `subsystem_activated` -> choose_faction |
| `tutorial_state_choose_faction` 0x2A50F0 | the two faction buttons | `change_quest_faction` -> default_state; then `root.show_tutorial_complete_message` and **`4B 01 01`** (0x2A52BE) |
| `state_choose_faction` 0x2A5320 | where "Skip tutorial" goes for an account with no quest faction | `change_quest_faction` -> default_state |
| `default_state` 0x2A4240 | every handler back (0x281480), `root.close_slide` | - |

**Why no weapon could be dragged (PROVEN).** `inventory_content_filled` is in the handler table but **nothing in the lobby SWF calls it**: the exe raises it itself at the end of `setup_inventory_data` (0x288520 @0x2886F5), which runs when an `89` is read (0x274C45 -> 0x21D720, case 0x89 -> 0x21D822). The callback 0x283470 then calls `root.highlight_inventory_items([0x6A, 0x6B])` (0x22A840): the PPSh-41 (dict 106) and the Mosin carbine (dict 107), found by dict id (`InventoryList.filterItems`, `getItemRenderer`), filtered into the list and raised above the sheet. **So after `46 0A` the client waits for an `89`.** srp answered `49 02` with `83` and `46 0A` with nothing (packet log of the session: `49 02` + `46 0A` in, `83` out, then only keep-alives until `4B 02`): the two weapons stayed under the sheet, with every other handler off. The items themselves were right (dict 106 and 107 owned, not locked: `InventoryItem.handleDragEnabling` needs only `descriptor` != 200 / 300, `repairTime` 0).

**Read from the exe only:**
- `relocate_item` (0x288D60) adds the ammo moves itself when a weapon is put on (0x289DD0..0x28A1E6: the first owned stacks that pair with the kit's weapons, `count = bags / required_bags x clip_size`, into slots 8 and 9). `choose_ammo` then reads the stack of **slot 8 without a check** (0x2A4AA2: index 0xFFFF for an empty slot, read 0xB4 x 0xFFFF past the item table): if slot 8 were empty there the client would LIKELY crash.

### 5.2 "Skip tutorial" (`skip_tutorial` 0x28CCB0 -> 0x281660)

PROVEN: the state becomes `state_choose_faction` when the account has no quest faction (lc+0x1EA998 == 0), else `default_state`, and `4B 02` is sent. Entering either removes the highlights; `default_state` (after the faction is chosen) brings every handler back and closes the slide, which removes the sheet and the modal clip (`LobbyMenu.onSlideClose`). **Everything is usable after it** (seen live 2026-10-12: skip, then the faction choice `4B 00`, answered). One leftover is possible: `root.remove_items_filter` is called only by `press_play`, so a skip between the weapons' highlight and that step leaves the inventory list filtered to the two weapons until the client restarts [LIKELY; not seen: in the live session the highlight never came].

## 6. A nickname change

`49 03 <name>` → `83 49 03 <name> <ok> [reason]`. `49 04 <name> <u32>`: the u32 is the rename voucher's item id, or 0 to pay gold (`MessageEnterName`: `radioButtonPremium.selected ? 0 : voucherId`; PROVEN). The gold price is 0x8D's fourth value. Answer `83 49 04 <voucher or 0>`, then `8F` with the new name.

[srp]: an account signs in with its login and is shown by its name; a rename changes the name only. A new name must pass the name rules, be shown by no other account and be no other account's login. Paid in silver only (the rename voucher is gone; the u32 is not kept, the answer says 0): `SRP_RENAME_COST`, default 25,000 (the voucher's 250 gold in silver). (Two accounts registered as `a@x` and `a@y` are both shown as `a`, as in 0.21d: only a rename is checked.)

## 7. The level notice: important message type 14 (corrects social.md §1.4)

0x226B5B: the text is four bracketed numbers, read in this order by 0x227120: **`[skill_level][reward_type][reward_id][reward_amount]`** (PROVEN). The lobby shows "Level N achieved" with `reward_amount` of money and one skill point; `reward_id` 0 is silver, else gold (`MessagePlayerRank`). `reward_type` is read by nothing of that window; srp sends the same number as `reward_id` (GUESS). srp sends one for each level a match or a claimed premium half reached. Other types: 1 and 4 were sent already; 5 shows nothing; 6 (item repaired) is the items work's; 13 (referral) has no rule in srp.

## 8. Settings

| variable | default | |
|---|---|---|
| `SRP_PREMIUM_PRICES` | gone with premium (2026-11-09); was `10000,20000,40000,100000,250000,450000,800000` (the gold prices of 2026-10-12 times 100; gold is gone, 2026-11-08) | silver for a day, 3 days, a week, a month, 3, 6 months, a year |
| `SRP_PREMIUM_DISCOUNT` | gone with premium (2026-11-09); was 0 | percent off premium time, offered by `A9` / `A8`; 0 offers none |
| `SRP_PREMIUM_OFFER_SECONDS` | gone with premium (2026-11-09); was 3600 | how long the offer after a match stands |
| `SRP_RENAME_COST` | 25000 | silver for a nickname change |
| `SRP_AMMO_USE` | on | `off`: a match takes nothing off the stacks |

## 9. Open

- Everything above against a live client.
- The original prices, the discount label's item fields, when `A8` / `A9` were sent.
- `9D`'s `b`; bits 0 and 5 of `a`.
- `42 00 <drop>` is not answered, on purpose: the client sends it only after a chat line srp never sends, and nothing waits for the answer (results.md §5.3).
- A premium account running out while its player is in the lobby is noticed at the next push of the account, not at the minute it ends.
