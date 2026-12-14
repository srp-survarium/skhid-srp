#!/usr/bin/env python3
"""Build a weapon-handling pack: another build's first-person weapon handling for 0.26g's rifles and
pistols, on 0.26g's own movement clips (docs/notes/weapon-handling-021.md).

    make_pack.py <donor> <vostok-port> <donor volumes (.split)> <live 0.26g (.split: the stock db and
                 every published patch, in order)> <new pack folder> [--jobs N]

    make_pack.py <donor> --trees <vostok-port> <donor tree> <live tree> <new pack folder> [--jobs N]
        the same from two folders of files at their game paths (`extract-bundle`'s `overlay`)

<donor>: 021 (weapon-handling-021), or set021 (animation-set-021: the second set, 0.21d's own pairs
for a player who plays 0.21d's set, in new set files no live config names; `--later` the 0.23h
volumes, or with --trees its tree, for its punch). --jobs: set021's clips made at once. Needs numpy.
Prints, per made clip, the donor's loop at the body clip's frame 0, how alike the two foot cycles
are there, the longest reach of an arm (a share of its length), how far the chest stays from the
donor's place under the eye (0.26g's hips lean away from it), how far the made tracks turn from
the motion between two samples, and how far the donor moves and turns its gun in its view from its
stance (what the made clip gives 0.26g's gun). set021 prints per clip its slot, its frames and how far
its tracks turn from the motion between two samples (handling.Own, handling.Layer).
"""
import argparse
import json
import math
import multiprocessing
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
PKP_HANDS = CLIPS + 'pkp_pecheneg_069d0/player/stand/3rd_view/on_site/hands_only/idle'
HIT_TARGETS = 'models/character/human/base/base_character_full.skinned_model/hit_targets'
LIVE = (RIFLES, PISTOLS, SKELETON, AK, TT, PKP_HANDS, HIT_TARGETS)  # what a build reads of 0.26g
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


def live_rig(names, live, donor):
    return handling.Rig(names, clips.skeleton_parents((live / SKELETON).read_bytes()))


def own_rig(eye):
    return lambda names, live, donor: handling.Rig(names, clips.skeleton_parents((donor / SKELETON).read_bytes()), eye)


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
    id='weapon-handling-021', version='4',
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
DONORS = {'021': V021}


@dataclass(frozen=True)
class Pair:
    """A slot of the second set: 0.26g's group and index, the donor's index of the same action, the
    group whose hands clips are played over it, whether it loops."""
    group: str
    index: int
    donor_index: int
    hands: str
    loop: bool = True


@dataclass(frozen=True)
class Hands:
    """The hands clips 0.26g and the donor add over a group's clips (None: none)."""
    added: str = None
    donor_added: str = None


@dataclass(frozen=True)
class SecondSet:
    id: str
    version: str
    description: str
    dest: object        # (the set's pack folder, a donor clip's name) -> the made clip's name
    sets: dict          # set -> (its pack folder, the new set's path, {hands: (first view's Hands, body's Hands)}, its Pairs)
    variant_sets: dict  # a variant's pack folder -> (the set it varies, the path of its copy)
    extract: tuple      # the donor's paths a build reads
    hit: tuple          # the later build's melee: ((its first-person, body) added clips, their still clips), the keys naming them
    later: tuple        # the later build's paths a build reads


def set_hands(added, view_added, view_aimed, body_added):
    """The hands clips over the second set's groups. 0.21d's pistols add the TT-33's hands clip of
    each group (wpn_tt_33's fire state, user_animations 0..7: first view stand, aimed, crouch,
    crouched aimed; third view the same), 0.26g one clip in all. `bare`: the pistols' sprints and
    jumps, their own clips, which hold the pistol themselves: neither build adds one."""
    out = {g: (Hands(added, view_aimed if g.startswith('aimed') else view_added), Hands(added, body_added and body_added[g]))
           for g in ('stand', 'aimed_stand', 'crouch', 'aimed_crouch')}
    out['bare'] = (Hands(), Hands())
    return out


