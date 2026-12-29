#!/usr/bin/env python3
"""Build sponge@9 from sponge@7: the passive heals the toxin pool at half the antitoxin's rate.

python3 -I passive.py --base <packs>/sponge-7 --out <packs>/sponge-9

The passive is a regeneration modifier of the pool `infection` (exe patch 59 links it with
Lifebone's callback 0x312590): (rate + regen_add) x regen_mul a second, the delay after a hit
(timeout + timeout_add) x timeout_mul, the limit (threshold + threshold_add) x threshold_mul. The
pool's own are 0, so it heals regen_add a second from the hit on (timeout_mul 0), up to full
(threshold_add 1.5). sponge@7's regen_add 1000 refilled it at the next tick (the owner,
2026-12-14: "sponge rn is too strong on healing from anomalous damage", "it should be twice slower
as antitoxin"). The antitoxin heals 0.5 of the pool over its 15 s (content-edit medicines.tsv):
1/30 a second. The Sponge heals 1/60 a second, the whole pool in 60 s. The value is a float where
sponge@7's is an int: exe patch 59 reads either (content_checks.py TYPE_CHANGES).
Every other file is sponge@7's as it is.
"""
import argparse
import hashlib
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'research-mode'))
import bcw  # noqa: E402

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

BASE = '29ba1f577c3e97e5e81bee576f687c361b05056ec0dedf9488e7613d171b9c5e'
CONFIG = 'gameplay/items/artefacts/artefact_sponge.options'
WAS = {'regen_add': 1000, 'regen_mul': 1, 'timeout_add': 0, 'threshold_mul': 1, 'timeout_mul': 0,
       'threshold_add': 1.5}
ANTITOXIN = 0.5 / 15
RATE = ANTITOXIN / 2


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--base', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    manifest = (args.base / 'pack.json').read_bytes()
    if not pack_manifest.known_as(manifest, BASE):
        sys.exit(f'{args.base}: not sponge@7 (pack.json sha256 {BASE})')
    if args.out.exists():
        sys.exit(f'{args.out}: already there')
    pack = json.loads(manifest)
    files = {op['path']: (args.base / 'files' / op['path']).read_bytes()
             for op in pack['operations'] if op['op'] == 'add_file'}
    config = bcw.loads(files[CONFIG])
    passive = config['data']['passive']
    if passive != WAS:
        sys.exit(f'{CONFIG}: data/passive is {passive}, not {WAS}')
    passive['regen_add'] = RATE
    files[CONFIG] = bcw.dump(config)
    pack['version'] = '9'
    pack['notes'] = [f'scripts/sponge/passive.py from sponge@7 {BASE}',
                     f'{CONFIG}: data/passive/regen_add 1000 -> 1/60 (half the antitoxin\'s 0.5 over 15 s)'] \
        + pack['notes']
    args.out.mkdir()
    for path, blob in files.items():
        target = args.out / 'files' / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(blob)
    out = json.dumps(pack, ensure_ascii=False, indent=2).encode() + b'\n'
    (args.out / 'pack.json').write_bytes(out)
    out = pack_manifest.seal(args.out)
    print(f'pack\tsponge@9\t{sha256(out)}\t{pack["description"]}; @9: its passive heals the toxin pool at half '
          f'the antitoxin\'s rate (scripts/sponge/passive.py)')


if __name__ == '__main__':
    main()
