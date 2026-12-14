#!/usr/bin/env python3
"""The second set (make_pack.py set021) against the donor's own pairs, offline, from the packed bytes.

    compare_set.py <vostok-port> <donor tree> <live tree> <pack folder> <guns tree>

<donor tree>, <live tree>: make_pack.py's (`--trees`); <guns tree>: preview.py's. Per action kind
(each made clip once):

- the body clips: the hit model's 19 targets (the live `hit_targets`, each a place on its bone)
  as the made clip puts them on 0.26g's rig, against the donor's own body clip on its rig, every
  quarter frame: the largest and the mean distance, mm, of the head (brain, face), the neck, the
  trunk (Spin, Chest), the legs, the upper arms and forearms, the hands. A pistol's clips with each
  build's TT-33 hands clip of the group added, as each game adds it;
- the first-person clips: their eye (`Item`) against the donor's camera (`handling.head_camera`),
  every quarter frame, mm and degrees;
- how many made clips have the donor's length and events (`clip_follows` already refuses any other).

Then what the simulation gets: the eye's height in each still group, and each run's and sprint's
root motion, metres a second, against 0.26g's clip of the slot. Last, what 0.26g's guns' hands clips
do over the made clips: each gun's hands clip (preview.GUNS) and the AK's and TT-33's reloads and
draws, added over the made still clips and run, against over 0.26g's own clip of the slot (where they
fit): how far they put each hand from its place on the gun (mm, the largest over the clip).
"""
import argparse
import math
import re
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import handling  # noqa: E402
import make_pack  # noqa: E402
import preview  # noqa: E402
from handling import ce, clips  # noqa: E402

FPS = 30.0
PARTS = {'head': ('Head',), 'neck': ('Neck',), 'trunk': ('Spin', 'Chest'),
         'legs': ('LeftUpLeg', 'RightUpLeg', 'LeftLeg', 'RightLeg', 'LeftFoot', 'RightFoot'),
         'arms': ('LeftArm', 'RightArm', 'LeftForeArm', 'RightForeArm'), 'hands': ('LeftHand', 'RightHand')}
GROUPS = {'stand': 'runs', 'aimed_stand': 'aimed runs', 'crouch': 'crouched runs', 'aimed_crouch': 'crouched aimed runs'}


def hit_targets(port, path):
    """[(bone, its place on the bone)] of a `hit_targets` config."""
    leaves = subprocess.check_output([port, 'dump-config', '--file', path, '--leaves'], text=True)
    found = defaultdict(dict)
    for line in leaves.splitlines():
        m = re.fullmatch(r'hit_targets\[(\d+)\]\.(\w+)\t(\w+):(.*)', line)
        if m:
            found[int(m[1])][m[2]] = m[4]
    return [(t['animation_bone'].strip('"'), np.array(eval(t['position']))) for _, t in sorted(found.items())]


def kind(pair):
    if pair.group in GROUPS:
        return 'idles' if pair.index < 6 else GROUPS[pair.group]
    if pair.group == 'sprint':
        return 'sprints'
    return ('sprint ' if pair.index >= 36 else '') + ('jumps' if pair.index % 4 == 0 else 'landings')


