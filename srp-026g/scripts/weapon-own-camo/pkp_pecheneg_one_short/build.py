"""Pack One Short and draw its inventory icons with the PKP pose from base patch 19."""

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
    parser.set_defaults(modules=(35, 36), decal_uv=(19, 20), own_camo=15)
    args = parser.parse_args()
    row = next(r for r in painted.camo.rows() if r["body"] == "pkp_pecheneg_one_short")
    materials = {
        f"weapons/lmg/pkp_pecheneg/pkp_pecheneg_uv{i}": painted.Material(
            f"kilka_odeska_uv{i}", args.maps / f"pkp_pecheneg_uv{i}"
        )
        for i in (1, 2)
    }
    painted.build(
        args, [(row, materials)],
        "One Short (PKP, scripts/weapon-own-camo/pkp_pecheneg_one_short)",
        bases=[args.base_19],
    )


if __name__ == "__main__":
    main()
