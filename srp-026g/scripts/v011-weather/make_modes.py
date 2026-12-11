#!/usr/bin/env python3
"""make_modes.py: every mode of the live Vostok Radar Station (v0.11-skhid) on Vostok Radar Station (v0.11)'s
day, evening and rain (the owner, 2026-12-11: "we already have all spawns from ported v0.11 radar", "so all
comes"), as content-edit/v011w-modes-1.json.

usage: python3 -I make_modes.py --live <folder> --bundle <folder> [--out <edit list>]

--live    the live day's files at their game paths (`srp-game-data get` of the stock db and every offered
          patch): projects/v011e_level_03/day_{4,5,8}/client_project, gameplay/game_modes/v011e_level_03_day_5.options,
          gameplay/game_modes/ffa/v011e_level_03_day_8.options.
--bundle  the bundle of pack v011e-radar-weather (its overlay/): the three versions' Team Deathmatch projects.

The three versions are 0.11e's own projects (pack v011e-radar-weather), the live day the same map converted
from 0.11e's day earlier, in the same world coordinates; the live day's hand-made modes are its Team
Deathmatch project plus what each mode's project has over it. For each version (its Team Deathmatch project
as every list above this one leaves it, copied):

- Research (mode 5, `<weather>_5`): the live day_5's station props (render visuals and collision objects
  day_5 has over day_4: research-mode's stations as v011e-vostok-modes-1 placed them) and its 12 station
  objects (lights, sounds, sparks); the crate stack station C replaces (v011e-vostok-research-clearance-1:
  0.11e's half_cover_rect and its two collisions at (45.141, 0.417, -64.292)) taken out where the version has
  it; its config is the live day_5's (its capture zones, times and rules), the map's own names, level, weather
  and project;
- Free for All (mode 8, `<weather>_8`): the live day_8's solo points (team 2: the owner's Vostok picks of
  ffa-vostok-v011-picks-1, their roofs) after the version's own points, numbered on from its last, and the
  walker collision ffa-vostok-roofs-1 put on two roofs; its config is the live day_8's (30 kills, rules,
  protection), Free for All's icon (ffa-icon-1, which runs after this list, gives the live one its 5);
- Blackout (`blackout/<config>`): the version's Protective device config, as blackout-mode-1 makes the live
  day's (srp_variant blackout, the mode's name).

The versions keep their own Protective device and Team Deathmatch points (0.11e's). Freeze Tag, Artifact
Hunt, Catch the Artifact and Arms Race follow from these by scripts/mode-maps/make.py, as for every map.
"""
import argparse
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'research-mode'))
import bcw  # noqa: E402
import make_pack as research  # noqa: E402

LIVE = 'projects/v011e_level_03/day_{}/client_project'
# (version, its project folder and weather prefix, its config prefix, map_weather_id, maps_dict ids)
VERSIONS = (
    ('day', 'v011w_level_03', 'day', 'v011w_level_03_day', 1, {'research': 250, 'ffa': 512, 'blackout': 515}),
    ('evening', 'v011w_level_03_evn', 'evening', 'v011w_level_03_evn', 3, {'research': 251, 'ffa': 513, 'blackout': 516}),
    ('rain', 'v011w_level_03_rain', 'rain', 'v011w_level_03_rain', 2, {'research': 252, 'ffa': 514, 'blackout': 517}),
)
LEVEL = 33
STATION_OBJECTS = 12
# The keeper's pool (artefact-keeper-1) is the one client object the lists above append to a version's day_4.
APPENDED_ABOVE = 1


def same(got, want):
    """content_edit's match: a number or vector within 0.0005, anything else equal."""
    if isinstance(got, (list, tuple)):
        return isinstance(want, (list, tuple)) and len(got) == len(want) and all(same(g, w) for g, w in zip(got, want))
    if isinstance(got, float) and isinstance(want, (int, float)):
        return abs(got - want) <= 5e-4
    return got == want


