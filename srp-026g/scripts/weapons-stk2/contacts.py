#!/usr/bin/env python3
"""Measure first-person hand contacts on the final animation clips, without drawing frames.
Use the archive files listed in weapons-stk2.md. Distances are in mm.
"""
import argparse
import math
import struct
import sys
from pathlib import Path

import numpy as np
from scipy.spatial import cKDTree

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'battery-hit'))
sys.path.insert(0, str(HERE.parent / 'sight-alignment'))
sys.path[:0] = [str(HERE), str(HERE.parent / 'weapon-modules')]
import clips  # noqa: E402
import model as M  # noqa: E402
import paired  # noqa: E402

HALF = clips.rotation([0, math.pi, 0])
SETS = 'gameplay/items/weapons/common/rifles.user_animations'


def mat(r, p):
    m = np.eye(4)
    m[:3, :3], m[3, :3] = r, p
    return m


class ReadChannel(clips.Channel):
    """The scan never edits its curves. Compute each polynomial only once."""

    def __init__(self, curve):
        super().__init__(curve.knots, curve.points)
        self.segments = super().spans()

    def spans(self):
        return self.segments


def read_clip(root, stem):
    stem = stem.removeprefix('resources/')
    tracks, kind = clips.parse_clip((root / (stem + '.b-spline')).read_bytes())
    names = clips.parse_names((root / (stem + '.bones_names')).read_bytes())
    return {name: [ReadChannel(c) for c in track] for name, track in zip(names, tracks, strict=True)}, kind


def clip_end(clip):
    return max(c.knots[-1] for ch in clip[0].values() for c in ch)


def sample(clip, bone, t):
    ch = clip[0].get(bone)
    if ch is None:
        return None
    v = [c.evaluate(t) for c in ch]
    return clips.rotation(v[3:6]), np.array(v[:3])


def bind_pose(path):
    data = path.read_bytes()
    out, at = {}, 2
    for _ in range(struct.unpack_from('<H', data)[0]):
        end = data.index(0, at)
        v = struct.unpack_from('<9f', data, end + 1)
        out[data[at:end].decode()] = mat(np.diag(v[6:]) @ clips.rotation(v[3:6]), v[:3])
        at = end + 37
    return out


class Surface:
    """A skinned surface, including the native HUD hands."""

    def __init__(self, path):
        b = path.read_bytes()
        _, size, n = struct.unpack_from('<3I', b)
        stride = (size - 4) // n
        raw = np.frombuffer(b, np.uint8, n * stride, 12).reshape(n, stride)
        self.pos = raw[:, :12].copy().view('<f4').reshape(n, 3).astype(np.float64)
        count = (stride - 36) // 4 + 1
        self.bones = raw[:, 12:12 + count].astype(np.int64)
        self.weights = np.ones((n, count))
        if count > 1:
            self.weights[:, :-1] = raw[:, 16:16 + 4 * (count - 1)].copy().view('<f4').reshape(n, count - 1)
            self.weights[:, -1] = 1 - self.weights[:, :-1].sum(1)

        def basis(at):
            w = raw[:, at:at + 4].astype(np.float64)
            return np.c_[w[:, 2], w[:, 1], w[:, 0]] / 127.5 - 1

        at = 16 + 4 * (count - 1)
        self.nrm, self.tan, self.bit = basis(at), basis(at + 4), basis(at + 8)
        self.uv = raw[:, -8:].copy().view('<f4').reshape(n, 2).astype(np.float64)
        _, isize, icount = struct.unpack_from('<3I', b, 8 + size)
        self.tri = np.frombuffer(b, '<u2', icount, 20 + size).reshape(-1, 3).astype(np.int64)

    def posed(self, skin):
        """Positions and vectors under `skin` (a 4x4 per bone: inverse bind x world)."""
        out = []
        for v, w in ((self.pos, 1.0), (self.nrm, 0.0), (self.tan, 0.0), (self.bit, 0.0)):
            h = np.c_[v, np.full(len(v), w)]
            acc = np.zeros((len(v), 4))
            for k in range(self.bones.shape[1]):
                acc += np.einsum('ni,nij->nj', h, skin[self.bones[:, k]]) * self.weights[:, k:k + 1]
            out.append(acc[:, :3])
        return out


