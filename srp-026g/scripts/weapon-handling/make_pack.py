#!/usr/bin/env python3
"""Build a weapon-handling pack: another build's first-person weapon handling for 0.26g's rifles and
pistols, on 0.26g's own movement clips (docs/notes/weapon-handling-069.md, weapon-handling-021.md).

    make_pack.py <donor> <vostok-port> <donor volumes (.split)> <live 0.26g (.split: the stock db and
                 every published patch, in order)> <new pack folder>

    make_pack.py <donor> --trees <vostok-port> <donor tree> <live tree> <new pack folder>
        the same from two folders of files at their game paths (`extract-bundle`'s `overlay`)

<donor>: 069 (pack weapon-handling-069: 0.69d0's standing idle, runs and sprints) or 021 (pack
weapon-handling-021: 0.21d's runs, aimed and crouched runs, and the rifles' sprints and jumps). Needs numpy; for 069
vostok-port must read 0.69d's compact configs (resource-porter port/069d or later).
Prints, per made clip, the donor's loop at the body clip's frame 0, how alike the two foot cycles
are there, the longest reach of an arm (a share of its length), how far the chest stays from the
donor's place under the eye (0.26g's hips lean away from it), how far the made tracks turn from
the motion between two samples, and how far the donor moves and turns its gun in its view from its
stance (what the made clip gives 0.26g's gun).
"""
import argparse
import json
import math
import re
import subprocess
import sys
import tempfile
from collections import defaultdict
from dataclasses import dataclass
from hashlib import sha256
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import handling  # noqa: E402
from handling import ce, clips  # noqa: E402

CLIPS = 'animations/single/weapons/'
SKELETON = 'animations/skeletons/scavengers_01.skeleton'
RIFLES = 'gameplay/items/weapons/common/rifles.user_animations'
PISTOLS = 'gameplay/items/weapons/common/pistols_new.user_animations'
AK, TT = CLIPS + 'ak/player/', CLIPS + 'tt33/player/'
STAND = AK + 'stand/3rd_view/on_site/on_site_idle'
LIVE = (RIFLES, PISTOLS, SKELETON, AK, TT)  # what a build reads of 0.26g
ROW = '%s\t%s\t%s\t%g\t%g\t%.3f\t%.2f\t%.2f\t%.3f\t%.1f\t%.3f\t%.1f\t%.1f'


@dataclass(frozen=True)
class Group:
    """How the slots of a group are matched: the still clips their moves are taken from (0.26g's and
    the donor's, frame 0) and the reference hands clips added on each (None: none)."""
    stance: str
    donor_stance: str
    added: str = None
    donor_added: str = None


@dataclass(frozen=True)
class Slot:
    """A `_hud` entry made: its group, its index in 0.26g's set and in the donor's, whether it loops."""
    group: str
    index: int
    donor_index: int
    loop: bool = True


@dataclass(frozen=True)
class Donor:
    id: str
    version: str
    description: str
    clips: str          # every donor clip a slot names is under it
    dest: object        # (the set's pack folder, a donor clip's name) -> the made clip's name
    rig: object         # (names, the live tree, the donor tree) -> the donor's handling.Rig
    event_header: int   # a donor clip's event header (handling.Motion)
    sets: dict          # set -> (its pack folder, {group: Group}: a group not named is matched as 'stand', its slots)
    extract: tuple      # the donor's paths a build reads
    idle_frames: int = None  # stand[0]: 0.26g's still idle made as long as the donor's breathing one


def live_rig(names, live, donor):
    return handling.Rig(names, clips.skeleton_parents((live / SKELETON).read_bytes()))


def own_rig(eye):
    return lambda names, live, donor: handling.Rig(names, clips.skeleton_parents((donor / SKELETON).read_bytes()), eye)


# 0.69d0: one stance a set (0.69d's pistols have their own), the standing idle, each direction's run
# and its copy played while firing (0.69d has nine clips a direction: three more looks), the three
# sprints. Its rig is 0.26g's.
D069 = CLIPS + 'base/player/1st_view/'
SLOTS_069 = tuple([Slot('stand', 0, 0)] + [Slot('stand', 6 * d + r, 9 * d + r) for d in range(1, 9) for r in (0, 1)]
                  + [Slot('sprint', i, i) for i in (0, 2, 4)])
