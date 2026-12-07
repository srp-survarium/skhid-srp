#!/usr/bin/env python3
"""Compile all game dictionaries from the same checked-in TSV catalog.

Called by content_edit.py as the final edit in release/content.tsv.
"""
from check_localization_026g import audit_catalog, failed
from localization_026g import LANGUAGES, VALUE, encode_strings, fill_values, read_strings, read_translations


def compile_catalog(directory, sources, numbers=None):
    """`numbers(key, path)`: {config: its number at `path`} of the gameplay configs naming `key`, for
    the numbers of the game data in the texts (localization_026g.VALUE); a text with one stops it
    without them."""
    report = audit_catalog(directory)
    if failed(report):
        problems = {language: {field: value for field, value in result.items()
                              if field not in ('entries', 'unchanged') and value}
                    for language, result in report['languages'].items()}
        raise ValueError(f'invalid localization catalog: {problems}; '
                         f'missing languages: {report["missing_languages"]}; '
                         f'unregistered languages: {report["unexpected_languages"]}')
    dictionaries = {language: read_translations(directory / f'{language}.tsv')
                    for language, *_ in LANGUAGES}

    def no_numbers(key, path):
        raise ValueError(f'{key}: a number of the game data ({path}) and no game data to fill it from')
    for language, strings in dictionaries.items():
        for key, text in strings.items():
            if VALUE.search(text):
                strings[key] = fill_values(text, key, numbers or no_numbers)
                if len(strings[key].encode('utf-8')) >= 512:
                    raise ValueError(f'{language} {key}: over 511 bytes with its numbers')
    # `original` is the engine's internal Russian alias, not another translation.
    dictionaries['original'] = dictionaries['russian']
    for language, source in sources.items():
        previous, _ = read_strings(bytes(source))
        missing = previous.keys() - dictionaries[language].keys()
        if missing:
            raise ValueError(f'{language}: source keys missing from TSV: {sorted(missing)}')
    return {language: encode_strings(strings) for language, strings in dictionaries.items()}
