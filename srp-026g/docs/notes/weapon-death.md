# A dead player's shots stay dead (exe patch 391)

The owner, 2026-12-14, testing main locally against bots: "there is a bug when player restarts their
ragdoll or new position I don't remember correctly makes a shot sound", then "this happens when they
shoot while dying I think". Code: `client-patches/rust/patches/src/weapon_death.rs` (the hook
`weapon.holder_death`), `src/vostok/weapon_death.rs`; check `tools/check weapon-death`.

## What plays, when, for whom

- **The sound**: the dying player's own gun's shot (its fire state's sound, the handler state
  `weapon_sound_events_handler_state<weapon_core_fire_state>`), a shot he really fired before he died.
- **When**: after his death, from his corpse (the ragdoll), or, when some were left as the corpse stopped
  being drawn, in his next life: as his weapon is drawn again after the spawn or as he fires again, at his
  new place. Seen up to 17 s after the shot.
- **Who**: every game that has the shot waiting for that weapon (a 3D sound of his gun for the others; for
  the player himself his own first-person sound).
- **Only after shooting**: in the replay below, every death with a stray sound had its player firing in the
  last second before it (one 3 s); none of the 19 deaths without a recent shot had one.

## Why (read in the exe, VAs of the original, image base 0x10000)

- A weapon's sounds and particle effects of its states' animation events go through its
  `delayed_callbacks_queue<64>` (weapon+9FCh). `weapon_sound_effect::on_sound_event` (0x297C50) skips an
  event the weapon's fx history already holds (weapon+828h, `already_played` 0x245430: a rollback's
  replay) and `play_from_event` (0x2981A0) adds it at the game clock's now (game+52D8h), keyed by
  (id << 4) + the sound's index, with the fire clip's length as its spacing.
