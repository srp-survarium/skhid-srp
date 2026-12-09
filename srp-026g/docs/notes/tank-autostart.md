# The oxygen tank on at respawn (patch 252)

The owner's ask (2026-11-29): "there should be a tick in game settings for auto start oxygen tanks
when respawned". Code: `client-patches/rust/patches/src/tank_autostart.rs` (and `.toml`), the
setting in `hud_options.rs` (patch 83's settings), the main menu's `Settings.as`. Check:
`check_tank_autostart_026g.py` (`tools/check tank-autostart`); the Settings in
`scripts/hud-options/check.sh` (Ruffle). `client_patch.md` 3.119.

## The tick

- Settings, Gameplay, the left column's last row, under Language: **"Start oxygen tank on
  respawn"** (`st_srp_tank_autostart_option`, all twelve dictionaries). No heading: the tab has no
  room for one under Language.
- Off by default. Kept in user.cfg as `srp_tank_autostart on|off`, as the HUD group's ticks: Apply
  saves it, Cancel puts the saved state back. Per player, on his computer: nothing is sent.

## What it does

- **Every spawn, the match's first too.** Nothing in the code makes the first one odd: before the
  start the player is in the warmup camera, whose mode builds no input; the first input of the
  match's first life is the start's.
- At the **first input the player's own game builds in a life** (the first moment he controls the
  new body), with the tick on: if the back slot holds an oxygen pack that is
  **off with air left**, the game presses the tank for him (its command, below). The press is held,
  input after input, until his game shows the tank on, then let go. Never again in that life.
- **Already on, empty, no tank worn, or the tick off at that moment:** nothing for that life (the
  tank's press is a toggle: a press would turn an on tank off).
- **Dead before the tank came on:** nothing more in that life.
- The player's own key, "Use oxygen tank" (Options, Controls; patch 149's action 57h, no default
  key), sends the same command while held with a tank worn; it turns the tank off again. The tank
  has no quick key (patch 254, 2026-12-09: `quick-slots.md`), so these two are its only ways.
- **Artifact Hunt's countdown:** the simulation takes no input until it ends; the held key acts at
  the player's first input after it, as any key held through it (`artefact_hunt.md`).
- A game that joins a match in progress, or starts again into a living body, takes the life it
  finds as a new one: an off tank is started.

## One game decides, every game sees the same

- The local client sends the tank's command: bit 29 with no quick bits (none when the input
  already carries bit 29 or a quick bit: a carry or pickup command goes first). Peers and replays
  use the same rising edge to press the worn tank.
- **The path (PROVEN, the exe):**
  - `on_before_processing` 0x241090 clears the handler's mask (+33Ch) each frame;
    `process_first_person_mode` 0x241250 builds it; the patch sets the bit at its end
    (`input_builder.end` 0x2421B0, after the item keys and carry chord).
  - `game_world::tick` 0x1F77E0 sends it when it changed (`input_changed` 0x1F64C0):
    `change_local_input` 0x1EEDE0 → `game_world_core::change_input` 0x1FAB50, the path a relayed
    input takes.
  - The simulation applies it at its time: `process_events` 0x2D2180 → `player::apply_new_input`
    0x1F36D0 → `base_player::apply_new_input` 0x2D86E0 → patch 78's filter at `base_player::set_input`
    (`artefact_carry::on_input`, before `process_quick_slots`): on the command's rising edge
    (`Carry::tank_pressed`, against the saved previous input) the back slot's tank gets
    `oxygen_tank::action` 0x33E3A0: a press with air left (+26Ch) calls `set_active` 0x33E400 with
    the opposite of +268h.
- **The input builder on a rollback or a world load:**
  - The builder never runs in the simulation: its callers are `on_after_processing` 0x2411CE and
    `process_third_person_mode` 0x2421D6/0x2421E3 alone, both of the input handler's frame (its
    vtable 0xA04048). A re-simulation applies the recorded inputs again, the same single edge at the
    same time.
  - The patch presses once a life. Its state is its own (`Waiting`, `Pressing(life)`,
    `Done(life)`), driven by the builder alone; a life is the spawn time (player+328h, set by
    `base_player::initialize` 0x2DAC43, saved in the world 0x2DB2FE): a rollback that undoes a death
    and a loaded world give the same life, never new.
  - A rollback that moves a spawn (another spawn time) is a new life to the patch: it reads the tank
    as the re-simulation left it (on if the recorded press reached it: nothing).
  - A new match (`game_world::on_deactivate` 0x1F9520) forgets the last life.
- **Bots** are inputs the server makes: untouched. **Replays** (replay_network_client) and
  **spectators** (no local player): nothing.

## Firestation kit rollback, 2026-12-02

Revision 80, match `0x81c232`, place 3. The first split was the spawn into kit 1 at
314650 ms. The two worlds of that tick came from the capture (place 3) and an unchecked
upload (place 1) whose CRC matched its report. Only place 3’s state differed. Its own
world had the tank on, 144950 ms of air left and 50 ms spent. The other world had the
tank off with all 145000 ms left. In the appended carry snapshot both saved action masks
had bit 16 set only on the owner. The next checked world, 314700 ms, had the tank on with
50 ms spent. At 317650 ms the owner had it off with 50 ms spent, the checked world on
with 3000 ms spent. The second split began at 670850 ms after changing back to kit 0.
The pair at 673850 ms had the same air, use and switch states as the pair at 317650 ms.

A local prediction can run past a spawn and apply the tank key before a rollback restores
the previous kit. The world reader compares the current and saved kits at 0x2D2A3A.
It calls the outgoing player’s remove with the comparison result at 0x2D2A68, then
deserializes the incoming kit. The outgoing kit’s tank is outside the restored state.
On revision 80 a full removal leaves the active tank in tick list 6. Replaying the
spawn refills it (0x33E590) and clears the use counter, and the still-linked tank spends
50 ms immediately. The next shared key press then switches it off. Patch 78 also retains
the outgoing kit’s recorded actions when the replayed spawn has the same object, kit
and spawn time.

The fix ends an active tank’s use on full removal, while its holder and registrations
are live. It calls the game’s set_active(false) to unlink the tick and the tank’s
influences. A same-kit load uses the native snapshot reader to reconcile the tank.
The carry patch clears its per-life owner when base_player::initialize starts that
life again, alongside the game’s own input reset.

`tools/check tank-autostart` exercises the native kit comparison, player removal hook,
spawn hook, tank refill, action and tick, and reads back the carry snapshot.
The regression on the tagged rev80 build reproduced the two action masks and the exact
50 ms of air spent at both comparison points. With the fix the replayed spawn matches a
fresh spawn and the shared press leaves 142000 ms of air after 60 ticks. This is a
native fixture. The match captures establish the field values but contain no trace of
the owner's frame-by-frame rollbacks or key bindings.
