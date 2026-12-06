# Tech debt

Known shortcuts and special cases to revisit; one bullet each, with where it lives and why it was taken.

- **Golden weapons' silver bonus is a granted modification, not a config default** (2026-10-22):
  special cases in srp (`golden::starting_modifications`, `golden::check`) and
  the lobby (`ItemFactory.startingModifiers` for shop entries and bundle contents), so that it can be
  rerolled and takes a place. See "Tech debt" in [golden_weapons.md](golden_weapons.md).
- **Premium armour's experience and reputation bonuses are granted modifications, not config defaults**
  (2026-10-22): the golden weapons' special cases extended to the four pieces (`like` and `start` in
  `scripts/content-edit/items.tsv`, `golden::check`, the lobby's
  `ItemCopies` and `ItemFactory.BONUS_UI`), so that they can be rerolled. See
  [premium_armour.md](premium_armour.md).
