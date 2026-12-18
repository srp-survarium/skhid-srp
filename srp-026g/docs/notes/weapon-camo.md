# Camouflage on weapons

The owner's request (2026-10-20): the armour camouflages can be put on the regular weapons, painted
where the premium (camouflaged) weapons have their paint; the tooling to do that in game.

## Rules

- **Which weapons.** Every weapon: each draws its 0.69d0 body (`remodel-069.md`), and every texture a
  body draws has its `_aoac` mask (239 textures; packs `weapon-modules` and `weapons-069-camo`).
- **Where the paint goes.** [srp] The whole gun (the owner, 2026-11-20: "many guns are not fully
  camoed where they should"; 2026-12-01: "not all parts are applied"). Bare stay only
  - what a fit replaces: the gun's own muzzle device, detachable suppressor, detachable sights and
    barrel nut, and the Glock 17's barrel, as a fitted module is drawn plain (below). The gun's own
    handguard, pistol grip, magazine and stock are painted, though a fit or a part it wears replaces
    them (weapon-parts.md): they are the gun's own look. The 9A-91's and the VSK-94's suppressor is
    painted too: it is drawn with the texels of the receiver's cover, and one mask cannot paint the
    one and leave the other;
  - cartridges, in a magazine, a belt or loose.

  The rule is read off the models (`scripts/weapon-camo/README.md`), the same for every gun. Until
  2026-12-01 a body's mask painted each texture's large UV islands: some guns whole, barrels
  included (the AK-74M), others in patches (half of the MP5's and the A-545's receiver, the P90's
  top, the CZ 75's slide bare). Before the 0.69d0 bodies the parts were picked by hand: the body,
  not barrels, sights, bolts or triggers.
- **A fitted module** (a scope, a muzzle device, a grip, a second sight, the handguard a grip
  brings) is a model of its own, not a surface of the gun: no bake, plain under a camouflage (the
  owner's decision for now).
- **Which camouflage.** Any camouflage item (category 25) that goes on armour, or one of the
  weapon's own ("A weapon's own camouflage" below); one at a time.
- **Slot.** [srp] A weapon's camouflage is in upgrade slot 2: slot 3 holds its scope, 0 its decal
  (`WEAPON_CAMO_SLOT`, `modifications::camo_slot`). A scope and a camouflage are worn together.
  The client keeps a record in any slot.
- **Three records, six upgrades.** The client keeps at most three upgrade records on an item (an
  inline array of the item record, `limits::UPGRADES`; a fourth is a fatal assert). Since the
  weapon kit (client patch 68, [weapon-kit.md](weapon-kit.md)) a weapon's upgrades are logical
  slots on the server (decals 0 and 1, camouflage 2, scope 3, muzzle 4, grip 5) sent as the decals
  and one kit record: a scoped weapon's camouflage travels named in the kit's value.
- **Shared cosmetics.** As for armour (PR 149): one camouflage item on any number of items,
  weapons and armour mixed, each with its own record; sold, it comes off all.
- **Tiling.** `data/camo_scale` of the weapon config (4.0 for all, the stock bakes' value). Since
  weapon-decal-uv@8 a weapon's camouflage is projected from the model, one tile every 0.48 m /
  `camo_scale` (12 cm at 4.0) on every part, running on across parts
  ([scripts/weapon-decal-uv](../../scripts/weapon-decal-uv/README.md), "Camouflage projection");
  before, it repeated `camo_scale` times across each texture. Per weapon, tunable in data.
- **What a weapon takes of a camouflage.** Its colours and its finish (the `_smap`: how matt the
  paint is), not its relief. The camouflages were drawn for cloth: each one's `_nmap` is a weave,
  and a weapon baked with it looked woven (the owner, 2026-11-11: "for weapons we use skins from
  equipment and it has this \"cloth\" pattern", "can it be removed?"). A painted part keeps the
  weapon's own relief. Armour takes all three, as before. A camouflage whose colours are a
  photograph of cloth (the plain "fabric" ones) still shows that in its colours.
- **What a match sees.** Every game builds a weapon from its item's upgrades (0x2F14C0); the
  camouflage is baked on each game's own GPU, as armour's. No simulation change: games with and
  without patch 44 play together (without it the weapon is plain).
- **Where it shows.** Wherever a weapon model is built (weapon_cook): the lobby's character, the
  match (first and third person, one model), replays. The weapon shows plain for a moment and
  takes the camouflage when its bake lands (the lobby's decal editor does the same on armour).
- **How many surfaces.** [srp] A weapon's first 16 (`MAX_SURFACES` of patch 44). Until 2026-12-01
  its first 8: of the 0.69d0 bodies the AKMSU has 11 and the HK416, the SCAR-H and the Glock 17
  9 each, and a surface past the eighth stayed plain whatever its mask said (the HK416's
  magazine).
- **Cost.** A bake per weapon surface the first time a camouflage is seen on that weapon (cached in
  `game/user/streamed_textures/srpw1_*`, the 1 GiB baked-texture cache armour uses):
  two 2048² textures (diffuse and smoothness), about 5.5 MB on disk and in video memory; the
  weapon's own normal texture is used as it is (until 2026-11-11 a third, the normal with the
  camouflage's weave, 11 MB together).

## A weapon's own camouflage

The owner, 2026-12-06: "some weapons in 0.69 have different camo, we can add those but as camo which
can be put on top of that weapon only (similar to scopes, when you go to view, only that camo + all
generic ones are shown)".

- **What it is.** 0.69d0 has 202 weapon items of 87 guns: every other item is a gun in another
  paint (premium and event items), a model of its own with the base gun's meshes and its own
  textures, its own parts (brake, magazine, handguard, sights) painted too. Such a paint is here a
  camouflage item (category 25, a drop camouflage as the atlas's) that goes on its weapon alone.
- **How it is drawn.** [srp] Not baked: the item's modification sets two keys of the weapon wearing
  it, `object/model` (the paint's whole body) and `data/srp_gun` (the paint's record of the modules
  table, [attachments.md](attachments.md)), so the game draws 0.69d0's own model of the paint, with
  nothing fitted and with anything fitted alike: the paint's bare body, its own parts in the paint,
  the weapon's fits (a fitted module plain, as under any camouflage). No `data/camouflage`: patch 44
  bakes nothing, the bake cache is untouched. Decals go on it as on any gun (patch 47). The weapon's
  numbers, clips, sounds and icon are its own config's: only the look changes. No exe change.
- **A body takes its weapon's fits as they are** (the table's `fits_of`; `make_pack.py` refuses one
  that does not): srp accepts a fit by the weapon, the game resolves it by the body's record.
- **Which weapon.** The dictionary's `items_compatibility` pairs the camouflage with its weapon (a
  paint several items share one model of would have a pair each). A camouflage with a pair goes on
  those weapons only; one without goes on anything, as before. An armour piece's own (the retired premium armour's
  looks, 2026-12-07) is paired the same way and goes on that piece alone
  ([premium_armour.md](premium_armour.md), "Looks"). srp reads the pairs
  (`dictionary::OwnCamouflages`, asked by `modifications::upgrade_slots_with`: the attach, and an
  account's load, which drops a record that does not fit); the lobby gets them from the game
  (`set_items_compatibility`, `UpgradeWindow.ownCamouflages`). No table in code.
- **The lobby.** While an Appearance window is open the inventory lists, of the camouflages, the
  generic ones and that weapon's own (armour's window: the generic ones). The item's card says
  "Can be installed on: <weapon>". The window chooses its own list once it has the item (armour's
  too: the lobby chose armour's before, and it listed every weapon's own). Its icon is the weapon in
  the paint, the site's picture drawn across the camouflage atlas's 140 px cell (weapon-own-camo@11;
  before, a disc and a square of the paint's texture). In the lobby's lists (inventory, shop,
  drops, dialogs) a weapon's own camouflage shows the middle 140 x 76 of that cell, the shape of a
  tile's picture (156 x 84), at its own size; a general one keeps its 72 px disc
  (`ItemFactory.camouflageIcons`, by the items_compatibility pair: "can't camo just allow for bigger
  icons too?", general camouflages "should still be circles"). The window's slot shows the whole
  cell in its 105 px circle (a rifle's muzzle and stock just cut). A wider cell (171 x 83, as a
  weapon's) would need a new atlas.
- **The site.** `/wiki/camouflages` lists them as a block of their own, "Weapon paints": each the
  weapon in that paint, drawn as the site's weapon pictures (`scripts/wiki/render_paints.py`), with
  its name and the weapon's (the owner, 2026-12-06: "not camo circles but with weapon prerenders").
  From the game data's pairs, so a held paint is not there.
- **One slot.** A weapon wears one camouflage, its own or a generic one (slot 2).
- **How a player gets one.** As an atlas camouflage: it drops (weight 160 in the camouflage group,
  once while unowned), costs 1 silver, no shop sells it.
- **Worlds and replays.** Nothing new is written: the weapon's upgrade record (or its kit's value)
  names the camouflage item, as a generic one's. A match computes nothing else (the body is the
  weapon's rig, locators and fits).
- **The content.** `scripts/weapon-own-camo/camouflages.tsv` (id, name, weapon, body: the 0.69d0
  item) and its `make_pack.py`: pack `weapon-own-camo` (configs, dictionary rows, icons) and the edit
  list `weapon-own-camo-1.json` (the pairs); the names in `client-patches/localization`.
- **Which paints.** Every 0.69d0 paint of a gun 0.26g has whose look is its own (86, 3260-3345):
  the six of the golden copies retired on 2026-12-04, whose bodies the pack `weapon-modules` had
  already (AK-74N '82, MP-27M "Spring", Kiparis "Flecktarn", Uzi "Hurricane", Vityaz "Winter", VSS
  "Forest"), and 80 more since weapon-modules@23. Not: a paint that is the gun's own model (ten), a
  gun 0.26g has not (the ASVK's, the Barrett's), a paint a live item draws already.
- **Their bodies.** `scripts/weapon-own-camo/sidecar.py` writes `paints-069d.json`, the sidecar's
  guns of the paints that are no live gun's body: each on the rig of the gun its weapon is (its
  skeleton, hand points, factory suppressor, bone map, default optic), with the paint's default
  modules (its magazine, brake, handguard, a decoration: in the body) and a premium item's bundled
  parts, not its bundled attachments (an optic, a laser, a brake, a grip: the kit's), nor the
  KS-23M "Catbird"'s long barrel and frame stock and the Mauser "Black Harvest"'s holster stock and
  20-round magazine (sidecar.py's SHAPED: the weapon keeps its shape). `scripts/weapon-modules/make_pack.sh` lays it over
  the sidecar and gives port-modules the camouflages (`--paints`): a record of the table for each,
  keyed by its own dict id, with the weapon's config, clips and released scope pairs, and its
  weapon's record's fits (`fits_of`) when they are the same set, as they are for all 86. The
  build's record lists them under `paints`, apart from the live `items` the other scripts read; the
  camouflage masks skip them (a body that is a camouflage takes none). A surface 0.69d0 draws in its
  forward stage alone that emits nothing has no material of ours and is left out (the record's
  `left_out`).
- **Glow** (the owner, 2026-12-08: "bring the glow back", six paints; weapon-modules@32). 0.69d0
  draws a glow in a material's forward stage (`complex_emission`: `t_emission`, `emission_color`,
  `emission_flicker_*`), added over the scene; 0.26g draws one in the G-buffer emission pass
  (`renderer-026g.md` 3.3), from the material's `use_emissive`, `use_emissive_map`,
  `texture_emissive`, `constant_emissive` times `constant_emissive_multiplier`, and
  `use_emissive_flickering` (the colour times `(1 + 0.5 sin(2 pi f t)) a`). The porter carries one
  to the other (resource-porter's `docs/modules-069d-026.md`, "Emission"): the Rem 700 "Soot"
  (charred stock, embers in its cracks, the metal's heat; flicker 0.1 Hz, 0.7), the M4A1, Valmet
  and FN Minimi "NY 2017" (red-hot parts), the MP5 "Bloodlust" (its runes; flicker 0.1 Hz, 0.5), each
  at strength 0.5 (lit gear: the stock Pilgrim backpack's 0.5, the Bulwark mask's diode 0.3); the
  A-545 "NY 2018"'s garland lamp glass, left out until @30, a surface whose albedo and emission are
  its bulbs' colours, its normal flat, at strength 2 (a bulb; the stock New Year stars are 5). The
  emission map is 0.69d0's own texels and sRGB under the Bulwark mask's emission options. Not the
  "Soot"'s painted Leupold scope (its own glow too): the scope is the kit's.
  - **The program is shipped** (PROVEN in the files): the emission pass `gbuffer_emissive_pass.ps`
    is keyed by CONFIG_EMISSIVE (0 dark, 1 a colour, 2 a map: the third samples `t_emission`) and
    CONFIG_VERTEX_INPUT_TYPE; the stock db has the map's program for the weapons' vertex type
    (`________0______2_0____6..._0_0`, the one-weight 36-byte vertex). The G-buffer pass's key has
    no emission flag, so a painted body draws its other programs as before; 0.26g has no run-time
    compile (a missing program faults), so this is what lets a weapon emit at all.
  - **Decals and camouflage keep it** (read in the code, not seen): a weapon's bake (patches 44,
    47) puts its baked textures in the surface's diffuse, normal, Fresnel and smoothness slots
    (`client_patch.md`, the bake's `on_baked`), and weapon-decal-uv's patched programs read those
    four from the atlas; the emission pass binds `texture_emissive` from the material and reads it
    at the model's own UVs. A paint is never baked with a camouflage (no `data/camouflage`).
  - The lamp glass's new meshes are in weapon-decal-uv@16 (every body surface must be).
  - **In first person** (the owner, 2026-12-12, revision 94: the Firebird's glow not seen at
    all, a TOZ-34 paint's not "where weapon is"): up to revision 94 the game drew every
    emission before the first person's pass, at the world's projection, so a held gun's glow
    lay under the gun's own pixels or beside them, never on them (an optic of its own, as the
    VSS's: nothing at all). Patch 385 draws it in the first person's pass (`client_patch.md`
    3.147); third person and the lobby were right. Every glowing paint had it, the 0.69d0 ones
    of weapon-modules@32 too.
  - Strengths are a start: the captures before the merge decide.
- **The plain gun's parts, painted, or with a decoration** (the owner, 2026-12-06: "we can just not
  ship those for now", then of the decorated ones "those we can bring in"). All 86 ship, each body
  the plain gun's own parts (every surface of its whole and bare bodies the same triangles as one of
  the plain body's, within 1 mm) or those and a decoration besides: the A-545 "NY 2018" (garland),
  APS "Halloween 2020", MP5 "Bloodlust" (medallions), MSBS "Summer Heat 2021", TOZ-122 "Hunter" and
  "Leather" (its leather; the plain stock beneath it moved under it where it would show), VSS
  "Victory" (tape), Vityaz "NY 2018" (and its decorated handguard) and VSK-94 "Summer Heat 2020". A
  decoration is the body's geometry alone: the item still sets only the weapon's model and modules
  record, the weapon's stats are its own. The KS-23M "Catbird" and the Mauser "Black Harvest" leave
  out the premium items' bundled parts (above).
- **A paint on the plain gun's parts** (the owner, 2026-12-07, of the seven held for their parts
  until weapon-own-camo@5: "bring them in but without new attachments, just camos and we can
  repaint original ones if needed"; of the VSS "Victory"'s tape: "they are not modules"). The rule:
  a part that is another module of 0.69d0's is the plain gun's; decoration stays.
  - Plain parts: the AK-74N "'82" and "Blue Hexagon"'s camouflaged magazines (the plain bakelite
    one), the Glock 17 "Legend"'s 33-round magazine and lightweight slide (the plain ones), the
    AKMSU "Hot Sun"'s index fire selector and charging handle (0.69d0's `akm_armacon_index_
    fireselector` and `armacon_charging_handle`, modules beside the plain ones: left out), the
    Glock 17 "The Hallowed Night"'s missing fire selector (the plain one added), the TOZ-122
    "Leather"'s stock (its model's: the plain model).
  - Decoration that stays: the VSS "Victory"'s tape (a surface of its model) and the TOZ-122
    "Leather"'s stitched leather (`toz_122_huntersface_decor`, a decoration made for its own
    stock). The plain stock's vertices that would show through the leather (its tape, its sides
    where it is wider) are moved 0.8 mm beneath it (`tuck`), those where 0.69d0's own stock is
    under it alone: the rail and the trigger guard beside it stay.
  - `scripts/weapon-own-camo/sidecar.py`'s PLAIN puts each on the plain gun's parts
    (resource-porter's `plain`, applied to the paint's item in 0.69d0's game.options once: a module
    swapped for the plain one, dropped or added, the plain model, a decoration the plain model is
    tucked beneath). Each plain part that is no surface of the paint takes the look of the paint's
    part it stands for: its albedo, metalness and smoothness carried onto the plain part's UVs from
    the nearest point of the paint's part (a triangle facing the same way first), the normal map the
    plain part's own, a material of its own at `weapons/remodel_069/<paint>/<surface>`. So the
    magazines are the plain bakelite one in the camouflage, the Legend's slide the plain one in the
    lightweight slide's dark finish (its ports painted).
  - A plain part whose stand-in paint surfaces draw its own material keeps it: the TOZ's plain stock,
    since 0.69d0's own TOZ model draws the plain gun's material and differs only under the leather.
  - The table records are the same (checked record by record); weapon-modules@29 (over @24) changes
    only those bodies' files (@25 to @28 were builds of it, @27 with the VSS's tape out and the TOZ's
    leather painted on; none released). @30 drops the 16 render surfaces @27 to @29 kept of the
    bodies they re-laid, which those bodies' settings no longer list (`vostok-port pack patch`
    refuses one: release/build-content 88 stopped there); pack_over.py now drops them itself. The AK-74N "'82"'s body is the
    retired premium AK-74N's too, which no account draws (an owned copy becomes the plain item), so
    its `plain` is laid on the sidecar's gun (paints-069d.json's `plain`, make_pack.sh).
