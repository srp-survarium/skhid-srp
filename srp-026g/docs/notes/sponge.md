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

## In the hand

H and its quick key hold it up over the palm and offer it to a teammate, and
a carrier's death drops it to the ground, as every other kind (patch 78,
[held artefact transfer](held_artefact_transfer.md); the owner, testing
release 97: "holding sponge in a hand doesn't work": the carry had no draw for
it). The carry draws Rattle's callback's model, the Sponge being Rattle's
object. The armed draw adds the model when it is not in the scene and moves it
when it is (its render instance's bit): a pull with no frame drawn since the
carry ended finds it in the palm.

## Its states

The builds that have the Sponge keep its throw in the artefact's own state
(artefact_base's `m_state`), in two states past every other artefact's:

| Build | The others' states | Armed | Exploded (the cloud) | Then |
|---|---|---|---|---|
| 0.28d0 (x86, `m_state` +2ECh) | 0..5 | 6, at the release with its fuse (0x5145D8) | 7 (0x514304) | 0 at the cloud's end (0x51435B) |
| 0.69d0 (x64, `m_state` +4F0h) | 0..6 | 7, at the pull (set_state, vtable +170h, 0x20039F84D) | 8 (0x20039FFDD) | |
| ours | 0..5, and 6 on the ground (patch 78, every kind) | 7, at the pull | 8 | 0, or out of its slot |

Both originals leave an armed Sponge as it is when it leaves the inventory
(0.28d0's on_removed 0x513200 returns on 6, 0.69d0's 0x20039F34D on 7), and
0.28d0's tick skips the base's while armed or exploded (0x51417A), as ours. Until this revision ours used 6 and
7, 0.28d0's numbers, and patch 78's ground copy took 6 too: an armed Sponge
then carried the ground's 20-byte record, empty, and a held Sponge could not
be dropped. The ground state is now every kind's, the Sponge's two past it as
retail's are past its base game's.

0.26g's world packs the state in three bits under the use count (patch 109's
wear, `ArtefactWear::inline`): 8 does not fit, so an exploded Sponge is
written in the extended form (FFh, the u16 count, the state byte).

## Contact and the cloud

The item key uses the existing throw animation (not while a Coil disables its
carrier's artefacts: [Coil](coil.md)). The pull selects the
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
  State 7 is armed, in the hand or the air. State 8 holds the active cloud
  and its transform, or a spent item awaiting release. On the ground (6) it
  is an unarmed Sponge after any artefact's ground record.
  The world validator also checks the actual item in a selected throw slot.
- Keeper's two exclusive kinds never enter the map container states 1 and 2.

## Content

Run `scripts/sponge/make_pack.py` with the pinned donor assets and the
stock sounds listed in `impact.py` to make sponge@7. A cached sponge@6
can also be upgraded with `scripts/sponge/impact.py` and the same sounds.
`scripts/sponge/passive.py` makes sponge@9 from sponge@7 (the passive's
rate), and `scripts/sponge/tiling.py` sponge@10 from sponge@9 (the cloud's
tiled maps). Only version 10 is in the manifest.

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

### The cloud from inside (sponge@10)

The owner, in the test of release 97: "from outside it looked fine, inside I
am not so sure". The cloud is `particles/fx/artifacts/mochalka_explosion`,
0.69d0's file (but its `MarginMultiplier`, 0 everywhere, which 0.26g's loader
has not). Two of its emitters last the cloud's whole time:

| Emitter | Material | Particles | Size | Fade by distance to the eye |
|---|---|---|---|---|
| `glow_sphere_small` (smoke) | `glow_spher_distortion` | 2 a second, 3.5 to 4 s, alpha to 0.45 | 8.1 to 11.2 m | whole from 6 m, gone at 2 m; gone past 100 m |
| `dust_offset` (dust) | `dust_tiled2` | 12 a second, 3.5 to 4 s (about 45 alive), alpha 1 | 3.0 to 5.8 m | none near; gone past 20 m |

Both spawn within 4 m of the axis, 1.6 m up. From outside the smoke is the
cloud. From inside the smoke has faded away and the dust squares fill the
view. 0.26g reads the four distances (`particle_action_distance_attenuation`,
0x36FC60) as the later builds name them.

Until sponge@10 the two materials drew their maps once across a particle:
`make_pack.py` drops the fields 0.26g's forward effect did not read before exe
patch 169, the tiling among them. The dust's map (`dust_tile`, 128 x 128)
covered 3 to 5.8 m, a texel 2.3 to 4.5 cm wide where retail's is 0.6 to
1.1 cm: a blur at arm's length. `tiling.py` gives both `use_uv_tiling` and
retail's factors.

Every build with the Sponge that could be read has the same cloud:

| Build | Cloud's emitters | Dust map tiled | Smoke map tiled | Soft edges | Maps |
|---|---|---|---|---|---|
| 0.28d0 | the two above; their rate falls to 0 at 6 to 7 s (the cloud lasts 10) | 4 x 4 | 2 x 2 | on | `dust_tile` 128 x 128 DXT5, `smoke_tiled` 256 x 256 DXT1 |
| 0.31a2, 0.32a4, 0.45a6 | as 0.69d0 (one file in the three) | 4 x 4 | 2 x 2 | on | the same pictures |
| 0.46c2 | as 0.69d0 | 4 x 4 | 2 x 2 | on | the same pictures |
| 0.69d0 | the two above, for 20 s | 4 x 4 | 2 x 2 | on | the same sizes; `smoke_tiled` brighter (mean 199 of 255 against 171) |
| sponge@9 | 0.69d0's | 1 x 1 | 1 x 1 | on | 0.26g's `dust_tile` (0.31a2's bytes), 0.28d0's `smoke_tiled` |
| sponge@10 | 0.69d0's | 4 x 4 | 2 x 2 | on | as sponge@9 |

Sizes, rates, lifetimes, spawn volumes, the near and far fades, the facing
(`Rectangle` for the smoke, `ToPath` for the dust) and every other value of
the particle are equal from 0.31a2 to 0.69d0 (the earlier ones differ from
0.69d0 in six unused `SubImg` counts). No build fades the dust near the eye
or draws the cloud another way from inside, so the reference is 0.69d0 and
the tiling is the one difference. 0.44a5 (its archive is no longer on disk)
and 0.52ab (the archive has no setup program) were not read; 0.44a5 lies
between 0.32a4 and 0.45a6, whose particle is one file. Not compared: the
renderers themselves (how 0.69d0's programs fade a soft edge or sort the
squares against 0.26g's); that would be exe work.

A tiled material asks for other shader programs, and 0.26g stops a map's load
with "binary data for shader ... not found!" when one is missing. The keys,
as the game composes them: `effect_fstage_default_materials::compile`
(0x1D8F40) run on each material of the pack in the original exe and in the
patched one, `compile_begin`'s vertex input type (0x1CD0C1; type 8 sets
CONFIG_USE_SUBUV), `fill_shader_configuration_macros` (0x3C9B80) run on the
result, and the masks of players' `shaders/masks` (`modify_shader_configuration`
0x3D9DC0 keeps only a mask's macros). `{V}` is the vertex input type.

| Material | Configuration | `forward_base.ps` | `vertex_base_z_shifted.vs` |
|---|---|---|---|
| `dust_tiled2` | `00008080 00004002 00002000 40880000` | `______1________2_011__{V}________0_0__________1_0_1__100_0________0__` | `_________________0____{V}________0_0_________________1_0_____________` |
| `glow_spher_distortion` | `00000080 00000002 00002000 00880000` | `______0________2_010__{V}________0_0__________0_0_1__100_0________0__` | the same |

In `forward_base.ps`'s key: CONFIG_TNORMAL (the uv distortion), CONFIG_EMISSIVE
2 (a map), CONFIG_USE_SUBUV 0, CONFIG_TTRANSPARENCY 1, CONFIG_REFLECTION (the
angle attenuation), CONFIG_USE_UV_SCROLLING, CONFIG_USE_FUZZINESS 0,
CONFIG_USE_SOFT_EDGES 1, CONFIG_USE_DISPLACEMENT 1 (the tiling), CONFIG_USE_OLTA
0. The other four materials of the pack keep the keys they had.

Players' `resources.db.base_96` (sha256 `db9073e7...c8a9`, `release/base.tsv`)
holds all three keys for every vertex input type, 0 to 14: 45 programs, each
byte for byte pack `forward-effects@1`'s file (`resources.db.patch_69`
brought them; the stock db has none with CONFIG_USE_DISPLACEMENT 1).
`release/patches.tsv` lists no patch over the base. Release 97's test patches
add no program of either family, and their `shaders/masks` (new for
`composition_v011w.ps`) has both families' masks as the base's. Nothing was
compiled.

The body uses the default material to avoid a grenade bounce.
The twelve client localization tables supply all player-facing text.

Use `tools/check sponge` for the linked client with the pack and
`tools/check artefact-keeper` for the gift. A local match with this build
must also enter the world corpus before merge.
