# srp modifiers (exe patch 229)

Player modifiers of srp's own beside the game's 68, so a new bonus needs no free native slot (the
owner, 2026-11-29). All 68 are fixed in memory: each kit has one node list per index (profile +F4h +
kit x 704h, lists at +110h + index x 14h), every item carries 68 floats (inventory_item +108h, filled
by dictionary_item_params::load 0x2C83E0 from the name table 0x928448), and the getter
(apply_modifier 0x2D5AE0) sums a list with the kit's float.

## The kinds

`SrpModifier` (`rust/patches/src/srp_modifiers.rs`), additive, each a key of an item config's
`parameters` table that a modification changes as any bonus (`parameters/<name>`; the item cook skips
a modifier whose key the config lacks, so an item that can carry one has the key at 0):

| Kind | Key | Who | Reader |
|---|---|---|---|
| `CrouchSpeed` | `srp_crouch_speed_modifier` | trousers' roll 1382-1384 | patch 228: the crouch states' speeds x (1 + it) |
| `BackpedalSpeed` | `srp_backpedal_speed_modifier` | trousers' and backpacks' roll 1392-1394 | patch 228: the backward states' speeds x (1 + it) |
| `ArtefactWear` | `srp_artefact_wear_modifier` | the Artifact-master's 1350 | patch 109: above 0, the holder's artefacts keep 90 % per activation |
| `MeleeKnockback` | `srp_melee_knockback_modifier` | the Force Protein's 1330 | patch 76 (visual): a gun-stock kill's ragdoll pushed 1 + it times |
| `BlastDamage` | `srp_blast_damage_modifier` | body armour's and backpacks' roll 1402-1404 | patch 229, called by patch 491's hit after Blast Drill: an explosive hit's damage x max(0, 1 + it) |
| `QuietSteps` | `srp_quiet_steps_modifier` | boots' roll 1412-1414 | patch 259 (sound): the wearer's step sounds heard 1 - it as far |
| `GrenadeThrowTime` | `srp_grenade_throw_time_modifier` | gloves' roll 1422-1424 | grenade pin pull and release take 6/8/10% less time |
| `CrateRefillTime` | `srp_crate_refill_time_modifier` | backpacks' roll 1452-1454 | `technical.resupply_time` (order 1, after Dexterous Hands): an ammo crate's time x max(0, 1 + it) |
| `ArtefactRestore` | `srp_artefact_restore_modifier` | the Pilgrim container's 1460 | patch 109 at `player_tick::on_tick`: the share of full power its holder's worn artefacts get back per second (artefacts.md, "Restoration") |
| `ArtefactPower` | `srp_artefact_power_modifier` | full Pilgrim set, 1490 | Scales remaining power for effects and quick slots. Packed as kind 10 in the set's modifier 37. |
| `GreenMedkitStack` | `srp_green_medkit_stack_modifier` | full Monolith Reliquary set, 1500 | Keeps the mild pulse when the two medicines overlap. Packed as kind 11. |
| `HeadPain` | `srp_head_pain_modifier` | full Monolith Veil set, 1530 | [Brain and face hits](damage_model.md#monolith-veil) cause 15% less pain. Packed as kind 12. |

The grenade state builds the current substate's hands clip at 0x33A6C3. For the pin pull and throw,
`grenade.throw_scale` sets its playback rate to the reciprocal of the rolled duration factor.
The held idle (parent +134h) keeps its original rate. The throw substate receives the chosen clip's
end at 0x310680 and calls the release at 0x33A770. The fuse uses its own timer.

An ammo crate's use (`resupply_zone_core::update_use` 0x2F8120, each tick while the use key is held
and the ray is on the crate) ends when the ms since the use began (EAX at 0x2F8147, now - record +8)
reach the zone's `resupply_time_in_ms` (+50h, read from the map's project by load 0x2F7FE0: 3000 on
every crate), and stores their quotient as the hud's progress (record +24h). At 0x2F8147 Dexterous
Hands (order 0) and then the user's kit's `CrateRefillTime` (order 1) scale EAX: ms x 1000 / its
factor in whole thousandths, so the use ends at 3000 x (1 + sum) ms (2850, 2700, 2550, 2400, 2250)
and the bar fills as fast. Nothing of it is in the world: a late joiner, a resync and a replay seek
rebuild the kit's value from its linked items as they do the game's own modifiers.

A new kind is a variant and its name (`crates/srp-modifier-kinds`, shared with srp's servers: a set's
bonus names kinds by it); its content a modification row with its path and the key at 0 in the
configs that can carry it.

A whole armour set's bonus may name srp's modifiers too (`set-bonuses.md`): srp decides the kit wears
the set whole and packs the lines into the kit's block's modifier 37 (`SetLines`); the getter below
adds them to the items' sum (`with_set`).

## The owner and its rule

One table (`vostok/srp_modifiers.rs`, behind a lock: a cook may make an item off the match thread):
a row per armour piece or booster whose config gives an srp modifier, with its values (read once, at
its constructor) and the kit it counts for, if any. Its events (`Event`, one transition function):

- **Made**: an item's constructor reads its config's values (none kept for an item without any);
- **Unmade**: its destructor drops the row;
- **Linked**: the game links the item's nodes into a kit's lists (add_modifiers): it counts for that
  kit;
- **Emptied**: the game empties a kit's lists: nothing counts for it until linked again.