V069 = Donor(
    id='weapon-handling-069', version='2',
    description="0.69d's first-person weapon handling for the rifles' and pistols' standing idle, runs and "
                "sprints, on 0.26g's movement clips (scripts/weapon-handling-069/make_pack.py)",
    clips=D069,
    dest=lambda folder, name: CLIPS + 'srp_handling_069/' + folder + '/' + name.removeprefix(D069).replace('/pistol/', '/'),
    rig=live_rig, event_header=12,
    sets={RIFLES: ('rifles', {'stand': Group(STAND, D069 + 'stand/on_site_idle')}, SLOTS_069),
          PISTOLS: ('pistols', {'stand': Group(STAND, D069 + 'stand/pistol/on_site_idle',
                                               TT + 'stand/3rd_view/on_site/hands_only/idle')}, SLOTS_069)},
    extract=(RIFLES, PISTOLS, D069), idle_frames=200)


def groups_021(added, donor_added, donor_aimed):
    """0.21d's groups, each matched on its own still clip in both builds (the gun at rest where each
    holds it in that group). 0.21d adds a pistol's aimed hands clip in the aimed groups (wpn_tt_33's
    idle.user_animations: first view stand, aimed, crouch, crouched aimed), 0.26g one clip in all."""
    still = {'stand': ('stand/3rd_view/on_site/on_site_idle', 'stand/1st_view/on_site/on_site_idle'),
             'aimed_stand': ('stand/3rd_view/on_site/aimed_on_site_idle', 'stand/1st_view/on_site/aimed_on_site_idle'),
             'crouch': ('crouch/3rd_view/on_site_idle', 'crouch/1st_view/on_site_idle'),
             'aimed_crouch': ('crouch/3rd_view/aimed_on_site_idle', 'crouch/1st_view/aimed_on_site_idle')}
    return {g: Group(AK + ours, AK + theirs, added, donor_aimed if g.startswith('aimed') else donor_added)
            for g, (ours, theirs) in still.items()}


# 0.21d: three clips a direction (move, fire, look: 3d + r) against 0.26g's six (6d + r). The looks
# are additive clips scrubbed by the pitch (0.21d's runs' are its still one's): not made. Direction
# 0 (the idles and their fire clips) does not move in 0.21d's first view: not made. The rifles'
# on-site jumps and landings by their names, in the same places (4d and 4d + 2, nine directions).
# Not made (docs/notes/weapon-handling-021.md): the sprint jumps (0.26g's hips lean too far for
# 0.21d's chest), the pistols' sprints and jumps (the pistols' own clips, which hold the gun without
# its hands clip and elsewhere on it than the hands clip does).
RUNS_021 = tuple(Slot(g, 6 * d + r, 3 * d + r) for g in ('stand', 'aimed_stand', 'crouch', 'aimed_crouch')
                 for d in range(1, 9) for r in (0, 1))
V021 = Donor(
    id='weapon-handling-021', version='1',
    description="0.21d's first-person weapon handling for the rifles' and pistols' runs, aimed and crouched "
                "runs, and the rifles' sprints and on-site jumps, on 0.26g's movement clips "
                "(scripts/weapon-handling/make_pack.py 021)",
    clips=CLIPS,
    dest=lambda folder, name: (CLIPS + 'srp_handling_021/' + folder + '/'
                               + re.sub(r'^(ak|tt33)/player/', '', name.removeprefix(CLIPS)).replace('/1st_view/', '/')),
    rig=own_rig(handling.head_camera), event_header=ce.CLIP_EVENT,
    sets={RIFLES: ('rifles', groups_021(None, None, None),
                   RUNS_021 + tuple(Slot('sprint', i, i) for i in (0, 2, 4))
                   + tuple(Slot('jump', 4 * d + r, 4 * d + r, False) for d in range(9) for r in (0, 2))),
          PISTOLS: ('pistols', groups_021(TT + 'stand/3rd_view/on_site/hands_only/idle',
                                          TT + 'stand/1st_view/on_site/hands_only/idle',
                                          TT + 'stand/1st_view/on_site/hands_only/aimed_idle'), RUNS_021)},
    extract=(RIFLES, PISTOLS, SKELETON, AK, TT))
DONORS = {'069': V069, '021': V021}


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