- `add` (0x2454A0) plays a sound at once unless one of its key played or waits less than 4/5 of the
  spacing before: then it is chained, due a spacing after the last one (four waiting at most). Shots that
  come closer than the clip on the clock (a burst first learned in a rollback, a fire rate at the clip's
  own with the frames' jitter) are chained this way, and a burst at the clip's rate never catches up.
- The queue is drained only by `weapon::draw` (0x244E20, every frame the weapon is drawn, by its last tick
  +5A4h) and by the next `add` (0x2454BC), one link of a chain a call. Only `~weapon` empties it
  (0x2438BC), and a weapon lives as long as its kit's player, from life to life.
- At a death, `inventory::on_holder_death` (0x2FCA50) calls each item's `weapon::on_player_death`
  (0x2453E0): `weapon_core::on_player_death` (0x2E3390) and the weapon's looping particle effect stopped.
  The queue is left. So the chained shots play from the corpse while it is drawn, and the rest when the
  weapon is next drawn or fires: in the next life.

Not a change since revision 96: the queue, its chain and the death handler are the engine's; patch 76's
ragdoll draws a moving corpse (its weapon too) and culls a settled one as the game would.

## The patch

At `weapon.holder_death` (0x2453E9, after `weapon_core::on_player_death`, before the particle effect is
stopped; ESI the item, weapon+10h) the weapon's queue is ended as `~weapon` ends it: every item's functor
destroyed by `destroy_range` (0x245C50), none invoked, end set to begin. Its fx history is kept: a rollback
across the death finds the shots there and does not queue them again. Every weapon of the dying player's
inventory gets it (a weapon switched away from keeps its hide sound no longer than its holder's life).

Sound and particles only: nothing a match computes (no `simulation_changes.tsv` row).

## Evidence

- A headless replay of the owner's local match 0x4c9b676c (2026-12-13, level_03, nine bots; the exe of
  that evening, e2e892ece9, which its worlds need: main's exe cannot load them) with a probe of the queue
  (a diagnostic build, not committed): 35 deaths, 1374 weapon sounds played; 26 shot sounds played by a
  corpse and 5 in the victim's next life (up to 17 s after the shot), all of the fire state, all of
  players who fired shortly before they died (within the last second, once 3 s before).
- `check_weapon_death_026g.py` (Unicorn, the game's own add, process and on_player_death): two shots 50 ms
  apart on a 99 ms fire clip, the holder dies, the weapon is drawn again: the original plays the second
  shot after the death, the build does not; the death's own work and a shot of the next life are the
  original's. Run once, passed.
- Not run with the patch in a replay or a game; not played.

## Shots that trail or drop (exe patches 394 and 395)

The owner, 2026-12-14: "the sound of shooting sometimes disappears", "might be resync related, might
not be". Two ways the queue above loses or delays real shots, both the engine's (revision 96 had them;
0.69d has the same add and process):

- **An off-screen player's gun is not drained.** mt_draw draws a player the renderer saw the last frame;
  for one it did not (behind the listener, behind a wall, out of the view: `player+0F4E2h`) it calls his
  held weapon's `on_culled_player_draw` (0x245250, the held item's vtable+4Ch at 0x24781C) in place of
  its draw (+48h, 0x2477DD), and only `weapon::draw` drains the queue (0x244E2F). His queue then drains
  only at his own next sound, one link a call (`add`'s process, 0x2454BC). Shots that came closer than a
  fire clip on the game clock (an input arriving a tick early or late, two ticks simulated in one
  frame, a burst learned in a rollback) wait behind each other, the chain never shortens while he fires,
  and past 4 waiting `add` drops the new ones; what is left at the burst's end plays at his next shot
  (seconds later) or when he comes into view, or ends at his death (patch 391; before it, from his corpse
  or in his next life).
- **A late frame delays the rest of a burst for good.** `process` plays a chain's head once due (within a
  fifth of its clip) and then moves every item of the chain by now less the head's due (0x245904): a late
  play pushes all the waiting shots as late, and the queue is drained one link a frame. With frames of
  50 ms and more, or one frame held up (a hitch, a world load), each late play adds to the delay, the
  shots trail their bullets more and more, and past 2 waiting for one's own gun or 4 for another's the
  new ones are dropped.

**Patch 394** (`offscreen_sounds.rs`, `weapon.culled_draw`): `on_culled_player_draw` drains the culled
weapon's queue as `weapon::draw` does, `process(weapon+9FCh, weapon+5A4h)`, on the same draw task.
**Patch 395** (`delayed_catch_up_026g.asm`, `delayed.chain_shift`): the chain's shift is now less the
head's due when the head played on time or early, as before; a head played late is moved to now alone
(as the original moves it: a played head with no follower is its key's record, which add spaces the
next sound from), and the ones behind keep their own times, so the next process plays the next one due. Sound and particles only: nothing a
match computes (no `simulation_changes.tsv` row).

### Evidence

- **The owner's own match** (live recording rec026g_20261214-153649_62278b19, revision 97, 16 places),
  replayed headless twice at once on the same machine (about 17 frames a second there: the machine was
  busy), 40 to 296 s of match time, with the shot sound log (patch 393, `shot-sound-log.md`) on.
  Revision 97: 2,738 shots, **75 dropped** by the chain's cap, the rest played a median 168 ms after
  their shot, 10 % later than 1.4 s, 1 % later than 9.3 s, one 72 s; 20 deaths ended sounds still
  waiting. With patches 394 and 395 (the run of their final form, about 21 frames a second, to 296 s):
  2,797 shots, **none dropped**, a median 47 ms late, 99 % within 204 ms, the latest 250 ms; 4 deaths
  with sounds waiting.
- **A model of add and process** (the code above, one gun's shot key; the shot times of that replay) at
  the frame rates players have, inputs arriving 100 ms after their tick give or take a tick, as a live
  match's do: a gun on screen loses no shot from 30 frames a second up; an off-screen gun loses about
  one shot in five at any frame rate, the rest a second late on the median (patch 394's case); on
  screen at 10 to 25 frames a second 0.1 to 3.7 % are lost and the rest trail up to 0.7 s (patch 395's
  case); with both, none lost, the delay the input's own.
- Not played; the replay's frame rate is a busy machine's, not a player's.
