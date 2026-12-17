# AK-74 and RPD shop attachments

The AK-74 (2296) is the short, single-magazine build. The player can buy
the paired magazine (2682), full-length barrel (2683), RPD bipod (2684),
AK-74 bipod (2685) and alternate AK-74 stock (2686) for 6,000 silver each.
The Leupold V2 x6 (2121) costs 17,000 silver in Optics.

## Balance

All sixteen AK-74 models inherit the final AK-74M tuning on main, including
0.51 damage, 0.225 s aim time and 650 rounds per minute. The first shot
scales recoil by 0.24. After that only the upward multiplier grows, by
0.30 per shot to 1.44 at shot 5. The side ranges stay the AK-74M's and
apply at full scale from shot two. A gap of at least 150 ms restarts the
curve (200 ms until 2026-12-17; the owner: "buff ak74 next shot should start
somewhat faster so clicking makes even more sense"; the gap between two
shots of a held trigger is 92 ms at 650 rounds per minute, so automatic fire
still climbs). The usual camera limit still applies.

## Lobby and profile

There is one AK-74 item (2296) and one RPD item (77). Both keep their
dictionary ID when a part is fitted or removed. The following numbers
select AK-74 bodies in `gameplay/weapon_modules.srpm`.

| Body | Neither | Paired magazine | Full-length barrel | Both |
| --- | --- | --- | --- | --- |
| AK-74 | 2296 | 2297 | 2298 | 2299 |
| AK-74 with bipod | 2301 | 2302 | 2303 | 2304 |
| AK-74 with alternate stock | 2305 | 2306 | 2307 | 2308 |
| AK-74 with both | 2309 | 2310 | 2311 | 2312 |

The alternate stock replaces only surface 06 in both the whole and bare models.
It uses the same skeleton, animations and balance as the original.

The RPD uses body 77 by default and 2300 with the bipod. Its appearance changes
and its match parameters stay the same. The old RPD right-click operation
is disabled. The Keeper helmet still uses that operation.

* `weapons-stk2-config-1.json` supplies both entries in the dictionary's
  `srp_module_sets`. Each `bodies` row maps the fitted parts to an existing
  model. The `legacy` rows map retired v101 items to their parts for profile
  migration. The old numbers survive only as body keys and migration inputs.
* Upgrade slots 7 to 10 use the lobby's attach and detach messages. A fitted
  part applies a hidden global modification specific to its weapon and slot.
  These five modifications (9990 to 9994) have zero drop weight. They leave
  the inventory ID, condition, rolls, other upgrades and kit references intact.
* The RPD and AK-74 each accept only their own bipod. One owned part works
  across compatible items. Selling the last copy removes just that part from
  every affected item.

The fourth attachment filter groups these five items under Other.
The panel shows up to four full-size slots. Longer lists show the top
11 pixels of the next slot below the fourth row. Like the inventory,
the scrollbar uses 20 steps per row and a 500 ms Strong.easeOut tween.
The thumb and slots move together. Dragging or fitting an item reveals its slot.
The title and Confirm button stay in place.

## Optics

The carrier belongs to the scopes that request it. The plain AK-74 uses
the whole body. A fitted part can select a different bare body with its
stock sights, even with no optic or muzzle device. Both paths omit the
carrier. The original front island of surface 04 stays on both bodies.

Leupold V2 x6 (2121) fits all sixteen AK-74 configurations and 14 other
weapons. Their painted bodies inherit these fits. The Saiga-12K and
Saiga-12S models use the existing medium carrier chain
from item 2110, including on all three painted variants. The V2 keeps its
own camera and reticle. The other models use the original Leupold (2119)
carrier chains. The four Vepr models are excluded because
their geometry enters the front glass. The bottom piece of the V2 mesh
is centred under its two rings so it stays on the shorter carriers.
The lobby reads the additional pairs from `scope-modules-1.json`. One
AK-74 pair in `weapons-stk2-items-1.json` covers all sixteen bodies.

