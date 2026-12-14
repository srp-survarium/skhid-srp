# Coil

The owner, 2026-12-14: "let's also add coil as an artifact, when you activate it, all artifacts
around you are disabled", "in 10m", "both passive and active effect", "it also decays after
usage", "coil was modeled just like rattle was", "it needs some good color also for activation",
"something which screams 'disabling artis'"; its passive of its own: "idk, we can discuss".

Every line not quoted above is **proposed** (mine, for the owner to confirm or change).

## What exists

- No Survarium build implemented it: 0.26e, 0.26g and 0.27d ship only its model,
  `models/item/artefacts/artefact_coil.model` (render, collision, LOD 200/400/600; materials
  `item/artefacts` and `item/artefacts_glow_crystal`, both 0.26g's). No config, text or code.
- The lobby atlas has its picture: cell [18,1] of the consumables atlas (icon id 17), used by no
  0.26g item (rattle.md, "The item"); the hud's quick slots have it as cell 0 (`QuickSlots.as`
  NATIVE_HUD_ICONS's first id).
- So it is built as the Rattle was (rattle.md): our config and texts, the shipped model, Rattle's
  object with a vtable of its own, given by Keeper.

## The rules

- Owner: activating it disables every artefact within 10 m of the activator, its passive and its
  active.
- Owner: it wears as every kind does (artefacts.md, "Wear from activation"): each activation
  spends a use and keeps 80 % of the power (90 % with the Artifact-master); the quick slot shows
  the power, the Pilgrim container gives uses back, an anomaly's spawn would make it fresh. No
  kind is ever used up (0.8^uses never reaches 0, `amount` -1): neither is the Coil.
- Proposed: the power scales how long the disabling lasts: 10 s fresh, 8 s after a use, 6.4 s
  after two. The reach stays 10 m.
- Proposed: no passive of its own in this version (the owner: "we can discuss"; options in the
  PR).

## When and who

- At the press, as every kind: the copy in its passive with its cooldown 0 (artefact_base::action
  0x313300); the reach is taken at that tick (the activation's hook 0x313333, after enable_active).
- Proposed: reached = every other living player whose feet are within 10 m of the activator's
  (Resonance's measure, 3D, through walls), teammates and enemies alike. The activator's own
  artefacts are not disabled.
- Proposed: a reached player stays disabled until the Coil's active ends, wherever he goes; one
  who walks into the 10 m after the press is not (Cascade's model: the places an activation reached
  keep it to its end). Through a death and a respawn too.
- Proposed: duration 10 s (the Rattle's), times Knowledge of Artifacts (modifier 39, as every
  active) and the copy's power; cooldown 60 s (Onyx's, the longest: it hits everyone in reach).

## What "disabled" does

- To every artefact a reached player carries, of every kind, the ones he picks up meanwhile too:
  - its passive gives nothing: Spring's bonuses, Onyx's protection, Larkspur's regeneration, the
    Sponge's toxin healing, the Rattle's quiet (patch 109's power of the copy is 0);
  - its key fires nothing: no use spent, no glow, no cooldown (as a fifth copy, patch 109's press);
  - proposed: a Sponge cannot be raised for its throw;
  - proposed: an active already running ends at once: its glow stops and its cooldown starts at its
    next tick (its time left set to 0; no refund);
  - its leg glow (Artifact Sight) goes out: it counts for nothing.
- Proposed: Resonance and Cascade: a disabled player's copies share nothing; a copy of a teammate
  who was not reached still gives him its share. A copy handed to a player who was not reached
  works for him.
- Proposed: several Coils: a player is disabled while any Coil that reached him is active; they do
  not add up. A reached Coil cannot fire, and one already active is cut as any active (its
  disabling ends with it). One's own Coils fire together on one key (patch 54's press, as every
  kind): each spends a use, the reach and the time are one's.
- A Sponge cloud already burning and a Sponge in the air are not carried: untouched.

## What players see

- The activator: the Coil's glow on his body, in both views (as the other kinds' since
  artefact-glow@4), for the disabling's length: Lifebone's mist in a harsh static violet
  (0.55, 0.30, 1.00; no other kind's: Spring blue, Larkspur green, Onyx orange, Rattle greyish
  yellow). The worn tiers as every kind's.
- The reached players: their active glows end; proposed: every artefact quick slot of theirs shows
  red (patch 84's interrupted drug's red) while disabled, and their hud says once "Your artifacts are
  disabled for N s." (`st_coil_disabled_message`).
- Proposed later (needs particle authoring and a capture): a violet pulse running out to 10 m and
  crackling arcs on the reached players.
- Texts: name, description, pickup and activation hints in the twelve languages, the numbers from
  its config (`{data/active/radius}`, `{data/active/duration}`).

## The registry's room

- Every map's hidden Keeper pool holds 20 copies of each kind. The core world registers every
  artefact of the map in a buffer_vector of 128 kept inline (game_world_core +1894Ch; its push
  0x31C360 is a fatal "buffer overflow" past it), and Radar (v011e_level_03) was at 128 already: 28
  of its own and five kinds' 100. Patch 109 gives the registry a block of the game's allocator for
  255 entries at the constructor (0x2CFFE8) and frees it at the destructor (0x2D0355); an id is a
  byte, 0xFF none, so 255 is the most there can be. srp refuses a map past 255 (maps.rs). Radar now
  registers 148.

## Where it comes from

- Keeper of the Artifacts only, as the Sponge and the Rattle (artefact-skills.md): draw 6; 20
  dormant copies a map in the hidden pool (artefact-keeper-1.json); srp refuses a map anomaly with
  a container that could spawn one.
- Proposed shares: Onyx 5 %, the five others 19 % each (Larkspur, Spring, Sponge, Rattle, Coil);
  were Onyx 4 %, the four others 24 %.
- Proposed: weight 0.2 kg (the Rattle's).

## Late joiners, rollbacks, replays

- Its record is the Rattle's: in state 4 its time left (u32) after artefact_base's, and patch 109's
  places the activation reached after its cooldown (the u32 every active copy saves, Cascade's). A
  world carries both; every game, a late joiner, a resync and a replay's seek computes the
  disabling from them. No other state is kept.
- srp-validate parses it as its own kind (data/type 13): the Rattle's states (never 1 or 2: no
  map container gives one).

## Bots

- Bots never press artefact keys: they never fire a Coil. Their carried copies are disabled as
  anyone's (the games compute it); the match server knows nothing of artefacts.

## Ordering

- The press (0x313300) spends the use (patch 109, 0x31331C), enable_active sets the time
  (duration x modifier 39), the activation's hook (0x313333) scales it by the power it fires with,
  takes the reach and cuts the reached actives; each of them ends at its own next tick
  (artefact_base::tick 0x313200: tick_impl, then active_effect_ended, then end_active 0x313530).
- Every effect read after the press reads its copy as disabled (patch 109's `power`, `own`).

## Release

- Exe: patch 59 (the Coil's cook and object, beside the Rattle's), patch 109 (the disabling, the
  registry's room).
- Content: pack coil@1 (item 760, its config, its glow), artefacts.tsv and items.tsv rows,
  artefact-keeper-1.json with the Coil's 20.
- Changes what a match computes: the `next` row of `simulation_changes.tsv`.
- The site: its wiki entry from its config.
