# A decal on a helmet

The owner, 2026-12-17: "implement a feature which allows single decal on helmet".

- **Who:** every item of the helmet slot (type `arm_hlmt`, 32 configs) but the Duty and Freedom
  exoskeleton helmets. Masks take none.
- **How many:** one, in upgrade slot 0. The server refuses slot 1 on a helmet
  (`modifications::HELMET_DECAL_SLOTS`), the lobby's window shows one slot (`UpgradeWindow.as`,
  `HELMET_DECALS`). The game itself would show two for `decal_available` (`and esi, 2`, 0x2877A6).
- **The data** (`scripts/content-edit/helmet-decals-1.json`): `parameters/decal_available` true and an
  empty `data/decals`, as a stock vest has. A decal's modification appends its texture and place to
  the table; the character's cook bakes whatever the table holds into the piece's first surface
  (`part_name`), `additional_models` (a visor's glass, a feather, a neck) take none
  (`stk2-outfits.md`, Decals).
- **The same decal on a vest, trousers, a weapon and a helmet at once:** as any cosmetic, each item
  its own record and place (`items.md` 6).
- **A helmet with two forms** (the Keeper helmet's visor): the item's records stay with it; each
  form bakes on its own model.
- **Why not the exoskeleton helmets:** both models are named `duty_03_head` (in two folders), and
  the game names an item's baked textures after the model's file name: with the same decal at the
  same place one suit's helmet would wear the other's textures. They need a model file name of their
  own first, as the bodies got (pack `exo-decals@1`).
- **The editor** (exe patch 412, `helmet_decal.rs`; client_patch.md 3.152). The stock editor knows
  two surfaces: the part record of the trousers (profile +460Bh) when the host is the shown kit's
  trousers (slot 4), else the vest's (+4609h); the part records are a byte a worn piece at profile
  +4608h in the cook's order (0xA79870: gloves, vest, boots, trousers, helmet, mask, back), so a
  helmet's is +460Ch (slot 0). Its pick is the base character's collision model, which ends at the
  neck (1.55 m): nothing on a helmet could be picked. The patch: one choice of the piece (the
  shown kit's helmet, its trousers, else the vest) for the surface, the window's camera (1.69 m for
  a helmet, the stock's 1.3 and 0.8) and, for a helmet, the pick: a ray against a ball about the
  head (centre 1.69 m up, radius 0.19 m), whose place the bake projects onto the helmet's shell.
- **What a helmet's decal does not have:** a marker to click (the window's "change" edits it); a
  window of a helmet the shown kit does not wear looks at the chest. Whether a helmet's UVs are
  mirrored (a decal shown twice) was not read.
- **A match** bakes a helmet's `data/decals` as any piece's: the cook's decal block (0x204E4A..
  0x204F23) is the same for every kit slot.
- No simulation change: a look only. Bots wear none.
