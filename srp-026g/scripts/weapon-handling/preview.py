#!/usr/bin/env python3
"""The offline previews of a weapon-handling pack: each made clip in the first person beside the clip
0.26g plays there today and the donor's own, on the 0.26g rig with a real gun in the hands.

    preview.py <donor> <vostok-port> <assets> <guns tree> <live tree> <donor tree> <pack folder>
               <out folder> [--place] [--jobs N] [--guns a,b] [--clips group.index,...] [--no-films]

- <donor>: 021 (make_pack.py's);
- <assets>: battery-hit/extract.sh's folder (the character's meshes and bind poses);
- <guns tree>: the guns of GUNS at their game paths: models, skeletons, item idle clips and hands
  idle clips (the live tree holds the AK's and the TT-33's clips);
- <live tree>, <donor tree>: make_pack.py's two trees (`--trees`);
- --place: a fourth column, "port, donor's place": the port with the gun at rest where the donor
  holds it in its view (its grip on the donor's grip) instead of where 0.26g does. In no pack: for
  the owner to judge.

A pose is put together as the game does (docs/notes/weapon-hands.md): the set's first-person clip,
the gun's hands idle clip added on it (a bone's turn after the base's, translations added), the gun's
own skeleton on the player's `Weapon` bone with its contact bones at the stance's hands (`Scene.hung`),
the view from the rig's camera. The columns: "0.26g now" (the body clip, which the first view plays today), the donor (its
first-person clip on its own rig, from its own camera, with its own reference hands clip if the set
has one; 0.21d hangs the gun from `Weapon` as 0.26g does: its rifle stance's hands are on `Weapon`
where 0.26g's are, to 0.1 mm) and "port" (the pack's clip). Out, per gun and clip: <gun>_<group>_<clip>.png (a strip, a row a column) and, with
--no-films left out, <gun>_<group>_<clip>.mp4 (the columns side by side at 30 frames a second: a
loop four times, a jump three). `metrics.tsv`: per gun, clip and column, how far the gun's origin
and a point half a metre down its barrel move in the view over the clip (mm: right, up, forward).
"""
import argparse
import math
import multiprocessing
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parent / 'battery-hit'))
import handling  # noqa: E402
import make_pack  # noqa: E402
from handling import clips  # noqa: E402
import rig as battery_rig  # noqa: E402  (battery-hit)

W = make_pack.CLIPS
# gun: (its set, its model, its skeleton, its item idle clip, its hands idle clip (None: none))
GUNS = {
    'ak74n': (make_pack.RIFLES, 'models/weapons/remodel_069/ak_74n/ak_74n.skinned_model', 'animations/skeletons/weapons/ak.skeleton',
              W + 'ak/item/stand/3rd_view/idle', None),
    'akmsu': (make_pack.RIFLES, 'models/weapons/remodel_069/akmsu/akmsu.skinned_model', 'animations/skeletons/weapons/ak.skeleton',
              W + 'akmsu_069/item/stand/3rd_view/idle', W + 'akmsu_069/player/stand/3rd_view/on_site/hands_only/idle'),
    'pkp': (make_pack.RIFLES, 'models/weapons/remodel_069/pkp_pecheneg/pkp_pecheneg.skinned_model',
            'animations/skeletons/weapons/pkp_pecheneg/pkp_pecheneg.skeleton', W + 'pkp_pecheneg_069d0/item/stand/3rd_view/idle',
            make_pack.PKP_HANDS),
    'rem870': (make_pack.RIFLES, 'models/weapons/remodel_069/rem_870/rem_870.skinned_model', 'animations/skeletons/weapons/rem_870.skeleton',
               W + 'rem870/item/stand/3rd_view/idle', W + 'rem870/player/stand/3rd_view/on_site/hands_only/idle'),
    'tt33': (make_pack.PISTOLS, 'models/weapons/remodel_069/tt_33/tt_33.skinned_model', 'animations/skeletons/weapons/tt33.skeleton',
             W + 'tt33/item/stand/3rd_view/idle', W + 'tt33/player/stand/3rd_view/on_site/hands_only/idle'),
    'magnum': (make_pack.PISTOLS, 'models/weapons/remodel_069/magnum/magnum.skinned_model', 'animations/skeletons/weapons/magnum/magnum.skeleton',
               W + 'magnum/item/stand/3rd_view/idle', W + 'magnum/player/stand/3rd_view/on_site/hands_only/idle'),
}
# the clips shown: (group, 0.26g's index, frames between two tiles of the strip)
SHOWN = {
    '021': [('stand', 6, 4), ('stand', 42, 4), ('stand', 18, 4), ('stand', 30, 4), ('sprint', 0, 3), ('aimed_stand', 6, 4),
            ('crouch', 6, 5), ('aimed_crouch', 6, 5), ('jump', 4, 3), ('jump', 6, 2)],
}
TILE = (480, 270)
FOV = 65.0  # the game's vertical field of view (battery-hit/render.py)
GUN_COLOR, MUZZLE = [70, 72, 78], np.array([0.0, 0.0, 0.5])


