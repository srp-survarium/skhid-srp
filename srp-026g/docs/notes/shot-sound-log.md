# The shot sound log (exe patch 393, `SKHID_SHOT_SOUND_LOG=on`)

The owner, 2026-12-14: "there seems to be a bug in the sound engine when the sound of shooting sometimes
disappears", "might be resync related, might not be; it is a heisenbug". A diagnostic for the next time:
the game's log says what became of each shot's sound. Code: `client-patches/rust/patches/src/shot_sound_log.rs`,
`src/vostok/shot_sound.rs`. Off by default; off, each of its three sites tests a byte.

## How to turn it on

Start the game with `SKHID_SHOT_SOUND_LOG=on` (or `1`) in its environment, as `SKHID_SYNC_LOG`:
`SKHID_SHOT_SOUND_LOG=on ./Skhid-local.sh launcher` (run.py passes it on when set in its own environment).
The run's `game/logs/srp_patches.<run>.log` then starts with `shot sound log: on (SKHID_SHOT_SOUND_LOG)`.

## What it writes

A weapon's sounds go through its delayed callbacks queue (`weapon-death.md`): `play_from_event` adds each
sound there, and the queue plays it at once, keeps it waiting (chained a fire clip behind its key's last
one, or until its event's time), or drops it. Each line names whose gun (`place N`, `(own gun)` for the
local player's) and the shot's simulation time:

- `shot sound: place 3, its shot at 812350 ms, third person: played at 812370, 20 ms late`: a fire
  state's sound got its proxy (`weapon_sound.made`); late is how long it waited in the queue.
- `...: not played, the scene gave no sound instance (its pool full)`: the proxy was not made.
- `...: dropped at 812400, more than 4 of its kind already waiting behind the one before (queue 10 of
  64)`: add's cap on a key's chain (2 for one's own gun, 4 for another's, `play_from_event` 0x298252).
  Any weapon sound dropped gets a line (`weapon sound:` for one that is not a shot).
- `...: dropped ..., the weapon's sound queue full (64)`: patch 25's drop; every new sound of that gun is
  dropped until the queue empties.
- `shot sound: place 3 died at 812900 with 2 weapon sounds or effects waiting: ended unplayed (patch
  391)`.

No line: a shot the fx history takes for a rollback's repeat of one it holds (each re-simulated tick
plays its events again; the first pass has its line), and what happens after the proxy (the room filter
of patch 269, `SKHID_ROOM_LOG`; the distance curves and the 64 voices, `sound_voices.md`). So a shot that
was not heard with a `played` line was lost in the mixer; with no line at all, its event never reached the
queue.

At most 40 lines a second of game time and 50,000 a run; what is held back is counted in a line.

## Sites

- `weapon_sound.callback` (play_sound_callback 0x297E20's entry): play 0 is add's drop.
- `weapon_sound.made` (0x297F7E, after Sharp Ears' handler): the proxy, the view (`[esp+0Fh]`), the
  event and invoke times from the callback's frame (`[ebp+0Ch]`, `[ebp+10h]`).
- `weapon.holder_death` (before patch 391): the queue's waiting items.

Presentation only: it reads, nothing a match computes changes.
