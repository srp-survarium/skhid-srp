# Rattle

Chemical Plant's toxic moss offers five Rattles (item 759, type 8), five Onyx
and five Springs in every mode. In v0.21 all six spots draw from one pool.
In v0.11 and v0.26 the Spring pool has three Rattles and the Onyx pool has
two (`chemical-plant-rattle-1.json`). Keeper still has 20 dormant Rattles
in its hidden pool on every map.

Each carried Rattle reduces the distance at which others hear your
footsteps by 15%. This stacks with quiet boots. Activating a fresh Rattle
silences footsteps and shots for ten seconds before duration modifiers.
The cooldown is 40 seconds. The carrier and other players see a faint cool
grey mist during activation. Each activation spends one use. The active
state saves the remaining duration in milliseconds after the common
artefact record.

With Cascade, living teammates within 6 m at activation also get the mist
and the reduction in footstep and shot volume. They keep the effect when
they move away. The carrier's wear determines the reduction. Each player's
own copies count first toward the four-copy limit. The passive reduction
in footstep range stays with the carrier.

The [Coil](coil.md) is the same object with a vtable of its own and the same slots
(`rattle_026g.c` `coil_vtable`, `coil_construct`); its glow is made by this pack's `glow`.

The manifest uses rattle@8 from `scripts/rattle/make_pack.py`. The client
localization tables provide its twelve translations. The linked client
test is `tools/check rattle`. Keeper's registration and delivery test
is `tools/check artefact-keeper`.

## Rattle II

Skill 543 costs one point after spending 17 in Knowledge of the Forest.
It sits in row V, column 1. A passive Rattle lets its holder cross a
[bear trap](bear_traps.md) while crouched, even during cooldown. The game checks
the controller's effective crouch (0x337830, +201h) each tick, just as Take
Cover does. Standing up on the trap can trigger it immediately. Quiet steps
and the passive bypass use the same carried copies and Coil suppression.

An active Rattle protects the holder and everyone receiving that Rattle through
Cascade at any speed. A recipient's own Rattle II only applies to their own
copies. The trap stays armed for the next unprotected player. Wear affects
sound reduction. When activation ends, any passive protection depends on
the player's own Rattle and current stance.

Each armed trap calls the collision sensor at trap +10h from `tick`
(0x304E0D). Patch 109 checks the sensor vtable (0xA045AC) and the holder's
kit (modifier 40 bit 19) at 0x307A02, after a successful contact test.
A protected player's contact follows the same path as a miss, before the
engine adds it to the touching list. The original loop still releases its
loose reference. Other sensors, including damage zones, keep every contact.

The native entry callback (0x304BD0, slot +3Ch) chooses the closest new
entrant. Once it returns, the sensor remembers entrants while it stays
active (0x307E13). Filtering before both steps lets another body trigger
the trap in the same tick and makes expiry work without movement. The check
reads the existing passive (3) and active (4) states and container slots on each contact.
It adds no timer, remembered contacts or world fields.

## Active mist

Pack `rattle@8` reduces the emission rate and particle limits to 65% of
the original, rounding limits up to whole particles. The three emissive
materials and both copies of the point light colour use RGB (0.26, 0.27,
0.28), down from (0.62, 0.57, 0.35). Both views and all 23 worn tiers
derive from that base. The Coil keeps its own colour and density.

## Implementation history

## How (verified in 0.26g, 2026-10-23; VAs of the original exe, image base 0x10000)

The Rattle's code
- PROVEN: 0.26g's `artefact<artefact_rattle_core>` vtable 0xA06124 (36 slots, RTTI locator
  0xA4C044) has 0.20e's stubs: +78h tick_impl 0x15A4B0 `ret 8`; +7Ch, +84h, +88h (passive on,
  passive off, active off) 0x1AF330 `ret`; +80h enable_active 0x75AF0 `ret 4`; +8Ch
  active_effect_ended 0x372420 `mov al,1 / ret`. The object is 360h bytes (artefact_base 340h,
  the drawable at +340h; constructor 0x25FA10, the cook's size `mov eax,360h` at 0x25E7C9).
- PROVEN, the active's timing: artefact_base::action 0x313300 (patch 502's press)
  calls +80h with the time, writes +2A0h = the time, state 4. artefact_base::tick 0x313200 in
  state 4 calls +78h (dt, time), then +8Ch; true -> decrement_amount 0x313530: +88h, the
  cooldown +28Ch = floor(M38(+274h, `cooldown_sec` in ms)), state 3. With the stubs the active
  ends at its first tick and the cooldown starts at once.