def draw(meshes, eye, axes, label, size=TILE):
    """A flat-shaded picture in the painter's order (far triangles first) with battery-hit/render.py's
    camera: its depth-tested rasteriser is too slow for guns of tens of thousands of triangles."""
    width, height = size
    image = Image.new('RGB', size, (28, 34, 42))
    canvas = ImageDraw.Draw(image)
    focal = height / (2 * math.tan(math.radians(FOV) / 2))
    polygons = []
    for vertices, triangles, color in meshes:
        v = ((vertices - eye) @ np.array(axes).T)[triangles]  # triangles x 3 corners x 3, eye space
        v = v[v[:, :, 2].min(axis=1) > 0.02]
        normal = np.cross(v[:, 1] - v[:, 0], v[:, 2] - v[:, 0])
        normal /= np.maximum(np.linalg.norm(normal, axis=1, keepdims=True), 1e-9)
        light = .35 + .65 * np.abs(normal @ np.array([.2, .5, -.84]))
        screen = v[:, :, :2] / v[:, :, 2:3] * [focal, -focal] + [width / 2, height / 2]
        polygons += zip(v[:, :, 2].mean(axis=1), screen, light, [color] * len(v))
    for _, screen, light, color in sorted(polygons, key=lambda p: -p[0]):
        canvas.polygon([tuple(p) for p in screen], fill=tuple(int(min(c * light, 255)) for c in color))
    canvas.text((6, 4), label, fill=(240, 240, 240))
    return image


