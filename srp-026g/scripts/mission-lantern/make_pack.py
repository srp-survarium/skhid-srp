#!/usr/bin/env python3
"""make_pack.py: the content pack mission-lantern, the unlit glass of the game's standing kerosene lantern.

usage: python3 -I make_pack.py --stock <folder> --out <packs folder>/mission-lantern-<version>

--stock  the stock resources.db's files at their game paths (`srp-game-data get --db <resources.db>
         --out <folder> <path>...`): every path of STOCK.
--out    the pack's folder (a new one): pack.json and files/, for `vostok-port pack` and the manifest's
         `pack` row (release/content.tsv).

The game has the lantern's glass only lit: its own model `stand_group_batlamp_glass_emit`, whose material
glows. The pack's model is that glass, the same meshes, in the game's material for the same glass without
the glow, and without collision (the lit glass's stays in the map). A mission's map draws it in the lit
glass's place while the lantern is switched off (docs/notes/breakable_lamps.md).
"""
import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
import sys

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

_spec = importlib.util.spec_from_file_location('bulb_config', Path(__file__).resolve().parents[1] / 'lobby-bulb/make_pack.py')
config = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(config)

PACK_ID = 'mission-lantern'
VERSION = '1'
LIT = 'models/props/light/stand_group_batlamp_glass_emit.model/'
DARK = 'models/props/light/srp_stand_group_batlamp_glass_dark.model/'
GLOWING, PLAIN = 'props/light/light_emitters_glass_emissive', 'props/light/light_emitters_glass'
# Model collision is off; the map places no collision of this model either.
COLLISION = ('collision_enabled', 'walker_collision_enabled')
STOCK = {
    LIT + 'render/export_properties': '6af96786fd60423f496a3955b7c4f9cafe15d0eda9bcdadbf8d26e8a77f8e07a',
    LIT + 'render/light_emitters_glass_s/converted_model': '4a3028d35d4ed63444c5d43f5ae6ba763db524ac855db48f28b85124ee6f32ca',
    LIT + 'render/light_emitters_glass_s/export_properties': '39a27302a42d1bfdd9d1ae1e8ea3596c677a7157c3eb853be30306f6fa61f5d9',
    LIT + 'render/lod1_light_emitters_glass_s/converted_model': '7df4ecb72eadf1daad385b8419f521459bf1f1a758eb0e527db6b56fdbdfa4d7',
    LIT + 'render/lod1_light_emitters_glass_s/export_properties': 'e00daa8d1608d428292debef80d9b179b61cc6d5a2e341ad610a3331dad086b8',
    LIT + 'render/lod2_light_emitters_s/converted_model': 'aa8d7fbd1c3fbb3b2ef933bbb936d9838ab671cdf7747c40e3ba9ba22dd23632',
    LIT + 'render/lod2_light_emitters_s/export_properties': '2b2877d034f64abb180bfc79885da0db22c007f30f930347079be547bfb55d7f',
    LIT + 'settings': 'ce64801b154a9c1ca96273d5c4548f4aecbdab34d78d1add426b1d397ed7b48f',
}


def plain(tree):
    """The settings' tree with every glowing material of the glass replaced, and how many were."""
    kind, value = tree
    if kind == config.T_STR:
        return ((kind, PLAIN), 1) if value == GLOWING else (tree, 0)
    if kind not in (config.T_NAMED, config.T_INDEXED):
        return tree, 0
    children, replaced = [], 0
    for child in value:
        name, node = child if kind == config.T_NAMED else (None, child)
        node, count = plain(node)
        replaced += count
        children.append((name, node) if kind == config.T_NAMED else node)
    return (kind, children), replaced


def unlit_settings(data):
    tree, replaced = plain(config.parse(data))
    if not replaced:
        raise ValueError(f'no surface of {LIT} has the material {GLOWING}')
    present = dict(tree[1])
    for key in COLLISION:
        if key in present:
            config.put(tree, key, (config.T_BOOL, 0))
        else:
            tree[1].append((key, (config.T_BOOL, 0)))
    return config.serialize(tree)


def files_of(stock):
    """{the pack's path: its bytes}."""
    return {DARK + path.removeprefix(LIT): unlit_settings(data) if path == LIT + 'settings' else data
            for path, data in stock.items()}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--stock', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    if args.out.exists():
        sys.exit(f'{args.out}: already there')
    stock = {}
    for path, sha in STOCK.items():
        data = (args.stock / path).read_bytes()
        if config.sha256(data) != sha:
            sys.exit(f"{path}: sha256 {config.sha256(data)}, not the game's file's {sha}")
        stock[path] = data
    files = files_of(stock)
    for path, data in files.items():
        target = args.out / 'files' / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
    content = ''.join(f'{path}\0{config.sha256(data)}\0' for path, data in sorted(files.items()))
    pack = {
        'format_version': 1,
        'id': PACK_ID,
        'version': VERSION,
        'target_build': '0.26g',
        'description': "The unlit glass of the standing kerosene lantern, for the lantern that a mission switches off. "
                       "Files SHA-256: " + hashlib.sha256(content.encode()).hexdigest(),
        'requires': [],
        'operations': [{'op': 'add_file', 'path': path} for path in sorted(files)],
    }
    (args.out / 'pack.json').write_text(json.dumps(pack, indent=2) + '\n', encoding='utf-8', newline='\n')
    pack_manifest.seal(args.out)
    print(f'{PACK_ID}@{VERSION} {config.sha256((args.out / "pack.json").read_bytes())}')


if __name__ == '__main__':
    main()