- PROVEN, Spring's pattern (vtable 0xA05F44): enable_active 0x3118D0 sets +394h =
  floor(M39(+390h, the duration in ms)) (M39 artefact_duration, 0x2D5AE0 on the holder's
  modifiers), tick_impl 0x311890 takes dt off it, active_effect_ended 0x311990 is +394h == 0,
  serialize 0x3119A0 / deserialize 0x3119E0 add that u32 in state 4 after artefact_base's
  (0x313670 / 0x313760: state, cooldown, +2A0h), slot +48h 0x311A60 puts ceil(+394h / 1000)
  into the hud's timer field (+2) after artefact_base's 0x313880.
- PROVEN: only the constructor and the destructor (0x25FA34, 0x25FA6B) name 0xA06124, only the
  vtable names 0xA4C044: a Rattle with a vtable of its own (Rattle's RTTI locator, as the
  Sponge's) is taken by no code for anything else.

Steps and movement noise (others hear a 3D point sound, oneself in first person a hud sound)
- PROVEN: `player_equipment_sound_effect::on_player_sound_event` 0x2A6470 (thiscall, an
  animation sound event, `ret 4`; this+3Ch the player) dispatches five events: 0 and 1 the feet
  (on_foot_step 0x2A6520 -> step_manager::on_step 0x248AD0), 2, 3, 4 the rustles 0x2A6580,
  0x2A6630, 0x2A66C0. A jump's steps are the feet events with the jump material (movement 4,
  crouch_steps.md). The rustles 0x2A6580 and 0x2A6630 play only for the viewer's own player
  (`is_first_view` 0x1F3BD0 true): others never hear those two in 0.26g.
- PROVEN, landing: `player::on_landing` 0x1F3B30 (the controller's landing callback) calls
  0x23FBE0 at 0x1F3BB6 (cl not first view, edx the time, xmm0 the speed, four stack args,
  `ret 10h`): a step through on_step with the run or jump material when the speed is over its
  threshold and 50 ms went by.
- PROVEN: on_step and the rustles play through 0x657C0 (ecx the sound scene; the sound,
  &position, the hud flag; `ret 0Ch`): hud flag 0 (another player, or oneself not in first
  person) -> `sound_scene::new_point_sound_instance_proxy` 0x64F80 at 0x65874, else the hud
  proxy 0x65100. 0x64F80 has two callers: 0x65874 and emit_point_sound 0x65670 (at 0x656AB).

Shots
- PROVEN: a weapon's sounds are `weapon_sound_effect`s in the weapon core's sound handler
  states (the config's `states.<state>.sounds.first_view` / `third_view`); the shot is the fire
  state's (`states.fire.sounds`). The three fire handlers (initialize 0x251760, 0x2529D0,
  0x2533C0; vtables 0xA04EE4 weapon_core_fire_state, 0xA05150 double barrel, 0xA05248 pistol)
  hold theirs at +168h, +170h, +170h. on_sound_event 0x297C50 queues play_sound_callback
  0x297E20 (0x2981A0 schedules it; thiscall, the effect), which plays a hud proxy for the
  weapon's user in first person and else `emit_point_sound` 0x65670 at 0x297F79 (eax the scene,
  ecx the sound, two stack args, `ret 8`), the effect at [esp+2Ch] there. effect+30h is the
  weapon core, its +8 the user (set_user 0x2E2990; +594h the user's game object, user+110h).
- Reloads, switches (show, hide), chambering and the grenade's states are other handler states;
  bullets' flight and impacts are bullet_manager::play_sound 0x3222F0: not touched.

Where the volume is scaled per emitting player
- PROVEN: 0.26g's sound API has no volume per instance: a voice plays at clamp(amplitude x the
  options' volume) (notify_listener2 0x5C280, 0x5C710..0x5C743 -> 0x633F0), the amplitude the
  propagator's distance attenuation, written at 0x5CA37 (`movss [esi+4Ch],xmm0` in
  calculate_hdr_audio_frame 0x5C7A0; esi the propagator, +8 its proxy as 0.21d's
  new_sound_propagator). The same propagator's HDR loudness (dB) is [esi+40h], written at
  0x5C8BA. Both on the sound thread.
