"""Write the paint's maps as the game's DDS files, named as the plain textures, in <work>/maps: DXT1, every
mip level, each under its plain texture's own header (the emission map, which the plain gun lacks,
under the plain diffuse's). The encoder is the TOZ-34 "Lefty"'s (../toz_34_lefty/dds.py)."""
import importlib.util
from pathlib import Path
import numpy as np
from PIL import Image
from common import WORK, TEXTURES, plain

spec = importlib.util.spec_from_file_location("lefty_dds", Path(__file__).resolve().parents[1] / "toz_34_lefty" / "dds.py")
lefty = importlib.util.module_from_spec(spec); spec.loader.exec_module(lefty)

src, dst = WORK / "out", WORK / "maps"; dst.mkdir(exist_ok=True)
for name in TEXTURES:
    for suffix in ("", "_smap", "_fmap", "_glow"):
        png, out = src / f"{name}{suffix}.png", dst / f"{name}{suffix}.dds"
        lefty.write(png, plain(name, "" if suffix == "_glow" else suffix), out)
        back = np.asarray(Image.open(out).convert("RGB"), np.float32)
        ref = np.asarray(Image.open(png).convert("RGB"), np.float32)
        print(out.name, out.stat().st_size, "bytes; mean abs error after compression", np.abs(back - ref).mean().round(2), "of 255")
