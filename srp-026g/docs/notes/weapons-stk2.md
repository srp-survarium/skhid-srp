# AK-74 Tactical and AK-74 Tactical Carbine

Right-click the Tactical in the lobby and choose **Switch to carbine**.
**Switch to full length** reverses it. Both choices go through the
[RPD's form switch](visor-switch.md). One inventory item keeps its condition,
rolls, attachments and kit references. The shop and the drop pool offer only
the Tactical (2296). The Carbine (2297) points back to it through `srp_form`.

## How the game data fits together

* `weapons-stk2-items-1.json` adds both entries before `items.tsv` supplies
  the form link. Each gets the AK-74M's two ammo choices and 36 modules.
  Its exclusive appearance 3269 belongs to the AK-74M alone.
* `weapons-stk2-config-1.json` copies the final AK-74M config after the
  balance, animation, hand event and sound edits. This keeps both forms
  on the same timings and shooter and observer sound mixes. Moving the
  copies earlier could lose the separate tactical and empty reloads.
  Each form has its own model, module record, view, text and icons.
  The Carbine's drop weight is zero. Both have the AK-74M's gameplay stats.
* The donor is the corrected `weapons-stk2@2` from PR #2353 (036ce08791).
  Its models use the AK-74M skeleton and bind pose. The pack builder checks
  both byte for byte. It keeps the cooked materials, textures and lobby
  cells in `weapons-stk2@4`. The masks are `weapons-stk2-camo@1`.
  `donor.py`, `icons.py` and `camo.tsv` describe the original asset conversion.
* `scripts/weapons-stk2/build.py` builds whole and bare bodies and the
  rigid parts from the same donor triangles. `guns.json` describes the
  mesh regions and attachment positions. The short body's light stays
  on it. A mounted optic replaces the original sight mesh. Only optics
  that need a rail get the separate carrier. A replacement muzzle hides
  the original tip. Each model retains its own eye line.
* `modules.py` extends the version 4 table using the AK-74M's fit and pose
  spans. Its sidecar is checked against those fits. The decal pack replaces
  only the skinned surfaces with their unwrapped versions. Keep this step
  after the RPD and paint additions when rebuilding the shared packs.
* The lobby cells are [11, 6] and [12, 6]. HUD and lobby kill-feed icons
  100 and 101 use the same silhouettes.

## Rebuilding the private packs

From the repository root, with NumPy, SciPy, Pillow and the existing
`weapon-decal-uv` unwrap tool, the original build used the following inputs.
Use fresh output versions when rebuilding. Existing versions are refused.
Keep the input packs, the modules sidecar and the destinations on one
filesystem so unchanged files can be hard-linked.

```sh
python3 -I srp-026g/scripts/weapons-stk2/build.py \
  --packs "$SKHID_PACKS_DIR" --modules 51 55 --decal-uv 34 36 --assets 4 \
  --unwrap "$HOME/.cache/weapon-own-camo-all/bin/unwrap-weapon"
```

Record the printed versions and hashes in `release/content.tsv`.
Use `tools/check` with the individual names `weapon-modules-fits`,
`weapon-modules-table`, `weapon-iron-sights`, `weapon-decal-uv`,
`content-edit`, `localization` and `weapon-kit`. The table test resolves
every combination including empty slots, 19 × 12 × 8 per form.

## Checking a local content build

This change needs the composed tables and atlas. Use
`release/build-content <local-number> --slow --out <folder>` for local tests.
Check the mounted archives in load order, including that local patch last.
The following example assumes the base through 96 and patches 97 and 98.
The account example uses only memory.

```sh
python3 -I srp-026g/scripts/weapons-stk2/verify.py \
  --tool srp-026g/target/release/srp-game-data --db "$archives/resources.db.base_96" \
  --patch "$archives/resources.db.patch_97" --patch "$archives/resources.db.patch_98" \
  --patch "$patch" --ffmpeg ffmpeg --contacts "$work/refs"
python3 -I srp-026g/scripts/weapons-stk2/contacts.py "$work/refs" \
  "$SKHID_PACKS_DIR/weapon-modules-55/files" > "$work/contacts.tsv"
tools/dev cargo run --manifest-path srp-026g/Cargo.toml -p session \
  --example check-weapon-forms -- "$folder/server-game-data.db"
```

The contact scan samples the HUD hands during idle, aim, draw, hide, fire
and both reloads. Values estimate how far a hand vertex lies behind a nearby
surface in millimetres. Use the AK-74M columns for comparison. This can flag
a displaced rig but cannot prove there is no clipping.

In a local game, check both form directions with the same item in two kits.
Compare the lobby preview, HUD, observer view and kill feed. Check the reload
sound cues against the moving parts with both reloads, with and without a
grip, and listen from a second client indoors and outside.
