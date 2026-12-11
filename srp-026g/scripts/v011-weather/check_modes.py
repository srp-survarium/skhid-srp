#!/usr/bin/env python3
"""check_modes.py: whether the live day's hand-made places (v011w-modes-1.json) fit Vostok Radar Station (v0.11)'s
day, evening and rain as they fit the live day: each Free for All solo point and each Research station's
place, stood on the version's walker floors (artefact-hunt/floors.py, crates/mapdata's body) beside the same
place on the live day's.

usage: python3 -I check_modes.py <mapdata folder> <edit list>

<mapdata folder> holds `mapdata-dump --project` of v011e_level_03/day_5, day_8 (the live day) and of each
version's <weather>_5 and <weather>_8 (a build with the edit list). A place fits when a body stands there: ground
within 0.3 m under it (0.26g's own points lie up to 0.1 m under theirs), 1.8 m of room over it, no wall within
0.38 m of its middle. A place that fits on the live day and not on a version is said, with how it misses.
"""
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'artefact-hunt'))
import floors  # noqa: E402

VERSIONS = (('day', 'v011w_level_03', 'day'), ('evening', 'v011w_level_03_evn', 'evening'), ('rain', 'v011w_level_03_rain', 'rain'))


def fits(stand):
    return (stand['drop'] is not None and -0.11 <= stand['drop'] <= 0.3
            and (stand['head'] is None or stand['head'] >= floors.HEIGHT) and stand['wall'] >= floors.RADIUS)


def why(stand):
    if stand['drop'] is None:
        return 'no ground under it'
    out = []
    if not -0.11 <= stand['drop'] <= 0.3:
        out.append(f"ground {stand['drop']:.2f} m under it")
    if stand['head'] is not None and stand['head'] < floors.HEIGHT:
        out.append(f"{stand['head']:.2f} m of room over it")
    if stand['wall'] < floors.RADIUS:
        out.append(f"a wall {stand['wall']:.2f} m from it")
    return ', '.join(out)


def main():
    folder, edits = Path(sys.argv[1]), json.loads(Path(sys.argv[2]).read_text())
    solo = {}
    stations = {}
    for e in edits['append_entry']:
        if e['list'] == 'server_objects/respawn_points':
            solo.setdefault(e['file'], []).append((e['value']['full_name'], tuple(e['value']['position'])))
        if e['list'] == 'render_visuals':
            stations.setdefault(e['file'], []).append((f"{e['value']['visual_name']} #{len(stations.get(e['file'], []))}", tuple(e['value']['position'])))
    worlds = {}

    def world(name, points):
        if name not in worlds:
            worlds[name] = floors.World(floors.load(folder / f'{name}.mapdata'), points)
        return worlds[name]

    bad = 0
    # the solo points: a body stands there on the version as it does on the live day
    first = next(iter(solo.values()))
    live = world('v011e_level_03_day_8', [p for _, p in first])
    live_fits = {name: fits(live.stand(p)) for name, p in first}
    for version, folder_name, weather in VERSIONS:
        points = solo[f'projects/{folder_name}/{weather}_8/client_project']
        w = world(f'{folder_name}_{weather}_8', [p for _, p in points])
        misses = [f'{name} at ({p[0]:.2f}, {p[1]:.2f}, {p[2]:.2f}): {why(w.stand(p))}'
                  for name, p in points if live_fits[name] and not fits(w.stand(p))]
        print(f'{version} solo points: {len(points)}; fit as on the live day: '
              f'{sum(1 for n, _ in points if live_fits[n]) - len(misses)}; not fitting on the live day either: '
              f'{sum(1 for n, _ in points if not live_fits[n])}; misses: {len(misses)}')
        for line in misses:
            print('  ' + line)
        bad += len(misses)
    # the station props: what they rest on (with their own collision, in both) at the live day's height
    first = next(iter(stations.values()))
    live = world('v011e_level_03_day_5', [p for _, p in first])
    live_below = {name: live.stand(p, lying=True)['below'] for name, p in first}
    for version, folder_name, weather in VERSIONS:
        points = stations[f'projects/{folder_name}/{weather}_5/client_project']
        w = world(f'{folder_name}_{weather}_5', [p for _, p in points])
        misses = []
        for name, p in points:
            below = w.stand(p, lying=True)['below']
            if (below is None) != (live_below[name] is None) or (below is not None and abs(below - live_below[name]) > 0.1):
                misses.append(f'{name} at ({p[0]:.2f}, {p[1]:.2f}, {p[2]:.2f}): rests at {below}, on the live day at {live_below[name]}')
        print(f'{version} station props: {len(points)}; resting as on the live day: {len(points) - len(misses)}; misses: {len(misses)}')
        for line in misses:
            print('  ' + line)
        bad += len(misses)
    sys.exit(1 if bad else 0)


if __name__ == '__main__':
    main()