A kit's value (`vostok::srp_modifiers::of`, the one getter; `world::Player::srp_modifier` for the
ragdoll) is its linked rows' sum, added from the smallest up so every game adds the same numbers in
the same order, then its whole set's lines from its block (modifier 37, the static info's). This mirrors the game's own lists exactly: those are the item's nodes linked into the
kit, reset by the same writers, so a kit's srp value is what its items give wherever and whenever its
native modifiers are, and nothing of it is in the world (a world load rebuilds both).

### Item and kit indexes

Only items with a nonzero modifier take a row. Its slot stays fixed until that item is destroyed
or replaced, including a replacement at the same address. Two sets of 64 chains index those
slots. One finds the item on a link or destruction. The other visits just one bucket to empty a
kit or sum its linked items. All lookups compare the full key, including collisions.

A kit bucket remembers the last kit queried and its computed sums by kind. A read of a different
kit in that bucket replaces the cached values. Relinking an item invalidates its old and new
buckets, and destroying or replacing a linked item invalidates the old one. Emptying a kit also
invalidates its bucket. Under the existing table lock the next read computes only the requested
kind in the original order, including repeated values. The whole set's lines are still read
from the current kit on every call. Nothing is cached outside the table or saved into the world.

## The hook points, and why they are all (the exact exe, 2026-11-29)

Linking: in armor::add_modifiers (0x33F3A0, ours whole since patch 492: `vostok/body/armour.rs`) and in
booster::add_modifiers (0x33F990, the hook `srp.booster_linked` 0x33F9A4), after the holder's player is
known, before the nodes are linked; the kit is the player's current one (+6B8h profile, +115h kit), as the loop's. No code calls
either function but its two thunks, vtable slots +38h (0x33F370, 0x33F960: inventory::setup_from_profile
0x2FD1B6, every slot's item at a spawn) and +6Ch (0x33F380, 0x33F970: inventory_item::deserialize then
add_modifiers, from inventory::deserialize 0x2FE7CE at a world load); no data names them but those
vtables. Only these two classes carry srp modifiers.

Emptying: every write of an empty list header in the exe (the pattern count, first, last 0 and the
sorted byte 1: the loops after `add reg,118h` / `mov ecx,44h`, and the list constructor 0x2D59A0, whose
one user is the record's constructor):

| Site | Where | When |
|---|---|---|
| `player_life.rs` (patch 519) | base_player::initialize | a spawn, a respawn, a kit change (then setup_from_profile links the kit's items) |
| `player_state.rs` (patch 520) | base_player::deserialize | a world load: a rollback and its re-simulation, a late join, a replay seek (then inventory::deserialize links them) |
| `player_life.rs` (patch 519) | base_player::reset_kit | the kit reset (then inventory::reset_items; nothing linked) |
| `srp.kit_made` 0x2F7BE1 | profile_kit_record's constructor 0x2F7BB0 | a profile is made (player_profile 0x2F7C50's three kits; a new profile at a freed one's address starts empty) |
| `srp.kit_copied` 0x284EF4 | player_profile::copy_kit 0x284EA0 | the lobby's profile copies (operator= 0x284D10, from 0x284B10 only) |

The other `+8],1` writes after `+118h` are other structures (the lobby's, the renderer's); 0x1F1235's
`rep stos` at profile +F4h zeroes the 68 floats only (deserialize_static), not the lists.

Making and destroying (`srp.armour_made` 0x33EAA0, `srp.booster_made` 0x33F690, `srp.armour_unmade`
0x33EFE0, `srp.booster_unmade` 0x33F850): the constructors' entries, each called only by
inventory_item_cook::create_from_config (0x31F796, 0x31F872), with the cooked config the 68 floats come
from; the destructors' entries, each called only by its scalar deleting destructor (vtable slot 0).

What the native lists do that the table follows: a death keeps them (and the table) to the respawn; a
kit change leaves the old kit's lists linked and unread (the getters read the current kit), as the
table leaves its rows; an item is never linked twice without an empty between.

## What moved onto it (2026-11-29)

- The Artifact-master's mark 1350 off modifier 37 (`use_artefact`), and the trousers' crouch speed
  1380-1384 off 37's fraction (patch 228's first version packed both into one sum): 37 is unused again.
- The Force Protein's knockback 1330 off modifier 29 (`stamina_boost_interval`), which the stamina
  boost does read (0x329840; force-protein-knockback.md): 29 is the game's again, a `next` row.

## Checked

`tools/check srp-modifiers` (`check_srp_modifiers_026g.py`): first a census of the original exe
(objdump's `.text`, the image's dwords) holds every list link (`inc [..+204h]` / `[..+110h]`, calls of
the link helper 0x2D5A90), every 68-header empty loop, every use of the list constructor 0x2D59A0, every
reference to the two add_modifiers and their thunks, and every call through an item's slot +38h, +3Ch,
+40h or +6Ch in the inventory's code to a classified list (hooked, or why not: the player's, a weapon's,
a medicine's, a battery's, a Spring's, the stamina's and the body parts' own nodes; resupply's +40h and
reset_items' +3Ch), so a site a new exe adds fails it; then Unicorn, both exes: items made at the
constructors' entries, linked by the game's add_modifiers, every emptying site run as the game's code;
after each step the game's lists equal the original's and the build's kit value, read where patch 228
reads it, equals what the items linked since the last empty carry), `movement-bonuses`, the patches
crate's tests (the table's events, the order-free sum, the names against `modifications.tsv`). Not
played.
