# Captures: straight into a map, pictures from poses, the game ends

The owner, 2026-11-21: "I am surprised for capturing we still don't have a way to skip lobby and
all and just go into capturing."

Before this every capture rig (map loading pictures, weapon shots, bake previews) started a
private srp, signed a client in, clicked through the login screen and the lobby into a match with
xdotool, imported resource-porter's camera hook DLL into a copied exe and pressed keys. Now one
command does it with no server and no input:

```sh
nix shell nixpkgs#python3 -c python3 srp-026g/scripts/capture/capture.py \
  --map 39 --poses srp-026g/scripts/capture/fire-station.json --out <dir> --exe <exe with patch 176> \
  [--content <build>/resources.db.patch_<n>] [--game-data <server-game-data.db>] [--game <game folder>]
```

Run it as it is (not through `~/.cache/skhid-heavy/run`): it checks what it needs first and asks
the heavy-job runner's capture class for a slot itself, only when it has to start a game. A game it
starts stays up in the map (a session, below), so the next run of the same exe, content and map is
pictures only.

## How

1. **A replay of the map with nobody in it.** `srp-map-sur <maps_dict id> <out.sur>`
   (`match_server::v026g::sur_convert::of_map`) writes a `.sur` (`replay_sur.md`) of the map's
   options (one roster place, which never enters) and its mode config, from the game data, with
   no key frame and no event: the body is the start marker at 50 ms and the end record an hour
   later. The game builds the world fresh from those two chunks, as for any replay; with no key
   frame the next key frame's time is -1 (0x218E19) and the end is parsed from the body's start
   (0x1F0749), so nothing else is read.
2. **The game started with `-match_replay=` of it** goes from its start into the map: no server,
   no sign-in, no lobby (Fire Station, two poses: 38 s from the start to the exit on this machine).
