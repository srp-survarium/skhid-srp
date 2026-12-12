# Bundeswehr 35 L backpack

Item 1877 (`srp_mountain_rucksack`) uses the ID reserved for the mountain
rucksack. Versions 1 and 2 were an unshipped prototype. Version 3 uses the
35 L model with the worn canvas, shoulder band and reinforced bottom.

The item and matchmaking levels are both 10. Its 0.5 kg weight and two built-in
bonuses (+1 item slot and +1 pocket capacity) make it a lightweight option.
It starts with zero back armour and gives no extra weight allowance. It has
the same random upgrades as the Novice backpack. It costs 35,000 silver,
requires no faction rank and can drop after a match.

## Rebuild the pack

From the repository root with Python 3 and the private art and pack folders
mounted, choose a fresh output directory and run

```sh
game=private/renders/bundeswehr-pack/game
packs=private/content-packs
python3 srp-026g/scripts/mountain-rucksack/make_pack.py \
    --preview "$game/bw35-preview-7" --novice "$packs/stk2-novice-16" \
    --out "$packs/mountain-rucksack-3"
```

`inputs.sha256` pins the mesh, material and maps in the fitting preview and
the three inputs from the Novice pack (skeleton, bind pose, item template).
The fitting preview used the Novice's slot for testing. The builder gives the
six model files their own path and adds a new item, leaving item 1869 intact.
The canvas bake uses Rob Tuytel's [Book Pattern](https://polyhaven.com/a/book_pattern)
from Poly Haven (CC0).

The lobby portrait in `1877.png` goes in equipment row 17, column 9.
To refresh it from the fitted scene, run Blender 5.1.1 and Python with Pillow

```sh
script=srp-026g/scripts/mountain-rucksack
blender --factory-startup -b "$game/BW35-fitted.blend" --python-exit-code 1 \
    --python "$script/render_icon.py" -- /tmp/bw35-icon.png
PYTHONPATH=srp-026g/scripts/equipment-069 python3 - <<'PY'
from pathlib import Path
from common import equipment046
icon = equipment046().icon(Path('/tmp/bw35-icon.png').read_bytes())
Path('srp-026g/scripts/mountain-rucksack/1877.png').write_bytes(icon)
PY
```
