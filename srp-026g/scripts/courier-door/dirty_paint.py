"""The courier's door as it looks: London's pale door after years in a ruin, painted over its own four maps.

The door's leaf and frame use one corner of the texture `level/level_09/the_door`; that corner is cut out, painted and
becomes a texture of its own. Everything drawn is measured on the leaf: its foot, its opening edge and its handle.
"""
import io
import math
import struct
from typing import NamedTuple

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

SEED = 24
# The corner of the old picture that the door uses, and the size of the new one, in pixels.
CORNER = WIDTH, HEIGHT = 640, 1024
SIZE = (512, 1024)
# The leaf in the corner: its right side, its foot, and how many pixels a metre has.
LEAF_SIDE = 478
FOOT = 933.0
METRE = 426.0

DDS_HEADER = 128


class Wear(NamedTuple):
    """Where the paint is wet at the foot, gone, and how rough it has become: 0 to 1 a pixel."""
    damp: np.ndarray
    matt: np.ndarray


def noise(cell, seed):
    """Smooth noise from 0 to 1 with lumps of about `cell` (x, y) pixels."""
    grid = np.random.default_rng(seed).random((max(2, HEIGHT // cell[1] + 2), max(2, WIDTH // cell[0] + 2)))
    picture = Image.fromarray((grid * 255).astype(np.uint8)).resize(CORNER, Image.BICUBIC)
    return np.asarray(picture, float) / 255


def layered(cell, seed, layers=4):
    """Noise with finer noise upon it."""
    parts = (noise((max(2, cell[0] >> k), max(2, cell[1] >> k)), seed + k) * .5 ** k for k in range(layers))
    return sum(parts) / sum(.5 ** k for k in range(layers))


def step(value, low, high):
    """0 below `low`, 1 above `high`, smooth between them."""
    t = np.clip((value - low) / (high - low), 0, 1)
    return t * t * (3 - 2 * t)


def over(picture, colour, cover):
    return picture * (1 - cover[..., None]) + np.array(colour, float) * cover[..., None]


def blurred(channel, radius):
    return np.asarray(Image.fromarray(np.uint8(channel)).filter(ImageFilter.GaussianBlur(radius)), float)


def scratches(leaf):
    """Light and dark scratches, most between knee and chest and near the opening side: two pictures from 0 to 1."""
    rng = np.random.default_rng(SEED)
    light, dark = (Image.new('L', (WIDTH * 2, HEIGHT * 2)) for _ in range(2))
    pens = ImageDraw.Draw(light), ImageDraw.Draw(dark)
    for i in range(95):
        x = rng.uniform(20, 455) if i % 3 else rng.uniform(300, 460)
        height = abs(rng.normal(.75, .45))
        y = FOOT - min(height, 2.1) * METRE
        length = rng.exponential(46) + 8
        angle = rng.normal(0, .55) + (math.pi / 2 if i % 4 else 0)
        line = [(2 * (x + math.cos(angle) * length * t + rng.normal(0, .5)),
                 2 * (y + math.sin(angle) * length * t + 5 * math.sin(t * 2 + i))) for t in np.linspace(0, 1, 6)]
        pens[0 if i % 5 else 1].line(line, fill=int(rng.uniform(70, 230)), width=1 + (i % 7 == 0))
    return [np.asarray(p.resize(CORNER, Image.LANCZOS), float) / 255 * leaf for p in (light, dark)]


def paint(colour):
    """The door's colour with its dirt, and its wear."""
    y, x = np.mgrid[0:HEIGHT, 0:WIDTH].astype(float)
    up = (FOOT - y) / METRE
    leaf = (x < LEAF_SIDE).astype(float)
    grain = layered((6, 90), 3)
    light = colour.mean(2)
    groove = np.clip((blurred(light, 9) - light) / 22, 0, 1)

    # Years of dust, dirt in patches and in the panels' grooves, and what ran down.
    c = over(colour, (128, 118, 98), .30 + .25 * layered((150, 200), 7))
    grime = step(layered((90, 130), 11, 5), .44, .72)
    c = over(c, (74, 63, 48), .50 * grime)
    c = over(c, (45, 38, 30), .65 * groove)
    runs = step(layered((7, 420), 17, 2), .60, .85) * step(layered((120, 160), 19), .35, .7)
    c = over(c, (62, 52, 40), .45 * runs)
    # Boots at the foot, hands round the handle.
    kicked = step(.42 - up, 0, .34) * step(layered((60, 22), 23), .40, .68) * leaf
    c = over(c, (48, 43, 38), .60 * kicked)
    grease = np.exp(-(((x - 425) / 60) ** 2 + ((up - 1.03) / .20) ** 2)) * leaf
    c = over(c, (54, 44, 33), .62 * grease * (.6 + .6 * layered((40, 40), 29)))

    # The paint is gone at the opening edge, in chips, and where it peels over the damp foot.
    edge = step(x, 405, 468) * np.exp(-((up - 1.02) / .30) ** 4) * leaf
    worn = step(edge * .95 + .55 * (layered((26, 60), 31, 5) - .5) + .30 * (grain - .5), .56, .64)
    chips = step(layered((12, 26), 37, 4) + .20 * np.exp(-((x - 465) / 12) ** 2)
                 + .16 * np.exp(-((x - 12) / 9) ** 2) + .16 * (grain - .5), .83, .87)
    tide = .06 + .17 * layered((60, 400), 41, 5)
    damp = step(tide - up, -.05, .10)
    peeled = step(damp, .3, .9) * step(layered((26, 16), 43, 5) + .22 * step(.07 - up, 0, .07), .66, .72)
    bare = np.clip(np.maximum.reduce([worn, chips, peeled]), 0, 1)
    rim = np.clip(blurred(bare * 255, 2.2) / 255 - bare, 0, 1)
    wood = (np.array([104., 88, 68])[None, None] * (.62 + .62 * grain[..., None])
            * (1 - .25 * layered((50, 50), 47)[..., None]))
    c = c * (1 - bare[..., None]) + wood * bare[..., None]
    c = over(c, (40, 33, 26), .8 * rim)

    # The damp foot, its tide line, and moss.
    c = over(c, (58, 54, 44), .48 * damp)
    c = over(c, (38, 33, 24), .22 * np.exp(-((up - tide) / .018) ** 2) * (.3 + layered((40, 12), 53)))
    c = over(c, (60, 64, 44), .22 * step(.09 - up, 0, .09) * step(layered((30, 18), 59), .45, .65))

    pale, dark = scratches(leaf)
    c = over(c, (176, 166, 146), np.clip(1.1 * pale, 0, .8))
    c = over(c, (34, 28, 22), np.clip(1.3 * dark, 0, .85))
    matt = np.clip(.45 + .4 * grime + .5 * bare + .3 * kicked - .55 * damp, 0, 1)
    return np.clip(c, 0, 255), Wear(damp, matt)


def as_dds(picture, pixels, like):
    """The picture with its smaller sizes in the form of the game's own file `like`, whose header it takes."""
    body, size = b'', picture.size
    levels = 0
    while min(size) >= 4:
        out = io.BytesIO()
        (picture if levels == 0 else picture.resize(size, Image.LANCZOS)).save(out, 'DDS', pixel_format=pixels)
        body += out.getvalue()[DDS_HEADER:]
        size = size[0] // 2, size[1] // 2
        levels += 1
    header, tail = bytearray(like[:DDS_HEADER]), like[-1:]
    struct.pack_into('<III', header, 12, picture.height, picture.width, len(body) + len(tail))
    struct.pack_into('<I', header, 28, levels)
    return bytes(header) + body + tail


def textures(stock):
    """The four maps of the dirty door, {the map's ending: its .dds}, from those of the clean one."""
    def corner(ending, mode):
        return Image.open(io.BytesIO(stock[ending])).convert('RGBA').crop((0, 0, *CORNER)).convert(mode)

    def picture(values):
        return Image.fromarray(np.uint8(np.clip(values, 0, 255)))

    colour, wear = paint(np.asarray(corner('', 'RGB'), float))
    rough, glint = (np.asarray(corner(ending, 'RGB'), float) for ending in ('_smap', '_fmap'))
    maps = {
        '': picture(colour),
        '_smap': picture(rough * (1.15 - .75 * wear.matt)[..., None] + 26 * wear.damp[..., None]),
        '_fmap': picture(glint * (1 - .8 * wear.matt)[..., None]),
        '_nmap': corner('_nmap', 'RGBA'),
    }
    return {ending: as_dds(image.resize(SIZE, Image.LANCZOS), 'DXT5' if ending == '_nmap' else 'DXT1', stock[ending])
            for ending, image in maps.items()}
