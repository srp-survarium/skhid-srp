# What is done to the bones after the pose

Part A7 of [PLAN-RUST-ENGINE.md](../PLAN-RUST-ENGINE.md): patches 570 (hands), 571 (fingers) and 572 (legs). The rules are in
`crates/animation/src/ik/`, the game's memory in `rust/patches/src/vostok/ik.rs`. The executable is 0.26g at image base
0x10000.

## Where it stands in a frame

`update_bones_matrices` 0x2FF600 (what a gun is to who holds it, its vtable's +10h through 0x2956E0) makes a player's bones:

1. the gun's bones against its model (0x39F750), the user's against their parents (`pose.against_parents`);
2. the user's `Weapon` bone turned half round about its y (0x293AE0);
3. for the picture alone (bit 1 of who reads them, 0x2FF742) and with the console's `ik_on_hands` (on in startup.cfg):
   `process_hands_ik` 0x2959D0. In the first person with an aimed gun it writes the `Weapon` bone anew, with our hooks of the
   eye and the hip's place in it (`hands_ik.*`: patches 172, 219, 161), and ends in **the hands** (0x3930B0);
4. with `ik_on_legs`: **the legs** (0x38DE30). Off in startup.cfg;
5. for the picture alone: **the fingers** (`correct_fingers` 0x298630);
6. all of them joined (`pose.joined`).

The callers are `player::mt_draw` 0x2474A0, on the thread its draw job is on, one body a job, and for a figure that stands
about with a gun `object_skeleton_visual` 0x292620, which asks 0x3930B0 and 0x390900 itself. Who asks for the bones a bullet hits
(bit 2) gets neither hands nor fingers, and no single bone (0x391A20) has them: **nothing here reaches a hit, a shot or a
world that is sent.** Which target each hand is told and since when is saved in the second writer, what a game keeps for itself
beside a world (`outside_a_world.md`), and in no upload.

## Boundary

| Functions | Who calls them |
|---|---|
| `hand_to_weapon_ik_solver`: a hand's constructor 0x392860, `set_user_skeleton` 0x3928B0, `set_weapon_skeleton` 0x392910, `set_weapon_locators` 0x392AE0 | the gun's cook, `set_user` 0x2985D0, `subscribe_on_client_animation_events` 0x295983, `weapon::activate` 0x244644 (every held gun at every world load), a victory item 0x246AB5; the figure 0x291F4E..0x291F7F |
| `set_target` 0x392CE0, `on_ik_event` 0x392D90 | `release_left_hand` 0x298680 (the sprint and the jump of a gun for one hand); the clips' `left_hand_ik` and `right_hand_ik` 0x2959A0, 0x2923A8 |
| `process` 0x3930B0, with 0x392E30, 0x3931A0, 0x393A80 behind it | above |
| `serialize` 0x393AF0, `deserialize` 0x393C20 | 0x295B6D; 0x295BA6, 0x2988C8 |
| `fingers_to_weapon_corrector`: 0x390210, `set_user_skeleton` 0x390470, `set_weapon_model` 0x390620 (0x390560 behind it) | the same places; `load_weapon` 0x243BB6 |
| `set_target` 0x390B50, `on_event` 0x390AC0 | as the hands'; `left_hand_corrector`, `right_hand_corrector` 0x298840, 0x2923D8 |
| `tick` 0x390900 (0x390820, 0x390890, 0x390A50, 0x390240 behind it), `correct_fingers` 0x298630 | above |
| `serialize` 0x390C30, `deserialize` 0x390D20 | 0x29888D, 0x2988D3 |
| `legs_ik_solver` 0x38DCF0..0x39008C with `leg_params` | the constructor 0x2FEBE9, the clips' heels and toes 0x2FED40, and four places behind `ik_on_legs` |

| Reads and writes | |
|---|---|
| A hand (33Ch, two at the solver's start) | what it goes to +330h, came from +334h, is there at +320h, takes +338h; its bone +324h, the gun's bone that leads it +32Ch; its places on the gun +0 (a 64h record a grip: name, matrix +20h, bone +60h). Also written by `rust/patches/src/attachments.rs` (a grip's place) and `lobby_idle.rs` (what a preview's hands do) |
| The solver after them | the gun's bone in its user +678h, the user's skeleton +67Ch, the gun's +680h |
| A hand's fingers (130Ch) | four sets of fifteen matrices +0, the joints' places in the pose +12C0h, there at +12FCh, takes +1300h, does +1304h, did +1308h |
| The corrector after them | the gun's model instance +2618h, with a reference. Whose view it is (+261Ch) nobody asks any more |

Hooks that went: `ik_solver.set_weapon_locators` (patch 408), `fixed_string.createf` (226), `attachments.fingers_view` (161). The
cut is each function's start; nothing native is called back but the release of a model.

The pace of a change (300 ms, or 100 for a quick one) was four console variables, `hands_ik_long_transition_time_ms` and its
like. startup.cfg sets them to what they are at first, so they are constants.

## Skipping it for a body far away

One entry each, and nothing is kept from one frame to the next:

- `hand_ik.placed` (patch 570) and `finger_ik.corrected` (571; a figure's is `finger_ik.placed`) are functions of the pose, the
  gun's bones, the moment and what the clips have told. The marks of the clips are told by the animation's tick, not by the
  draw, so they arrive whether a body is drawn or not.
- **A frame without the hands** leaves both arms as the clips have them. Rifles share the AK's clips: with an AK-74 in hand the
  hands are 1 mm from where the gun has them, with an A-545 6 and 21 mm, an ASh-12 68 and 13, an AEK-919K 33 and 130 (the left
  and the right, over 243 moments of the AK's clips).
- **A frame without the fingers** leaves them as the clips have them.
- The next frame with them is the same as if none had been left out, in the middle of a change too.
- Either can go without the other. The gun does not move by them.

**What costs more than both**: thirty of the pose's 69 bones are finger joints, and while a hand's fingers are at a set
(`Change::stage` is `Stage::At(Around(_))` and the set is there), which every held gun's are nearly always, `finger_ik` writes
over its fifteen without reading them. A pose for the picture need not mix those at all. Not built here: `pose.against_parents`
is asked with the gun's `user_animations` two frames up, whose `fingers()` say it.

## The legs

The original puts the feet on the ground by sweeps through the physics world from the thread that draws. No game runs it:
startup.cfg has `ik_on_legs off`. With it on, a game writes the solver into every world it saves, the sent ones too
(0x2FF941, 0x295B42), and reads it from every world it gets (0x2FF983), where nobody else has it: `srp-validate`'s `Portable`
refuses such a world. So it is not ported but gone, and the console's switch does nothing. Feet on uneven ground would be a new
thing to design, for the picture alone and with nothing saved.
