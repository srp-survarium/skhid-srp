# Sponge

The Keeper draw is the only source of Sponge (item 758, type 12). The map has
20 copies in the hidden Keeper pool and no container that can spawn one.
See [Keeper of the Artifacts](artefact-skills.md) for the shared draw, the
once-per-place rule and late joins.

## Contact and the cloud

The passive keeps the carrier's toxin level full. The item key uses the
existing throw animation. The pull selects the thrower. Holding the item has
no time limit. If the animation is interrupted before launch, the item returns
to its passive state. Removing it from the inventory during that animation
lets it fall from the hand.

Once airborne, the physics callback or a sweep across a living player other
than the thrower marks a contact. The simulation resolves the first contact
on that tick, even on the first tick of flight. Duplicate callbacks produce
one burst. Without a contact the item stays in flight.

The burst starts the 15-second cloud. It ends at the first step 15 s or more
after the burst: a fire key's change off the 50 ms grid cuts a step in two for
every game, so a burst can fall off the grid too. The damage settings follow
the retail Sponge implementation in #1280, including the game's fire damage
type.
The cloud and burst credit the thrower's place. A player who leaves the match
gets no credit. The HUD uses combat log icon 17.

## Implementation and worlds

- The safe transition in `crates/sponge/src/machine.rs` owns the lifecycle.
  The generated Rust hooks in `client-patches/rust/patches/src/sponge.toml`
  and the wrappers in `vostok/sponge.rs` connect it to the game.
- The item extends the 0x360-byte Rattle object. The cook allocates 0x6C8 bytes
  and installs the Sponge vtables. Its state starts at +0x41C. The throw
  guards check the item type before any access to a stock grenade vector.
- The throw state retains its inventory slot through the burst until it
  releases the item. World saves can therefore restore the reference.
  An interrupted throw clears the selected slot. The passive and physics
  callbacks follow the state on a rollback or late join.
- `crates/sponge/src/record.rs` writes and parses the extra item fields.
  The timestamp records only an active cloud's start. The armed state uses
  the empty timestamp and preserves a pending contact across save and load.
  State 6 uses the carry extension with no ground release. State 7 holds
  the active cloud and its transform, or a spent item awaiting release.
  The world validator also checks the actual item in a selected throw slot.
- Keeper's two exclusive kinds never enter the map container states 1 and 2.

## Content

Run `scripts/sponge/make_pack.py` with the pinned donor assets and the
stock sounds listed in `impact.py` to make sponge@7. A cached sponge@6
can also be upgraded with `scripts/sponge/impact.py` and the same sounds.
`scripts/sponge/tiling.py` makes sponge@8 from sponge@7. Only version 8 is
in the manifest.

The burst plays `artefacts/sponge_burst` (retail plays `weapons/f1`). This
mono effect mixes the filtered attack of `f1_base_01` with the gas anomaly
recording and uses the anomaly's spatial settings. Its two hiss layers
together are as loud as the anomaly's own hit: above 2.65 kHz -21.5 dB RMS
against the recording's -20.8, and -15.7 LUFS against -16.1. Version 6 had
-17.1 dB and -11.8 LUFS.

The burst's materials `sponge_exp`, `sponge_exp_part` and `glow_spher_half`
take their transparency from the colour of a DXT1 texture in the donor builds
(0.28d0's `use_ttransparency_dxt1`, 0.69d0's `use_t_transparency_g`). 0.26g
reads a texture's alpha, and a DXT1 texture has none, so each particle drew as
a solid square. `impact.py` ships those textures as DXT5 with their colour as
the alpha (`scripts/artefact-hunt/dxt.py`).

The cloud's smoke tiles its maps as retail's (sponge@8). `make_pack.py` drops
the fields 0.26g's forward effect did not read before exe patch 169, the
tiling among them, so `dust_tiled2` drew its dust once across each particle
instead of 4 x 4 times and `glow_spher_distortion` its smoke once instead of
2 x 2: four and two times as coarse, a blur where the particles fill the view,
inside the cloud. `tiling.py` gives the two materials `use_uv_tiling` and
0.69d0's factors, which patch 169 reads (CONFIG_USE_DISPLACEMENT and
`constant_tile_uv`, with pack forward-effects' programs).

The body uses the default material to avoid a grenade bounce.
The twelve client localization tables supply all player-facing text.

Use `tools/check sponge` for the linked client with the pack and
`tools/check artefact-keeper` for the gift. A local match with this build
must also enter the world corpus before merge.
