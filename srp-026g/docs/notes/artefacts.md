# Artefacts (the owner, 2026-10-22)

Client patch 54 (README section 54, client_patch.md section 3.51) and the table
`scripts/content-edit/artefacts.tsv`. The stock code and numbers:
`tools/re-kit/v026g` and the decoded retail configs (`gameplay/items/artefacts/*.options`).

## The idea

- Three combat artefacts (Onyx, Spring, Lifebone) that are best used together, one of each.
- Stacks of one kind stay possible and add up: a stack is a stronger burst, not a longer one.
  Onyx is the exception (2026-10-25): a stack is a longer burst, not a stronger one.
- The original developers mostly buffed them after 0.47 and nerfed Onyx; here Spring and
  Lifebone are buffed from 0.26g's numbers, Onyx nerfed (2026-10-25).

## Every artefact

- Passive from pickup to death, as before; each copy's passive adds up with the others'.
  A death keeps the artefacts in that kit's containers (passive off while dead); a respawn in
  that kit switches their passives on again, a respawn in another kit leaves them in the first
  kit's containers until a spawn in it again (each kit its own object). A take with every
  container held replaces the first container's (it is gone, dormant).
- A press of an artefact's key fires every artefact of that kind in the slots that is ready
  (its passive, its cooldown 0): one key, all of a kind, their actives added up.