class Scene:
    def __init__(self, donor_build, port, assets, guns, live, donor, pack, place):
        self.spec = make_pack.DONORS[donor_build]
        self.live, self.donor, self.pack, self.guns_tree = Path(live), Path(donor), Path(pack) / 'files', Path(guns)
        self.character = battery_rig.Rig(assets)
        self.names = clips.parse_names((self.live / (make_pack.STAND + '.bones_names')).read_bytes())
        self.rig = make_pack.live_rig(self.names, self.live, self.donor)
        self.donor_rig = self.spec.rig(self.names, self.live, self.donor)
        self.place = place
        donor_name = '0.%sd' % donor_build[1:]
        self.columns = ('0.26g now', donor_name, 'port') + (("port, %s's place" % donor_name,) if place else ())
        self.sets = {path: (folder, groups, {(s.group, s.index): s for s in slots},
                            make_pack.string_arrays(port, self.live / path), make_pack.string_arrays(port, self.donor / path))
                     for path, (folder, groups, slots) in self.spec.sets.items()}
        self.guns = {}

    def read(self, path):
        for tree in (self.guns_tree, self.live):
            if (tree / path).is_file():
                return (tree / path).read_bytes()
        raise FileNotFoundError(path)

    def gun(self, name):
        if name not in self.guns:
            _, model, skeleton, idle, hands = GUNS[name]
            root = self.guns_tree / model / 'render'
            bind = battery_rig.bind_pose((root / 'bind_pose').read_bytes())
            meshes = [battery_rig.Skinned(bind, f.read_bytes(), GUN_COLOR) for f in sorted(root.glob('*/converted_model'))]
            gun_names = clips.parse_names(self.read(idle + '.bones_names'))
            parents = clips.skeleton_parents(self.read(skeleton))
            pose = clips.world_pose(clips.local_pose(clips.parse_clip(self.read(idle + '.b-spline'))[0], gun_names, 0),
                                    parents, gun_names)
            added = handling.Motion(self.read(hands + '.b-spline'), self.names) if hands else None
            self.guns[name] = (meshes, pose, added, self.hung(name, pose, added))
        return self.guns[name]

    def hung(self, name, pose, added):
        """The gun's skeleton on the player's `Weapon` bone: where its contact bones meet the hands of
        its own stance (0.26g's clips put the hands on them). That is half a turn about Y for most
        guns; the AK-74N's and the PKP's item clips stand on the bone as they are."""
        local = self.motion(self.live, make_pack.STAND).local(0.0)
        if added is not None:
            for bone, (r, p) in added.local(0.0).items():
                local[bone] = (local[bone][0] @ r, local[bone][1] + p)
        world = self.rig.world(local)
        gap = lambda turn: max(float(np.linalg.norm((handling.matrix(*pose[side.lower() + '_hand_cont']) @ turn @ world[handling.GUN]
                                                     - world[side + 'Hand'])[3, :3])) for side in handling.SIDES)
        turn = min((handling.matrix(clips.rotation([0, math.pi, 0]), [0, 0, 0]), np.eye(4)), key=gap)
        if gap(turn) > 0.002:
            raise ValueError('%s: its stance does not hold it by its contact bones (%.0f mm off)' % (name, 1000 * gap(turn)))
        return turn

    def motion(self, tree, name, donor=False):
        header = {'event_header': self.spec.event_header} if donor else {}
        return handling.Motion((tree / (name + '.b-spline')).read_bytes(), self.names, **header)

    def clip(self, gun, group, index):
        """A shown slot: its columns (motion, rig, the hands clip added, kind), whether it loops, the
        made clip's name."""
        if (gun, group, index) not in self.guns:
            self.guns[(gun, group, index)] = self.columns_of(gun, group, index)
        return self.guns[(gun, group, index)]

    def columns_of(self, gun, group, index):
        folder, groups, slots, ours, theirs = self.sets[GUNS[gun][0]]
        slot, g = slots[(group, index)], groups.get(group, groups['stand'])
        donor_name = theirs[group + '_hud'][slot.donor_index]
        variants = dict(make_pack.variants(folder, slot, g))
        variant = gun if gun in variants else folder
        dest = self.spec.dest(variant, donor_name)
        body, donor = self.motion(self.live, ours[group][index]), self.motion(self.donor, donor_name, True)
        donor_added = g.donor_added and self.motion(self.donor, g.donor_added, True)
        added = self.gun(gun)[2]
        columns = [(body, self.rig, added, 'body'), (donor, self.donor_rig, donor_added, 'donor'),
                   (self.motion(self.pack, dest), self.rig, added, 'made')]
        if self.place:
            # the port again, the gun at rest with its grip on the donor's grip in the view: previews only
            shift = handling.phase_shift(self.rig, body, donor, donor_rig=self.donor_rig)[0] if slot.loop else None
            r = handling.Retarget(self.rig, body, donor, self.motion(self.live, g.stance),
                                  self.motion(self.donor, g.donor_stance, True),
                                  added if variant != folder else g.added and self.motion(self.live, g.added),
                                  shift, self.donor_rig, donor_added)
            grip0, grip1 = r.stance.hand[handling.GRIP], r.donor_stance.hand[handling.GRIP]
            r.stance.gun = np.linalg.inv(grip0) @ grip1 @ r.donor_stance.gun
            columns.append((r, self.rig, added, 'place'))
        return columns, slot.loop, dest.removeprefix(W)

    def pose(self, gun, column, share):
        """The player's and the gun's bones in model space, the gun's root and the camera, `share` of
        the way through the clip."""
        motion, rig, added, kind = column
        local = motion.sample(motion.body.length * share) if kind == 'place' else motion.local(motion.length * share)
        if added is not None:
            for bone, (r, p) in added.local(0.0).items():
                local[bone] = (local[bone][0] @ r, local[bone][1] + p)
        world = rig.world(local)
        _, gun_pose, _, hung = self.gun(gun)
        root = hung @ world[handling.GUN]
        split = lambda bones: {n: (m[:3, :3], m[3, :3]) for n, m in bones.items()}
        gun_world = {n: handling.matrix(r, p) @ root for n, (r, p) in gun_pose.items()}
        return split(world), split(gun_world), root, rig.eye(world)

    def tile(self, gun, column, share, label):
        world, gun_world, _, eye = self.pose(gun, column, share)
        meshes = [(m.pose(world), m.triangles, m.color) for m in self.character.fp]
        meshes += [(m.pose(gun_world), m.triangles, m.color) for m in self.gun(gun)[0]]
        return draw(meshes, eye[3, :3], eye[:3, :3], label)

    def in_view(self, gun, column, share):
        _, _, root, eye = self.pose(gun, column, share)
        to_view = lambda p: (p - eye[3, :3]) @ eye[:3, :3].T
        return to_view(root[3, :3]), to_view((np.r_[MUZZLE, 1.0] @ root)[:3])


