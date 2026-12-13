"""Fit the Blender render to a lobby cell with the stock equipment shadow."""
from io import BytesIO
from pathlib import Path
import sys

from PIL import Image, ImageFilter

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'equipment-069'))
from common import equipment046  # noqa: E402


def portrait(render):
    equipment = equipment046()
    body = Image.open(BytesIO(equipment.icon(render)))
    # Same falloff as the Novice backpack (docs/notes/stk2-outfits.md).
    shade = body.getchannel('A').filter(ImageFilter.GaussianBlur(5))
    shadow = Image.new('RGBA', body.size)
    shadow.putalpha(shade.point(lambda value: round(value * 0.55)))
    shadow.alpha_composite(body)
    for y in (0, body.height - 1):
        shadow.paste((0, 0, 0, 0), (0, y, body.width, y + 1))
    return equipment.png(shadow.tobytes())


if __name__ == '__main__':
    (HERE / '1877.png').write_bytes(portrait(Path(sys.argv[1]).read_bytes()))
