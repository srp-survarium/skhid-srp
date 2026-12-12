"""Pack Small Change on both NeoStead 2000 bodies, keeping the shared normal and Fresnel maps."""

import argparse
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import painted  # noqa: E402


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("maps", "packs", "stock", "base-19"):
        parser.add_argument("--" + name, type=Path, required=True)
    parser.add_argument("--game-data", default="srp-game-data")
    painted.options(parser)
    parser.set_defaults(modules=(37, 38), decal_uv=(21, 22), own_camo=17)
    args = parser.parse_args()
    row = next(r for r in painted.camo.rows() if r["body"] == "neostead_reshta")
    material = painted.Material("reshtam2", args.maps / "reshtam2", ("", "_smap"))
    painted.build(
        args,
        [(row, {"weapons/shotguns/neostead/neostead": material})],
        "Small Change (NeoStead 2000, scripts/weapon-own-camo/neostead_reshta)",
        bases=[args.base_19],
    )


if __name__ == "__main__":
    main()
