# How the 0.26g client decides that a body sprints

Read in the executable (virtual addresses, image base 0x10000; names in `tools/re-kit/v026g`). PROVEN where an address
is given, unless said otherwise. Counted against a replayed match (`docs/notes/exactness_rig.md`: every body's
controller before and after every step) laid on the recording's inputs.

## The rule

A body sprints exactly while the **stand sprint state** of the held item's animation selector is the current state.
Its `initialize` 0x336A10 writes 1 to the character controller's sprint flag (+204h) and `finalize` 0x336A50 writes 0;
nothing else in the game's logic writes that byte. The selector's states and transitions are built in 0x2FAB70 and
ticked by the state machine 0x38CA20: each tick the current state's transitions are tested in the order they were
added, the first true one is taken, one a tick (the weapon's `update_logic` 0x2E0BA0 can tick the selector a second
time in a frame, so a sprint can start in the frame a reload ends).

## Starting

From the run, on-site, jump and both crouch states, after the death and crouch transitions, `sprint_predicate`
0x2FBC90, in this order:

1. the input's actions (player+330h) have SPRINT (0x200) and FORWARD (0x1) and none of BACK (0x2), FIRE (0x20),
   CROUCH (0x100); the side keys are allowed;
2. `base_player::can_sprint` 0x2DBF40: no broken leg (the damage model's +388h), the low-stamina flag (player+738h)
   clear, not overburdened (0x329C60), the held item's `can_sprint` (vtable +60h; a battery's always refuses), a
   skill test (0x2D5CD0) false, no stagger (player+300h within 1e-5 of zero, 0x927DF8), room to stand (the
   controller's +202h);
3. the held item's `can_sprint` again. A weapon's (0x2E3A10) needs its config's flag, the aim transition at exactly
   0, no wish to aim (0x2FC2A0) and the weapon idle (or in melee with an animation pending).

## Ending

The sprint state's exits, in order (none while the weapon is in melee, `is_ready_for_transition` 0x336A90): death;
crouch (the key, no room to stand, or both legs broken); **the jump, at the press** (the flag is already 0 while the
body is still on the ground preparing); then run or on-site when `sprint_predicate` fails or AIM is held.

So aiming both refuses and ends a sprint. There is no timer and no cooldown in the selector's tests (after a stop, a
landing or a turn): each reads the keys and the present state. The only times are inside the gates: the stamina
flag's hysteresis, the stagger, the aim transition, the weapon states' lengths, the jump state's length.

## Stamina

`player_stamina::tick` 0x329790 drains the bar only while the held item's `is_sprinting` (0x2E30A0) is true, that is
while the body is in the sprint state: a refused sprint costs nothing. The drain is `sprint_spending_speed` (5 a
second) times (1 + 1.5 x the weight's share between `min_carried_weight` 20 and `max_carried_weight` 30) and a
skill's factor. The low flag sets when the bar reaches 0 and clears above 20; regeneration (10 a second) starts
1,000 ms after the last spending (0x3297C6), at once from an empty bar. A full bar of 100 lasts 8 to 20 s.

## Speed

`base_player::max_speed` 0x2DC010 caps the walk vector's length per step at the larger of `desired` x max(0, 1 + the
movement-speed modifiers) and `minimal`: (5.0, 1.25) while the item's `is_sprinting` is true, (3.5, 0.875) else (the
four values are `player_params`' `desired` / `minimal` `walk_fwd` / `sprint_fwd`, loaded by 0x2F0B00).

### When a state takes its speed

- The body moves by its clips' root motion (`walk_blend.md`), and a movement clip's play rate is
  `base_player::movement_speed` 0x2DBB50: the state's `desired` / `default` ratio (0x2F0980) x max(0, 1 + the
  movement-speed modifiers), no lower than its `minimal` ratio, then srp's hooks at the function's end (the medical
  tree's Adrenalin, Oxygen Rush). Its four callers are the states' builders: the stand run 0x335F5E, the sprint
  0x336606 (from `selected_animations` 0x3364F0), the crouch walk 0x337D5E and the sprint landing 0x343CF2. They run
  only inside `select_animations` 0x2D9690, which `tick_animations` 0x2D8EE0 calls only while the player's +33Eh is
  set (0x2D8EF1, 0x2D9005).
- Everything in the exe that sets +33Eh (every `mov byte [reg+33Eh], 1` and store of a result there): a changed key
  word (`set_input` 0x2D899D), a death (`player::on_player_death` 0x1F2919, `base_player::on_player_death`
  0x2D77F5), a broken limb's affect (`on_broken_limb_affect` 0x2D763C), the carried weight's change (0x2DAABA, after
  `update_weight_modifiers`), the stamina's tick and the stagger's change by their results (0x2D8FC2, 0x2D8FE5), a
  body part's speed term (`update_movement_speed_modifier` 0x32AA85), the weapon's tick (0x2E0A59 at the aim
  transition's arrival, 0x2E0B6E), 0x330990 (not named; a hit's animation by `walk_blend.md`) and the animation
  player's own tick (0x2D8F89). No artefact's: a Spring links and unlinks its nodes of the movement list (0x311AD0,
  0x311BC0, 0x311D10, 0x311DA0) at its pickup, its activation and its active's end (`artefact_base::tick` 0x313200 ->
  `end_active` 0x313530), and none of them asks for a selection.