3. **Exe patch 176 (`SKHID_CAPTURE=<script>`)** does the rest in the game, and nothing without
   the variable (read once, at the world's first tick): the camera at the first pose from the
   world's first tick (so it streams in), its wait, then each pose rested until settled (below) and
   the next frame's scene saved as `<folder>\<name>.png` before the interface is drawn over it (F12's
   picture, patch 152's encoder, or stored: below), then `ExitProcess(0)`, or with a `next` line
   the next script (sessions, below). A script it cannot read ends the game
   with 2, a picture not saved with 1; the reason is in `srp_patches.<date>.log`.
4. **`capture.py`** does the rest outside the game: the replay, a game folder of its own (the
   given folder's `resources.db*` linked, never written; `--content` patches linked over them),
   a Wine prefix of its own (a copy of `private/local-clients/prefix-template`, its `user.cfg`
   given the window size and the poses file's `user_cfg`), an Xorg display of its own (the dummy
   driver at 60 Hz, openbox; never the desktop's, so no window on anyone's screen), silence
   (always: Wine's audio drivers off, `ALSOFT_DRIVERS=null`, no PulseAudio or PipeWire server to
   reach, `s_general_volume 0`; a run on 2026-11-21 opened no PipeWire stream), the script,
   the game, and everything stopped afterwards. It fails unless the game exited 0 with every
   picture made.

## The camera

base_game_scene::apply_camera (0x23DDD0, `camera.apply`) copies its camera_director's transform
(+4h, rows right, up, forward, place) and projection (+44h) into the scene for the frame's draw.
Patch 176 writes both at its start, every frame of every scene: the transform from the pose's
place and direction (no roll), the projection D3D's left-handed one with the pose's vertical field
of view, depth range and the game's own aspect (its projection's [1][1] / [0][0]). The
same place and matrices as resource-porter's camera hook (`tools/render-compare/camera_hook.c`),
which earlier previews used. The temporal anti-aliasing's jitter is not in that projection but is
kept: renderer::render adds it afterwards (push_jittering 0x1BE4A0 at 0x13D3E3, set_projection of a
moved copy), so with `r_antialiasing_method 2` a capture is jittered as a game is (shown by a burst's
log, 2026-12-09: +-0.25 px, alternating frame by frame).

## Bursts: frames in a row while the camera moves

A pose with `"burst": {"frames": n, "walk": m/s, "strafe": m/s, "turn": deg/s, "fps": 60}` (each
of walk, strafe and turn 0 when left out) saves n consecutive frames from its settle time on, no rest
between them, as `<name>-000.png` and on: what a player sees frame after frame, for anything that
changes from one frame to the next (temporal anti-aliasing, flicker, popping). The camera moves one
step a frame: 1/fps s of the walk along the pose's level forward, of the strafe to its right and of
the turn to the right about the vertical (the pitch kept). A step is a frame, not a time, so the path
is the same however long a picture takes to save (about 0.3 s at 2560 x 1440): what runs by the clock
(the wind in grass and trees, eye adaptation, the motion blur's length, which is the motion over the
frame's time) runs at that pace, so measure flicker with motion blur off. Each frame's camera as it
was drawn (the eye, the forward and the jitter in pixels, from the frame's renderer context at the
post-process's end) is written to `<out>/<name>.tsv`; the first frame or two can still be the pose's,
drawn before the first step. A still burst (no motion) shows what changes in a still view.
`SRP_MAP_SUR=<srp-map-sur>` takes a built one instead of building this tree's (for game data older
than the tree reads: the replay needs the map alone).

## Fast captures (2026-12-11)

The owner, 2026-12-11: "I really don't like how long it takes to render those screenshots, maybe
something can be done about that". A run of 96 pictures at 2560x1440 on map 500 took 74 s on a quiet
machine and 148 s on a busy one, of which about 110 s were not pictures (the game's start, the map's
load, a fixed 15 to 20 s wait for the first streaming); every pose rested its `settle_ms` (4 s, up to
22 s "to be safe"); a picture took 0.28 s of the drawing thread to encode; and captures queued for
hours behind compiles in the runner's four general slots. Four changes:

1. **Sessions: the game stays up.** A script's `next <idle ms> <path>` line keeps the game in the map
   after its last picture, the camera at the last pose, looking for the file `<path>` every 100 ms
   (`LOOK_MS`): a script there is read, the file deleted, and the run goes on with it as with the
   first (its folder, its wait from its start, its poses); none in `idle ms`, the game exits 0; one
   it cannot read is skipped and logged (`capture: a next script is refused`). After each script the
   game logs `capture: script <n> done, waiting for the next`. `capture.py` keeps such a game in a
   slot of the runner's capture class (`~/.cache/skhid-capture/sessions/slot-<n>`: the game folder,
   the Wine prefix made once a slot, `state.json`, `use.json`, `request.lock`, `inbox/`): a run whose
   exe (its SHA-256), game folder, content, map, window size, start-only settings and replay are a
   session's sends its poses there (one run at a time a game, by `request.lock`, no runner slot held
   while it waits) and gets its pictures in seconds; any other starts a game in a free slot. A
   detached supervisor per session keeps the slot's lock and stops the game when it exits, when
   asked (`capture.py --stop`), after `--idle` s with nothing to do (600), after 10 s with nothing to do
   while another capture waits for a slot (`CAPTURE_YIELD_S`), after two minutes with nothing to do
   while a game waits in the runner's gpu class (`YIELD_S`), or at once when the owner's own game
   starts. `capture.py --sessions` lists them. A changed exe or content is a new
   game: the one reload nobody avoids.
2. **Events, not timers.** A rest ends when the view is settled: from the pose, at least
   `MIN_FRAMES` (6) frames drawn, so texture streaming's worker has asked for the view (its batch
   launched at the first frame is given slots at the next launch and is in flight at the third), and
   then `QUIET_LAUNCHES` (4) launches in a row with nothing in flight and nothing loaded (patch 176's
   look at `streaming.update`, scene::update_streaming_data's start, before patch 137's own hook
   there, which leaves the function: the two share the site, ordered). Then the eye adaptation is
   reset (stage_postprocess's byte, 0x1B14A6: the next frame takes its own luminance as the last
   one's, where a still view's adaptation converges) and `STEADY_FRAMES` (30) are drawn for the
   temporal filters (anti-aliasing's history, the ambient occlusion's) before the picture. The
   script's `wait` and each pose's settle time are only upper bounds; the log says what ended each
   rest (`capture: s3 settled (texture streaming quiet) in 380 ms, 23 frames`, or `... not settled
   (texture streaming busy) at its bound`). `settle time` (`"settle": "time"` in the poses file's
   `capture`) makes the rests their times, as before. A camera cut redraws the sun's cached shadow
   cascades whole already (patch 222), so a pose's shadows do not depend on the poses before it.