- PROVEN: a proxy's `m_ext_params` (atomic_half3, +38h) is zeroed by the proxy constructor
  0x5A6B0 (+38h, +3Ah, +3Ch); the sound code reads it once, emit_sound_propagators_impl
  0x5D0BB, and uses x alone (+38h, a start delay that sound_game_effect_presenter sets). LIKELY
  unread: y (+3Ah). Every atomic read of the sound code was found (cmpxchg8b at 0x5715A,
  0x571AD, 0x574DE, 0x57571, 0x57601, 0x57691, 0x5C1FE, 0x5C295, 0x5D0BB) and none takes y; a
  plain read cannot be excluded statically.
- Since patch 540 the sound thread's part below is a line of `listening` (sound-engine.md): the gain
  is set times what the quiet leaves, and the HDR loudness is not reckoned at all.
- So: the game thread marks the point proxy it makes for a carrier's step, rustle, landing or
  shot with a quiet q (u16 at +3Ah: gain 1 - q/65535, 0 the stock) before it plays; the sound
  thread multiplies the amplitude by the gain (0x5CA37) and adds 20 log10(gain) to the HDR
  loudness (0x5C8BA), so a quiet sound neither plays loud nor ducks the others. Gain 0 gives
  amplitude 0: no voice (0x5CA87). The carrier is known where the proxy is made:
  on_player_sound_event's this+3Ch and on_landing's edi around 0x657C0's point proxy (0x65874),
  the effect's weapon user at 0x297F79.

Who owns how many
- PROVEN: player+10Ch is the inventory (process_quick_slots 0x2D8D6E); its artefact slots are
  +10Ch + 4 x 13..18 (patch 54); a Rattle there is owned in state 3 (passive) or 4 (active);
  the holder's death makes it 5 (artefact_base::tick).
- PROVEN: at most 6 artefact slots: setup_from_profile sets the count (+16Ch, 0x2FD29F) to
  min(M14 artefact_slots, 13h - the first artefact slot). No 0.26g retail armour gives any
  (artefact_slots_modifier 0 in all 110 armour configs); the upgrades modifications[72] and [73]
  give +1 and +2 (defects[10] -1). LIKELY: four Rattles need such upgrades on two pieces.

The item
- PROVEN (data): 0.26g's Onyx and Spring have render meshes only (no collision files in
  `artefact_onyx.model`, `artefact_spring.model`); an artefact is taken through its anomaly's
  container (artefact_container_core::can_use 0x31C6B0), never by its model, and none is
  dropped at a death. 0.20e's artefact_pogremushka.model (no collision files) is enough.
