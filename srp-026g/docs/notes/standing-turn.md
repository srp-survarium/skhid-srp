# Stationary third-person turns

**Revision 79's planted step is gone** (the owner, 2026-12-01, after a day of
live play: "legs movement doesn't follow the body"). The standing layer was
meant to fade out as the player moved, by the controller's velocity (+2C770h).
That field is the fall and slide velocity alone: `step_down` zeroes it on
walkable ground, so it is 0 for a player walking, running or sprinting. Every
upright player on the ground was "standing", and for a second after each
camera turn his boots were held on the turn's foot targets while he ran
(MASLENOK666's Bath match: the right ankle 67 cm in one 25 ms draw while the
capsule moved 3 cm).

What replaced it is MASLENOK666's remark: the stock rig stands behind the
axis the player turns around. Over 781 moving draws of a rifle match the
pelvis is 21 cm behind the middle of the capsule, the chest 24 cm, the head
20 cm (24, 27 and 23 cm standing still), so every turn swung the whole body
around a point in front of it. The body is now drawn and hit 22 cm further
forward (`observer_turn.rs`, `ON_AXIS`), and the legs turn with it as one
rigid pose. The clips agree with the recordings (each evaluated over its
loop, relative to `object_movement`; the rifle set's clips are every weapon's
body): the pelvis is 23.8 cm behind in the standing and crouched idles, 18.5
running forward, 22 to 24.5 backward and sideways, 24.4 sprinting, 26 to 37
in the crouch walks; weighted by how much each is seen, pelvis and chest
together are 22.2 cm behind. After the shift no stance has the pelvis more
than 8 cm in front of the axis (the diagonal sprint 5, the forward run 3.5);
the crouch walks keep it 4 to 15 cm behind, and the diagonal sprint stands
18 cm to the side, which a forward shift does not touch. The camera, the capsule and what a player's own view shows are
where they were; the eased turn of revision 79 stays. What follows is the
record of the revision 79 experiment.

The test character uses the stock 0.26 rifle stance. The front ankle is about
16 cm from the axis of the player. The rear ankle is 53 cm from it. Rotating
the entire pose at mouse speed therefore gives two very different boot speeds.
The experiment uses the original signed input, including full revolutions.

## References

Dirty Bomb Steam build 3461293 ships left and right `Stand_Turn` sequences
in its generic two-handed standing sets. Both end at 90°. The male and female
clips store 19 samples over 0.60 s, the heavy clips 25 over 0.80 s. At quarter
intervals the standard male root crosses 0°, 22.5°, 45°, 67.5° and 90°.
The heavy left turn crosses 0°, 13.3°, 62.1°, 84.2° and 90°. Its right turn
crosses 0°, 25.8°, 69.4°, 89.2° and 90°. On the male left turn the left
foot IK track peaks in height at frame 3 and the right at frame 11
(frame 0 is the first). On a right turn the right peaks at frame 4 and the
left at frame 11. The female right turn has a different lift order. The
contact timing and stance geometry should be evaluated together.

Bodycam Steam build 26975234 includes `ALS_AnimBP` in the
`BodycamAnimationFramework` plugin. `UpdateAimingValues` calls `RInterpTo`.
`TurnInPlaceCheck` compares aim/body angle and aim yaw rate and maps the
angle to a delay. `TurnInPlace` uses normalized yaw to select from distinct
left/right 90° and 180° clips. This establishes how those blueprint functions
select a turn. Runtime overrides and the multiplayer tick rate remain unmeasured.

## Solvers compared on the Survarium skeleton

