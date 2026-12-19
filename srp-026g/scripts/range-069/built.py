#!/usr/bin/env python3
"""built.py: the range's built client_project against what the game's patches read at its root.

usage: python3 -I built.py strip PROJECT   take out the converter's empty srp_* tables, then check
       python3 -I built.py check PROJECT   exit status 1 with each problem on a line

The converter (resource-porter build-survarium-069d-map) adds every root key of its template project
(Vostok's level_03/day_4) that the donor lacks, as an empty table of its kind. Over the players' base
(the local form's target db) that template carries our own srp_lamps and srp_sound_environments, so the
range's project gets both empty. The game reads them when the map loads:

- srp_lamps (client-patches lamps.rs `prepare`): when the key is there it must be a lamp table with its
  version, its rows and at least one breaking row, otherwise the patch refuses the map with a panic
  (the game crashes while loading);
- srp_sound_environments (room_acoustics.rs `parse`): it must carry its version and environments,
  otherwise the map's sound zones are left off (a log line).

The range has neither lamps nor sound zones: the pack's project carries no srp_* root key at all (the
edit lists come after it: range-desk-1.json gives the project its srp_range_desk, which only the desk
reads). `strip`
removes the empty ones (a non-empty one is not the converter's and is refused); `check` refuses any.
"""
import importlib.util
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
_spec = importlib.util.spec_from_file_location('content_edit', os.path.join(HERE, '..', 'content-edit', 'content_edit.py'))
c = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(c)

# What each root key's reader in the game does with a table it cannot read.
READERS = {
    'srp_lamps': 'lamps.rs prepare() panics on it: the game crashes while loading the map',
    'srp_sound_environments': "room_acoustics.rs leaves the map's sound zones off",
}


def root_keys(buf):
    """[(name, kind, count)] of the project's root table."""
    return [(c.name_at(buf, c.rec(buf, k)[1]).decode(), c.rec(buf, k)[3], c.rec(buf, k)[4])
            for k in c.children(buf, 0)]


def problems(buf):
    """Each srp_* root key of a range project, with what the game does with it."""
    out = []
    for name, kind, count in root_keys(buf):
        if name.startswith('srp_'):
            what = READERS.get(name, 'a key of our edit lists the range does not need')
            shape = 'an empty table' if kind in (c.T_NAMED, c.T_INDEXED) and count == 0 else 'a value'
            out.append('%s: %s (%s)' % (name, shape, what))
    return out


def strip(buf):
    """The converter's empty srp_* root tables taken out of `buf`; their names. A filled one is refused."""
    gone = []
    for name, kind, count in root_keys(buf):
        if not name.startswith('srp_'):
            continue
        if kind not in (c.T_NAMED, c.T_INDEXED) or count:
            raise ValueError('%s is not an empty table: not the converter\'s copy of its template\'s key' % name)
        assert c.remove_key(buf, name), name
        gone.append(name)
    return gone


def main():
    if len(sys.argv) != 3 or sys.argv[1] not in ('strip', 'check'):
        sys.exit(__doc__.split('\n\n')[1])
    path = sys.argv[2]
    buf = bytearray(open(path, 'rb').read())
    if sys.argv[1] == 'strip':
        try:
            gone = strip(buf)
        except ValueError as error:
            sys.exit('%s: %s' % (path, error))
        if gone:
            with open(path, 'wb') as f:
                f.write(buf)
        print('%s: %s' % (path, 'took out ' + ', '.join(gone) if gone else 'no srp_* table'))
    found = problems(buf)
    for line in found:
        print('%s: %s' % (path, line))
    print('%s: %s' % (path, 'no srp_* root key: as the range needs' if not found else 'REFUSED'))
    sys.exit(1 if found else 0)


if __name__ == '__main__':
    main()
