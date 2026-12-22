#!/usr/bin/env python3
"""harness_text.py <out dir> [language ...]: <out dir>/HarnessText.as for the Ruffle harnesses.

HarnessText.DATA[language] is what the exe gives the lobby and login movies through
set_localization_data in that language for srp's own texts: each st_srp_ key under its own name
(localization_026g.flash_rows, the rows the content compile adds to their UI mapping), its text
from the language's TSV with each key it names ({USE}) the action's default key's text, as the exe
makes it (localization_026g.expand_keys). HarnessText.STOCK[language] is the same for the stock texts a
harness lays out (STOCK_KEYS: the movie's key and its dictionary key). HarnessText.LANGUAGES
lists the languages, the registry's order (default: every registered language).
"""
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'client-patches'))
from localization_026g import CATALOG, LANGUAGES, expand_keys, flash_rows, read_translations  # noqa: E402

# The stock texts a harness lays out: beside the weight and speed in the inventory's profile (the
# weight-ui harness); the shop's foot: Buy, the compare box (the shop-owned-mark harness); the skills
# window's points to spend (the set-skill-points harness).
STOCK_KEYS = {'equipment_weight': 'st_equipment_weight',
              'buy': 'st_buy', 'checkbox_compare_items': 'st_checkbox_compare_items',
              'points_aviable': 'st_points_aviable'}


def main():
    out = Path(sys.argv[1])
    languages = sys.argv[2:] or [name for name, *_ in LANGUAGES]
    data, stock = {}, {}
    for language in languages:
        strings = read_translations(CATALOG / f'{language}.tsv')
        data[language] = {ui: expand_keys(strings[key], strings) for ui, key in flash_rows(strings)}
        # Room vote cards resolve the configuration's ui.map_name directly.
        data[language].update((key, value) for key, value in strings.items()
                              if key.startswith(('st_level_', 'st_cs_', 'st_soc_', 'st_cop_')) and key.endswith('_name'))
        stock[language] = {ui: expand_keys(strings[key], strings) for ui, key in STOCK_KEYS.items()}
    out.mkdir(parents=True, exist_ok=True)
    (out / 'HarnessText.as').write_text(
        'package\n{\n'
        '    // Made by srp-026g/scripts/localization-check/harness_text.py: do not edit.\n'
        '    public class HarnessText\n    {\n'
        f'        public static const LANGUAGES:Array = {json.dumps(languages)};\n'
        f'        public static const DATA:Object = {json.dumps(data, ensure_ascii=False, indent=1)};\n'
        f'        public static const STOCK:Object = {json.dumps(stock, ensure_ascii=False, indent=1)};\n'
        '    }\n}\n', encoding='utf-8')


if __name__ == '__main__':
    main()