| Solver | How it moves | Result in the trial |
| --- | --- | --- |
| Rigid yaw, merged baseline | Rotate the authored pose around the player origin on the signed observer curve. | Keeps the rifle grip. Both boots and the head travel on circles. |
| Lower-spine correction | Tilt the lower back and move the chest along the line between the head's ending positions. | Shortens the lateral head excursion without moving the rifle relative to the hands. Both boots still slide. |
| Delayed planted step | Turn the upper body while both boots stay down. When aim settles, transfer the boots sequentially with two-link leg IK. | Preserves the 94° quick look. The original shortest-angle implementation changed head position by about 23 cm in 1 ms during the 360° trial. |
| Repeated Dirty Bomb-style quarter turns | Divide the signed turn into strides of up to 90° with one support foot. | Completes a continuous 360° sweep. Packing four transfers into one 175 ms impulse produced a peak boot speed of 41 m/s in the offline test. |
| Quarter- and half-turn families | Blend out the quick-look stance for a large turn, then use a larger step. | Directable for a known gesture, including a signed 360°. Its script receives the gesture's total extent at the start. |
| Continuous swivel and delayed steps | Keep signed input. Let the feet swivel once a flick exceeds the torso's working range, then settle each boot at its own rate. | Causal, including on an early reversal. The native root-centred version still took the rear boot around the full radius on an extreme flick. |
| Moving pivot between the boots | Use the same signed transfer, move its pivot along the chord between its starting and ending positions, and solve the legs at stock lengths. Retain the current lift and pivot offset across an interruption. | The native trial reduced peak boot speed on large turns and preserved both planted boots on an isolated 94° out-and-back. |

The playable implementation adds a bounded horizontal hip shift to the moving
pivot. The hips share the movement when correcting the head would otherwise
require a large bend at the lower spine. The ordinary step lasts
600 ms. Larger angles shorten the delay and increase the time allowed for
the fast swivel. The controller samples its state at the player's draw or
damage time. A snapshot can restore a transfer after its yaw input has left
the 225 ms bullet history. Movement, crouching and jumping select the authored
locomotion pose as the standing correction loses weight.

## Native comparison

The replay sends each direction of 30°, 60°, 94°, 135°, 180° and 360°.
It also sends twelve successive 30° inputs at 50 ms intervals and an isolated
94° input reversed 250 ms later. The table gives peak rear-ankle speed,
measured between consecutive game draws. The first number in each cell is
the left turn, the second is the right turn.

| Input | Root-centred transfer | Moving pivot | Moving pivot with hip weight transfer |
| --- | ---: | ---: | ---: |
| 360° in one input | 14.89 / 16.97 m/s | 9.85 / 12.03 m/s | 9.85 / 12.01 m/s |
| 360° in twelve inputs | 6.35 / 8.45 m/s | 5.04 / 7.28 m/s | 5.04 / 7.24 m/s |

In the weighted replay, both boots stayed planted for the isolated 94° quick
return. The measured horizontal excursion rounded to 0.00 cm. The head and
both boots completed the signed spins within 0.1° of 360°. At all 32 times
shared by the final render and damage traces, positions agreed to 0.001 mm
for the head, hips, both knees and both ankles. The six-panel previews skin
the stock mesh with the 69 joint matrices captured from the game.

On a held 94° left turn, the left and right boots reached peak lift at
388 and 685 ms from the input. On a right turn, the right and left boots
peaked at 451 and 755 ms. After subtracting the 270 ms glance delay,
the first lift peaks at 118 / 181 ms and the second at 415 / 485 ms.
Dirty Bomb's standard male clip peaks at 100 / 133 ms and 367 / 367 ms
respectively. Both controllers lead with the boot on the turning side.
Survarium gives its rear boot more time to cross the longer arc of this stance.

These figures use the centre of the stock head hit sphere. Each replay was
resampled at equal 22 ms intervals to compare head travel across different
draw times. A velocity change is the difference of the velocity vectors on
two consecutive intervals.

| Input | Peak head travel, moving pivot (left / right) | With hip weight transfer |
| --- | ---: | ---: |
| 180° in one input | 4.91 / 9.25 cm | 3.59 / 7.84 cm |
| 360° in one input | 11.49 / 18.69 cm | 8.10 / 14.63 cm |
| 360° in twelve inputs | 3.76 / 5.39 cm | 3.40 / 4.09 cm |

On the single-input 360°, peak head velocity change fell from 5.58 / 8.30
to 4.21 / 6.93 m/s. The right spin remains the quicker case on the stock
asymmetric stance. The match still advances every 50 ms. The render evaluates
the trajectory on each draw. Shots use a separate between-tick reconstruction. Matching the two poses at
a shared timestamp establishes endpoint agreement.

## Collision-pose sampling experiment

