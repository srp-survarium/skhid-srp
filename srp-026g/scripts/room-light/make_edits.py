#!/usr/bin/env python3
"""Write content-edit/room-boxes-1.json from boxes.tsv: the environment probes' boxes moved to the walls
of their rooms (docs/notes/room-light.md).

  make_edits.py --game <folder with projects/*/*/client_project, as the rows before this list leave them>

boxes.tsv is what ao-bake's room-boxes prints; its rows with the verdict "moves" are made, in each project
of the row's level that has the probe with the same box. A broken fixture's stand-in (`<probe>_lamp_off`)
is the same room: it gets the same box, 1 cm higher, for the lamp table (`srp_lamps`) finds both by their
places, which move with them. (The stand-ins had their sides further out, for the edge that was in the
room: scripts/breakable-lamps/make_edits.py.)
"""
import argparse
import csv
import json
import struct
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'content-edit'))
import content_edit  # noqa: E402

KEYS = ('position', 'scale', 'probe_side_width')
STAND_IN, RISE = '_lamp_off', .01


def short(number):
    """The shortest decimal of a 32-bit float."""
    for digits in range(1, 10):
        text = f'{number:.{digits}g}'
        if struct.pack('<f', float(text)) == struct.pack('<f', number):
            return float(text)
    return number


def plain(value):
    return [short(number) for number in value] if isinstance(value, list) else short(value)


def rows():
    with open(HERE / 'boxes.tsv', newline='') as table:
        for row in csv.DictReader(table, delimiter='\t'):
            if row['verdict'] != 'moves':
                continue
            for state in ('was', 'to'):
                numbers = {key: [float(x) for x in row[f'{key} {state}'].split()] for key in KEYS}
                numbers['probe_side_width'] = numbers['probe_side_width'][0]
                row[state] = numbers
            yield row


def bindings(project):
    """The places the lamp table finds probes by: (path, the probe's name, x, y, z)."""
    try:
        lamps = content_edit.find(project, 'srp_lamps/lamps')
    except KeyError:
        return
    names = [content_edit.name_at(project, content_edit.rec(project, at)[1]).decode()
             for at in content_edit.children(project, lamps)]
    for lamp in names:
        for table in ('probes', 'stand_ins'):
            path = f'srp_lamps/lamps/{lamp}/{table}'
            try:
                probes = content_edit.children(project, content_edit.find(project, path))
            except KeyError:
                continue
            for at in probes:
                key = content_edit.name_at(project, content_edit.rec(project, at)[1]).decode()
                name, *place = (content_edit.value_of(project, content_edit.find(project, field, at))
                                for field in ('name', 'x', 'y', 'z'))
                yield f'{path}/{key}', name, place


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--game', type=Path, required=True)
    args = parser.parse_args()
    boxes = list(rows())
    made = {id(row): 0 for row in boxes}
    entries, places = [], []
    for path in sorted((args.game / 'projects').glob('*/*/client_project')):
        level = path.parts[-3]
        own = [row for row in boxes if row['project'].split('/')[0] == level]
        if not own:
            continue
        project, file = path.read_bytes(), f'projects/{level}/{path.parts[-2]}/client_project'
        objects = {}
        for entry in content_edit.children(project, content_edit.find(project, 'client_objects')):
            if content_edit.entry_value(project, entry, 'game_object_type') == 'environment_probe':
                objects[content_edit.entry_value(project, entry, 'full_name')] = entry
        moved = {}
        for row in own:
            for name, rise in ((row['probe'], 0), (row['probe'] + STAND_IN, RISE)):
                if name not in objects:
                    continue
                now = {key: content_edit.entry_value(project, objects[name], key) for key in KEYS}
                x, y, z = row['was']['position']
                if not content_edit.same(now['position'], [x, y + rise, z]):
                    assert not rise, f'{file}: {name} is not over its probe'
                    break
                if not rise and not all(content_edit.same(now[key], row['was'][key]) for key in KEYS):
                    break
                x, y, z = row['to']['position']
                to = dict(row['to'], position=[x, round(y + rise, 3), z])
                changed = [key for key in KEYS if not content_edit.same(now[key], to[key])]
                entry = {'file': file, 'list': 'client_objects',
                         'where': {'full_name': name, 'game_object_type': 'environment_probe'},
                         'from': {key: plain(now[key]) for key in changed},
                         'to': {key: to[key] for key in changed}}
                if 'probe_side_width' in changed and isinstance(now['probe_side_width'], int):
                    entry['as_float'] = True
                entries.append(entry)
                moved[name] = (now['position'], to['position'])
                made[id(row)] += 1
        for at, name, place in bindings(project):
            if name in moved:
                was, to = moved[name]
                assert all(abs(a - b) < 5e-4 for a, b in zip(place, was)), f'{file}: {at} is not at {name}'
                for axis, a, b in zip('xyz', place, to):
                    if abs(a - b) > 5e-4:
                        places.append({'file': file, 'path': f'{at}/{axis}', 'from': round(a, 6), 'to': b})
    for row in boxes:
        assert made[id(row)], f"{row['project']}: no project has {row['probe']} as boxes.tsv has it"
    about = ("The boxes of the environment probes that end before their rooms' walls, or reach through them, moved to "
             'the walls (docs/notes/room-light.md). Written by scripts/room-light/make_edits.py from boxes.tsv.')
    edits = {'_about': about, 'set_entry': entries}
    if places:
        edits['set'] = places
    out = HERE.parent / 'content-edit/room-boxes-1.json'
    out.write_text(json.dumps(edits, indent=1) + '\n')
    print(f'{out.name}: {len(entries)} boxes of {len(boxes)} rooms, {len(places)} places of the lamp table')


if __name__ == '__main__':
    main()
