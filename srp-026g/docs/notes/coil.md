# Coil

The owner, 2026-12-14: "let's also add coil as an artifact, when you activate it, all artifacts
around you are disabled", "in 10m", "both passive and active effect", "it also decays after
usage", "coil was modeled just like rattle was", "it needs some good color also for activation",
"something which screams 'disabling artis'"; its passive: "Interference: other players' artefacts
within 10 m of you work at 90%, every single new coil stacks those 10%", "this should work from
the same logic we already have for making artifacts weaker"; "coil is split into two parts passive
and active, passive makes artis weaker by 10%, active just disables them (greys them out in menu),
even if someone has onyx active, then someone w/coil steps in and activates: onyx is disabled and
after 10s cooldown starts for active; for not active, previous cooldown just continues"; "when you
activate it, you cannot activate artis too"; it "loses power like other artis"; "and coil II makes it
so weaker part is only applied to enemies, not teammates"; "passive coil never weakens coil".

Lines marked **proposed** are mine, for the owner to confirm or change; the rest are his.

## What exists

- No Survarium build implemented it: 0.26e, 0.26g and 0.27d ship only its model,
  `models/item/artefacts/artefact_coil.model` (render, collision, LOD 200/400/600; materials
  `item/artefacts` and `item/artefacts_glow_crystal`, both 0.26g's). No config, text or code.
- The lobby atlas has its picture: cell [18,1] of the consumables atlas (icon id 17), used by no
  0.26g item (rattle.md, "The item"); the hud's quick slots have it as cell 0.
- So it is built as the Rattle was: our config and texts, the shipped model, Rattle's object with a
  vtable of its own and the same slots (`rattle_026g.c` `coil_vtable`, `coil_construct`), data type
  13, items_dict 760. The cook's construct and size take type 13 at the Sponge's sites; its
  callback once the model, particle and sound are loaded (on_derived_resources_loaded 0x25E960)
  switches on the type through a table of 3 to 8 with no bound, so patch 59 gives a Coil the
  Rattle's case there (`coil.loaded`). Without it the 13 read the code after the table as an address
  and jumped to 0xF38B5550: the revision 98 test (2026-12-14) crashed in every match, when the
  load cooked the hidden pool's first Coil.

## Wear

- It loses power like every kind (artefacts.md, "Wear from activation"): each activation keeps 80 %
  (90 % with the Artifact-master); the quick slot shows it, the Pilgrim container gives it back;
  never used up (0.8^uses never reaches 0, `amount` -1).
- The power is patch 109's `power`, the one factor every artefact effect is scaled by (Spring's
  bonuses, Onyx's protection, Larkspur's regeneration and heal, the Rattle's quiet, Larkspur II's
  energy, Onyx II's landing): the Coil's passive share is its power's share of 10 %.
- **Proposed**: its disabling lasts its power's share of its active (10 s fresh, 8 s after a use,
  6.4 s after two). The other kinds keep their active's time at any wear (their strength wears);
  the disabling has no strength, so the time is what wears. The other way: 10 s at any wear.

## Passive: Interference

- Carried (in its passive or its active), every artefact of every other player within
  `data/passive/radius` (10 m, feet to feet) of its carrier loses `data/passive/interference` (10 %)
  of its power for each Coil: one Coil 90 %, two 80 %, three 70 %.
- It works through the wear's power (`power`): what a player's copies keep multiplies their own wear
  power, so every effect, passive or active, a Resonance or Cascade share of them, follows it: a
  copy worn to 90 % near one Coil works at 81 %.
- Copies count by the usual rule: a carrier's first 4 Coils (container order), and **proposed** at
  most 4 in all whoever carries them (as a recipient takes at most 4 of a kind): at least 60 %.
- A Coil's share is its own wear power's (a Coil used twice takes 6.4 %).
- Interference never weakens a Coil ("passive coil never weakens coil"): any Coil, its carrier's own,
  another carrier's: a Coil's power is its wear's alone (its share, its disabling's time), so Coils
  near each other never lean on each other; their carriers' other artefacts are weakened as anyone's.
