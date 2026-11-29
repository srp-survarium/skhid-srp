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
  new body), with the tick on: if one of the six quick slots holds an oxygen pack (any) that is
  **off with air left**, the game presses that slot's quick-use key for him. The key is held, input
  after input, until his game shows the tank on, then let go. Never again in that life.
- **Already on, empty, no tank in the six quick slots, or the tick off at that moment:** nothing for
  that life (the tank's key is a toggle: a press would turn an on tank off).
- **Dead before the tank came on:** nothing more in that life.
- The player's own key works as before (it turns the tank off again).
- **Artifact Hunt's countdown:** the simulation takes no input until it ends; the held key acts at
  the player's first input after it, as any key held through it (`artefact_hunt.md`).
- A game that joins a match in progress, or starts again into a living body, takes the life it
  finds as a new one: an off tank is started.

## One game decides, every game sees the same

- **An input, nothing else.** Only the player's own input changes: the quick-use bit (14 + n) his
  key would set. No new bit, no simulation change (no row in `simulation_changes.tsv`); the other
  games, the server and replays get it as a key press.
- **The path (PROVEN, the exe):**
  - `on_before_processing` 0x241090 clears the handler's mask (+33Ch) each frame;
    `process_first_person_mode` 0x241250 builds it; the patch sets the bit at its end
    (`input_builder.end` 0x2421B0, before patches 206, 149 and 78's chord: a press as the key's).
  - `game_world::tick` 0x1F77E0 sends it when it changed (`input_changed` 0x1F64C0):
    `change_local_input` 0x1EEDE0 → `game_world_core::change_input` 0x1FAB50, the path a relayed
    input takes.
  - The simulation applies it at its time: `process_events` 0x2D2180 → `player::apply_new_input`
    0x1F36D0 → `base_player::apply_new_input` 0x2D86E0 → `process_quick_slots` (0x2D8777) on a
    changed bit → `inventory::action` 0x2FCAA0 → `oxygen_tank::action` 0x33E3A0: a press with air
    left (+26Ch) calls `set_active` 0x33E400 with the opposite of +268h.
- **No second press on a rollback or a world load (PROVEN):**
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

## Not done

- Not played. The check runs the builder in both exes on made-up kits (Unicorn); the tick in Ruffle.
