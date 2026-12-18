# Parts guns wear (0.69d0's forends, pistol grips, handles, magazines, stocks)

The owner, 2026-12-17: "bring in more modules from 0.69, just like we did for ak74 ... they shouldn't
give any stats and be visual only"; his picks: the tactical forends, the AK pistol grips and the
Armacon charging handle, the AKMSU, KS-23 and Winchester stocks (the Mauser's holster stock with
them), the magazines ("we can support different size mags, they are slower to reload but are
bigger"). Not: lasers, silencers, small internals, backup sights, bare rails and clamps. The PPSh,
the same day: "it should be 1 + module" (one PPSh, the drum a magazine part).

## A weapon keeps its identity (#4190)

A part is a shop attachment (6,000 silver). The stock attach and detach requests
place it in a logical slot on the gun. Its inventory id, dictionary id, condition,
rolls, paint and kit places stay the same. A player can use one owned part on
every compatible gun. Each gun must still accept all the other fitted parts,
optics and devices after any change.

| Slot | Part |
| --- | --- |
| 7 | Magazine |
| 8 | Barrel |
| 9 | Bipod |
| 10 | Stock |
| 11 | Forend |
| 12 | Pistol grip |
| 13 | Charging handle |

The dictionary's `srp_module_sets` is the shared source for the account, lobby
and game. A set contains the base weapon id, labelled slots, compatible part ids
and one modification id per gun and part. `legacy` lists the retired v101 ids
and what each had fitted. These ids are reserved for loading older accounts
and history. The AK-74 and RPD also have `bodies` mapping selections to model
records in `weapon_modules.srpm`.

The other guns use 0.69d0's `module_to_item_links` and the sidecar's explicit
links, including the PPSh drum. A part must fit the gun's own sockets and
differ from its standard part. Patch 161 draws the selected parts over the
bare weapon (`<item>_bare_parts`) or the bare version of its paint. A grip on
a new forend uses that forend's rail. The 53 paints on these guns have their
own records and use the same compatible parts.

## How a selection travels

The item's modification list has eight places. Up to five parts and three
rolls fit together. A part travels as an ordinary modification id with state
zero. This leaves the weapon kit record for its existing attachments.
`part_sets` in `scripts/content-edit/content_edit.py` writes these ids into
both the dictionary and `gameplay/items/modifications/modifications.options`.
Every part row has `srp_part`, `srp_base` and zero drop weight. The client
looks it up in the global modification table. The lobby's `PartMods` table
uses the same ids to recover attachments and magazine numbers.

A type 3 modifier adds `data/srp_part_<slot>` with the part's dictionary id.
For magazines with a different capacity, type 0 sets
`parameters/magazine_capacity`. The usual reload factor is
`1 + 0.5 × (new capacity / old capacity - 1)`. The modification supplies
`parameters/srp_reload_factor` separately. The reload state multiplies the
cooked time by that factor, preserving the effect of percentage rolls.
Putting both changes on `reload_time` would sum the deltas.
The dictionary fit includes the resulting capacity and both times in seconds.

Ordinary magazines keep the shared weapon's reload tracks and seat events.
Only the PPSh drum and paired magazine need a new animation bank. Type 0
modifiers address the eight hands and two item entries in the reload state
by integer array index. The paired magazine also sets `data/srp_paired_mag`.

## The PPSh and its drum

0.69d0 has two items on one model and one rig, `ppsh` (its box magazine) and `ppsh_drum` (the 71-round
drum), each with its own reload clips; ours were two shop guns, the PPSh (106: the remodel on the
0.26g rig, 0.26g's clips) and the PPSh-41 "Drum" (2295, pack weapons-069: 0.69d0's rig, clips and hand
points). The owner: "there is no Drum, just PPSh which can roll it ... the drum is just an
attachment"; of build 101, "internally there are still two ppsh versions"; and of the next, "it is
not just a drum being an attachment ... like any other mag ... it fits the model very well". One
gun, 0.69d0's, and the drum one of its magazine parts like any other gun's (`fix/ppsh-one-gun`,
`fix/ppsh-drum-plain-magazine`, 2026-12-17):

- Its body, rig, clips, hand points and eye are 0.69d0's, for both magazines. The two bodies were one
  mesh (`ppsh_s` byte for byte, the same bind pose and skeleton): only the rig's locators (hand points,
  `aim`, fire and scope points) and the clips differed. The remodel sidecar puts the PPSh on 0.69d0's
  rig (`remodel-069d.json`: `models/weapons/smg/ppsh/ppsh.skinned_model`, pack weapons-069's model of
  0.69d0's PPSh), and weapon-modules@82 gives its two bodies those locators and its record theirs (eye,
  slots, aimed poses: `scripts/weapon-parts/rerig.py`).
