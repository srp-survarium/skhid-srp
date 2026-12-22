"""The parts of foliage_volumes.py and leaf_cells.py that need no game data. Run: tools/checks/bot_foliage.sh"""
import contextlib
import io
import json
import struct
import tempfile
import unittest
from pathlib import Path

import foliage_volumes as fv
import leaf_cells as lc
import numpy as np

NONE = lc.packed([])
BUSH = lc.packed([(lc.key(np.array([[2, 4, 6]])), np.array([1.0]))])


class Files(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = Path(folder.name)

    def leaves(self, name, projects, into=None):
        fv.write_leaves(self.folder / name, projects, into)
        return self.folder / name

    def grass(self, name, levels, into=None):
        fv.write_grass(self.folder / name, levels, into)
        return self.folder / name

    def refused(self, file, grass):
        """The one line of a check that finds something missing."""
        with self.assertRaises(SystemExit) as stop, contextlib.redirect_stderr(io.StringIO()) as said:
            fv.check(file, grass)
        self.assertEqual(stop.exception.code, fv.MISSING)
        (line,) = said.getvalue().splitlines()
        return line

    def test_projects_whose_plants_stand_alike_share_a_map(self):
        file = self.leaves('one.bin', {'a/day_2': BUSH, 'a/day_4': bytes(BUSH), 'b/day_2': NONE})
        self.assertEqual(fv.read_leaves(file.read_bytes()), {'a/day_2': BUSH, 'a/day_4': BUSH, 'b/day_2': NONE})
        self.assertEqual(struct.unpack_from('<III', file.read_bytes(), 8), (fv.VERSION, 3, 2))

    def test_into_keeps_the_earlier_projects_and_adds_after_them(self):
        old = self.leaves('old.bin', {'z/day_2': BUSH, 'a/day_2': NONE})
        new = self.leaves('new.bin', {'b/day_5': BUSH, 'a/day_2': NONE}, old)
        self.assertEqual(list(fv.read_leaves(new.read_bytes()).items()), [('z/day_2', BUSH), ('a/day_2', NONE), ('b/day_5', BUSH)])
        old = self.grass('old.json', {'z': {'cells': [[0, 0, 1.0, 90, 3]]}, 'a': {'cells': []}})
        new = self.grass('new.json', {'b': {'cells': []}, 'a': {'cells': []}}, old)
        self.assertTrue(new.read_bytes().startswith(old.read_bytes()[:-3] + b','))
        self.assertEqual(list(json.loads(new.read_text())['levels']), ['z', 'a', 'b'])

    def test_into_refuses_an_entry_that_changed_and_writes_nothing(self):
        for make, before, after in ((self.leaves, NONE, BUSH), (self.grass, {'cells': []}, {'cells': [[0, 0, 1.0, 90, 3]]})):
            old = make('old', {'a/day_2': before})
            with self.assertRaisesRegex(SystemExit, 'a/day_2'):
                make('new', {'a/day_2': after}, old)
            self.assertFalse((self.folder / 'new').exists())

    def test_into_may_write_over_the_file_it_adds_to(self):
        file = self.leaves('one.bin', {'a/day_2': BUSH})
        self.leaves('one.bin', {'b/day_5': NONE}, file)
        self.assertEqual(fv.read_leaves(file.read_bytes()), {'a/day_2': BUSH, 'b/day_5': NONE})
        self.assertEqual([f.name for f in self.folder.iterdir()], ['one.bin'])

    def test_check_passes_a_whole_file_and_one_that_lists_a_map_as_empty(self):
        whole = {project: BUSH for project in fv.bot_projects()}
        with contextlib.redirect_stdout(io.StringIO()) as said:
            fv.check(self.leaves('whole.bin', whole), False)
            fv.check(self.leaves('empty.bin', whole | {'level_01/day_5': NONE}), False)
        self.assertIn('1 of them as empty: level_01/day_5', said.getvalue())

    def test_check_refuses_a_file_that_leaves_a_project_out(self):
        projects = fv.bot_projects()
        self.assertIn('level_01/day_5', projects)
        self.assertNotIn('level_01/evening_2', projects, 'a variant shares its source')
        short = {project: BUSH for project in projects if project != 'level_01/day_5'}
        file = self.leaves('short.bin', short)
        why = self.refused(file, False)
        self.assertIn('(level_01/day_5): these maps are not offered against bots', why)
        self.assertTrue(why.endswith(f'.py --into {file} <srp-game-data> <game folder> {file} level_01/day_5'), why)

    def test_check_with_the_games_data_names_the_projects_whose_plants_changed(self):
        whole = {project: BUSH for project in fv.bot_projects()}
        file = self.leaves('whole.bin', whole)
        self.addCleanup(setattr, fv, 'made_leaves', fv.made_leaves)
        fv.made_leaves = lambda tool, db, projects: {project: whole[project] for project in projects}
        with contextlib.redirect_stdout(io.StringIO()) as said:
            fv.check(file, False, ['tool', 'game'])
        self.assertIn(f'all {len(whole)} are as game has them', said.getvalue())
        whole['level_01/day_5'] = NONE
        with contextlib.redirect_stdout(io.StringIO()), self.assertRaises(SystemExit) as stop:
            fv.check(file, False, ['tool', 'game'])
        self.assertIn(f'1 of {len(whole)} are not as game has them, make them again: level_01/day_5', stop.exception.code)

    def test_a_file_that_cannot_be_read_is_not_one_with_projects_missing(self):
        whole = self.leaves('whole.bin', {'a/day_2': BUSH}).read_bytes()
        for data in (b'{"version": 1, "projects": {', whole[:8] + struct.pack('<I', 2) + whole[12:], whole + b'x', whole[:-1]):
            broken = self.folder / 'broken.bin'
            broken.write_bytes(data)
            with self.assertRaises((SystemExit, fv.zlib.error)) as stop:
                fv.check(broken, False)
            self.assertNotEqual(getattr(stop.exception, 'code', None), fv.MISSING)

    def test_the_grass_is_checked_by_level(self):
        levels = {project.split('/')[0]: {'cells': [[0, 0, 1.0, 90, 3]]} for project in fv.bot_projects()}
        with contextlib.redirect_stdout(io.StringIO()):
            fv.check(self.grass('whole.json', levels), True)
        del levels['level_07']
        file = self.grass('short.json', levels)
        why = self.refused(file, True)
        self.assertIn('(level_07): the bots there see through the grass', why)
        self.assertTrue(why.endswith(f'.py --grass --into {file} <srp-game-data> <game folder> {file} level_07/day_2'), why)


def mesh(corners, places, triangles):
    """A `converted_model`: 28 bytes a corner, its place at 0 and its place on the picture at 24."""
    body = struct.pack('<I', len(corners)) + b''.join(struct.pack('<3f12x2e', *c, *p) for c, p in zip(corners, places))
    order = [k for t in triangles for k in t]
    return struct.pack('<II', 3, len(body)) + body + struct.pack(f'<III{len(order)}H', 4, 4 + 2 * len(order), len(order), *order)


def picture(rows):
    """A DXT5 `.dds` of one level, 4 x 4: each texel whole (1) or see-through (0)."""
    bits = sum((0 if whole else 1) << (3 * k) for k, whole in enumerate(t for row in rows for t in row))
    head = bytearray(128)
    struct.pack_into('<II', head, 12, 4, 4)
    struct.pack_into('<I', head, 28, 1)
    head[84:88] = b'DXT5'
    return lc.Picture(bytes(head) + bytes([255, 0]) + bits.to_bytes(6, 'little') + bytes(8))


class Leaves(unittest.TestCase):
    # A card 1 m square in the plane x = 0.1, from the ground up, the whole picture on it.
    CORNERS = [(0.1, 0.0, 0.0), (0.1, 1.0, 0.0), (0.1, 1.0, 1.0), (0.1, 0.0, 1.0)]
    CARD = mesh(CORNERS, [(0, 0), (0, 1), (1, 1), (1, 0)], [(0, 1, 2), (0, 2, 3)])
    UPRIGHT = fv.rotation((0.0, 0.0, 0.0))

    def cells(self, surface, angles=(0.0, 0.0, 0.0), scale=(1.0, 1.0, 1.0), at=(0.0, 0.0, 0.0)):
        keys, dens = lc.cells([surface], fv.rotation(angles), scale, at)
        return {((k >> 26) - 4096, ((k >> 13) & 8191) - 4096, (k & 8191) - 4096): d for k, d in zip(keys.tolist(), dens)}

    def test_the_server_reads_these_bytes(self):
        """The same numbers stand in `bots/leaves.rs` (`FROM_THE_SCRIPT`): a cell in the brick before 0, two in the one after it."""
        keys = lc.key(np.array([[-1, 7, -1], [0, 0, 0], [1, 0, 0]]))
        dens = np.array([9.0, (89.5 / 255) ** 2 * lc.DENSEST, (44.5 / 255) ** 2 * lc.DENSEST])
        rust = (Path(fv.__file__).resolve().parents[2] / 'servers/match-server/src/v026g/bots/leaves.rs').read_text(encoding='utf-8')
        there = rust.split('FROM_THE_SCRIPT: &str = "', 1)[1].split('"', 1)[0]
        self.assertEqual(lc.packed([(keys, dens)]).hex(), ''.join(there.replace('\\', '').split()))

    def test_a_whole_card_has_half_its_area_by_volume(self):
        cells = self.cells(lc.Surface(self.CARD))
        self.assertEqual(sorted(cells), [(0, 0, 0), (0, 0, 1), (0, 1, 0), (0, 1, 1)])
        # A quarter of a square metre in an eighth of a cubic one, halved.
        for density in cells.values():
            self.assertAlmostEqual(density, 1.0, delta=0.15)

    def test_a_plant_is_scaled_turned_and_placed_as_the_game_does(self):
        # Twice as wide along z, a quarter turn about y (z to x), 10 m along x: from x 10 to 12, or 8 to 10.
        cells = self.cells(lc.Surface(self.CARD), (0.0, np.pi / 2, 0.0), (1.0, 1.0, 2.0), (10.0, 0.0, 0.0))
        rows = np.array(self.UPRIGHT) * 0 + np.array(fv.rotation((0.0, np.pi / 2, 0.0)))
        end = (np.array(self.CORNERS[2]) * (1.0, 1.0, 2.0)) @ rows + (10.0, 0.0, 0.0)
        across = sorted({x for x, _, _ in cells})
        self.assertEqual(len(across), 4)
        self.assertEqual(across, list(range(20, 24)) if end[0] > 10 else list(range(16, 20)))
        self.assertEqual(len({z for _, _, z in cells}), 1)

    def test_what_the_picture_leaves_see_through_is_no_leaf(self):
        # The lower half of the card (v under a half) is see-through.
        half = lc.Surface(self.CARD, picture([[0] * 4, [0] * 4, [1] * 4, [1] * 4]), 0.5)
        cells = self.cells(half)
        self.assertAlmostEqual(sum(d for (_, y, _), d in cells.items() if y == 1), 2.0, delta=0.2)
        self.assertLess(sum(d for (_, y, _), d in cells.items() if y == 0), 0.2)

    def test_the_same_plant_gives_the_same_cells(self):
        surface = lc.Surface(self.CARD, picture([[1, 0, 1, 0]] * 4), 0.5)
        self.assertEqual(self.cells(surface), self.cells(surface))

    def test_a_hedge_in_its_collision_mesh_is_a_wall_and_a_stem_is_not(self):
        def box(low, high):
            points = [(x, y, z) for x in (low[0], high[0]) for y in (low[1], high[1]) for z in (low[2], high[2])]
            return struct.pack('<II', 0x19, 12 * len(points)) + b''.join(struct.pack('<3f', *p) for p in points)
        card = [lc.Surface(self.CARD)]
        self.assertTrue(lc.walled(card, box((0, 0, 0), (0.2, 1, 1))))
        self.assertFalse(lc.walled(card, box((0, 0, 0.4), (0.2, 1, 0.6))))

    def test_a_share_of_the_leaves_is_that_share_of_every_cell(self):
        whole = self.cells(lc.Surface(self.CARD))
        keys, dens = lc.cells([lc.Surface(self.CARD)], fv.rotation((0.0, 0.0, 0.0)), (1.0, 1.0, 1.0), (0.0, 0.0, 0.0), 0.25)
        self.assertEqual(len(keys), len(whole))
        self.assertAlmostEqual(float(dens.sum()), sum(whole.values()) / 4)

    def test_a_leaf_ends_where_its_material_says(self):
        def material(base, picture, test):
            return {'material': {'instance': {'base_material': base}, 'g_stage': {'effect': {
                'texture_diffuse': {'value': picture}, 'use_alpha_test': {'value': test}, 'alpha_ref': {'value': 0.25}}}}}
        parse, fv.bincfg.parse = fv.bincfg.parse, lambda data: data
        self.addCleanup(setattr, fv.bincfg, 'parse', parse)
        self.assertEqual(fv.leaf_material(material('flora', 'a/leaves', True)), ('a/leaves', 0.25))
        self.assertEqual(fv.leaf_material(material('complex', 'flora/moss', True)), ('flora/moss', 0.25))
        self.assertIsNone(fv.leaf_material(material('flora', 'a/bark', False)))
        self.assertIsNone(fv.leaf_material(material('default', 'a/fence', True)))
        self.assertIsNone(fv.leaf_material({'material': {'instance': {'base_material': 'flora'}}}))


if __name__ == '__main__':
    unittest.main()
