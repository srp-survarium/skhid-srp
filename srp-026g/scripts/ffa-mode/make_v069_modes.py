#!/usr/bin/env python3
"""Blackout and Free for All on School (v0.69), Cologne (v0.69) and Vostok Radar Station (v0.69) (packs
school-069d, cologne-069d, vostok-069d), as Rudnya (v0.69) has them, in one list, the manifest's last row on
their files:

    python3 make_v069_modes.py --live <folder>

<folder> holds, at their game paths, gameplay/db_static_dictionaries, each map's battery and Team
Deathmatch configs (gameplay/game_modes/<level>_day_2.options, _day_4.options) and its Team Deathmatch
project (projects/<level>/day_4/client_project) as every row above the list leaves them (the build's
files). Writes content-edit/v069d-school-cologne-modes-1.json:

- Blackout (blackout-mode-1's rule): the battery config once more under gameplay/game_modes/blackout/,
  srp_variant blackout, the name st_srp_mode_blackout; its maps_dict row.
- Free for All (make_port_ffa_edits' rule, as every Free for All map has it, ffa.md "Rules"): its own
  project <level>/day_8, a copy of the Team Deathmatch project day_4 without its ammo crates; its config
  gameplay/game_modes/ffa/<level>_day_8.options, a copy of the Team Deathmatch config as mode 8 (rules 93,
  91, 94, 30 kills, the mode's icon 5) on the copy; its maps_dict row; the spawns of the native map's
  Free for All (Rudnya (v0.69)'s rule, the owner, 2026-11-27: "can rudnya 69 use the same ffa spots as
  26?"; each port is in its native map's world frame) as team-2 points after the teams', each put on
  the port's ground by check-points picks (--add --shift: a place the port's geometry no longer has
  goes to the nearest that passes within the shift, or is dropped), 20 m enemy exclusion, 500 ms
  protection, no zones.

The picks (the checked rows, `verdict` added):

  cd check-points && cargo run --release --bin picks -- --db <resources.db> --patch ... \\
      --points <school-2026-11-14.tsv> --harmful-ok 7,8,15,45,46,48,49 --add --shift 1.5 \\
      --project v069d_level_02/day_4 > ../school-v069-ffa-picks.tsv
  cd check-points && cargo run --release --bin picks -- --db <resources.db> --patch ... \\
      --points <cologne-native-ffa.tsv> --add --shift 1.5 \\
      --project v069d_level_08/day_4 > ../cologne-v069-ffa-picks.tsv
  cd check-points && cargo run --release --bin picks -- --db <resources.db> --patch ... \\
      --points <vostok-native-ffa.tsv> --add \\
      --project v069d_level_03/day_4 > ../vostok-v069-ffa-picks.tsv

School's are the owner's 49 picks of native School (private/spawn-examples/school-2026-11-14.tsv, its
`--harmful-ok` as native School's, make_picks_edits.py); Cologne's are native Cologne's live Free for
All spawns (level_08/day_8's team-2 points as every row leaves them; native Cologne has no picks of the
owner's), written as `where` rows (`n x y z yaw`, yaw the degrees of -rotation y) by `native_points`.
Vostok's are native Vostok's live Free for All spawns the same way (level_03/day_8's team-2 points: the
owner's Vostok picks and its roof spawns), with no --shift (the owner, 2026-11-29: a point the port has
no floor for is dropped, not moved).

The ids (maps_dict): new, past Cologne (v0.69)'s 543-546, which no stock db, published patch, edit list,
branch or open PR has (2026-11-29): 547-550 School's and Cologne's, 551-552 Vostok's. Nothing above this list is changed: Team Deathmatch and the battery
modes are as they were, so no row count moves (add_entry after the dictionary's last id).
"""
import argparse
import csv
import math
from pathlib import Path
from typing import NamedTuple

import make_edits as base
import make_port_ffa_edits as port_rule