- PROVEN: 0.20e's `artefact_rattle.options`: weight 0.2, data/type 8, data/duration 10 (0.26g's
  artefacts have it in data/active), cooldown_sec 0, four unread steps_sound_volume keys,
  effect `artefact_rattle` (0.20e's: Lifebone's particle human_zhivokost), icon 19 (0.20e's
  Onyx's too). 0.26g has no effect_artefact_rattle: ours names Lifebone's `artefact_lifebone`
  (the same particle, 0.26g's effect type 114).
- PROVEN: 0.26g has `st_rattle_pickup_hint` ("... by 50%") and `st_rattle_activation_hint` in
  all six languages, no name or description key. localization_add cannot change a text that
  exists (the porter refuses): those two by config_set on each localization file.
- The lobby icon: cell [21,1] of the consumables atlas (lobby_menu.swf 3276
  `LobbyMenu_AmmoIcons`), used by no 0.26g item; the hud's quick slots have it too (hud.swf 876
  `hudItems` cell 3: QuickSlots.hudIcons maps lobby id 20 there, its gray copy too). LIKELY the
  Rattle's own picture: orange cracked pods on grey twigs, the part of `arttfacts02` (the
  pogremushka's texture) Lifebone's blue flower does not use; the other free cell, [18,1], is a
  crystal coil. Seen (2026-10-23) in the atlas of the built patch's lobby_menu.swf (ffdec
  export of character 3276, the cell at (0, 1820) 171x83): orange pods on dark twigs, beside
  the Sponge's [22,1]; not yet seen in a running lobby.
- No combat-log icon: the Rattle deals no damage (0.26g's artefacts have no
  `combat_log_icon`).

The server's bots
- PROVEN: the match server keeps no inventory. A bot hears what a human's keys make
  (`bots/sense.rs`: a shot, sprint, jump, reload, switch, use, each within its range; walking
  is not heard) and the server never learns who took which artefact or when one is active.
  How it would learn of Rattles is an owner decision (not built).

Patch number
- Exe patch 59 with the Sponge (both artefacts ship together, `feat/sponge-rattle`): 56 is
  #318's, 57 the parked minimap work's, 58 #342's (on main), 60 #347's. The code is on the
  arena (`rattle.code`, `rattle.state`), not at a fixed `.srpx` offset.

## The first test in the game (the owner, 2026-10-24): "it doesn't dampen shots nor movements"

- The test: two local games on one machine (CamoBob, CamoAlice; both at s_general_volume 100,
  both playing to the same speakers), the owner the carrier: pickup and activation messages
  shown, no quieter steps or shots, passive or active.
- Why (PROVEN in the code, and run in Unicorn from the event to the voice): only the others'
  games quiet a carrier. His own game plays his steps and shots as hud sounds in first person
  (0x657C0's flag, play_sound_callback's first-person branch), then never marked; so the carrier's own
  game played them at full beside the other game's quieted ones, and that is all that could be
  heard. In the other game the same steps and shots take the hooked path: every footstep and
  landing sound is on_step's (its only callers: on_foot_step and landing_step), every weapon sound
  of another player is play_sound_callback's point proxy at 0x297F79; the proxy played is the one
  marked, the sound thread's propagator holds it (+8, its constructor 0x5CB00), and the voice's
  volume is the amplitude x the gain.
- `check_rattle_026g.py` now drives that path from the carrier's foot event, landing and fire
  state's sound through the game's own code to the voice's volume a listener's frame gives (0.2 at
  8 m; with the factors of then, 0.14 with a passive Rattle; none with an active one; a shot 0.05
  with two active), the
  carrier's own first-person step, landing and shot (hud proxies, the same volumes since the
  decision below), and another player's own step and shot (not quieted).
- To hear it: the carrier's game muted (pavucontrol: its Wine stream muted, or s_general_volume 0
  in its user.cfg before starting it), the listener's game playing; the listener stands still
  within about 10 m and watches the carrier walk, run, jump and shoot, with the Rattle in an
  artefact slot (steps 50 %), then active (steps and shots silent, 10 s), then after it (50 %).
  The listener's window is then unfocused: LIKELY it keeps its sound (game::on_application_deactivate
  0x1EDDA0 calls one engine world, +5358h, not the sound world's holder +5350h); if it is silent,
  a second person drives one of the two games. Since the decision below the carrier's own game
  quiets him too.
