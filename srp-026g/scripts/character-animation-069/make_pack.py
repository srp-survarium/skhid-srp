#!/usr/bin/env python3
"""Build the character-animation-069 pack from retail 0.69d volumes and stock 0.26g.

make_pack.py <vostok-port with split and compact-config support> <069.split> <026.db> <new pack dir>
"""
import argparse
from collections import defaultdict
from hashlib import sha256
import json
import math
from pathlib import Path
import re
import struct
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'content-edit'))
import content_edit as ce  # noqa: E402

SELECTORS = ('gameplay/items/weapons/common/rifles.user_animations',
             'gameplay/items/weapons/common/pistols_new.user_animations',
             'gameplay/victory_items/default.user_animations')
FAMILIES = ('base', 'ak', 'key_objects', 'tt33')
SOURCE = 'resources/animations/single/weapons/'
DEST = 'resources/animations/single/character_069/'
RIG = 'animations/single/weapons/ak/player/stand/3rd_view/on_site/on_site_idle.bones_names'
PLAYER = 'gameplay/players/default.player'
GAITS = ('walk', 'walk_aimed', 'crouch', 'crouch_aimed', 'sprint')
MOVEMENT = ('stand', 'aimed_stand', 'crouch', 'aimed_crouch')


def string_arrays(port, path):
    """Read indexed strings using the porter's decoder for both record layouts."""
    dump = subprocess.check_output([port, 'dump-config', '--file', path, '--leaves'], text=True)
    arrays = defaultdict(list)
    for line in dump.splitlines():
        m = re.fullmatch(r'(\w+)\[(\d+)\]\tstring:(.*)', line)
        if m:
            group, index, value = m.groups()
            if int(index) != len(arrays[group]):
                raise ValueError(f'{path}: out-of-order {group}[{index}]')
            arrays[group].append(json.loads(value))
    return arrays


def adapted(group, source, target):
    state = group.removesuffix('_hud')
    if state in MOVEMENT and (len(target), len(source)) == (54, 81):
        # The six shared roles are base, fire, look, camera, reload and grenade.
        # In the donor each direction also has injector, bandage and antidote.
        return [source[9 * direction + role] for direction in range(9) for role in range(6)]
    if state == 'sprint' and (len(target), len(source)) == (6, 6):
        return source
    if state == 'jump' and (len(target), len(source)) == (60, 78):
        # Each sprint direction has two foot-specific takeoffs but only one
        # look clip. Fit the three donor landings in the registered 60 pairs.
        # The donor appends its directions in forward, left, right order.
        clips = source[:60]
        for start, extra in ((36, 60), (44, 72), (52, 66)):
            looks = source[start + 1:start + 8:2] + source[extra + 1:extra + 6:2]
            if len(set(looks)) != 1:
                raise ValueError(f'{group}: distinct sprint looks at {start}')
            if source[start + 2] != source[start + 6]:
                raise ValueError(f'{group}: distinct generic landing per support foot at {start}')
            # Landing look always resolves to +1. Its former +3 slot can keep
            # the generic landing shared by both feet in the donor bank.
            clips[start + 3] = source[start + 2]
            clips[start + 2], clips[start + 6], clips[start + 7] = source[extra:extra + 6:2]
        if set(clips) != set(source):
            raise ValueError(f'{group}: jump compaction lost a donor resource')
        return clips
    raise ValueError(f'unknown selector layout {group}: {len(target)} target, {len(source)} source')


def movement_slot(group, index):
    if group.removesuffix('_hud') not in MOVEMENT:
        return True
    direction, role = divmod(index, 6)
    # The fire base when moving carries the locomotion cycle. Stationary
    # firing, reload and grenade overlays are supplied by the mounted weapon.
    return role in (0, 2, 3) or (role == 1 and direction != 0)


def widen_clip(raw, bone_count):
    bones, events, mode = struct.unpack_from('<HBB', raw)
    if bones != bone_count or mode not in (0, 1):
        raise ValueError(f'unexpected clip header {bones}, {events}, {mode}')
    # Pointer slots contain offsets relative to themselves. Both the tracks
    # and the event payloads move by four bytes per widened descriptor.
    data = 4 + bones * 72
    new = bytearray(raw[:data])
    for at in range(4, data, 8):
        offset, = struct.unpack_from('<Q', raw, at)
        struct.pack_into('<Q', new, at, offset + 4 * events)
    for i in range(events):
        at = data + 12 * i
        offset, knots, domains, kind = struct.unpack_from('<QHBB', raw, at)
        new += struct.pack('<QHBB4x', offset + 4 * (events - i), knots, domains, kind)
    new += raw[data + 12 * events:]
    _, _, tracks, _, _ = ce.clip_parse(new)
    return new, ce.clip_end(tracks)


