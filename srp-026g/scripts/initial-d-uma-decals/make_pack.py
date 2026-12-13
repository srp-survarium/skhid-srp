#!/usr/bin/env python3
"""Build the Initial D logo, Gold Ship and Agnes Tachyon as cloth decals (README.md)."""
import argparse
import importlib.util
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location('cloth_decals', HERE.parent / 'snufkin-decals' / 'make_pack.py')
cloth = importlib.util.module_from_spec(spec)
spec.loader.exec_module(cloth)

# Dictionary id, decal resource, atlas cell, picture.
ITEMS = (
    (2679, '4_85', (1, 28), 'initial-d.png'),
    (2680, '4_86', (1, 29), 'gold-ship.png'),
    (2681, '4_87', (1, 30), 'agnes-tachyon.png'),
)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--stock', required=True, type=Path)
    parser.add_argument('--out', required=True, type=Path)
    args = parser.parse_args()
    stock = cloth.kosovo.read_inputs(args.stock, cloth.STOCK, '--stock')
    catalogs = {}
    for language in cloth.LANGUAGES:
        name = 'russian' if language == 'original' else language
        source = HERE.parents[1] / 'client-patches' / 'localization' / f'{name}.tsv'
        catalogs[language] = dict(line.split('\t', 1) for line in source.read_text(encoding='utf-8').splitlines()
                                  if line.startswith('st_character_decals_'))
    items, art = [], {}
    for dict_id, rc, icon, filename in ITEMS:
        key = f'st_character_decals_{rc}_name'
        items.append(dict(dict_id=dict_id, rc=rc, icon=icon, cutout=filename,
                          names={lang: table[key] for lang, table in catalogs.items()}))
        art[filename] = (HERE / 'art' / filename).read_bytes()

    cloth.build(args.out, None, art, stock, items, 'initial-d-uma-decals', '2',
                'Initial D (2679), Gold Ship (2680) and Agnes Tachyon (2681), cloth decals '
                '(scripts/initial-d-uma-decals)',
                ['Pictures and sources: srp-026g/scripts/initial-d-uma-decals/README.md'])


if __name__ == '__main__':
    main()