class Model:
    def __init__(self, root, model):
        d = root / f'models/{model}.skinned_model'
        self.bind = bind_pose(d / 'render/bind_pose')
        self.names = list(self.bind)
        settings = M.config(d / 'settings')
        self.surfaces = []
        for s in settings['lod_hierrarchy']['LOD0']['surfaces']:
            self.surfaces.append(Surface(d / f'render/{s}/converted_model'))
        self.dir = d

    def meshes(self, world):
        skin = np.stack([np.linalg.inv(self.bind[n]) @ world[n] for n in self.names])
        return [(s, *s.posed(skin)) for s in self.surfaces]


class Gun(Model):
    def __init__(self, root, live, model):
        super().__init__(root, model)
        skeleton = M.config(self.dir / 'skeleton')['skeleton'].removeprefix('resources/')
        self.parents = clips.skeleton_parents((live / f'{skeleton}.skeleton').read_bytes())

    def world(self, item, t, weapon):
        local = {}
        for n in self.names:
            s = sample(item, n, t) if item else None
            if s is None:
                p = self.parents.get(n)
                m = self.bind[n] @ np.linalg.inv(self.bind[p]) if p in self.bind else self.bind[n]
                s = (m[:3, :3], m[3, :3])
            local[n] = s
        root = mat(HALF, np.zeros(3)) @ weapon
        return {n: mat(r, p) @ root for n, (r, p) in clips.world_pose(local, self.parents, self.names).items()}


class Player:
    def __init__(self, live):
        sk = (live / 'animations/skeletons/scavengers_01.skeleton').read_bytes()
        self.parents = clips.skeleton_parents(sk)
        self.order = []
        seen = set()

        def visit(n):
            if n not in seen:
                if self.parents.get(n):
                    visit(self.parents[n])
                seen.add(n)
                self.order.append(n)
        for n in self.parents:
            visit(n)
        self.hands = Model(live, 'character/human/black_market/black_market_01_hand_hud')
        dominant = np.concatenate([s.bones[np.arange(len(s.bones)), s.weights.argmax(1)] for s in self.hands.surfaces])
        names = np.array(self.hands.names)[dominant]
        self.palm = {side: np.array([n.startswith(side) and 'Arm' not in n and 'Clavicle' not in n for n in names])
                     for side in ('Left', 'Right')}

    def world(self, base, base_t, add, add_t):
        local = {}
        for n in self.order:
            b = sample(base, n, base_t) or (np.eye(3), np.zeros(3))
            a = sample(add, n, add_t) if add else None
            if a is not None:
                b = (b[0] @ a[0], b[1] + a[1]) if add[1] == 1 else a
            local[n] = b
        return {n: mat(r, p) for n, (r, p) in clips.world_pose(local, self.parents, self.order).items()}


def depth(player, hand_meshes, gun_meshes):
    """(left, right): the deepest vertex of each hand (its palm and fingers) behind the gun's surface,
    at the nearest of the gun's vertices and triangle centres within 2 cm, metres."""
    gp, gn = [], []
    for surface, pos, nrm, _, _ in gun_meshes:
        tri = surface.tri
        face = np.cross(pos[tri[:, 1]] - pos[tri[:, 0]], pos[tri[:, 2]] - pos[tri[:, 0]])
        face /= np.maximum(np.linalg.norm(face, axis=1, keepdims=True), 1e-12)
        gp += [pos, pos[tri].mean(1)]
        gn += [nrm / np.maximum(np.linalg.norm(nrm, axis=1, keepdims=True), 1e-12), face]
    gp, gn = np.concatenate(gp), np.concatenate(gn)
    tree = cKDTree(gp)
    hp = np.concatenate([m[1] for m in hand_meshes])
    out = []
    for side in ('Left', 'Right'):
        d, i = tree.query(hp[player.palm[side]])
        behind = -np.einsum('ij,ij->i', hp[player.palm[side]] - gp[i], gn[i])
        hit = (d < 0.02) & (behind > 0)
        out.append(float(behind[hit].max()) if hit.any() else 0.0)
    return out


