"""Mix the two builds' lobby previews on the 0.26g rig. See README.md for inputs."""
import argparse
import hashlib
import json
import math
import struct
import sys
from dataclasses import dataclass
from enum import Enum
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
RELEASE = HERE.parents[2] / 'release'
sys.path[:0] = [str(HERE), str(HERE.parent / 'battery-hit'), str(RELEASE)]
import clips
import contact
import stance
import config_compact
import content_edit as ce

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

RIG = Path('animations/skeletons/scavengers_01.skeleton')
GLOVE = Path('models/character/human/scavengers/scavengers_03_hand.skinned_model')
ROOT = Path('animations/single/weapons')
DONOR = ROOT / 'base/player/3rd_view/lobby'
MODELS = 'models/weapons/remodel_069/*/*.skinned_model/render/export_properties'
BLEND = 20  # frames each way


class Order(Enum):
    OLD = ('old',)
    NEW = ('new',)
    OLD_FIRST = ('old', 'new')
    NEW_FIRST = ('new', 'old')


# Old slot, new motion, order. The two stills and the duplicate of loby_5
# just supply the rest pose. Keep each variant's own hand events for loby_6.
RIFLE = [
    ('loby', 5, Order.NEW), ('loby_1', 7, Order.OLD_FIRST), ('loby_2', 2, Order.NEW_FIRST),
    ('loby_3', 3, Order.NEW), ('lobby_5', 1, Order.NEW), ('loby_5', 8, Order.OLD_FIRST),
    ('loby_6', 4, Order.OLD_FIRST), ('loby_7', 9, Order.NEW_FIRST), ('loby_8', 6, Order.NEW_FIRST),
]
PISTOL = [
    ('loby', 1, Order.OLD_FIRST), ('loby_1', 4, Order.NEW_FIRST),
    ('loby_2', 2, Order.OLD_FIRST), ('loby_4', 3, Order.NEW_FIRST),
]
# Local rotations when the game releases its finger corrector.
INDEX = {'RightIndex1': (.06, -.26, -.13), 'RightIndex2': (0, 0, .22),
         'RightIndex3': (0, 0, .17)}


def slots():
    for folder, group, choices in [('ak', 'rifle', RIFLE), ('tt33', 'pistol', PISTOL)]:
        for slot, number, order in choices:
            folders = [folder] if slot != 'loby_6' else [folder, 'mp153', 'ppsh', 'rem870']
            for name in folders:
                yield name, slot, group, number, order
    for number in [1, 2]:
        yield 'pkp_pecheneg', f'loby_pkp_pecheneg{number:02}', 'heavy', None, Order.OLD


def stock(folder, slot):
    return ROOT / folder / 'player/stand/3rd_view/on_site' / f'idle_wpn_{slot}.b-spline'


@dataclass
class Motion:
    bones: list[str]
    tracks: list[tuple[list[float], list[float]]]
    events: list[dict]
    end: float


def read(path, *, donor=False):
    names = path.with_suffix('.bones_names').read_bytes()
    if donor:
        # The donor stores 16-byte name records instead of 0.26g's binary config.
        bones = [names[i:i + n - 1].decode()
                 for i, _, n in struct.iter_unpack('<IHH8x', names[32:32 + 16 * 70])]
    else:
        bones = clips.parse_names(names)
    head, _, data, events, _ = ce.clip_parse(path.read_bytes(), event_header=12 if donor else 16)
    count, _, kind = ce.CLIP_HEAD.unpack_from(head)
    tracks = ce._spline_tracks(data)
    end = ce.clip_end(data)
    if count != len(bones) or count != 70 or kind != 0 or len(set(bones)) != count:
        raise ValueError(f'{path}: expected a full 70-bone preview')
    if any(k[:4] != [0] * 4 or k[-1] != end or not 0 < k[4] <= end or k[-2] >= end
           for k, _ in tracks):
        raise ValueError(f'{path}: unexpected spline endpoints')
    if any(e['type'] != 2 or len(e['knots']) != len(e['domains']) for e in events):
        raise ValueError(f'{path}: unexpected event format')
    return Motion(bones, tracks, events, end)


def transition(a, b):
    curve = clips.Channel.bezier([0, BLEND], [a, b], [0, 0])
    return curve.knots, curve.points


def concatenate(parts):
    # A triple internal knot ends one clamped cubic and starts the next
    # on their shared point. Keep the original interior controls untouched.
    knots, values = [0] * 4, [parts[0][1][0]]
    start = 0
    for times, points in parts:
        if abs(values[-1] - points[0]) > 1e-5:
            raise ValueError('discontinuous join')
        knots.extend(start + t for t in times[4:-1])
        values.extend(points[1:-1])
        start += times[-1]
        knots.extend([start] * 3)
    if min(values) == max(values):
        return [0] * 4 + [start], [values[0]] * 4 + [clips.UNUSED]
    return knots[:-2], values + [clips.UNUSED]


