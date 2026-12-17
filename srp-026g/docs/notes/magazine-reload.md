# Reloading the same weapon with another magazine (#4190)

A magazine changes two independent things in the cooked config. The magazine sets the weapon's
capacity and may scale the reload duration. A magazine with its own animations replaces entries in
the existing reload state's clip lists. The weapon's dictionary ID and state layout stay the same.

## Duration, hand speed and seat

A type 2 modification of `parameters/reload_time` multiplies its original value by one plus the
**sum** of all the modifiers on the key. A 25% longer magazine reload and a 15% bonus would give
1.10 times the duration. They should give 1.25 × 0.85 = 1.0625. Mixing a type 0 replacement with
the type 2 bonus on the same key would also give the wrong result. The engine's
`vostok::configs::construct` (0x3584E0, diagnostic at 0xA1F4DC) chooses one operation from the
first modifier of a key at 0x358672 and uses it for the whole range.

The magazine therefore adds its multiplier under `parameters/srp_reload_factor`. The item cook
applies the roll or defect to `reload_time` as before. In
`weapon_core_cook::query_weapon_states` (0x30B2B0) the single read of that key at 0x30B33E
puts the rolled seconds in XMM0. At 0x30B368 patch 205 multiplies them by the magazine's
factor, if present, before the game stores them at [ebp-8] and copies them into the states'
parameter block at +10h (0x30B4E8). The hook only reads the retained config and updates the
calculation for this weapon. It keeps no per-item state.

The stock reload constructors calculate their animation speed with 0x30D750 using the first
hand clip's duration divided by these seconds. State 314 uses the same speed for both the
tactical and empty clips. The native game has no lookup for `reload_empty_time`. The ratio comes
from the actual lengths of the two clips. The [reload commit](reload-commit.md) is a knot on
the item track, so the sound, seat and end all move with the hands. Ordinary magazines keep
the gun's clips. A player's reload speed modifier (13) still applies during play.

## Selecting a magazine's own animation

A modification can address a single clip. In `item_config_cook::find_modifier_target` (0x2F1430)
a text component looks up a child by name and an integer component selects a zero-based array
index (bounds check at 0x2F1493). A type 0 modifier writes its value, type and length to the new
config record (0x357F10). The target lists for state 314 have two item paths
`["states", "reload", "animations", i]` and eight hand paths
`["states", "reload", "user_animations", i]`. The last component is an integer. Replacing these
entries in the cook leaves the weapon's state class, clip counts and registration order intact.

The PPSh's drum needs its own clips timed once for the magazine. Its raw tactical and empty
hands last 130 and 200 frames, giving an empty/tactical ratio of 1.538. The retimed clips
preserve the configured ratio of 3.7 / 2.775 = 1.333 as the magazine scales both times.
The AK-74's paired magazine uses the existing [paired clips](weapons-stk2.md#the-paired-magazine).
The first hand clip lasts 2 s and the gun's base reload time is 2.4 s, giving a multiplier
of 2 / 2.4. At normal speed the first empty reload takes 3.2 s, and the next tactical and
empty takes last 2.8 and 4 s.

## Pickup and rollback

Patch 206 registers the cooked `data/srp_paired_mag` on each weapon object at construction.
The gun's dictionary ID stays 2296 for every build. The reload and draw hooks look up the
object, so a plain AK and a paired AK can coexist. A drop retains the donor's place, kit
and slot. Patch 85 copies that profile with the original item's modifications and requests
a fresh cook. When the switch succeeds, `second_sights::picked` installs the pending
magazine turn even when both guns have the same ID. The pending turn and the held turn
already travel in the pickup and second-sight records respectively. This needs no extra
world fields. The [profile checks](static_info.md#weapon-parts-in-item-descriptors-4190)
keep the modification list in the match options.

## Verification

`tools/check reload-commit` runs the original and patched exe in Unicorn. The fixture uses
the game's own path lookup and scalar modifier dispatcher on a made-up weapon, checks all ten
clip positions and the two out-of-range indices, then runs the reload-time read with magazine
factors and rolls. It also runs `create_binary_config_buffer` (0x358AA0) with all four AK
parts. The game's own lookup reads back all ten clips, the four part keys and the paired
marker from the serialized config after relocation. With a 15% bonus, the original cook
produced 2.04 s and a separate factor of 0.8333333, giving a 1.7 s first tactical reload.

`tools/check second-sights` exercised all eight paired builds, the four takes, cancellation,
seat, reserve exchange, loading before and after the seat, and a plain gun recooked at the
same address. `tools/check weapon-pickup` exercised the native descriptor reader (0x1F13D0)
and profile copy (0x284D10) with three rolls and four parts including 9990. All seven entries
survived in the copy's own vector. All three noninitial magazine turns survived one player's
drop, a second player's pending switch restored from a world and death, and a third player's
pickup with the same gun ID. These were Unicorn fixtures. An in-game check of the actual
resource requests, animation registration, hand alignment and timing on screen is still due.