The idle view separates the two discs of the supplied fifth surface from
the painted shell. Their radial UVs sample the same transparent glass
material as the other shop optics. The aimed view keeps the rear ring and
uses the game's 6x first-person lens, crosshair and lit centre. The pack
transforms those three surfaces and the eye together. Each item retains
its own model names, icon and modification.

## The paired magazine

| Reload | First, swap | Next, replace | Without the part |
| --- | ---: | ---: | ---: |
| Tactical | 2.0 s | 2.8 s | 2.4 s |
| Empty | 3.2 s | 4.0 s | 3.4 s |

Modification 9990 marks the paired magazine in `data/srp_part_7` and
`data/srp_paired_mag` and replaces the hand and item tracks. The reload
state uses the first tactical take to set the playback rate for all four
takes. The factor 2.0 / 2.4 preserves the effect of reload rolls. Each
empty take gets its duration from its own clip.

`paired.py` makes four hand tracks at 30 Hz. The two item tracks share
their timing with the hands until the tactical take ends. The empty take
continues through the last two sound cues. The quick and slow commit events
occur at frames 39.68 and 63.68. The quick take replaces the reach for a
fresh pair with a single motion from frame 12 to frame 40. The animation
keeps the original grasp relative to the moving mesh. The HUD wrist follows
the same controller. The slow take starts in the second pose and replaces
the pair out of frame.

In state 314 the paired builds use two otherwise identical posture banks.
The saved hand handle identifies both the take and its bank. The next
bank changes on the reload commit, so interruption before the commit keeps
the same turn. The end callback applying the same commit is idempotent.
Per-life, per-slot state travels in the optional sight record. Version 2
uses bit 2 of each slot tag for a pending slow reload with rounds left
in the first. Version 3 uses bits 2 and 3. The four values are the initial
pair, second with rounds left in the first, second with an empty first
and first again with an empty second. Both initial uses keep version 1.

The reserve stack includes the rounds left in the first magazine. When
only a partial spare remains, the seat exchanges the counts directly.
For example, `12/30` becomes `30/12`. After firing 20, reloading at
`10/12` gives `12/10`. Switching back gives `10/12`. If the second runs
dry instead, the slow take returns the first with `12/0`. An empty
swap from `0/30` ends at `30/0`. With a full replacement available the
game still tops up from the stack. A clip whose saved starting side
differs from the current side has already committed. Its later events
skip the load and still finish the reload.

The close-up rim
and recessed floor follow the pair. Two independent gold details use
previously unweighted bones 8 and 0 in the draw copy. A spent magazine
hides its detail inside the opaque shell.

The two parallel shells share a bone. The spare moves from one side of
the model to the other. A 44 mm lateral shift with 14 mm stagger in
model space matches the translation in the animation. Outside reloads,
the draw hook applies the same translation to a copy of the ten-bone
pose. The lying model uses it on its bind pose. During a reload only
the clip supplies the translation.

At death the drop takes the slot's turn. A pending pickup holds it until
the switch installs the gun. The pickup record stays 29 bytes. Version 9
sets bit 4 of byte 1 for a shifted drop and bit 2 of byte 19 for a shifted
pending pickup. Version 10 extends these fields to two bits each,
using the slot tags described above. With neither field set version 8
is canonical.
The server and client both parse the record through `weapon_pickup::Record`.

## Assets

* `weapons-stk2-items-1.json` supplies one AK-74 item and its compatibility
  rows. `weapons-stk2-config-1.json` copies the final AK-74M after the
  balance, animation and sound changes to `wpn_ak74_tactical.options`.
  All sixteen builds have its two ammo choices and 37 modules, including the Leupold V2 x6.
  Its exclusive appearance 3269 stays with the AK-74M.
* The donor is `weapons-stk2@2` from PR #2353 (036ce08791). The pack builder
  compares its skeleton and bind pose with the AK-74M. It uses the remodel's
  material settings with the donor textures, increased roughness and reduced
  specular highlights. The 2048 px material maps are compiled from the
  original 1024 px TGAs before block compression. The material uses a
  finer and quieter detail normal. The source PSDs have the same size
  as the TGAs.
  The masks are `weapons-stk2-camo@1`.