def mix_track(bone, axis, old, new, shift, order):
    times, points = new
    rest = old[1][0]
    offset = 0
    if axis < 3 and bone in ('Hip', 'Weapon', 'Item'):
        offset = shift[axis]
    if 3 <= axis < 6:
        offset = math.tau * round((rest - points[0]) / math.tau)
    values = [x + offset for x in points[:-1]] + [clips.UNUSED]
    # One arm track makes a full revolution in rifle_04. Rebase the
    # outgoing pose (and any following old curve) to the same winding.
    winding = math.tau * round((values[-2] - rest) / math.tau) if 3 <= axis < 6 else 0
    first = old[1][-2] if order == Order.OLD_FIRST else rest
    parts = [transition(first, values[0]), (times, values),
             transition(values[-2], rest + winding)]
    if order == Order.OLD_FIRST:
        parts.insert(0, old)
    elif order == Order.NEW_FIRST:
        parts.append((old[0], [x + winding for x in old[1]]))
    return concatenate(parts)


def mix_events(old, new, group, order, pause):
    defaults = {'left_hand_ik': 10 if group == 'rifle' else 0, 'right_hand_ik': 10,
                'left_hand_corrector': 8 if group == 'rifle' else 0, 'right_hand_corrector': 8}
    # At zero the cyclic event iterator can wrap the channel back to
    # the clip end before it has visited any of the later knots.
    changes = {name: {1: value} for name, value in defaults.items()}
    at = pause
    for part in order.value:
        motion = old if part == 'old' else new
        if part == 'new':
            at += BLEND
        if {e['name'] for e in motion.events} != defaults.keys():
            raise ValueError('unexpected hand events')
        for event in motion.events:
            name = event['name']
            for t, value in zip(event['knots'], event['domains']):
                changes[name][max(1, at + t)] = value
            # A release at the tail of a source must not leak into the next pose.
            changes[name][at + motion.end] = defaults[name]
        at += motion.end + (BLEND if part == 'new' else 0)
    result = []
    for name, values in changes.items():
        times, domains = [], []
        for t, value in sorted(values.items()):
            if not domains or value != domains[-1]:
                times.append(t)
                domains.append(value)
        result.append(dict(name=name, type=2, knots=times, domains=domains))
    return result


def knuckle_angles(basis):
    axis = np.array([.15, -.26, 1.])
    x, y, z = (axis / np.linalg.norm(axis)) @ basis.T
    # Constrain the spread for steep wrist angles.
    return (.06, np.clip(math.asin(z), -.46, .25), np.clip(math.atan2(-y, x), -.36, .21) - .025)


def moving_index(motion, parents):
    """In pistol 01 and 02 the wrist turns with the hand corrector
    released on frames 11..71. Follow it through the turn in model space."""
    events = next(e for e in motion.events if e['name'] == 'right_hand_corrector')
    if 0 not in events['domains']:
        return {}
    if events['knots'] != [1, 11, 71] or events['domains'] != [8, 0, 8]:
        raise ValueError('unexpected pistol release')
    rotations = {}
    for tip in ('RightHand', 'Weapon'):
        while tip != 'Root':
            start = motion.bones.index(tip) * 9 + 3
            rotations[tip] = [clips.Channel(*t) for t in motion.tracks[start:start + 3]]
            tip = parents[tip]

    def basis(bone, time):
        result = np.eye(3)
        while bone != 'Root':
            result = result @ clips.rotation([c.evaluate(time) for c in rotations[bone]])
            bone = parents[bone]
        return result

    times = list(range(0, 81, 4))
    angles = [knuckle_angles(basis('RightHand', t) @ basis('Weapon', t).T) for t in times]
    # The corrector owns the rest of the motion. Ease back to the
    # original knuckle angle while it is active.
    times.extend([100, motion.end])
    angles.extend([angles[0], angles[0]])
    return {i: clips.Channel.bezier(times, v) for i, v in enumerate(zip(*angles), 3)}


def pause_frames(group, slot):
    # Keep both original rifle stills at full length. Start every other
    # selection in its own neutral stance at 30 frames per second.
    if group == 'rifle' and slot in ('loby', 'loby_3'):
        return 400 if slot == 'loby' else 450
    return 240 if group == 'heavy' else 300


