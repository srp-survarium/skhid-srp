#!/usr/bin/env python3
"""retune.py: the hand-painted paints' maps made again, laid over the packs as one version of each.

usage: python3 retune.py --bundle <folder> --packs <packs folder> --modules <n> <m> --own-camo <n>
                         --stock <resources.db> --base-19 <resources.db.patch_19> --game-data <srp-game-data>

Each paint's build with --retune <n> <bundle> first writes its maps made again at their places in
weapon-modules@<n> under <bundle>/overlay (painted.retune). This makes weapon-modules@<m>: @<n> with
those maps (../weapon-modules/pack_over.py), and weapon-own-camo@<make_pack.py's VERSION>: @<own-camo>
with every hand-painted paint's lobby icons and site picture drawn anew over it (painted.items).
The bodies, materials, the modules table and the decal coordinates stay as they are.
"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile

from hand_painted import hand_painted
import painted

HERE = Path(__file__).resolve().parent


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    for name in ('bundle', 'packs', 'stock', 'base-19'):
        ap.add_argument('--' + name, required=True, type=Path)
    ap.add_argument('--game-data', required=True)
    ap.add_argument('--modules', nargs=2, required=True)
    ap.add_argument('--own-camo', required=True)
    ap.add_argument('--note', required=True)
    args = ap.parse_args()
    out = args.packs / f'weapon-own-camo-{painted.camo.VERSION}'
    if out.exists():
        raise FileExistsError(out)
    rows = [row for row in painted.camo.rows() if hand_painted(row['body'])]
    src = args.packs / f'weapon-modules-{args.modules[0]}'
    record = json.loads(src.with_suffix('.modules-069d.json').read_text())
    assert all(row['body'] in record['guns'] for row in rows), 'a paint is not laid'
    subprocess.run([sys.executable, HERE.parent / 'weapon-modules/pack_over.py', '--from', src,
                    '--bundle', args.bundle, '--version', args.modules[1], '--note', args.note], check=True)
    mods = args.packs / f'weapon-modules-{args.modules[1]}'
    ports = [args.packs / name for name in ('weapons-031-13', 'weapons-046-13', 'weapons-069-20', 'rifle-scopes-19')]
    with tempfile.TemporaryDirectory(dir=args.packs) as work:
        painted.items(args, [(row, None) for row in rows], Path(work), mods, record, ports, [args.base_19])
    print(f"{out.name}\t{hashlib.sha256((out / 'pack.json').read_bytes()).hexdigest()}")


if __name__ == '__main__':
    main()
