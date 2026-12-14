#!/usr/bin/env python3
"""The gun-stock hit in the first person over a weapon-handling pack's movement clips, offline: what
the own view draws from the melee key on, a column a set of movement clips (0.26g's own, then each
pack given), and how far the hands leave the gun.

    melee.py <vostok-port> <assets> <guns tree> <live tree> <out folder> <label>=<pack folder>...
             [--gun ak74n] [--jobs N]

<assets>, <guns tree>, <live tree>: preview.py's. 0.21d has no gun-stock hit (none of its 24 weapons
has a melee state, its resources no clip of one; 0.23h is the first build with one, a punch of a
second), so the hit is 0.26g's own clips in every column; the columns differ in the movement clip
they are mixed with.

How 0.26g plays the hit (weapon_core_melee_state::weapon_and_hands_expression 0x310B10, the state's
two clip pairs at +144h and +14Ch; docs/notes/weapon-handling-021.md):

- on site and in a run: `kick`, an additive clip (the lexeme's priority +54h is 1), each bone's
  turn after the movement clip's and its place added (bone_matrices_computer 0x3B2050);
- in a sprint: `kick_sprint`, a pose of its own (priority 0) on the bones of mask 3 (the spine, the
  head, `Weapon`, `Item`, the arms), mixed with the movement clip by weight, bone by bone
  (mix_rotations 0x3B1C10), while the movement clip keeps the hips and the legs;
- its weight comes in over 0.1 s (weapon_core's transition time 0x2E1050, state 8), the clip plays
  in `melee_time` (0.2 s), then the movement comes back over 0.3 s;
- the hands are drawn on the gun: each arm bent from where the mix has it onto its hold of the
  stance (the game's hand IK, process_hand 0x3931A0), so a mix that leaves the gun shows as an
  elbow or a shoulder out of place.

Out: melee_<scene>.png (a row a column, a tile every 33 ms from the key on) and melee.tsv: per
scene and column, the farthest the mix takes a hand from where its two poses hold the gun, and the
farthest the drawn right elbow is from 0.26g's in the view (mm).
"""
import argparse
import math
import multiprocessing
import sys
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import handling  # noqa: E402
import make_pack  # noqa: E402
import preview  # noqa: E402
from handling import clips  # noqa: E402

FPS, INTO, CLIP, OUT = 30.0, 100.0, 200.0, 300.0  # frames a second; ms: the weight in, the clip, the weight out
A = make_pack.AK + 'stand/3rd_view/'
# scene: (the set's group and index of the movement clip, the hit's clip, whether it is added)
SCENES = {'sprint': ('sprint', 0, A + 'on_site/hands_only/kick_sprint', False),
          'run': ('stand', 6, A + 'on_site/hands_only/kick', True),
          'still': ('stand', 0, A + 'on_site/hands_only/kick', True)}
STARTS = (0.0, 0.25, 0.5, 0.75)  # where in the movement's loop the key comes, shares of it


def quaternion(r):
    """Of a turn basis (row vectors): w, x, y, z."""
    m = r.T
    w = math.sqrt(max(0.0, 1.0 + m[0, 0] + m[1, 1] + m[2, 2])) / 2
    x = math.copysign(math.sqrt(max(0.0, 1.0 + m[0, 0] - m[1, 1] - m[2, 2])) / 2, m[2, 1] - m[1, 2])
    y = math.copysign(math.sqrt(max(0.0, 1.0 - m[0, 0] + m[1, 1] - m[2, 2])) / 2, m[0, 2] - m[2, 0])
    z = math.copysign(math.sqrt(max(0.0, 1.0 - m[0, 0] - m[1, 1] + m[2, 2])) / 2, m[1, 0] - m[0, 1])
    return np.array([w, x, y, z])


def basis(q):
    w, x, y, z = q / np.linalg.norm(q)
    return np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                     [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                     [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]]).T