def build(spec, port, donor, live, out):
    names_file = (live / (STAND + '.bones_names')).read_bytes()
    names = clips.parse_names(names_file)
    rig, donor_rig = live_rig(names, live, donor), spec.rig(names, live, donor)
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
                raise ValueError(f'{name}: the donor names other bones, or in another order')
            checked.add(sha256(bones).digest())
        return handling.Motion((donor / (name + '.b-spline')).read_bytes(), names, event_header=spec.event_header)

    operations, files, report = [], {}, []
    for path, (folder, groups, slots) in spec.sets.items():
        ours, theirs = string_arrays(port, live / path), string_arrays(port, donor / path)
        values = {}
        for slot in slots:
            group = groups.get(slot.group, groups['stand'])
            name, donor_name = ours[slot.group + '_hud'][slot.index], theirs[slot.group + '_hud'][slot.donor_index]
            if ours[slot.group][slot.index] != name:
                raise ValueError(f'{path} {slot.group}[{slot.index}]: the first view no longer plays the body clip')
            if not donor_name.startswith(spec.clips):
                raise ValueError(f'{path} {slot.group}_hud[{slot.donor_index}]: unexpected donor {donor_name}')
            dest = spec.dest(folder, donor_name)
            values[f'{slot.group}_hud.{slot.index}'] = 'resources/' + dest
            source, motion = body(name), donor_clip(donor_name)
            if (slot.group, slot.index) == ('stand', 0) and spec.idle_frames:
                if motion.length != spec.idle_frames:
                    raise ValueError(f'{donor_name}: {motion.length} frames')
                source = handling.Motion(handling.stretched(source, spec.idle_frames, [0, spec.idle_frames / 2]), names)
                shift, likeness, unshifted = 0.0, 1.0, 1.0
            elif slot.loop:
                shift, likeness, unshifted = handling.phase_shift(rig, source, motion, donor_rig=donor_rig)
            else:
                shift, likeness, unshifted = 0.0, math.nan, math.nan
            retarget = handling.Retarget(rig, source, motion, body(group.stance), donor_clip(group.donor_stance),
                                         group.added and body(group.added), shift, donor_rig,
                                         group.donor_added and donor_clip(group.donor_added))
            made = handling.made_clip(source, retarget.tracks(slot.loop))
            if files.setdefault(dest, made) != made:
                raise ValueError(f'{dest}: two slots make it otherwise')
            report.append((dest.removeprefix(CLIPS), name.removeprefix(CLIPS), donor_name.removeprefix(spec.clips),
                           source.length, motion.length, shift, likeness, unshifted, retarget.reach,
                           1000 * retarget.short, math.degrees(retarget.error), 1000 * retarget.moved,
                           math.degrees(retarget.turned)))
            print(ROW % report[-1], file=sys.stderr, flush=True)
        operations.append({'op': 'config_set', 'path': path, 'values': values})

    assets = []
    for dest, data in sorted(files.items()):
        for ext, content in (('.b-spline', data), ('.bones_names', names_file)):
            file = out / 'files' / (dest + ext)
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_bytes(content)
            assets.append({'op': 'add_file', 'path': dest + ext})
    manifest = {
        'format_version': 1, 'id': spec.id, 'version': spec.version, 'target_build': '0.26g',
        'description': spec.description, 'operations': assets + operations}
    (out / 'pack.json').write_text(json.dumps(manifest, indent=2) + '\n')
    print('clip\tbody (0.26g)\tdonor (1st view)\tframes\tdonor frames\tdonor loop at frame 0\t'
          'feet alike\tunshifted\tarm reach\tchest short (mm)\tfit (degrees)\tdonor gun moves (mm)\t(degrees)')
    for row in report:
        print(ROW % row)
    print(f"{len(files)} clips, {sum(len(op['values']) for op in operations)} set entries; "
          f"pack.json {sha256((out / 'pack.json').read_bytes()).hexdigest()}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('donor_build', choices=sorted(DONORS))
    parser.add_argument('--trees', action='store_true')
    for arg in ('port', 'donor', 'live', 'out'):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    spec = DONORS[args.donor_build]
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    port = args.port.resolve()
    with tempfile.TemporaryDirectory(dir=args.out.parent) as temp:
        work = Path(temp)
        donor, live = args.donor, args.live
        if not args.trees:
            donor = extract(port, args.donor, spec.extract, work / 'donor')
            live = extract(port, args.live, LIVE, work / 'live')
        build(spec, port, donor, live, work / 'pack')
        (work / 'pack').rename(args.out)


if __name__ == '__main__':
    main()
