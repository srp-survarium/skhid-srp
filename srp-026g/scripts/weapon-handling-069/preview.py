#!/usr/bin/env python3
"""The offline previews of the weapon-handling-069 pack: each made clip in the first person beside
the clip 0.26g plays there today and 0.69d's own, on the 0.26g rig with a real gun in the hands.

    preview.py <assets> <guns tree> <live tree> <donor tree> <pack folder> <out folder> [jobs]

- <assets>: battery-hit/extract.sh's folder (the character's meshes and bind poses);
- <guns tree>: the guns' models, skeletons and idle clips at their game paths (GUNS below);
- <live tree>, <donor tree>: make_pack.py's two trees (`--trees`); the live one also holds each gun's
  hands idle clip.

A pose is put together as the game does (docs/notes/weapon-hands.md on fix/weapon-hands-on-gun): the
set's first-person clip, the gun's hands idle clip added on it (a bone's turn after the base's,
translations added: the TT-33's hands then lie on its two contact bones to 0.01 mm), the gun's own
skeleton on the player's `Weapon` bone turned half a turn about Y, the eye at `Item`. The columns:
"0.26g now" (the body clip, which the first view plays today), "0.69d" (its first-person clip on
0.69d's own stance: for the pistols no hands clip of 0.26g on it, the gun hung by its grip) and
"port" (the pack's clip). Out, per set and clip: <set>_<clip>.png (a strip over the
loop) and, with ffmpeg at hand, <set>_<clip>.mp4 (the loop at 30 frames a second, three times).
`metrics.tsv`: per clip and column, how far the gun's origin and its muzzle end move in the view.
"""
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
import handling  # noqa: E402
from handling import clips  # noqa: E402
import render  # noqa: E402  (battery-hit)
import rig as battery_rig  # noqa: E402  (battery-hit)

CLIPS = 'animations/single/weapons/'
STANCE = CLIPS + 'ak/player/stand/3rd_view/on_site/on_site_idle'
MADE = CLIPS + 'srp_handling_069/'
DONOR = CLIPS + 'base/player/1st_view/'
# set: (the gun's model, its skeleton, its idle clip, its hands idle clip (None: none), the donor's folder)
GUNS = {
    'rifles': ('models/weapons/remodel_069/ak_74m/ak_74m.skinned_model', 'animations/skeletons/weapons/ak.skeleton',
               CLIPS + 'ak/item/stand/3rd_view/idle', None, ''),
    'pistols': ('models/weapons/remodel_069/tt_33/tt_33.skinned_model', 'animations/skeletons/weapons/tt33.skeleton',
                CLIPS + 'tt33/item/stand/3rd_view/idle', CLIPS + 'tt33/player/stand/3rd_view/on_site/hands_only/idle',
                'pistol/'),
}
# made clip: (the body clip's family folder by set, its name there, frames between two tiles of the strip)
SHOWN = {
    'stand/on_site_idle_long': ('stand/3rd_view/on_site/on_site_idle', 40),
    'run/forward': ('stand/3rd_view/run/forward', 4),
    'run/left': ('stand/3rd_view/run/left', 4),
    'run/right': ('stand/3rd_view/run/right', 4),
    'run/backward': ('stand/3rd_view/run/backward', 4),
    'run/sprint_forward': ('stand/3rd_view/sprint/sprint', 3),
}
SPRINT_FAMILY = {'rifles': 'ak', 'pistols': 'tt33'}
TILE = (480, 270)
COLUMNS = ('0.26g now', '0.69d', 'port')
GUN_COLOR, MUZZLE = [70, 72, 78], np.array([0.0, 0.0, 0.5])
GRIP_BONE = 'right_hand_cont'  # a gun's bone the grip hand holds


