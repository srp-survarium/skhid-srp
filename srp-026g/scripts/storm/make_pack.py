#!/usr/bin/env python3
"""The Storm's content pack: its colour grading, textures/color_grading/storm
(docs/notes/storm.md; exe patch 496 blends it in over a match's last minutes).

    python3 -I make_pack.py <the stock textures/color_grading/day.options> <new pack folder>
    python3 -I make_pack.py --preview <picture.png> <out.png> [weight]

The grading turns hues to crimson: the colder a colour (blue over red: the
sky, what it lights), the more; neutral, warm and green ones a little, at the
luminance they had. Only the sky's own strong blues get darker.
--preview (needs Pillow) shows a screenshot graded so.
"""
import hashlib
import json
import struct
import sys
from pathlib import Path

SIDE, MIPS = 16, 3
OPTIONS_SHA256 = '66fcabcb8ca36c96a55dc48736c4e5704b454e27a52a90d7fb1402ecccb5004a'
STOCK_DB_SHA256 = 'c74078be702d17113b9ca23f59aa2b0087238481e7f01fb793620d51d875492c'
LUMINANCE = (0.2126, 0.7152, 0.0722)
# The hue of rust/patches/src/storm/model.rs, at luminance 1.
CRIMSON = (3.934, 0.216, 0.128)
LEAST, MOST = 0.15, 0.95
# How much darker the coldest colours, the sky's own, get.
DARKER = 0.4


def grade(rgb):
    """A display colour (0 to 1, gamma 2.2) as the storm shows it."""
    linear = [c ** 2.2 for c in rgb]
    luminance = sum(c * w for c, w in zip(linear, LUMINANCE))
    cold = min(max((rgb[2] - rgb[0]) / max(rgb[2], 1e-6) / 0.45, 0.0), 1.0)
    cold = cold * cold * (3 - 2 * cold)
    turn = LEAST + (MOST - LEAST) * cold
    out = [c + (h * luminance - c) * turn for c, h in zip(linear, CRIMSON)]
    out = [c * (1 - DARKER * cold * cold) for c in out]
    luminance *= 1 - DARKER * cold * cold
    # Brighter than red alone can be: paler, not darker.
    over = max(out)
    if over > 1:
        pale = (over - 1) / (over - luminance)
        out = [c + (luminance - c) * pale for c in out]
    return [min(max(c, 0.0), 1.0) ** (1 / 2.2) for c in out]


def volume():
    """A dds as the game's gradings are: B8G8R8A8, 16 slices at every one of
    its 3 mips, and the archive's one byte after it."""
    header = struct.pack('<4s7I', b'DDS ', 124, 0x8A100F, SIDE, SIDE, 0, SIDE, MIPS).ljust(76, b'\0')
    header += struct.pack('<8I', 32, 0x41, 0, 32, 0xFF0000, 0xFF00, 0xFF, 0xFF000000)
    header += struct.pack('<2I', 0x401008, 0x200000).ljust(20, b'\0')
    body = bytearray()
    for mip in range(MIPS):
        side = SIDE >> mip
        at = [((k + 0.5) * (1 << mip) - 0.5) / (SIDE - 1) for k in range(side)]
        for blue in range(SIDE):
            for green in at:
                for red in at:
                    r, g, b = (round(c * 255) for c in grade((red, green, blue / (SIDE - 1))))
                    body += bytes((b, g, r, 255))
    return header + bytes(body) + b'\0'


def make(options, out):
    options = Path(options).read_bytes()
    if hashlib.sha256(options).hexdigest() != OPTIONS_SHA256:
        raise SystemExit("not the stock day.options (an uncompressed volume's)")
    out = Path(out)
    folder = out / 'files/textures/color_grading'
    folder.mkdir(parents=True)
    (folder / 'storm.dds').write_bytes(volume())
    (folder / 'storm.options').write_bytes(options)
    pack = {
        'format_version': 1,
        'id': 'storm',
        'version': '1',
        'target_build': '0.26g',
        'description': "The Storm's colour grading, the crimson sky of exe patch 496 (storm); "
                       'made by skhid-srp srp-026g/scripts/storm/make_pack.py',
        'base_db_sha256': STOCK_DB_SHA256,
        'operations': [{'op': 'add_file', 'path': f'textures/color_grading/storm.{kind}'} for kind in ('dds', 'options')],
    }
    text = (json.dumps(pack, indent=2) + '\n').encode()
    (out / 'pack.json').write_bytes(text)
    print(f'storm@1 in {out}: pack.json sha256 {hashlib.sha256(text).hexdigest()}')


def preview(picture, out, weight=0.85):
    from PIL import Image, ImageFilter
    table = ImageFilter.Color3DLUT.generate(SIDE, lambda r, g, b: tuple(
        a + (c - a) * float(weight) for a, c in zip((r, g, b), grade((r, g, b)))))
    Image.open(picture).convert('RGB').filter(table).save(out)


if __name__ == '__main__':
    match sys.argv[1:]:
        case ['--preview', picture, out, *weight] if len(weight) <= 1:
            preview(picture, out, *weight)
        case [options, out] if not options.startswith('-'):
            make(options, out)
        case _:
            raise SystemExit(__doc__)
