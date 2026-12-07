# Equipment's and loadouts' own names

The owner, 2026-12-06: "profiles can be renamed, let's make it so owned weapons can be renamed too";
"it is also visible when looking at other ppl equipments"; "renames should also be searchable
(original name + rename)", "pkp feather", "it is a fuzzy search"; "essentially poorman tag system".
2026-12-07: "let's also add the ability to rename equipment and loadouts".

## What can be named

- **Every owned weapon and piece of armour**: helmet, mask, body armour, gear (backpacks and oxygen
  tanks), trousers, gloves, boots. The kinds are the game data's item categories
  (`items_dict.item_category`: the weapons' 8 and 13 to 17, the armour's 1 to 7), each one owned
  item (`session::v026g::item_names::Renamable`; the movie's `ItemNames.renamable`, by the same
  groups).
- **Not**: stacks (ammo, medicines, traps, grenades, artefacts, which are stacks since 0.26g, money,
  vouchers): a count of a kind, not a thing of its own; attachments, camouflages and decals: parts
  of another item, named where they sit. There are no artefact containers as items: Artifact
  Container is a kit's perk slot (`artefact-skills.md`).
- **The five loadouts** (the kit presets, `presets.md`): each "Loadout N" until named. The stock
  protocol has no loadouts (they are srp's), so no stock name to reuse; srp keeps them.

## What the player sees

- An owned weapon's or armour's inventory tile has the profiles' rename icon (`BtnRenameProfile`,
  its art, half seen, whole while the tile is pointed at) at the right end of its name bar. Stacks
  and the shop's tiles have none.
- Each row of the loadout list (the Character panel's title opens it) has the same icon's pencil in
  one column for every row, after the names' column (230 px; a longer name is cut with "…"),
  centred on the name's text, in the lists' grey and light while the row is pointed at (the owner,
  2026-12-07: aligned, more visible). A click on the pencil renames; a click elsewhere on the row
  chooses the loadout, as before.
- Its click opens the profiles' rename window (`SrvMessageEnterName`): empty, the stock name as its
  hint ("Loadout 3" for a loadout); a name of 3 to 16 characters, as a kit's. An item or loadout
  with a name of its own starts with it, and an empty name gives it its stock name again.
- Accept shows the name at once (`lobby-prediction.md`).
  - An item: wherever the lobby shows it: its tile, the kit slot, the attachments window's
    "Installed on", the sell and move boxes, the weight tooltip, the card (the name alone: the
    owner, 2026-12-06, "d is custom name alone"; the stock name stays in the rename window's hint
    and in the search).
  - A loadout: wherever the lobby names it: the panel's title, the list, the sale's question ("Used
    in Loadout 2 and Snipers. Sell anyway?", `st_srp_loadout_sell_used`), the join popup's lines
    (`st_srp_rooms_offer_*`).
- The search finds an item by its stock name and its own together: every word typed in either, in
  any order, a part of a word, any script, as the search already matches names (`item-search.md`);
  whole words rank first. One name on several items is a tag: "feather" lists them all,
  "pkp feather" the PKP named so.
- A rename srp refuses goes back to the name it had, and the lobby's message box (the one a refused
  nickname shows) says why: `st_srp_item_rename_refused`, "Only items in your inventory can be
  renamed." (the owner, 2026-12-06: "should be clear ux"). A loadout's rename is never refused.
- Another player's information window (the ranking's, a room's, the results screen's) shows the names
  of the items in that player's kits.
- Not in a match, the kill feed or anywhere else: the names stay in the lobby.

## Rules (the server's, `session::v026g::item_names`)

- A name is a kit's: trimmed, cut to 63 bytes of UTF-8 on a character (`given_name`, which
  `rename_kit` uses too); there is no other filter on kit names, so none here. Empty: the stock name.
