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
  with the weapon's own generator, as before. Each drawn kick is times its run's scale (below; the
  side is right times its scale less left times its own), times `1 - x^recoil_power`, x how far
  its axis is (the climb, how far across, the shake) over the axis's limit, at most 1 (no limit:
  times 1), times the aim's and the crouch's scales, times the kit's recoil modifier (18), and is
  added to where the kick before it ends.
- **A run:** shots each within `first_shot_reset_time` of the one before; a longer pause, taking
  the weapon in hand and a reload start a new one. Shot n of a run (0 its first) draws its top,
  left and right kick each times `first_shot_recoil_scale + n × growth` of that axis
  (`top_recoil_growth`, `left_recoil_growth`, `right_recoil_growth`), stopped at the axis's
  `*_recoil_growth_limit` (a growth more than 0: never above it; less than 0: never below it;
  none: not stopped) and never below 0. An axis without a growth (or 0) has the game's own rule:
  a run's first shot times `first_shot_recoil_scale`, every other times 1. The shake has no
  growth: the game's own rule. One count for all three axes.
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
  | `first_shot_reset_time` | a shot this many seconds after the one before is a first shot (a run's end) | 0.3 |
  | `top_recoil_growth`, `left_recoil_growth`, `right_recoil_growth` | each shot of a run more (negative: less) of that kick, times | none (the game's own) |
  | `top_recoil_growth_limit`, `left_…`, `right_…` | where that growth stops, times; a limit without a growth is no value | not stopped |
  | `aimed_recoil_scale` | the kick while aimed (the weapon's m_aimed), times | 1 |
  | `crouch_recoil_scale` | the kick while crouched (the clip set's posture), times | 1 |

- **A first shot** is also the first since the weapon was taken in hand or reloaded.
- **A value that cannot be one** (not a number; negative but for a growth or its limit; a
  growth's limit without a growth) is refused where the content is made and loaded: by
  `content_edit.py` (a `weapon-stats.tsv` row), and by the server's game data load
  (`survarium::v026g::weapons`, which parses every weapon's keys once with `recoil::Tuning::parse`
  and hands the bots that `Tuning`; `srp-check-game-data` refuses the release's data). The game
  parses its own config with the same function and stops on one; the wiki's simulator draws
  nothing for a custom gun with one.
- **When they are read:** once, when the weapon is made (weapon_core's constructor, after the
  game's own recoil loader), with whatever its modifications did to its config; kept by the
  weapon's address until it is destroyed. In a lab match the weapon lab (patch 330,
  `weapon-lab.md`) sets a weapon's at a switch (`recoil::tune`, the table's one way in besides
  the constructor) and reads what the weapon was made with (`recoil::tuning`). Room for 512
  weapons with values of their own at once; one more has none of them, said once in the log.
  Every game must have the room its match needs (a weapon left without its values in one game
  and not another plays otherwise): a match binds 255 guns at most, with the copies a picked
  gun is swapped for 320 (the lab's own room), every one of them tuned when the lab changes
  every kind, and a game's lobby and previews add a few. 256 did not cover that.
- **The world:** the recoil's own fields as before (the generator's seed, the last shot, the
  three kicks, their speeds, the controller's error and integral) and, after a shot's fields
  only, a byte: where in its run the last shot was (`recoil::Streak`, stopping at 255). The patch
  writes it at the calculator's serialize's end (`recoil.saved`, 0x3320AB) and reads it after
  deserialize has read a shot's fields (`recoil.world_loaded`, 0x332135), so a late joiner, a
  resync and a rollback go on with the saving game's run. It keeps it for a weapon with keys
  (beside them, by the weapon's address); a weapon without keys writes 0, which changes none of
  its kicks. The balance build also tracks stock weapons so growth added mid-run
  uses the same count on a held weapon and after a world load. V2 uses its own
  count and writes zero to the V1 byte. `srp-validate`'s `Shot::streak` reads it, every byte one. A world of a build before
  it has no such byte and is refused (a simulation change: older replays are refused too).
- **Bots:** the server keeps each bot's own kick with the same crate, each range's middle, no
  kit modifier. Every weapon's rule, the new keys too, is read from its config in the server's
  game data (`loadouts::bot_gear::weapon_recoil`), so a retune reaches the bots with the release
  that ships it. The aim and the crouch a bot's shot is scaled by are its input's keys. In a
  weapon lab match a bot's rule is made of its weapon's row with the table in force over it, its
  twenty recoil values and the fire rate (`bots::lab::Weapons`; `weapon-lab.md`, "Bots").
- **The site:** the simulator runs the same rule; a custom gun has a field for each key.
- **Tuning:** the keys are columns of `scripts/content-edit/weapon-stats.tsv` (`recoil_delay`,
  `kick_time`, `recoil_limit`, `side_limit`, `shake_limit`, `first_shot`, `first_shot_after`,
  `top_growth`, `top_growth_limit`, `left_growth`, `left_growth_limit`, `right_growth`,
  `right_growth_limit`, `aimed_recoil`, `crouch_recoil`), an empty cell no key.
- **Not done:** a side kick still turns the view about 0.1 degree a config number (it scrubs
  `recoil_horiz`; the site shows it so); the stock kick numbers were tuned with the climb held down and are not retuned
  here.

## Lab version 2

The balance build accepts `recoil_version = 2` on an item. The default
and the ordinary client retain patch 274's original rule above.

The 0.69d loader converts each step into a view displacement from its
strength and direction (0x200400dff). The lab generator does this once for
each hip and aimed sequence. `recoil::pattern` reads this data in both the
client and the bot predictor. The item dictionary supplies the IDs. The
existing `scripts/weapon-balance/roles.tsv` maps renamed configurations.

- At full effective aim, select the aimed steps. A sight change lowers
  effective aim. The same offset, shot count and history cross a change
  of aim (0x200401a60). The last step repeats past the end of the sequence.
- Each shot takes two draws from the saved generator for a point in a disk.
  The step uses the current zoom slot and kit modifier. The jitter radius
  uses the step's length and accuracy (0x2004024d0). The horizontal view
  unit spans twice the angle of the vertical unit. Bots predict the centre.
- The `P069` bank retains the editable strength, direction and spread
  alongside the original vector. Unchanged vectors keep their exact bits.
  An edited angle or length recomputes the vector. Shot and zoom row edits
  apply to the selected step on the same table version as the return gains.
- The 0.69d dispersion step (0x200402180) supplies the third column times
  one plus the zoom spread adjustment. In the 0.26g fire state, the lab
  sets this increment immediately before `dispersion_calculator::fire`
  (0x331150). The existing modifier, cap and recovery apply. Switching back
  restores the item's normal dispersion parameters.
- The kick lasts one firing interval with a 50 ms minimum. The profile's
  cooldown starts at the shot. As soon as that ends the return controller
  takes over (0x200401ae0). Between shots the index loses whole steps on
  the eased recovery curve `1 - exp(-(3t)^2)`, where `t` is the fraction
  of the recovery duration since cooldown. Recovery lasts the shot count
  times the profile's per-shot time (0x200401f20).
- The world still carries the seed, shot time, offsets, speeds, errors and
  integrals. V2 uses two axes. Its third integral stores the pending count
  as an exact integer from 0 through 255. `Shot::pattern_burst` exposes
  this view when the lab table selects V2. A live version change clears
  the controller and keeps the seed. A world load preserves the restored
  values. No new bytes or native shot hooks are needed.

The balance build compiles 0.69d animation curves for the host's fire
clips. The skeleton, simulation clock, kit modifiers and optics still
belong to 0.26g. V2 uses two displacement axes. The legacy shake
fields present in the 0.69d configuration are not additional V2
controls. The first-person alignment follows the animated sight mount.
The result can differ from a full 0.69d game. See [the lab controls](weapon-lab.md#recoil-versions).
