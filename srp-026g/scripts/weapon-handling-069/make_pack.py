#!/usr/bin/env python3
"""Build the weapon-handling-069 pack: 0.69d's first-person weapon handling (the standing idle, the
runs, the sprints) for 0.26g's rifles and pistols, on 0.26g's own movement clips
(docs/notes/weapon-handling-069.md).

    make_pack.py <vostok-port> <0.69d volumes (.split)> <live 0.26g (.split: the stock db and every
                 published patch, in order)> <new pack folder>

    make_pack.py --trees <vostok-port> <donor tree> <live tree> <new pack folder>
        the same from two folders of files at their game paths (`extract-bundle`'s `overlay`)

Needs numpy; vostok-port must read 0.69d's compact configs (resource-porter port/069d or later).
Prints, per made clip, the donor's loop at the body clip's frame 0, how alike the two foot cycles
are there, the longest reach of an arm (a share of its length), how far the chest stays from 0.69d's
place under the eye (0.26g's hips lean away from it) and how far the made tracks turn from the
motion between two samples.
"""
import argparse
import json
import math
import re
import subprocess
import sys
import tempfile
from collections import defaultdict
from hashlib import sha256
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import handling  # noqa: E402
from handling import ce, clips  # noqa: E402

ID, VERSION = 'weapon-handling-069', '2'
CLIPS = 'animations/single/weapons/'
DONOR = CLIPS + 'base/player/1st_view/'
DEST = CLIPS + 'srp_handling_069/'
SKELETON = 'animations/skeletons/scavengers_01.skeleton'
STANCE = CLIPS + 'ak/player/stand/3rd_view/on_site/on_site_idle'
# A set of 0.26g: its folder in the pack, the stance 0.69d's first view holds its guns in, and the
# hands clip 0.26g's guns of the set stand on over STANCE (None: the stance itself). 0.26g's rifles
# and pistols stand on one clip, a pistol by its own hands clip added to it: the TT-33's is the
# pistols' reference (handling.Retarget's `added`); 0.69d's pistols have a stance of their own.
SETS = {
    'gameplay/items/weapons/common/rifles.user_animations': ('rifles', 'stand/on_site_idle', None),
    'gameplay/items/weapons/common/pistols_new.user_animations':
        ('pistols', 'stand/pistol/on_site_idle', CLIPS + 'tt33/player/stand/3rd_view/on_site/hands_only/idle'),
}
ROLES, DONOR_ROLES = 6, 9  # clips a direction of a stand group: 0.26g's, 0.69d's (three more looks)
IDLE_FRAMES = 200          # 0.69d's standing idle, and the intervals 0.26g's still idle has, as long
# (group, 0.26g's index, 0.69d's index): the standing idle, each direction's run and its copy played
# while firing, the three sprints.
SLOTS = ([('stand', 0, 0)]
         + [('stand', ROLES * d + r, DONOR_ROLES * d + r) for d in range(1, 9) for r in (0, 1)]
         + [('sprint', i, i) for i in (0, 2, 4)])


def string_arrays(port, path):
    dump = subprocess.check_output([port, 'dump-config', '--file', path, '--leaves'], text=True)
    arrays = defaultdict(list)
    for line in dump.splitlines():
        m = re.fullmatch(r'(\w+)\[(\d+)\]\tstring:(.*)', line)
        if m:
            group, index, value = m.groups()
            if int(index) != len(arrays[group]):
                raise ValueError(f'{path}: out-of-order {group}[{index}]')
            arrays[group].append(json.loads(value).removeprefix('resources/'))
    return arrays


def extract(port, db, prefixes, folder):
    args = [item for prefix in prefixes for item in ('--prefix', prefix)]
    subprocess.run([port, 'extract-bundle', '--db', db, *args, '--output', folder], check=True,
                   stdout=subprocess.DEVNULL)
    return folder / 'overlay'


