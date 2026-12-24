# A shot into a corpse (exe patch 196)

The owner, 2026-11-23: "0.5s after ragdoll began, one shot anywhere in the body cuts the game
sounds and blackens the camera, also add from 0.21 death sound there too"; the sound "by everyone
in the environment"; "at respawn all sounds are back, radio is heard/usable even when dead".
Code: `client-patches/rust/patches/src/corpse_shot_dark.rs`; the shot and the step are patch 76's
(`ragdoll.rs`), the black view the hud movie's (`death-eyes.md`), the cut patch 144's
(`game-volume.md`), the sound the pack `death-sound-021d@7`. Not part of PR #1618.

## When and who

- **When:** from 0.5 s after a dead player's ragdoll began (its own clock, as the shooter's game
  draws it) until that player lives again.
- **The trigger:** one bullet of a player that meets that corpse anywhere on its body, as the
  shooter's game draws it ("positions are different for everyone": the shooter's game decides).
  A corpse drawn as the game draws it (no ragdoll free) cannot be hit.
- **One shot** (my reading): the first such shot of a death counts; later shots of the same corpse
  do nothing more, in every game.
- **A teammate's shot** counts as an enemy's (my reading: "one shot", no side named).
- **Bots:** a bot's corpse shot by a player: the sound for everyone, no screen to darken. A bot's
  shot never counts (no game of its own decides it).
- **Freeze Tag:** a frozen player is no ragdoll: nothing.

## The message

- The shooter's game tells it in its next input with no quick-use key and no command of its own:
  patch 78's marker (bit 29) with one of 20 quick-bit patterns, the victim's place
  (`weapon_pickup::corpse_shot`: patterns 20..39 of those with two or more bits; 0..19 are patch
  85's pickups, 63 patch 180's throw-back). The server relays it as any input and refuses a victim
  that is no place of the match (`weapon_pickup::sane`, as for a pickup).
- **Which death:** the one the victim is dead of at that input's tick, read where every game applies
  it (`player_input::on_input`). A victim alive there (the death undone) gets nothing. A repeat, or the same
  input applied again by a rollback, does nothing: one sound a game a death.

## The effect

- **The sound, everyone:** each game plays 0.21's death scream once at the skull of its own drawn
  corpse of that death, a point sound of the world (heard as far as its preset carries: 9 m),
  by the shooter, the dead player, bystanders and spectators alike. A game that draws no ragdoll
  of it plays nothing. The scream alone, 0.21's composite without its body fall (the owner,
  2026-11-23: the drop cut out; `@1` had it, its thud 1.1 s in; no scream take has an impact).
- **"Колбаску", 3%** (the owner, 2026-11-29: "this single phrase at 3%"): in the scream's stead,
  0.69d's Black Market voice `vo/npc_ru/black_market/bm_01/death/death_05` (`resources.02.db`,
  2.69 s, byte for byte), "...колбаску не наел!" (no subtitle of it in 0.69d's texts; told by
  Whisper's transcript of it, the only one of 0.69d's 50 Russian NPC death takes with the word).
  The line uses the screams' 9 m preset. Versions `@3` to `@6` tested a wider mix on
  `content/rare-pve-corpse-voices` and never went live.
- **The same recording for every listener** (2026-12-13). The composite in `death-sound-021d@7`
  picked a random item independently on each machine. The client now queries its five single
  sounds at the first match step. Each has a separate callback tag so they can load in any order.
  `death_take` mixes the match ID, victim's place and life start time (`DeathKey`) using wrapping
  32-bit arithmetic. Of 400 possible draws, each scream gets 97 and the line gets 12. Neither the
  local ragdoll pose nor the order of notices affects the choice. A listener missing the selected
  recording stays silent for that event. The input, playback timing and local positioning are unchanged.
- **The dead player's own game:** the screen black at once (the hud movie's black view, under the
  hud: the respawn countdown and the kill feed stay); the game's sounds cut once 0.21's sound has
  played (3 s, its longest take; the 3% line is 2.69 s), so he hears it (my reading: it plays before the cut).
- **The cut** is patch 144's Game slider's share set to 0 (every scene but the music's): the world's
  sounds and the menus' interface sounds. The volume sliders' own values are untouched.
- **The radio** (the voice chat, patch 66) plays outside the engine and XAudio2 altogether, on its
  own winmm waveOut stream (`client-voice/src/windows.rs`), and its microphone is untouched: heard
  and usable while dark (the owner's rule).
- **Music** (my reading: "game sounds" are what the Game slider governs): patch 88's music is not
  cut.
- **No one else's** view or sound changes; nothing a match computes depends on it.

## The end

- **All back at respawn** (the owner's rule): the dark is a function of the step's view of the local
  player, so it ends at the first step that shows him alive (a respawn, a round or match restart, a
  rollback that undoes the death) or dead of another death, and when the game unloads the match
  (`game.clear_resources`: a leave to the lobby). Nothing is set that must be put back but the
  slider's share, which the next frame gives again.

## Others

- **Late joiners:** a game that joined after the shot's input never plays it (my reading); a dead
  player who rejoins is not dark again.
- **Replays and live watch** (my reading): the input is in the stream, so a replay or a watcher
  plays the sound at its corpse; no one's screen darkens (no local player).
- **A modified game** can tell a shot into any corpse: a sound and a dark screen until that
  player's respawn, and nothing else.

## Release

- The exe (patch 196), the hud movie (`root.set_dead_black`), the pack `death-sound-021d@7` (its
  row in `release/content.tsv`), and the server (its refusal of a victim of no place; an older
  server relays one).
- **No `simulation_changes.tsv` row:** patch 78's filter takes the marker and the quick bits out of
  every input before the game's handling, as for a pickup, and nothing is written to the world;
  replays of older games carry no such pattern.

## Verification

- The Rust tests cover all 400 draws, fixed choices across matches, places and lives, and the
  once-per-death and blackout transitions. `tools/check ragdoll-native` exercises the input filter,
  resource callbacks and point sound calls in the linked client. The fixture supplies the emitters
  and intercepts playback. It cannot verify audible range or timing in a live match.