- **The bone fix.** Up to weapon-modules@21 every Vityaz body, the plain one too, hung its magazine
  15 cm ahead of the well: 0.69d0 binds the magazine bone there and its own clips take it back,
  while ours leave it at its bind place. The porter seats such a part from the live bone since #3333
  (weapon-modules@22, resource-porter fix/remodel-bone-rebind); the 80 paints' bodies of @23 are
  built with it (the Vityaz's paints' magazines in the well, the shotguns' loose shells on their bone).
## Twins: a premium copy becomes its plain gun

The owner, 2026-12-06 ("part B", his go on the proposal): a kept premium copy that differs from its
plain gun only by its paint is the plain gun, and its look is that gun's own camouflage.

- **Which.** The 15 copies #3176 kept (violet): AK-12M1, VSK-94 Guardian, SR-3M (premium), UZI
  "Shadow", Remington 700 "Executioner", Vepr Wanderer, SKS "Arrow Head", AKS-74U Corsair, AKM
  "Avenger", Vepr-12 Molot, NeoStead 2000 M2, SKS-MF, MP-27M "Thunderbolt", Saiga-12S, AKM '65. Not
  the VSSK and the SV-1367 Dusk: other built-in bonuses, no paint twins. With the six of 2026-12-04 and
  the MP7A1 "Legend", no golden weapon is left in the game.
- **The owned ones.** `survarium::v026g::retired_items` names the look (`items.tsv`'s `retired`
  until 2026-12-17); at srp's start each owned copy is made its plain item as on 2026-12-04
  (`items_rules::retired_items_to_plain`: its id, modifications, the +10 % silver one among them,
  upgrades, reroll, kit places), and an account that had one gets the look once: its own one, else a
  new one, put in the camouflage slot of every copy made plain whose slot was empty, else left in the
  inventory. One camouflage on several guns, as any. Dry run: `cargo run -p session --example
  retired-items -- <srp.db> <server-game-data.db>`.
- **Their stats.** The plain gun's: the Vepr-12 Molot's weight 3.5 and spread 0.8 (plain 3.2, 1.0)
  and the Saiga-12S's weight 3.8 (plain 3.6) go.
- **The shop.** The copies are sold no more. The SR-3M and the NeoStead 2000, sold only as their
  copies, are sold in their place, by seller 0 at no rank, at their own price (120,000 and 2,500;
  not sold before). Nothing makes up for a copy's higher selling price (the owner: "we just sell plain
  guns and that's it").
- **The looks.** 15 camouflages (3346-3360, `camo_own_<copy>`), made as the paints above: the body is
  the copy's own (a gun of the table already, so no new mesh), the record keyed by the camouflage
  (weapon-modules@24). They drop and cost as any other camouflage of their kind (drp_camo, weight 160, once while
  unowned, 1 silver, no shop). Five bodies have parts of their own, not the
  plain gun's (AK-12M1 and AKS-74U Corsair: a camouflaged magazine, the AKS-74U's handguard too;
  AKM "Avenger": a magazine and a pistol grip; Vepr Wanderer: a handguard and a pistol grip; VSK-94
  Guardian: its suppressor): those the paints of `held.tsv` were held for, shipped here because
  their owners have them today. Names: the copies' own, the SR-3M's "Pixel" (its copy had the plain
  name).