scene = None


def job(args):
    gun, group, index, column, share, label = args
    columns, _, _ = scene.clip(gun, group, index)
    return scene.tile(gun, columns[column], share, label)


def main():
    global scene
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('donor_build', choices=sorted(make_pack.DONORS))
    for arg in ('port', 'assets', 'guns_tree', 'live', 'donor', 'pack', 'out'):
        parser.add_argument(arg, type=Path)
    parser.add_argument('--place', action='store_true')
    parser.add_argument('--jobs', type=int, default=4)
    parser.add_argument('--guns', default=','.join(GUNS))
    parser.add_argument('--clips')
    parser.add_argument('--no-films', action='store_true')
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    scene = Scene(args.donor_build, args.port.resolve(), args.assets, args.guns_tree, args.live, args.donor, args.pack, args.place)
    shown = [s for s in SHOWN[args.donor_build] if not args.clips or '%s.%d' % s[:2] in args.clips.split(',')]
    metrics = ['gun\tclip\tcolumn\tgun origin moves (mm: right, up, forward)\tmuzzle end moves (mm)']
    count = len(scene.columns)
    with multiprocessing.Pool(args.jobs) as pool:
        for gun in args.guns.split(','):
            for group, index, stride in shown:
                if (group, index) not in scene.sets[GUNS[gun][0]][2]:
                    continue
                columns, loop, made = scene.clip(gun, group, index)
                stem = '%s_%s_%s' % (gun, group, made.split('/')[-1])
                for c, column in enumerate(columns):
                    places = np.array([np.r_[scene.in_view(gun, column, i / 48)] for i in range(48 + (not loop))])
                    span = (places.max(axis=0) - places.min(axis=0)) * 1000
                    metrics.append('%s\t%s\t%s\t%.1f, %.1f, %.1f\t%.1f, %.1f, %.1f' % (gun, made, scene.columns[c], *span))
                length = columns[0][0].length
                shares = [f / length for f in np.arange(0, length + (0 if loop else 1e-6), stride)]
                tiles = pool.map(job, [(gun, group, index, c, s, '%s  %s  %s  frame %g' % (scene.columns[c], gun, made, s * length))
                                       for c in range(count) for s in shares])
                sheet = Image.new('RGB', (TILE[0] * len(shares), TILE[1] * count))
                for i, image in enumerate(tiles):
                    sheet.paste(image, (TILE[0] * (i % len(shares)), TILE[1] * (i // len(shares))))
                sheet.save(args.out / (stem + '.png'))
                if not args.no_films:
                    steps = int(round(length)) + (0 if loop else 1)
                    tiles = pool.map(job, [(gun, group, index, c, min(i / length, 1.0), '%s  %s' % (scene.columns[c], made))
                                           for i in range(steps) for c in range(count)])
                    with tempfile.TemporaryDirectory() as folder:
                        for i in range(steps):
                            frame = Image.new('RGB', (TILE[0] * count, TILE[1]))
                            for c in range(count):
                                frame.paste(tiles[count * i + c], (TILE[0] * c, 0))
                            frame.save(Path(folder) / ('%05d.png' % i))
                        subprocess.run(['ffmpeg', '-loglevel', 'error', '-y', '-stream_loop', '3' if loop else '2',
                                        '-framerate', '30', '-i', str(Path(folder) / '%05d.png'), '-pix_fmt', 'yuv420p',
                                        '-crf', '18', str(args.out / (stem + '.mp4'))], check=True)
                print(stem, flush=True)
    (args.out / 'metrics.tsv').write_text('\n'.join(metrics) + '\n')


if __name__ == '__main__':
    main()