class Scene:
    def __init__(self, assets, guns, live, donor, pack):
        self.live, self.donor, self.pack = Path(live), Path(donor), Path(pack) / 'files'
        self.character = battery_rig.Rig(assets)
        names = clips.parse_names((self.live / (STANCE + '.bones_names')).read_bytes())
        self.rig = handling.Rig(names, self.character.parents)
        self.names = names
        self.guns = {}
        for name, (model, skeleton, idle, hands, _) in GUNS.items():
            root = Path(guns) / model / 'render'
            bind = battery_rig.bind_pose((root / 'bind_pose').read_bytes())
            meshes = [battery_rig.Skinned(bind, f.read_bytes(), GUN_COLOR) for f in sorted(root.glob('*/converted_model'))]
            gun_names = clips.parse_names((Path(guns) / (idle + '.bones_names')).read_bytes())
            parents = clips.skeleton_parents((Path(guns) / skeleton).read_bytes())
            pose = clips.world_pose(clips.local_pose(clips.parse_clip((Path(guns) / (idle + '.b-spline')).read_bytes())[0],
                                                     gun_names, 0), parents, gun_names)
            added = handling.Motion((self.live / (hands + '.b-spline')).read_bytes(), names) if hands else None
            self.guns[name] = (meshes, pose, added)

    def motions(self, name, clip):
        """The three columns' first-person clips of a set's made clip."""
        body_name, _ = SHOWN[clip]
        if 'sprint' in clip:
            body_name = SPRINT_FAMILY[name] + '/player/' + body_name
        else:
            body_name = 'ak/player/' + body_name
        donor = DONOR + clip.replace('/', '/' + GUNS[name][4], 1) if GUNS[name][4] else DONOR + clip
        return (handling.Motion((self.live / (CLIPS + body_name + '.b-spline')).read_bytes(), self.names),
                handling.Motion((self.donor / (donor + '.b-spline')).read_bytes(), self.names, event_header=12),
                handling.Motion((self.pack / (MADE + name + '/' + clip + '.b-spline')).read_bytes(), self.names))

    def pose(self, name, motion, share, with_hands=True):
        """The player's and the gun's bones in model space, `share` of the way through the loop."""
        local = motion.local(motion.length * share)
        added = self.guns[name][2]
        if added is not None and with_hands:
            for bone, (r, p) in added.local(0.0).items():
                local[bone] = (local[bone][0] @ r, local[bone][1] + p)
        world = self.rig.world(local)
        root = handling.matrix(clips.rotation([0, math.pi, 0]), [0, 0, 0]) @ world[handling.GUN]
        if added is not None and not with_hands:
            # 0.69d hangs a pistol elsewhere from `Weapon` than 0.26g's model is made for: by its grip
            root = np.linalg.inv(handling.matrix(*self.guns[name][1][GRIP_BONE])) @ world[handling.GRIP + 'Hand']
        gun = {n: handling.matrix(r, p) @ root for n, (r, p) in self.guns[name][1].items()}
        split = lambda bones: {n: (m[:3, :3], m[3, :3]) for n, m in bones.items()}
        return split(world), split(gun), root

    def tile(self, name, motion, share, label, with_hands=True):
        world, gun, _ = self.pose(name, motion, share, with_hands)
        eye, axes = render.fp_camera(world)
        meshes = [(m.pose(world), m.triangles, m.color) for m in self.character.fp]
        meshes += [(m.pose(gun), m.triangles, m.color) for m in self.guns[name][0]]
        image, _ = render.draw(meshes, eye, axes, size=TILE)
        ImageDraw.Draw(image).text((6, 4), label, fill=(240, 240, 240))
        return image

    def in_view(self, name, motion, share, with_hands=True):
        """The gun's origin and a point half a metre down its barrel, in the eye's axes."""
        world, _, root = self.pose(name, motion, share, with_hands)
        eye, axes = render.fp_camera(world)
        return ((root[3, :3] - eye) @ np.array(axes).T,
                ((np.r_[MUZZLE, 1.0] @ root)[:3] - eye) @ np.array(axes).T)


scene = None


def job(args):
    name, clip, column, share, label = args
    motion = scene.motions(name, clip)[column]
    return scene.tile(name, motion, share, label, with_hands=column != 1)


def main():
    global scene
    assets, guns, live, donor, pack, out = sys.argv[1:7]
    jobs = int(sys.argv[7]) if len(sys.argv) > 7 else 8
    out = Path(out)
    out.mkdir(parents=True, exist_ok=True)
    scene = Scene(assets, guns, live, donor, pack)
    metrics = ['set\tclip\tcolumn\tgun origin moves (mm: right, up, forward)\tmuzzle end moves (mm)']
    with multiprocessing.Pool(jobs) as pool:
        for name in GUNS:
            for clip, (_, stride) in SHOWN.items():
                motions = scene.motions(name, clip)
                stem = '%s_%s' % (name, clip.split('/')[-1])
                for column, motion in enumerate(motions):
                    places = np.array([np.r_[scene.in_view(name, motion, i / 48, column != 1)] for i in range(48)])
                    span = (places.max(axis=0) - places.min(axis=0)) * 1000
                    metrics.append('%s\t%s\t%s\t%.1f, %.1f, %.1f\t%.1f, %.1f, %.1f' % (name, clip, COLUMNS[column], *span))
                # the strip: a row a column, a tile every `stride` frames of the body clip
                length = motions[0].length if 'idle' not in clip else motions[2].length
                shares = [f / length for f in np.arange(0, length, stride)]
                tiles = pool.map(job, [(name, clip, c, s, '%s  %s  %s  %d %%' % (COLUMNS[c], name, clip, round(100 * s)))
                                       for c in range(3) for s in shares])
                sheet = Image.new('RGB', (TILE[0] * len(shares), TILE[1] * 3))
                for i, image in enumerate(tiles):
                    sheet.paste(image, (TILE[0] * (i % len(shares)), TILE[1] * (i // len(shares))))
                sheet.save(out / (stem + '.png'))
                # the film: the loop at 30 frames a second (the idle at 15, played at 15)
                rate = 15 if 'idle' in clip else 30
                count = int(round(length * rate / 30))
                tiles = pool.map(job, [(name, clip, c, i / count, COLUMNS[c]) for i in range(count) for c in range(3)])
                with tempfile.TemporaryDirectory() as folder:
                    for i in range(count):
                        frame = Image.new('RGB', (TILE[0] * 3, TILE[1]))
                        for c in range(3):
                            frame.paste(tiles[3 * i + c], (TILE[0] * c, 0))
                        frame.save(Path(folder) / ('%05d.png' % i))
                    loops = 1 if 'idle' in clip else 4
                    subprocess.run(['ffmpeg', '-loglevel', 'error', '-y', '-stream_loop', str(loops - 1), '-framerate',
                                    str(rate), '-i', str(Path(folder) / '%05d.png'), '-pix_fmt', 'yuv420p', '-crf', '18',
                                    str(out / (stem + '.mp4'))], check=True)
                print(stem, flush=True)
    (out / 'metrics.tsv').write_text('\n'.join(metrics) + '\n')


if __name__ == '__main__':
    main()