3. **Bursts stored.** `png stored` writes each picture unfiltered in stored deflate blocks: the
   same pixels (a unit test decodes both encodings of the same picture), 11 MB a 2560x1440 frame
   instead of about 7. `capture.py` asks for it in a script with a burst (`"png": "deflate"` or
   `"stored"` in `capture` chooses), and leaves the files as they are: a burst is measured and
   deleted. Stills stay compressed in the game, the same files as before. Measured on the busy
   machine (2026-12-11, load 40, the game at nice 19): a 2560x1440 save 550 ms stored against 700
   ms compressed, the back buffer's read about 120 ms of either (each still's line says `saved in N
   ms (read in R ms)`); compressing a stored frame again outside costs 0.24 s (zlib level 1, 9 MB)
   to 1 to 2.5 s (oxipng) of a processor, more than the game saved. A picture encoded on a thread
   of its own is not done (the arena has no 11 MB to copy a frame into).
4. **The runner's capture class.** `~/.cache/skhid-heavy/run --capture` (backup
   `run.bak-20261211-capture` beside it): two slots of its own (`capture.<n>`), its own queue and
   gate (10 s between starts), admitted only while the owner's game does not run, with 2000 MB of
   video memory and 6 GB of memory free and nothing swapping; the command gets `SKHID_CAPTURE_SLOT`
   and keeps the slot's lock (fd 9) for whatever it leaves running (the session's supervisor). The
   other classes are as they were.

**Timings** (2026-12-11, map 500, the owner's settings at 2560x1440, on the busy machine: load 40 to
60, swap in use, four other workers' headless games holding most of the 8 GB of video memory, the
game drawing 3 to 10 frames a second; "in the game" is from the game's start, or the script's send,
to its last picture):

