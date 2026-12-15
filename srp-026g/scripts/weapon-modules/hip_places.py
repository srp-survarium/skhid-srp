#!/usr/bin/env python3
"""Where 0.69d0 holds each pistol in the first person, at the hip and aimed: hip_places_069.tsv.

usage: python3 -I hip_places.py <vostok-port> <live tree> <0.69d0 tree> <0.69d0 game.options leaves>

<live tree>     the players' files at their game paths (`vostok-port extract-bundle`'s `overlay`, the stock db
                and every published patch): gameplay/items/weapons, animations/skeletons,
                animations/single/weapons/{ak/player/stand/3rd_view/on_site,<each pistol's folder>},
                models/weapons/remodel_069/<each pistol>
<0.69d0 tree>   0.69d0's: gameplay/items/weapons/common, animations/skeletons, models/weapons/pistols,
                animations/single/weapons/{base/player/1st_view/stand,<each pistol's folder>}
<leaves>        0.69d0's game.options as `vostok-port dump-config --leaves` prints it (view_profiles.py --retail's)

0.26g holds a pistol in the first person as it holds a rifle: the rifles' standing pose with the pistol's
hands clip added, the gun hung half a turn about Y on the `Weapon` bone (0x2FF600) and posed by its own
item clip. 0.69d0 holds the guns of its pistol set (`pistols_new.user_animations`) on a stance of its own
(`base/player/1st_view/stand/pistol/on_site_idle`, its stand_hud[1], the still one under its breathing
idle) with its own hands clips. Each gun is put together both ways at frame 0 (a clip with no track for
a bone stands it where the model's bind pose has it under its parent: the `wpn_*` root's half turn), in
the eye's axes (`Item`, both builds' camera): the remodel's mesh (0.69d0's own, its bind) on its body bone
(`offset`, its vertices on that bone alone) in both. The row is the rigid move of the eye's space that
takes the first onto the second (the least squares fit of the two meshes, exact to 0.01 mm: one gun),
which patch 161 gives the Weapon bone in the first person at the hip (docs/notes/attachments-scopes.md,
"The pistols' place in the first person").

Aimed, the game puts the gun's `aim` locator on the camera's line (calculate_aim_alignment 0x244D40:
the Weapon bone is inverse(aim offset x half turn x locator x its bone, the gun's bones half turned) x
Item), the eye `aim_offset` behind it. iron_sights.tsv's aim_offset is the eye at 0.69d0's eye plane in
the modules table's pose of the gun; 0.26g's pistol item clips pose the body 20 cm from the root bone
their `aim` hangs on, so the eye is that much farther from the gun. The last column is how much nearer
(m) the eye goes than iron_sights.tsv's for the aimed gun to be where 0.69d0 has it with its own `aim`
(0 for the guns already there): iron_sights.py adds it. Read again whenever a pistol's hands or item
clip, the rifles' stance, a remodel or iron_sights.tsv changes.
"""
import json
import math
import re
import subprocess
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
SCRIPTS = HERE.parent
sys.path[:0] = [str(SCRIPTS / 'battery-hit'), str(SCRIPTS / 'content-edit')]
import clips  # noqa: E402
import content_edit as ce  # noqa: E402
import rig  # noqa: E402

OUT = HERE / 'hip_places_069.tsv'
PISTOLS = 'gameplay/items/weapons/common/pistols_new.user_animations'
STANCE = 'animations/single/weapons/ak/player/stand/3rd_view/on_site/on_site_idle'
SKELETON = 'animations/skeletons/scavengers_01.skeleton'
HALF = np.diag([-1.0, 1.0, -1.0, 1.0])  # half a turn about Y, the game's hang of a gun on `Weapon`
HEADER = ('# config stem\t0.69d0 item\tmove x, y, z (m, the eye\'s axes: right, up, forward)\t'
          'turn x, y, z, w (a unit quaternion, the eye\'s axes)\taimed: the eye nearer than iron_sights.tsv\'s (m; hip_places.py)')