- Decided (the owner, 2026-10-24): the carrier hears himself by the same factors (the rule
  above); his own game now marks the hud proxies of his steps (0x65803) and shots (0x297F5E) as
  the point proxies (`check_rattle_026g.py`'s own-game cases).

## The second test (the owner, 2026-10-25): "it doesn't dampen sounds to 100% when active. It is more like 20%"

- The build: `feat/sponge-rattle` 00acc0d1 (pack rattle@3): carried steps x0.7, active steps x0
  and shots x0.5 per Rattle, for others and the carrier alike.
- Why about 20 % (PROVEN in the code, run in Unicorn to XAudio2's SetVolume): the factors reach
  the speakers exactly. A voice's volume is the propagator's amplitude x its description's
  volume (notify_listener2 0x5C710..0x5C743, 0x633F0), given to IXAudio2SourceVoice::SetVolume
  (vt+30h) when the voice starts (0x5DB30) and when it changes (0x63486); the HDR window
  (sound scene +300h) is computed in calculate_hdr_audio_frame and read nowhere else in the
  sound code (0x50000..0x68000), so nothing normalises a quieter sound back up. Composite sounds (a weapon's fire, type 257: distance
  layers, 0x63D60) emit every layer's propagator for the same proxy (the single sound's emit
  0x64280 hands the proxy to 0x5CB00), and a layer's master (+14h, 0x5C1C0) is of that proxy too:
  the mark covers them all. So what was heard was the factors themselves: a shot at x0.5 is
  -6 dB, a carried step at x0.7 -3 dB, both heard as "a bit quieter"; the active's silent steps
  are lost under the shots, and the bullets' impacts and flight, reloads and switches are not the
  Rattle's.
- 0.20e's real Rattle (`artefact_rattle.options` of 0.20e's resources.db): steps only,
  `passive/steps_sound_volume_3rd_person` 0.5, `active/steps_sound_volume_3rd_person` 0,
  `passive/steps_sound_volume_1st_person` 0.65, `active/steps_sound_volume_1st_person` 0.4; no
  shot key; its code empty stubs (0.20e's PDB), so 0.20e itself quieted nothing. 0.27d .. 0.46c2
  say the same in their hints: "Hushes the sound of steps by 50%", active "Your footsteps cannot
  be heard by your enemy".
- Fixed (pack rattle@4, no exe change): carried steps 0.5 (0.20e's), active steps 0 (0.20e's) and
  active shots 0 (the owner's 100 %), for others and the carrier alike (2026-10-24's rule; 0.20e's
  own 0.65 / 0.4 not used). `check_rattle_026g.py` asserts the volume XAudio2 gets: audible gain
  1, 0.5 and 0 for a step with no Rattle, carried and active, 0.25 for a landing with two
  carried, 1, 1 and 0 for a shot with no Rattle, carried and active, in another's game and in
  his own; another player's own sounds 1.
- Still the Rattle's to leave alone (the owner's rule above): reloads, weapon switches, melee,
  grenades, the bullets' flight and impacts, damage and stamina sounds.

## The glow: grey (the owner, 2026-10-25)

- The rule: the active Rattle glows grey, not Lifebone's green; Lifebone stays green.
- The glow is the effect `data/effect` names (`gameplay/effects/effect_<name>.options`): a
  third-person particle on the carrier's body with a point light, started by `enable_active`
  0x313350 through `game_effect_player::add` 0x2DE090. Until @3 the Rattle named
  `artefact_lifebone` (0.26g has no `effect_artefact_rattle`; 0.20e's was Lifebone's particle).
- PROVEN (data): `human_zhivokost`'s green is its materials' `constant_emissive`
  (`fx/artifacts/up_green`, `stroke_scroll_green`, `rays_green`: 8 of its 10 emitters; 0.26g's
  plain `up`, `stroke_scroll`, `rays` give the same textures an orange one) and its light's
  `LightColor` (0.10, 0.77, 0); every emitter's ColorLife is white, `up_light`'s material
  (`fx/anomaly/light_idle`) and `distortion`'s draw no colour.
