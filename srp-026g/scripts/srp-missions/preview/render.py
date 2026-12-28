#!/usr/bin/env python3
"""The pictures and the film of a mission's short scenes, without the game: what `srp-missions preview` and `film` run.

    render.py FRAMES.json GAME OUT [--over FOLDER]

FRAMES.json is what srp-missions reckoned: the map's project, and of each frame the camera, the men, the black and the
line that is read. GAME is the folder of the 0.26g game with resources.db; FOLDER holds files of the map that are not
in it yet. Pictures go to OUT, one a frame that has a name; frames without one make OUT/<scene>.avi.

The men stand still in the pose of their stance, and grass is not drawn: it shows framing, walls, things and bushes.
"""
import argparse
import io
import json
import struct
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
from archive import Archive  # noqa: E402
from level import Materials, surfaces  # noqa: E402
from men import People  # noqa: E402
from pictures import Camera, draw  # noqa: E402

# Each of the two bars, as a share of the picture's height.
BAR = 0.14


def framed(picture, frame):
    """The picture as the player sees it: the black, the bars and the line."""
    if frame['black'] > 0:
        picture = Image.blend(picture, Image.new('RGB', picture.size), min(frame['black'], 1.0))
    pen = ImageDraw.Draw(picture)
    width, height = picture.size
    bar = round(height * BAR)
    pen.rectangle((0, 0, width, bar), fill=(0, 0, 0))
    pen.rectangle((0, height - bar, width, height), fill=(0, 0, 0))
    font = ImageFont.load_default(size=max(12, height // 30))
    if frame.get('caption'):
        pen.text((width / 2, height - bar / 2), frame['caption'], fill=(230, 230, 230), font=font, anchor='mm')
    if frame.get('name'):
        pen.text((12, bar / 2), frame['name'], fill=(150, 150, 150), font=font, anchor='lm')
    return picture


class Film:
    """A film of JPEG pictures in an AVI file, which every player of this PC's films reads."""

    def __init__(self, path, size, rate):
        self.path, self.size, self.rate, self.frames = path, size, rate, []

    def add(self, picture):
        data = io.BytesIO()
        picture.save(data, 'JPEG', quality=88)
        self.frames.append(data.getvalue())

    def close(self):
        width, height = self.size

        def chunk(kind, data):
            return kind + struct.pack('<I', len(data)) + data + b'\0' * (len(data) & 1)

        largest = max(map(len, self.frames))
        main = struct.pack('<14I', round(1e6 / self.rate), largest * self.rate, 0, 0x10, len(self.frames), 0, 1,
                           largest, width, height, 0, 0, 0, 0)
        stream = b'vidsMJPG' + struct.pack('<IHHIIIIIIII4H', 0, 0, 0, 0, 1, self.rate, 0, len(self.frames), largest,
                                           0xffffffff, 0, 0, 0, width, height)
        form = struct.pack('<IiiHH4sIiiII', 40, width, height, 1, 24, b'MJPG', width * height * 3, 0, 0, 0, 0)
        head = chunk(b'LIST', b'hdrl' + chunk(b'avih', main)
                     + chunk(b'LIST', b'strl' + chunk(b'strh', stream) + chunk(b'strf', form)))
        pictures, index, at = [], b'', 4
        for data in self.frames:
            one = chunk(b'00dc', data)
            index += b'00dc' + struct.pack('<III', 0x10, at, len(data))
            at += len(one)
            pictures.append(one)
        body = head + chunk(b'LIST', b'movi' + b''.join(pictures)) + chunk(b'idx1', index)
        self.path.write_bytes(b'RIFF' + struct.pack('<I', 4 + len(body)) + b'AVI ' + body)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('frames', type=Path)
    parser.add_argument('game')
    parser.add_argument('out', type=Path)
    parser.add_argument('--over')
    given = parser.parse_args()

    asked = json.loads(given.frames.read_text(encoding='utf-8'))
    archive = Archive(given.game, given.over)
    materials = Materials(archive)
    frames = asked['frames']
    eyes = np.unique(np.round([frame['eye'] for frame in frames]), axis=0)
    ground = surfaces(archive, materials, asked['project'], eyes)
    people = People(archive, materials)
    given.out.mkdir(parents=True, exist_ok=True)
    width, height = asked['size']
    films = {}
    for nth, frame in enumerate(frames):
        camera = Camera(frame['eye'], frame['forward'], frame['fov'], width, height)
        if frame['black'] >= 1:
            picture = Image.new('RGB', (width, height))
        else:
            men = [surface for man in frame['men'] for surface in people.surfaces(man)]
            picture = draw(camera, ground + men, frame.get('optics'), frame.get('lamp'))
        picture = framed(picture, frame)
        if frame.get('name'):
            picture.save(given.out / f"{frame['name']}.png")
            print(given.out / f"{frame['name']}.png", flush=True)
        else:
            film = films.setdefault(frame['film'], Film(given.out / f"{frame['film']}.avi", picture.size, asked['rate']))
            film.add(picture)
            if nth % 20 == 0:
                print(f'frame {nth} of {len(frames)}', flush=True)
    for film in films.values():
        film.close()
        print(film.path)


if __name__ == '__main__':
    main()
