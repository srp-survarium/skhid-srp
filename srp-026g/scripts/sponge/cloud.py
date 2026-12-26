#!/usr/bin/env python3
"""Build sponge@11 from sponge@10: the cloud burns every part's pool and kills in 2.5 s.

python3 -I cloud.py --base <packs>/sponge-10 --out <packs>/sponge-11

The owner, of sponge@10's cloud (0.69d0's: fire on the life pool, 0.69d0's "health", which in
0.26g is the torso's "body", 0.2 a second: dead in 5 s): "sponge should also do damage for all
body parts, otherwise it looks strange", "it also still feels weak for some reason compared to
retail 0.30 version", "it should definitely hit all body parts, 5s to kill sounds too weak".

Each name of `hit_parts_filter` takes one hit of the zone's type each tick
(damage_zone_core::hit_objects 0x319AF0), found by name among the damage model's parts
(hit_body_part 0x2E5080 -> find_pool 0x2E58B0) and taken from that part's own health when the
body table routes the type nowhere: fire on a pool. So the six pools the hud's doll shows (body,
head, both hands, both legs) each take max_hit a second at full curve; the head, 0.4 of health
and lethal at 0, is the first to empty. max_hit 0.16 kills in 0.4 / 0.16 = 2.5 s. Retail 0.30
(0.30a3) killed through the toxins in 0.67 s bare and in 2.2 s behind a 0.7 mask (its toxic 1.5
a second on the face, sponge.md "The cloud of 0.30"); 2.5 s is the nearest to its masked figure
in the 2.5 to 4 s asked for. As sponge@10's cloud, no armour piece covers a pool (their
hit_params name hit boxes only): the Resistance skill's isolation alone takes its share off.
Every other file is sponge@10's as it is.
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

BASE = '6f8b4de284e40a71b96d4fd6ff4d433ec86c5b36d5a249d6e4f90f4b94e171da'
CONFIG = 'gameplay/items/artefacts/artefact_sponge.options'
# {key under data/active/damage_zone: (sponge@10's, sponge@11's)}
ZONE = {
    'hit_parts_filter': (['body'], ['body', 'head', 'left_hand', 'right_hand', 'left_leg', 'right_leg']),
    'max_hit': (0.20000000298023224, 0.16),
}


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--base', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    manifest = (args.base / 'pack.json').read_bytes()
    if not pack_manifest.known_as(manifest, BASE):
        sys.exit(f'{args.base}: not sponge@10 (pack.json sha256 {BASE})')
    if args.out.exists():
        sys.exit(f'{args.out}: already there')
    pack = json.loads(manifest)
    files = {op['path']: (args.base / 'files' / op['path']).read_bytes()
             for op in pack['operations'] if op['op'] == 'add_file'}
    config = bcw.loads(files[CONFIG])
    zone = config['data']['active']['damage_zone']
    was = {key: zone[key] for key in ZONE}
    if was != {key: old for key, (old, _) in ZONE.items()}:
        sys.exit(f'{CONFIG}: the cloud is {was}, not sponge@10\'s')
    for key, (_, new) in ZONE.items():
        zone[key] = new
    files[CONFIG] = bcw.dump(config)
    pack['version'] = '11'
    pack['notes'] = [f'scripts/sponge/cloud.py from sponge@10 {BASE}',
                     f'{CONFIG}: data/active/damage_zone hit_parts_filter {ZONE["hit_parts_filter"][0]} -> '
                     f'{ZONE["hit_parts_filter"][1]}, max_hit 0.2 -> 0.16 (dead in 2.5 s: the head\'s 0.4)'] \
        + pack['notes']
    args.out.mkdir()
    for path, blob in files.items():
        target = args.out / 'files' / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(blob)
    out = json.dumps(pack, ensure_ascii=False, indent=2).encode() + b'\n'
    (args.out / 'pack.json').write_bytes(out)
    out = pack_manifest.seal(args.out)
    print(f'pack\tsponge@11\t{sha256(out)}\t{pack["description"]}; @11: its cloud burns every part\'s pool, '
          f'dead in 2.5 s (scripts/sponge/cloud.py)')


if __name__ == '__main__':
    main()