def set_pairs(moving):
    """The second set's slots: in each of the four groups every direction's move and fire clips (0.26g
    6d + r, 0.21d 3d + r; direction 0 the idle and its fire clip), the sprints, the on-site jumps and
    landings (4d, 4d + 2, nine directions in both builds) and the sprint jumps and their landings into
    a run (0.26g 36 + 4k and 38 + 4k; 0.21d 36 + 6k and 40 + 6k, its 38 + 6k a landing into a stop,
    for which 0.26g has no slot). `moving`: the hands over the sprints and jumps. The looks (6d +
    2..5, the odd sprint and jump entries) are 0.26g's: additive pitch layers, 0.26g's camera's among
    them."""
    return (tuple(Pair(g, 6 * d + r, 3 * d + r, g) for g in ('stand', 'aimed_stand', 'crouch', 'aimed_crouch')
                  for d in range(9) for r in (0, 1))
            + tuple(Pair('sprint', i, i, moving) for i in (0, 2, 4))
            + tuple(Pair('jump', 4 * d + r, 4 * d + r, moving, False) for d in range(9) for r in (0, 2))
            + tuple(Pair('jump', 36 + 4 * k + r, 36 + 6 * k + 2 * r, moving, False) for k in range(6) for r in (0, 2)))


SET021 = SecondSet(
    id='animation-set-021', version='1',
    description="0.21d's own clip pairs for the rifles' and pistols' movement, sprints, jumps and idles, and "
                "0.23h's punch, in new sets no config names yet (scripts/weapon-handling/make_pack.py set021)",
    dest=lambda folder, name: CLIPS + 'srp_set_021/' + folder + '/' + re.sub(r'^(ak|tt33)/player/', '', name.removeprefix(CLIPS)),
    sets={RIFLES: ('rifles', 'gameplay/items/weapons/common/rifles_021.user_animations',
                   set_hands(None, None, None, None), set_pairs('stand')),
          PISTOLS: ('pistols', 'gameplay/items/weapons/common/pistols_021.user_animations',
                    set_hands(TT + 'stand/3rd_view/on_site/hands_only/idle',
                              TT + 'stand/1st_view/on_site/hands_only/idle', TT + 'stand/1st_view/on_site/hands_only/aimed_idle',
                              {'stand': TT + 'stand/3rd_view/on_site/hands_only/idle',
                               'aimed_stand': TT + 'stand/3rd_view/on_site/hands_only/aimed_idle',
                               'crouch': TT + 'crouch/3rd_view/hands_only/idle',
                               'aimed_crouch': TT + 'crouch/3rd_view/hands_only/aimed_idle'}),
                    set_pairs('bare'))},
    variant_sets={'pkp': (RIFLES, 'gameplay/items/weapons/common/rifles_021_pkp.user_animations')},
    extract=V021.extract,
    # 0.23h's melee, the punch every one of its 25 guns names (its melee state 318's user_animations:
    # [0] the first view's, [1] the body's; no hit of its own out of a sprint): an added clip of 30
    # frames, the hit (`shoot`) at frame 10, the first view's right hand's IK and finger correction
    # off at 0 and back at 29. Made over the standing still clips; the sets name the pair for a hit
    # and for a hit out of a sprint alike.
    hit=(((AK + 'stand/1st_view/on_site/hands_only/punch_add', AK + 'stand/1st_view/on_site/on_site_idle'),
          (AK + 'stand/3rd_view/on_site/hands_only/punch_add', STAND)),
         ('srp_melee_hit', 'srp_melee_sprint_hit')),
    later=(SKELETON, AK + 'stand/1st_view/on_site/', AK + 'stand/3rd_view/on_site/'))
SETS = {'set021': SET021}


def variants(folder, slot, group):
    yield folder, group.added
    if folder == 'rifles' and slot.group == 'sprint':
        yield 'pkp', PKP_HANDS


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


context = None


def set_context(live, donor, later):
    """A pool worker's trees, rigs and clips read (the clips once each)."""
    global context
    names = clips.parse_names((live / (STAND + '.bones_names')).read_bytes())
    context = (live, donor, later, live_rig(names, live, donor), own_rig(handling.head_camera)(names, live, donor), names, {})


