"""The checks of the files a release makes (content_checks.py)."""
import contextlib
import io
import json
from pathlib import Path
import struct
import sys
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / 'srp-026g/scripts/content-edit')]
import content_checks as checks
from players_data import Problem, content_edit, edits_dir
from test_content_edit import cells_of, table, weapon

ce = content_edit()
KEEPER, MORE = (json.loads((edits_dir(HERE.parent) / f'artefact-keeper-{n}.json').read_text(encoding='utf-8')) for n in (1, 2))
PROJECT = 'projects/v021d_level_04/rain_4/client_project'
GUN = 'gameplay/items/weapons/wpn_{}.options'


class Files(dict):
    """players_data.Data over players' files (the dict's) and `made` ones."""

    def __init__(self, live=(), made=()):
        super().__init__(dict(live) | dict(made))
        self.live, self.made = dict(live), dict(made)

    def bytes(self, path):
        return bytes(self.made[path])

    def size(self, path):
        return len(self[path])

    def players(self, paths):
        return {path: bytes(self.live[path]) for path in paths}

    def read(self, paths):
        return {path: bytes(self[path]) for path in paths}


def quiet(check, *args):
    with contextlib.redirect_stdout(io.StringIO()) as said:
        check(*args)
    return said.getvalue()


def layer(points):
    """A .veg layer of these (x, z) positions: chunk 0x58 (positions) and 0x59 (normals)."""
    positions = b''.join(struct.pack('<3f', x, 0.0, z) for x, z in points)
    return struct.pack('<II', 0x59, 12) + bytes(12) + struct.pack('<II', 0x58, len(positions)) + positions


class KeeperPool(unittest.TestCase):
    def test_a_map_of_three_kinds_is_refused_until_the_list_completes_it(self):
        anomaly = KEEPER['append_entry'][0]['value']
        buf = bytearray(ce.REC.size)
        root = {'client_objects': [dict(anomaly, artefacts=anomaly['artefacts'][:3])]}
        buf[:ce.REC.size] = ce.value_record(buf, 0, '', ce.as_table(root, vectors=True))
        with self.assertRaisesRegex(Problem, 'without the whole Keeper pool'):
            quiet(checks.keeper, Files(made={PROJECT: buf}), HERE.parent, [])
        entry = next(entry for entry in MORE['set_entry'] if entry['file'] == PROJECT)
        ce.set_entry(buf, entry['list'], entry['where'], entry['from'], entry['to'])
        quiet(checks.keeper, Files(made={PROJECT: buf}), HERE.parent, [])


class Memory(unittest.TestCase):
    def test_cells_are_a_layers_16_metre_squares(self):
        # 0 and 15.9 share a square, 16 starts the next, -0.1 is the square before 0.
        self.assertEqual(checks.grass_cells('a.veg', layer([(0, 0), (15.9, 15.9), (16, 0), (-0.1, 0), (0, -0.1)])), (5, 4))
        with self.assertRaises(Problem):
            checks.grass_cells('a.veg', struct.pack('<II', 0x59, 0))

    def test_fire_stations_measured_block(self):
        # Stalker Maps 2@5's 14 layers, as the engine's profile has them (77,006,472 there: 8-byte rounding).
        self.assertEqual(checks.grass_world_bytes([(120_000, 3_690)] + [(0, 0)] * 2),
                         3_690 * 0x40C0 + 120_000 * 0x84 + 0x24 + 0x20C)
        self.assertEqual(checks.grass_world_bytes([(0, 0)]), 0)

    def test_a_file_over_its_bound_is_named_but_for_a_known_one_that_does_not_grow(self):
        known = {'big': (100, 'why')}
        self.assertEqual(checks.memory_problems({'a': (10, 10), 'big': (100, 10)}, known), [])
        self.assertEqual(len(checks.memory_problems({'a': (11, 10)}, known)), 1)
        self.assertIn('the 100 MEMORY_KNOWN allows', checks.memory_problems({'big': (101, 10)}, known)[0])

    def test_only_a_changed_maps_grass_is_counted_with_all_its_layers(self):
        many = layer([(0, 0)] * 70_000)
        live = {f'projects/{name}/vegetation/{n}.veg': many for name in ('a', 'b') for n in (1, 2)}
        quiet(checks.memory, Files(live), None, [])
        with self.assertRaisesRegex(Problem, 'over the memory a map may take'):
            quiet(checks.memory, Files(live, {'projects/a/vegetation/1.veg': many}), None, [])


class Tables(unittest.TestCase):
    def tree(self, **rows):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        tree = Path(folder.name)
        edits_dir(tree).mkdir(parents=True)
        (edits_dir(tree) / 'weapon-stats.tsv').write_text(table({f'wpn_{name}': cells_of(damage) for name, damage in rows.items()}))
        changes = tree / checks.SIMULATION_CHANGES
        changes.parent.mkdir(parents=True)
        changes.write_text('next\tdamage\n')
        return tree

    def test_a_made_config_is_its_row_and_players_others_are_not_looked_at(self):
        tree = self.tree(a='0.5', b='0.4')
        live = {GUN.format('a'): weapon(0.3, '30'), GUN.format('b'): weapon(0.9, '90')}
        said = quiet(checks.stats, Files(live, {GUN.format('a'): weapon(0.5, '50')}), tree, [])
        self.assertIn('wpn_a.options parameters/bullet_damage', said)
        for damage, card in ((0.6, '60'), (0.5, '60')):                 # not the row's damage, not its own card
            with self.assertRaisesRegex(Problem, 'not their table or card'):
                quiet(checks.stats, Files(live, {GUN.format('a'): weapon(damage, card)}), tree, [])

    def test_a_new_gun_needs_a_row_and_players_gun_without_one_is_left(self):
        tree, gun = self.tree(a='0.5'), {GUN.format('c'): weapon(0.5, '50')}
        with self.assertRaisesRegex(Problem, 'not their table or card'):
            quiet(checks.stats, Files(made=gun), tree, [])
        quiet(checks.stats, Files(gun, gun), tree, [])

    def test_a_value_a_match_computes_with_needs_the_next_row(self):
        tree = self.tree(a='0.5')
        (tree / checks.SIMULATION_CHANGES).write_text('115\tolder\n')
        with self.assertRaisesRegex(Problem, 'has no `next` row'):
            quiet(checks.stats, Files({GUN.format('a'): weapon(0.3, '30')}, {GUN.format('a'): weapon(0.5, '50')}), tree, [])


if __name__ == '__main__':
    unittest.main()
