# Sell duplicates

The owner's rules of 2026-11-14. Code: the lobby movie, `InventoryList.duplicates` / `makeSellDuplicates` /
`sellDuplicates`, `MessageApply` (its `silver` row).

- **Where:** the inventory window's bottom row (the Comparing items band), at its right: the lobby's own
  button (`SrvButtonSkinned`), not in the item row, which is for the item selected (the owner,
  2026-11-14). In the inventory only, not the shop. Greyed when there is nothing to sell or the
  inventory is locked.
- **What it does:** one question: the count of items it sells, and the silver they bring under it as the price windows show it (the game's price label, its silver icon); then one ordinary sale
  (`47 01`) of each duplicate, at the usual price (a quarter of the cost). The server knows no new
  request.
- **A duplicate:** a copy of an item (same dictionary id) whose modifications are not all there,
  once another copy of it has them all (rank 3, its name gold; the owner: "gold means three
  modifiers"). Until then the copies are kept to be combined; after it they are spares ("people who
  got golden gun no longer care about duplicates"). Any item with modifications: weapons, armour,
  gear. The whole inventory, not only the selected item.
- **Never sold:** a copy with all its modifications (different rolls suit different play); a copy a
  loadout uses; a worn cosmetic, an item wearing a cosmetic or a scope; stacks; ammo.
- **Its tip** (the owner, 2026-12-04: "when hovering sell duplicates it should tell sell rules", "in
  plain human terms"): what is sold and kept in four short lines (`st_srp_inventory_sell_duplicates_tip_*`),
  over the button lit or greyed (a `ReasonsTip` holds the button; `ButtonClick` keeps the mouse when
  greyed). "A gold item", the word gold in gold ("just that gold text should be of gold color"):
  each language marks its word `<gold>...</gold>` (the dictionaries' own tag; the check keeps it in every language), drawn in a
  gold item's name colour (`Colors.RANK_3`). Left out: stacks and ammo (no gold copy), a worn cosmetic or scope
  itself, the price (the owner: "not about the button"). Check: `scripts/sell-duplicates/check.sh` (a real pointer, every language).
- **Release:** the lobby movie and its dictionary keys (`st_srp_inventory_sell_duplicates*`): a
  resources.db patch. No server change.