- At most 4 copies of a kind count (the owner, 2026-11-07; artefact-skills.md "At most 4 copies
  of a kind"): a press fires only the ready ones among the first 4 of the kind in the containers
  (in their passive or active, container order); a fifth (Artifact Container) is never fired and
  stays ready, so its active adds nothing (and it gives no passive).
- A copy on its cooldown or already active does nothing on that press; it is not fired later.
- A press that fires a copy starts the cooldown of every other copy of that kind on its cooldown
  again, the whole of it (the owner, 2026-11-22: "if you get new artifact, you can still activate
  it, but this resets timer on other artis of the same type"). So a kind is used once a cooldown,
  however many copies and whenever they were taken.
  - The report (a player, revision 49): one Onyx taken and fired, then another taken and fired:
    each cooled down on its own and the two were fired in turns, an Onyx twice as often (three or
    four, three or four times).
  - A copy still active is left as it is: it ends and cools down on its own, and the next press
    that fires another starts its cooldown again.
  - A press that fires nothing (every copy cooling or active) starts no cooldown again.
  - Firing the copy that is ready first, while another has seconds left, costs that other its
    whole cooldown: waiting for both fires them together.
- The key of a copy that is not ready still fires the ready ones of its kind.
- Different kinds have their own keys and cooldowns: Onyx, Spring and Lifebone fire on their own.
- Every game of the match computes this the same way (the press is an input).

## Pilgrim set

All six Pilgrim pieces together multiply remaining power by 1.15 (the
set's extra container was removed on 2026-12-17, set-bonuses.md). A fresh
copy works at 115%, an 80% copy at 92%.
The quick slot shows the same power (115%, 104% after one use with the
Artifact-master, 93% after two) and climbs with the restoration between
them (Restoration, "What the player sees", below).
The multiplier follows the current holder. Removing a piece or transferring
the copy leaves its use count untouched. The container's existing restoration
speed and the Artifact-master's wear rate are independent of this bonus.

Resonance and Cascade use the source's power. Coil interference uses the
Coil holder's bonus and reduces other kinds after their set bonus. A full
Onyx II still prevents at most all fall damage. Larkspur II still stops at
full stamina.

## Wear from activation

Each combat artefact starts at full power. A successful activation spends one use of that copy.
Each activation retains 80% of the previous one's strength. Uses five through ten deliver
40.96%, 32.77%, 26.21%, 20.97%, 16.78% and 13.42% of full power. The passive drops to the
next tier immediately, including while the active runs. The copy stays usable whenever its
normal cooldown ends. An anomaly spawning a new copy restores full power. Passing a copy to
another kit or player preserves its wear. A holder with the Artifact-master in a pocket keeps
90% per activation instead (below).

Spring scales its bonuses, Onyx the damage and piercing it would prevent, Larkspur the
missing health it would restore, the Rattle what it takes off its carrier's steps and shots
(rattle.md), and the Coil how long it disables (coil.md). A [Sponge II](sponge.md#sponge-ii)
throw leaves 70% of the previous charge regardless of the holder's booster. Its quick slot
shows this charge, including Pilgrim restoration. Charge scales the passive healing rate,
the duration of the next cloud and the damage of each gas tick.
[Rattle II](rattle.md#rattle-ii) bypasses bear traps for the entire active period at any power.
Larkspur II's energy is its power's share of the whole bar, capped at full. Larkspur still clears
injuries on each successful activation.
Resonance and Cascade use the source copy's power. Each worn activation plays a particle effect
with its emission scaled to the nearest 8-bit intensity in both views, including its light emitter.

The quick slot shows one number, the copy's power for its holder (its wear's, times the
Pilgrim set's 1.15), rounded to the nearest percent, and `<1%` below one percent. While the
copy is active it shows the power it fires with (the hook tells the count before the press);
the change (`100% -> 80%`, plain ASCII: the cell's Open Sans Condensed Bold has no arrow, U+2192, nor does any copy in the game) shows briefly once its cooldown starts (the owner, 2026-11-26). No
hint text (the owner removed it, 2026-11-26). The count lives at +286h and permits further activations even at the native counter's
maximum. Counts below 32 use bits 3..7 of the saved state byte. Larger counts use FF followed by
the little-endian 16-bit count and the native state. Legacy snapshots decode at full strength. The simulation-change entry gates replay playback.

## Spring

- Passive: movement speed +5 % (was +2 %), aim time -5 %.
- Active (10 s, cooldown 40 s): movement speed +10 % and aim time -10 % on top of the passive
  (+15 %, -15 % in all), stamina as before (no drain, regeneration x6), and bullets do not slow
  you (their stopping power; their stamina damage as before).
- The speed applies while aiming too (aiming's own speed modifier, 20, is 0 in retail).
- `max_carried_weight_mod` (0 in retail) is no longer read: its node is the passive's aim time.

## Lifebone

- Passive: each of its seven pools (body, head, both hands, both legs, pain) regenerates
  base + 0.1/s, up to 100 %, as before.
- Regeneration starts after the pool's own 8 s without a hit (the artefact no longer adds 2 s).
- Active (3 s, cooldown 45 s): hand and leg injuries removed as before, and every body part full
  at once: its seven pools (body, head, both hands, both legs, pain), each to its own maximum (a
  limb's as Strong Bones made it). `infection` is not a body part and stays as it is. The teammates
  Cascade's share reaches get the same.
  - The owner, 2026-11-14: "larkspur doesn't heal body parts when active". From 2026-10-22 to then
    the active filled pain, body and head only: a hand or leg lost its injury (the affect) and kept
    its health.
  - What that left: the hud's doll colours a part by its pool's health (0x2370E0:
    `set_body_part_hp` with H / Hmax of both hands, both legs, head and body), and a leg's slow is
    its pool's too (the thresholds, 0x32A9C0: -10 % under 20 %, -20 % at 0), so both stayed until
    the pool regenerated. The injury's own effects (no sprint, the weapon's dispersion; the counts
    at the damage model +388h and +389h) went with the affect. An affect is applied by a hit alone
    (0x32A740, called at 0x32A2B3): removed, it came back only with the next hit on a pool still
    at 0.
- The passive goes on while the artefact is active and while it cools down: its regeneration
  modifiers are linked at the pickup (on_taken 0x313470, vtable +7Ch) and unlinked at death or
  removal (0x3132E7, 0x3134A8, vtable +84h); the press (0x313300) and the active's end (0x313530)
  touch neither, and the modifier (0x312590) reads no state. Patch 109 leaves out only a fifth copy.
- Cooldown 45 s, was 15 s (the owner, 2026-10-23): since its active is a full heal, 15 s was too
  often (Spring 40 s, Onyx 60 s). `data/cooldown_sec` 15 -> 45 in `artefacts.tsv`.
- Nothing hard-codes it: artefact_base's constructor (0x312FD0) reads `cooldown_sec` x 1000 into
  +274h, the active's end (0x3135EC) starts the cooldown from it (times the holder's modifier 38),
  and the HUD slot's fill (0x313880) is 100 - time left x 100 / it. Patch 54 only reads the time
  left (+28Ch).

## Onyx

- Passive as before: -5 % damage and piercing, each carried Onyx's adding up (x0.95 each).
- At full power, active Onyx reduces damage and piercing by 65% (both
  multipliers 0.35) for 3 seconds, with a 60-second cooldown. The existing
  absorption limit still applies. Before that limit, a fresh copy worn with
  the Pilgrim set gives a 74.75% reduction.
- Its key fires every ready Onyx; n fired together are each active 3 s + (n - 1) s (1 Onyx 3 s, 2
  Onyx 4 s, 3 Onyx 5 s) and end and cool down together. A cooling Onyx adds no time, nor a fifth
  (not fired: five ready Onyx are 6 s, as four).
- Several active Onyx reduce a hit once. Only the first active Onyx of the slots takes its
  share; the others leave the hit as it is (before: x0.1 per active Onyx, all 3 s).
- An Onyx in its passive (on its cooldown) beside an active one still gives its -5 %.
- "Activation time" read as the active's duration: 0.26g has no delay before an Onyx works (the
  press sets it active on the same tick). Owner to confirm.
- The +1 s is patch 54's (`longer_together` of `game_core::artefact`), not a config key; the 3 s is `active/duration`.
- The local activation hint gives the actual duration, such as 4 s for two ready Onyx. It appears
  once per press and stays on screen for that duration. Each quick slot shows its copy’s remaining power. The text's `%s` is the pop-up's time on screen in seconds, which patch
  54 makes the active's time left; the hud writes it in. (%s, not `{s}`: the game's localizer (0x1FEF90, every text set_parameterized_message shows) makes `{NAME}` the key of the action NAME (`{USE}`) and any other name nothing, and drops a `}` after a character; the
  owner's first test showed "for  s.".)

## The stock glow (0.26g, static reading)

- The item config's `data/effect` names `gameplay/effects/effect_<name>.options` (the cook
  0x2EC760): one particle effect, type 114, `time_to_finish` 5.
- Particle systems and light colours (RGB): Lifebone `human_zhivokost` 0.10 0.77 0.00; Spring
  `human_spring` 0.00 0.40 1.00; Onyx `human_onix` 1.00 0.48 0.00.
- Each has 10 emitters on the body; `up_light` makes about 20 point lights a second, each about
  1.7 s, radius about 1.2, no shadows.
- The press: `artefact_base::action` 0x313300 (state 3 -> 4) -> 0x313350 ->
  `game_effect_emitter::emit` 0x329050 / `game_effect_player::add` 0x2DE090 on the carrier.
- It ends when the state leaves 4 (the calculator 0x313640); the living particles fade.
- Load: `artefact_base::deserialize` 0x313760 links the effect again, or plays it again for an
  artefact in state 4: late joiners see it.
- Patch 54: each copy fired plays its own effect.

## Your own glow (the owner, 2026-10-25: "you see yourself shining (hands and body if you look
down) when you use artifact? Note that your vision should still be clear")

- The carrier sees his own active artefact's glow: on his arms and hands, and on his legs and
  body when he looks down. Everyone else sees the glow as before.
- Each kind its own colour, as in the third person: Lifebone green, Onyx orange, Spring blue.
- Vision (the owner, 2026-10-25: "use the original effects seen by other people, but with the
  head cleaned somewhat"; "we will see, a bit of that is fine"): the carrier's glow is the one
  everyone else sees, without what sits on the head, face or neck (the camera is in the head).
- It starts and ends with the active, as the third person's (no glow on the cooldown).
- Visual only: no exe change, nothing in a match, nothing sent; no `simulation_changes` row.
- How (content pack `artefact-glow@4`, `scripts/artefact-glow/make_pack.py`):
  - A particle effect is shown by the presenters of its `view` (the cook 0x25A730, 1 when
    absent): 1 the third-person presenters (the other players' view of a player), 0 the
    first-person presenter (the player the camera is in), 2 both. The stock glow has none: only
    the others saw it.
  - `effect_artefact_<kind>` becomes a composite (type 110) of the stock particle effect and a
    first-person one (`view` 0) playing `fx/artifacts/human_<kind>_fp`.
  - `human_<kind>_fp` is the stock particle system exactly (its ten emitters, sizes, rates, point
    lights, colours and haze), with Head, Face and Neck off in every emitter's animated domain.
    The pack maker compares the whole tree with the stock one and refuses any other difference (it
    proves that on a changed rate, an emitter left out and the head left on).
  - The first-person presenter plays it on the carrier's own body model (the same model and
    skeleton the others see, posed with the first-person animations; the head's parts are
    shadow-only there and parts 1 and 2 drawn as foreground, `player::set_head_visibility`
    0x1F37A0).
  - `scripts/artefact-glow/view_cone.py` measures each emitter against the middle of the
    first-person view in two nominal poses (the rifle at the hip and aimed): the strokes and rays
    on the forearms, the haze on the arms, `rays_chest` and the lights come near it when aiming;
    kept, as the owner asked.
  - The end: the effect's time calculator is the artefact's (`artefact_base::effect_calculator`
    0x313640): finished when the artefact leaves its active state (4); both children with it.
- Version 5 of the pack adds Forest Protection's grey leg glow (artefact-skills.md, "Forest
  Protection"): the same files of the three kinds, and effect_forest_protection with its own
  particle system and grey materials.
- Version 6 adds the leg quarters (artefact-skills.md, "Leg quarters"):
  effect_artefact_leg_<kind>_<1..4>, each kind's stock glow on one quarter of the legs (without
  its point light until version 8).
- Version 7: the quarters' emitters at the stock glow's density on their parts (Rate and
  MaxParticles times the kept share of each stock emitter's parts).
- Version 8: the point light's emitter (up_light) back in every quarter, at the same share.
- Version 9: Forest Protection's glow on the forearms and hands, made as a quarter is.
- Version 10: Forest Protection's glow the legs' system of 5..8 moved to the arms; it and the leg quarters composites with a
  first-person twin (view 0) without the point light and the haze, as the kinds' own glows are.
- Version 11: Forest Protection's puffs, strokes and haze out of the arm on every side (their
  animated domain's Scale outward on all three axes), the puffs twice as large; the twin 10's.
- Version 12: Forest Protection's glow a dark-grey smoke around the arms: the stock Onyx glow on
  the arms at full rate with its `up` puffs and `body` strokes moved onto them, no light, the
  smoke drawn with `fx/artifacts/smoke_dark_grey` (a copy of the alpha-blended
  `explosions/dark_smoke`); in the carrier's own view its rays only.
- Version 13: the leg quarters one particle effect of view 2 each, without the point light and the
  haze (what the carrier saw is what everyone sees), no first-person twin; Forest Protection's smoke
  emitters' Rate and MaxParticles x1.5.
- Version 15 (14 is the open #1586's): Forest Protection's first-person twin plays its smoke too,
  beside the rays, at three quarters of the third person's rate (artefact-skills.md).
- History: version 1 (a lighter copy) and version 2 (with `up_light`'s lights at x0.35) showed
  too little in the first person; version 3, the stock glow without the head, was tested by the
  owner and approved (2026-10-25: "this version is good"). Version 4 is the same files.
- Checked: `client-patches/check_artefact_glow_026g.py` (Unicorn, the game's code): the cook,
  the presenters' constructors, the handler, the calculator, and the whole chain a match runs:
  each presenter built by its constructor, given to a player by `player::set_effect_presenter`,
  an activation sent by `game_effect_player` 0x2DE3A0 through the effect's own accept 0x2AE2E0.
- The Sponge (PR #369) has `data/effect` `artefact_spring`: it gets Spring's twin once both are
  merged. The Rattle's composite (`effect_artefact_rattle`, `human_rattle` and its twin) is the
  rattle pack's since rattle@6, made by this pack's maker (`kind_glow`; rattle.md).
- Later (the owner): the glow fades out at the active's end instead of stopping at once (board
  T82; a debug build of the stop path is on the branch `debug/artefact-glow-stop`).

## Several kinds at once (the owner, 2026-10-25: "what happens with colours, do they mix? We
should mix them just as retail does")

- 0.26g: each active artefact plays its own effect, side by side; nothing replaces another and
  there is no cap (`game_effect_player::add` 0x2DE090 appends an item to the player's list).
- The glow's sprites (rays, strokes, sparks) are additive (`blend_mode` 2: source alpha, one;
  0x1CD1D2's switch), so where kinds overlap their colours add (green and blue to cyan, all
  three towards white); the shared `light_idle` sprite is alpha-blended (mode 1), the haze a
  distortion; each kind's point lights add as lights do.
- Retail does the same: 0.27d to 0.31a2 list the same three effect and particle files (by name,
  their archives' listings); 0.46c2 and
  0.69d0 (configs read from their archives) keep one particle effect per kind
  (`effect_artefact_<kind>`: `fx/artifacts/human_<kind>`, no `view`, no combined or synergy
  effect; 0.46 adds Wood shine's own). 0.69's `human_sinergia` particle is no artefact's
  `data/effect`.
- So nothing changes in the third person; the first-person glows overlap the same way (each
  kind its own additive effect).

## Artifact-master (the owner, 2026-11-29: "artefacts lose 10% per activation instead of 20%")

- The booster (`artefact_booster`, item 344) in a pocket: artefact search time -25 % as before
  (built-in 1134, modifier 7: the container's `artefacts_search_time_sec` x max(0, 1 + S),
  0x31C7EF; 6 s -> 4.5 s), and its holder's combat artefacts keep 90 % of their power per
  activation instead of 80 % (power 0.9^uses: 100, 90, 81, 72.9 ... 34.9 % after ten).
- The rate is the copy's holder's now: the world still stores only the use count, so a copy
  passed to or from a player with the booster takes the other rate at once (its passive and its
  next activation). Resonance and Cascade use the source copy's holder's. A copy in no inventory
  wears at 80 %. `srp_validate::world::WearRate` (Standard, Master) is the power's input.
- The mark: built-in modification 1350 (`artefact-master-wear-1.json`, `modifications.tsv`):
  `parameters/srp_artefact_wear_modifier` +1 (srp's own modifier, exe patch 229,
  `srp-modifiers.md`; additive), drop weight 0, a type of its own (44: never rolled; 42 and 43 are
  #2129's), the booster's config carrying the key at 0. Patch 109 (`vostok/artefact_skills.rs`
  `rate`) reads the holder's current kit's value (`SrpModifier::ArtefactWear`): above 0 is the
  Master rate. Every game has the same kits (the static info) and pockets (the simulation), so
  every game wears the copy alike. (Until patch 229 the mark was on player modifier 37,
  `use_artefact`, which no 0.26g code reads; 37 is unused again.)
- The card: "Artifact wear per activation -50%" (property 178, made like 108: a percentage, lower
  is better; `st_srp_artefact_wear` in the twelve languages), icon 28: modifier cell 13's own glyph (the stock "Collection time" hand) with a segmented
  power bar beneath it, in the stock icons' look. The bar represents power retained across uses.
- The quick slot: phase 6 (90 %) of `set_quick_slot_activity` in place of 5 (80 %); the hud
  computes the percent from the count at the phase's rate (`100% → 90%`).
- The worn glow: the nearest by 8-bit intensity of the 23 pooled glows (artefact-glow@17 has
  0.8's tiers only); the 80 % rate picks the same glows as before.
- Until 2026-11-29 the booster gave every artefact's cooldown -20 % instead (the owner,
  2026-11-05): modification 1310 (`artefact-cooldown-bonus-1.json`:
  `parameters/artefact_cooldown_modifier` -0.2, type 41, card property 173 "Artifact recharge
  time"; the active's end 0x313530 starts the cooldown at `cooldown_sec` x 1000 x max(0, 1 + S38)).
  Its row, edit list, the config's key and property stay; `boosters.tsv` no longer gives it, so
  no item has it.

## Restoration: the Pilgrim container (the owner, 2026-12-06: "instead of giving regen it should give artifact restoration"; "1% per 20 seconds?", then on #3327 "let's have it every 15s"; 2026-12-07: "artifact power restored: 0.07%/s", then 0.08 %/s)

- The owner chose worn power coming back over time (like health regeneration) over a shorter
  cooldown. The Pilgrim container (`back/edge_back_6`, level 15) loses its built-in regeneration
  1094 (+30 %; the row stays, the Rations and others keep theirs) and gets built-in 1460:
  `parameters/srp_artefact_restore_modifier` 0.0008 (srp's own modifier, exe patch 229, additive;
  `artefact-restore-1.json`, type 55 of its own, drop weight 0, the container's key at 0;
  `armor.tsv` column `artefact_restore`).
- The rate, one value: 1460's value in `modifications.tsv`, the share of full power a copy gets back
  per second of game time. At 0.0008 (0.08 %/s) a copy climbs from no power to full in 1250 s
  (20 min 50 s). Released first (revision 88) as 0.01 per 15 s (1 % per 15 s, 1500 s to full); the
  owner, 2026-12-07, asked for the card to read per second, "a slight buff too": 0.07 %/s, then
  0.08 %/s. The time to full is 1000 ms / the share, to the nearest ms (`Restoration::per_second`):
  1 250 000 ms exactly at 0.0008, so every level and step below is whole ms with no rounding (0.07
  %/s would have been 1 428 571.43 ms).
- No artefact has a number of uses: each use keeps 80 % of the power (90 % at the Artifact-master's)
  and the quick slot shows kept^uses (times the Pilgrim set's 1.15). So "0.08 %" is of full power
  before that bonus, the same for every kind, and a
  use comes back when that power is made up: the step from `n` spent to `n - 1` takes 1250 s x
  (kept^(n-1) - kept^n), at 80 % 250 s x 0.8^(n-1):

  | spent (power) | step back | full again from there |
  |---|---|---|
  | 1 (80 %) | 250 s | 250 s |
  | 2 (64 %) | 200 s | 450 s |
  | 3 (51.2 %) | 160 s | 610 s |
  | 4 (41 %) | 128 s | 738 s |
  | 5 (32.8 %) | 102 s | 840 s |
  | 10 (10.7 %) | 34 s | 1116 s |

  At the Artifact-master's 90 %: 125, 112.5, 101.25, 91, 82 s ... (one spent full in 125 s, three
  in 339 s, ten in 814 s). Each step is whole in the world; the quick slot climbs between them (below).
- What is stored: nothing new. A copy's level is the time the line takes from no power to its power
  (1 250 000 ms x kept^uses, each step rounded down to the ms, `Restoration::level`); the use from
  `n` to `n - 1` comes back at the instants t of a player's tick time (EDI at `battery.carrier_tick`
  0x2DAAD3, the tick (now - EBP, now]) with t mod P = level(n - 1) mod P, P the longest step (250 s;
  125 s at 90 %). After one comes back the next follows by exactly its step (the instants are built
  so), and every use spent below a ms of the line comes back at once. So a tick split anywhere, a
  prediction rolled back and simulated again, a late join or a replay seek give back the same, and
  the world keeps only the use count. The cost of keeping no time: the first use back after a use
  (or after the copy was active, or the kit without the container) comes 0 to P later, on average
  half, whatever the step; from then on the steps are exact. However much is spent, a copy is full
  within 1250 s plus that first wait.
- What it means in play: one use (80 %) is back within 250 s (125 s on average); two (64 %) within
  450 s; used once a fight, a copy is back to full between most fights. Used on every cooldown (Onyx
  60 s, Lifebone 45 s, Spring 40 s) a copy still wears: near full the restoration makes up one use in
  250 s.
- Whose: the copy's holder's current kit, as the wear rate (`crate::artefact_skills::Restoration`,
  `vostok::artefact_skills::restore`): a living holder whose kit has the modifier; every combat copy
  of its containers in its passive (state 3, its cooldown included) with uses spent, the fifth of a
  kind too, at its holder's wear rate. A copy passed on keeps its count; its new holder's kit decides from then.
  A copy in no inventory, an active one (it keeps the power it fires with) and a dead holder's are
  skipped at that instant (no catching up).
- The Artifact-master: his rate's steps (above), the power 0.9^uses. A copy passed between a holder
  with and one without the booster keeps its count and takes the other's steps. Resonance and
  Cascade read the source copy's count, so a shared copy is restored with its holder's.
- What the player sees: one number (the owner, 2026-12-17: "it should still be one number", "just
  properly displayed one"), sent at each update (every 40 ms, update_ui 0x23B200 calling
  update_local_player_state 0x23B740) as the fifth argument of `set_quick_slot_activity` in
  millionths of full (`vostok::artefact_skills::shown_power`, `consumable_activity::step`):
  - any copy: its power for its holder, kept^uses times the set's bonus, as its effects have it
    (before a Coil's Interference); while active, the power it fires with (the count before the
    press is told, so the "115% -> 104%" switch comes as its cooldown starts);
  - a resting copy of a living holder whose kit restores: the same power when the hook first sees
    it so (after a use, a pause, a count come back), then a steady climb to its power once the next
    use is back, reached at that use's instant (`Restoration::next_use`), and on from there. With
    the set and the Artifact-master: 104% after a use, up to 115% as it comes back; 93% after a
    second, up to 104%, then on to 115%. The bonus scales both ends, so the climb ends where the
    next begins: no jump as a use returns. The climb is the one state where the number is not
    what the copy does at that moment (it works at the lower end until the use is back); pressed
    mid-climb, the number drops to the power it fires with. The climb's time is the wait the world
    gives that use: the first after a use or a pause comes 0 to P later, so it climbs over 0 to P,
    then over each step exactly.
  - History: until 2026-12-12 kept^uses alone, jumping a whole use at a time minutes apart (the
    owner: "ui is updated only like once a minute"). From 2026-12-12 to 2026-12-17 (revisions 94 to
    100) the restoration's line (`Restoration::line`): level(uses - 1) less the ms to that use's
    instant, never below its level. That line is anchored to the clock's instants, not to the use:
    after a use the slot showed a random part of the step back already ("115% -> 109%" for a copy
    at 103.5%, "115% -> 115%" just before an instant), stood at its level up to P - step (148 s at
    5 spent, 80 %), and showed the line's value while active, up to a step above what the copy
    fired with. The owner on revision 100: "artefact opwer display is broken right now". Tried and
    dropped the same day (PR #4161's first version): the power from wear rounded to tenths, plus a
    thin blue bar for the progress to the next use; the owner wanted one number.
  A lower count is drawn at once (the "100% -> 80%" switch only follows a use, `QuickSlots.as`). The movement of a
  restored Spring changes at the holder's next selection of animations, which the restoration asks
  for that tick (+33Eh), as Resonance does. Onyx and Lifebone read their power where they apply it.
- The card: "Artifact power restored: +0.08%/s" (property 190, made like movement speed's 105,
  higher is better, but added (`mod_type` 1, so the lobby prints the text as it is with its
  `postfix`, as the site's modifier pages do): its text "0.08" is 100 times the modifier's 0.0008
  (the percentage), its unit `st_srp_percent_per_second` ("%/s"; "%/с" in Russian, Ukrainian and
  Belarusian, "%/mp" in Hungarian); `st_srp_artefact_restore` in the twelve languages; until
  2026-12-07 a percentage, "Artifact power restored per 15 s +1%"), icon 44 of the modifiers atlas
  (`cells/artefact_restore.png`, in the stock icons' grey look: cell 4's artefact, the ring and core of
  "Artifact container", inside a circular arrow).
- Bots: no bot logic reads artefact power or wear (`servers/match-server/src/v026g/bots`); a bot
  test that took the Pilgrim for a regeneration carrier takes bm_back_8.
- Checked: `check_artefact_skills_026g.py` `check_restore` (Unicorn, the built exe: the modifier
  given by an armour piece made at armor::armor and linked by add_modifiers; the player's tick from
  the site to tick_animations: 64 % back to 80 % at a multiple of 250 s and full 250 s later, 51.2 %
  to 64 % 50 s past one and 80 % 200 s later over uneven ticks, 0.16 % twice as fast, the Master's
  125 s steps), the patches crate's tests (the levels, the exact steps, any split of the ticks, a deep
  count, the clock's wrap). A `next` row in simulation_changes.tsv.

## Texts

The pickup hint uses values from the passive config. The activation hint
reports the actual duration. Each language has its own entries in
`client-patches/localization/*.tsv`.

## Release

- Changes what a match computes: a `next` row in `crates/session/src/v026g/simulation_changes.tsv`,
  the server asks for the release's revision.
- The exe reads `passive/aim_time_mod` and `active/aim_time_mod`: it needs the edit list's
  resources.db patch (the release's exe requires its patches, patch 49).

## Aim time at its limit (the owner's decision, 2026-10-23)

- The aim-time modifiers add up: the getter 0x2D5AE0 (index 49) gives the weapon's `aim_time` x
  max(0, 1 + the sum), floored at 0 by the game itself; scope-in 0x2E1B50 and scope-out 0x2E1BF0
  use it. Sources on real data: Spring -0.05 passive / -0.10 active each (artefact slots 13..18),
  the skill tree up to -0.10 and gloves (modifications 1080..1084) up to -0.10. A weapon's own
  aim-time roll (2070..2074, up to -0.10) is not in this sum: since weapon-rolls-1 (now modifications.tsv) it scales the
  weapon's `aim_time` in the item cook, so it multiplies the result (weapon-rolls.md).
- The sum reaches -100 % only with five or six Springs all active and the other sources; the
  passives alone stop at -0.30 (-0.60 with all others). At 0 the scope is instant for those
  seconds; nothing faults (the timer 0x32FE40 snaps to the end; SSE exceptions masked) and every
  game computes the same.
- The owner: "Leave it" (asked whether to floor it at 25 % or lower Spring's values): no floor.

