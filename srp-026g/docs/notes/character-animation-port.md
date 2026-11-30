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

The initial adaptation covers the shared roles. Donor-specific landing states,
their callbacks, the extra medical overlays and the two views in a played match
still need verification or integration.

## First local match

Two revision-77 test executables mounted the patch produced by `tools/test-patch`
(SHA-256 `af8291a64d30e5f10fa975c1903114817a917768e54facbf6cb2b64a22b916db`).
The server reported both players synchronized in match `79a21c8c` on Military
Warehouses. Both clients received forward, backward and lateral movement, sprint,
jump, crouch, aim and fire inputs. The first-person rifle and hands rendered and
the ammunition counter decreased. The server kept checked worlds from both
participants. The recording is
`private/world-corpus/local/character-animation-test/rec026g_20261130-022509_79a21c8c.srprec`.
The specific selector states reached by these inputs and the poses on the
observer still need separate verification.
