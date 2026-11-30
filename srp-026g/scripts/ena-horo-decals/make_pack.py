#!/usr/bin/env python3
"""Build E01 and H10 as cloth decals from the ENA portrait and Horo cutout."""
import argparse
import importlib.util
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location('cloth_decals', HERE.parent / 'snufkin-decals' / 'make_pack.py')
cloth = importlib.util.module_from_spec(spec)
spec.loader.exec_module(cloth)

ITEMS = (
    (2677, '4_83', (1, 26), 'ena-talking.gif'),
    (2678, '4_84', (1, 27), 'horo-red-apple.png'),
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

    cloth.build(args.out, None, art, stock, items, 'ena-horo-decals', '2',
                'ENA Talking portrait (2677) and Horo Red apple (2678), cloth decals',
                ['E01: first frame of the ENA talking portrait, https://ena.wiki.gg/wiki/File:Ena_talking.gif',
                 'H10: Horo with a red apple by Tsuyadashi Shuuji, https://safebooru.org/index.php?page=post&s=view&id=2043592'])


if __name__ == '__main__':
    main()