def mixed(a, b, share, bones):
    """The local pose `a` with `bones` a share of the way to `b`'s, each turn the short way round."""
    out = dict(a)
    for bone in bones:
        qa, qb = quaternion(a[bone][0]), quaternion(b[bone][0])
        qb = -qb if qa @ qb < 0 else qb
        angle = math.acos(min(float(qa @ qb), 1.0))
        q = (qa + share * (qb - qa) if angle < 1e-3 else
             (math.sin((1 - share) * angle) * qa + math.sin(share * angle) * qb) / math.sin(angle))
        out[bone] = (basis(q), (1 - share) * a[bone][1] + share * b[bone][1])
    return out


class Hit:
    """One scene over one movement clip."""

    def __init__(self, rig, movement, hit, added, gun_added, stance):
        self.rig, self.movement, self.hit, self.added, self.gun_added = rig, movement, hit, added, gun_added
        world = rig.world(self.final(stance.local(0.0)))
        self.hold = {s: handling.relative(world, s + 'Hand', handling.GUN) for s in handling.SIDES}
        legs = rig.chain('LeftToe', 'RightToe') | {b for b in rig.names if b.endswith('UpLeg_Roll')}
        self.upper = [b for b in rig.names if b not in legs]  # mask 3

    def weight(self, ms):
        if ms <= 0:
            return 0.0
        return min(ms / INTO, 1.0) if ms <= CLIP else max(1.0 - (ms - CLIP) / OUT, 0.0)

    def poses(self, ms, start):
        """The movement's pose, the hit's own and the drawn mix, `ms` after the key."""
        frame = (start * self.movement.length + ms * FPS / 1000.0) % self.movement.length if self.movement.length else 0.0
        base = self.movement.local(frame)
        hit = self.hit.local(min(max(ms, 0.0) * FPS / 1000.0, self.hit.length))
        if self.added:
            still = {b: (np.eye(3), np.zeros(3)) for b in hit}
            part = mixed(still, hit, self.weight(ms), self.upper)
            whole = {b: (base[b][0] @ hit[b][0], base[b][1] + hit[b][1]) if b in self.upper else base[b] for b in base}
            drawn = {b: (base[b][0] @ part[b][0], base[b][1] + part[b][1]) if b in self.upper else base[b] for b in base}
        else:
            whole = {b: hit[b] if b in self.upper else base[b] for b in base}
            drawn = mixed(base, whole, self.weight(ms), self.upper)
        return [self.final(p) for p in (base, whole, drawn)]

    def final(self, local):
        """With the gun's own hands clip added, as the game adds it."""
        out = dict(local)
        if self.gun_added is not None:
            for bone, (r, p) in self.gun_added.local(0.0).items():
                out[bone] = (local[bone][0] @ r, local[bone][1] + p)
        return out

    def drawn(self, ms, start):
        """The mix with the hands on the gun: each arm bent onto its hold from where the mix has it."""
        local = self.poses(ms, start)[2]
        gun = self.rig.place(local, handling.GUN)
        for side in handling.SIDES:
            chain = handling.solved(side)
            place = self.hold[side] @ gun
            handling.solve_chain(local, self.rig, chain, place[3, :3], place[:3, :3], self.rig.place(local, chain[1])[3, :3])
        return local

    def elbow(self, ms, start):
        """The drawn right elbow in the view."""
        world = self.rig.world(self.drawn(ms, start))
        return handling.in_view(world, 'RightForeArm', self.rig.eye(world))[3, :3]

    def off(self, ms, start):
        """How far a hand is from where the two mixed poses hold the gun, by their weights (m)."""
        hold = lambda local: {s: handling.relative(self.rig.world(local), s + 'Hand', handling.GUN)[3, :3] for s in handling.SIDES}
        base, whole, drawn = map(hold, self.poses(ms, start))
        w = self.weight(ms)
        return max(float(np.linalg.norm(drawn[s] - ((1 - w) * base[s] + w * whole[s]))) for s in handling.SIDES)


scene = None