- Its states are 0.69d0's PPSh's as pack weapons-069 ported them (`ppsh-069-1.json` `set_value`: idle
  and fire with their empty clips, show, hide, the 0.69d0 sounds); its reload is 0.69d0's box
  magazine's two clips (reload_tactic, reload; pack ppsh-reload-069), timed to its 2.775 / 3.7 s
  (`reload-timings-1.json`). It keeps its stats, times and price. Its iron sights' aim is 0.69d0's
  line, 0 (`iron_sights.tsv`: -0.2138 on the 0.26g rig).
- The standard magazine is module 1402. Equipping the drum (2740) on
  weapon 106 supplies modification 10022, 71 rounds and tactical/empty
  reloads of 4.202 / 5.603 s. The PPSh uses the drum's two hand and two
  item tracks under `animations/single/weapons/srp_reload/wpn_106_mag_2740/`.
  The generator retimes these once from pack ppsh-reload-069 and adds the
  magazine commit channel. All four views share the same two hand tracks.
- Historical gun 2295 and the v101 drum form 3853 both correspond to
  the PPSh with the drum fitted. Its event paint (3312) belongs to weapon
  106 and supports either magazine. The retired gun stays out of the
  shop and drop tables.
- Its fits are the PPSh's and the Drum's together (the same nine scopes; neither took a muzzle device,
  grip or second sight): `same_fits` with weapon-modules@81 against @82, the PPSh as the PPSh and the
  Drum as the PPSh wearing the drum (`106=106 2295=106+2740 3312=3312`), 30 kits, none differ; the
  other 254 guns' 244,722 kits are @81's.
The PPSh uses the same stats, history, wiki entry and inventory position
regardless of magazine. Its match level is zero. Roulette, Arms Race and
Faction Wars get the same base gun from the pool.

weapon-modules@80 changed the 30 guns' own parts, so `same_fits` (an example of the weapon-modules
crate) compared every gun of @77's table with @80's, with no part worn: 255 guns and paints, 244,732
kits of a scope, a muzzle device, a grip and a second sight on either side, each taken or refused alike
(the fits the same).

## Sets

The 30 sets below have 85 compatible gun/part pairs. Their 353 historical
ids (3501–3853) are conversion data in `weapon-parts-config-1.json`.
The number of possible selections includes the standard configuration.

| Gun | Selections | Forends | Pistol grips | Handle | Magazines | Stocks |
| --- | ---: | --- | --- | --- | --- | --- |
| AK-74M (3), AK-74N (306) | 54 | Midwest, Redheat | Zenit RK-3, AKM plywood | Armacon | 45; the other 30 (bakelite / plastic) | |
| Vepr (216) | 48 | LCT PK-151 | RK-3, plywood | Armacon | 45, bakelite 30, plastic 30 | |
| AKMSU (2290) | 48 | Zenit B-11 | RK-3, bakelite | Armacon | RPK 40 | FAB-Defense bracket |
| AKS-74U (13) | 36 | Redheat custom | RK-3, plywood | Armacon | 45, plastic 30 | |
| AKM (80) | 36 | Midwest, Redheat | RK-3, bakelite | Armacon | RPK 40 | |
| RPK-74M (222) | 36 | Redheat | RK-3, plywood | Armacon | bakelite 30, plastic 30 | |
| M4A1 (2217), L85A2 (2272) | 8 | their tactical forend | | | Magpul 40, 20, M4 30 | |
| FN FNC (2216), HK416 (2218), MSBS (2219) | 4 | | | | Magpul 40, 20, M4 30 | |
| Winchester 1894 (90) | 4 | | | speed charger | | shell holder |
| Mauser M.712 (2293) | 4 | | | | 20 | holster stock |
| MP7 (2220) | 3 | | | | 30, 40 | |
| FAMAS (2291) | 3 | | | | Magpul 20, 40 | |
| KS-23M (2294) | 3 | | | | | frame, wooden |
| PPSh (106) | 2 | | | | drum 71 | |
| Vityaz, SKS, Vz. 58, Valmet, SOC Vepr, P90, OTs-14, MP5 | 2 | one each | | | | |
| AK-12, Vepr-12, Saiga-12, Glock 17 | 2 | | | | one each | |