- Pack `rattle@3` (and @4): `effect_artefact_rattle.options` (Lifebone's effect, particle
  `fx/artifacts/human_rattle`), `particles/fx/artifacts/human_rattle.particle` (human_zhivokost
  with the grey materials and its light 0.5 grey, alpha kept) and
  `material_instances/fx/artifacts/{up,stroke_scroll,rays}_grey.material` (the green ones with
  `constant_emissive` 0.5 grey: about the green's brightness, light-to-mid, not white).
- Not seen in a game yet.


## The mist: greyish yellow, and the carrier's own (the owner, 2026-12-13)

- The report (the revision 97 test build): "rattle artifact doesn't have color mist when
  activated around player like onyx, spring, larkspur"; then "it should be there of greish-yellow
  color".
- How a kind gets its mist (PROVEN in the code; artefacts.md, "The stock glow" and "Your own
  glow"): `artefact_base::action` 0x313300 calls 0x313350 after the kind's enable_active (+80h):
  the effect resource the artefact's constructor took from its config's `data/effect` (+290h,
  written at 0x313027 / 0x313033) is emitted (0x329050) and given to the holder's effect player
  (`game_effect_player::add` 0x2DE090, the player's +358h) with the artefact's own calculator
  (+268h, vtable 0xA15A68: 0x313640 answers "ended" once the state is not 4). No kind is asked
  on that path but by patch 109's resource choice for a worn copy (0x313359). Who sees it is the
  effect's `view` (the particle effect cook 0x25A86F, 1 when absent): 1 the third-person
  presenters, 0 the first-person one. Since artefact-glow@4 `effect_artefact_onyx`, `_spring`
  and `_lifebone` are composites (type 110) of the stock particle effect and a first-person twin
  (`view` 0, `human_<kind>_fp`): the carrier sees his own.
- Why the Rattle had none (PROVEN, data): rattle@5's `effect_artefact_rattle` was one particle
  effect (type 114, `human_rattle`, no `view`), made by this pack before the other three got
  their twins and never given one (artefacts.md said so: "needs its own composite"). Its slots
  and the exe were not at fault: `check_rattle_026g.py` runs the press through the game's own
  action with rattle@5 and the effect is played on the holder and ended with the active. So the
  others saw a grey glow and the carrier, who is the one testing it, nothing.
- No donor has it: 0.20e's `effect_artefact_rattle` played Lifebone's green `human_zhivokost`,
  and 0.27d to 0.69d0 have effects for the three kinds only (artefacts.md).
- Fixed (pack rattle@6, no exe change for the mist): `scripts/artefact-glow/make_pack.py`'s
  `kind_glow`, which makes each kind's glow of its stock particle effect, makes the Rattle's of
  0.26g's Lifebone effect playing `human_rattle`: the composite with the twin `human_rattle_fp`
  (Head, Face and Neck off), and the worn tiers `effect_artefact_rattle_wear_<tier>` (below).
  The shape, density and timing are Lifebone's (the stock glow, value for value); only the
  colour differs.
- The colour: (0.62, 0.57, 0.35), the materials' `constant_emissive` (`up_rattle`,
  `stroke_scroll_rattle`, `rays_rattle`) and the point light: a muted yellow leaning to grey, of
  about the green's brightness (luminance 0.57). It was a 0.5 grey from @3 (2026-10-25).
- Draw side only: nothing a match computes reads an effect (drugs_zones_artefacts.md).
- Not seen in a game yet (2026-12-14). Checked: `check_rattle_026g.py` (the press plays and ends
  the effect through the game's own code; the pack's effect read by the game's cook is the two
  views); a headless replay of the owner's Rattle match with this build loads the pack and its 105
  glow effects arrive, but the replay stayed in its free camera, so no picture of an activation.

## Wear (the owner, 2026-12-13: "also rattle doesn't decay"; it should, "like other artis")

- The rule is the other kinds' (artefacts.md, "Wear from activation", "Artifact-master",
  "Restoration"): each activation spends a use of that copy, each use keeps 80 % of its power
  (90 % with the Artifact-master), the quick slot shows the power, an anomaly's spawn makes a
  copy fresh, the Pilgrim container gives uses back to a resting copy, and a worn copy's
  activation glow is the tier of its power.
- What the power scales: what the Rattle takes off a sound. A factor f (0.5 carried steps, 0
  active steps and shots) becomes 1 - (1 - f) x power: a carried copy after one use lets 60 % of
  a step through, and its second activation (80 %) leaves steps and shots at 20 %. While active
  a copy keeps the power it fired with; its passive is the next tier's at once.
- Why it did not wear (PROVEN in the code): patch 109 told a copy's kind by its vtable's
  enable_active (`artefact_skills::kind_of`: Spring's 0x3118D0, Lifebone's 0x312250, Onyx's
  0x3128C0), a second kind test beside `vostok::artefact::kind` with no arm for the Rattle, whose
  enable_active is the arena's. So `wear_use` spent nothing, the quick slot showed no
  power, the restoration skipped it and no worn glow was chosen.
- Fixed: the kind is `vostok::artefact::kind`'s alone (the tree's three kinds are read from it,
  `Kind::of`); `artefact_skills::wears` says which kinds wear (all but the Sponge, whose key is
  its own: thrown once), for the use, the quick slot and the restoration; `forest_glow` keeps the
  Rattle's 23 tiers beside the others'. The current `artefact.rattle_gains` entry in patch 109
  computes both volume factors from the emitter's own and shared active copies.