- So a state held with the same keys kept the play rate of its last selection, while `max_speed` read the modifiers
  at every step: the clip's rate and the step's cap could disagree, either way, until the next selection (a key, a
  jump, a hit, a weight change). With the live game data (`desired` 5.3 and 3.71, +6 % since revision 76) the
  sprint's own speed is 5.2562 x F under a cap of 5.3 x F (`walk_blend.md`); the forward walk is at its cap; the
  other states are under it.
- Since the revision after 86 a running state follows its speed. Each selection keeps the speed it was made with
  (`movement.selected` 0x2D96A6, after `tick_active_object` has switched the weapon and its node): patch 109 asks
  `movement_speed` itself for the sprint state, the one state that takes no direction, posture or aim (0x2F0980's
  mode 3). At each completed tick of each player, before `tick_animations` (`battery.carrier_tick` 0x2DAAD3, after
  the tick's other hooks), it asks again and sets +33Eh when the answer is no longer the kept one. That one value
  carries every cause that scales all states alike: the movement list with each node in it (the kit, the weapon,
  the weight, a battery, the legs, the stagger, a Spring's passive and active, the shared Springs, Artifact Hunt's
  carrier) and the hooks at the function's end. What scales one state only (the state's own ratio, patch 228's
  rolls, modifier 20 when aiming) is the kit's for a whole life. A change the game selects for itself is in that
  selection's kept speed, so it costs no second selection: an extra one would nest a second 0.3 s ramp of the clip's
  rate (`walk_blend.md`) and change how a hit's slow comes and goes. The kept speed is in the player snapshot
  (`MovementSpeedSample`, where the shared Springs' sum was: `snapshot_rules.md`), so a re-simulated tick, a late
  joiner, a resync and a replay's seek compare with the same value as the game that went on.
- srp's two factors at the function's end (Adrenalin below 30 % health, Oxygen Rush) were not in `max_speed` until the
  revision after 87: the cap was the movement list's alone. So they sped the states under the cap by their whole
  factor, the sprint by the 0.83 % between its speed and its cap, and the forward run (at its cap) not at all. Both
  already asked for a selection at their start and end (patch 94 at a pool's heal and wound, patch 180 at the boost's
  start and end), so neither stayed on in a held sprint; the factor was eaten by the cap. Now patches 94 and 180
  multiply `max_speed`'s desired and minimal speeds by the same factor (`movement.cap` 0x2DC068, where its walk and
  sprint picks join): the cap is k x max(desired x F, minimal), as the clip's rate is k x max(ratio x F, minimal
  ratio), and the body runs the whole factor faster in every state. Every other cause of a state's speed is in the
  movement list, which `max_speed` reads at every step and the selection above follows.
- Measured 2026-12-06 in the game, headless, on a scripted replay (one player on level_01, map 61, a kit of an AK-74U
  and an oxygen tank, F = 1.05; a diagnostic build logging the feet each tick; the median ground speed of each run, in
  m/s; a Spring's active stood in for by +0.1 on the kit's modifier 4 with no selection, as its nodes link; Oxygen
  Rush started by its tank word with the selection its start asks for; Adrenalin rank 3 by the body's pool held at
  25 % with the selection its heal and wound hooks ask for):

  | | revision 87 | the selection fix | with the cap |
  |---|---|---|---|
  | sprint, forward run | 5.519, 3.895 | the same | the same |
  | Spring begins in a held sprint | stays 5.519 | 6.045 | 6.045 |
  | a sprint begun with it / its forward run | 6.045 / 4.266 | the same | the same |
  | Spring ends in a held sprint | 5.565 (the cap) | 5.519 | 5.519 |
  | Oxygen Rush begins in a held sprint | 5.565 | 5.565 | 6.071 |
  | a sprint begun with it / its forward run | 5.565 / 3.896 | the same | 6.071 / 4.285 |
  | it ends in a held sprint | 5.519 | 5.519 | 5.519 |
  | Adrenalin, the same four | 5.565, 5.565 / 3.895, 5.519 | the same | 6.347, 6.347 / 4.480, 5.519 |
