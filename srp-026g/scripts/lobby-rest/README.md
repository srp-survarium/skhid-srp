# STK2 lobby squat

`lobby-rest-stk2@5` adds ten full-body clips under
`animations/single/human/camp/`. Each clip has a native 0.26g
`.b-spline` and the lobby character's `.bones_names`.

| Clip after `sit_ground_foot_` | Playback at 30 fps |
| --- | --- |
| `in`, `in_heavy` | Put away the long item over 40 frames, then lower for 60 |
| `in_side` | Move the sidearm to the hip over 24 frames, then lower for 60 |
| `in_empty` | Lower for 60 frames with the arms free |
| `idle`, `idle_side` | Loop 50 frames of small breathing and hand movements |
| `out_empty` | Rise for 60 frames |
| `out_side` | Rise for 60 frames, then draw from the hip over 24 |
| `out`, `out_heavy` | Rise for 60 frames, then bring the long item around over 41 |

Every transition holds its final pose for a further 24 frames. The client
selects the next clip at the start of this hold, leaving the mixer time to
finish its 0.3 s fade before the old clip can loop. The [lobby client](../../docs/notes/lobby-dress.md#resting-after-five-minutes-patch-282)
chooses the entrance and exit independently based on what is in hand.

## Switch motion

The third-person 0.26g `hide` and `show` tracks are additive over
`on_site_idle`. The conversion moves them to the taller lobby stance and
retains its planted feet. A two-handed item moves directly from the low
lobby carry to the upright part of the stock arc, skipping the initial
aimed stance. The heavy list has its own lower starting and finishing
pose. The hand cues release one hand at a time and finish the draw with
the targets of the corresponding lobby idle. The one-handed variant uses the hip
portion of the TT-33 switch and keeps the prop attached to the right
wrist. Its left arm stays relaxed. The empty-handed variant starts from
the unarmed `idle_lobby` stance and skips the switch in both directions.

The support arm follows a curve through the bent-elbow pose from the
switch to the relaxed arm. The conversion smooths the rotations and
prop travel together, pins both endpoints, and keeps the prop's offset
from the carrying wrist until release. This prevents a second reach
across the chest when the stock switch lets go.

The clips drive the prop bone for the whole sequence. The anchor is
relative to the chest for long items on the backpack, and to the right
thigh for sidearms. The second loop keeps the sidearm at the hip. The
backpack anchor is shared between outfits, so the gap or overlap can vary
with the depth of the pack.

## Retargeting

The STK2 clip has 62 tracks of nine channels each. The 0.26g character
has 70 bones, faces the opposite direction and uses different limb
lengths and joint axes. `make_pack.py` samples the original cubic splines
at 30 fps. It transfers rotations in the two characters' bind poses,
matches the elbow hinge and palm axes, and keeps the 0.26g bone lengths.
For the torso, head and arms the conversion takes only the relaxed
standing pose, the open-arm balance key from each direction, and the
seated pose. The donor reaches across the body even halfway through the
rise. Using the three keys removes that reach and the backpack shrug
while retaining the original steps, hip motion and seated breathing.
The hands return to the unarmed stance before the draw begins.

The STK2 character starts with a long stride. The two steps keep the timing of
the source, with the toe anchors moved to fit the narrower lobby stance.
The legs share the bend between the two 0.26g knee joints. The character's
hips move back and descend continuously through the two steps. The source poses blend into
the first loop frame before the feet are placed. Each joint curve has
zero slope at its endpoints.

## Rebuild and verify

Run these commands from the worktree root. Use the stock 0.26g
`resources.db` for `STOCK` and the STK2 `xr2-dsgn/resources/exported`
directory for `STK2`. The standing pose and rig come from the same
`private/idle-poses-069/base` extraction as
[the mixed lobby idles](../lobby-idles/README.md#rebuild).

The private source directory contains five STK2 exports, the stock
0.26g switch and standing clips, and a boot model for the floor check. To populate it from scratch,
run the following with `srp-game-data` available.

```bash
private=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")/private
work="$private/lobby-rest"
boot=models/character/human/scavengers/scavengers_03_boot.skinned_model/render
srp-game-data get --db "$STOCK" --out "$work" \
    "$boot/bind_pose" "$boot/scavengers_03_boot_s/converted_model"
site=player/stand/3rd_view/on_site
ak=animations/single/weapons/ak/$site
tt=animations/single/weapons/tt33/$site
srp-game-data get --db "$STOCK" --out "$work/stand" \
    "$ak"/{on_site_idle,hands_only/{hide,show}}.{b-spline,bones_names}
srp-game-data get --db "$STOCK" --out "$work/side" \
    "$tt"/{idle_wpn_loby,hands_only/{hide,show}}.{b-spline,bones_names}
srp-game-data get --db "$STOCK" --out "$work/empty" \
    "$ak"/idle_lobby.{b-spline,bones_names}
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
    --out "$private/content-packs/lobby-rest-stk2-5"
tools/check lobby-rest
```

The check rebuilds the pack and compares its digest to `release/content.tsv`.
It runs the cooked hand events through the 0.26g iterator in Unicorn
using `private/function-map/inputs/026g/survarium.exe`. At quarter-frame
intervals it checks the transforms, prop direction, hand clearance and
floor contact of the skinned scavenger boots. It measures the prop in its parent joint's
coordinates through each camp action and tests the free hands before the
draw. At each quarter-frame offset, it compares consecutive frames of
linear and angular velocity for the shoulders, elbows, wrists and prop.
It also limits sideways reversals while the arms fold. At 480 Hz it
checks hip motion, knee acceleration and shoulder rotations. These tests
cover the reference outfit. Other outfits and the live transitions need
an in-game check.
