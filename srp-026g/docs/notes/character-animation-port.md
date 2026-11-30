# 0.69d character animations in 0.26g

## Plan and acceptance

1. Trace the controlled player's and other players' animation selection in both executables. Match the stance, direction and action slots to both views and identify differences in the state machines.
2. Convert the effective retail clips and their event descriptors, verify the ordered bone names, and compose the selectors over the 0.26g game data.
3. Exercise local and remote movement in a recorded 0.26g match. Check standing, directional movement, sprinting, crouching, aiming, airborne transitions, hit reactions and death. Compare the selector state and the poses on both clients. Follow any missing callback or incorrect pose back through the asset, registration and playback.
4. Resolve differences in event timing, view selection and landing transitions. Rebuild and repeat the affected match scenarios, including restore and respawn, before marking the port ready.

## Data and selector layout

The reference retail executable has SHA-256
`1e1ae04dc981fc4f5734c56559fb0f2e0e74c787bcc53ebbfdc233f440d65448`.
Its weapon-user selector constructor at 0x20037d7e0 installs standing idle, run,
sprint, two post-jump states, three jump state instances, crouched idle and walk,
death and script. The 0.26g constructor at 0x2fab70 installs seven states.
The rifle, pistol and victory-item selectors have a separate array for the
controlled player's HUD and the world model. In 0.69 the rifle HUD uses
`base/player/1st_view` while the observer uses `base/player/3rd_view`.
The effective selector definitions are in retail volume 46.

| Selector | 0.26g layout | 0.69d layout |
|---|---|---|
| Standing, crouched and aimed movement | 9 directions × 6 roles | 9 × 9, with injector, bandage and antidote look overlays after the shared roles |
| Sprint | 3 directions × 2 roles | Same order |
| Jump | 9 short jumps × 4 entries, then 3 sprint directions × 2 feet × 4 entries | Same first 60 entries, then 18 for transitions out of the landing |
| Hits | Head, back, left/right arm, left/right chest, left/right leg | Head, front/back chest, left/right chest, left/right leg |
| Death | Weapon-family list filtered by the existing death-camera edit | Rifle and pistol share a four-pose list, carried objects have their own pose |

The initial pack connects the 0.26g slots to their donor roles. An arm hit
uses the donor chest reaction on that side. The namespaced clips keep the
stock names available to other references. The pack builder reads the donor
volumes in mount order, verifies bone order against a stock player clip, expands
the event descriptors from 12 to 16 bytes and adjusts the relative offsets.
The target parser reads the entire result. It also checks the durations of view
pairs. The damage skeleton is evaluated from the animation tree, so this
content participates in simulation and replay compatibility.

## First local match

Two revision-77 test executables mounted the patch produced by `tools/test-patch`
(SHA-256 `af8291a64d30e5f10fa975c1903114817a917768e54facbf6cb2b64a22b916db`).
The server reported both players synchronized in match `79a21c8c` on Military
Warehouses. Both clients received forward, backward and lateral movement, sprint,
jump, crouch, aim and fire inputs. The first-person rifle and hands rendered and
the ammunition counter decreased. The server kept checked worlds from both
participants. The recording is
`private/world-corpus/local/character-animation-test/rec026g_20261130-022509_79a21c8c.srprec`.

The complete first match had 188 uploads and all 188 passed the server's world
reader. At 215000 ms the observer's world put the other player in StandSprint.
At 570200 ms it had CrouchWalk, at 595250 ms an on-site jump in ShortStart,
and at 800350 ms a dead selector with pose 1. The remote character was visible
while aiming and firing. The room's following match contributed another 57
valid uploads. Player 0 had respawned by 805350 ms. At 815350 ms the
observer also reported player 0 alive and standing.

## Sprint landing

Retail get_jump_animation_index (0x200406390) samples movement again for a
sprint landing, without its takeoff-speed threshold. It retains the takeoff
direction, picks stop/run/sprint from current input, and uses the following
index for the look. The three six-entry blocks are forward, left, right.
Initialize (0x20041ad80) saves the choice, and 0x20041a330 builds the main
expression with that saved index.

Pack version 2 uses the existing 60 registered jump pairs. The two takeoffs
in each eight-entry sprint block keep their original positions. All landing
and takeoff looks in that direction must name the same donor clip in the
respective view. The converter checks that before assigning the stop, run
and sprint bases to offsets 2, 6 and 7 and the shared look to offset 1.
0.26g loads both views, registers the pairs, and owns their normal lifetimes.

The linked client samples movement when the native landing activates at
0x34417a. It uses the player’s sprint permission under the same input
conditions as takeoff. The landing’s byte at +24h (initialized to ff by
0x336c9e) is unused by its native interval callback. It carries the choice
through the existing writer 0x344210 and reader 0x344250. The typed world
reader decodes that byte specifically for sprint landings. Ordinary native
selectors keep ff. Both pose and look retrieval and the restored callback
pair use the saved choice. The linked Unicorn check exercises the four hook
sites, both feet, all three directions, sprint permission and the native
selector fallback. The two new Rust tests passed with the other 702 i686
tests. The full crate Clippy run stopped on the existing modulo expression
in hold_keys.rs at line 96.

The second build's local resource patch has SHA-256
`4d416accfca2eb98bfce92122efecf752113cdc04f7dafb930064d5d811290d6`.
The regular server recorded 113 valid uploads in match `2fb48d3e`.
To sample the seven-frame landings, a diagnostic server requested uploads
every 150 ms in match `3b36e4da`. Both clients used the same branch executable,
game data and resources as the regular match. The local server change is
confined to the recording setup.

| Upload time (ms) | Reporting player | Character | Sprint takeoff | Saved landing |
|---:|---:|---:|---|---|
| 36550 | 0 | 0 | forward | sprint |
| 40350 | 0 | 0 | forward | run |
| 44300 | 0 | 0 | forward | stop |
| 100150 | 0 | 1 | forward | stop |
| 105050 | 0 | 1 | forward-left | stop |
| 109500 | 0 | 1 | forward-right | stop |
| 128700 | 0 | 1 | forward | sprint |

The recordings keep the interval callback flags as well as the choice. On
the first sprint landing the finished flag was clear at 36550 ms and set by
36850 ms. The branch server's world reader checked all 1,286 uploads from the
finished diagnostic match and all 1,644 uploads across the four test recordings.

## Remaining movement differences

The target jump has death and crouch exits followed by ordinary sprint, run
and idle transitions. Retail adds a sprint-after-jump and a run-after-jump
between these states. Retail 0x200406830 uses instant time and weight
interpolators on its outgoing sprint base, while its ordinary sprint at
0x200404c40 uses Gaussian interpolation. The 0.26g sprint at 0x3365d0
uses a linear interpolator. The rifle, pistol and carrier data also have
medical look overlays that the stock 0.26g quick-use path does not select.
