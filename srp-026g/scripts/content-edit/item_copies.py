#!/usr/bin/env python3
"""The lobby's ItemCopies, made of items.tsv at every build of the movie (flash/lobby_menu/movie.json
`made`; tools/actionscript/README.md, "Tables").

usage: python3 -I item_copies.py ItemCopies

Prints the table: a row `copy` a golden or premium copy (`like`: its plain item, `start`: the
modifications of its own a new one comes with), a row `form` an item that is another form of one
(`form`: its base item), each by dict id. srp reads the same columns from its game data
(srp_like, srp_start, srp_form), which this file makes; the movie cannot read them.
"""
import csv
import sys
from pathlib import Path

ITEMS = Path(__file__).resolve().parent / 'items.tsv'


def copies():
    """[(list, dict id, of, start)]: `copy` a copy (its plain item, its start: [modification ids]),
    `form` another form (its base item, [])."""
    with ITEMS.open(encoding='utf-8') as source:
        rows = list(csv.DictReader((line for line in source if not line.startswith('#')), delimiter='\t'))
    ids = {row['name']: int(row['items']) for row in rows}
    out = []
    for row in rows:
        if row['like']:
            out.append(('copy', int(row['items']), ids[row['like']], [int(i) for i in row['start'].split()]))
        if row['form']:
            out.append(('form', int(row['items']), ids[row['form']], []))
    return out


def main():
    if sys.argv[1:] != ['ItemCopies']:
        sys.exit(__doc__)
    sys.stdout.write('list\tdict:int\tof:int\tstart:String\n' + ''.join(
        f'{kind}\t{dict_id}\t{of}\t{" ".join(map(str, start))}\n' for kind, dict_id, of, start in copies()))


if __name__ == '__main__':
    main()
