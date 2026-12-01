# Stationary third-person turns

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