def job(args):
    hit, gun, ms, start, label = args
    world = hit.rig.world(hit.drawn(ms, start))
    _, gun_pose, _, hung = scene.gun(gun)
    root = hung @ world[handling.GUN]
    split = lambda bones: {n: (m[:3, :3], m[3, :3]) for n, m in bones.items()}
    gun_world = split({n: handling.matrix(r, p) @ root for n, (r, p) in gun_pose.items()})
    meshes = [(m.pose(split(world)), m.triangles, m.color) for m in scene.character.fp]
    meshes += [(m.pose(gun_world), m.triangles, m.color) for m in scene.gun(gun)[0]]
    eye = hit.rig.eye(world)
    return preview.draw(meshes, eye[3, :3], eye[:3, :3], label)


def main():
    global scene
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    for arg in ('port', 'assets', 'guns_tree', 'live', 'out'):
        parser.add_argument(arg, type=Path)
    parser.add_argument('packs', nargs='+', metavar='label=pack')
    parser.add_argument('--gun', default='ak74n')
    parser.add_argument('--jobs', type=int, default=4)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    packs = [p.split('=', 1) for p in args.packs]
    # preview.Scene reads the donor's sets for its own columns; the hit needs the live tree alone
    scene = preview.Scene.__new__(preview.Scene)
    scene.live, scene.guns_tree, scene.guns = args.live, args.guns_tree, {}
    scene.character = preview.battery_rig.Rig(args.assets)
    scene.names = clips.parse_names((args.live / (make_pack.STAND + '.bones_names')).read_bytes())
    scene.rig = handling.Rig(scene.names, clips.skeleton_parents((args.live / make_pack.SKELETON).read_bytes()))
    path = preview.GUNS[args.gun][0]
    folder = make_pack.V021.sets[path][0]
    ours = make_pack.string_arrays(args.port.resolve(), args.live / path)
    motion = lambda tree, name: handling.Motion((tree / (name + '.b-spline')).read_bytes(), scene.names)
    gun_added = scene.gun(args.gun)[2]
    stance = motion(args.live, make_pack.STAND)
    report = ['scene\tmovement clips\tthe key at (share of the loop)\tthe mix leaves the gun by (mm)\tright elbow from 0.26g\'s (mm)']
    with multiprocessing.Pool(args.jobs) as pool:
        for name, (group, index, clip, added) in SCENES.items():
            body = ours[group][index]
            made = make_pack.V021.dest(folder, body.replace('/3rd_view/', '/1st_view/'))
            columns = [('0.26g', motion(args.live, body))]
            columns += [(label, motion(Path(pack) / 'files', made) if (Path(pack) / 'files' / (made + '.b-spline')).is_file()
                         else motion(args.live, body)) for label, pack in packs]
            hits = [(label, Hit(scene.rig, movement, motion(args.live, clip), added, gun_added, stance)) for label, movement in columns]
            moments = range(0, int(CLIP + OUT) + 1, 10)
            for label, hit in hits:
                for start in STARTS if name != 'still' else STARTS[:1]:
                    worst = max(hit.off(ms, start) for ms in moments)
                    elbow = max(float(np.linalg.norm(hit.elbow(ms, start) - hits[0][1].elbow(ms, start))) for ms in moments)
                    report.append('%s\t%s\t%g\t%.0f\t%.0f' % (name, label, start, 1000 * worst, 1000 * elbow))
            times = [1000.0 * i / FPS for i in range(int((CLIP + OUT) * FPS / 1000.0) + 1)]
            tiles = pool.map(job, [(hit, args.gun, ms, 0.25, '%s  %s + %s  %d ms' % (label, name, clip.rsplit('/', 1)[1], ms))
                                   for label, hit in hits for ms in times])
            sheet = Image.new('RGB', (preview.TILE[0] * len(times), preview.TILE[1] * len(hits)))
            for i, image in enumerate(tiles):
                sheet.paste(image, (preview.TILE[0] * (i % len(times)), preview.TILE[1] * (i // len(times))))
            sheet.save(args.out / ('melee_%s.png' % name))
            print(name, flush=True)
    (args.out / 'melee.tsv').write_text('\n'.join(report) + '\n')
    print('\n'.join(report))


if __name__ == '__main__':
    main()
