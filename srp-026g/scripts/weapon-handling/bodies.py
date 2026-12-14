#!/usr/bin/env python3
"""The second set (make_pack.py set021) offline, beside the donor's own clips: what other players see
of a player who plays 0.21d's set (his body, which shots are tested against), and what he sees.

    bodies.py <vostok-port> <assets> <guns tree> <live tree> <donor tree> <later tree> <pack folder>
              <out folder> [--jobs N]

<assets>, <guns tree>, <live tree>, <donor tree>: preview.py's; <later tree>: 0.23h's (its punch).
Per gun (the AK-74N, the TT-33) and action, a column a moment of the clip:

- body_<gun>_<action>.png: rows 0.21d's own body clip on its rig (0.23h's for the punch) and the
  made one on 0.26g's, from the side and from three quarters in front; the root's travel left
  out, the gun hung on `Weapon` (preview.Scene.hung), a pistol with each build's TT-33 hands clip;
- view_<gun>_<action>.png: rows 0.26g's own first view of the slot (its eye `Item`), 0.21d's own
  (its camera, the `Head` bone turned and lifted) and the made first-person clip (its `Item`).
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

# action: (0.26g's group, its index in the set; None: the melee hit)
ACTIONS = {'idle': ('stand', 0), 'run': ('stand', 6), 'aimed_run': ('aimed_stand', 6), 'crouched_run': ('crouch', 6),
           'sprint': ('sprint', 0), 'jump': ('jump', 4), 'landing': ('jump', 6), 'punch': None}
SHOWN = 6  # moments a clip
TILE = (300, 380)
# the cameras of the body rows: eye and target, model space (the body faces +z)
CAMERAS = {'side': ((2.3, 1.1, 0.25), (0.0, 0.85, 0.25)), 'three quarters': ((1.5, 1.4, 1.9), (0.0, 0.85, 0.1))}


class Bodies(preview.Scene):
    """preview.Scene's guns and character on the second set's trees."""

    def __init__(self, port, assets, guns, live, donor, later, pack):
        self.live, self.donor, self.later, self.pack, self.guns_tree = Path(live), Path(donor), Path(later), Path(pack) / 'files', Path(guns)
        self.character = preview.battery_rig.Rig(assets)
        self.names = clips.parse_names((self.live / (make_pack.STAND + '.bones_names')).read_bytes())
        self.rig = make_pack.live_rig(self.names, self.live, self.donor)
        self.donor_rig = make_pack.own_rig(handling.head_camera)(self.names, self.live, self.donor)
        self.guns, self.read_clips = {}, {}
        self.sets = {path: (folder, hands, {(p.group, p.index): p for p in pairs}, make_pack.string_arrays(port, self.live / path),
                            make_pack.string_arrays(port, self.donor / path))
                     for path, (folder, _, hands, pairs) in make_pack.SET021.sets.items()}

    def motion(self, tree, name, donor=False):
        if (tree, name) not in self.read_clips:
            self.read_clips[tree, name] = handling.Motion((tree / (name + '.b-spline')).read_bytes(), self.names)
        return self.read_clips[tree, name]

    def poses(self, gun, action, view):
        """The rows of an action: (label, rig, its pose at a share of the clip (local), the clip's length)."""
        spec = make_pack.SET021
        folder, hands_of, pairs, ours, theirs = self.sets[preview.GUNS[gun][0]]
        if ACTIONS[action] is None:
            (view_hit, body_hit), _ = spec.hit
            name, still = view_hit if view else body_hit
            made = self.motion(self.pack, spec.dest('rifles', name))
            rest = self.motion(self.pack, spec.dest(folder, still)).local(0.0)
            punch = self.motion(self.later, name)
            donor_rest = self.motion(self.donor, still).local(0.0)
            rows = [('0.23h punch', self.donor_rig, handling.Layered(punch, donor_rest), None),
                    ('made punch', self.rig, handling.Layered(made, rest), None)]
            if view:
                rows.insert(0, ('0.26g kick', self.rig, handling.Layered(self.motion(self.live, make_pack.AK + 'stand/3rd_view/on_site/hands_only/kick'),
                                                                         self.motion(self.live, make_pack.STAND).local(0.0)), None))
            return [(label, rig, clip, hands, False) for label, rig, clip, hands in rows]
        group, index = ACTIONS[action]
        pair = pairs[group, index]
        stance = hands_of[pair.hands][0 if view else 1]
        entry = group + ('_hud' if view else '')
        name = theirs[entry][pair.donor_index]
        rows = [('0.21d', self.donor_rig, self.motion(self.donor, name), stance.donor_added),
                ('made', self.rig, self.motion(self.pack, spec.dest(folder, name)), stance.added)]
        if view:
            rows.insert(0, ('0.26g now', self.rig, self.motion(self.live, ours[entry][index]), stance.added))
        return [(label, rig, clip, hands, pair.loop) for label, rig, clip, hands in rows]

    def world(self, rig, clip, hands, t, keep_root):
        local = clip.local(t)
        if hands:
            tree = self.donor if rig is self.donor_rig else self.live
            for bone, (r, p) in self.motion(tree, hands).local(0.0).items():
                local[bone] = (local[bone][0] @ r, local[bone][1] + p)
        if not keep_root:
            local['object_movement'] = (np.eye(3), np.zeros(3))
        return rig.world(local)

    def meshes(self, gun, world, view):
        _, gun_pose, _, hung = self.gun(gun)
        root = hung @ world[handling.GUN]
        split = lambda bones: {n: (m[:3, :3], m[3, :3]) for n, m in bones.items()}
        gun_world = split({n: handling.matrix(r, p) @ root for n, (r, p) in gun_pose.items()})
        body = self.character.fp if view else self.character.body
        return ([(m.pose(split(world)), m.triangles, m.color) for m in body]
                + [(m.pose(gun_world), m.triangles, m.color) for m in self.gun(gun)[0]])


scene = None


def job(args):
    gun, action, view, row, share, camera, label = args
    _, rig, clip, hands, _ = scene.poses(gun, action, view)[row]
    world = scene.world(rig, clip, hands, clip.length * share, view)
    if view:
        eye = rig.eye(world)
        return preview.draw(scene.meshes(gun, world, True), eye[3, :3], eye[:3, :3], label, preview.TILE)
    eye, target = (np.array(v) for v in CAMERAS[camera])
    forward = (target - eye) / np.linalg.norm(target - eye)
    right = np.cross([0.0, 1.0, 0.0], forward)
    right /= np.linalg.norm(right)
    axes = np.array([right, np.cross(forward, right), forward])
    return preview.draw(scene.meshes(gun, world, False), eye, axes, label, TILE)


def main():
    global scene
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    for arg in ('port', 'assets', 'guns_tree', 'live', 'donor', 'later', 'pack', 'out'):
        parser.add_argument(arg, type=Path)
    parser.add_argument('--jobs', type=int, default=4)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    scene = Bodies(args.port.resolve(), args.assets, args.guns_tree, args.live, args.donor, args.later, args.pack)
    with multiprocessing.Pool(args.jobs) as pool:
        for gun in ('ak74n', 'tt33'):
            for action in ACTIONS:
                if action == 'punch' and gun != 'ak74n':
                    continue
                for view in (False, True):
                    rows = scene.poses(gun, action, view)
                    loop = rows[-1][4]
                    shares = [i / SHOWN for i in range(SHOWN)] if loop else [i / (SHOWN - 1) for i in range(SHOWN)]
                    lines = [(r, camera) for camera in ([None] if view else CAMERAS) for r in range(len(rows))]
                    size = preview.TILE if view else TILE
                    tiles = pool.map(job, [(gun, action, view, r, share, camera,
                                            '%s  %s  %s%s  frame %.1f' % (rows[r][0], gun, action, '' if camera is None else '  ' + camera,
                                                                          share * rows[r][2].length))
                                           for r, camera in lines for share in shares])
                    sheet = Image.new('RGB', (size[0] * len(shares), size[1] * len(lines)))
                    for i, image in enumerate(tiles):
                        sheet.paste(image, (size[0] * (i % len(shares)), size[1] * (i // len(shares))))
                    sheet.save(args.out / ('%s_%s_%s.png' % ('view' if view else 'body', gun, action)))
                    print(gun, action, 'view' if view else 'body', flush=True)


if __name__ == '__main__':
    main()
