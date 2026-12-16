# STK2 lobby squat

`lobby-rest-stk2@1` adds three full-body animation pairs under
`animations/single/human/camp/`. Each pair has a native 0.26g
`.b-spline` and the lobby character's `.bones_names`.

| Clip | Playback at 30 fps |
| --- | --- |
| `sit_ground_foot_in` | Lower from the standing pose over 60 frames |
| `sit_ground_foot_idle` | Loop 50 frames of small breathing and hand movements |
| `sit_ground_foot_out` | Rise over 60 frames to the standing pose |

These are the STK2 2011 camp animations for resting on the feet. The
five-minute timer, item visibility and equipment changes belong to the
lobby client. The clips release both hand IK solvers and both hand
correctors on frame 1. This is the first knot after the 0.26g event
iterator's wrap point.

## Retargeting

The STK2 clip has 62 tracks of nine channels each. The 0.26g character
has 70 bones, faces the opposite direction and uses different limb
lengths and joint axes. `make_pack.py` samples the original cubic splines
at 30 fps. It transfers rotations in the two characters' bind poses,
matches the elbow hinge and palm axes, and keeps the 0.26g bone lengths.
The left arm swings slightly forward where the gloves cross.

The STK2 character starts with a long stride. The lobby version starts and
ends at the stock `idle_wpn_loby` pose. The two steps keep the timing of
the source, with the toe anchors moved to fit the narrower lobby stance.
The legs share the bend between the two 0.26g knee joints. The character's
hips move back as they settle into the squat. The source poses blend into
the first loop frame before the feet are placed. Each joint curve has
zero slope at its endpoints.

## Rebuild and verify

Run these commands from the worktree root. Use the stock 0.26g
`resources.db` for `STOCK` and the STK2 `xr2-dsgn/resources/exported`
directory for `STK2`. The standing pose and rig come from the same
`private/idle-poses-069/base` extraction as
[the mixed lobby idles](../lobby-idles/README.md#rebuild).

The private source directory contains five STK2 exports plus a stock
boot model used only by the floor check. To populate it from scratch,
run the following with `srp-game-data` available.

```bash
private=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")/private
work="$private/lobby-rest"
boot=models/character/human/scavengers/scavengers_03_boot.skinned_model/render
srp-game-data get --db "$STOCK" --out "$work" \
    "$boot/bind_pose" "$boot/scavengers_03_boot_s/converted_model"
(
    cd "$STK2"
    cp --parents animations/skeletons/neutral_01.skeleton \
        animations/single/human/camp/sit_ground_foot_{in,idle,out}.clip \
        models/character/human/neutral/neutral_01/neutral_01.skinned_model "$work"
)
```

Build with Python and NumPy into an empty folder.

```bash
python3 -I srp-026g/scripts/lobby-rest/make_pack.py \
    --base "$private/idle-poses-069/base" --donor "$work" \
    --out "$private/content-packs/lobby-rest-stk2-1"
tools/check lobby-rest
```

The check rebuilds the pack and compares its digest to `release/content.tsv`.
It runs the cooked hand events through the 0.26g iterator in Unicorn
using `private/function-map/inputs/026g/survarium.exe`. At quarter-frame
intervals it checks the transforms, hand clearance and floor contact
of the skinned scavenger boots. This covers the reference outfit. Other
outfits and the live transitions need an in-game check.