- The carrier's own artefacts are not weakened; a carrier a Coil disables weakens nobody.
- Coil II (the owner: "makes it so weaker part is only applied to enemies, not teammates"; "like all
  other artis II"): skill 535 of the artefact tree, row IV column 4 (15 points, one rank, beside
  Spring II, Onyx II and Larkspur II; artefact-skills.md), modifier 40 bit 15: its holder's Coils
  weaken only enemies (`artefact_skills::Weakens`, the carrier's current kit). A teammate is a
  player of the same team (0 or 1, `Player::ally`): in Free for All and Arms Race everyone is an
  enemy. The skill uses the Coil's inventory icon.

## Active: the disabling

- At the press, as every kind: the copy in its passive with its cooldown 0 (artefact_base::action
  0x313300); the reach taken at the activation's hook (0x313333, after enable_active).
- It disables every artefact of every living player within `data/active/radius` (10 m), its
  activator too ("you cannot activate artis too"), teammates and enemies alike, until its active
  ends (**proposed**: wherever they go; one who walks in later is not touched; through a death and
  a respawn; it ends early if the Coil's active ends early, as at its carrier's death).
- Disabled: every passive gives nothing, every key fires nothing (no use spent), a Sponge is not
  raised, the quick slots are grey.
- An active one hit is cut at once (artefact_base::end_active: its glow ends) and its cooldown
  starts when the disabling ends (its cooldown + the disabling's time left then); one cooling keeps
  its cooldown running.
- **Proposed**: an active Coil is not cut by another (it is the disabling: two of one's own fired
  together would cut each other); a disabled Coil cannot fire and its Interference stops.
- **Proposed**: duration 10 s (the Rattle's), times Knowledge of Artifacts (modifier 39, as every
  active); cooldown 60 s (Onyx's).
- A Sponge cloud already burning and a Sponge in the air are not carried: untouched.

## Resonance and Cascade

- With Cascade, the same pulse covers a 10 m radius around the holder and around each
  living teammate within 6 m of the holder at activation. A teammate standing exactly
  6 m ahead can bring a target 16 m ahead into the pulse. Only the holder selects
  the centres. Teammates cannot relay it farther.
- The game takes the union of those areas before interrupting any active copies.
  Overlapping areas hit a player once. The existing saved set of affected places
  keeps the same duration, including wear, across movement and world restores.
- Resonance leaves Interference with the carrier. Coil II still affects only
  the passive. The pulse always hits both teams and the holder.
- A weakened or disabled carrier's tree copies share at the power they have (`power`, the one
  factor): a Resonance share of a copy weakened to 90 % gives 90 %; a disabled carrier's copies
  share nothing; a copy of a teammate who was not reached still gives a disabled player its share.

## What players see

- The model: 0.26g's artefact_coil, its crystal in the icon's deep cobalt, lit through at its edges
  as glass and darker in the middle, with a faint glow (the owner, 2026-12-14: "coil is too
  bright", "I think coil blue can be darker, similar to the icon", then "that crystal had a
  different way light passes through it based on whether it was on edges or not (like glass)").
  0.26g's crystal material (item/artefacts_glow_crystal, which no 0.26g item showed) is the body's
  item/artefacts with its edge light on (fuzziness x10, power 1, its colour at saturation 0.1:
  nearly white over the whole face) and an emission of 100 x (0.07, 0.09, 0.33) over the whole
  crystal: luminance 10.2, twice Larkspur's brightest spot, pale and flat, and the room lit blue.
  coil@3 took the emission to 16 (still pale), coil@5 to the icon's blue x 1 with the edge light
  off. The pack's copy (item/artefact_coil_crystal, coil@6) keeps the edge light at x10, at the
  edges alone (power 4, as item/artefacts') and in the crystal's own blue (saturation 1: its
  diffuse's colour, the texture there blue, sRGB (50, 120, 186) on average), and emits the icon's
  crystal blue (its lobby cell's blue pixels' mean, sRGB (45.5, 87.4, 166.4), linear (0.023,
  0.095, 0.391)) x 1: luminance 0.10.
- The activator: the Coil's glow on his body, in both views: Lifebone's mist in a static violet
  (0.62, 0.44, 0.80; no other kind's colour), no brighter than Lifebone's green by luminance (0.51,
  the green's 0.57) or by its strongest channel (0.80, the green's 0.80). It was (0.70, 0.40, 1.00)
  until coil@3. The worn tiers as every kind's.
- Everyone disabled: artefact quick slots grey (their own cooldowns still swept), and the hud says
  once "Artifacts disabled for everyone within R m for N s." (`st_coil_disabled_message`, the
  owner, 2026-12-14): R the Coil's data/active/radius to the nearest metre, N its time left in
  whole seconds rounded up (the hud's `%s`). A fresh Coil's time is 10 s x Knowledge of Artifacts
  (modifier 39: 12.5 s at its rank 5, shown as 13).
- **Proposed later** (particle work and a capture): a violet pulse running out to 10 m, arcs.
- Texts: name, description, pickup and activation hints in the twelve languages, the numbers from
  its config.
- Held in the hand as every kind (patch 78, held_artefact_transfer.md): H and its quick key raise it
  over the open palm, E hands it to a teammate, a death drops it to the ground (state 6). It is
  Rattle's object, so Rattle's callback draws it (`carry_runtime::ArtefactDraw::of_item`), at the
  palm fit every model gets from its bounds (the largest side 14 cm: 0.26g's artefact_coil, 28 x 12 x
  33 cm, shows 12 x 5 x 14 cm, the Spring's size). `check_artefact_carry_026g.py` holds, hands over
  and drops a Coil.

## The registry's room

- Every map's hidden Keeper pool holds 20 copies of each kind. The core world registers every
  artefact of the map in a buffer_vector of 128 kept inline (game_world_core +1894Ch; its push
  0x31C360 is a fatal "buffer overflow" past it), and Radar (v011e_level_03) was at 128 already: 28
  of its own and five kinds' 100. Patch 109 gives the registry a block of the game's allocator for
  255 entries at the constructor (0x2CFFE8) and frees it at the destructor (0x2D0355); an id is a
  byte, 0xFF none, so 255 is the most there can be. srp refuses a map past 255. Radar now registers
  148.

## Where it comes from

- Vostok Radar Station's lethal transformer Electra gives Coil in v0.11, v0.21 and v0.26
  (`radar-coil-1.json`). Its three copies share five containers, with at most one Coil
  available at a time. The first spawn is at 60 s. The corridor Electra still gives Onyx.
- Keeper of the Artifacts still has Coil as draw 6, with 20 dormant copies per map in the
  hidden pool (`artefact-keeper-1.json`). **Proposed** shares: Onyx 5 %, the five others 19 % each (were 4 % and 24 %).
- **Proposed**: weight 0.2 kg (the Rattle's).

## Late joiners, rollbacks, replays

- Its record is the Rattle's: in state 4 its time left (u32) after artefact_base's, and patch 109's
  places the activation reached after its cooldown (the u32 every active copy saves, Cascade's). A
  cut copy's cooldown is its own record's. Every game, a late joiner, a resync and a replay's seek
  computes the disabling and the Interference from them (the carriers' places and Coils). No other
  state is kept.
- srp-validate reads Coil as its own kind (data/type 13). A fresh Coil can be spawning
  (state 1) or ready (state 2) in an anomaly with containers. Keeper has no containers.

## Bots

- Bots never press artefact keys: they never fire a Coil. Their copies are disabled and weakened
  as anyone's (the games compute it); the match server knows nothing of artefacts.

## Release

- Exe: patch 59 (the Coil's cook and object), patch 109 (the Interference in `power`, the
  disabling, the registry's room).
- Content: pack coil@6 (item 760, its config, its crystal's material, its glow), artefacts.tsv
  and items.tsv rows, artefact-keeper-1.json with the Coil's 20; the hud movie (the grey slot).
- Changes what a match computes: the `next` row of `simulation_changes.tsv`.
- The site: its wiki entry from its config.