| job | before (main's capture.py and exe, `run --gpu`) | after |
|---|---|---|
| one pose | 36 to 47 s in the game (20 s wait + 4 s settle), after 13.5 min in the gpu queue | a new game 37 to 62 s (its first streaming ran into the 20 s bound: loads in flight all along); in the game already up 6.7 to 7.5 s, 8 to 10 s in all |
| five settings at one place | five new games (5 x the line above) | five new games (`LIVE` is empty): 56, 38, 62, 139, 53 s in the game, 28 min with the queue |
| a 96-frame burst | 89 s in the game, 32 min with the queue | a new game 86 to 129 s; in the game already up 45.8 s |

Once a tree: `srp-map-sur` and `srp-game-data` built in 5 min (four cores, sccache); once a game
folder (and content): its game data built in 5 min. Each rest that ended by events took 0.6 to 2.3
s (6 to 14 frames) instead of its 4 to 8 s; the steady frames are 0.5 s at 60 frames a second. The
old tool's picture at spot 1 against the new tool's in a new game: 1.83 % of pixels off by more
than 8, mean brightness 49.29 against 49.31; two pictures of one game differ by 1.4 to 3.9 %.

**Settings in a running game: not yet** (`LIVE` in capture.py is empty, so any `user_cfg`
difference is a new game). A render option typed into the console is not the menu's Apply: the
menu calls scene_renderer::begin_render_options_changing (0x25940, game_options::scaleform_callback
0x1FF969) when the graphics tab opens and end_render_options_changing (0x25A70, options_tab::apply
0x263063: the scene renderer [[game+5360h]+200064h], the game scene's render scene
&[game+539Ch]+4, the output window [game+53B0h] passed owned) after setting the values, and the
renderer applies the changed commands' reasons in options::end_render_options_changing (0x3CF310)
on its thread. Measured in one game at spot 1 (2026-12-11), `console` lines alone: anti-aliasing,
ambient occlusion and shadows changed the picture, `r_post_process_quality 1` raised the mean
brightness 49.3 to 54.6 and setting it back to 3 did not bring it down (every later picture of
that game stayed at 54.6). So a live change needs the menu's two calls around the console lines,
and each option a check against a game started with it, before its key goes into `LIVE`.

**Same pictures.** In one game at spot 1 (the owner's settings, 2560x1440, the machine at load 40
to 60), two poses rested 8 s by time and two rested by events (each after a pose 4 m away):
time against time 3.85 % of pixels off by more than 8 (mean difference 1.73), events against
events 2.84 % (1.41), time against events 4.44 % and 3.56 % (1.91, 1.67): the events' pictures
differ from the timed ones no more than the timed ones from each other (the fire, the sky). Spot 3
(outdoors) is no place for this: the wind moves 27 to 35 % of its pixels between any two pictures.

Before it waits for anything, `capture.py` checks the exe (patch 176 in it, and whether it has the
session lines: an older one is run the old way), the game folder, the content, the Wine prefix
template, Wine (`SKHID_CAPTURE_WINE`, else the newest wine-wow64-staging-11 in the Nix store), builds
this tree's `srp-map-sur` and `srp-game-data` (release, once a tree) and writes the map's replay
(kept in `~/.cache/skhid-capture/replays` by map, game data and tool). Game data: `--game-data`, a
`--content`'s folder's `server-game-data.db`, `SRP_GAME_DATA`, or built once from the game folder and
the content by this tree's `srp-game-data` (kept in `~/.cache/skhid-capture/game-data`): main's
`srp-map-sur` refuses game data built by an older tree (`new_account.options: no camouflages`), so a
worker no longer needs a replay tool of another tree. `--game` is the owner's install's `game` unless
given. The older command line (`run --gpu ... capture.py ...`) still works: it uses a session game
when one matches and otherwise runs the old way in the slot it was given (`--runtime`); `--fresh`
always runs the old way.

## The poses file

A list of poses or `{"capture": {defaults}, "poses": [...]}`. A pose: `name`, `position`, and
`forward` or `yaw`/`pitch` (degrees; yaw 0 along +z, 90 along +x, pitch up positive; the
previews' convention), `hfov` (horizontal, default 90) or `fov` (vertical), `near` (0.1), `far`
(1500), `settle_ms` (4000: the most a pose rests). Defaults also: `settle` (`events` or `time`),
`wait_ms` (15000: the most the first pose of a new game waits for its first streaming; a game already
up waits 0), `size` (`1920x1080`; the owner's 2560x1440 for his own views and anything about
aliasing, mips or sharpness), `user_cfg`.
The console command `where` (patch 133) prints a place and look to copy from a game.

## Not covered

- Players or items in the picture: the world is the map's own (its objects, anomalies, lamps,
  weather), nobody in it, except one place with a gun (below).
- The match's own clock runs (a free-for-all shows its waiting countdown in the hud, which the
  picture leaves out).

## A gun, first person (diagnostics)

`capture.py --hold <gun dict id>[:<optic dict id>[:<rounds dict id>]] [--aim-ms 30000]` writes the
replay with its one place entering at 1 s with that kit (`srp-map-sur --hold`: the gun in slot 7, the
optic's record on it as the lobby writes it, the rounds in slot 8) and holding the aim key from
`--aim-ms` on; the game simulates it as any replay's place. The poses file's defaults take
`"follow": 0` (patch 176 asks the replay to follow place 0 in first person, once a second until it
does) and a pose `{"name": ..., "eyes": true, "settle_ms": ...}` saves the game's own camera, those
eyes. `--env SKHID_<name>=<value>` passes a diagnostic switch to the game; `--uncapped` drops the
60 fps cap. Used for picture-in-picture scopes (`pip-scopes.md` section 6).