HERE = Path(__file__).resolve().parent
OUTPUT = HERE.parent / 'content-edit/v069d-school-cologne-modes-1.json'
BLACKOUT = 'blackout/'
# How near a crate's model a decal outside its folder is the crate's (m).
DECAL_ON_CRATE = 1.0


class Map(NamedTuple):
    name: str
    level: str
    blackout: int
    ffa: int
    picks: Path
    prefix: str
    source: str


MAPS = [
    Map('School (v0.69)', 'v069d_level_02', 547, 548, HERE / 'school-v069-ffa-picks.tsv', 'ffa_school_v069_',
        "the owner's 49 picks of native School (school-2026-11-14.tsv)"),
    Map('Cologne (v0.69)', 'v069d_level_08', 549, 550, HERE / 'cologne-v069-ffa-picks.tsv', 'ffa_cologne_v069_',
        "native Cologne's live Free for All spawns (level_08/day_8's team-2 points)"),
    Map('Vostok Radar Station (v0.69)', 'v069d_level_03', 551, 552, HERE / 'vostok-v069-ffa-picks.tsv',
        'ffa_vostok_v069_', "native Vostok's live Free for All spawns (level_03/day_8's team-2 points)"),
]


def native_points(live, project, out):
    """`project`'s team-2 points as `where` rows for picks (`n x y z yaw`)."""
    tree = base.tree((live / f'projects/{project}/client_project').read_bytes())
    rows = [p for p in tree['server_objects']['respawn_points'] if p['team'] == 2]
    with out.open('w', newline='') as stream:
        stream.write('n\ttime\tmap\tmap_id\tx\ty\tz\tyaw\n')
        for n, p in enumerate(rows, 1):
            x, y, z = p['position']
            yaw = -math.degrees(p['rotation'][1]) % 360
            stream.write(f'{n}\t-\t{project}\t-\t{x}\t{y}\t{z}\t{yaw:.4f}\n')
    return len(rows)


def picks(m):
    """The checked picks of `m`'s Team Deathmatch project: [(point id, position, rotation y)] in id order."""
    rows = []
    with m.picks.open(newline='') as stream:
        for row in csv.DictReader(stream, delimiter='\t'):
            if row['verdict'] != 'added' or row['project'] != f'{m.level}/day_4':
                raise ValueError(f'{m.picks.name}: point {row["point"]} is not a checked new point of {m.level}/day_4')
            values = [float(row[k]) for k in ('x', 'y', 'z', 'ry')]
            if not all(math.isfinite(v) for v in values):
                raise ValueError(f'{m.picks.name}: point {row["point"]} is not finite')
            rows.append((int(row['point']), values[:3], values[3]))
    return sorted(rows)


