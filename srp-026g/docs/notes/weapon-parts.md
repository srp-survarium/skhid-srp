# Parts guns wear (0.69d0's forends, pistol grips, handles, magazines, stocks)

The owner, 2026-12-17: "bring in more modules from 0.69, just like we did for ak74 ... they shouldn't
give any stats and be visual only"; his picks: the tactical forends, the AK pistol grips and the
Armacon charging handle, the AKMSU, KS-23 and Winchester stocks (the Mauser's holster stock with
them), the magazines ("we can support different size mags, they are slower to reload but are
bigger"). Not: lasers, silencers, small internals, backup sights, bare rails and clamps.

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
  same format.
- A form is its base gun's config as the manifest's last edit leaves it with `data/srp_parts`, the
  parts it wears (`content_edit.py` `part_forms`, `part_sets`). Client patch 161 draws them from the
  modules table (version 5: role `Look`) on the gun's bare body, each in place of the gun's own part
  in its slot; a fitted scope, device, grip or second sight stands on what they bring (a grip on a
  worn forend's rail) and a carrier never takes a worn part's place (`resolve`; the server refuses
  that pair). No form has a body of its own; a weapon in a match is its dictionary item, so the
  world format and the weapon kit record are as they were.
- A paint (`weapon-own-camo`) sets `data/srp_gun` and keeps `data/srp_parts`: the parts are drawn on
  the paint's bare body. Each paint body of a gun with parts is ported again with it.
- Which parts a gun takes is 0.69d0's: `module_to_item_links`, a module of its forends_handguards,
  pistolgrips, mags, charging handles (bolts, buttstocks) or buttstocks folders, in a slot the gun
  with its own parts has (resource-porter `plan::part`). A part of the same model as the gun's own
  part in that slot is none (the AK-74M's plastic magazine and bakelite grip). The gun's own part a
  worn part displaces leaves its bare body (now `<item>_bare_parts`) and is drawn as a part.
- Only plain live guns get a set: no premium, golden or retired copy.
- No stat changes but a magazine's size: the magazine's own, by its 0.69d0 module id. Its reload
  and empty reload times are the gun's times 1 + 0.5 x (size / the gun's size - 1), its clips
  retimed to them (`retime_reload`), its card's magazine and reload lines those. 0.69d0 has no
  numbers of its own: its magazines roll nothing and their descriptions are empty.
- Names are 0.69d0's own in English, Russian, Ukrainian, German and Polish, its English one in the
  seven other languages; a description is the part's kind (a magazine's with its rounds).

## Sets

Forms a gun (54 at most of the owner's 64); dict ids of parts 2701-2739 (`ids.tsv`), of forms from
3501 (`scripts/weapon-parts/forms.tsv`, append-only).

| Gun | Forms | Forends | Pistol grips | Handle | Magazines | Stocks |
| --- | ---: | --- | --- | --- | --- | --- |
| AK-74M (3) | 54 | Midwest, Redheat | Zenit RK-3, AKM plywood | Armacon | 45, bakelite 30 | |
| AK-74N (306) | 54 | Midwest, Redheat | RK-3, plywood | Armacon | 45, plastic 30 | |
| Vepr (216) | 48 | LCT PK-151 | RK-3, plywood | Armacon | 45, bakelite 30, plastic 30 | |
| AKMSU (2290) | 48 | Zenit B-11 | RK-3, bakelite | Armacon | RPK 40 | FAB adapter |
| AKS-74U (13) | 36 | Redheat custom | RK-3, plywood | Armacon | 45, plastic 30 | |
| AKM (80) | 36 | Midwest, Redheat | RK-3, bakelite | Armacon | RPK 40 | |
| RPK-74M (222) | 36 | Redheat | RK-3, plywood | Armacon | bakelite 30, plastic 30 | |
| M4A1 (2217), L85A2 (2272) | 8 | their tactical forend | | | Magpul 40, 20, M4 30 | |
| FN FNC, HK416, MSBS | 4 | | | | Magpul 40, 20, M4 30 | |
| Winchester 1894 (90) | 4 | | | speed charger | | shell holder |
| Mauser (2293) | 4 | | | | 20 | holster stock |
| KS-23 (2294) | 3 | | | | | frame, wooden |
| MP7 (2220), FAMAS (2291) | 3 | | | | 40, 30 / Magpul 40, 20 | |
| Vityaz, SKS, Vz. 58, Valmet, SOC Vepr, P90, OTs-14, MP5 | 2 | one each | | | | |
| AK-12, Vepr-12, Saiga-12, Glock 17 | 2 | | | | one each | |

The AKMSU's other 0.69d0 parts stand on a slot another part brings (the Zenit B-19 handguard on the
B-11 forend, the FAB tube stock on its adapter, the GLR-16S stocks on the tube's buttstock): a part
worn stands in a slot of the gun as it is, so they are none.

## Magazines

| Gun (its size) | Magazine | Size | Reload x |
| --- | --- | ---: | ---: |
| AK-74M, AK-74N, AKS-74U, Vepr (30) | RPK-74M 45 | 45 | 1.25 |
| AKM, AKMSU (30) | RPK 40, bakelite | 40 | 1.167 |
| M4A1, L85A2, FN FNC, HK416, MSBS, FAMAS (30; the FAMAS 25) | Magpul 40 / 20 | 40 / 20 | 1.167 / 0.833 (FAMAS 1.3 / 0.9) |
| MP7 (20) | H&K 30 / 40 | 30 / 40 | 1.25 / 1.5 |
| Mauser (10) | 20 | 20 | 1.5 |
| Glock 17 (17) | 33 | 33 | 1.47 |
| Vepr-12 (8), Saiga-12 (8) | Molot 4 / 8 | by the gun's own size | |

The live configs' sizes decide (a size equal to the gun's changes nothing); the content build prints
each form it retimes.

## The AK-74M first (2026-12-17)

- weapon-modules@78: the AK-74M's and its Victory Day paint's port (resource-porter feat/parts-069)
  merged over @77 by `scripts/weapon-parts/pack.py`: their own parts and bare bodies, the seven parts
  the AK-74M may wear; every other file @77's.
- Implemented and compiled; the crates' tests, the patches crate's tests of the sets and the
  preview, and the shipped table's test pass. Not played.

## Not yet

- The parts' icons (LobbyMenu_AmmoIcons columns 9 and 10, drawn from the models as the grips' are):
  the items name their cells; no atlas pack yet.
- weapon-decal-uv for the new bare bodies: until then a decal or camouflage on a gun with a part is
  baked on the bare body's authored coordinates.
- The camouflage masks of the remodel textures still paint the magazine and pistol grip of the whole
  body, which a part (plain) replaces when anything is fitted.
