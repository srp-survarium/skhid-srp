"""Compare two outdoor views of every Vostok mode with native day, evening and rain.

Pass --render EXE CONTENT GAME_DATA to launch the games.
Without --render, read existing captures in <output>/<maps_dict id>/.
"""
import argparse
import json
from pathlib import Path
import subprocess
import sys

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / 'research-mode')]
import bcw  # noqa: E402
from compare import pixels, reference_pixels  # noqa: E402

WEATHERS = {'day': 'day', 'evn': 'evening', 'rain': 'rain'}
VIEWS = ('factory_upper', 'radar_spawn05')


def maps(dictionaries):
    modes = {}
    for row in bcw.load(dictionaries)['maps_dict']:
        config = Path(row['cfg_mode_name'])
        if not config.name.startswith('v011w_level_03_'):
            continue
        token, project = config.stem.removeprefix('v011w_level_03_').split('_')
        mode = config.parent / project
        group = modes.setdefault(mode, {})
        weather = WEATHERS[token]
        if weather in group:
            raise ValueError(f'duplicate map for {config}')
        group[weather] = row['id']
    if len(modes) != 9 or len({i for group in modes.values() for i in group.values()}) != 27:
        raise ValueError(f'expected nine Vostok modes and 27 distinct map IDs, got {modes}')
    return modes


def baselines(reference, pose):
    images = {w: reference_pixels(reference / w, pose) for w in WEATHERS.values()}
    # Inside half the distance to the nearest other weather, the intended
    # original must be closest. A blank can win a simple nearest-weather
    # comparison against rain.
    return {w: (image, min(np.abs(image - other).mean() for k, other in images.items() if k != w) / 2)
            for w, image in images.items()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('dictionaries', type=Path, help='composed gameplay/db_static_dictionaries')
    parser.add_argument('reference', type=Path, help='native 0.11e captures by weather')
    parser.add_argument('output', type=Path)
    parser.add_argument('--render', nargs=3, type=Path, metavar=('EXE', 'CONTENT', 'GAME_DATA'))
    args = parser.parse_args()
    modes = maps(args.dictionaries)
    script = json.loads((HERE / 'views.json').read_text())
    poses = {p['name']: p for p in script['poses']}
    refs = {name: baselines(args.reference, poses[name]) for name in VIEWS}
    if args.render:
        exe, content, game_data = args.render
        args.output.mkdir(parents=True)
        script['poses'] = [poses[name] for name in VIEWS]
        views = args.output / 'views.json'
        views.write_text(json.dumps(script))

    print('map', 'mode', 'weather', *VIEWS, sep='\t')
    for mode, group in modes.items():
        for weather, map_id in group.items():
            path = args.output / str(map_id)
            if args.render:
                subprocess.run([sys.executable, HERE.parent / 'capture/capture.py', '--map', str(map_id),
                                '--poses', views, '--out', path, '--idle', '12', '--exe', exe,
                                '--content', content, '--game-data', game_data], check=True)
            scores = []
            for name, originals in refs.items():
                shot = pixels(path / f'{name}.png')
                original, limit = originals[weather]
                mae = np.abs(shot - original).mean()
                if mae >= limit:
                    raise ValueError(f'{path / name} differs from {weather} by {mae:.2f}, '
                                     f'expected less than {limit:.2f}')
                scores.append(f'{mae:.2f}')
            print(map_id, mode, weather, *scores, sep='\t', flush=True)


if __name__ == '__main__':
    main()