def edits(live):
    def read(path):
        return base.tree((live / path).read_bytes())
    dictionary = read(base.DICTIONARY)['maps_dict']
    taken = {e['id'] for e in dictionary}
    names = {e['cfg_mode_name'] for e in dictionary}
    wanted = [i for m in MAPS for i in (m.blackout, m.ffa)]
    if len(set(wanted)) != len(wanted) or taken & set(wanted):
        raise ValueError(f'ids {wanted}: each its own, none of a live row')
    out = {'copy': [], 'set': [], 'replace_string': [], 'remove_item': [], 'add_value': [], 'add_entry': [],
           'remove_entry': []}
    after = max(taken)
    said = []

    def row(cfg, map_id):
        nonlocal after
        name = cfg.removeprefix(base.MODES)
        if name in names:
            raise ValueError(f'{cfg}: in the dictionary already')
        out['add_entry'].append({'files': base.DICTIONARY, 'list': 'maps_dict', 'after': {'id': after},
                                 'like': {'id': after}, 'values': {'id': map_id, 'cfg_mode_name': name}})
        after = map_id

    for m in MAPS:
        level = m.level
        # Blackout: blackout-mode-1's rule.
        battery = f'{base.MODES}{level}_day_2.options'
        dark = f'{base.MODES}{BLACKOUT}{level}_day_2.options'
        mode = read(battery)['mode']
        if mode['mode'] != 2 or mode['ui']['mode_name'] != 'st_mode_02_name' or 'srp_variant' in mode:
            raise ValueError(f'{battery}: not a plain battery config')
        out['copy'].append({'files': battery, 'from': base.MODES, 'to': base.MODES + BLACKOUT})
        out['replace_string'].append({'files': dark, 'from': 'st_mode_02_name', 'to': 'st_srp_mode_blackout'})
        out['add_value'].append({'files': [dark], 'table': 'mode', 'key': 'srp_variant', 'value': 'blackout'})
        row(dark, m.blackout)

        # Free for All: make_port_ffa_edits' rule, one weather.
        tdm, ffa = f'{base.MODES}{level}_day_4.options', f'{base.MODES}ffa/{level}_day_8.options'
        tdm_project, ffa_project = f'projects/{level}/day_4/client_project', f'projects/{level}/day_8/client_project'
        mode = read(tdm)['mode']
        if (mode['mode'], mode['ui']['icon'], mode['match_making_params']['map_name']) != (4, port_rule.ICON_TDM, f'{level}/day_4'):
            raise ValueError(f'{tdm}: not the Team Deathmatch config of {level}/day_4')
        if port_rule.TDM_RULE not in mode['rules'] or 'kills_to_win' in mode['parameters']:
            raise ValueError(f'{tdm}: rules {mode["rules"]}, parameters {sorted(mode["parameters"])}')
        out['copy'] += [{'files': tdm, 'from': tdm, 'to': ffa},
                        {'files': tdm_project, 'from': f'projects/{level}/day_4/', 'to': f'projects/{level}/day_8/'}]
        out['set'] += [{'file': ffa, 'path': 'mode/mode', 'from': 4, 'to': 8},
                       {'file': ffa, 'path': 'mode/ui/icon', 'from': port_rule.ICON_TDM, 'to': port_rule.ICON_FFA}]
        out['replace_string'] += [
            {'files': ffa, 'from': mode['name'], 'to': mode['name'].removesuffix('_4') + '_8'},
            {'files': ffa, 'from': 'st_mode_04_name', 'to': 'st_mode_08_name'},
            {'files': ffa, 'from': 'st_mode_04_description', 'to': 'st_mode_08_description'},
            {'files': ffa, 'from': f'{level}/day_4', 'to': f'{level}/day_8'}]
        out['remove_item'].append({'file': ffa, 'path': 'mode/rules', 'value': port_rule.TDM_RULE})
        out['add_value'].append({'files': [ffa], 'table': 'mode/parameters', 'key': 'kills_to_win',
                                 'value': port_rule.KILLS_TO_WIN})
        row(ffa, m.ffa)
        tree = read(tdm_project)
        teams = tree['server_objects']['respawn_points']
        ids = [p['point_id'] for p in teams]
        # Cologne (v0.69)'s run 2 to 134: ascending, the last the highest, so the picks follow it.
        if any(p['team'] == 2 for p in teams) or ids != sorted(set(ids)):
            raise ValueError(f'{tdm_project}: a solo spawn already, or the point ids not distinct and ascending')
        model = teams[0]
        if 'invulnerability_time_ms' in model:
            raise ValueError(f'{tdm_project}: point 0 is no template (ms protection)')
        rows = picks(m)
        if [i for i, _, _ in rows] != list(range(ids[-1] + 1, ids[-1] + 1 + len(rows))):
            raise ValueError(f'{m.picks.name}: the new points are not numbered after {tdm_project}\'s last')
        for k, (i, position, yaw) in enumerate(rows):
            name = f'{m.prefix}{i}'
            out['add_entry'].append({'files': ffa_project, 'list': base.POINTS, 'after': {'point_id': i - 1},
                                     'like': {'point_id': model['point_id']}, 'expected_files': 1, 'values': {
                                         'name': name, 'full_name': 'logic/modes/ffa/respawn/' + name, 'point_id': i,
                                         'team': 2, 'position': position, 'rotation': [0., yaw, 0.], **port_rule.SOLO}})
            point = f'{base.POINTS}[{len(teams) + k}]'
            out['add_value'].append({'files': [ffa_project], 'table': point,
                                     'key': 'invulnerability_time_ms', 'value': port_rule.PROTECTION_MS})
            for zone in ('ally_zones', 'enemy_zones'):
                shapes = model[zone]['collision_geometries']  # an empty table reads as {}
                for shape in shapes if isinstance(shapes, list) else []:
                    out['remove_entry'].append({'file': ffa_project, 'list': f'{point}/{zone}/collision_geometries',
                                                'where': {'name': shape['name']}})
        removed, lamps, crates = port_rule.no_crates(tree, ffa_project)
        # A decal on a crate that is not in its folder goes with it (Cologne (v0.69)'s
        # logic/resupply/ammo_decal, 0.67 m over team 0's crate; its ammo_decal(1) is on a bed).
        _, models = port_rule.crates_rule.crates(tree, ffa_project)
        gone = {e['where'].get('full_name') for e in removed if e['list'] == 'client_objects'}
        on_crates = [o for o in tree['client_objects'] if o['game_object_type'] == 'decal'
                     and o['full_name'] not in gone
                     and any(math.dist(o['position'], v['position']) < DECAL_ON_CRATE for _, v in models)]
        removed += [{'file': ffa_project, 'list': 'client_objects',
                     'where': {'game_object_type': 'decal', 'full_name': o['full_name']}} for o in on_crates]
        out['remove_entry'] += removed
        out['set'] += lamps
        decals = ' and the decal on one' if len(on_crates) == 1 else f' and {len(on_crates)} decals on them' if on_crates else ''
        said.append(f'{m.name}: Blackout maps_dict {m.blackout} (blackout/{level}_day_2.options), Free for All '
                    f'{m.ffa} (ffa/{level}_day_8.options on {level}/day_8, its {crates} ammo crates out{decals}), '
                    f'{len(rows)} team-2 points from {m.source}')
    out['_about'] = (
        'Blackout and Free for All on School (v0.69), Cologne (v0.69) and Vostok Radar Station (v0.69) (packs '
        'school-069d, cologne-069d, vostok-069d), as Rudnya '
        '(v0.69) has them. Blackout as blackout-mode-1 makes it: the battery config once more under blackout/, '
        'srp_variant blackout, the name st_srp_mode_blackout. Free for All as make_port_ffa_edits makes it for the '
        'ports: its own project <level>/day_8, a copy of the Team Deathmatch project without its ammo crates; its '
        f'config ffa/<level>_day_8.options, the Team Deathmatch config as mode 8 (rules 93, 91, 94, '
        f'{port_rule.KILLS_TO_WIN} kills, icon {port_rule.ICON_FFA}) on the copy; the native map\'s Free for All '
        'spawns (Rudnya (v0.69)\'s rule: the port is in its native map\'s world frame) as team-2 points after the '
        'teams\', each on the port\'s ground (check-points picks --add on the Team Deathmatch project; School and Cologne with --shift 1.5, '
        'Vostok without: a point with no floor dropped), 20 m '
        'enemy exclusion, 500 ms protection, no zones. ' + '; '.join(said) + '. Team Deathmatch and the battery modes '
        'unchanged. The manifest\'s last row on these files; generated by scripts/ffa-mode/make_v069_modes.py.')
    return {k: v for k, v in out.items() if v}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--live', type=Path, required=True)
    parser.add_argument('--native-points', metavar='PROJECT=TSV',
                        help="write a native map's Free for All spawns (level_08/day_8, level_03/day_8) as picks' "
                             "input and stop")
    parser.add_argument('--out', type=Path, default=OUTPUT)
    args = parser.parse_args()
    if args.native_points:
        project, out = args.native_points.split('=', 1)
        print(native_points(args.live, project, Path(out)), 'points', out)
        return
    base.write(edits(args.live), args.out)
    print(args.out)


if __name__ == '__main__':
    main()
