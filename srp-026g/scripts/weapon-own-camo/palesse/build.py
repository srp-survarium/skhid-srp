"""Build the collection as one version of each of the three appearance packs."""
import argparse
from pathlib import Path
import sys

from collection import MODELS, SCANS

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import painted  # noqa: E402

# Keep each original string length, including on the two multi-material bodies.
PREFIXES = {
    "socom16": ("beavers", "snowing", "sunrise"),
    "ash_12": ("beaver", "wolves", "lynxes"),
    "scar_h": ("beaver", "wolves", "lynxes"),
    "vssk": ("pond", "snow", "dawn"),
}


def paints(maps, files):
    rows = {r["body"]: r for r in painted.camo.rows()}
    for model in MODELS:
        root = files / f"models/weapons/remodel_069/{model}/{model}.skinned_model"
        settings = painted.renderer.config_strings((root / "settings").read_bytes())
        keys = sorted({v for k, v in settings.items() if k.endswith(".material_name")})
        for animal, prefix in zip(SCANS, PREFIXES[model], strict=True):
            body = f"palesse_{model}_{animal}"
            specs = {}
            for key in keys:
                if key.endswith("/scar_h_sight"):
                    continue
                stem = key.rsplit("/", 1)[1]
                assert stem.startswith(model)
                specs[key] = painted.Material(prefix + stem[len(model):], maps / body / stem, ("", "_smap", "_fmap"))
            yield rows[body], specs


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("maps", "packs", "stock"):
        parser.add_argument("--" + name, type=Path, required=True)
    parser.add_argument("--game-data", default="srp-game-data")
    painted.options(parser)
    parser.set_defaults(modules=(34, 35), decal_uv=(18, 19), own_camo=14)
    args = parser.parse_args()
    batch = list(paints(args.maps, args.packs / "weapon-modules-34/files"))
    painted.build(args, batch, "Palesse (3365-3376, scripts/weapon-own-camo/palesse)",
                  ports=[args.packs / "weapons-031-13"])