def made_set_clip(job):
    """One clip of the second set: its bytes and how far its tracks turn from the motion between two
    samples (degrees)."""
    live, donor, later, rig, donor_rig, names, read = context

    def motion(tree, name):
        if name is not None and (tree, name) not in read:
            read[tree, name] = handling.Motion((tree / (name + '.b-spline')).read_bytes(), names)
        return name and read[tree, name]

    kind, name, hands, donor_hands, loop, held = job
    if kind == 'hit':
        made = handling.Layer(rig, motion(later, name), motion(donor, donor_hands), donor_rig)
    else:
        stance = rig.world(handling.with_hands(motion(live, STAND).local(0.0), motion(live, held).local(0.0) if held else {}))
        grip = handling.relative(stance, handling.GRIP + 'Hand', handling.GUN)
        made = handling.Own(rig, motion(donor, name), donor_rig, grip, motion(live, hands), motion(donor, donor_hands), loop)
    return handling.made_clip(made), math.degrees(made.error)


def build_set(spec, port, donor, later, live, out, jobs):
    """The second set: each pair's two clips the donor's own (handling.Own), the later build's melee
    (handling.Layer), and new set files, each 0.26g's set with those pairs in their slots and the
    melee pair under its keys, read by no config."""
    names_file = (live / (STAND + '.bones_names')).read_bytes()
    names = clips.parse_names(names_file)
    rig, donor_rig = live_rig(names, live, donor), own_rig(handling.head_camera)(names, live, donor)
    if rig.parents[handling.EYE] != rig.parents[handling.GUN] or donor_rig.parents[handling.EYE] != rig.parents[handling.EYE]:
        raise ValueError('unexpected player rig')
    if clips.skeleton_parents((later / SKELETON).read_bytes()) != donor_rig.parents:
        raise ValueError('the later build is on another rig than the donor')
    jobs_of, values, rows = {}, {}, []
    for path, (folder, _, hands_of, pairs) in spec.sets.items():
        ours, theirs = string_arrays(port, live / path), string_arrays(port, donor / path)
        held = hands_of['stand'][1].added  # the family's gun in 0.26g's standing hands: where it sits in a hand
        for pair in pairs:
            for entry, hands in zip((pair.group + '_hud', pair.group), hands_of[pair.hands]):
                name = theirs[entry][pair.donor_index]
                for variant, added in variants(folder, pair, hands):
                    dest = spec.dest(variant, name)
                    job = ('view' if entry.endswith('_hud') else 'body', name, added, hands.donor_added, pair.loop, held)
                    if jobs_of.setdefault(dest, job) != job:
                        raise ValueError(f'{dest}: two slots make it otherwise')
                    values.setdefault(variant, {})[f'{entry}[{pair.index}]'] = (ours[entry][pair.index], dest)
                    rows.append((dest, job[0], f'{pair.group}[{pair.index}]', name, ours[entry][pair.index]))
    (view_hit, body_hit), keys = spec.hit
    for name, still in (view_hit, body_hit):
        if (later / (still + '.b-spline')).read_bytes() != (donor / (still + '.b-spline')).read_bytes():
            raise ValueError(f'{still}: the later build stands otherwise than the donor')
        jobs_of[spec.dest('rifles', name)] = ('hit', name, None, still, False, None)
        rows.append((spec.dest('rifles', name), 'hit', ' '.join(keys), name, '-'))
    read = {tree / (name + '.bones_names') for kind, name, hands, donor_hands, _, _ in jobs_of.values()
            for tree, name in ((later if kind == 'hit' else donor, name), (live, hands), (donor, donor_hands)) if name}
    for bones in {file.read_bytes(): file for file in sorted(read)}.values():
        if string_arrays(port, bones)['bones_names'] != names:
            raise ValueError(f'{bones}: other bones, or in another order')
    with multiprocessing.Pool(jobs, set_context, (live, donor, later)) as pool:
        made = dict(zip(jobs_of, pool.map(made_set_clip, jobs_of.values(), chunksize=1)))

    assets = []
    for dest, (data, _) in sorted(made.items()):
        for ext, content in (('.b-spline', data), ('.bones_names', names_file)):
            file = out / 'files' / (dest + ext)
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_bytes(content)
            assets.append({'op': 'add_file', 'path': dest + ext})
    hit = {i: 'resources/' + spec.dest('rifles', name) for i, (name, _) in enumerate((view_hit, body_hit))}
    sets = [(path, target, values[folder]) for path, (folder, target, _, _) in spec.sets.items()]
    sets += [(base, target, {**values[spec.sets[base][0]], **values[variant]}) for variant, (base, target) in spec.variant_sets.items()]
    for path, target, entries in sets:
        buf = bytearray((live / path).read_bytes())
        for entry, (old, dest) in sorted(entries.items()):
            ce.set_string(buf, entry, 'resources/' + old, 'resources/' + dest)
        for key in keys:
            ce.add_value(buf, '', key, hit)
        file = out / 'files' / target
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_bytes(bytes(buf))
        assets.append({'op': 'add_file', 'path': target})
    manifest = {'format_version': 1, 'id': spec.id, 'version': spec.version, 'target_build': '0.26g',
                'description': spec.description, 'operations': assets}
    (out / 'pack.json').write_text(json.dumps(manifest, indent=2) + '\n')
    print('clip\tkind\tslot\tdonor\t0.26g there\tframes\tfit (degrees)')
    for dest, kind, slot, name, there in rows:
        print('%s\t%s\t%s\t%s\t%s\t%g\t%.3f' % (dest.removeprefix(CLIPS), kind, slot, name.removeprefix(CLIPS),
                                                 there.removeprefix(CLIPS), ce.clip_end(ce.clip_parse(made[dest][0])[2]), made[dest][1]))
    print(f"{len(made)} clips, {sum(len(entries) for _, _, entries in sets)} set entries in {len(sets)} sets; "
          f"pack.json {sha256((out / 'pack.json').read_bytes()).hexdigest()}")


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
            values[f'{slot.group}_hud.{slot.index}'] = 'resources/' + spec.dest(folder, donor_name)
            source, motion = body(name), donor_clip(donor_name)
            if slot.loop:
                shift, likeness, unshifted = handling.phase_shift(rig, source, motion, donor_rig=donor_rig)
            else:
                shift, likeness, unshifted = None, math.nan, math.nan
            # The PKP adds a different wrist and forearm rotation. Solve its three
            # sprints with that layer present, then subtract it before the game adds it.
            for variant, hands in variants(folder, slot, group):
                dest = spec.dest(variant, donor_name)
                retarget = handling.Retarget(rig, source, motion, body(group.stance), donor_clip(group.donor_stance),
                                             hands and body(hands), shift, donor_rig,
                                             group.donor_added and donor_clip(group.donor_added))
                made = handling.made_clip(retarget)
                if files.setdefault(dest, made) != made:
                    raise ValueError(f'{dest}: two slots make it otherwise')
                report.append((dest.removeprefix(CLIPS), name.removeprefix(CLIPS), donor_name.removeprefix(spec.clips),
                               source.length, motion.length, shift if slot.loop else math.nan, likeness, unshifted, retarget.reach,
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
    print(f"{len(files)} clips, {sum(len(op['values']) for op in operations)} shared set entries; "
          f"pack.json {sha256((out / 'pack.json').read_bytes()).hexdigest()}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('donor_build', choices=sorted(DONORS) + sorted(SETS))
    parser.add_argument('--trees', action='store_true')
    parser.add_argument('--jobs', type=int, default=4)
    parser.add_argument('--later', type=Path)
    for arg in ('port', 'donor', 'live', 'out'):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    spec = {**DONORS, **SETS}[args.donor_build]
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
        if isinstance(spec, SecondSet):
            if args.later is None:
                parser.error(f'{args.donor_build} takes its melee from --later')
            later = args.later if args.trees else extract(port, args.later, spec.later, work / 'later')
            build_set(spec, port, donor, later, live, work / 'pack', args.jobs)
        else:
            build(spec, port, donor, live, work / 'pack')
        (work / 'pack').rename(args.out)


if __name__ == '__main__':
    main()
