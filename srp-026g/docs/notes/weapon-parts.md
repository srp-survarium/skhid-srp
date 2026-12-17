# Parts guns wear (0.69d0's forends, pistol grips, handles, magazines, stocks)

The owner, 2026-12-17: "bring in more modules from 0.69, just like we did for ak74 ... they shouldn't
give any stats and be visual only"; his picks: the tactical forends, the AK pistol grips and the
Armacon charging handle, the AKMSU, KS-23 and Winchester stocks (the Mauser's holster stock with
them), the magazines ("we can support different size mags, they are slower to reload but are
bigger"). Not: lasers, silencers, small internals, backup sights, bare rails and clamps. The PPSh,
the same day: "it should be 1 + module" (one PPSh, the drum a magazine part).

## Rules

- A part is a shop item (6,000 silver, the Attachments window's "Other"), fitted in a slot of the
  window: forend 11, pistol grip 12, charging handle 13, magazine 7, stock 10 (the AK-74's paired
  magazine, barrel, bipod and stock keep 7 to 10). One owned part goes on every gun that takes it;
  selling its last copy takes it off them all (`account.rs` `sync_kits`).
- A gun's parts are a set (the dictionary's `srp_module_sets`, `dictionary.rs` `PartSet`): its slots,
  each with its parts, and a form, an item of its own, for every choice of a part a slot, in mixed
  radix order (`weapon_modules::forms::Radix`). Fitting or taking off a part makes the weapon another
  form; inventory id, condition, rolls, upgrades and kits stay. The server, the lobby's preview
  (`part_sets.rs`, read from the dictionary at its cook) and the window (`PartSlots`, `PartForms`,
  derived by `srp-lobby-tables`) read the same lists. The AK-74's and the RPD's sets are in the
  same format. No shop sells a form but its base, and no drop gives one.
- A form is its base gun's config as the manifest's last edit leaves it with `data/srp_parts`, the
  parts it wears (`content_edit.py` `part_forms`, `part_sets`). Client patch 161 draws them from the
  modules table (version 5: role `Look`) on the gun's bare body, each in place of the gun's own part
  in its slot; a fitted scope, device, grip or second sight stands on what they bring (a grip on a
  worn forend's rail). No form has a body of its own; a weapon in a match is its dictionary item, so
  the world format and the weapon kit record are as they were.
- A part goes on or comes off only when the form it makes holds everything the gun holds, each in
  its slot (`items_rules.rs` `form_holds`); else the server refuses it and the gun stays as it was
  (the refusals below).
- A paint (`weapon-own-camo`) sets `data/srp_gun` and keeps `data/srp_parts`: the parts are drawn on
  the paint's bare body. Each paint body of a gun with parts is ported again with it.
- Which parts a gun takes is 0.69d0's: `module_to_item_links`, a module of its forends_handguards,
  pistolgrips, mags, charging handles (bolts, buttstocks) or buttstocks folders, in a slot the gun
  with its own parts has (resource-porter `plan::part`), and the sidecar's own `links`
  (`remodel-069d.json`: the PPSh's drum). A part of the same model as the gun's own part in that slot
  is none (the AK-74M's plastic magazine and bakelite grip). The gun's own part a worn part displaces
  leaves its bare body (now `<item>_bare_parts`) and is drawn as a part.
- Every live weapon item that is no copy (premium or golden) and not retired gets a set; a premium
  gun's forms are premium (the AK-74N's).
- No stat changes but a magazine's size: the magazine's own, by its 0.69d0 module id. Its reload
  and empty reload times are the gun's times 1 + 0.5 x (size / the gun's size - 1), its clips
  retimed to them (`retime_reload`), its card's magazine and reload lines those. 0.69d0 has no
  numbers of its own: its magazines roll nothing and their descriptions are empty. The server's
  check holds every other number of a form to its base's (`weapons.rs`).
- Names are 0.69d0's own in English, Russian, Ukrainian, German and Polish, its English one in the
  seven other languages; a description is the part's kind (a magazine's with its rounds).

## The PPSh and its drum

0.69d0 has two items on one model, `ppsh` (its 30-round box) and `ppsh_drum` (the 71-round drum);
ours were two shop guns, the PPSh (106) and the PPSh-41 "Drum" (2295, pack weapons-069: 0.69d0's own
rig, clips and hand points, the left hand on the drum). Now one gun and a part: the drum,
`srp_part_ppsh_762x25_71_round_mag` (2740), in the PPSh's magazine slot, and 2295 the PPSh's form
with it, so a Drum players own keeps its item record (rolls, paint, modifications).

- 2295 is a form of its own (`forms.tsv` `own`, the set's `own`): its config, rig, reload and
  tactical clips, hand points and body stay its own; `part_sets` gives it drop_weight 0 and the
  PPSh's item level, match level and faction (2, 2, 1 before), items.tsv the PPSh's price (1,000;
  6,000 before). It is paired with the drum alone, so the PPSh's own paint (3312, another rig) does
  not go over to it: the server refuses the drum on a PPSh wearing it.
- Its magazine and reload are the live Drum's: 71 rounds, 4.6 s (the PPSh: 35, 2.775 / 3.7).
- Its numbers in a match stay the Drum's until the owner says: bullet damage 0.32 (the PPSh 0.3),
  weight 3.9 (3.6), aim time 0.21 (0.225), recoil min shake 0.4 (0.8), power 0.55 (0.5), min left
  and right 1.65 (1.5), aim offset 0 (-0.2138, its own model's sight). `weapons.rs` holds a form of
  its own to none of its base's numbers.
- A Drum held without the drum part (every Drum players own today) loses it at the next sync of the
  account's kits (the shared-part rule). Not settled: a one-time grant of the drum part to each
  account holding a 2295, or the rule changed.

## Sets

30 sets, 353 forms (54 at most of the owner's 64); dict ids of parts 2701-2740 (`ids.tsv`), of
forms 3501-3852 (`scripts/weapon-parts/forms.tsv`, append-only) and 2295.

| Gun | Forms | Forends | Pistol grips | Handle | Magazines | Stocks |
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
| PPSh (106) | 2 | | | | drum 71 (the Drum, 2295) | |
| Vityaz, SKS, Vz. 58, Valmet, SOC Vepr, P90, OTs-14, MP5 | 2 | one each | | | | |
| AK-12, Vepr-12, Saiga-12, Glock 17 | 2 | | | | one each | |

What a gun could not take:

- The AKMSU's other 0.69d0 parts stand on a slot another part brings (the Zenit B-19 handguard on
  the B-11 forend, the FAB tube stock on its adapter, the GLR-16S stocks on the tube's buttstock):
  a part worn stands in a slot of the gun as it is, so they are none.
- A part of the gun's own model in that slot (each gun's own magazine, the AKMSU's handguard and
  frame stock, the AKM's wooden grip on the AKMSU).
- Premium and golden copies and retired items have no set.

The combinations the server refuses (the worn part takes the place of what carried the module; the
part does not go on while it is fitted, nor the module while the part is):

- L85A2 and M4A1 with their tactical forend: no second sight (Leupold DeltaPoint, Hensoldt RSAS).
- P90 with the ACM forend: no AEK-919K brake or NightBrake flash hider (the M12x1 L devices, 2601, 2625).
- AKMSU with the Zenit B-11: no optic (0.69d0 mounts it on the B-19, which stands on the B-11).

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
| PPSh (35, 2.775 / 3.7) | drum 71 | 71 | the Drum's | 4.6 |

A 30-round magazine on a gun of 30 (the AK-74M's bakelite, the AK-12's, the M4 30) changes the look
alone.

## Content

- weapon-modules@80: the 30 guns' and their paints' port (resource-porter feat/parts-069) merged
  over @77 by `scripts/weapon-parts/pack.py`: their own parts and bare bodies, the 39 parts as Look
  rows; every other file @77's.
- weapon-decal-uv@49: the new bare bodies' decal coordinates, each surface the old bare body's
  (`scripts/weapon-parts/decal_uv.py`).
- weapon-parts-069@1: the parts' lobby icons (LobbyMenu_AmmoIcons columns 9 and 10), drawn from
  their models (`scripts/weapon-parts/icons.py`).
- `weapon-parts-items-1.json` (before items.tsv) and `weapon-parts-config-1.json` (at the manifest's
  end), written by `scripts/weapon-parts/parts.py`.
- The camouflage masks keep a gun's own magazine, grip, stock and forend painted on the whole body
  (`weapon_camo.py` `WORN`): a part (plain) replaces it when anything is fitted.

## Status (2026-12-17)

Implemented; the crates' tests, the patches crate's tests and the shipped table's test pass;
`check-weapon-forms` passes every part of the 32 sets on and off its base with each module alone
and together on the local test's game data, which `srp-check-game-data` accepts. Not played.