- The world: nothing new. A use count is in artefact_base's record for every kind (the state
  byte's bits 3..7, or FF and a u16), which srp-validate's parser already reads for a Rattle; a
  Rattle's was always 0 until now. Older games never count a Rattle's uses, so a match of mixed
  builds would differ: the `next` row of `simulation_changes.tsv`.

## Carried: heard less far, not quieter (the owner, 2026-12-14)

- The ask: "Step volume -50% as passive is a bit too big, it should be 25", then "even then maybe
  it should give -15% not sound but length", "it will be good when stacked and will be obvious from
  formulas". So a carried Rattle no longer lowers its carrier's step volume (0.5 from @4 to @6): his
  steps are heard 15 % less far, as the boots' quiet steps make them (footsteps.md, "Quiet steps").
- Since rattle@7 the boots and Rattle use the same modifier. In `artefact_rattle.options`,
  `data/passive/srp_quiet_steps_modifier` is 0.15. The
  server's game data has it as `survarium::v026g::artefacts::Effects::Rattle { quiet_steps, .. }`,
  which the wiki's artefact card shows as "Step distance -15%" and its formulas page adds to the
  boots' quiet steps. The game's texts write it from the data (`{data/passive/srp_quiet_steps_modifier
  %}`).
- One mechanism, exe patch 259's: its step hook plays a walker's step 1 / (1 - q) times as far from
  each listener, and q is now his kit's quiet steps plus his Rattles'
  (`Player::rattle_quiet_steps`, vostok/artefact_skills.rs). Patch 59's constructor keeps each
  copy's value in the Rattle's object (+368h, where the carried volume factor was; fields_026g.tsv
  `skhid::rattle passive_quiet`); its `gains` now marks a sound for active copies alone.
- Per copy: each of the carrier's first 4 Rattles in container order (passive or active, the
  artefacts' count, artefacts.md "At most 4 copies of a kind count") that is in its passive adds
  its 0.15 times its power (a worn copy's share, artefacts.md "Wear from activation"): one fresh
  copy 15 %, four 60 %; a fifth or sixth adds nothing. An active copy adds none: its active silences
  the steps (patch 59, every active copy as before).
- The sum: patch 259's `Reach::of` plays the step farther only for 0 < q < 1, and as the stock at a
  sum of 1 or more. Four fresh Rattles (0.6) and the top boots' roll (0.15) are 0.75; a sum of 1
  needs a whole armour set's quiet steps line of 0.25 or more on top, which no set has.
- Unchanged: the active (steps and shots silent 10 s, cooldown 40 s, every active copy's factor
  multiplied), the carrier's own steps in first person (hud sounds: patch 259 leaves them, so he no
  longer hears his own steps quieter while carrying one), the rustles (not on_step), what a match
  computes (a sound; no `simulation_changes.tsv` row). The match server's bots hear a carrier's
  steps by his kit's quiet steps alone: the server does not know who carries a Rattle (above, "The
  server's bots").