What a gun could not take:

- The AKMSU's other 0.69d0 parts stand on a slot another part brings (the Zenit B-19 handguard on
  the B-11 forend, the FAB tube stock on its adapter, the GLR-16S stocks on the tube's buttstock):
  a part worn stands in a slot of the gun as it is, so they are none.
- A part of the gun's own model in that slot (each gun's own magazine, the AKMSU's handguard and
  frame stock, the AKM's wooden grip on the AKMSU).

## What a part stands in the way of

The server checks the proposed selection with `Modules::check_selection`.
The lobby's `PartExcludes` table is derived from the same rules.

- `excludes`: the worn part takes the place of what carried a module.
  - L85A2 and M4A1 with their tactical forend: no second sight (Leupold DeltaPoint, Hensoldt RSAS;
    as scopes they fit).
  - P90 with the ACM forend: no AEK-919K brake or NightBrake flash hider (2601, 2625).
  - AKMSU with the Zenit B-11: no optic (0.69d0 mounts it on the B-19, which stands on the B-11).

In the window (`UpgradeWindow.inTheWay`, as for an attachment that does not fit the weapon: dimmed,
no drag, no double click, no drop on a slot, nothing sent):

- a part with a thing it excludes fitted, and that thing (in that slot) with the part on, are dim in
  the list, their card's red line "Not with the <the fitted one> fitted" (`st_srp_not_with`);
- a part a fitted thing needs stays in its slot: no drop button, no drag out, no other part over
  it; its card in the slot "Stays on with the <thing> fitted" (`st_srp_stays_with`);
- Cancel takes things off before parts and puts parts back before things.

Selling the last copy of a part takes it off every wearer. Attachments
that depended on it must also come off.

## Magazines