- An item: only an item of a renamable kind (`Renamable::of`, by its category, never a stack) of
  the account's inventory; anything else is refused (`NotRenamable`): the answer takes the movie's
  guess back, then `84 49 00 st_srp_item_rename_refused` shows the message box
  (`show_system_message`'s `debug`).
- A loadout: any of the five (`Loadout`, 1 to 5, parsed with the request).
- Kept per account: an item's by item id (`g26_item_names`, schema step 32); an item sold or gone
  takes its name with it (the save writes only owned items' names; the lists skip the others). A
  loadout's by its number (`g26_loadout_names`, schema step 34).
- Several items may share a name, and several loadouts.
- No word filter (the owner, 2026-12-06: "no need for name filter"); 3 to 16 characters in the
  window, as a kit's.

## The wire

- Movie to exe: `srp_rename_item(item, name)` through `LocalPlayerProfile.itemCall` (a guessed id
  waits for its buy); `srp_rename_loadout(loadout, name)`. Exe to lobby: patch 312's
  `46 0C <u32 item> <u8 length> <name>` and `46 0D <u32 loadout> <u8 length> <name>`
  (`client_patch.md` 3.136).
- Lobby to movie: ranking rows (`91`) at places of their own, routed by the first row's place
  (`PlayerRanking.fillPlayers` → `ItemNames.take`). A header row, then a row a name: its `nickname`
  the name, its `place` what it names. 254 names a page; a list is taken at its last page.
  - `2 094 000 000`, header `N1;<kind>;<page>;<pages>`: the account's item names, all of them, each
    row's place the item id. Kind 0 after a lobby sign-in (and the movie's ask, `3B` at that start,
    when the lobby goes live: a movie started since did not see the sign-in), 1 the answer to one
    item rename, done or refused (a refusal's `84 49` follows it), 2 the names changed otherwise (a
    named item sold: sent after an account push only when they differ from those the client has).
  - `2 094 000 001`, header `N2;<page>;<pages>`: the names of the items in the kits of the `93`
    that follows (sent right before every `93`: `gear.rs`, the results screen's). A `93` names no
    item ids (`results.md`), so each row's place is the kit's index in it and the slot
    (`kit << 8 | slot`). The results screen's kits are the match's; their names are the account's now.
  - `2 094 000 002`, header `N3;<kind>;<page>;<pages>`: the account's loadouts' names, each row's
    place the loadout (1 to 5); a loadout without a row is "Loadout N". Kind 0 with `N1`'s (the
    sign-in, the movie's ask), 1 the answer to one loadout rename.
- The movie shows srp's names with the renames it has not answered laid over them, oldest first,
  items and loadouts each a list of its own; kind 1 drops the list's oldest, kind 0 all of them.

## Where it is

- Server: `crates/session/src/v026g/item_names.rs` (`Renamable`, `ItemNames`, `LoadoutNames`),
  `rules::rename_item`, `rules::rename_loadout`, `persist/item_names.rs`;
  `crates/survarium/src/v026g/lobby/item_names.rs` (the rows), `lobby/presets.rs` (`Loadout`),
  `lobby/requests.rs` (`46 0C`, `46 0D`); `servers/lobby-server/src/v026g/item_names.rs`.
- Exe: `client-patches/rust/patches/src/rename_item.rs` (patch 312), `vostok/lobby_call.rs`.
- Movie: `survarium/item/ItemNames.as` (the state), `InventoryList` (`ownName`, `applyNames`, the
  search, the window), `ItemRendererInv` and `InventoryItem` (the icon and its click),
  `LocalPlayerProfile` (the loadout list's icons, `loadoutName`, the window), `RoomsWindow` (the
  join popup), `MessageRename` (an accept function, an empty name), `PlayerProfileBase.createItem`
  and `LobbyMenu` (the information window).
- Checks: the session's and the lobby server's tests (`cargo:session`, `cargo:lobby-server`), the
  survarium crate's wire tests, the patches crate, `scripts/item-names/check.sh` (Ruffle;
  `tools/check item-names`).
