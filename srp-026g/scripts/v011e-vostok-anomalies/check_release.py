#!/usr/bin/env python3
"""Extract a normal builder's candidate and verify the complete Vostok maps."""
import argparse
from pathlib import Path
import subprocess

import make_pack
import check_composed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--tool', required=True)
    parser.add_argument('--db', required=True)
    parser.add_argument('--patch', action='append', default=[])
    parser.add_argument('--candidate', required=True)
    parser.add_argument('--work', type=Path, required=True)
    args = parser.parse_args()
    args.work.mkdir(parents=True, exist_ok=True)
    layers = ['--db', args.db]
    for patch in args.patch:
        layers += ['--patch', patch]
    listing = subprocess.check_output([args.tool, 'files', *layers], text=True)
    paths = {line.split()[1] for line in (make_pack.HERE / 'inputs.sha256').read_text().splitlines()}
    paths.update(('gameplay/game_modes/level_03_day_5.options', 'gameplay/db_static_dictionaries'))
    paths.update(check_composed.REPAIRS)
    paths.update(line.split('\t')[0] for line in listing.splitlines()
                 if line.startswith('models/ported/v011e/level/03/terrain_p_')
                 and line.split('\t')[0].endswith('/settings'))
    reference = args.work / 'reference'
    composed = args.work / 'composed'
    path_file = args.work / 'paths.txt'
    path_file.write_text('\n'.join(sorted(paths)) + '\n')
    subprocess.run([args.tool, 'get', *layers, '--paths', str(path_file), '--out', str(reference)], check=True)
    paths.update(('projects/v011e_level_03/day_5/client_project',
                  'gameplay/game_modes/v011e_level_03_day_5.options'))
    path_file.write_text('\n'.join(sorted(paths)) + '\n')
    subprocess.run([args.tool, 'get', *layers, '--patch', args.candidate,
                    '--paths', str(path_file), '--out', str(composed)], check=True)
    check_composed.check(reference, composed)


if __name__ == '__main__':
    main()
