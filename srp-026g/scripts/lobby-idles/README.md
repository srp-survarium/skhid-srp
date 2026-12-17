# Mixed lobby idles

The preview still picks from nine rifle slots, four pistol slots or two heavy
slots. Keeping these counts avoids adding records to item configs already at
the 0.26g reader's limit. Every selection begins in a still pose.
The two original rifle stills last 400 and 450 frames (13⅓ and 15 seconds).
Other selections pause for 10 seconds, or 8 seconds for the heavy pair.
The two stills and the extra copy of `loby_5` give three new motions their
own slots. The other six rifle and four
pistol slots each play one motion from each build. Which plays first varies by
slot. The heavy pair already has the same motion in both builds.

`make_pack.py` checks the two bone orders, keeps the 0.26g name files and
writes its 16-byte event headers. Each imported motion gets 20 frames on
either side to ease into and out of the gesture. A triple knot joins the cubic
curves at each boundary. The original timing inside each motion stays intact.
The four copies of `loby_6` share their curves so the lobby can carry a pose
across a kit change. Each retains its own hand events.

Version 5 uses the 0.26g foot positions throughout both transitions.
Matching only the right ankle used to put the left ankle 46 mm forward
and 45 mm out in the 0.69d rifle stance. `stance.py` measures each
ankle's motion from the first donor frame, applies that displacement
to the original stance and solves the two knee pivots and shoe orientation
on every frame. The pelvis, carried prop and item move together. The check
bounds ankle and toe movement during each transition to 2 mm and compares
the size and timing of actual steps with the source at 30 Hz.

Mixed clips start their hand channels at frame 1 as in 0.69d. At frame 0
the 0.26g event iterator (0x3B4400, node +50h zero) can wrap a consumed
knot to the end of the clip before looking at later knots in that channel.
In the first test pack the left wrist followed the item through the body.
For example, the iterator skipped straight from 0 to 750 in the first
rifle slot. With the 400-frame pause it visits 1, 478, 479, 774 and 775 before
the end. The check runs the iterator in Unicorn with the cooked event
times and checks which channels actually fire.

The right index needs two edits. With the finger corrector off, the character
uses the clip's joint rotations. In the first two new pistol motions the wrist
turns during the release, so the first joint follows the changing wrist basis.
With correction on, event 8 selects the model's lobby locators. The selector at
0x390560 falls back to the idle set if it cannot find the lobby wrist. Of the
436 bodies in weapon-modules@51, 372 need a copy of the complete right-hand
set under lobby names. The other 64 already have it. Only the three lobby index
transforms change pose. The match locators stay intact.

The first version used a common direction for every index finger. On
the RPD the fingertip floated clear of the model. The new fit skins the
stock scavengers_03 glove and bends the three joints together until the
pad meets the near surface with about 1 mm of compression. Each body
gets its own solve. Bone lengths stay fixed. Glove shapes vary, so one
pose per body is a compromise for thin and padded gloves.

Version 3 keeps the contact fit and reduces the curl at the two outer
joints. The RPD's combined bend goes from 45.6 to 23.5 degrees. The
contact search adjusts the base joint to put the pad back on the surface.
The check measures the two local joint angles independently of the wrist
and verifies the fit after the model data has been serialized.

## Rebuild

Run from the repository root with Python and NumPy. The check uses two small
extractions kept in the main checkout's `private/idle-poses-069`. To recreate
them, use the stock 0.26g archive and the `base` rows of `release/content.tsv`
in order, plus the 0.69d donor. The commands below assume `STOCK`, `PATCHES`
and `DONOR` point to the stock db, the base patch directory and the donor db
or split descriptor. Use a resource-porter build with split support for a split
donor.

```bash
private=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")/private
work="$private/idle-poses-069"
script=srp-026g/scripts/lobby-idles/make_pack.py
mkdir -p "$work"
python3 -I "$script" --paths > "$work/paths-026"
layers=(--db "$STOCK")
while read -r patch; do
    layers+=(--patch "$PATCHES/$patch")
done < <(awk -F '\t' '$1=="base" {print $2}' release/content.tsv)
srp-game-data get "${layers[@]}" --out "$work/base" --paths "$work/paths-026"
vostok-port extract-bundle --db "$DONOR" \
    --prefix animations/single/weapons/base/player/3rd_view/lobby \
    --output "$work/donor069"
```

Build into an empty folder. Each replacement pins its input hash. The pack
manifest also records a digest of every output in operation order.

```bash
python3 -I "$script" --base "$work/base" --donor "$work/donor069/overlay" \
    --modules "$private/content-packs/weapon-modules-51" \
    --out "$private/content-packs/lobby-idles-069-5"
tools/check lobby-idles
```

A weapon-modules version whose bodies change is met by a version over the last
(`OVER` in make_pack.py): each body replacement whose input changed is made again
from the new input, each body OVER names is made as every body is, every other
replacement is the earlier version's. Version 6, for weapon-modules@82 (the PPSh on
0.69d0's rig and its event paint's new bodies):

```bash
python3 -I "$script" --over "$private/content-packs/lobby-idles-069-5" --base "$work/base" \
    --modules "$private/content-packs/weapon-modules-82" --version 6 \
    --out "$private/content-packs/lobby-idles-069-6"
```

The check rebuilds the pack, checks its manifest hash and evaluates the
transitions on the scavenger rig. It also checks the event values, shared
motions, extension of the finger and preservation of the original model
records. It checks contact with the actual skinned vertices of the
scavengers_03 glove. A local test that includes the ten models touched by
`sight-alignment-1.json` needs those edits applied over the new model files
before passing the composed files to `tools/test-patch`. A regular content
build applies that list after the packs.