| Gun (its size, reload / empty) | Magazine | Size | x | Reload / empty |
| --- | --- | ---: | ---: | --- |
| AK-74M, AK-74N, AKS-74U (30, 2.4 / 3.4) | RPK-74M 45 | 45 | 1.25 | 3.0 / 4.25 |
| Vepr (30, 2.375 / 3.167) | RPK-74M 45 | 45 | 1.25 | 2.969 / 3.959 |
| RPK-74M (45, 3.0 / 3.5) | bakelite or plastic 30 | 30 | 0.833 | 2.5 / 2.917 |
| AKM (30, 2.6 / 3.7) | RPK 40 | 40 | 1.167 | 3.033 / 4.317 |
| AKMSU (30, 3.2) | RPK 40 | 40 | 1.167 | 3.733 |
| M4A1 (30, 3.2) | Magpul 20 / 40 | 20 / 40 | 0.833 / 1.167 | 2.667 / 3.733 |
| FN FNC, HK416, MSBS, L85A2 (30, 3.0) | Magpul 20 / 40 | 20 / 40 | 0.833 / 1.167 | 2.5 / 3.5 |
| FAMAS (30, 3.0 / 4.0) | Magpul 20 / 40 | 20 / 40 | 0.833 / 1.167 | 2.5 / 3.333, 3.5 / 4.667 |
| MP7 (20, 3.2) | H&K 30 / 40 | 30 / 40 | 1.25 / 1.5 | 4.0 / 4.8 |
| Mauser M.712 (10, 1.5) | 20 | 20 | 1.5 | 2.25 |
| Glock 17 (17, 1.25) | 33 | 33 | 1.471 | 1.838 |
| Saiga-12 (6, 2.8) | Molot 8 | 8 | 1.167 | 3.267 |
| Vepr-12 (8, 2.8) | Molot 4 (0.69d0's name says 5) | 4 | 0.75 | 2.1 |
| PPSh (35, 2.775 / 3.7) | drum 71 (its own clips) | 71 | 1.514 | 4.202 / 5.603 |

A 30-round magazine on a gun of 30 (the AK-74M's bakelite, the AK-12's, the M4 30) changes the look
alone.

Magazine cards compare with the factory magazine even when the new one is fitted. More rounds and
shorter reloads are green. Fewer rounds and longer reloads are red. The bench shows the gun's
reload times in seconds, with separate tactical and empty reloads when they differ. Away from the
bench a shared magazine shows the common percentage change. The 30-round AK magazine names the
RPK-74M on its lines because only that gun changes.

## Content

- weapon-modules@81: the 30 guns' and their paints' port (resource-porter feat/parts-069) merged
  over @77 by `scripts/weapon-parts/pack.py`: their own parts and bare bodies, the 39 parts as Look
  rows; every other file @77's. A file another pack of the manifest makes (weapons-069's textures of
  its guns, the scopes' packs') is that pack's alone: @80 carried 132 of them byte for byte, and
  vostok-port pack patch refuses two packs adding one path.
- weapon-modules@82: the PPSh on 0.69d0's rig and its paint on it (above), `scripts/weapon-parts/rerig.py`
  over @81 from a port of the two.
- weapon-decal-uv@49: the new bare bodies' decal coordinates, each surface the old bare body's
  (`scripts/weapon-parts/decal_uv.py`); @50 the PPSh paint's new bodies', each surface one the pack
  replaces.
- ppsh-reload-069@2: 0.69d0's reload clips of the PPSh's box magazine and of its drum, the drum's in
  the part's folder (`scripts/ppsh-069/make_pack.sh`).
- weapons-069@20: @19 without the PPSh-41 "Drum" item (`scripts/weapons-069/pack_without.py`).
- weapon-parts-069@1: the parts' lobby icons (LobbyMenu_AmmoIcons columns 9 and 10), drawn from
  their models (`scripts/weapon-parts/icons.py`).
- `weapon-parts-items-1.json` (before items.tsv) and `weapon-parts-config-1.json` (at the manifest's
  end), maintained by `scripts/weapon-parts/parts.py`. The config list retains
  issued modification ids and the frozen v101 migration rows on regeneration.
  Removing a fit requires a migration. `weapons-stk2-config-1.json` supplies
  the two special body sets through the same compiler.
- The manifest retires the old forms folder and 105 private reload folders.
  The next base compaction can omit those files.
- The camouflage masks keep a gun's own magazine, grip, stock and forend painted on the whole body
  (`weapon_camo.py` `WORN`): a part (plain) replaces it when anything is fitted.

## Checks

`tools/check content-edit` checks the v101 migration coverage, modifies a
synthetic gun and checks that its identity and base config stay intact.
A comparison against the mounted v101 data matched all 353 historical
selections and both reload times for all 150 selections with changed
magazine capacity. `tools/check reload-commit` covers the native cook.

`tools/check weapon-part-stats` exercises the content build's check for
generated modifications. A hidden modification can contain several
operations with typed paths and values. The build compares its whole row,
the dictionary fit and any retimed clips to the declared part set and
the final gun config. Every remaining modification still needs its row
in `modifications.tsv`. A changed nested reload factor counts as a change
to the simulation.

The AK-74 config is copied after the stats table has tuned its donor. The
build checks every column against the AK-74M row with the four explicit
recoil overrides from `weapons-stk2-config-1.json`. Both variants retain
their ordinary card and simulation checks.
