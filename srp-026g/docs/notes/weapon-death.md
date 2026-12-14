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
