#!/usr/bin/env python3
"""make_pack.py: the content pack of the glow at what a mission's players look for (exe patch 619;
../../docs/notes/client_patch.md): soft yellow specks.

usage: python3 -I make_pack.py --stock <folder> --out <packs folder>/mission-glow-<version>

--stock  the files of STOCK at their game paths, as players have them
         (`srp-game-data get <the game's layers> --out <folder> <path>...`).
--out    the pack's folder (a new one): pack.json and files/, for `vostok-port pack` and the
         manifest's `pack` row (release/content.tsv).

The specks are a copy of the idle particle of the artefact that lies to be taken
(fx/artifacts/wood_shain), teal there: every colour of the particle system, its point light's too,
keeps its brightness and alpha and takes YELLOW's hue. The one emitter that has its colour from its
material (the core) draws with a yellow copy of that material.
"""
import argparse
import importlib.util
import json
from pathlib import Path
import sys



def binary_configs():
    """The artefacts' glow pack script, whose reader and writer of the game's binary configs this one uses. Loaded by
    its path: it has the name of this script."""
    path = Path(__file__).resolve().parent.parent / 'artefact-glow' / 'make_pack.py'
    spec = importlib.util.spec_from_file_location('artefact_glow', path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


CONFIGS = binary_configs()
T_NAMED, T_INDEXED, T_STR = CONFIGS.T_NAMED, CONFIGS.T_INDEXED, CONFIGS.T_STR
parse, serialize, sha256 = CONFIGS.parse, CONFIGS.serialize, CONFIGS.sha256

PACK_ID = 'mission-glow'
VERSION = '1'
STOCK_PARTICLE = 'particles/fx/artifacts/wood_shain.particle'
STOCK_CORE = 'material_instances/fx/artifacts/shain_light_core.material'
STOCK = {
    STOCK_PARTICLE: '0ae0a273085324f2cb0a72ea1fedc0dd292938ce153b02eb56510be5c3fadc86',
    STOCK_CORE: '9ef70f3ce47e3f32462484e1b964658601f9b0036adcdf980f6a94dcc359f1e1',
}
# The names of the copies; PARTICLE is the path that exe patch 619 asks for.
PARTICLE, CORE = 'fx/mission/find_glow', 'fx/mission/find_glow_core'
YELLOW = (1.0, 0.82, 0.35)
T_COLOUR = 8    # a vector of four floats


def in_yellow(colour):
    """`colour` (red, green, blue, alpha) as bright and as opaque, in YELLOW's hue."""
    brightest = max(colour[:3])
    return [brightest * channel for channel in YELLOW] + colour[3:]


def yellowed(tree, path=''):
    """`tree` with every colour of it yellow and CORE as its core's material."""
    t, v = tree
    if t == T_NAMED:
        return (t, [(k, yellowed(c, f'{path}/{k}')) for k, c in v])
    if t == T_INDEXED:
        return (t, [yellowed(c, path) for c in v])
    if t == T_COLOUR and 'color' in path.lower():
        return (t, in_yellow(v))
    if t == T_STR and f'material_instances/{v}.material' == STOCK_CORE:
        return (t, CORE)
    return tree


def yellow_material(tree):
    """`tree` with its constant_emissive colour yellow."""
    t, v = tree
    if t == T_NAMED:
        return (t, [(k, emissive(c) if k == 'constant_emissive' else yellow_material(c)) for k, c in v])
    return tree


def emissive(constant):
    t, v = constant
    return (t, [(k, (T_COLOUR, in_yellow(c[1])) if k == 'value' else c) for k, c in v])


def files_of(stock):
    """The pack's files, by their game paths, of the files of STOCK."""
    return {
        f'particles/{PARTICLE}.particle': serialize(yellowed(parse(stock[STOCK_PARTICLE]))),
        f'material_instances/{CORE}.material': serialize(yellow_material(parse(stock[STOCK_CORE]))),
    }


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--stock', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    if args.out.exists():
        sys.exit(f'{args.out}: already there')
    stock = {}
    for path, sha in STOCK.items():
        data = (args.stock / path).read_bytes()
        if sha256(data) != sha:
            sys.exit(f"{path}: sha256 {sha256(data)}, not the game's file's {sha}")
        stock[path] = data
    files = files_of(stock)
    for path, data in files.items():
        target = args.out / 'files' / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
    content = ''.join(f'{path}\0{sha256(data)}\0' for path, data in sorted(files.items()))
    pack = {
        'format_version': 1,
        'id': PACK_ID,
        'version': VERSION,
        'target_build': '0.26g',
        'description': "The soft yellow specks over what a mission's players look for (exe patch 619): a copy of the "
                       "lying artefact's idle particle in yellow. Files SHA-256: " + sha256(content.encode()),
        'requires': [],
        'operations': [{'op': 'add_file', 'path': path} for path in sorted(files)],
    }
    (args.out / 'pack.json').write_text(json.dumps(pack, indent=2) + '\n', encoding='utf-8', newline='\n')
    print(f'{PACK_ID}@{VERSION} {sha256((args.out / "pack.json").read_bytes())}')


if __name__ == '__main__':
    main()
