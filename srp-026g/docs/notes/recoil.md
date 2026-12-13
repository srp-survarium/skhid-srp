# Recoil (patch 274)

The rules the code and the tests follow. Code: the `recoil` crate (`srp-026g/crates/recoil`, the
rule and its tests), `client-patches/rust/patches/src/recoil.rs` and `src/vostok/recoil.rs` (the
game's side), the bots' `bots/recoil.rs` (the same crate), `scripts/wiki/recoil.js` (the site's
simulator); the check `client-patches/check_recoil_026g.py`.

- **What it replaces:** the game's recoil calculator's shot (0x331C50) and tick (0x331A50), whole.
  The kick still moves the view and the bullet (`look_pitch` 0x2E0F60), a downward turn still
  takes the climb first (0x2E0FB0), taking the weapon in hand and a reload still reset it
  (0x332140): none of these is touched.
- **A shot:** draws its side (right less left), top and shake kicks from the config's ranges
  with the weapon's own generator, as before. Each kick is times `1 - x^recoil_power`, x how
  far its axis is (the climb, how far across, the shake) over the axis's limit, at most 1 (no
  limit: times 1), times the scales below, times the kit's recoil modifier (18), and is added to
  where the kick before it ends.
- **The hard stop.** Whatever the limit, or none, each axis stops at its clip's range, as the
  game's own: 1 unit, the top's 63.735 of the config (about 60 degrees of view up), the side's
  21.48 (2.22 degrees right, 2.44 left), the shake 1 (its clip's whole weight). A limit above the
  range only makes the kicks shrink less on the way there. The recoil turns the whole view, gun
  and crosshair together (the screen's centre is where a bullet goes); what stops is its own
  offset from where the mouse aims, never the view. A downward turn takes the climb itself first
  (0x2E0FB0), so a player who pulls down keeps it small, far from the stop, and gets whole kicks
  again (the taper runs on the same offset). A sideways turn only aims against the side's offset
  (`recoil_horiz` tilts the aim): the offset stays, its kicks keep shrinking against it, and only
  the way back takes it.
- **A kick arrives whole.** It runs from the weapon's last tick to the shot's time plus the kick
  time, whenever in a 50 ms tick the shot falls. The game ran it from the tick that handled the
  shot, with a speed for the whole shot interval, and so lost up to a tick of every kick: none at
  600 rounds a minute, a quarter on average at 650.
- **The way back waits.** The controller (the config's three gains) starts `compensation_delay`
  after the weapon could have fired again (the shot's time plus the shot interval), and never
  before the kick has arrived. Between the kick's end and the way back's start nothing moves. The
  game ran the controller in what was left of a tick after a kick's end, which held most automatic
  weapons at a few degrees of climb; a held trigger now climbs shot by shot.
- **A weapon's own values** (its config's `recoil` block; a key not there is the rule's own):

  | Key | What | Not there |
  |---|---|---|
  | `compensation_delay` | seconds from when the weapon could fire again to the way back's start | 0.05 |
  | `kick_time` | seconds a kick takes to arrive (0: at once) | 60 / rounds per minute |
  | `recoil_limit` | the climb, in the top kick's numbers, at which the top kick is nothing; 0: no limit | 63.735 (the clip's range) |
  | `side_recoil_limit` | how far across, in the side kick's numbers, the side kick is nothing; 0: no limit | 21.48 (the clip's range) |
  | `shake_recoil_limit` | the shake (0 to 1) at which the shake's kick is nothing; 0: no limit | 1 (the clip's range) |
  | `first_shot_recoil_scale` | a first shot's kick, times | 1 |
  | `first_shot_reset_time` | a shot this many seconds after the one before is a first shot | 0.3 |
  | `aimed_recoil_scale` | the kick while aimed (the weapon's m_aimed), times | 1 |
  | `crouch_recoil_scale` | the kick while crouched (the clip set's posture), times | 1 |

- **A first shot** is also the first since the weapon was taken in hand or reloaded.
- **A value that cannot be one** (negative, not a number): the weapon has none of the keys, and
  the patches' log says which key.
- **When they are read:** once, when the weapon is made (weapon_core's constructor, after the
  game's own recoil loader), with whatever its modifications did to its config; kept by the
  weapon's address until it is destroyed. Room for 256 weapons with keys at once; one more has
  none of them, said once in the log.
- **The world:** what a world saves of the recoil is what it was (the generator's seed, the last
  shot, the three kicks, their speeds, the controller's error and integral). Nothing new is
  saved: a late joiner, a rollback and a replay compute the same from the same config.
- **Bots:** the server keeps each bot's own kick with the same crate, each range's middle, no
  kit modifier. Every weapon's rule, the new keys too, is read from its config in the server's
  game data (`loadouts::bot_gear::weapon_recoil`), so a retune reaches the bots with the release
  that ships it. The aim and the crouch a bot's shot is scaled by are its input's keys.
- **The site:** the simulator runs the same rule; a custom gun has a field for each key.
- **Tuning:** the keys are columns of `scripts/content-edit/weapon-stats.tsv` (`recoil_delay`,
  `kick_time`, `recoil_limit`, `side_limit`, `shake_limit`, `first_shot`, `first_shot_after`,
  `aimed_recoil`, `crouch_recoil`), an empty cell no key.
- **Not done:** a side kick still turns the view about 0.1 degree a config number (it scrubs
  `recoil_horiz`; the site shows it so); the stock kick numbers were tuned with the climb held down and are not retuned
  here.