- Counted 2026-12-06 in the game, headless, on a replay of a recorded 11-player match (330 s; the exe of `main`
  and the fixed one on the same file, each logging every player's place, keys and modifiers a tick): after a
  Spring's active ended in a sprint held with the same keys the body ran at 5.300 x F, the cap, until the next key
  (1.55 s in the clearest case), and with the fix at 5.256 x F once the rate's 0.3 s ramp was over; walking forward
  the speed fell with the cap at once in both. On the same recording without its key frames the fix asked for 12
  selections of its own, every one a Spring linking or unlinking its nodes with no key (6 gifts at the match's
  begin, 6 actives ending), and for none where the game had selected itself (107 changes) or for a dead body; the
  two exes' positions are the same in every tick before the first of those 12. A sprint at 23 % health with
  Adrenalin ran at 5.300 x F in both (the cap, above). Not counted: a state under the cap through such a change (none
  in the recording's 330 s).

## Counted

One replayed match, 16 bodies, 220,994 steps:

- the sprint flag of the step ending at time t follows the input stamped **t** (99.5 % of the steps), where the walk
  vector follows the input stamped t - 50 ms (`exactness_rig.md`): the flag is one input ahead of the speed;
- the recorded inputs never carry SPRINT without FORWARD or with BACK, FIRE or CROUCH: the client clears the bit before
  it sends (where is not read), so those key rules cannot be counted from a recording;
- SPRINT was held on 38,410 steps and the flag was set on 37,395 of them; never set with SPRINT up. The 1,015 steps
  held and not sprinting, by the first cause in the code's order: the jump state 209 (preparing 119, in the air 79,
  landing 11), a reload's window 380, low stamina 213 (one body, the heaviest: 11.3 s of sprint, about 3 s of walk),
  aiming or lowering the aim 129, crouch or no room 32, stagger 6, the press itself 3, a grenade 1, **not explained
  42** (9 episodes; by the match's own worlds: 5 steps with both legs broken, 12 with the weapon not idle or the aim
  not down, 25 where the saved game has the sprint flag set and the replay had not). The reload, aim and grenade
  windows are assumed lengths (the longest stock times; a recording does not hold the weapon's state): upper bounds.

## After the sprint: the first shot waits for the sprint clip

A sprint ends at the FIRE press itself (`sprint_predicate` above), but the gun fires only once the body's sprint clip has
ended for it:

- `fire_pred` 0x2E3CB0 (and the grenade's `throw_grenade_pred` 0x2E4090, the hide 0x2E3B80) needs the weapon's
  `m_sprint_animation_to_wait_for` (+5ECh) at 6, none. The sprint state's `selected_animations` 0x3364F0 sets it at
  every selection to the sprint clip's index (0 forward, 2 right, 4 left: `sprint_hud` / `sprint` of the
  `user_animations`, the body's 18-frame `3rd_view/sprint/sprint*` clips, rifles' and pistols' alike), and the sprint
  landing 0x343CCA does the same (`set_sprint_animation_to_wait_for` 0x2E0D00).
- It goes back to 6 only in `on_sprint_animation_ended` 0x2E25C0: an event on the animation player's channel named
  "\x03" for that very clip. That channel is fed the lexemes' end events (type 2, `time_event_animation_lexeme_ended`,
  0x3A1882..0x3A19AA): the sprint clip leaving the mixing tree once the next state's gait lexeme has faded it out, over
  the stand and crouch states' linear interpolator, 0.3 s (0x921804).
- So the time from the press to the first shot is the sprint clip's fade-out: at most 300 ms, the same for every gun
  (no weapon value takes part). Counted on 45 saved worlds of recorded local and live matches 0 to 350 ms after a
  sprint key went up (`m_sprint_animation_to_wait_for` read by srp-validate, the time from the recordings' accepted
  inputs): still waiting in 19 of 28 worlds 0-250 ms after, in 1 of 13 at 300-350 ms (a sprint again), never later;
  every world in the sprint state waits (242 of 242). Waits shorter than 300 ms happen (9 of 28): what ends them early
  is not read (another event on "\x03", or the clip leaving the tree sooner).
- Shorter would take exe code: a clip or config edit cannot reach it without changing the 0.3 s blend of every gait
  change (the movement's own blend, which moves bodies), and a timer of the weapon's own is state a world would have to
  carry (a late joiner and a resync must release at the same millisecond).

## Not read

The jump state's `is_ready_for_transition` 0x337330 (when a landing lets the sprint resume); where the client
clears SPRINT in its outgoing input.