class Tree:
    def __init__(self, port, root, event_header):
        self.port, self.root, self.event_header = port, Path(root), event_header

    def leaves(self, path):
        return subprocess.check_output([self.port, 'dump-config', '--file', str(self.root / path), '--leaves'], text=True)

    def strings(self, path):
        return strings(self.leaves(path))

    def names(self, path):
        try:
            return clips.parse_names((self.root / path).read_bytes())
        except AssertionError:  # 0.69d0's compact config
            found = sorted((int(i), name) for i, name in re.findall(r'^bones_names\[(\d+)\]\tstring:"(.*)"$', self.leaves(path), re.M))
            return [name for _, name in found]

    def parents(self, path):
        try:
            parsed = clips.skeleton_parents((self.root / path).read_bytes())
        except AssertionError:
            parsed = {}
        if parsed:
            return parsed
        out = {}
        for line in self.leaves(path).splitlines():  # 0.69d0's compact skeleton: a bone's path is its chain
            chain = line.split('\t')[0].split('.')[:-1]
            for parent, child in zip([None] + chain[:-1], chain):
                out.setdefault(child, parent)
        return out

    def clip(self, path, names):
        """Each bone's local (basis, place) at frame 0, as clips.local_pose reads a clip."""
        raw = (self.root / (path + '.b-spline')).read_bytes()
        tracks = ce.clip_parse(raw, event_header=self.event_header)[2]
        bones, offset, out = struct_u16(raw), 0, {}
        for name in names[:bones]:
            values = []
            for _ in range(9):
                n = int.from_bytes(tracks[offset:offset + 4], 'little')
                pairs = np.frombuffer(tracks[offset + 4:offset + 4 + 8 * n], dtype='<f4').reshape(-1, 2)
                offset += 4 + 8 * n
                values.append(clips.Channel(list(map(float, pairs[:, 0])), list(map(float, pairs[:, 1]))).evaluate(0.0))
            out[name] = (clips.rotation(values[3:6]), np.array(values[:3]))
        return out


def struct_u16(raw):
    return int.from_bytes(raw[:2], 'little')


def strings(text, prefix=''):
    return {m.group(1): m.group(2).removeprefix('resources/')
            for m in re.finditer(r'^%s([\w.\[\]]+)\tstring:"(.*)"$' % re.escape(prefix), text, re.M)}


def matrix(r, p):
    m = np.eye(4)
    m[:3, :3], m[3, :3] = r, p
    return m


def world(local, parents, order):
    out = {}
    for name in order:
        m = matrix(*local[name])
        parent = parents.get(name)
        out[name] = m @ out[parent] if parent in out else m
    return out


def locator(tree, model, name):
    """A model's locator: its matrix on its bone, and the bone's name."""
    text = tree.leaves('models/%s.skinned_model/render/export_properties' % model)
    at = re.search(r'^locators\[(\d+)\]\.name\tstring:"%s"$' % name, text, re.M).group(1)
    vector = lambda key: [float(v) for v in re.search(r'^locators\[%s\]\.%s\tfloat3:\[(.*)\]$' % (at, key), text, re.M).group(1).split(',')]
    bone = re.search(r'^locators\[%s\]\.bone_name\tstring:"(.*)"$' % at, text, re.M).group(1)
    return matrix(clips.rotation(vector('rotation')), vector('position')), bone


def hip(tree, names, player_parents, stance, hands, idle, skeleton, bind, aimed=None):
    """The gun's bones in the eye's axes at the hip at rest, or with `aimed` (its `aim` locator, the
    locator's bone and the aim offset) fully aimed."""
    local = tree.clip(stance, names)
    for bone, (r, p) in tree.clip(hands, names).items():
        local[bone] = (local[bone][0] @ r, local[bone][1] + p)  # a hands clip: its turn after the base's, places added
    player = world(local, player_parents, names)
    gun_names = tree.names(idle + '.bones_names')
    parents = tree.parents('animations/skeletons/%s.skeleton' % skeleton)
    posed = tree.clip(idle, gun_names)
    order = []
    for bone in list(parents) + gun_names:
        chain = []
        while bone is not None and bone not in order and bone not in chain:
            chain.append(bone)
            bone = parents.get(bone)
        order += reversed(chain)
    gun_local = {}
    for bone in order:
        if bone in posed:
            gun_local[bone] = posed[bone]
        else:
            parent = parents.get(bone)
            m = bind[bone] @ np.linalg.inv(bind[parent]) if parent in bind and bone in bind else bind.get(bone, np.eye(4))
            gun_local[bone] = (m[:3, :3], m[3, :3])
    bones = world(gun_local, parents, order)
    weapon = player['Weapon']
    if aimed is not None:
        aim, bone, offset = aimed
        weapon = np.linalg.inv(matrix(np.eye(3), [0, 0, offset]) @ HALF @ aim @ bones[bone] @ HALF) @ player['Item']
    to_eye = HALF @ weapon @ np.linalg.inv(player['Item'])
    return {bone: m @ to_eye for bone, m in bones.items()}


def body(model, bones):
    """The model's vertices on its body bone alone, posed by `bones`."""
    out = []
    for f in sorted(model.glob('*/converted_model')):
        mesh = rig.Skinned(rig.bind_pose((model / 'bind_pose').read_bytes()), f.read_bytes(), [0, 0, 0])
        keep = (mesh.indices[:, 0] == mesh.names.index('offset')) & (mesh.weights[:, 0] > 0.999)
        out.append(mesh.pose({n: (m[:3, :3], m[3, :3]) for n, m in bones.items()})[keep])
    return np.vstack(out)


