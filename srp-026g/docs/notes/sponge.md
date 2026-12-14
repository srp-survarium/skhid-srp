# Sponge

The Keeper draw is the only source of Sponge (item 758, type 12). The map has
20 copies in the hidden Keeper pool and no container that can spawn one.
See [Keeper of the Artifacts](artefact-skills.md) for the shared draw, the
once-per-place rule and late joins.

## The passive

While the Sponge is in the inventory (held or armed), the carrier's toxin
pool (`infection`) heals 1/60 of itself a second: the whole pool in 60 s,
half the antitoxin's rate (0.5 over its 15 s, 1/30 a second; the owner,
2026-12-14: "sponge rn is too strong on healing from anomalous damage", "it
should be twice slower as antitoxin"). It heals from the hit on, with no
delay, up to full, and stops when the carrier dies or the Sponge leaves the
inventory. It is a regeneration modifier of the pool, linked as a Lifebone's
(callback 0x312590): `data/passive` regen_add 1/60 (a second), timeout_mul 0,
threshold_add 1.5; the pool's own rate, delay and limit are 0. Each carried
Sponge adds its own. Until sponge@9 regen_add was 1000, which refilled the
pool at the next tick.

0.28d0 and retail (0.69d0) heal nothing there (regen_add 0). Retail's passive
takes 20 % off radiation and explosive damage instead (`damage_mod` -0.2,
`protecting_from_hit_types`), which 0.26g's Sponge does not read.

## Contact and the cloud

The item key uses the existing throw animation. The pull selects the
thrower. Holding the item has no time limit. If the animation is interrupted before launch, the item returns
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

In the modes played in rounds (Artifact Hunt, Freeze Tag) a round's start ends
every cloud, as its time's end does (the owner, 2026-12-14: "in round modes
(like arthunt or freeze) the new round should remove active sponge", "otherwise
someone could throw it into enemy spawn and everyone will respawn and quickly
die"). The rounds' one path, `round_countdown::respawn_tick`, does it at the
step that respawns everyone, before it makes them due: the respawn rule ticks
in the step's first delegate list (0, 0x316A56) and the anomalies, which tick
the pool's artefacts and so the clouds' zones, in its last (6, 0x318B2C), so
no zone of the last round ticks again. An armed sponge still in the air then
bursts in the new round.

The splash is at the burst point. The cloud stands upright on the floor below
it: the first walker collision a ray straight down meets (the foot IK's
filter), or the burst point with none. Its cylinder (the mesh's scale is its
half extents: 5.5 m radius, 1.5 m half height, 1 m up its axis) reaches from
0.5 m below that floor to 2.5 m above it. The zone reads its hit curve at each
player's feet (player+40Ch): full to 0.9 of the way out, 0.1 at the edge, and
0.1 for feet outside the cylinder. Before, the cloud took the burst's own
transform: the thrower's hand bone tipped the cylinder over, and a burst on a
body or a wall lifted it above the feet.

Each 50 ms tick inside the cloud hits the body pool (health 1) for 0.01 at
full curve, 0.2 a second, after the isolation of the Resistance skill and the
anomaly damage modifier; armour items do not cover the body pool. Standing in
it kills in 5 s unprotected. The hits carry no hit id, as a grenade's
(FFFFFFFFh). The inflictor's id was FFFFh, which the damage model reads as a
u32: a body part keeps its largest damage of each id until it regenerates and
takes a later hit of that id only past it, so one tick in 5.5 s landed, about
1% of the cloud.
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
`scripts/sponge/passive.py` makes sponge@9 from sponge@7 (the passive's
rate). Only version 9 is in the manifest.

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

The body uses the default material to avoid a grenade bounce.
The twelve client localization tables supply all player-facing text.

Use `tools/check sponge` for the linked client with the pack and
`tools/check artefact-keeper` for the gift. A local match with this build
must also enter the world corpus before merge.