* `build.py` makes the sixteen bodies and rigid parts from the donor triangles.
  `modules.py` extends the version 4 table using the AK-74M's fit and pose
  spans. Build the decal pack after the RPD and paint additions.
* All AK-74 builds use lobby cell [12, 6] and kill-feed icon 101. The
  old long-barrel cell [11, 6] and icon 100 remain in the art pack.
  `shop.py` makes five preview models in column 8,
  rows 11 through 14 and 16. The scope in row 15 uses the same renderer
  and framing as the other shop optics.

## Rebuilding the private packs

From the repository root, with NumPy, SciPy, Pillow, ImageMagick 7 and the existing
`weapon-decal-uv` unwrap tool, the shared optic build used the following inputs.
Use fresh output versions when rebuilding. Existing versions are refused.
The material, animation and decal outputs are unchanged, so the manifest
keeps art pack 14 and decal pack 45.
Keep the input packs, the modules sidecar and the destinations on one
filesystem so unchanged files can be hard-linked.

```sh
python3 -I srp-026g/scripts/weapons-stk2/build.py \
  --packs "$SKHID_PACKS_DIR" --modules 59 76 --decal-uv 34 47 --assets 17 --tir3 "$work/tir3/3" --textures "$work/atlas-original" \
  --clips "$work/refs/animations/single/weapons/srp_reload/wpn_ak_74m" \
  --unwrap "$HOME/.cache/weapon-own-camo-all/bin/unwrap-weapon"
python3 -I srp-026g/scripts/scope-reticles/pack.py "$SKHID_PACKS_DIR/weapon-modules-76" 77 --texture-options
python3 -I srp-026g/scripts/weapons-stk2/shop.py \
  --modules "$SKHID_PACKS_DIR/weapon-modules-77/files" \
  --stock "$work/rpd" --art "$SKHID_PACKS_DIR/weapons-stk2-14/files" \
  --out "$SKHID_PACKS_DIR/weapon-parts-11"
```

Use the mounted tree saved by the verification step below, including
the standing pose, player skeleton and hand model. The STK2 input is
`xr2-prog/resources/exported/models/item/weapon/ak74/ak74_4tir3.model`.
Extract `vertices` and `indices` for `render/ak74_02_s` and `render/ak74_05_s`
under `$work/tir3/3` with `srp-game-data get`. The four files are hash-checked.
Keep the TGAs from `xr2-prog/resources/sources/textures/item/weapon/ak74`
in `$work/atlas-original`.
Only the nine islands of the bipod are added to the existing second
surface. The fifth surface goes into the separate scope models.
Under `$work/rpd` keep the mounted `material_instances/weapons/rpd.material` and the four
`textures/weapons/rpd/rpd*.dds` maps at their archive paths.

Record the printed versions and hashes in `release/content.tsv`.
Use `tools/check` with the individual names `weapon-modules-fits`,
`weapon-modules-table`, `scope-modules`, `weapon-iron-sights`, `weapon-decal-uv`,
`content-edit`, `localization` and `weapon-kit`. The table test resolves
every combination including empty slots, 20 × 12 × 8 per form.

## Local checks on 2026-12-16

The local build used the published base through 99, the combined test
archive at 100 and a single lens mesh at 101. The latter is the only file
that differs between module packs 70 and 71. The local test archive at
102 adds the inventory scrollbar to the attachment pane and updates the
scope name in all twelve languages. Local build 103 adds the stock,
the angled scope icon and the four reload bonus rows. The owner tried
that build in the game. The following earlier results cover the original
eight configurations.

* Ruffle verified that the two lists use independent instances of the same
  scrollbar. The thumb on the six-slot page spans 364 of 546 pixels. Ruffle
  checked the four-row frame at all three scroll positions, returning
  from Appearance, inventory updates, dragging, double-clicking a hidden
  slot and retaining the fitted scope's reticle when it scrolls offscreen.
