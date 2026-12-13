"""Add the six reviewed plates as one batch of appearances."""

import argparse
from pathlib import Path
import sys

import bake

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import painted  # noqa: E402

# Keep the byte lengths of material and texture paths in the binary settings.
# The shared atlas on the AK-12 must stay local to the new appearance too.
PREFIXES = {
    "ak_12": "roots",
    "ak_74m": "branch",
    "scar_h": "ravens",
    "svd": "flx",
    "svu": "sun",
    "pkp_pecheneg": "soul_crossed",
    "vssk": "tide",
}


def paints(maps, files):
    rows = {r["body"]: r for r in painted.camo.rows()}
    for model, draw, _ in bake.DESIGNS:
        row = rows[f"ravens_{model}_{draw.__name__}"]
        assert row["weapon"] == model
        specs = {}
        for p in bake.materials(files, model):
            stem = p.material.rsplit("/", 1)[1]
            prefix = next(k for k in PREFIXES if stem == k or stem.startswith(k + "_"))
            name = PREFIXES[prefix] + stem[len(prefix) :]
            # This model's material begins svu_ but its texture begins svu_a_.
            texture = Path(p.maps[0]).name
            texname = "ember" + texture[len("svu_a") :] if model == "svu_a" else name
            specs[p.material] = painted.Material(
                name, maps / model / "textures" / p.maps[0], ("", "_smap"), texture_name=texname
            )
        yield row, specs


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("maps", "packs", "stock", "base-19"):
        parser.add_argument("--" + name, required=True, type=Path)
    parser.add_argument("--game-data", default="srp-game-data")
    painted.options(parser)
    parser.set_defaults(modules=(36, 37), decal_uv=(20, 21), own_camo=16)
    args = parser.parse_args()
    batch = list(paints(args.maps, args.packs / "weapon-modules-36/files"))
    painted.build(
        args,
        batch,
        "Ravens and First Tide (3378-3383, scripts/weapon-own-camo/ravens)",
        bases=[args.base_19],
        ports=[args.packs / name for name in ("weapons-031-13", "weapons-046-13")],
    )
