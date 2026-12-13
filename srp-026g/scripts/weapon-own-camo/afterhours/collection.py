"""Install the three After Hours designs as separate appearances."""

import argparse
from pathlib import Path
import sys

# Preserve string lengths in binary configs. The atlas order also selects the print masks.
DESIGNS = {
    "rpk": (
        "last_bar",
        {
            "weapons/lmg/rpk_74m/rpk_74m": "lastbar",
            "weapons/lmg/rpk_74m/rpk_74m_buttstock": "lastbar_buttstock",
        },
    ),
    "jackhammer": (
        "route_zero",
        {
            "weapons/shotguns/jackhammer/jackhammer_069": "route_zero_069",
            "weapons/shotguns/jackhammer/jackhammer_magazin_069": "route_zero_magazin_069",
        },
    ),
    "kriss_vector": (
        "on_hold",
        {
            "weapons/smg/kriss_vector/kriss_vector_stock": "hotel_onhold_stock",
            "weapons/smg/kriss_vector/kriss_vector_mag": "hotel_onhold_mag",
            "weapons/smg/kriss_vector/kriss_vector_body": "hotel_onhold_body",
        },
    ),
}


def main():
    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
    import painted

    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("maps", "packs", "stock", "base-19"):
        parser.add_argument("--" + name, type=Path, required=True)
    parser.add_argument("--game-data", default="srp-game-data")
    painted.options(parser)
    parser.set_defaults(modules=(38, 39), decal_uv=(22, 23), own_camo=18)
    args = parser.parse_args()
    rows = {r["body"]: r for r in painted.camo.rows()}
    batch = []
    for model, (title, materials) in DESIGNS.items():
        row = rows[f"afterhours_{model}_{title}"]
        assert row["weapon"] == model
        specs = {key: painted.Material(name, args.maps / name) for key, name in materials.items()}
        batch.append((row, specs))
    painted.build(
        args,
        batch,
        "After Hours (3385-3387, scripts/weapon-own-camo/afterhours)",
        bases=[args.base_19],
        ports=[args.packs / "weapons-046-13"],
    )


if __name__ == "__main__":
    main()
