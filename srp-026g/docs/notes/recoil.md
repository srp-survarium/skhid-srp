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
  with the weapon's own generator, as before. Each kick is times `1 - x^recoil_power` (x the
  kick so far on its axis; for the top, the climb over `recoil_limit`), times the scales below,
  times the kit's recoil modifier (18), and is added to where the kick before it ends.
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
  | `recoil_limit` | the climb, in the top kick's numbers, at which the top kick is nothing | 63.735 (the whole look range) |
  | `first_shot_recoil_scale` | a first shot's kick, times | 1 |
  | `first_shot_reset_time` | a shot this many seconds after the one before is a first shot | 0.3 |
  | `aimed_recoil_scale` | the kick while aimed (the weapon's m_aimed), times | 1 |
  | `crouch_recoil_scale` | the kick while crouched (the clip set's posture), times | 1 |

- **A first shot** is also the first since the weapon was taken in hand or reloaded.
- **A value that cannot be one** (negative, a limit of 0, not a number): the weapon has none of
  the keys, and the patches' log says which key.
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
- **The world:** what a world saves of the recoil is what it was (the generator's seed, the last
  shot, the three kicks, their speeds, the controller's error and integral). Nothing new is
  saved: a late joiner, a rollback and a replay compute the same from the same config.
- **Bots:** the server keeps each bot's own kick with the same crate, each range's middle, no
  kit modifier. Every weapon's rule, the new keys too, is read from its config in the server's
  game data (`loadouts::bot_gear::weapon_recoil`), so a retune reaches the bots with the release
  that ships it. The aim and the crouch a bot's shot is scaled by are its input's keys. In a
  weapon lab match a bot's rule is made of its weapon's row with the table in force over it, its
  twenty recoil values and the fire rate (`bots::lab::Weapons`; `weapon-lab.md`, "Bots").
- **The site:** the simulator runs the same rule; a custom gun has a field for each key.
- **Tuning:** the keys are columns of `scripts/content-edit/weapon-stats.tsv` (`recoil_delay`,
  `kick_time`, `recoil_limit`, `first_shot`, `first_shot_after`, `aimed_recoil`,
  `crouch_recoil`), an empty cell no key.
- **Not done:** a side kick still turns the view about 0.1 degree a config number (it scrubs
  `recoil_horiz`); the stock kick numbers were tuned with the climb held down and are not retuned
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