On the weighted replay, take the two damage poses 50 ms apart. Choose the
draw nearest their midpoint, within 7 ms of it, as a third reference pose.
Predict every other draw in the interval twice, using the endpoint pair and
then the pair bracketing the draw with the extra sample available. Both
predictions use the measured head heading at the query time. The table shows
maximum distances between predicted and observed joint origins in centimetres.
The ankle value takes the worse of the two boots.

| Input | Held-out draws | Head, two / three samples | Ankle, two / three samples |
| --- | ---: | ---: | ---: |
| 30°–94° held turns | 369 | 0.93 / 0.63 | 3.20 / 3.02 |
| 135°–180° held turns | 255 | 2.58 / 1.56 | 5.66 / 4.04 |
| 360° single input | 132 | 4.45 / 2.19 | 10.30 / 7.46 |
| 360° sweep | 181 | 1.64 / 0.87 | 3.15 / 1.74 |
| 94° quick return | 62 | 1.15 / 0.80 | 3.15 / 3.09 |

This measures the effect of an extra observed pose in postprocessing. A
runtime trial would need to obtain that pose from the simulation thread and
measure CPU cost and shot results. The playable build uses the existing
between-tick bullet query.

For a three-rate comparison on identical held-outs, also choose the draws
nearest one-third and two-thirds of each tick. Exclude all reference draws
from scoring, including the midpoint. This leaves 552 draws. On the 75
single-input spin holdouts, peak head-joint error at nominal 20 / 40 / 60 Hz
was 2.99 / 1.25 / 1.25 cm. On the 98 swept-spin holdouts it was
1.28 / 0.65 / 0.65 cm. Some selected reference draws coincide at the two
higher rates. This capture resolves the improvement from adding a sample.
Comparing exact 40 Hz and 60 Hz would require separately evaluated poses.

## Knee motion near extension

The fine-angle check starts with an actual resting rifle pose from the
replay and holds the authored pose fixed to isolate the solver. It evaluates
the Rust turn, foot-target and leg functions at 1 ms intervals, for every
integer input from −360° to +360°. Each turn is tested alone and with its
opposite input applied 50, 175, 250 or 450 ms later. The table gives the
largest displacement of either knee between consecutive samples, across all
721 angles. These are offline joint measurements.

| Reversal delay | Moving pivot with hip transfer | With the revised knee |
| --- | ---: | ---: |
| Held | 4.16 cm | 1.02 cm |
| 50 ms | 1.10 cm | 1.05 cm |
| 175 ms | 4.73 cm | 1.85 cm |
| 250 ms | 5.28 cm | 1.02 cm |
| 450 ms | 6.79 cm | 1.07 cm |

The original projection became unstable when the ankle approached the line
of the thigh. The refined solver transports the original knee plane along
the change in thigh-to-ankle direction. As a leg approaches full extension,
the pelvis allows a little more bend, and the ankle approaches the reachable
limit gradually. The transition starts within 2.4% of the combined thigh
and shin length, capped at half the original leg's spare reach. The authored
lengths are maintained throughout. A regression test crosses the thigh axis
and the extension limit with submillimetre movements of the ankle target.

Two additional native replays applied identical inputs to the weighted and
refined clients. The table takes the larger displacement of the two knee
joints over any 12 ms interval, from 25 ms before to 470 ms after the
reversal. Positions are in player-relative world axes and interpolated to
equal time intervals. The left/right order follows the on-screen turn.

| Reversed input | When reversed | Original knee, left / right | Refined knee, left / right |
| --- | ---: | ---: | ---: |
| 113° | 250 ms | 3.60 / 2.80 cm | 1.20 / 1.76 cm |
| 148° | 175 ms | 4.59 / 3.62 cm | 2.50 / 3.47 cm |
| 356° | 450 ms | 26.43 / 9.01 cm | 10.13 / 6.26 cm |

On the 356° left reversal, peak change in knee velocity over adjacent 12 ms
intervals fell from 22.77 to 5.84 m/s. On the right it fell from 5.63 to
2.86 m/s. In the primary angle sweep the new build still completed both spins
and kept both boots planted on the 94° glance. All six joint origins agreed
at the 29 timestamps shared by drawing and damage evaluation. Repeating the
extra collision-sample experiment on its single-input spins (146 held-out
draws) reduced peak head-joint error from 4.55 to 2.05 cm and ankle error
from 8.53 to 4.51 cm. Runtime collision sampling remains at 20 Hz.
