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

The medical tree's Fleet Foot (patch 94, since 2026-12-06; `medical-skills.md`) adds its points to the movement-speed
modifiers in both places: in `movement_speed` 0x2DBB50 before its floor (`medical.speed` 0x2DBC84, the clips' rate) and
in this cap (`movement.cap` 0x2DC068, the desired speed scaled to desired x (1 + S4 + bonus)), and asks for a selection
when its antitoxin turns on or off (medkit::set_active), so its speed is not eaten by the cap and a held state follows it.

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
- With [0.21 movement](weapon-handling-021.md) installed the sprint pair is still the body
  clip twice (its first-person clip never enters a pair), so this callback is the game's own.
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

Where the client clears SPRINT in its outgoing input.

The jump state is ready for a transition (`is_ready_for_transition` 0x337330) once its current step's
`m_is_jump_finished` (+25h) is set. Each step keeps its clip pair at +1Ch and goes on when an event names the
pair's first clip: the jump off the ground (`short_jump_start_state::on_animation_end` 0x341780, then its landing,
whose start ends the character controller's jump, `end_jump` 0x7F050 from 0x3421F4), the landing (its callback of
the clip's "jump" channel, 0x3422A0), a sprint jump's run-up (`jump_logic_state_prepare::on_interval_end` 0x342A50,
which holds the sprint pair), its start (0x343470) and its landing (0x3441E0). Only the on-site clips carry the
"jump" event (`jump/on_site` at frame 6, `on_site_landing` at frame 1).
