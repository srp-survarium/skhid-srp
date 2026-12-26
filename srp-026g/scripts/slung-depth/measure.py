#!/usr/bin/env python3
"""Measure how far each torso model needs a slung rifle out of the back, and write or check the table that exe patch 645
holds (crates/calm-hold/src/slung/torso.tsv).

  measure.py --trees <tree>... --write            every torso model of the trees into the table
  measure.py --trees <tree>... --check            fails if a model has no row or its measure differs by more than 0.3 cm
  measure.py --trees <tree>... --report <file>    per model and pose: how deep the gun is and how far off, with a
                                                  short and a long gun, at the table's place
  --clip <name>=<path without .b-spline>          one more pose (a kneeling clip), measured too

Trees are resources extracted in their overlay order (the stock game's, then each patch's): later ones win.

The clips carry one place of the bone Weapon for a rifle on the back, in the chest's space, made for light clothes.
A model's need is how far along OUT (straight out of the back) the gun has to go from there to be in the man in none of
the poses: its torso with its own legs, standing, crouched and running, each a few pictures of the game's own clip.
His back is a height field over (his left, up his trunk): how far out his clothes reach over each cell."""
import argparse
import struct
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / name) for name in ('battery-hit', 'gen-data-026g', 'content-edit')]
import bincfg  # noqa: E402
import clips  # noqa: E402
import rig  # noqa: E402

TABLE = HERE.parent.parent / 'crates/calm-hold/src/slung/torso.tsv'
# The clips' place of the slung rifle and the way out of the back, both in the chest's space (calm_hold::slung).
PLACE = np.array([-0.202879, -0.030257, 0.188202])
TURN = np.array([[0.244312, 0.937108, -0.24928], [-0.329852, -0.161428, -0.930128], [-0.911871, 0.309467, 0.269669]])
OUT = np.array([-0.2914, -0.9566, -0.0061])

HUMAN = 'models/character/human/'
LEGS = HUMAN + 'black_market/black_market_01_legs_s1'
GUNS = {'ak_74m': 'models/weapons/remodel_069/ak_74m/ak_74m', 'svd': 'models/weapons/remodel_069/svd/svd'}
# Parts that hang in the air in a gun's model and that its own idle clip lays inside it.
LOOSE = ('patron', 'bn_oboima', 'magazin3')
AK = 'animations/single/weapons/ak/player/'
POSES = {'standing': AK + 'stand/3rd_view/on_site/on_site_idle', 'crouched': AK + 'crouch/3rd_view/on_site_idle',
         'running': AK + 'stand/3rd_view/run/forward'}
PICTURES = 6          # of each clip
CELL = 0.012          # m, the grid of the back
SINK = 0.005          # m the gun may press into the cloth
STEP, LEAST, MOST = 0.001, -0.06, 0.20
SAME = 0.3            # cm a new measure may differ from the table's
POSED = '# poses: '


class Trees:
    def __init__(self, trees):
        self.trees = [Path(tree) for tree in trees]

    def read(self, path):
        for tree in reversed(self.trees):
            if (tree / path).is_file():
                return (tree / path).read_bytes()
        raise FileNotFoundError(path)

    def has(self, path):
        return any((tree / path).is_file() for tree in self.trees)

    def torsos(self):
        found = {str(file.parent.relative_to(tree).as_posix())
                 for tree in self.trees for file in tree.glob('models/**/*_torso*.skinned_model/settings')}
        return sorted(name[:-len('.skinned_model')] for name in found)


class Model:
    def __init__(self, trees, name):
        self.bind = rig.bind_pose(trees.read(f'{name}.skinned_model/render/bind_pose'))
        self.names = list(self.bind)
        self.inverse = np.array([np.linalg.inv(self.bind[bone]) for bone in self.names])
        settings = bincfg.parse(trees.read(f'{name}.skinned_model/settings'))
        self.parts = [rig.mesh_data(trees.read(f'{name}.skinned_model/render/{surface}/converted_model'))
                      for surface in settings['lod_hierrarchy']['LOD0']['surfaces']]

    def triangles(self, world, arm_bones):
        """The posed triangles, those of the arms left out."""
        matrices = np.array([rig.matrix(*world[bone]) if bone in world else np.eye(4) for bone in self.names])
        skin = self.inverse @ matrices
        lost = [i for i, bone in enumerate(self.names) if bone not in world]
        if lost:
            skin[lost] = skin[self.names.index('Hip' if 'Hip' in world and 'Hip' in self.names else 'Head')]
        arm = np.array([bone in arm_bones for bone in self.names])
        out = []
        for vertices, bones, weights, triangles in self.parts:
            points = np.c_[vertices, np.ones(len(vertices))]
            posed = np.einsum('ni,nijk,nj->nk', weights, skin[bones], points)[:, :3]
            trunk = (weights * arm[bones]).sum(1) < 0.05
            out.append(posed[triangles[trunk[triangles].all(1)]])
        return np.concatenate(out)