def authored_speeds(leaves):
    """Map nominal clip speeds to the 13 divisors read by the native 0.26g cook."""
    cells = {}
    for line in leaves.splitlines():
        match = re.fullmatch(r'player\.movement_speed\.default\.(\w+)\[(\d+)\]\t(?:i32|f32):(.+)', line)
        if match:
            gait, index, value = match.groups()
            cells[gait, int(index)] = float(value)
    values = {}
    for gait in GAITS:
        directions = {'fwd': (0, 1, 2)}
        if gait != 'sprint':
            directions.update(side=(3, 5), back=(6, 7, 8))
        for direction, indices in directions.items():
            speed = cells[gait, indices[0]]
            if not math.isfinite(speed) or speed <= 0 or any(cells[gait, i] != speed for i in indices):
                raise ValueError(f'{gait} {direction}: clip speeds do not fit the native direction group')
            native = gait.replace('_aimed', '_aim')
            key = f'player.movement_speed.default.{native}_{direction}'
            values[key] = {'float': speed}
    return values


def build(port, donor, stock, out, work):
    prefixes = [f'animations/single/weapons/{family}/player/' for family in FAMILIES]
    def extract(db, paths, folder):
        args = [item for path in paths for item in ('--prefix', path)]
        subprocess.run([port, 'extract-bundle', '--db', db, *args, '--output', folder], check=True)
        return folder / 'overlay'

    src = extract(donor, [PLAYER, *SELECTORS, *prefixes], work / 'donor')
    base = extract(stock, [*SELECTORS, RIG], work / 'base')
    rig_file = (base / RIG).read_bytes()
    names = string_arrays(port, base / RIG)['bones_names']
    if len(names) != 70 or len(set(names)) != len(names):
        raise ValueError('unexpected stock player rig')
    operations = []
    used = {}
    pairs = set()
    for path in SELECTORS:
        source, target = (string_arrays(port, root / path) for root in (src, base))
        expected = {state + suffix for state in (*MOVEMENT, 'sprint', 'jump')
                    for suffix in ('', '_hud')}
        if not expected.issubset(target) or not expected.issubset(source):
            raise ValueError(f'{path}: missing or unexpected selector groups')
        values = {}
        for group, native in target.items():
            if group not in expected:
                continue
            clips = adapted(group, source[group], native)
            if group.endswith('_hud'):
                world = group.removesuffix('_hud')
                paired = zip(clips, adapted(world, source[world], target[world]), strict=True)
                pairs.update(pair for i, pair in enumerate(paired) if movement_slot(group, i))
            for i, name in enumerate(clips):
                if not movement_slot(group, i):
                    continue
                if not name.startswith(SOURCE) or '..' in name.split('/'):
                    raise ValueError(f'{group}[{i}]: unexpected source {name}')
                family_path = name[len(SOURCE):]
                if '_landing_to_' in name.rsplit('/', 1)[1]:
                    family_path = 'landing_v1/' + family_path
                elif group.removesuffix('_hud') == 'jump' and i in (39, 47, 55):
                    family_path = 'landing_generic/' + family_path
                dest = DEST + family_path
                used[name] = dest
                values[f'{group}.{i}'] = dest
        operations.append({'op': 'config_set', 'path': path, 'values': values})

    lengths = {}
    checked_names = set()
    assets = []
    for name, dest in sorted(used.items()):
        old = src / name.removeprefix('resources/')
        path = dest.removeprefix('resources/')
        bone_file = old.with_suffix('.bones_names')
        identity = sha256(bone_file.read_bytes()).digest()
        if identity not in checked_names:
            if string_arrays(port, bone_file)['bones_names'] != names:
                raise ValueError(f'{name}: clip uses a different set or order of bones')
            checked_names.add(identity)
        clip, lengths[name] = widen_clip(old.with_suffix('.b-spline').read_bytes(), len(names))
        for ext, data in (('.bones_names', rig_file), ('.b-spline', clip)):
            file = out / 'files' / (path + ext)
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_bytes(data)
            assets.append({'op': 'add_file', 'path': path + ext})
    for hud, world in pairs:
        if lengths.get(hud) != lengths.get(world):
            raise ValueError(f'first/third-person durations differ: {hud}, {world}')
    manifest = {'format_version': 1, 'id': 'character-animation-069', 'version': '5',
                'target_build': '0.26g', 'description': '0.69d player locomotion clips in both views',
                'operations': assets + operations + [{'op': 'config_set', 'path': PLAYER,
                    'values': authored_speeds(subprocess.check_output(
                        [port, 'dump-config', '--file', src / PLAYER, '--leaves'], text=True))}]}
    (out / 'pack.json').write_text(json.dumps(manifest, indent=2) + '\n')
    count = sum(len(op['values']) for op in operations)
    print(f'{count} selector entries, {len(lengths)} clips, {len(names)} bones; '
          f"pack.json {sha256((out / 'pack.json').read_bytes()).hexdigest()}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ('port', 'donor', 'stock', 'out'):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=args.out.parent) as temp:
        work = Path(temp)
        build(args.port.resolve(), args.donor, args.stock, work / 'pack', work)
        (work / 'pack').rename(args.out)


if __name__ == '__main__':
    main()