def additions(section, mode_project, tdm_project):
    before = {research.entry_key(entry) for entry in tdm_project[section]}
    return [entry for entry in mode_project[section] if research.entry_key(entry) not in before]


def faithful_equivalent(entry):
    """The live entry as the version names it: its ported/v011e asset is ported/v011w's."""
    return {key: (value.replace('ported/v011e/', 'ported/v011w/') if isinstance(value, str) else value)
            for key, value in entry.items()}


def config_edits(edits, source, target, project, version):
    _, folder, weather, prefix, weather_id, _ = version
    edits['copy'].append({'files': source, 'from': source, 'to': target})
    edits['replace_string'] += [
        {'files': target, 'from': f'v011e_level_03/day_{project}', 'to': f'{folder}/{weather}_{project}'},
        {'files': target, 'from': 'st_level_13_name', 'to': 'st_level_33_name'},
    ]
    edits['set'] += [
        {'file': target, 'path': 'mode/match_making_params/map_id', 'from': 13, 'to': LEVEL},
        {'file': target, 'path': 'mode/match_making_params/map_weather_id', 'from': 1, 'to': weather_id},
    ]


def build(live, bundle):
    tdm = bcw.load(live / LIVE.format(4))
    research_project = bcw.load(live / LIVE.format(5))
    ffa_project = bcw.load(live / LIVE.format(8))
    edits = {'_about': '', 'copy': [], 'replace_string': [], 'set': [], 'add_entry': [], 'append_entry': [],
             'add_value': [], 'remove_entry': []}
    station_visuals = additions('render_visuals', research_project, tdm)
    station_collisions = additions('collision_objects', research_project, tdm)
    names = {entry['full_name'] for entry in tdm['client_objects']}
    station_objects = [entry for entry in research_project['client_objects'] if entry['full_name'] not in names]
    assert len(station_objects) == STATION_OBJECTS and all(o['full_name'].startswith('mode_cp_props/') for o in station_objects)
    roofs = additions('collision_objects', ffa_project, tdm)
    solo = [point for point in ffa_project['server_objects']['respawn_points'] if point['team'] == 2]
    clearance = json.loads((HERE.parent / 'content-edit/v011e-vostok-research-clearance-1.json').read_text())['remove_entry']
    report = []
    for version in VERSIONS:
        name, folder, weather, prefix, weather_id, ids = version
        own = bcw.load(bundle / f'projects/{folder}/{weather}_4/client_project')
        research_file = f'projects/{folder}/{weather}_5/client_project'
        ffa_file = f'projects/{folder}/{weather}_8/client_project'
        for mode in (5, 8):
            edits['copy'].append({'files': f'projects/{folder}/{weather}_4/client_project',
                                  'from': f'projects/{folder}/{weather}_4/', 'to': f'projects/{folder}/{weather}_{mode}/'})
        # Research: the stations
        for gone in clearance:
            where = faithful_equivalent(gone['where'])
            hits = [e for e in own[gone['list']] if all(same(e.get(k), v) for k, v in where.items())]
            if len(hits) == 1:
                edits['remove_entry'].append({'file': research_file, 'list': gone['list'], 'where': where})
            report.append(f'{name}: station C\'s crate {gone["list"]} {"taken out" if len(hits) == 1 else "not there"}')
        for section, entries in (('render_visuals', station_visuals), ('collision_objects', station_collisions)):
            for i, entry in enumerate(entries):
                edits['append_entry'].append({'file': research_file, 'list': section, 'expected_count': len(own[section]) + i,
                                              'unique_key': None, 'vectors': True, 'value': entry})
        count = len(own['client_objects']) + APPENDED_ABOVE
        for i, entry in enumerate(station_objects):
            edits['append_entry'].append({'file': research_file, 'list': 'client_objects', 'expected_count': count + i,
                                          'unique_key': 'full_name', 'vectors': True, 'value': entry})
        config_edits(edits, 'gameplay/game_modes/v011e_level_03_day_5.options', f'gameplay/game_modes/{prefix}_5.options',
                     5, version)
        edits['replace_string'].append({'files': f'gameplay/game_modes/{prefix}_5.options',
                                        'from': 'v011e_level_03_day_5', 'to': f'{prefix}_5'})
        # Free for All: the solo points and the roofs
        points = own['server_objects']['respawn_points']
        for i, point in enumerate(solo):
            edits['append_entry'].append({'file': ffa_file, 'list': 'server_objects/respawn_points',
                                          'expected_count': len(points) + i, 'unique_key': 'full_name',
                                          'vectors': True, 'value': {**point, 'point_id': len(points) + i}})
        for i, entry in enumerate(roofs):
            edits['append_entry'].append({'file': ffa_file, 'list': 'collision_objects',
                                          'expected_count': len(own['collision_objects']) + i,
                                          'unique_key': None, 'vectors': True, 'value': entry})
        config_edits(edits, 'gameplay/game_modes/ffa/v011e_level_03_day_8.options',
                     f'gameplay/game_modes/ffa/{prefix}_8.options', 8, version)
        edits['replace_string'].append({'files': f'gameplay/game_modes/ffa/{prefix}_8.options',
                                        'from': 'v011e_level_03_8', 'to': 'v011w_level_03_8'})
        edits['set'].append({'file': f'gameplay/game_modes/ffa/{prefix}_8.options', 'path': 'mode/ui/icon', 'from': 2, 'to': 5})
        # Blackout: the Protective device config again
        blackout = f'gameplay/game_modes/blackout/{prefix}_2.options'
        edits['copy'].append({'files': f'gameplay/game_modes/{prefix}_2.options', 'from': 'gameplay/game_modes/',
                              'to': 'gameplay/game_modes/blackout/'})
        edits['replace_string'].append({'files': blackout, 'from': 'st_mode_02_name', 'to': 'st_srp_mode_blackout'})
        edits['add_value'].append({'files': [blackout], 'table': 'mode', 'key': 'srp_variant', 'value': 'blackout'})
        for kind, config in (('research', f'{prefix}_5.options'), ('ffa', f'ffa/{prefix}_8.options'),
                             ('blackout', f'blackout/{prefix}_2.options')):
            edits['add_entry'].append({'files': 'gameplay/db_static_dictionaries', 'list': 'maps_dict',
                                       'at_end': True, 'like': {'id': 168}, 'values': {'cfg_mode_name': config, 'id': ids[kind]}})
        report.append(f'{name}: {len(station_visuals)} station visuals, {len(station_collisions)} collisions, '
                      f'{len(station_objects)} station objects; {len(solo)} solo points after its {len(points)}, '
                      f'{len(roofs)} roof collisions')
    edits['_about'] = (
        'Every mode of the live Vostok Radar Station (v0.11-skhid) on Vostok Radar Station (v0.11)\'s day, evening and '
        'rain (the owner, 2026-12-11: "we already have all spawns from ported v0.11 radar", "so all comes"): Research '
        '(maps 250-252: the live day_5\'s stations and capture zones), Free for All (512-514: the live day_8\'s solo '
        'points, the owner\'s picks, and its two roofs\' walker collision) and Blackout (515-517: the version\'s '
        'Protective device config), each on the version\'s own Team Deathmatch project, copied, which keeps 0.11e\'s '
        'own team points. Generated by scripts/v011-weather/make_modes.py from the live day\'s files; after every list '
        'that makes the live day\'s modes. Changes the simulation (simulation_changes.tsv).')
    return edits, report


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--live', type=Path, required=True)
    parser.add_argument('--bundle', type=Path, required=True)
    parser.add_argument('--out', type=Path, default=HERE.parent / 'content-edit/v011w-modes-1.json')
    args = parser.parse_args()
    edits, report = build(args.live, args.bundle)
    args.out.write_text(json.dumps(edits, indent=1, ensure_ascii=False) + '\n')
    print('\n'.join(report))


if __name__ == '__main__':
    main()
