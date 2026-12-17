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
  the paint's bare body. Each paint body of a gun with parts is ported again with it: the 53 own
  paints of the guns with sets (the looks of the retired copies among them) each name a record that
  wears the set's parts.
- Which parts a gun takes is 0.69d0's: `module_to_item_links`, a module of its forends_handguards,
  pistolgrips, mags, charging handles (bolts, buttstocks) or buttstocks folders, in a slot the gun
  with its own parts has (resource-porter `plan::part`), and the sidecar's own `links`
  (`remodel-069d.json`: the PPSh's drum). A part of the same model as the gun's own part in that slot
  is none (the AK-74M's plastic magazine and bakelite grip). The gun's own part a worn part displaces
  leaves its bare body (now `<item>_bare_parts`) and is drawn as a part.
- Every weapon item in the game gets a set (the premium and golden copies are retired: their owners
  hold the plain gun, and the copy's look is its own paint); the AK-74N, a premium gun of its own,
  has premium forms.
- No stat changes but a magazine's size: the magazine's own, by its 0.69d0 module id. Its reload
  and empty reload times are the gun's times 1 + 0.5 x (size / the gun's size - 1), its clips
  retimed to them (`retime_reload`), its card's magazine and reload lines those. 0.69d0 has no
  numbers of its own: its magazines roll nothing and their descriptions are empty. The server's
  check holds every other number of a form to its base's (`weapons.rs`).
- Names are 0.69d0's own in English, Russian, Ukrainian, German and Polish, its English one in the
  seven other languages; a description is the part's kind (a magazine's with its rounds).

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
- The box magazine is its own part (the stock module 1402); the drum, `srp_part_ppsh_762x25_71_round_mag`
  (2740), a part of its magazine slot like the AK-74M's 45-round magazine, and its form with the drum
  (3853) is made as every form (`forms.tsv`'s next number): 71 rounds, the magazine rule's reload,
  4.2 / 5.6 s (2.775 / 3.7 x 1.514), both on its card. The drum brings its own reload clips, which the
  PPSh's box clips cannot stand for: 0.69d0's reload_tactic_drum_magazine and reload_drum_magazine, in
  the part's folder of pack ppsh-reload-069 (`animations/single/weapons/ppsh_762x25_71_round_mag/`),
  named by the set's row (`parts.py` OWN_CLIPS, `part_sets` `clips`), retimed to those times as every
  magazine's clips are, with the magazine's commit channel (`commit_reload`).
- The PPSh-41 "Drum" (2295) is retired (`survarium::v026g::retired_items`, as the premium copies): an
  owned one is the PPSh wearing the drum (3853) from the next load, its item record kept (rolls,
  paint, modifications, condition, kit places; a preset's slot takes 3853), and its owner is given the
  drum part (`items_rules::forms_parts`: a form held without its parts gets them, once). Its history
  rows count as the PPSh's (`CopyToPlain::forms`: a retired item that is a form now, its form's base).
  Its id is never an item again (the start's check). Pack weapons-069@20 no longer makes its config,
  dictionary row, pair or lobby icon; players keep the config file, which nothing names.
- Its paint, "PPSh event" (3312), is the PPSh's (paired with 106, so with every form): its bodies are
  ported again on the one PPSh with the box magazine plain (`paints-069d.json` `plain`, bodies
  `ppsh_event_09_05_2017_box`), and the drum is a part under it as under no paint. The event drum is
  drawn no more.
- Its fits are the PPSh's and the Drum's together (the same nine scopes; neither took a muzzle device,
  grip or second sight): `same_fits` with weapon-modules@81 against @82, the PPSh as the PPSh and the
  Drum as the PPSh wearing the drum (`106=106 2295=106+2740 3312=3312`), 30 kits, none differ; the
  other 254 guns' 244,722 kits are @81's.
- What players notice besides: the PPSh-41 "Drum" is no gun of its own any more. Roulette draws no
  form (`roulette.rs`), so Roulette, and the Arms Race ladders made of its pools, no longer draw it,
  nor does Faction Wars' weapon pool (`faction_wars.rs`); its item level and match level are the
  PPSh's, 0, not 2; it is no longer sold or dropped as a gun, and its price is the PPSh's. Its kills
  count as the PPSh's (below).

## What a form shares with its gun

A form is its base gun with parts on; whatever is kept by weapon counts it as that gun:

- its config is its base's (all the numbers, sounds, clips, iron sights' aim, kill-feed icon), but for
  `data/srp_parts` and a magazine's size and reload;
- its first-person view (`srp_weapon_views`, the zoom and the hip pose) is its base's row: the client
  gives a form of a set without a row of its own its base's (`vostok::weapon_view`), so the table has
  the guns' rows alone (the AK-74's forms' and the RPD bipod's copies went);
- the modules table resolves it to its base's gun with its parts worn (`Modules::with_forms`), so its
  scopes, second sights, muzzle devices, grips and their points are its base's;
- the history counts it as its base (`Dictionary::base_of`): the favourite weapon, the Players page's
  weapons and items, every total by item; the rows written before are made its base's once at start
  (`FORMS_MADE_BASE`);
- at the lobby's workbench (patch 45) its middle and its parked parts are its gun's: the client writes
  the forms' bases into patch 45's state (`FORM_BASES`, `vostok::part_sets`) for its MIDDLES, and
  `weapon_bench` takes the gun's parked bones;
- the bots hear its shot as far as its gun's (`shot_reach::reach_of_item`: its config's row, else its gun's);
- the site's kits show it with its gun's picture and wiki entry, its parts among its modules.

Everything else kept by weapon reads the form's own config or dictionary row, which are its base's
copies: the stats and card (`weapons.rs`, the lobby's `ItemRolls`, `BulletPierce`, `ShotReach`), the
iron sights' aim, the sounds, the clips, the kill-feed icon, the kit slots and classes, the pairs
(scopes, ammunition, the gun's own paints). A form copies its base's config at the manifest's end
(`weapon-parts-config-1.json`): an edit list of a base's config must go above it.

weapon-modules@80 changed the 30 guns' own parts, so `same_fits` (an example of the weapon-modules
crate) compared every gun of @77's table with @80's, with no part worn: 255 guns and paints, 244,732
kits of a scope, a muzzle device, a grip and a second sight on either side, each taken or refused alike
(the fits the same).

## In the world

Forms put new weapon ids and larger magazines into the worlds games upload. The world's parser
(`srp-validate`) takes them as it is:

- a weapon's dict id appears in exe patch 165's statistics (`u16 dict_id` a counted weapon), which the
  check holds to an item of the dictionary: every form is one;
- the kits the inventory walk is given are the server's own items, each walked in its config's shape
  (states, chamber, ammo list): a form's config is its base's, with the same states;
- the rounds in a magazine are a `u8` (`m_ammo_in_magazine`, a pickup's donor magazine): 71 and 45 are
  bytes, and the parser bounds them by nothing else (the live Drum's 71 already passes it).

## Sets

30 sets, 353 forms (54 at most of the owner's 64); dict ids of parts 2701-2740 (`ids.tsv`), of
forms 3501-3853 (`scripts/weapon-parts/forms.tsv`, append-only).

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

The server refuses a part that goes on or comes off into a form that does not hold what the gun
holds (`items_rules.rs` `form_holds`). The Attachments window shows each case before it is asked,
from the lobby table `PartExcludes` (`srp-lobby-tables`, `weapon_modules::lobby_part_excludes`: the
same rule, one thing of the kit at a time; the table is refused when the answer would depend on
the set's other parts, a second sight's side or two modules together, so the window and the server
agree):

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

Selling the last copy of a part still takes it off every wearer; what the form without it does not
hold comes off with it, as a load takes it off (`Account::sync_kits`).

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
| PPSh (35, 2.775 / 3.7) | drum 71 (its own clips) | 71 | 1.514 | 4.201 / 5.602 |

A 30-round magazine on a gun of 30 (the AK-74M's bakelite, the AK-12's, the M4 30) changes the look
alone.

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
  end), written by `scripts/weapon-parts/parts.py`.
- The camouflage masks keep a gun's own magazine, grip, stock and forend painted on the whole body
  (`weapon_camo.py` `WORN`): a part (plain) replaces it when anything is fitted.

## Status (2026-12-17)

Implemented; the crates' tests, the patches crate's tests and the shipped table's test pass;
`check-weapon-forms` passes every part of the 32 sets on and off its base with each module alone
and together on the local test's game data, which `srp-check-game-data` accepts. Not played.