def check_swap(live, gun):
    """Track the original vertices through both halves of each reload cycle."""
    state = M.config(live / 'gameplay/items/weapons/forms/wpn_ak74_tactical_pair.options')['states']['reload']
    items = [read_clip(live, a) for a in state['animations']]
    shells = np.stack(paired.shells(gun.dir))
    # The display matrices in second_sights::pose_pair are derived from
    # these exact binds. Each extra bone must carry only the gold island.
    details = []
    for bone, shift in [(8, [0, -.0065478, .0405149]), (0, [0, 0, .1442202])]:
        offset = gun.bind[gun.names[bone]] @ np.linalg.inv(gun.bind['magazin'])
        assert np.allclose(offset, mat(np.eye(3), shift), atol=1e-6)
        pts = np.concatenate([s.pos[s.bones[:, 0] == bone] for s in gun.surfaces])
        assert len(pts) and pts[:, 1].min() > .004 and pts[:, 1].max() < .016
        assert (pts[:, 1] - .025).max() < 0
        details.append(pts)
    assert np.allclose(details[1]-details[0], [paired.TRAVEL, 0, paired.STAGGER], atol=1e-6)

    def pose(item, frame):
        world = gun.world(item, frame, np.eye(4))
        skin = np.linalg.inv(gun.bind['magazin']) @ world['magazin'] @ np.linalg.inv(world['offset'])
        return shells @ skin[:3, :3] + skin[3, :3]

    def error(a, b):
        return np.linalg.norm(a - b, axis=-1).max() * 1000

    first, second = [pose(item, 0) for item in items]
    assert error(first, second) > 30, 'the two starts are indistinguishable'
    assert error(first[0], second[1]) < .01, 'the same shell returned'
    assert error(first[1], second[0]) > 85, 'the spare must change sides'
    # The second posture bank repeats these four hands.
    for i, hands in enumerate(state['user_animations'][:4]):
        end = pose(items[i // 2], clip_end(read_clip(live, hands)))
        assert error(end, second if i < 2 else first) < .01, f'jump at the end of take {i}'
    print(f'{gun.dir.name}: both swaps and returns agree, shell error {error(first[0], second[1]):.3f} mm',
          file=sys.stderr)


def measure(live, models):
    player = Player(live)
    sets = M.config(live / SETS)
    states = M.config(live / 'gameplay/items/weapons/wpn_ak_74m.options')['states']
    names = ('ak_74m', 'ak74_tactical', 'ak74_tactical_pair', 'ak74_tactical_long', 'ak74_tactical_long_pair')
    names += tuple(name + '_bipod' for name in names[1:])
    guns = [Gun(models, live, f'weapons/remodel_069/{name}/{name}') for name in names]
    for gun in guns[2::2]:
        check_swap(live, gun)
    print('state\tframe\t' + '\t'.join(f'{name}_{side}' for name in names for side in ('left', 'right')))
    for key, index, stance in [('idle', 0, 'stand_hud'), ('idle', 1, 'aimed_stand_hud'),
                               ('show', 0, 'stand_hud'), ('hide', 0, 'stand_hud'),
                               ('fire', 0, 'stand_hud'), ('fire', 1, 'aimed_stand_hud'),
                               ('reload', 0, 'stand_hud'), ('reload', 1, 'stand_hud'),
                               *[('paired', i, 'stand_hud') for i in range(4)]]:
        state = (M.config(live / 'gameplay/items/weapons/forms/wpn_ak74_tactical_pair.options')['states']['reload']
                 if key == 'paired' else states[key])
        base = read_clip(live, sets[stance][0])
        hands = read_clip(live, state['user_animations'][index])
        item = read_clip(live, state['animations'][index // 2 if key == 'paired' else index % len(state['animations'])])
        # Paired tactical takes end before the empty-only tail in their shared item clip.
        item_end = clip_end(hands) if key == 'paired' else clip_end(item)
        frames = max(1, math.ceil(max(clip_end(hands), item_end)))
        anchor = None
        for frame in range(frames + 1):
            t = frame / frames
            pw = player.world(base, 0.0, hands, t * clip_end(hands))
            palms = player.hands.meshes(pw)
            values = []
            for gun in guns:
                gw = gun.world(item, t * item_end, pw['Weapon'])
                if key == 'paired' and index < 2 and gun is guns[2] and 12 <= frame <= 40:
                    wrist = pw['LeftHand']
                    assert np.linalg.norm(wrist[3] - gw['left_hand_cont'][3]) < .002, (index, frame)
                    grasp = wrist @ np.linalg.inv(gw['magazin'])
                    if anchor is None:
                        anchor = grasp
                    assert np.linalg.norm(grasp[3] - anchor[3]) < .001, (index, frame, grasp)
                    assert np.max(abs(grasp[:3] - anchor[:3])) < .01, (index, frame)
                values.extend(f'{d*1000:.2f}' for d in depth(player, palms, gun.meshes(gw)))
            print(f'{key}_{index}\t{frame}\t' + '\t'.join(values))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('live', type=Path)
    parser.add_argument('models', type=Path)
    args = parser.parse_args()
    measure(args.live, args.models)