- **Kept.** The copies' configs, bodies and table records; their dictionary entries went on
  2026-12-17 ([golden_weapons.md](golden_weapons.md)); match history counts them as their plain guns. No match computes anything new.
- **Not given:** the looks of the six copies retired on 2026-12-04 (it would need a database from
  before that release).

## The MP7A1 and the Dusk become paints (2026-12-08)

The owner, 2026-12-08: "H&K MP7A1 should have a built-in silencer, and H&K MP7A1 [Legend] should
become a skin", then (his word through the coordinator) the plain H&K MP7 takes the MP7A1's factory
silencer and the MP7A1 becomes its paint; "SV-1367 Dusk should become a skin, and the built-in
bonus from Vychlop should be removed".

- **The H&K MP7** (2220) has the MP7A1's replaceable factory silencer, as the SR-3M's
  (commit 3a4283805): its whole body `weapons/remodel_069/mp7/mp7_factory` is the plain MP7 with the
  B&T can on the brake's thread (`remodel-069/sidecar.py` BUILT_IN), its bare body without it; the
  donor's suppressed mix (`v069d/weapons/mp7_silencer`, `_m`), the normal one once a muzzle device is
  fitted (`data/srp_muzzle_shot`); the smoke-only `fx/weapons/9x39` shot; the bots hear it to 80 m.
  Its rig and fire point are the live MP7's, as the SR-3M's are its own. Its icon is drawn anew
  (pack `mp7-icons`, cell [10, 5]). Its two paints' bodies (NY 2019, Legend) take the can too, at
  fresh paths (`weapon-own-camo/sidecar.py` REFITTED). Numbers unchanged: the MP7A1's were the MP7's.
- **The H&K MP7A1** (2221) and **the SV-1367 "Dusk"** (2250) are retired as the twins: an owned one
  becomes the H&K MP7 / VSSK "Vychlop" with its id, own modifications, upgrades, decals, reroll and
  kit places, and its account gets its look once, on the gun if its camouflage slot is empty:
  `camo_own_mp7_silencer` (3361, "H&K MP7A1", body the MP7A1's own) and `camo_own_vssk_camo` (3362,
  "SV-1367 Dusk", body the Dusk's own). Both drop as the other paints. The Legend (2222) is retired
  into the MP7 with its look 3307 now; the Legends of 2026-12-04 are MP7A1s in the database, so they
  become MP7s with the MP7A1's look.
- **The Legend's look given once.** Its owners in the newest database copy before 2026-12-04 (the
  rev74 backup of 2026-11-26) were given the Legend paint (3307) into the inventory unless they
  owned one, once, at revision 90's start (the `g26_meta` mark `mp7_legend_look_given`; its list and
  code are gone since 2026-12-17). Dry run: the `retired-items` example's last line.
- **The Vychlop's built-in goes.** `default_modifications` of `wpn_vssk` no longer holds 2064
  (weight -15 %), so a VSSK weighs 7 (was 5.95); the card loses the line. Rolled modifications stay;
  the Dusk's own built-in (reload time -15 %, 2044) goes with it (a simulation change).
- **Dry run** (2026-12-08, the rev74 backup of 2026-11-26 with its Legends made MP7A1s as on
  2026-12-04, over a quick build of this tree's data): 71 MP7A1s of 62 accounts become MP7s, the look
  given to 62 accounts and put on 53 guns (16 accounts with it on none); 21 Dusks of 21 accounts
  become VSSKs, the look given to 21 and put on 14 (7 on none); 0 upgrades taken off, 0 refused, a
  second run changes nothing; the Legend paint goes to all 44 listed accounts (none owned it). Sell
  values do not change (the same base cost).

## Decals on shared material pixels

Several distant faces of a weapon can use the same metal texture pixels. On the AK-12 this duplicated the Snufkin decal even with camouflage unequipped. The dual-UV content pack and client patch give each face its own place in a decal bake. The original material coordinates still determine the camouflage's mask and the relief; the pattern itself is projected from the model since @8. The local AK-12 comparison and pack generator are in [Weapon decal coordinates](../../scripts/weapon-decal-uv/README.md).

## The weapon's upgrade window (patches 32 and 45)

The owner (2026-10-21): "the camera would flow to the working table and the 3d model of the weapon
would have been there", "that would allow you to rotate it", "with weapon in the air".

- **What is shown.** The window's weapon with its scope and camouflage, as its item has them: the
  kit that holds it, or the chosen kit holding it from a scratch profile (patch 32, never written
  to the account). Armour windows are the stock ones.
- **Where.** In the air above the workbench by the lobby's right wall (0.4 m over its top, between
  the drill press and the vice); the camera flies there from the character in about a second and
  back at the close, to the turn it had.
