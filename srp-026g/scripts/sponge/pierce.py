#!/usr/bin/env python3
"""Build sponge@12 from sponge@11: nothing a kit holds takes anything off the cloud.

python3 -I pierce.py --base <packs>/sponge-11 --out <packs>/sponge-12

The owner, 2026-12-14: "make resistance skill not protect against sponge". A zone's hit keeps
damage x (1 - clamp(armour - piercing, 0, 1)) of each part it names (hit_by_type 0x32A07E), the
armour being the worn pieces' for that part and type plus the Resistance skill's 0.05 a rank for
the anomalous types (patch 109's hook at 0x32A083, five ranks at most: 0.25), and the piercing
the zone's max_armor_piercing x the hit curve where the body stands (damage_zone_core::hit_objects
0x319B85..0x319BEF; the loader 0x3195CC takes it at +1C4h, an int or a float). The cloud names
the six pools, which no piece covers (a piece's hit_params name hit boxes only), so its armour is
at most Resistance's 0.25. max_armor_piercing 10 makes the piercing 1 at the curve's least (0.1,
the edge and feet outside the cylinder) and 10 at its full: over that everywhere, the hit kept
whole. An int, as sponge@11's 0 is.
Every other file is sponge@11's as it is.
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

BASE = '509eeecfc6c9cac60aae8927403c1f29df79c9bf85d5f4c6deb1a1448ca660c2'
CONFIG = 'gameplay/items/artefacts/artefact_sponge.options'
PIERCE = (0, 10)


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--base', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    manifest = (args.base / 'pack.json').read_bytes()
    if not pack_manifest.known_as(manifest, BASE):
        sys.exit(f'{args.base}: not sponge@11 (pack.json sha256 {BASE})')
    if args.out.exists():
        sys.exit(f'{args.out}: already there')
    pack = json.loads(manifest)
    files = {op['path']: (args.base / 'files' / op['path']).read_bytes()
             for op in pack['operations'] if op['op'] == 'add_file'}
    config = bcw.loads(files[CONFIG])
    zone = config['data']['active']['damage_zone']
    if zone['max_armor_piercing'] != PIERCE[0] or not isinstance(zone['max_armor_piercing'], int):
        sys.exit(f'{CONFIG}: max_armor_piercing is {zone["max_armor_piercing"]!r}, not sponge@11\'s {PIERCE[0]}')
    zone['max_armor_piercing'] = PIERCE[1]
    files[CONFIG] = bcw.dump(config)
    pack['version'] = '12'
    pack['notes'] = [f'scripts/sponge/pierce.py from sponge@11 {BASE}',
                     f'{CONFIG}: data/active/damage_zone/max_armor_piercing {PIERCE[0]} -> {PIERCE[1]} (over '
                     f'Resistance\'s isolation, the most a pool\'s armour can be, at every point of the cloud)'] \
        + pack['notes']
    args.out.mkdir()
    for path, blob in files.items():
        target = args.out / 'files' / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(blob)
    out = json.dumps(pack, ensure_ascii=False, indent=2).encode() + b'\n'
    (args.out / 'pack.json').write_bytes(out)
    out = pack_manifest.seal(args.out)
    print(f'pack\tsponge@12\t{sha256(out)}\t{pack["description"]}; @12: no armour or isolation takes anything off its '
          f'cloud (scripts/sponge/pierce.py)')


if __name__ == '__main__':
    main()
