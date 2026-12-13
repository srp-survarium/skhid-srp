"""Paths and loaders of the TOZ-34 "Lefty" paint's tools (make_maps.sh sets the environment)."""
import os
import sys
from pathlib import Path
import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "weapon-icons"))
import renderer as R  # noqa: E402

PACK = Path(os.environ["LEFTY_FILES"])          # the weapon-modules pack's files: the plain TOZ-34's body and maps
WORK = Path(os.environ["LEFTY_WORK"])           # where the texel maps and the paint's maps go
FONT = os.environ["LEFTY_FONT"]                 # Old Standard Bold (nixpkgs#oldstandard): the rib's two lines
MODEL = "models/weapons/remodel_069/toz_34/toz_34.skinned_model"
TEX = PACK / "textures/weapons/shotguns/toz_34"
SIZE = 2048


def body():
    return R.right_handed(R.rifle_parts(PACK, MODEL))[0]


def load(name):
    return np.asarray(Image.open(TEX / f"{name}.dds").convert("RGBA")).astype(np.float32) / 255.0


def islands(part):
    """Each triangle's UV island, the largest island 0."""
    n = len(part.position); par = list(range(n))
    def f(x):
        while par[x] != x:
            par[x] = par[par[x]]; x = par[x]
        return x
    for a, b, c in part.triangles:
        ra, rb, rc = f(a), f(b), f(c); par[rb] = ra; par[rc] = ra
    root = np.array([f(a) for a in part.triangles[:, 0]])
    ids = {r: i for i, r in enumerate(sorted(set(root), key=lambda r: (-np.sum(root == r), r)))}
    return np.array([ids[r] for r in root])