- **Turning.** A drag turns the weapon (sideways: about the vertical; up and down: tilted, within
  about 70 degrees), not the camera; the wheel brings the camera nearer or further (0.6 to 4.6 m).
  Each window starts with the weapon level and side on. It turns about its middle along its length
  (and across), which sits at the bench point: the middle of the gun itself, not of parts the model
  keeps beside it (the VSS's spare magazine), within 1 cm for every weapon.
- **Changing it.** Putting a scope or a camouflage on keeps the weapon at the bench until the new
  one replaces it (no empty bench); the new one may show plain for a moment while its camouflage
  bakes.
- **Shown at once** (patch 48, owner 2026-10-21: "the server can be in the background"). A
  scope, camouflage or decal dropped on the window's weapon, or taken off it, is shown without
  waiting for the server: the lobby builds the weapon from its own copy with the change. The
  request is sent as before; the server's answer is the truth: confirmed, nothing changes on
  screen; refused, the weapon goes back to what the account says. A scope shows as any upgrade,
  by its own dict id. Weapons only.
- **Buttons.** The right (and other) buttons as the lobby's; the left button too at the bench,
  when its press is on the 3D view: not when it is on the window's controls or moves an item
  (a camouflage, a scope dragged from the inventory) — until it is let go.
- **Order.** The weapon appears at the bench first, then the camera flies to it (it waits for the
  weapon at most 2 s).
- **Light.** The lamp under the workbench (the scene's fill light there) is brighter, 2.5 times
  (a content patch).
- **Lobby only.** Nothing a match or a replay sees; a game without patch 45 shows the weapon in the
  character's hands (patch 32).

## The weapon's window: two pages

The owner (2026-10-21): "it should also be not called optics and be called attachments", "we need
to somehow differentiate skins/decals from real attachments like optics", "the menu should be only
a single one still", "maybe it can be < appearance > and when you press on those < > you go to
attachments", "scrolling form one preselects correct selection in upgrades in inventory", "the order
of decals/camo should be exactly the same as in appearance", "with camo at the bottom separated by
separator".

- **One window, two pages.** Attachments: the scope (slot 3). Appearance: the decal (slot 0) and
  the camouflage (slot 2). One page at a time, in armour's window as drawn (three slots at
  most, at scale 1).
- **The title bar.** The page's name in the middle, an arrow button on each side. Either arrow
  turns to the other page. A weapon with only one page (no scopes, or no camouflage or decal) has
  no arrows.
- **The arrows** (`PageArrow`; the owner, 2026-10-21: "buttons are good, though can we change their
  color and make them slightly wider"): the window's Confirm button art (`button_normal_bitmap`,
  `_hover_`, `_click_`, `_disabled_`: its slate blue-grey, lighter on hover, darker pressed) at
  21 x 24, its ends kept and its middle stretched, with a drawn triangle (6 x 10, light grey, a
  shadow): x 7 and 162, y 6.5 in the 180 x 27 bar. The title fits the 124 between them.
- **Names.** Attachments: the movie's `scope_window_title` (`st_srp_attachments`, a new text in the
  six languages: Attachments, Anbauteile, Dodatki, Обвес (russian and original), Обвіс;
  `scripts/content-edit/weapon-attachments-1.json`). Appearance: armour's title,
  `btn_upgrade_label` (Appearance, Verbesserungen, Wygląd, Внешний вид, Зовнішній вигляд). The
  weapon's button in the item panel and its inventory menu entry say Attachments.
- **Where the slots are.** Armour's places: the Appearance page has the decal at the top (where
  armour's second decal is), the line, the camouflage at the bottom (where armour's camouflage
  is); the Attachments page has the scope at the top, without the line.
- **Which page opens.** Attachments when the weapon takes scopes, else Appearance; the account's
  update after a change keeps the page.
- **The inventory follows.** Opening and each turn select the inventory's filter of the page, as
  armour's window opens on its own: scopes (22); camouflages and decals (25, 26).
- **Changes.** Each slot sends its change when it is made, on either page; Confirm closes the
  window. A turn changes nothing on the account.
