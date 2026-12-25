#!/usr/bin/env python3
"""game_text.py <out dir>: <out dir>/GameText.as for MissionResultsHarness.as: GameText.DATA[language], the game's
own words the results screen takes beside srp's, from the twelve dictionaries, under the movie's keys (the score
rows' names under their dictionary keys)."""
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'client-patches'))
from localization_026g import CATALOG, LANGUAGES, read_translations  # noqa: E402

KEYS = {'victory': 'st_victory', 'defeat': 'st_defeat', 'money': 'st_money', 'experience': 'st_experience',
        'reputation': 'st_reputation', 'total': 'st_total', 'close': 'st_close', 'wasted': 'st_wasted',
        'statistics_score_quests': 'st_statistics_score_quests',
        'statistics_equipment_bonus': 'st_statistics_equipment_bonus',
        'autobuy_money_consulabels': 'st_autobuy_money_consulabels',
        'st_statistics_score_kills': 'st_statistics_score_kills',
        'st_statistics_score_help': 'st_statistics_score_help',
        'st_statistics_score_game_events': 'st_statistics_score_game_events'}


def main():
    data = {}
    for language, *_ in LANGUAGES:
        strings = read_translations(CATALOG / f'{language}.tsv')
        data[language] = {ui: strings[key] for ui, key in KEYS.items()}
    (Path(sys.argv[1]) / 'GameText.as').write_text(
        'package\n{\n'
        '    // Made by srp-026g/scripts/mission-results/game_text.py: do not edit.\n'
        '    public class GameText\n    {\n'
        f'        public static const DATA:Object = {json.dumps(data, ensure_ascii=False, indent=1)};\n'
        '    }\n}\n', encoding='utf-8')


if __name__ == '__main__':
    main()
