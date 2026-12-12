"""Paths of the VSS "Firebird" paint's tools (make_maps.sh sets the environment) and its three textures."""
import os
from pathlib import Path

PACK = Path(os.environ["FIREBIRD_FILES"])       # the weapon-modules pack's files: the plain VSS's body and maps
WORK = Path(os.environ["FIREBIRD_WORK"])        # where the texel maps, the painting and the paint's maps go
MODEL = "models/weapons/remodel_069/vss/vss.skinned_model"
# each texture of the paint: its plain maps' folder in the pack, the body part drawn with it
TEXTURES = {
    "vss": ("textures/weapons/sniper/vss", "vss_s"),
    "vss_stock_wood": ("textures/weapons/sniper/vss", "vss_stock_s"),
    "sr3m_mag": ("textures/weapons/assault/sr3m", "sr3_mag_s"),
}


def plain(name, suffix=""):
    """The plain texture's DDS file."""
    return PACK / TEXTURES[name][0] / f"{name}{suffix}.dds"


# the painting's two canvases, (x0, y0, width, height) in mm with y down (flow.py), drawn at PX px/mm:
# the gun's side (x = z, y = -y) and the suppressor unrolled round the barrel's axis (x = z, y = -arc)
PX = 10
SIDE = (-340, -95, 660, 220)
CAN = (318, -28.3, 230, 56.6)