- **Double click** (the owner, 2026-11-01: "I would expect the camo to equip, just like it works
  with double clicking weapons in inventory"). With the window open, a double click on an owned
  camouflage, decal or scope in the inventory puts it where a drop would: into the slot of its
  kind the page shows, a decal into the first empty decal slot, over the first when both are full.
  Nothing when the page shows no slot for it or the window already holds it; armour's window the
  same. With the window closed, as before: nothing (a cosmetic has no slot on the character).
- **The hint** under the weapon: the scope's on Attachments, armour's (with the decal editor's
  line) on Appearance.
- **Armour** keeps its window: no arrows, its title, its slots where the movie has them.

## Decals (patch 47)

The owner (2026-10-21): "implement and allow put two decals on weapons"; then, the client holding
three upgrades an item: "let's remove one decal instead for now". Two again since the weapon kit
(2026-10-25, [weapon-kit.md](weapon-kit.md)).

- **Which weapons.** The same 83 configs (`scripts/content-edit/weapon-decals-1.json`, after
  weapon-camo-1): `parameters/decal_available` and an empty `data/decals`, as armour has.
- **Which decals.** Any decal item (category 26); two, in the decal slots.
- **Slots.** [srp] 0 and 1 (`WEAPON_DECAL_SLOTS`, `modifications::cosmetic_slots`, as armour's):
  a weapon holds its scope, its camouflage and two decals at once, the decals as records of their
  own beside the kit (patch 68). Patch 47 bakes both entries of `data/decals`.
- **Shared cosmetics.** As for armour: one decal item on any number of items, each with its own
  place.
- **Placing one.** In the weapon's upgrade window (the weapon above the workbench, patch 45):
  "change" on a decal's slot, then a click on the weapon where it goes; the decal looks along the
  mouse's ray and lands on the first surface it meets. A click places it; a drag (either button)
  turns the weapon and places nothing, so its other side can be reached during the edit. The
  wheel with a modifier key: size or turn, as on armour. Cancel keeps the old place.
- **Never placed** (just put in the slot): on the left side of the receiver.
- **Size.** Half an armour decal's: 2.5 to 25 cm, 6 cm to start.
- **Where it is kept.** The record's u64, as armour's, in the weapon's own space (its model's,
  grip at the origin).
- **What a match sees.** Every game builds the weapon from its item's upgrades and bakes its
  decals, as the camouflage (patch 44); a game without patch 47 shows the weapon without them.
  No simulation change.
- **Moving a decal** to another decal slot (armour's two; a weapon has one) keeps it on the item,
  where it was placed (2026-10-21, the owner: "move the same decal into another slot ... it doesn't
  appear any longer": the window took it off after the move).
- **After a place.** The server sends the account back (only for a weapon), the lobby builds the
  weapon again and bakes the new place: the weapon shows its old decals for a moment.
- **Cost.** One bake per weapon surface for each new combination of camouflage and decals (the
  same cache as the camouflage's, `srpw1_*` names with the decals' textures and places).
  With a decal the normal is baked too (the decal's relief over the weapon's own).
- **On a camouflaged weapon** a surface without an `_aoac` texture (barrels, own sights) takes
  neither the camouflage nor a decal's colours and finish; a decal's fresnel and, since
  2026-11-11, its relief are baked there alone (those two bakes have no camouflage layer, so
  nothing asks them for the `_aoac`): a decal put on such a surface shows as a faint shape
  without its picture. Without a camouflage, decals go on any surface.

## The engine (client 0.26g, PROVEN unless tagged)

- `camouflage_decal_texture_type_baker_cook` bakes a camouflage into a surface's textures only
  when `<diffuse>_aoac.dds` loads beside its diffuse (0x12E8E9): c = lerp(diffuse, camo(uv ×
  scale), 1 − aoac.G); overlay(c, aoac.B); c × aoac.R (`bake_decal_composition.ps`). Without it
  the surface stays plain, silently. [srp] A weapon (the pack weapon-decal-uv's tagged meshes)
  takes camo(its bind-pose position projected) instead of camo(uv × scale) since @8.
- The bake is three bakes a surface, one a texture type (d, n, s; a fourth, fresnel, has no
  camouflage layer), each with the camouflage layer's texture of its type: `<camo>`,
  `<camo>_nmap`, `<camo>_smap`. A type whose layer has no name takes the surface's own
  `<diffuse>_camo`, `_camo_nmap` or `_camo_smap` (a character part's default camouflage,
  0x12E124); a texture that does not load is left out; a type with nothing to bake leaves the
  surface's texture as it is. In the normal bake the camouflage's `_nmap` is added to the
  surface's as a detail and kept by the mask (`camouflage_texture_use_flags.y`; without it the
  surface's normal passes through).
- A part with `camo_available` bakes in every game that draws it, camouflaged or not (the key is
  its bake flag, `client_patch.md` 3.114), so a plain one asks for its default maps. [srp] Only
  those the game data has (the Rust patch `weapon_camo`, 2026-12-10, `missing-textures.md`): until
  then a missing one logged `cook of 'resources/textures/<diffuse>_camo.dds' [class 5] failed` (and
  `_camo_nmap`, `_camo_smap`). Either way that type bakes the part's decals alone, or nothing: on_textures_loaded
  (0x12E510) bakes only when a camouflage or decal texture loaded (0x12E8FE; the `_aoac` alone is
  none), so the part stays as it is. A camouflaged part names its camouflage's maps and asks for
  none of these. Without default maps in revision 88's data: the exoskeleton bodies' and the STK2
  jackets' and trousers' `torso_diffuse` and `legs_diffuse` (exo-camo, stk2-camo: their donors
  have none, and their plain look is the donor's), the 16 `_prem` textures of patch 38 and
  `black_market_anom_07_torso` (no `_camo`), stock 0.26g's own `black_market_05_torso` (none) and
  `_legs` (no `_camo_nmap`). Default maps would put a cloth tile (the stock ones' twill, leather)
  over each plain one.
- [srp] A weapon's bake names the camouflage's colours and `_smap` only (patch 47's fill), and
  a layer it does not name is no layer: the Rust patch `weapon_camo` at the baker's
  `bake.own_camouflage` (0x12E124) sends a weapon's bake (its files are `srpw...`) past the
  surface's own names. Some weapons have files of those names that are no camouflage: the
  premium paints `ak_12_camo`, `aks74u_camo`, `akmn_camo`, `neostead_camo`, `rem700_camo` (and
  its `_smap`), `vepr_main_camo`, `vepr_sec_camo`, `vsk_9a91_camo` (and its `_smap`) and
  `sks_camo_nmap`. Until 2026-11-11 a weapon with a decal and no camouflage took them as its
  camouflage (LIKELY seen as the premium paint tiled over the painted parts; not looked at in a
  game).
- A camouflage item's modification adds `camouflage` to the host config's `data` table (modifier
  type 3, path `data`); a host config without `data` drops it (0x2F1430). Weapon configs have no
  `data`: the data patch adds one (holding `camo_scale`).
- A character's bake is a record's: profile_skin_visual_cook (0x204560) gives an item's own record
  (its first surface, `part_name`) its camouflage and the bake flag (+C04h), and its
  `additional_models` records neither, so bake_decals (0x129830) never paints them. [srp] Patch 217
  (`additional_camo`, `client_patch.md` 3.114): an additional model whose entry has
  `camo_available: true` takes its item's camouflage (no decals), under a bake name of the
  camouflage's and its model's file names. Its surface still needs its own `<diffuse>_aoac`. The
  exoskeleton bodies' legs use it (exo-camo@2, `exo-suits.md`).
- Only the character's parts (0x204560 → 0x129830) and the lobby's decal editor (0x2641A0) ask for
  a bake; weapon_cook never did. Patch 44 (`client-patches/weapon_camo_026g.asm`, client_patch.md
  §3.41) asks for one per weapon surface, as the editor does.
- The lobby (`flash/lobby_menu/src/survarium/upgrade/UpgradeWindow.as`): a weapon's upgrade
  window shows the scope slot (index 3, category 22) when the weapon takes scopes, and the
  camouflage slot (decalSlot2, index 2, category 25) when it has `camo_available`, and the decal
  slots (decalSlot, decalSlot1) for `decal_available`, on two pages (`showPage`; the arrows
  `addPageArrow`, the places `placeWeaponSlots`, armour's from `_slotPlaces`); the Attachments
  button shows on a weapon with any (`isUpgradeableWeapon`). The slots are filled while all are
  shown, then the page hides the other's: a slot keeps its item while hidden. The empty scope
  slot says `st_srp_scope_slot` (Optics, Прицел...), short enough for its field in every language;
  the stock `st_picatinny_scope_medium_name` (Optics / collimators) stays the inventory filter's
  tip and the item hint's prefix. A weapon with a stock scope says `st_default_scope_name`.

## The masks (`scripts/weapon-camo/`)

- `weapon_camo.py` makes every mask from the bodies themselves: a surface of the whole body that
  the bare body lacks is a part a fit replaces (plain, but a handguard); a triangle on a
  cartridge's bone and a texture under `weapons/ammo/` are cartridges (plain); the rest is painted.
- The aoac: G the mask, B the plain texture's fine shading on painted parts (×4, 0.5 elsewhere),
  R its broad shading (to 0.3, 1 elsewhere), so the camouflage keeps the part's wear and edges.
  DXT1 with mips, the stock files' header.
- `make_packs.sh` makes both packs again from a `weapon-modules` pack when only the masks change.

## Checked

- `client-patches/check_weapon_camo_026g.py` (Unicorn): the hook site and the code on made-up
  configs and models, every case (selftest check 44 for the bytes).
- 2026-10-20, a local game (patch revision 25 build, a test patch of this data, a server of this
  branch, headless Xorg dummy at 60 Hz): an account with the City camouflage in slot 2 of an
  AK-12, then an Uzi: the lobby baked `srpw1_character_human_camo_premium_city_camo_weapons_ak_12_ak_12_0{d,n,s}`
  and the Uzi's, and the character's weapon showed the camouflage. The server kept the slot-2
  records at load.
- 2026-10-21, on main for revision 27 (the integration of #244): patches 44, 45, 47 and 48 in
  `.srpw` at 0xA42A000, after the death camera's `.srpc`; selftest and every
  `check_*_026g.py` pass. The content comes from the manifest (`release/content.tsv`): the pack
  `weapon-camo@1` (the masks), the edit lists weapon-camo-1, weapon-decals-1,
  lobby-bench-light-1 and weapon-attachments-1; `release/build-content 27` makes it with every
  edit list at 0 unexpected differences. **Lobby-tested only** (the camouflage, revision 25's
  build); this build is not run in a game.
- 2026-11-11, the camouflage's relief left out: `check_weapon_camo_026g.py` (the names a bake is
  given; the baker's site on a weapon's and a character's bake of each type, against the
  original), `check_weapon_decals_026g.py`, `check_bake_cache_026g.py` (bake format 2),
  `check_hooks_026g.py`, `cargo test` and clippy of the patches crate, the self-test. **Not run in
  a game.**

## Not done

- Decals on weapons: written (patch 47, above), not run in a game: the preview on the weapon, the
  place a click gives and a weapon's decal bake are emulated only.
- A match (first and third person) not yet seen.
- The camouflage without its weave (2026-11-11): emulated only, not seen in a game. To look at: a
  painted weapon in the lobby and in a match (its own relief under the paint, no weave), one with
  a decal and a camouflage, an AK-12 or an SKS with a decal and no camouflage (plain but for the
  decal), and armour as before.
- The whole-gun masks (2026-12-01, `weapon-modules@21`, `weapons-069-camo@7`): software renders of
  every gun with the game's bake formula; not seen in a game.
- Sixteen surfaces a weapon (2026-12-01; eight before): emulated only. The four bodies with more
  than eight (the AKMSU, the HK416, the SCAR-H, the Glock 17) to look at in a game.
- The two-page window (arrows, places, the inventory's filter on a turn, the new texts): built,
  not seen in a game.
- If the 4.0 tiling looks too big on a weapon, give it its own `data/camo_scale`.
- A second decal on scoped guns: done by the weapon kit (patch 68, [weapon-kit.md](weapon-kit.md)).

### Ariadne

Ariadne (3363) is a drop camouflage for the ASh-12 (364). The thread leaves
Ariadne’s hair on top, turns through the maze on both sides, passes through
the ring and becomes the wake of a black sail. The Minotaur’s face spans the
body and the magazine. Its eyes are painted. The seven stars face the holder.

The editable plates in `scripts/weapon-own-camo/ariadne` are drawn for the
plain model. The baker projects them onto its material UVs, retaining the
game’s worn edges and adding slight relief and gloss to the thread. The two
new bodies share the original geometry, skeleton and decal charts. Their
material uses separate maps so the New Year version keeps its own finish.
The appearance record aliases the original spans in the modules table. The
server and client use the normal item compatibility and appearance paths.

To reproduce the three packs, use a packs directory containing the input
packs weapon-modules@32 (including its adjacent build record),
weapon-decal-uv@16 and weapon-own-camo@12. The script writes fresh versions
33, 17 and 13, the compatibility list and the wiki icon. Run it at the repo
root with Python 3, NumPy, SciPy, Pillow 13, resvg 0.51 and srp-game-data.

```sh
python3 srp-026g/scripts/weapon-own-camo/ariadne/build.py \
    --packs "$SKHID_PACKS_DIR" --stock "$SKHID_STOCK_DB" \
    --game-data srp-026g/target/release/srp-game-data
```

The donor port and sidecar skip this row. When replacing the entire donor
pack in future, carry the hand-painted layer forward over the new donor
versions before updating the manifest. Run the weapon-modules-table,
weapon-decal-uv and weapon-iron-sights checks on the combined packs.

### Hand-painted paints, and the TOZ-34 "Lefty"

A hand-painted paint is its weapon's own body in other maps: a row of `camouflages.tsv` whose body
has a folder of that name in `scripts/weapon-own-camo` (what makes its four maps). The donor port
and the sidecar skip such a row (a folder, no list in code), and `scripts/weapon-own-camo/painted.py`
lays it over the port's packs, each a new version with every other file the source's: the weapon's
two bodies again under the paint's name, drawing a material of its own (the weapon's, its four maps
renamed to a name as long: a binary config's strings stay in place); a record of the modules table
for the camouflage (its weapon's, with the paint's bare body and the weapon's fits: the same spans);
the weapon's decal coordinates for the new bodies; the item, its lobby icons and its picture for
the site (`make_pack.py`, `scripts/wiki/render_paints.py`). The ASh-12's Ariadne came first, with a
script of its own; `painted.py` is the same steps for any weapon.

**The frame a paint is drawn in.** A model's own frame is the engine's: left-handed, +y up, +z the
muzzle's way, +x the weapon's right (`docs/notes/player_bots_mapdata.md`, "Frame"; the stock SCAR-H's
"MK 17 MOD 0" reads right only so). The paints' tools and `scripts/weapon-icons/renderer.py` took it
as right-handed, +x on the weapon's left. A paint whose sides are drawn apart (one print per side,
or by the side a point is on) then shows in the game as the mirror image of what its tools drew and
its previews showed: up to weapon-modules@44 every letter and number read backwards on both sides
(Route Zero's ПІВНІЧ and ДОДОМУ, On Hold's ГОТЕЛЬ, 24h and dial, One Short's tin ends, Lefty's rib),
and each side's picture was on the other side (Palesse, Small Change, After Hours, One Short). A
paint projected across the gun (Ravens, The Ferryman's Toll, Ariadne's and Firebird's sides) draws
the same on either frame; one side of it shows the drawing mirrored, so no lettering goes there.
The paints' tools now take the model through `renderer.right_handed()` (`right_handed_mesh()`): x
mirrored with the tangent frame, so the normal maps' values stay; a place across the gun a script
names (One Short's mid-plane, After Hours' centre lines, Firebird's spare magazine, Lefty's texels
two sides share) is the mirrored one. `renderer.render()` draws the model's own frame: RIGHT is the
weapon's right side. Lobby icons and site pictures drawn before 2026-12-12 are mirror images of the
gun's left side; the hand-painted paints' were drawn again with @45.

**Retuning laid paints.** A paint's build with `--retune <n> <bundle>` writes its maps, made again,
at their places in weapon-modules@<n> under `<bundle>/overlay` and makes no pack; `retune.py` then
lays the bundle as one version of weapon-modules (`../weapon-modules/pack_over.py`) and draws every
hand-painted paint's icons and site picture anew in one weapon-own-camo version (its `VERSION`). The
bodies, materials, table and decal coordinates stay. weapon-modules@45 and weapon-own-camo@25 are the
27 paints of @44 and @24 made again in the engine's frame: each paint's maps step as in its section
below (over weapon-modules@44 and weapon-decal-uv@28), its build with `--retune 44 <bundle>`, then

```sh
python3 srp-026g/scripts/weapon-own-camo/retune.py --bundle <bundle> --packs "$SKHID_PACKS_DIR" \
    --modules 44 45 --own-camo 24 --stock "$SKHID_STOCK_DB" --base-19 <resources.db.patch_19> \
    --game-data srp-026g/target/release/srp-game-data --note "<what changed>"
```

"Lefty" (3364, the TOZ-34; weapon-modules@34, weapon-decal-uv@18, weapon-own-camo@14) is Leskov's
tale of the Tula gunsmiths (1881) on Tula's gun: the English flea shod by Tula's masters, the
left-hander who forged the nails, and his dying message that muskets are not to be cleaned with
crushed brick. One line runs the gun at mid-height and is the tale in order: the flea's hops as a
row of gouge cuts along the stock, the oval on the receiver where it stands shod in brass, then a
straight groove set with brass tacks out to the muzzle, where the line's brick red is the dust of a
muzzle scoured bare. Along the rib, in the tale's own spelling: "У НАСЪ ТАКЪ ГЛАЗЪ ПРИСТРѢЛЯВШИ"
at the breech and "КИРПИЧОМЪ НЕ ЧИСТИТЬ" by the muzzle. The receiver's two sides share texels, so
the oval is the same on both, the flea facing the muzzle on each. The maps are painted by each
texel's place on the gun (`toz_34_lefty/`: `texmap.py`, `paint.py`, `dds.py`), over the plain gun's
own; the same tools give the same bytes.

```sh
srp-026g/scripts/weapon-own-camo/toz_34_lefty/make_maps.sh "$SKHID_PACKS_DIR/weapon-modules-33/files" <work> <OldStandard-Bold.otf>
python3 srp-026g/scripts/weapon-own-camo/painted.py toz_34_lefty --material weapons/shotguns/toz_34/toz_34 --as levsha \
    --maps <work>/maps --packs "$SKHID_PACKS_DIR" --stock "$SKHID_STOCK_DB" --game-data srp-026g/target/release/srp-game-data \
    --modules 33 34 --decal-uv 17 18 --own-camo 13
```

Not seen in a game: its gloss and Fresnel values follow the TOZ-34 "Victory" paint's ranges.

### Палессе · Across the water

The river rises between two sisters' houses. In winter two sets of tracks cross the ice.
When the water opens up again, the sisters see each other's lights. Each design keeps
the two animals together on one side and sets them on opposite banks on the other.

| Appearance | SOCOM 16 | Ash-12 | FN SCAR-H | VSSK |
| --- | --- | --- | --- | --- |
| High Water · beavers | 3365 | 3368 | 3371 | 3374 |
| First Snow · wolves | 3366 | 3369 | 3372 | 3375 |
| Homeward · lynxes | 3367 | 3370 | 3373 | 3376 |

Each is a separate drop appearance for its own model. The same geometry, normal maps,
decal charts and equipment compatibility carry over from the four standard looks.
The three painted channels are color, gloss and Fresnel. Both model variants refer to
the new materials. The standard models and previously available appearances keep theirs.

The developer inputs for the animal drawings are the original 1992 Belarusian scans on
Wikimedia Commons. Put the original JPEGs for the [beavers](https://commons.wikimedia.org/wiki/File:Belarus-1992-Bill-3-Obverse.jpg),
[wolves](https://commons.wikimedia.org/wiki/File:Belarus-1992-Bill-5-Obverse.jpg) and
[lynxes](https://commons.wikimedia.org/wiki/File:Belarus-1992-Bill-10-Obverse.jpg) in
`$SCANS` under their original filenames. The baker checks the three SHA-256 values.
`notes.js` outlines just the animals. `engrave.js` clips their original hatching into
the new landscapes. Only the baked textures go into the packs.

Use a packs folder containing weapon-modules@34 and its adjacent build record,
weapon-decal-uv@18, weapon-own-camo@14 and weapons-031@13. The last supplies the
SCAR-H's lobby pose. Start with empty output paths for versions 35, 19 and 15.
The tools used for this set were Python 3.13 with NumPy, SciPy and Pillow 13, Node 24,
librsvg 2.63, a C++20 compiler with OpenMP, libpng and srp-game-data.

```sh
src=srp-026g/scripts/weapon-own-camo/palesse
work=$(mktemp -d)
OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=5 python3 "$src/collection.py" \
    --packs "$SKHID_PACKS_DIR" --scans "$SCANS" --out "$work/maps"
python3 "$src/build.py" --maps "$work/maps" --packs "$SKHID_PACKS_DIR" \
    --stock "$SKHID_STOCK_DB" --game-data srp-026g/target/release/srp-game-data
```

The collection shares a source folder. The donor port and the sidecar use
`hand_painted.py` to skip bodies whose prefix names a folder containing
`collection.py`. The builder adds all twelve rows in one pass, writes the
compatibility list, renders both lobby sizes and the wiki pictures, and checks
the materials on both model variants before moving the packs into place.
The art was reviewed on offline renders. In-game lighting and hand occlusion
still need a play test.

### One Short

The night shift at an Odesa cannery is missing a sprat from every tin. The cat
inspecting the line carries a fish on one side of the PKP. The other side has
the bones. Look down on the cover for her eyes, and under the tin for her tracks.
The two wide faces of the tin share UVs, so the lettering sits on the ends.

Appearance 3377 uses both standard PKP models, the standard decal charts and two
private materials. The eight maps keep the plain maps' compression, mip counts
and unpainted blocks. Wear follows the original finish. The colour, gloss, Fresnel
and relief share one ink mask. Base patch 19 supplies the PKP dictionary row,
config and pose for the icon renderer.

From `srp-026g/scripts/weapon-own-camo` with NumPy, SciPy, Pillow (DDS encoding),
Node, resvg and srp-game-data on PATH, use a pack store with the three input
versions and no output versions yet.

```sh
python3 pkp_pecheneg_one_short/make_maps.py \
    "$packs/weapon-modules-35" "$packs/weapon-decal-uv-19" "$maps"
python3 pkp_pecheneg_one_short/build.py --maps "$maps" --packs "$packs" \
    --stock "$game/resources.db" --base-19 "$game/resources.db.patch_19"
```

This produces weapon-modules@36, weapon-decal-uv@20 and weapon-own-camo@16.

### Ravens and First Tide

Six separate appearance items use the ordinary compatibility and drop rules.

| Item | Model | Finish | Drawing |
| --- | --- | --- | --- |
| 3378 | AK-12 | At the Well | A gold drop and a root beneath the ash |
| 3379 | FN SCAR-H | Two Returns | Two ravens bringing back the ends of one cord |
| 3380 | SVD | The Towel | Birds in red cross-stitch over the original wood |
| 3381 | SVU-A | Sun Eater | A flock scattering from an eclipse |
| 3382 | PKP Pecheneg | Last Crossing | A bone raven, a boat and a star |
| 3383 | VSSK | First Tide | A fictional interwar print with cranes, sun rays and surf |

The sources in `scripts/weapon-own-camo/ravens` draw in one coordinate system per
model. Both sides and all its material islands sample that drawing. The baker keeps
the donor's wear in the diffuse and gloss maps. Normal and Fresnel maps remain
shared. A material that also occurs on another item gets a private copy for this
paint. The SVU-A's material and texture stems differ, and its original gloss suffix
precedes the donor version. The packer reads each original channel from the material.

The inputs are weapon-modules@36 with its build record, weapon-decal-uv@20,
weapon-own-camo@16, weapons-031@13, weapons-046@13, the original game database and
the published base patch 19. Use Python 3, NumPy, SciPy, Pillow 13, resvg 0.51 and
srp-game-data. In a packs directory containing the inputs, the second command
writes weapon-modules@37, weapon-decal-uv@21 and weapon-own-camo@17. It also
regenerates the compatibility list and the web icons.

```sh
art=srp-026g/scripts/weapon-own-camo/ravens
python3 "$art/bake.py" "$SKHID_PACKS_DIR/weapon-modules-36/files" "$work/maps"
python3 "$art/collection.py" --maps "$work/maps" --packs "$SKHID_PACKS_DIR" \
    --stock "$SKHID_STOCK_DB" --base-19 "$base19" \
    --game-data srp-026g/target/release/srp-game-data
```

### Рэшта · Small Change

> At Mum’s kiosk I could change a hare for two squirrels all afternoon. I’d walk
> round the kiosk, come back to the window and trade them in again. She always
> called “Next, please!” even when I was the only one there.
>
> Years later I went back. All three notes were still in the till. A rowan had
> grown through the coin tray.

A hare on the green face is worth the two squirrels sharing a berry on the
russet face. Look down at the top to see the hare again where the two colours
weave together. The plates carry no lettering or numerals.

Small Change (3384) goes on the standard NeoStead 2000 (2230). The M2 (3356)
remains a separate appearance. Both use the same mesh. The baker takes the
surface wear from the M2. The new material has its own colour and gloss maps
and shares the standard normal and Fresnel maps. The standard body already
shares its equipment compatibility with another record, so `painted.py`
preserves that direct reference in the new record.

Put the original 1992 Belarusian [one ruble](https://commons.wikimedia.org/wiki/File:Belarus-1992-Bill-1-Obverse.jpg)
and [fifty kopecks](https://commons.wikimedia.org/wiki/File:Belarus-1992-Bill-0.5-Obverse.jpg)
JPEGs in `$SCANS` under their original names. `printwork.py` checks both hashes
before clipping the original engravings. The scans stay outside the packs.

Use Python 3.13, NumPy 2.4, SciPy 1.17, Pillow 13, resvg 0.51 and srp-game-data.
The inputs are weapon-modules@37 with its build record, weapon-decal-uv@21,
weapon-own-camo@17, the stock database and base patch 19. Start with empty
output paths for weapon-modules@38, weapon-decal-uv@22 and weapon-own-camo@18.

```sh
art=srp-026g/scripts/weapon-own-camo/neostead_reshta
work=$(mktemp -d)
OPENBLAS_NUM_THREADS=1 python3 "$art/bake.py" \
    --files "$SKHID_PACKS_DIR/weapon-modules-37/files" --scans "$SCANS" --out "$work/maps"
python3 "$art/build.py" --maps "$work/maps" --packs "$SKHID_PACKS_DIR" \
    --stock "$SKHID_STOCK_DB" --base-19 "$base19" \
    --game-data srp-026g/target/release/srp-game-data
```

### After Hours

These three stories use the standard whole and bare bodies, including their
existing decal coordinates and fits. Each has a separate appearance and icons.

| ID | Appearance | Where to look |
| --- | --- | --- |
| 3385 | RPK-74M “The Last Bar” | A note goes missing every autumn. Turn the model over to find a swallow in its place in the brass cage. |
| 3386 | Pancor Jackhammer “Route Zero” | The midnight tram carries an extra passenger on the way home. Both sides share the ticket, so its lucky number 808808 reads the same in a mirror. |
| 3387 | KRISS Vector “On Hold” | The hotel lobster takes a call from room 000. On the other side the dial replaces the operator and the cord becomes a key tag. |

The art in `scripts/weapon-own-camo/afterhours` consists of original vector
plates for each side and the view from above. Each plate fits the bounds of
the complete model before the surfaces are grouped by material. The order of
the materials in `collection.py` selects the corresponding masks in `bake.py`.
All seven materials have their own diffuse, gloss, Fresnel and normal maps.
`paint_maps.py` handles UV projection and DDS encoding for this set and One Short.

Rebuild from the repository root with Python 3, NumPy, SciPy, Pillow with DDS
encoding, Node, resvg and DejaVu Sans. Use weapon-modules@38 with its build
record, weapon-decal-uv@22 and weapon-own-camo@18. The icon renderer also
reads the stock database, base patch 19 and weapons-046@13. The output pack
paths for weapon-modules@39, weapon-decal-uv@23 and weapon-own-camo@19 must be free.

```sh
art=srp-026g/scripts/weapon-own-camo/afterhours
work=$(mktemp -d)
OPENBLAS_NUM_THREADS=1 python3 "$art/bake.py" \
    "$SKHID_PACKS_DIR/weapon-modules-38" "$SKHID_PACKS_DIR/weapon-decal-uv-22" "$work/maps"
python3 "$art/collection.py" --maps "$work/maps" --packs "$SKHID_PACKS_DIR" \
    --stock "$SKHID_STOCK_DB" --base-19 "$base19" \
    --game-data srp-026g/target/release/srp-game-data
```

### The VSS "Firebird"

"Firebird" (3390, the VSS; weapon-modules@43, weapon-decal-uv@27, weapon-own-camo@23, over
@39/@23/@19) is the Slavic tale of the firebird as one abstract painting in brush strokes. The strokes
follow one flow from the muzzle to the butt and cover the gun's large surfaces, their top and bottom
faces too. The colour tells the tale in order. The suppressor is dark coals, where the golden firebird
flies. Embers cover the forend, where the grey wolf carries Ivan in silver. Smoke and night cover the
receiver and the magazine, where the raven is. The stock is indigo, and the butt holds the dark-gold
orchard of golden apples. Thin ember threads leave the bird and run back through the whole painting.
They are dark by day and glow at night: each of the three materials has an emission map at
strength 0.5 that flickers like the Rem 700 "Soot"'s (0.1 Hz, depth 0.7; `painted.Glow`, see "Glow").
The paint is worn and dusty like 0.69d0's paints. The normals are the plain VSS's.

The maps are painted by each texel's place on the gun (`vss_firebird/`). The side of the gun is one
canvas in millimetres, and the suppressor is its own strip unrolled around the barrel's axis. The
stock's sides and the magazine share mirrored texels, so nothing on them reads one way only. The same
tools give the same bytes.

```sh
src=srp-026g/scripts/weapon-own-camo/vss_firebird
$src/make_maps.sh "$SKHID_PACKS_DIR/weapon-modules-39/files" <work>
python3 $src/build.py --maps <work>/maps --packs "$SKHID_PACKS_DIR" --stock "$SKHID_STOCK_DB" \
    --game-data srp-026g/target/release/srp-game-data
```

The art was reviewed on offline renders, by day and at night. Its look in the game's light has not
been seen yet.

### The Ferryman's Toll

The raven asked for the moon. The ferryman paid with the one in the water.
By morning his boat had come back alone.

The TOZ-34 appearance (3388) has one river. Follow the crescent into the long
feathers, past the empty boat and along the two gold banks visible from above.
`toz_34_moonwake/bake.py` projects `river.svg` across the original surface,
keeps the grain and worn edges, and uses the original normal map. Both models
use the `obolus` material. Its emission map gives the moon and the raven's eye
a warm glow and the water a cooler one. The native shader pulses once every
four seconds (see [emission](renderer-026g.md#33-emission-gbuffer_emissive_passps)).

Rebuild with Python 3.13, NumPy 2.4.4, SciPy 1.17.1, Pillow 12.2 and resvg 0.50.
Keep weapon-modules@43 and its build record, weapon-decal-uv@27 and
weapon-own-camo@23 in the packs directory. The script creates weapon-modules@44,
weapon-decal-uv@28 and weapon-own-camo@24, including both lobby icons, and
writes the wiki image and the compatibility list.

```sh
art=srp-026g/scripts/weapon-own-camo/toz_34_moonwake
OPENBLAS_NUM_THREADS=1 python3 "$art/build.py" \
    --packs "$SKHID_PACKS_DIR" --stock "$SKHID_STOCK_DB" \
    --game-data srp-026g/target/release/srp-game-data
```

### Rising Sun

One Last Bun (3391), Save Room (3392), Cut Here (3393), Five More Minutes
(3394) and Soft Reset (3395) each have one side view in
`scripts/weapon-own-camo/risingsun`. Five More Minutes uses the second
illustration with the sleeper and the crabs. Soft Reset uses the original
red bubble and headphones on the pink background. Each
composition spans the complete model. All surfaces use the same projection
bounds, including the fourth surface that Save Room has only when assembled.

Use Python 3.13 with Pillow, NumPy and SciPy, and resvg 0.51. Start with
weapon-modules@45 and its build record, weapon-decal-uv@28, weapon-own-camo@25
and weapons-031@13, weapons-046@13 and weapons-069@19. This first step writes
weapon-modules@49, weapon-decal-uv@32 and weapon-own-camo@27.

```sh
art=srp-026g/scripts/weapon-own-camo/risingsun
export OPENBLAS_NUM_THREADS=1
python3 "$art/project.py" "$SKHID_PACKS_DIR/weapon-modules-45" "$work/maps"
python3 "$art/collection.py" --maps "$work/maps" --packs "$SKHID_PACKS_DIR" \
    --stock "$SKHID_STOCK_DB" --base-19 "$SKHID_STOCK_DB.patch_19" \
    --game-data srp-026g/target/release/srp-game-data
```

#### The crab dance

In first person the eleven crabs on Five More Minutes lean in opposite
directions on the third, sixth and every subsequent third headshot kill
in one life. Two full swings and one small swing take about two seconds.
The little crab on the sleeper stays with the drawing.

The HUD contributes one confirmed line per death. Only the local player's
headshot icon counts, including a headshot with extra icons. Other kills
leave the count alone. The count can advance during the dance. Each new
group of three starts the motion again. Death or match start clears both
the count and the motion. The player's spawn time separates lives, so a
line from before a respawn cannot count in the new life. All of this
runs on the client. No extra match data is saved or transmitted.

Run the last step after building the five illustrations. It needs london-v042@7
and produces weapon-modules@50 and weapon-decal-uv@33.

```sh
python3 "$art/dance.py" --packs "$SKHID_PACKS_DIR" --stock "$SKHID_STOCK_DB" \
    --game-data srp-026g/target/release/srp-game-data
```

The diffuse texture stays in place. The four poses share a 2048² BC3
sheet in the Fresnel slot. Alpha holds the original Fresnel field.
Only this material has the exact Fresnel floor 2⁻¹⁷ that selects this
layout. Each quadrant stores only the 24 × 24 regions that differ in
at least one pose, with a four-pixel border for filtering. A central
directory maps the original coordinates to each region. Empty entries
keep the diffuse sample. All smaller mips leave the directory blank, so
a client waiting for the full texture still displays the original drawing.

On an unbaked foreground draw the first two
channel values give a tile centre, each 0.25 or 0.75. Only 1 selects the
decal coordinates. A surface with an existing bake keeps its decals and
the neutral pose. The linked-client fixture in
`check_weapon_bake_coordinates_026g.py` drives synthetic feed lines through
the HUD and checks the third and sixth headshots, a respawn, repeated
lines, normal kills, intervening world draws and existing bakes.

### The per-draw channel binding

At `gbuffer.bake_coordinates`, the native filter in `bake_bound_026g.asm`
leaves every bound draw to the Rust handler. Two consecutive surfaces with
the same mask can use different program buffers. Each buffer still needs
the value, even when both masks are zero.

The filter follows `set_ps_constant` at 0x132A90. It compares the host
stamp with the global backend stamp and checks for a missing slot. For an
unbound world draw the only effect is the backend's call counter. The
first-person case (`first_person_026g.inc`, the test patch 213's hi-Z
answer and `Drawn::of_surface` use too) still enters Rust because the pose clock can settle
during that draw. The generated hook saves flags across the filter and
replays the original instructions on both paths.

The revision 95 archives have 9,058 SM4 `gbuffer_pass.ps` files. All 184
with the channel host declare it at byte 32. The filter uses the current
binding, independent of the program name or the archive revision.

### H&K 416A5 Red Dusk

Red Dusk (3396) fits the H&K 416A5 (2218). The raven sits on the stock.
Only the sun behind it emits light, with a ten-second period. The print
covers the factory magazine, grip, receiver and handguard as well. Fitted
parts retain their own materials.

The [artwork and layout](../../scripts/weapon-own-camo/hk416_red_dusk)
use the same projection as Ravens. Use Python 3.13, NumPy, SciPy, Pillow
with DDS support and resvg 0.51. Start with weapon-modules@82 and its
record, weapon-decal-uv@50, weapon-own-camo@27, weapons-031@13 and
weapons-046@13. The builder also reads the stock database and base patch 19.

```sh
art=srp-026g/scripts/weapon-own-camo/hk416_red_dusk
python3 "$art/build.py" --maps "$work/maps" --packs "$SKHID_PACKS_DIR" \
    --stock "$SKHID_STOCK_DB" --base-19 "$patches/resources.db.patch_19" \
    --game-data srp-026g/target/release/srp-game-data
```

The outputs are weapon-modules@83, weapon-decal-uv@51 and weapon-own-camo@28.
The builder follows the full and bare paths in the v5 record so the bare
model uses the current attachment slots. It checks every existing icon and
item against the previous pack, including the PPSh event paint whose model
is switched later by the PPSh edit list.

### ASh-12 The Pilgrim

The Pilgrim (3398) fits the ASh-12 (364). The [plate and source
credits](../../scripts/weapon-own-camo/ash_12_pilgrim/SOURCES.md) accompany
the builder. Separate strips take the drawing over the top of the stock
and fore-end and around the edges of the magazine. Only the body diffuse
and roughness maps change. The bare model keeps the same projection, so
fitted parts keep their own finish.

Use the Red Dusk tools with weapon-modules@83 and its record, weapon-decal-uv@51,
weapon-own-camo@28, weapons-031@13 and weapons-046@13.

```sh
art=srp-026g/scripts/weapon-own-camo/ash_12_pilgrim
python3 "$art/build.py" --maps "$work/maps" --packs "$SKHID_PACKS_DIR" \
    --stock "$SKHID_STOCK_DB" --base-19 "$patches/resources.db.patch_19" \
    --game-data srp-026g/target/release/srp-game-data
```

The outputs are weapon-modules@85 and its record, weapon-decal-uv@53 and
weapon-own-camo@30. The builder checks the previous icons and item configs
before adding the new paint.

### Catland

The [four plates and original scans](../../scripts/weapon-own-camo/catland/SOURCES.md)
use one Louis Wain illustration per weapon. The projector seats the parts in
the lobby idle pose before placing the drawing. Captions wrap around the
fore-end of the FN FNC, the Val’s suppressor and the side of the MP7.
The FAMAS carries the night scene across the stock, handle and magazine.

| Item | Weapon | Finish |
| --- | --- | --- |
| 3467 | FN FNC (2216) | Love, Myself |
| 3468 | AS Val (307) | The Duet |
| 3469 | FAMAS (2291) | Till Morning |
| 3470 | H&K MP7 (2220) | Love Set |

Weapon appearances can use 3260–3399 and 3460–3499. The intervening
3400–3459 and modifications 132140–132199 belong to armour appearances.
The icon cell and modification still follow directly from the item ID.

Use the Red Dusk tools with weapon-modules@85 and its record, weapon-decal-uv@53,
weapon-own-camo@30, weapons-031@13, weapons-046@13, weapons-069@20 and
rifle-scopes@19. The FAMAS shares textures with weapons-069. The MP7 also
reads the scope pack and stock textures.

```sh
art=srp-026g/scripts/weapon-own-camo/catland
for step in project collection; do
    python3 "$art/$step.py" --maps "$work/maps" --packs "$SKHID_PACKS_DIR" \
        --stock "$SKHID_STOCK_DB" --base-19 "$patches/resources.db.patch_19" \
        --game-data srp-026g/target/release/srp-game-data || exit 1
done
```

The outputs are weapon-modules@86 and its record, weapon-decal-uv@54 and
weapon-own-camo@31. The 13 materials change only diffuse and roughness.
The FN FNC, FAMAS and MP7 carry painted magazines on the complete models.
Fitted magazines keep their own finish.
