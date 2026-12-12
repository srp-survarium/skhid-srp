#!/usr/bin/env python3
"""make_environment.py: Vector Laboratory's day drawn by the 0.21 maps' rules (the owner, 2026-12-12: "0.21-redux
versions" in place of the v0.25 look), as an edit list over the projects of pack vector-v025.

usage: python3 -I make_environment.py --porter <vostok-port> --scene <db with the v025c projects>
           --vostok <db with v021d_level_03/day_4> --candidate a|b [--out <content-edit folder>]

Every candidate gives each day project the marker of Vostok Radar Station (v0.21)'s day (mie_fog_base_height
-32187), so three-maps-021-lighting draws it with the 0.21 programs Vostok's day has (fog, tone curve,
sky and scattering, clouds, AO, god rays, sun, point and spot lights), their profile's constants included.
0.21 never had Vector Laboratory: the environment has no rule, hence two candidates for the owner:

- a: 0.25c's own environment values (the scene's, as pack vector-v025 carries them), the marker alone changed;
- b: Vostok Radar Station (v0.21)'s day environment, every setting as players have it (the 0.21 port's
  conversions included), but the sun's direction (sun_angle, sun_position_azimut), which is Vector's own
  (its shadows), and no setting Vostok's lacks (0.25c's mie_fog_falloff_height goes).

No artistic gain or tint: values are copied, never fitted.
"""
import argparse
import json
import re
import subprocess
from pathlib import Path

MARKER = -32187
LEVEL = 'v025c_level_07'
PROJECTS = [f'projects/{LEVEL}/day_{mode}/client_project' for mode in ('2', '3', '4', '5', '8', 'ah')]
VOSTOK = 'projects/v021d_level_03/day_4/client_project'
SUN_DIRECTION = ('sun_angle', 'sun_position_azimut')
NAME = 'vector-021-redux-environment-1.json'


def environment(porter, db, path):
    """(index of the environment in client_objects, {setting: (type, value)})."""
    leaves = subprocess.check_output([porter, 'dump-db-config', '--db', str(db), '--path', path, '--leaves'], text=True)
    index = None
    for line in leaves.splitlines():
        m = re.match(r'client_objects\[(\d+)\]\.game_object_type\tstring:"environment"$', line)
        if m:
            assert index is None, f'{path}: two environments'
            index = int(m.group(1))
    assert index is not None, f'{path}: no environment'
    prefix = f'client_objects[{index}].properties.'
    settings = {}
    for line in leaves.splitlines():
        key, value = line.split('\t', 1)
        if key.startswith(prefix) and '.' not in key[len(prefix):]:
            kind, text = value.split(':', 1)
            settings[key[len(prefix):]] = (kind, json.loads(text))
    return index, settings


def author(args):
    _, vostok = environment(args.porter, args.vostok, VOSTOK)
    edit = {'_about': '', 'set_entry': [], 'set_bool': [], 'remove_key': [], 'add_value': []}
    report = []
    for path in PROJECTS:
        index, own = environment(args.porter, args.scene, path)
        if args.candidate == 'a':
            want = {'mie_fog_base_height': ('i32', MARKER)}
            gone = []
        else:
            want = {k: v for k, v in vostok.items() if k not in SUN_DIRECTION}
            gone = [k for k in own if k not in vostok and k not in SUN_DIRECTION]
        frm, to = {}, {}
        for key, (kind, value) in sorted(want.items()):
            if key in own and own[key] == (kind, value):
                continue
            if key in own and own[key][0] == kind and kind != 'bool':
                frm['properties/' + key] = own[key][1]
                to['properties/' + key] = value
            elif key in own and kind == 'bool':
                edit['set_bool'].append({'file': path, 'path': f'client_objects[{index}]/properties/{key}',
                                         'from': own[key][1], 'to': value})
            else:
                # Another number type (0.21's 1.27 where 0.25c wrote 1), or a setting the scene lacks.
                if key in own:
                    gone.append(key)
                written = float(value) if kind == 'f32' else value
                edit['add_value'].append({'files': [path], 'table': f'client_objects[{index}]/properties',
                                          'key': key, 'value': written})
        if frm:
            edit['set_entry'].append({'file': path, 'list': 'client_objects', 'where': {'game_object_type': 'environment'},
                                      'from': frm, 'to': to})
        if gone:
            edit['remove_key'].append({'files': path, 'keys': [f'client_objects[{index}]/properties/{k}' for k in sorted(gone)]})
        report.append(f'{path}: {len(frm)} set, {len([k for k in want if k not in own])} added, {len(gone)} removed or retyped')
    edit = {k: v for k, v in edit.items() if v}
    edit['_about'] = (
        "Vector Laboratory's day by the 0.21 maps' rules (the owner, 2026-12-12: \"0.21-redux versions\"): the day "
        "projects of pack vector-v025 carry Vostok Radar Station (v0.21)'s day marker (mie_fog_base_height -32187), so "
        "three-maps-021-lighting draws them with that day's 0.21 programs. " + (
            "Candidate a: 0.25c's own environment values, the marker alone changed."
            if args.candidate == 'a' else
            "Candidate b: Vostok Radar Station (v0.21)'s day environment as players have it, but Vector's own sun "
            "direction; 0.25c's settings Vostok's lacks go.") +
        ' No artistic gain or tint. Generated by scripts/v021-redux/make_environment.py.')
    return edit, report


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--porter', required=True)
    parser.add_argument('--scene', type=Path, required=True)
    parser.add_argument('--vostok', type=Path, required=True)
    parser.add_argument('--candidate', choices=('a', 'b'), required=True)
    parser.add_argument('--out', type=Path, default=Path(__file__).resolve().parent.parent / 'content-edit')
    args = parser.parse_args()
    edit, report = author(args)
    (args.out / NAME).write_text(json.dumps(edit, indent=1, ensure_ascii=False) + '\n')
    print('\n'.join(report))


if __name__ == '__main__':
    main()