def gun_points(trees, name):
    """The gun's vertices in the space of the bone Weapon, one in each 8 mm cube."""
    model = Model(trees, name)
    loose = np.array([bone in LOOSE or bone.startswith('bn_patron') for bone in model.names])
    points = []
    for vertices, bones, weights, triangles in model.parts:
        main = bones[np.arange(len(vertices)), weights.argmax(1)]
        points.append(vertices[np.unique(triangles[~loose[main][triangles].any(1)])])
    points = np.concatenate(points) @ np.diag([-1.0, 1, -1])
    return points[np.unique(np.round(points / 0.008).astype(int), axis=0, return_index=True)[1]]


def poses(trees, extra):
    """{pose: [world]}, and the names of the arms' bones."""
    skeleton = trees.read('animations/skeletons/scavengers_01.skeleton')
    parents, masks = clips.skeleton_parents(skeleton), clips.skeleton_masks(skeleton)

    def read(name, source):
        data, names = source(name + '.b-spline'), clips.parse_names(source(name + '.bones_names'))
        data = clips.content.clip_parse(data, event_header=16)[2]
        bones, _, _ = clips.content.CLIP_HEAD.unpack_from(source(name + '.b-spline'))
        channels, at = [], 0
        for _ in range(bones):
            tracks = []
            for _ in range(9):
                count = struct.unpack_from('<I', data, at)[0]
                pairs = np.frombuffer(data, '<f4', 2 * count, at + 4).reshape(-1, 2)
                at += 4 + 8 * count
                tracks.append(clips.Channel(pairs[:, 0].tolist(), pairs[:, 1].tolist()))
            channels.append(tracks)
        order = []

        def put(bone):
            if bone not in order and bone in names:
                if parents.get(bone):
                    put(parents[bone])
                order.append(bone)

        for bone in names:
            put(bone)
        end = clips.clip_end(channels)
        return [clips.world_pose(clips.local_pose(channels, names, end * i / PICTURES), parents, order)
                for i in range(PICTURES)]

    found = {pose: read(name, trees.read) for pose, name in POSES.items()}
    for given in extra:
        pose, path = given.split('=', 1)
        found[pose] = read('', lambda suffix, path=path: Path(path + suffix).read_bytes())
    return found, {bone for bone, mask in masks.items() if mask == 2}


def samples(triangles, step=0.008):
    """Points no more than about `step` apart on the triangles."""
    out = [triangles.reshape(-1, 3)]
    size = np.linalg.norm(triangles - np.roll(triangles, 1, 1), axis=2).max(1)
    for n in range(2, 12):
        these = (size > step * (n - 1)) & ((size <= step * n) | (n == 11))
        if these.any():
            share = np.array([(a, b, n - a - b) for a in range(n + 1) for b in range(n + 1 - a)], float) / n
            out.append(np.einsum('ij,njk->nik', share, triangles[these]).reshape(-1, 3))
    return np.concatenate(out)


