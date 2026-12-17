# White Falcon

An AK-74 skin study for the 16 Skhid v100 models. The portrait and falcon meet
on the largest uninterrupted panel. The brocade, feathers and narrow gold and
turquoise borders carry across the other panels. The two illustrations were
generated for this skin from the owner's reference `1790789259317-1.jpg`.

## Build and preview

Run from the repository root with a C++17 compiler and Python with NumPy,
SciPy and Pillow with DDS support. The two source packs are
`weapon-modules-77` and `weapons-stk2-14`.

```sh
art=srp-026g/scripts/weapon-own-camo/ak74_white_falcon
python3 "$art/bake.py" "$SKHID_PACKS_DIR" "$out" --preview all
```

Set `out` to an output directory. The five material pages under `$out/maps`
each have colour, smoothness and Fresnel maps. The renderer reads the
compressed DDS files back and uses the original geometry and normal maps.
The second UV layout on page 6 comes from the alternate model. Use
`--preview ak74_tactical` for one model or omit it to build just the maps.
After a full bake, `--pages 6` rebuilds only that page.

For a **local visual preview only**, use a dedicated test setup on v100.
This overrides the unpainted appearance of all 16 variants in that setup.
It does not register a separate inventory item or change server data.

```bash
inputs=()
for file in "$out"/maps/ak74_tactical_*.dds; do
    inputs+=("$file=textures/weapons/ak74_tactical/${file##*/}")
done
tools/test-patch "$setup" "${inputs[@]}" --name white-falcon
```

Keep these overrides out of release content. A selectable appearance needs
its own material names and must preserve the active model when a player
changes the configuration.
