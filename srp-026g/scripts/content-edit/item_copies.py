#!/usr/bin/env python3
"""The lobby's ItemCopies, made of items.tsv at every build of the movie (flash/lobby_menu/movie.json
`made`; tools/actionscript/README.md, "Tables").

usage: python3 -I item_copies.py ItemCopies

Prints the table: a row `form` an item that is another form of one (`form`: its base item; `name`:
the form's, which names the lobby's texts of its switch, st_srp_form_<name> on the base item and
st_srp_form_<name>_back on the form), by dict id. srp reads the same column from its game data
(srp_form), which this file makes; the movie cannot read it.
"""
import csv
import sys
from pathlib import Path

ITEMS = Path(__file__).resolve().parent / 'items.tsv'


def forms():
    """[(dict id, its base item's, its name)] of every other form."""
    with ITEMS.open(encoding='utf-8') as source:
        rows = list(csv.DictReader((line for line in source if not line.startswith('#')), delimiter='\t'))
    ids = {row['name']: int(row['items']) for row in rows}
    return [(int(row['items']), ids[row['form']], row['name']) for row in rows if row['form']]


def main():
    if sys.argv[1:] != ['ItemCopies']:
        sys.exit(__doc__)
    sys.stdout.write('list\tdict:int\tof:int\tname:String\n' + ''.join(
        f'form\t{dict_id}\t{of}\t{name}\n' for dict_id, of, name in forms()))


if __name__ == '__main__':
    main()