class Back:
    """One picture's back."""

    def __init__(self, models, world, arm_bones):
        self.turn, self.at = world['Chest']
        up = world['Neck'][1] - world['Hip'][1]
        up /= np.linalg.norm(up)
        left = world['LeftArm'][1] - world['RightArm'][1]
        left -= up * (left @ up)
        left /= np.linalg.norm(left)
        out = np.cross(left, up)
        across = (world['RightArm'][1] - world['LeftArm'][1]) * [1, 0, 1]
        if out @ np.array([-across[2], 0.0, across[0]]) > 0:
            out = -out
        self.axes = np.array([left, up, out]) @ self.turn.T      # rows: left, up, out as the chest has them
        self.x, self.y = np.arange(-0.45, 0.45, CELL), np.arange(-0.75, 0.65, CELL)
        self.reach = np.full((len(self.x) + 1, len(self.y) + 1), -9.0)
        triangles = np.concatenate([model.triangles(world, arm_bones) for model in models])
        q = (samples(triangles) - self.at) @ self.turn.T @ self.axes.T
        hip = (world['Hip'][1] - self.at) @ self.turn.T @ self.axes.T
        q = q[q[:, 1] > hip[1] - 0.08]                            # his back: not the legs folded under him
        np.maximum.at(self.reach, (np.searchsorted(self.x, q[:, 0]), np.searchsorted(self.y, q[:, 1])), q[:, 2])

    def over(self, gun, shift):
        """How far the gun's points that have a man under them are outside him at `shift` m out, the nearest one."""
        q = (gun @ TURN + PLACE + OUT * shift) @ self.axes.T
        reach = self.reach[np.searchsorted(self.x, q[:, 0]), np.searchsorted(self.y, q[:, 1])]
        on = reach > -5
        return float((q[:, 2] - reach)[on].min()) if on.any() else MOST


def need(backs, guns):
    """m out from the clips' place at which no gun is in any picture deeper than SINK; below 0 for a man thinner than the
    one the clips were made with."""
    for shift in np.arange(LEAST, MOST, STEP):
        if all(back.over(gun, shift) >= -SINK for back in backs for gun in guns):
            return float(shift)
    return MOST


def backs_of(trees, name, found, arm_bones):
    legs = name.replace('_torso', '_legs')
    if not trees.has(f'{legs}.skinned_model/settings'):
        legs = LEGS
    models = [Model(trees, name), Model(trees, legs)]
    return {pose: [Back(models, world, arm_bones) for world in worlds] for pose, worlds in found.items()}


def table():
    rows = (line.split('\t') for line in TABLE.read_text(encoding='utf-8').splitlines() if not line.startswith('#'))
    return {model: int(mm) / 10 for model, mm in rows}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--trees', nargs='+', required=True)
    parser.add_argument('--clip', action='append', default=[])
    what = parser.add_mutually_exclusive_group(required=True)
    what.add_argument('--write', action='store_true')
    what.add_argument('--check', action='store_true')
    what.add_argument('--report')
    args = parser.parse_args()

    trees = Trees(args.trees)
    found, arm_bones = poses(trees, args.clip)
    guns = {name: gun_points(trees, model) for name, model in GUNS.items()}
    was = {} if args.write else table()
    posed = POSED + ' '.join(sorted(found))
    if args.check and posed not in TABLE.read_text(encoding='utf-8').splitlines():
        sys.exit(f'the table was measured in other poses than these ({posed}): give the same --clip')
    lines, faults = [], []
    for name in trees.torsos():
        model = name[len('models/'):]
        backs = backs_of(trees, name, found, arm_bones)
        every = [back for pictures in backs.values() for back in pictures]
        if args.report:
            shift = was[model] / 100
            for gun, points in guns.items():
                for pose, pictures in backs.items():
                    gaps = [back.over(points, shift) for back in pictures]
                    lines.append(f'{model}\t{gun}\t{pose}\t{100 * max(0, -min(gaps)):.1f}\t{100 * max(0, max(gaps)):.1f}')
        else:
            cm = 100 * need(every, guns.values())
            print(f'{model}\t{cm:.1f}', flush=True)
            lines.append(f'{model}\t{round(10 * cm)}')
            if args.check and model not in was:
                faults.append(f'{model}: no row')
            elif args.check and abs(was[model] - cm) > SAME:
                faults.append(f'{model}: the table says {was[model]:.1f} cm, measured {cm:.1f}')

    if args.write:
        head = ['# Written by scripts/slung-depth/measure.py --write; never by hand.',
                '# torso model (under models/)<tab>mm that a slung rifle goes out from the clips\' place',
                f'{POSED}{" ".join(sorted(found))}']
        TABLE.write_text('\n'.join(head + lines) + '\n', encoding='utf-8', newline='\n')
    if args.report:
        head = 'model\tgun\tpose\tcm inside at most\tcm off at the nearest point, at most'
        Path(args.report).write_text('\n'.join([head] + lines) + '\n', encoding='utf-8', newline='\n')
    print('\n'.join(faults), file=sys.stderr)
    sys.exit(1 if faults else 0)


if __name__ == '__main__':
    main()