def preview(old, new, group, order, parents, pause):
    if (new is None) != (order == Order.OLD):
        raise ValueError('unexpected motion order')
    if new and new.bones != old.bones:
        raise ValueError('the rigs differ')
    duration = (old.end if 'old' in order.value else 0) + (new.end + 2 * BLEND if new else 0)
    legs, shift = stance.rebase(old, new, parents) if new else ({}, None)
    moving = moving_index(new, parents) if group == 'pistol' else {}
    tracks = []
    for i, source in enumerate(old.tracks):
        bone, axis = old.bones[i // 9], i % 9
        if new and bone == 'Pistol':
            # The donor omits the holster anchor and parks it on the floor.
            c = clips.Channel.constant(source[1][0], duration)
            track = c.knots, c.points
        elif bone == 'RightIndex1' and axis in moving:
            a = clips.Channel.constant(INDEX[bone][axis - 3], old.end)
            b = moving[axis]
            track = mix_track(bone, axis, (a.knots, a.points), (b.knots, b.points), shift, order)
        elif bone in INDEX and 3 <= axis < 6:
            c = clips.Channel.constant(INDEX[bone][axis - 3], duration)
            track = c.knots, c.points
        elif new:
            track = mix_track(bone, axis, source, legs.get((bone, axis), new.tracks[i]), shift, order)
        else:
            track = source
        still = clips.Channel.constant(track[1][0], pause)
        tracks.append(concatenate([(still.knots, still.points), track]))
    events = mix_events(old, new, group, order, pause) if new else old.events
    count = len(old.bones)
    head = ce.CLIP_HEAD.pack(count, len(events), 0) + bytes(count * ce.CLIP_BONE)
    headers = [struct.pack('<8xHBB4x', len(e['knots']), len(e['domains']), e['type']) for e in events]
    return bytes(ce.clip_bytes(head, headers, ce._spline_bytes(tracks), events, []))


def locators(buf):
    table = {}
    for entry in ce.children(buf, ce.find(buf, 'locators')):
        name = ce.value_of(buf, ce.find(buf, 'name', entry))
        if name.startswith('Right') and name.endswith(('_idle', '_lobby')):
            if name in table:
                raise ValueError(f'duplicate locator {name}')
            table[name] = {k: ce.value_of(buf, ce.find(buf, k, entry)) for k in ('rotation', 'position')}
    return table


def index_pose(folder, glove, hand, knuckle):
    wrist = clips.rotation(hand['rotation'])
    base = np.array(knuckle['position'])
    x, y, z = knuckle_angles(wrist)

    def pose(lift, flex):
        first = clips.rotation((x, y - lift, z + flex)) @ wrist
        second = clips.rotation((0, 0, INDEX['RightIndex2'][2] + .16 * flex)) @ first
        third = clips.rotation((0, 0, INDEX['RightIndex3'][2] + .08 * flex)) @ second
        b = base - .0395365 * first[0]
        c = b - .0296522 * second[0]
        return [(base, first), (b, second), (c, third)]

    joints = contact.fit(contact.surface(folder, clips.rotation), glove, pose)
    return {name: dict(rotation=clips.euler(r), position=p.tolist())
            for name, (p, r) in zip(INDEX, joints)}


def model(path, original, folder, glove):
    buf = bytearray(original)
    table = locators(buf)
    # The lookup at 0x390560 selects a whole set by its wrist. Supplying
    # just three new entries would still leave the idle set in use.
    fingers = ['RightHand'] + [f'Right{finger}{i}' for finger in ('Thumb', 'Index', 'Middle', 'Ring', 'Pinky')
                               for i in range(1, 4)]
    suffix = '_lobby' if 'RightHand_lobby' in table else '_idle'
    pose = {name: table[name + suffix] for name in fingers}
    index = index_pose(folder, glove, pose['RightHand'], pose['RightIndex1'])
    if suffix == '_idle':
        for name in fingers:
            dest = name + '_lobby'
            if dest in table or ce.add_entry(buf, 'locators', None, {'name': name + '_idle'},
                                              {'name': dest, **index.get(name, {})}) is None:
                raise ValueError(f'{path}: cannot create {dest}')
    else:
        for name, transform in index.items():
            ce.set_entry(buf, 'locators', {'name': name + '_lobby'}, pose[name], transform)
    return bytes(config_compact.compact(path, buf))


def digest(data):
    return hashlib.sha256(data).hexdigest()


def build(base, donor, modules):
    parents = clips.skeleton_parents((base / RIG).read_bytes())
    for folder, slot, group, number, order in slots():
        path = stock(folder, slot)
        old = read(base / path)
        new = read(donor / DONOR / f'lobby_{group}_{number:02}.b-spline', donor=True) if number else None
        yield path, (base / path).read_bytes(), preview(
            old, new, group, order, parents, pause_frames(group, slot))
    glove = contact.glove(base / GLOVE, clips.rotation, INDEX)
    files = modules / 'files'
    models = sorted(files.glob(MODELS))
    if not models:
        raise ValueError(f'no preview models in {files}')
    for file in models:
        path = file.relative_to(files)
        data = file.read_bytes()
        yield path, data, model(path, data, file.parent.parent, glove)


def pack(base, donor, modules, out):
    operations = []
    outputs = hashlib.sha256()
    for path, before, after in build(base, donor, modules):
        dest = out / 'files' / path
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(after)
        operations.append(dict(op='replace_file', path=str(path), base_sha256=digest(before)))
        outputs.update(f'{digest(after)}  {path}\n'.encode())
    manifest = dict(format_version=1, id='lobby-idles-069', version='5', target_build='0.26g',
                    description='Mixed 0.26g and 0.69d lobby previews and relaxed right index poses.',
                    requires=['weapon-modules'], operations=operations,
                    notes=['SHA-256 of sha256sum lines in operation order ' + outputs.hexdigest()])
    data = (json.dumps(manifest, indent=2) + '\n').encode()
    (out / 'pack.json').write_bytes(data)
    data = pack_manifest.seal(out)
    print(f'{len(operations)} replacements, pack.json SHA-256 {digest(data)}')
    return digest(data)


# The versions over the one built from weapon-modules@51 (pack()): each for a weapon-modules version
# whose bodies changed, with the bodies new to it that stand for a body of the earlier one.
OVER = {
    # weapon-modules@82: the PPSh on 0.69d0's rig (its whole body's locators the Drum's), its event
    # paint's bodies with the box magazine at fresh paths (docs/notes/weapon-parts.md)
    '6': ('weapon-modules-82', ['models/weapons/remodel_069/ppsh_event_09_05_2017/ppsh_event_09_05_2017_box.skinned_model/render/export_properties',
                                'models/weapons/remodel_069/ppsh_event_09_05_2017/ppsh_event_09_05_2017_box_bare.skinned_model/render/export_properties']),
}


def over(previous, base, modules, out, version):
    """The pack `previous` (pack()'s, or an earlier over()'s) as `version` of OVER for its weapon-modules
    `modules`: a body replacement whose input `modules` has otherwise made again from that input, and
    each body OVER names made as every body is; every other replacement `previous`'s, byte for byte."""
    _, bodies = OVER[version]
    glove = contact.glove(base / GLOVE, clips.rotation, INDEX)
    files = modules / 'files'
    spec = json.loads((previous / 'pack.json').read_text())
    operations, outputs, made = [], hashlib.sha256(), []
    for op in spec['operations'] + [dict(op='replace_file', path=path) for path in bodies]:
        path = Path(op['path'])
        dest = out / 'files' / path
        dest.parent.mkdir(parents=True, exist_ok=True)
        before = (files / path).read_bytes() if path.match(MODELS) else None
        if before is None or op.get('base_sha256') == digest(before):
            if 'base_sha256' not in op:
                raise ValueError(f'{path}: a body OVER names is no body of {modules}')
            after = (previous / 'files' / path).read_bytes()
        else:
            after = model(path, before, (files / path).parent.parent, glove)
            op = dict(op, base_sha256=digest(before))
            made.append(path)
        dest.write_bytes(after)
        operations.append(op)
        outputs.update(f'{digest(after)}  {path}\n'.encode())
    manifest = dict(spec, version=version, operations=operations,
                    notes=['SHA-256 of sha256sum lines in operation order ' + outputs.hexdigest(),
                           f'over {spec["version"]} for {OVER[version][0]}: made again ' + ', '.join(map(str, made))])
    data = (json.dumps(manifest, indent=2) + '\n').encode()
    (out / 'pack.json').write_bytes(data)
    data = pack_manifest.seal(out)
    print(f'{len(made)} bodies made again, pack.json SHA-256 {digest(data)}')
    return digest(data), made


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--paths', action='store_true', help='print stock input paths for srp-game-data get')
    for key in ['base', 'donor', 'modules', 'out', 'over']:
        parser.add_argument('--' + key, type=Path)
    parser.add_argument('--version', help='with --over: the version of OVER to make')
    args = parser.parse_args()
    if args.over:
        if not all((args.base, args.modules, args.out, args.version)):
            parser.error('--over requires --base, --modules, --out and --version')
        over(args.over, args.base, args.modules, args.out, args.version)
        return
    if args.paths:
        print(RIG)
        print(GLOVE / 'render/bind_pose')
        print(GLOVE / 'render/scavengers_03_hand_s/converted_model')
        for folder, slot, *_ in slots():
            path = stock(folder, slot)
            print(path)
            print(path.with_suffix('.bones_names'))
        return
    if not all((args.base, args.donor, args.modules, args.out)):
        parser.error('building requires --base, --donor, --modules and --out')
    if args.out.exists() and any(args.out.iterdir()):
        parser.error('output folder must be empty')
    pack(args.base, args.donor, args.modules, args.out)


if __name__ == '__main__':
    main()