def build(port, donor, live, out):
    names_file = (live / (STANCE + '.bones_names')).read_bytes()
    names = clips.parse_names(names_file)
    rig = handling.Rig(names, clips.skeleton_parents((live / SKELETON).read_bytes()))
    if any(b not in names for b in handling.handling_bones()) or rig.parents[handling.GUN] != rig.parents[handling.EYE]:
        raise ValueError('unexpected player rig')

    def body(name):
        if clips.parse_names((live / (name + '.bones_names')).read_bytes()) != names:
            raise ValueError(f'{name}: another rig')
        return handling.Motion((live / (name + '.b-spline')).read_bytes(), names)

    checked = set()

    def donor_clip(name):
        bones = (donor / (name + '.bones_names')).read_bytes()
        if sha256(bones).digest() not in checked:
            if string_arrays(port, donor / (name + '.bones_names'))['bones_names'] != names:
                raise ValueError(f'{name}: 0.69d names other bones, or in another order')
            checked.add(sha256(bones).digest())
        return handling.Motion((donor / (name + '.b-spline')).read_bytes(), names, event_header=12)

    stance = body(STANCE)
    operations, files, report = [], {}, []
    for path, (folder, donor_stance_name, hands) in SETS.items():
        ours, theirs = string_arrays(port, live / path), string_arrays(port, donor / path)
        donor_stance, added = donor_clip(DONOR + donor_stance_name), hands and body(hands)
        values = {}
        for group, index, donor_index in SLOTS:
            name, donor_name = ours[group + '_hud'][index], theirs[group + '_hud'][donor_index]
            if ours[group][index] != name:
                raise ValueError(f'{path} {group}[{index}]: the first view no longer plays the body clip')
            if not donor_name.startswith(DONOR):
                raise ValueError(f'{path} {group}_hud[{donor_index}]: unexpected donor {donor_name}')
            dest = DEST + folder + '/' + donor_name.removeprefix(DONOR).replace('/pistol/', '/')
            values[f'{group}_hud.{index}'] = 'resources/' + dest
            source, motion = body(name), donor_clip(donor_name)
            if (group, index) == ('stand', 0):
                if motion.length != IDLE_FRAMES:
                    raise ValueError(f'{donor_name}: {motion.length} frames')
                source = handling.Motion(handling.stretched(source, IDLE_FRAMES, [0, IDLE_FRAMES / 2]), names)
                shift, likeness, unshifted = 0.0, 1.0, 1.0
            else:
                shift, likeness, unshifted = handling.phase_shift(rig, source, motion)
            retarget = handling.Retarget(rig, source, motion, stance, donor_stance, added, shift)
            made = handling.made_clip(source, retarget.tracks())
            if files.setdefault(dest, made) != made:
                raise ValueError(f'{dest}: two slots make it otherwise')
            report.append((dest.removeprefix(DEST), name.removeprefix(CLIPS), donor_name.removeprefix(DONOR),
                           source.length, motion.length, shift, likeness, unshifted, retarget.reach,
                           1000 * retarget.short, math.degrees(retarget.error)))
        operations.append({'op': 'config_set', 'path': path, 'values': values})

    assets = []
    for dest, data in sorted(files.items()):
        for ext, content in (('.b-spline', data), ('.bones_names', names_file)):
            file = out / 'files' / (dest + ext)
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_bytes(content)
            assets.append({'op': 'add_file', 'path': dest + ext})
    manifest = {
        'format_version': 1, 'id': ID, 'version': VERSION, 'target_build': '0.26g',
        'description': "0.69d's first-person weapon handling for the rifles' and pistols' standing idle, "
                       "runs and sprints, on 0.26g's movement clips (scripts/weapon-handling-069/make_pack.py)",
        'operations': assets + operations}
    (out / 'pack.json').write_text(json.dumps(manifest, indent=2) + '\n')
    print('clip\tbody (0.26g)\tdonor (0.69d 1st_view)\tframes\tdonor frames\tdonor loop at frame 0\t'
          'feet alike\tunshifted\tarm reach\tchest short (mm)\tfit (degrees)')
    for row in report:
        print('%s\t%s\t%s\t%g\t%g\t%.3f\t%.2f\t%.2f\t%.3f\t%.1f\t%.3f' % row)
    print(f"{len(files)} clips, {sum(len(op['values']) for op in operations)} set entries; "
          f"pack.json {sha256((out / 'pack.json').read_bytes()).hexdigest()}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--trees', action='store_true')
    for arg in ('port', 'donor', 'live', 'out'):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    port = args.port.resolve()
    with tempfile.TemporaryDirectory(dir=args.out.parent) as temp:
        work = Path(temp)
        donor, live = args.donor, args.live
        if not args.trees:
            donor = extract(port, args.donor, [*SETS, DONOR], work / 'donor')
            live = extract(port, args.live, [*SETS, SKELETON, CLIPS + 'ak/player/', CLIPS + 'tt33/player/'],
                           work / 'live')
        build(port, donor, live, work / 'pack')
        (work / 'pack').rename(args.out)


if __name__ == '__main__':
    main()
