"""Remove the M82's default optic from the extracted donor game.options."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "research-mode"))
import bcw

path = Path(sys.argv[1])
game = bcw.read(path.read_bytes())
weapons = dict(game[1])[b"weapons"]
barrett = dict(weapons[1])[b"barrett"]
defaults = dict(barrett[1])[b"default_modules"][1]
if [bcw.to_py(entry)["module"] for entry in defaults] != [
    "barrettm82_i08x14_muzzlebrake", "leupold_mk4_x35x10_default_scope"
]:
    raise ValueError("unexpected Barrett default modules")
defaults.pop()
path.write_bytes(bcw.write(game))
