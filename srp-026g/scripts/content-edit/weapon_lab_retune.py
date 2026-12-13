#!/usr/bin/env python3
"""weapon_lab_retune.py: a weapon lab session's values as a retune of weapon-stats.tsv.

usage: python3 -I weapon_lab_retune.py <weapon-lab.current.txt | weapon-lab.txt> [--tsv <weapon-stats.tsv>] [--write]

Reads the lab's file (docs/notes/weapon-lab.md, "The file": `[weapon]` sections, `name = value`
lines, `#` comments) and prints every value that differs from the table, one line each:

    wpn_ak_74m  rpm  650 -> 700

`weapon-lab.current.txt` is what the game writes at each change (only what differs from its game
data); a whole `weapon-lab.txt` works too. With --write the table's cells get the new numbers and
nothing else of the file changes, so `git diff` is the proposed retune (the table is an edit
list's source: release/content.tsv applies it as it is, AGENTS.md "Game content").

A value the table's cell leaves empty is the game's own default (the lab's file names it, the
table need not): a number equal to that default changes nothing. Numbers are compared as the
game holds them (32-bit floats).
"""
import struct
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
# The lab's values that are no column of the table's own name: none. Its columns that are no lab
# value (docs/notes/weapon-lab.md, "Not in the lab") are never named by a lab file.
NOT_LAB = {'weapon', 'reload_empty', 'level', 'mm_level', 'rarity', 'mods'}


def f32(text):
    return struct.unpack('<f', struct.pack('<f', float(text)))[0]


def default(column, row):
    """What the game has for a value the weapon's config (the table's cell) does not say
    (docs/notes/weapon-lab.md, "In the game": the exe's defaults and patch 274's)."""
    number = lambda name: f32(row[name]) if row.get(name) else None
    return {
        'reload_start': number('reload'), 'reload_end': number('reload'), 'aim_time': f32('0.2'),
        'hip_spread': 1.0, 'aim_spread': 1.0, 'movement': 0.0, 'recoil_delay': f32('0.05'),
        'kick_time': f32(60.0 / number('rpm')) if number('rpm') else None, 'recoil_limit': f32('63.735'),
        'side_limit': f32('21.48'), 'shake_limit': 1.0,
        'top_growth': 0.0, 'left_growth': 0.0, 'right_growth': 0.0,
        'first_shot': 1.0, 'first_shot_after': f32('0.3'), 'aimed_recoil': 1.0, 'crouch_recoil': 1.0,
    }.get(column)


def read_lab(path):
    """[(weapon, column, text of the number)] in the file's order."""
    values, weapon = [], None
    for at, line in enumerate(path.read_text(encoding='utf-8-sig').splitlines(), 1):
        line = line.split('#', 1)[0].strip()
        if not line:
            continue
        if line.startswith('[') and line.endswith(']'):
            weapon = line[1:-1].strip()
        elif '=' in line and weapon:
            name, number = (part.strip() for part in line.split('=', 1))
            if not number and name in ('top_growth_limit', 'left_growth_limit', 'right_growth_limit'):
                values.append((weapon, name, number))
                continue
            try:
                float(number)
            except ValueError:
                sys.exit(f'{path}:{at}: {number!r} is not a number')
            values.append((weapon, name, number))
        else:
            sys.exit(f'{path}:{at}: not a [weapon] or a name = value line')
    return values


def main():
    args = [a for a in sys.argv[1:] if not a.startswith('--')]
    write = '--write' in sys.argv[1:]
    tsv = HERE / 'weapon-stats.tsv'
    if '--tsv' in sys.argv[1:]:
        tsv = Path(sys.argv[sys.argv.index('--tsv') + 1])
        args.remove(str(tsv))
    if len(args) != 1:
        sys.exit(__doc__)
    lines = tsv.read_text(encoding='utf-8').split('\n')
    table = list(lines)                                   # the game data's: what each value is compared with
    header = lines[0].split('\t')
    rows = {line.split('\t')[0]: at for at, line in enumerate(lines) if at and line}
    changed = 0
    for weapon, column, number in read_lab(Path(args[0])):
        if weapon not in rows:
            sys.exit(f'{weapon}: no row of {tsv.name}')
        if column not in header or column in NOT_LAB or column.endswith('_bonus'):
            sys.exit(f'{weapon}: {column} is no weapon value of {tsv.name}')
        cells = lines[rows[weapon]].split('\t')
        cells += [''] * (len(header) - len(cells))
        row = dict(zip(header, table[rows[weapon]].split('\t')))
        cell = row.get(column, '')
        was = f32(cell) if cell else default(column, row)
        if was == (f32(number) if number else None):
            continue
        changed += 1
        print(f'{weapon}\t{column}\t{cell or ("(" + format(was, "g") + ")" if was is not None else "(none)")} -> {number}')
        cells[header.index(column)] = number
        lines[rows[weapon]] = '\t'.join(cells)
    if write and changed:
        tsv.write_text('\n'.join(lines), encoding='utf-8')
    print(f'{changed} value(s) differ from {tsv.name}' + ('; written' if write and changed else ''), file=sys.stderr)


if __name__ == '__main__':
    main()
