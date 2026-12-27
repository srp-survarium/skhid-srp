#!/usr/bin/env python3
"""Build probe-cubes@2 for release/content.tsv: the dark rooms' probe light with its own colour
(docs/notes/room-light.md).

  1. --game's projects/*/*/client_project and the cubes their probes name, <texture>.dds and
     <texture>_diffuse.dds under textures/, taken out with srp-game-data get.
  2. make_pack.py --game <that folder> --out <a new folder> [--jobs 3]

A probe's light is read from its _diffuse.dds, or on a v0.11 weather from the coarsest level of its
sharp cube. Both are made again by the rule they were made by, from the sharp cube's first level,
and stored in the same file at the same size with finer steps (cubes.py); no other byte changes:
  _diffuse.dds   where its brightest value has fewer than 8 of the colour's 31 steps
  sharp cube     of every probe of a v0.11 weather: the coarsest level only. Not of one with an alpha
                 below 1 already: it holds light over 1, a sky, and whether its levels are the means
                 of c / a or of c and a apart its files do not tell
A _diffuse.dds that is not of its sharp cube (another build's rule, a cube changed since) is told and
left as it is. Needs Python with numpy.
"""
import argparse
import hashlib
import json
import sys
from multiprocessing import Pool
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'content-edit'))
import content_edit  # noqa: E402
import cubes  # noqa: E402

COARSE = 8 / 31
# What the few steps can do to a cube of its own sharp one: to its mean, and to one direction.
ALIKE = 1.1
OFF = .3
# The packs whose cubes it makes again: a pack may only replace a file of one it requires.
REQUIRES = ('maps-021d-school-fort', 'maps-021d-weathers', 'maps-021d-chemical-weathers', 'v011e-radar-weather',
            'london-v032')


def value(project, entry, key):
    """An object's string or bool."""
    data, _, _, kind, count = content_edit.rec(project, content_edit.find(project, key, entry))
    if kind == content_edit.T_STR:
        return bytes(project[data:data + count - 1]).decode()
    assert kind == content_edit.T_BOOL, key
    return bool(data & 0xffffffff)


def textures(game):
    """The cubes that light surfaces: those of 0.26g's weathers, and those of v0.11's."""
    native, v011 = set(), set()
    for path in sorted(game.glob('projects/*/*/client_project')):
        project = path.read_bytes()
        try:
            content_edit.find(project, 'srp_renderer_v011w/inscatter_distance')
            drawn = v011
        except KeyError:
            drawn = native
        for entry in content_edit.children(project, content_edit.find(project, 'client_objects')):
            if value(project, entry, 'game_object_type') == 'environment_probe':
                if value(project, entry, 'affect_diffuse'):
                    drawn.add(value(project, entry, 'texture'))
    return native, v011


def error(stored, true):
    """How far a light is off, by its own size; the darkest by a twentieth of the mean."""
    return float(np.sqrt((((stored - true) / np.maximum(true, max(true.mean() / 20, 1e-9))) ** 2).mean()))


def remade(job):
    """What becomes of a cube: (path, what, its new bytes or none, the error before and after)."""
    game, texture, v011 = job
    sharp = cubes.Cube((game / 'textures' / (texture + '.dds')).read_bytes())
    if v011:
        path, cube = texture + '.dds', sharp
        first, true = cube.count - 1, sharp.level(0)
        if true[..., 3].min() < 1:
            return path, 'bright', None, 0, 0
        true = true[..., :3]
        while true.shape[1] > max(1, sharp.side >> first):
            true = cubes.halved(true)
        normals = cubes.directions(8).reshape(-1, 3)

        def light(level):
            return cubes.light_v011(level, normals)
        aim = light(cubes.over(true))
    else:
        path = texture + '_diffuse.dds'
        cube = cubes.Cube((game / 'textures' / path).read_bytes())
        first = 0
        if cube.level(0)[..., :3].max() >= COARSE:
            return path, 'fine', None, 0, 0

        def light(level):
            return cubes.ratio(level) ** 2 / 4
        aim = cubes.light_026(sharp.level(0), cube.side)
        true = 2 * np.sqrt(aim)
    now = light(cube.level(first))
    before = error(now, aim)
    if not v011 and not (aim.mean() / ALIKE < now.mean() < aim.mean() * ALIKE and before < OFF):
        return path, 'another light', None, before, before
    for level in range(first, cube.count):
        cube.write(level, true)
        true = cubes.halved(true) if true.shape[1] > 1 else true
    after = error(light(cube.level(first)), aim)
    if after >= before:
        return path, 'no nearer', None, before, after
    return path, 'remade', bytes(cube.data), before, after


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--game', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--jobs', type=int, default=3)
    args = parser.parse_args()
    if args.out.exists():
        parser.error('--out already exists')
    native, v011 = textures(args.game)
    jobs = [(args.game, texture, False) for texture in sorted(native)]
    jobs += [(args.game, texture, True) for texture in sorted(v011)]
    operations = []
    with Pool(args.jobs) as pool:
        for path, what, data, before, after in pool.imap(remade, jobs, 4):
            if what != 'fine':
                print(f'{what}\t{path}\t{before:.3f}\t{after:.3f}', flush=True)
            if data is None:
                continue
            path = 'textures/' + path
            dest = args.out / 'files' / path
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(data)
            was = hashlib.sha256((args.game / path).read_bytes()).hexdigest()
            operations.append({'op': 'replace_file', 'path': path, 'base_sha256': was})
    pack = {'format_version': 1, 'id': 'probe-cubes', 'version': '2', 'target_build': '0.26g',
            'description': "The dark rooms' probe light with its own colour: the cubes the light is read from, made "
                           'again from their sharp cubes with finer steps',
            'requires': REQUIRES,
            'operations': sorted(operations, key=lambda operation: operation['path']),
            'notes': ['Generated by scripts/room-light/make_pack.py (docs/notes/room-light.md).']}
    data = (json.dumps(pack, indent=2) + '\n').encode()
    (args.out / 'pack.json').write_bytes(data)
    print(hashlib.sha256(data).hexdigest())


if __name__ == '__main__':
    main()
