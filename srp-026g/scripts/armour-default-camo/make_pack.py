#!/usr/bin/env python3
"""Restore retail default camouflage textures omitted from the 0.26g armour ports.

--donor029 and --donor031 are the game directories from Survarium29c and
Survarium31a in Survarium_archives.zip. Only the three volumes below are read.
--out is a new armour-default-camo-1 content pack directory.
"""
import argparse
import hashlib
import json
from pathlib import Path
import sys
import tempfile

SCRIPTS = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(SCRIPTS / 'equipment-046'))
from donors import Layers, digest, listing

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

VOLUMES_029 = {
    'resources.13.db': '6aca8a400a32a9418fb8fdf476ab44a2e6f7abc202df20a14f61d52e8e2d1245',
    'resources.14.db': '2c77c4041c3eb42d5a91d6f84add82fc79db6990a4bc77e04cc2ea978427bebb',
}
VOLUMES_031 = {
    'resources.06.db': '6aa48975fd3f14aa621ef7c7b9a12ae639bb32e3caaa08755fe886c23caf6689',
}
CHANNELS = ('_camo', '_camo_nmap', '_camo_smap')


def volumes(binary, folder, checksums):
    owners = {}
    for name, checksum in checksums.items():
        path = folder / name
        if digest(path) != checksum:
            raise ValueError(f'{path}: wrong retail volume')
        args = ['--db', str(path)]
        owners.update((resource, args) for resource in listing(binary, args))
    return Layers(binary, owners)


def build(args):
    early = volumes(args.game_data_bin, args.donor029, VOLUMES_029)
    later = volumes(args.game_data_bin, args.donor031, VOLUMES_031)
    assets = set((SCRIPTS / 'equipment-029/assets.txt').read_text().splitlines())
    # Each AOAC belongs to a surface that takes a camouflage. The client
    # derives the three default texture names from that surface's diffuse.
    early_paths = set()
    for mask in sorted(path for path in assets if path.endswith('_aoac.dds')):
        stem = mask.removesuffix('_aoac.dds')
        for channel in CHANNELS:
            texture = stem + channel + '.dds'
            if texture in early:
                early_paths.update((texture, stem + channel + '.options'))
    if early_paths & assets:
        raise ValueError('equipment-029 already supplies part of the default camouflage')

    # The premium Edge sniper vest has its own three default maps in 0.31a.
    # Black Market Sturm trousers have only the colour in equipment-046.
    # 0.46c2 uses the same normal/gloss files on trousers and torso, byte for
    # byte (including their options). Those torso files are already in 0.31a.
    later_files = {}
    for channel in CHANNELS:
        for ext in ('.dds', '.options'):
            vest = 'textures/character/human/edge_sniper_06/edge_sniper_06_torso_prem' + channel + ext
            later_files[vest] = vest
            if channel != '_camo':
                sturm = 'textures/character/human/black_market_sturm_10/black_market_sturm_10_'
                later_files[sturm + 'legs' + channel + ext] = sturm + 'torso' + channel + ext

    with tempfile.TemporaryDirectory(dir=args.out.parent) as temp:
        work = Path(temp)
        pack_dir = work / 'pack'
        files = pack_dir / 'files'
        early.extract(early_paths, files, work / 'extract')
        later.extract(later_files.values(), work / 'later', work / 'extract')
        for dest, source in later_files.items():
            target = files / dest
            target.parent.mkdir(parents=True, exist_ok=True)
            (work / 'later' / source).rename(target)
        paths = sorted(early_paths | later_files.keys())
        pack = {
            'format_version': 1, 'id': 'armour-default-camo', 'version': '1',
            'target_build': '0.26g', 'requires': ['equipment-029', 'equipment-046'],
            'description': 'Retail default camouflage colours, normals and smoothness for ported armour.',
            'operations': [{'op': 'add_file', 'path': path} for path in paths],
        }
        manifest = (json.dumps(pack, indent=2) + '\n').encode()
        (pack_dir / 'pack.json').write_bytes(manifest)
        manifest = pack_manifest.seal(pack_dir)
        pack_dir.rename(args.out)
    print(f'{len(paths)} files, pack.json sha256 {hashlib.sha256(manifest).hexdigest()}')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--donor029', type=Path, required=True)
    parser.add_argument('--donor031', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--game-data-bin', default='srp-game-data')
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    build(args)
