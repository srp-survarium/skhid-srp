# Weapons' own names

The owner, 2026-12-06: "profiles can be renamed, let's make it so owned weapons can be renamed too";
"it is also visible when looking at other ppl equipments"; "renames should also be searchable
(original name + rename)", "pkp feather", "it is a fuzzy search"; "essentially poorman tag system".

## What the player sees

- An owned weapon's inventory tile has the profiles' rename icon (`BtnRenameProfile`, its art, half
  seen, whole while the tile is pointed at) at the right end of its name bar. Armour, stacks and the
  shop's tiles have none.
- Its click opens the profiles' rename window (`SrvMessageEnterName`): empty, the stock name as its
  hint; a name of 3 to 16 characters, as a kit's. A weapon with a name of its own starts with it, and
  an empty name gives it its stock name again.
- Accept shows the name at once (`lobby-prediction.md`) wherever the lobby shows the weapon: its tile,
  the kit slot, the attachments window's "Installed on", the sell and move boxes, the weight tooltip,
  the card (the name alone: the owner, 2026-12-06, "d is custom name alone"; the stock name stays in
  the rename window's hint and in the search).
- The search finds a weapon by its stock name and its own together: every word typed in either, in
  any order, a part of a word, any script, as the search already matches names (`item-search.md`);
  whole words rank first. One name on several weapons is a tag: "feather" lists them all,
  "pkp feather" the PKP named so.
- A rename srp refuses goes back to the name it had, and the lobby's message box (the one a refused
  nickname shows) says why: `st_srp_weapon_rename_refused`, "Only weapons in your inventory can be
  renamed." (the owner, 2026-12-06: "should be clear ux").
- Another player's information window (the ranking's, a room's, the results screen's) shows the names
  of the weapons in that player's kits.
- Not in a match, the kill feed or anywhere else: the names stay in the lobby.

## Rules (the server's, `session::v026g::item_names`)

- A name is a kit's: trimmed, cut to 63 bytes of UTF-8 on a character (`given_name`, which
  `rename_kit` uses too); there is no other filter on kit names, so none here. Empty: the stock name.
- Only a weapon (`items_rules::is_weapon`, a `wpn_*` item) of the account's inventory; anything else
  is refused (`NotOwnWeapon`): the answer takes the movie's guess back, then `84 49 00
  st_srp_weapon_rename_refused` shows the message box (`show_system_message`'s `debug`).
- Kept per account by item id (`g26_item_names`, schema step 32); a weapon sold or gone takes its
  name with it (the save writes only owned items' names; the lists skip the others).
- Several weapons may share a name.
- No word filter (the owner, 2026-12-06: "no need for name filter"); 3 to 16 characters in the
  window, as a kit's.

## The wire

- Movie to exe: `srp_rename_item(item, name)` through `LocalPlayerProfile.itemCall` (a guessed id
  waits for its buy). Exe to lobby: patch 312's `46 0C <u32 item> <u8 length> <name>`
  (`client_patch.md` 3.136).
- Lobby to movie: ranking rows (`91`) at places of their own, routed by the first row's place
  (`PlayerRanking.fillPlayers` → `ItemNames.take`). A header row, then a row a name: its `nickname`
  the name, its `place` what it names. 254 names a page; a list is taken at its last page.
  - `2 094 000 000`, header `N1;<kind>;<page>;<pages>`: the account's names, all of them, each row's
    place the item id. Kind 0 after a lobby sign-in (and the movie's ask, `3B` at that start, when
    the lobby goes live: a movie started since did not see the sign-in), 1 the answer to one rename,
    done or refused (a refusal's `84 49` follows it), 2 the names changed otherwise (a named weapon sold: sent after an account push
    only when they differ from those the client has).
  - `2 094 000 001`, header `N2;<page>;<pages>`: the names of the weapons in the kits of the `93`
    that follows (sent right before every `93`: `gear.rs`, the results screen's). A `93` names no
    item ids (`results.md`), so each row's place is the kit's index in it and the slot
    (`kit << 8 | slot`). The results screen's kits are the match's; their names are the account's now.
- The movie shows srp's names with the renames it has not answered laid over them, oldest first;
  kind 1 drops the oldest, kind 0 all of them.

## Where it is

- Server: `crates/session/src/v026g/item_names.rs`, `rules::rename_item`, `persist/item_names.rs`;
  `crates/survarium/src/v026g/lobby/item_names.rs` (the rows); `servers/lobby-server/src/v026g/item_names.rs`.
- Exe: `client-patches/rust/patches/src/rename_item.rs` (patch 312), `vostok/lobby_call.rs`.
- Movie: `survarium/item/ItemNames.as` (the state), `InventoryList` (`ownName`, `applyNames`, the
  search, the window), `ItemRendererInv` and `InventoryItem` (the icon and its click),
  `MessageRename` (an accept function, an empty name), `PlayerProfileBase.createItem` and `LobbyMenu` (the information window).
- Checks: the session's and the lobby server's tests (`cargo:session`, `cargo:lobby-server`), the
  patches crate, `scripts/item-names/check.sh` (Ruffle; `tools/check item-names`).