* The module table test resolved 15,360 combinations on the eight bodies.
  The in-memory account bought the scope for 17,000 silver and kept it
  through all twelve reversible AK-74 changes.
* The mounted archive check passed for both unscoped paths, the separate
  lens materials, centred texture coordinates and reticle geometry. The
  rendered view still needs a player check.
* The session tests passed 655 cases. The starter-kit persistence case
  still encounters missing modification 1374 in the bundled game data,
  as in the earlier run before the scope change. Session Clippy passed.

The final seven-slot layout passed the Ruffle check (`cc6ba8c0ffc3`).
Its clipped area is 563 pixels high. Confirm starts at y=622. The check
covers wheel motion over both the thumb and a slot, successive ticks,
snapping after a partial drag, the next visible edge and all four positions.
It also reads the four paired reload lines in all twelve languages.

For module pack 75, the offline fit check used `preview_eyes` to place the
bare body and its parts in the optic's frame on all 60 supported models.
Rays along both sides of the base found contact near both ends. No body
or carrier triangles reached the glass or upper shell. The lens, reticle
and centre dot stayed centred on the resolved camera. This check covered
the static models with the scope fitted on its own.

The same offline check passed on the five Saiga bodies in module pack 77.
The lobby gained two pairs for the Saiga-12K and Saiga-12S. The three
painted variants inherit those choices. Comparing all 255 models against
pack 75 showed no changes to any other fit.

## Checking a local content build

This change needs the composed tables and atlas. Use
`release/build-content <local-number> --slow --out <folder>` for local tests.
Check the mounted archives in load order, including that local patch last.
The following example assumes the base through 96 and patches 97 to 101.
The account example buys the new scope and exercises installation and removal in memory.

```sh
python3 -I srp-026g/scripts/weapons-stk2/verify.py \
  --tool srp-026g/target/release/srp-game-data --db "$archives/resources.db.base_96" \
  --patch "$archives/resources.db.patch_97" --patch "$archives/resources.db.patch_98" \
  --patch "$archives/resources.db.patch_99" --patch "$archives/resources.db.patch_100" \
  --patch "$archives/resources.db.patch_101" --patch "$patch" --ffmpeg ffmpeg --contacts "$work/refs"
python3 -I srp-026g/scripts/weapons-stk2/contacts.py "$work/refs" \
  "$SKHID_PACKS_DIR/weapon-modules-82/files" > "$work/contacts.tsv"
tools/dev cargo run --manifest-path srp-026g/Cargo.toml -p session \
  --example check-weapon-forms -- "$folder/server-game-data.db"
```

The contact scan reads the paired clip substitutions from the mounted
global modifications and checks all four original paired models.
The two shells occupy the same seat in turn within 0.01 mm and each take
ends within 0.01 mm of the next take's start in item space. It then samples
the HUD hands during idle, aim, draw, hide, fire and all six reload takes.
Values estimate how far a hand vertex lies behind
a nearby surface in millimetres. Use the AK-74M columns for comparison.
This can flag a displaced rig but cannot prove there is no clipping.

In a local game, test both installation orders and each removal with one
item in two kits. Check the lobby preview, HUD, observer view and kill feed.
Compare all four paired takes, their sounds and interruptions around the
commit event. Check the second magazine in hands and on the dropped
model before and after respawn. A second player should pick it up in the
same pose and get the slow take next. Check the RPD preview before and
after purchasing its bipod. Check each AK-74 build with and without its
separate bipod and confirm both bipods are exclusive to their own host.

On the six-slot page, check the wheel, track and draggable thumb. Fit and remove
the Leupold V2 x6 while other slots are filled and again on an empty AK-74.
Check the glass at rest, the reticle in the aimed view, and the clear view
after removal. `verify.py` checks the mounted meshes and material bindings
for these paths. Rendering and appearance still need an in-game check.
