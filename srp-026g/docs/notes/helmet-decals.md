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
- **The editor** (PROVEN in the code, 0x263757..0x26379B of `start_decal_edit` 0x2636B0): the stock
  editor knows two surfaces. It takes the part record of the trousers (profile +460Bh) when the
  host is the shown kit's trousers (the kit's slot 4, the word at kit +50h), else the vest's
  (+4609h). The part records are a byte a worn piece at profile +4608h, in the cook's order
  (the table at 0xA79870: gloves, vest, boots, trousers, helmet, mask, back), so a helmet's is
  +460Ch and its kit slot word kit +40h. Without a change of that choice a helmet's decal would be
  placed on the vest's surface.
- No simulation change: a look only. Bots wear none.
