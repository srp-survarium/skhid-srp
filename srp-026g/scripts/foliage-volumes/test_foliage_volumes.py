"""The parts of foliage_volumes.py that need no game data. Run: tools/checks/bot_foliage.sh"""
import contextlib
import io
import json
import struct
import tempfile
import unittest
from pathlib import Path

import foliage_volumes as fv

BUSH = {'bushes': [{'lib': 'a', 'p': [1.0, 2.0, 3.0], 'h': [1.0, 1.0, 1.0], 'r': [0.0, 0.0, 0.0]}]}
NONE = {'bushes': []}


class Files(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = Path(folder.name)

    def made(self, name, entries, into=None, key='projects'):
        fv.write(self.folder / name, key, entries, into)
        return self.folder / name

    def refused(self, file, key):
        """The one line of a check that finds something missing."""
        with self.assertRaises(SystemExit) as stop, contextlib.redirect_stderr(io.StringIO()) as said:
            fv.check(file, key)
        self.assertEqual(stop.exception.code, fv.MISSING)
        (line,) = said.getvalue().splitlines()
        return line

    def test_into_keeps_the_earlier_files_bytes_and_adds_after_them(self):
        old = self.made('old.json', {'z/day_2': BUSH, 'a/day_2': NONE})
        new = self.made('new.json', {'b/day_5': BUSH, 'a/day_2': NONE}, old)
        self.assertTrue(new.read_bytes().startswith(old.read_bytes()[:-3] + b','))
        self.assertEqual(list(json.loads(new.read_text())['projects']), ['z/day_2', 'a/day_2', 'b/day_5'])

    def test_into_refuses_an_entry_that_changed_and_writes_nothing(self):
        old = self.made('old.json', {'a/day_2': NONE})
        with self.assertRaisesRegex(SystemExit, 'a/day_2'):
            self.made('new.json', {'a/day_2': BUSH}, old)
        self.assertFalse((self.folder / 'new.json').exists())

    def test_into_may_write_over_the_file_it_adds_to(self):
        file = self.made('one.json', {'a/day_2': BUSH})
        self.made('one.json', {'b/day_5': NONE}, file)
        self.assertEqual(json.loads(file.read_text())['projects'], {'a/day_2': BUSH, 'b/day_5': NONE})
        self.assertEqual([f.name for f in self.folder.iterdir()], ['one.json'])

    def test_check_passes_a_whole_file_and_one_that_lists_a_map_as_empty(self):
        whole = {project: BUSH for project in fv.bot_projects()}
        with contextlib.redirect_stdout(io.StringIO()) as said:
            fv.check(self.made('whole.json', whole), 'projects')
            fv.check(self.made('empty.json', whole | {'level_01/day_5': NONE}), 'projects')
        self.assertIn('1 of them as empty: level_01/day_5', said.getvalue())

    def test_check_refuses_a_file_that_leaves_a_project_out(self):
        projects = fv.bot_projects()
        self.assertIn('level_01/day_5', projects)
        self.assertNotIn('level_01/evening_2', projects, 'a variant shares its source')
        short = {project: BUSH for project in projects if project != 'level_01/day_5'}
        file = self.made('short.json', short)
        why = self.refused(file, 'projects')
        self.assertIn('(level_01/day_5): the bots there see through the bushes', why)
        self.assertTrue(why.endswith(f'.py --into {file} <srp-game-data> <game folder> {file} level_01/day_5'), why)

    def test_a_file_that_cannot_be_read_is_not_one_with_projects_missing(self):
        broken = self.folder / 'broken.json'
        broken.write_text('{"version": 1, "projects": {')
        with self.assertRaises(json.JSONDecodeError):
            fv.check(broken, 'projects')

    def test_the_grass_is_checked_by_level(self):
        levels = {project.split('/')[0]: {'cells': [[0, 0, 1.0, 90, 3]]} for project in fv.bot_projects()}
        with contextlib.redirect_stdout(io.StringIO()):
            fv.check(self.made('whole.json', levels, key='levels'), 'levels')
        del levels['level_07']
        file = self.made('short.json', levels, key='levels')
        why = self.refused(file, 'levels')
        self.assertIn('(level_07): the bots there see through the grass', why)
        self.assertTrue(why.endswith(f'.py --grass --into {file} <srp-game-data> <game folder> {file} level_07/day_2'), why)


class Meshes(unittest.TestCase):
    POINTS = [(0.0, 0.0, 0.0), (2.0, 0.0, 0.0), (0.0, 1.0, 0.0)]

    def test_a_collision_mesh_and_a_drawn_one_give_their_triangles(self):
        points = b''.join(struct.pack('<3f', *p) for p in self.POINTS)
        vertices = struct.pack('<II', 0x19, len(points)) + points
        indices = struct.pack('<II3I', 0x1a, 12, 0, 1, 2)
        self.assertEqual(fv.collision_triangles(vertices, indices), [tuple(self.POINTS)])
        body = struct.pack('<I', 3) + b''.join(struct.pack('<3f4x', *p) for p in self.POINTS)
        drawn = struct.pack('<II', 3, len(body)) + body + struct.pack('<III3H', 4, 10, 3, 0, 1, 2)
        self.assertEqual(fv.drawn_triangles(drawn), [tuple(self.POINTS)])

    def test_a_leaf_is_looked_at_in_every_square_it_crosses(self):
        self.assertEqual(sorted(fv.by_square([self.POINTS])), [(0, 0), (1, 0), (2, 0)])


if __name__ == '__main__':
    unittest.main()
