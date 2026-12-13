#!/usr/bin/env python3
"""Generate the remaining map zones after room-acoustics-1.json.

--paths is the mounted game file list. --live contains all uncovered client projects.
--surfaces is the output of mapdata-acoustics on their day_4 projects, from those same
archive layers. --cforms holds <layout>/level.cform from each S.T.A.L.K.E.R. map.
--donor contains retail projects/<level>/day_tdm/client_project.
"""
import argparse
from collections import defaultdict
import json
from pathlib import Path
import re

import imported
import layouts
import rooms

HERE = Path(__file__).resolve().parent
PROJECT = re.compile(r'projects/([^/]+)/[^/]+/client_project$')
EARLIER = re.compile(r'v(?:011e|021d|032a|044a)_(level_\d+)$')


def fingerprint(project):
    """Only physical architecture used by mapdata-acoustics can change the fit."""
    return sorted((o['lib_name'], *o['position'], *o['rotation'], *o['scale'], o['cgroup'], o['cmask'])
                  for o in project['collision_objects'] if o['cgroup'] & 8 and
                  any(s in o['lib_name'] for s in ('/level/', '/construction/', '/building', '/v010b/ported/'))
                  and 'level_border' not in o['lib_name'])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('paths', 'live', 'surfaces', 'cforms', 'donor'):
        parser.add_argument('--' + name, required=True, type=Path)
    parser.add_argument('--out', type=Path, default=HERE.parent/'content-edit/room-layouts-1.json')
    args = parser.parse_args()
    base = json.loads((HERE.parent/'content-edit/room-acoustics-1.json').read_text())
    retail = {e['files'][0].split('/')[1]: e['value'] for e in base['add_value']}
    covered = {p for e in base['add_value'] for p in e['files']}
    playable = {p for row in args.paths.read_text().splitlines() if row.strip()
                and PROJECT.fullmatch(p := row.split()[0]) and p.split('/')[1] != 'lobby_scene'}
    if not covered <= playable:
        raise ValueError(f'retail project missing from mounted game: {sorted(covered - playable)}')
    missing = defaultdict(list)
    for path in sorted(playable - covered):
        missing[path.split('/')[1]].append(path)
    entries = []
    donor, live = rooms.Files(args.donor), rooms.Files(args.live)
    for layout, paths in sorted(missing.items()):
        project = rooms.plain(live.config(f'projects/{layout}/day_4/client_project'))
        common = fingerprint(project)
        for path in paths:
            if fingerprint(rooms.plain(live.config(path))) != common:
                raise ValueError(f'{path}: export its different collision geometry separately')
        triangles = args.surfaces / f'{layout}_day_4.triangles'
        if match := EARLIER.fullmatch(layout):
            level = match[1]
            ref = rooms.plain(donor.config(f'projects/{level}/day_tdm/client_project'))
            value, shift, anchors, absent = layouts.earlier_layout(retail[level], ref, project, triangles)
            print(f'{layout}: {anchors} landmark votes for {shift}; {absent} unsupported retail volumes omitted')
        elif layout.startswith('v010b_'):
            value, count = imported.imported_layout(triangles, args.cforms/layout/'level.cform', retail.values())
            print(f'{layout}: {count} covered regions from its original and mounted collision')
        else:
            raise ValueError(f'{layout}: no acoustic source for {paths}')
        envs = value['environments']
        meshes = sum(len(e['meshes']) for e in envs.values())
        if len(envs) > rooms.MAX_ENVIRONMENTS or not 0 < meshes <= rooms.MAX_MESHES:
            raise ValueError(f'{layout}: {len(envs)} environments, {meshes} meshes')
        entries.append(dict(files=paths, table='', key='srp_sound_environments', value=value))
    args.out.write_text(json.dumps({'_about': __doc__.splitlines()[0], 'add_value': entries}, indent=1) + '\n')
    print(f'{len(covered)} retail projects + {sum(map(len, missing.values()))} adapted = {len(playable)} playable')


if __name__ == '__main__':
    main()