def turn(a, b):
    return math.degrees(math.acos(min(max((np.trace(a[:3, :3] @ b[:3, :3].T) - 1) / 2, -1.0), 1.0)))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    for arg in ('port', 'donor', 'live', 'pack', 'guns'):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    port, donor, live, pack = args.port.resolve(), args.donor, args.live, args.pack / 'files'
    spec = make_pack.SET021
    names = clips.parse_names((live / (make_pack.STAND + '.bones_names')).read_bytes())
    rig = make_pack.live_rig(names, live, donor)
    donor_rig = make_pack.own_rig(handling.head_camera)(names, live, donor)
    targets = hit_targets(port, live / make_pack.HIT_TARGETS)
    read = {}

    def motion(tree, name):
        if (tree, name) not in read:
            read[tree, name] = handling.Motion((tree / (name + '.b-spline')).read_bytes(), names)
        return read[tree, name]

    def pose(clip, hands, t, on):
        """A clip's model-space bones at frame t on a rig, a hands clip added as the game adds one."""
        local = clip.local(t)
        if hands:
            for bone, (r, p) in hands.local(0.0).items():
                local[bone] = (local[bone][0] @ r, local[bone][1] + p)
        return on.world(local)

    bodies, eyes, timing, made_bodies, seen = defaultdict(lambda: defaultdict(list)), defaultdict(list), defaultdict(int), defaultdict(int), set()
    heights, speeds = [], []
    for path, (folder, _, hands_of, pairs) in spec.sets.items():
        ours, theirs = make_pack.string_arrays(port, live / path), make_pack.string_arrays(port, donor / path)
        for pair in pairs:
            for entry, group in zip((pair.group + '_hud', pair.group), hands_of[pair.hands]):
                name = theirs[entry][pair.donor_index]
                made = spec.dest(folder, name)
                if made in seen:
                    continue
                seen.add(made)
                key = (folder, kind(pair))
                theirs_clip, made_clip = motion(donor, name), motion(pack, made)
                timing[key, made_clip.length == theirs_clip.length and made_clip.events == theirs_clip.events] += 1
                made_bodies[key] += entry == pair.group
                steps = int(round(made_clip.length * 4))
                for i in range(steps + 1):
                    t = made_clip.length * i / steps
                    if entry == pair.group:
                        a = pose(made_clip, motion(live, group.added) if group.added else None, t, rig)
                        b = pose(theirs_clip, motion(donor, group.donor_added) if group.donor_added else None, t, donor_rig)
                        for part, bones in PARTS.items():
                            for bone, place in targets:
                                if bone in bones:
                                    there = lambda w: (np.r_[place, 1.0] @ w[bone])[:3]
                                    bodies[key][part].append(1000 * float(np.linalg.norm(there(a) - there(b))))
                    else:
                        a = rig.world(made_clip.local(t))
                        camera = handling.head_camera(donor_rig.world(theirs_clip.local(t)))
                        eyes[key].append((1000 * float(np.linalg.norm(a[handling.EYE][3, :3] - camera[3, :3])),
                                          turn(a[handling.EYE], camera)))
                if entry == pair.group + '_hud' and pair.group in GROUPS and pair.index % 6 == 0:
                    there = motion(live, ours[entry][pair.index])
                    if pair.index == 0:
                        heights.append((folder, pair.group, 1000 * rig.world(made_clip.local(0.0))[handling.EYE][3, 1],
                                        1000 * rig.world(there.local(0.0))[handling.EYE][3, 1]))
                    elif pair.group == 'stand':
                        speeds.append((folder, ours[entry][pair.index].removeprefix(make_pack.CLIPS), travel(made_clip),
                                       travel(there)))
                if entry == pair.group + '_hud' and pair.group == 'sprint':
                    there = motion(live, ours[entry][pair.index])
                    speeds.append((folder, ours[entry][pair.index].removeprefix(make_pack.CLIPS), travel(made_clip), travel(there)))

    print('family\tkind\tclips\t' + '\t'.join('%s largest / mean (mm)' % part for part in PARTS))
    for (folder, what), parts in sorted(bodies.items()):
        print('%s\t%s\t%d\t%s' % (folder, what, made_bodies[folder, what],
                                  '\t'.join('%.1f / %.1f' % (max(v), sum(v) / len(v)) for v in parts.values())))
    print('\nfamily\tkind\teye from the donor camera, largest (mm)\t(degrees)')
    for (folder, what), v in sorted(eyes.items()):
        print('%s\t%s\t%.2f\t%.3f' % (folder, what, max(d for d, _ in v), max(a for _, a in v)))
    print('\nlength and events the donor\'s: %d clips, otherwise %d' % (
        sum(n for (_, same), n in timing.items() if same), sum(n for (_, same), n in timing.items() if not same)))
    print('\nfamily\tgroup\teye height at rest (mm)\t0.26g\'s')
    for row in heights:
        print('%s\t%s\t%.0f\t%.0f' % row)
    print('\nfamily\tclip (0.26g)\troot motion (m/s, frames)\t0.26g\'s')
    for folder, name, (speed, frames), (speed0, frames0) in speeds:
        print('%s\t%s\t%.3f (%g)\t%.3f (%g)' % (folder, name, speed, frames, speed0, frames0))

    layers = {make_pack.RIFLES: [(g, hands) for g, (path, _, _, _, hands) in preview.GUNS.items() if path == make_pack.RIFLES and hands]
              + [('AK reload', make_pack.AK + 'stand/3rd_view/on_site/hands_only/reload'),
                 ('AK draw', make_pack.AK + 'stand/3rd_view/on_site/hands_only/show')],
              make_pack.PISTOLS: [(g, hands) for g, (path, _, _, _, hands) in preview.GUNS.items() if path == make_pack.PISTOLS]
              + [('TT-33 reload', make_pack.TT + 'stand/3rd_view/on_site/hands_only/reload')]}
    print('\nfamily\tclip (0.26g)\tadded\tbody: left / right hand off (mm)\tfirst view')
    for path, (folder, _, _, pairs) in spec.sets.items():
        ours, theirs = make_pack.string_arrays(port, live / path), make_pack.string_arrays(port, donor / path)
        for pair in pairs:
            if pair.group not in GROUPS or pair.index not in (0, 6) or (pair.group != 'stand' and pair.index):
                continue
            for gun, clip in layers[path]:
                layer = handling.Motion(next(t for t in (args.guns, live) if (t / (clip + '.b-spline')).exists()).joinpath(clip + '.b-spline').read_bytes(), names)
                cells = []
                for entry in (pair.group, pair.group + '_hud'):
                    mine = motion(pack, spec.dest(folder, theirs[entry][pair.donor_index]))
                    base = motion(live, ours[entry][pair.index])
                    t = 6.0 if pair.index else 0.0
                    worst = [0.0, 0.0]
                    for i in range(int(layer.length) + 1 if clip.startswith(make_pack.AK) or 'reload' in clip else 1):
                        x = layer.local(float(i))
                        on = lambda clip: rig.world(handling.with_hands(clip.local(t), x))
                        a, b = on(base), on(mine)
                        for k, side in enumerate(handling.SIDES):
                            held = lambda w: (w[side + 'Hand'] @ np.linalg.inv(w[handling.GUN]))[3, :3]
                            worst[k] = max(worst[k], 1000 * float(np.linalg.norm(held(a) - held(b))))
                    cells.append('%.0f / %.0f' % tuple(worst))
                print('%s\t%s\t%s\t%s' % (folder, ours[pair.group][pair.index].removeprefix(make_pack.CLIPS), gun, '\t'.join(cells)))


def travel(motion):
    """The root's speed over a loop, m/s, and the loop's frames."""
    a = motion.local(0.0, {'object_movement'})['object_movement'][1]
    b = motion.local(motion.length, {'object_movement'})['object_movement'][1]
    return float(np.linalg.norm(b - a)) / (motion.length / FPS), motion.length


if __name__ == '__main__':
    main()
