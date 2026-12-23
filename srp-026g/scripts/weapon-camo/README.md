# weapon-camo: the textures that let a weapon wear a camouflage

The rules and the engine: `srp-026g/docs/notes/weapon-camo.md`. The exe side is client patch 44
(`client-patches/weapon_camo_026g.asm`).

A camouflage reaches a weapon in three pieces, all made by `release/build-content` from the
content manifest (`release/content.tsv`), never by hand:

1. `<diffuse>_aoac.dds` (+ `.options`) beside each diffuse a gun's body draws: the mask.
   Every gun draws its 0.69d0 body (`docs/notes/remodel-069.md`), so the masks are those of the
   bodies' textures: the pack `weapon-modules` holds its own, and `weapons-069-camo` those of the
   textures the weapons-069 pack brought (the bodies draw them too);
2. `parameters/camo_available` and a `data` table (`camo_scale`) in the weapons' configs:
   `../content-edit/weapon-camo-1.json` and the later `weapon-camo-*` lists, then
   `weapon-decals-1.json` (decals, client patch 47);
3. the server reads both from its game data built of that patch (camouflage into slot 2 of a weapon).

## Which texels are painted

`weapon_camo.py` reads the rule off the models, with no table: the whole gun is painted. Bare are

- a part a fit replaces: a surface of the whole body that the bare body lacks (a muzzle device, a
  detachable suppressor, detachable sights, a barrel nut, the Glock 17's barrel), as every fitted
  module is drawn plain. The gun's own handguard is such a part too and is painted: its module is
  one of `modules_069/forends_handguards`;
- cartridges: a texture under `weapons/ammo/`, and the texels of the triangles on a cartridge's
  bone (`patron`, `bn_patron03`, `patron_lenta2`, `lenta_in` ...). The rounds seen in a magazine
  are on the magazine's bone and drawn with the same texels, so they stay bare with them.

A texture is one mask for everything that draws it. Where a replaced part and the body use the
same texels they are painted: a few square centimetres of the M4A1's and the Vepr's sights and of
the Vityaz's muzzle brake. A replaced part that shares a quarter of its texels with its gun's body
or more is painted whole, not in patches: the 9A-91's and the VSK-94's suppressor, drawn with the
texels of the receiver's cover (31 %). A texture several guns draw is painted wherever one of them
paints it. Paint spreads six texels
into the texels nothing uses (the bake samples across a part's edge at lower mips), never onto a
bare part's. Every texture gets a mask, one that paints nothing where nothing is painted: a
surface of a camouflaged gun without its `_aoac` fails to load.

The aoac: G the mask, B the plain texture's fine shading on painted parts (×4, 0.5 elsewhere), R
its broad shading (to 0.3, 1 elsewhere), so the camouflage keeps the part's wear and edges. DXT1
with mips, the stock files' header.

A dial and a bowstring (`UNPAINTED`) stay bare too, whole textures. A surface with no G-buffer
texture (glass) has no mask, and the exe asks for no bake of it (`weapon_camo.rs`).

## Making the packs

A full build of `weapon-modules` (`../weapon-modules/make_pack.sh`, step 3) makes its masks. When
only the masks change (the tool, its rule), without porting anything:

```bash
SKHID_PACKS_DIR=... ./make_packs.sh <weapon-modules version> <its new version> <weapons-069-camo's new version>
```

It makes the masks over the source pack's models, writes `weapon-modules@<new>` (the source's
files, its masks made again) and `weapons-069-camo@<new>`, and prints each pack.json's sha256 for
its row of `release/content.tsv`. Needs Python with numpy and Pillow. 2026-12-01, from
weapon-modules@19: 239 textures of 102 bodies, 207 in `weapon-modules@21` and 32 in
`weapons-069-camo@7`; 24 are plain (cartridges, muzzle devices, detachable sights).

To look at the masks: `weapon_camo.py <bundle> <aoac .options> <out> --previews <folder> --camo
<camouflage .dds>` writes, per texture, the plain texture, the mask and the bake the game makes
(`bake()`, checked against the game's own bake of the AK-12 with the City camouflage).

## The Metro guns

`metro-weapons-camo@1` (40 textures) and `metro-weapons-hard-camo@1` (30) are the masks of the 14
workshop guns, which `metro-weapons@2` and `metro-weapons-hard@1` gave `camo_available` and no
`_aoac`: a camouflage on one showed nothing, and each bake logged failed cooks
(`docs/notes/log-errors.md`). The first holds one mask more, the premium AK-74N's short magazine.
The bundle is the models of `metro-models.txt` with their materials and textures, taken out of the
game data (`srp-game-data get`); the kept ones are the masks the game data lacked:

```bash
python3 -I weapon_camo.py <bundle> <aoac .options> <out> --models metro-models.txt \
    --keep <the missing masks> --pack metro-weapons-camo@1
```

## Earlier packs

`weapon-camo@1`, `weapons-031-camo@2` and `weapons-046-camo@2` are the masks of the guns' models
before the 0.69d0 bodies. No gun draws those textures now; the packs stay as released, and their
tables and the page that picked parts by hand are gone with the rule that needed them.