def fit(a, b):
    """The rigid (R, t), row vectors, taking `a` closest to `b`, and the largest distance left."""
    ca, cb = a.mean(axis=0), b.mean(axis=0)
    u, _, vt = np.linalg.svd((a - ca).T @ (b - cb))
    r = u @ np.diag([1, 1, np.sign(np.linalg.det(u @ vt))]) @ vt
    t = cb - ca @ r
    return r, t, float(np.linalg.norm(a @ r + t - b, axis=1).max())


def quaternion(r):
    """The unit quaternion (x, y, z, w) whose rotation takes a column vector v to r^T v (r turns row vectors)."""
    m = r.T
    w = math.sqrt(max(0.0, 1.0 + np.trace(m))) / 2
    q = np.array([(m[2, 1] - m[1, 2]) / (4 * w), (m[0, 2] - m[2, 0]) / (4 * w), (m[1, 0] - m[0, 1]) / (4 * w), w])
    return q / np.linalg.norm(q)


def main():
    if len(sys.argv) != 5:
        sys.exit(__doc__)
    port, live_root, donor_root, leaves = sys.argv[1:]
    live, donor = Tree(port, live_root, ce.CLIP_EVENT), Tree(port, donor_root, 12)
    names = clips.parse_names((live.root / (STANCE + '.bones_names')).read_bytes())
    player_parents = clips.skeleton_parents((live.root / SKELETON).read_bytes())  # 0.69d0's: the same 70 bones
    donors = {line.split('\t')[1]: line.split('\t')[3] for line in (SCRIPTS / 'remodel-069/items.tsv').read_text().splitlines()
              if line and not line.startswith('#')}
    retail = Path(leaves).read_text()
    guns = {path: edit['value'] for edit in json.loads((SCRIPTS / 'content-edit/weapon-modules-1.json').read_text())['add_value']
            if edit['key'] == 'srp_gun' for path in edit['files']}
    irons = {int(gun): float(value) for gun, value in (line.split('\t') for line in (HERE / 'iron_sights.tsv').read_text().splitlines()
                                                       if not line.startswith('#'))}
    rows = [HEADER]
    for config, item in sorted(donors.items()):
        ours = live.strings(config)
        theirs = strings(retail, 'weapons.%s.' % item)
        if ours['user_animations'] != PISTOLS or theirs['user_animations'] != PISTOLS:
            continue
        stem = Path(config).stem
        model = live.root / 'models' / (ours['object.model'] + '.skinned_model') / 'render'
        bind = rig.bind_pose((model / 'bind_pose').read_bytes())
        stance = donor.strings(PISTOLS)['stand_hud[1]']
        a = body(model, hip(live, names, player_parents, live.strings(PISTOLS)['stand_hud[0]'], ours['states.idle.user_animations[0]'],
                            ours['states.idle.animations[0]'], ours['object.skeleton'], bind))
        b = body(model, hip(donor, names, player_parents, stance, theirs['states.idle.user_animations[0]'],
                            theirs['states.idle.animations[0]'], theirs['object.skeleton'], bind))
        r, t, left = fit(a, b)
        q = quaternion(r)
        turn = math.degrees(2 * math.acos(min(1.0, abs(q[3]))))
        if left > 1e-5:
            sys.exit('%s: the two builds\' meshes are not one gun' % stem)
        aim = (*locator(live, ours['object.model'], 'aim'), irons[guns[config]])
        ours_aimed = hip(live, names, player_parents, live.strings(PISTOLS)['aimed_stand_hud[0]'], ours['states.idle.user_animations[0]'],
                         ours['states.idle.animations[0]'], ours['object.skeleton'], bind, aim)
        theirs_aimed = hip(donor, names, player_parents, donor.strings(PISTOLS)['aimed_stand_hud[1]'], theirs['states.idle.user_animations[0]'],
                           theirs['states.idle.animations[0]'], theirs['object.skeleton'], bind, (*locator(donor, theirs['object.model'], 'aim'), 0.0))
        nearer = round(float(ours_aimed['offset'][3, 2] - theirs_aimed['offset'][3, 2]), 4) + 0.0
        print('%-24s %-12s at the hip moved %s mm, turned %.2f degrees, the meshes %.3f mm apart after it; aimed the eye %.1f mm nearer'
              % (stem, item, ', '.join('%.1f' % (1000 * v) for v in t), turn, 1000 * left, 1000 * nearer))
        rows.append('\t'.join([stem, item] + ['%.6f' % v for v in t] + ['%.6f' % v for v in q] + ['%.4f' % nearer]))
    OUT.write_text('\n'.join(rows) + '\n')
    print('%s: %d pistols' % (OUT.name, len(rows) - 1))


if __name__ == '__main__':
    main()
