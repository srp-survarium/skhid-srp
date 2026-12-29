"""The content build refuses a clip list of the exe's that names a clip without its files (clip_files.py)."""
import contextlib
import io
import struct
import sys
import unittest
from pathlib import Path
from types import SimpleNamespace

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import content_checks as cc  # noqa: E402
import clip_files  # noqa: E402
from players_data import Problem  # noqa: E402

SOURCE = '''
pub const CLIP_LISTS: [[&CStr; 2]; 1] = [
    [
        c"gameplay/srp/a.user_animations",
        c"gameplay/srp/b.user_animations",
    ],
];
'''
A, B = 'gameplay/srp/a.user_animations', 'gameplay/srp/b.user_animations'


def listing(*clips):
    return b''.join(b'\x07resources/' + clip.encode() + b'\x00' for clip in clips)


def files(*clips):
    return {clip + kind for clip in clips for kind in clip_files.CLIP_FILES}


class Sources(unittest.TestCase):
    def test_the_lists_are_the_constants(self):
        self.assertEqual(clip_files.exe_lists(SOURCE), [A, B])

    def test_a_source_without_the_constant_is_an_error(self):
        with self.assertRaises(ValueError):
            clip_files.exe_lists('pub const OTHER: u8 = 0;')

    def test_the_trees_own_crate_is_read(self):
        lists = clip_files.exe_lists((HERE.parent / clip_files.LISTS_SOURCE).read_text(encoding='utf-8'))
        self.assertIn('gameplay/srp/motions.user_animations', lists)
        self.assertEqual(len(lists), len(set(lists)))


class Twins(unittest.TestCase):
    """The curves stand in for a clip's bytes: (frames, marks), which `parse` gives as the real reader does."""

    @staticmethod
    def parse(clip):
        frames, marks = clip
        channels = [{'name': name, 'type': 0, 'knots': [at], 'domains': [1]} for name, at in marks]
        return None, None, struct.pack('<Iff', 1, frames, 0), channels, None

    def of(self, plain, twin):
        data = {'a/fire.b-spline': plain, 'a/fire_bulky.b-spline': twin}
        return clip_files.twin_problems({'a/fire', 'a/fire_bulky'}, data, self.parse)

    def test_a_twin_like_its_plain_clip_passes(self):
        self.assertEqual(self.of((90, [('step', 3)]), (90, [('step', 3)])), [])

    def test_a_twin_of_another_length_is_refused(self):
        self.assertIn('ends at frame 80', self.of((90, []), (80, []))[0])

    def test_a_twin_with_other_marks_is_refused(self):
        self.assertIn('other marks', self.of((90, [('step', 3)]), (90, [('step', 4)]))[0])

    def test_a_twin_without_its_plain_clip_is_refused(self):
        data = {'a/fire_bulky.b-spline': (90, [])}
        self.assertIn('is not there', clip_files.twin_problems({'a/fire_bulky'}, data, self.parse)[0])


class Problems(unittest.TestCase):
    data = {A: listing('animations/x/one', 'animations/x/two'), B: listing('animations/x/two')}

    def test_every_clip_with_its_files(self):
        have = {A, B} | files('animations/x/one', 'animations/x/two')
        self.assertEqual(clip_files.problems([A, B], self.data, have), [])

    def test_the_missing_clip_and_who_names_it(self):
        have = {A, B} | files('animations/x/one')
        self.assertEqual(clip_files.problems([A, B], self.data, have), [
            f'animations/x/two: no .b-spline or .bones_names in any pack or base row (named by {A} and 1 more)'])

    def test_one_file_of_a_clip_is_not_enough(self):
        have = {A, 'animations/x/one.b-spline'} | files('animations/x/two')
        self.assertEqual(clip_files.problems([A], self.data, have), [
            f'animations/x/one: no .bones_names in any pack or base row (named by {A})'])

    def test_a_missing_list(self):
        have = {A} | files('animations/x/one', 'animations/x/two')
        self.assertEqual(clip_files.problems([A, B], self.data, have),
                         [f'{B}: the exe asks for this list, and no row gives it'])

    def test_a_list_that_names_nothing(self):
        self.assertEqual(len(clip_files.problems([A], {A: b''}, {A})), 1)


class Build(unittest.TestCase):
    """content_checks.clip_check over the tree's own lists."""

    def check(self, clips):
        tree = HERE.parent
        lists = clip_files.exe_lists((tree / clip_files.LISTS_SOURCE).read_text(encoding='utf-8'))
        made = {path: listing('animations/x/one') for path in lists}
        live = dict.fromkeys(clips, 0)
        class Data:
            def __contains__(self, p):
                return p in made or p in live

            def __iter__(self):
                return iter(set(made) | set(live))

            def read(self, paths):
                return {p: made[p] for p in paths if p in made}

        data = Data()
        with contextlib.redirect_stdout(io.StringIO()) as said:
            try:
                cc.clip_check(data, tree, [])
            except Problem:
                return False, said.getvalue()
        return True, said.getvalue()

    def test_clips_of_the_base_serve_lists_of_the_rows(self):
        self.assertTrue(self.check(files('animations/x/one'))[0])

    def test_a_missing_clip_stops_the_build_and_is_named(self):
        passed, said = self.check([])
        self.assertFalse(passed)
        self.assertIn('CLIPS: animations/x/one: no .b-spline or .bones_names', said)


if __name__ == '__main__':
    unittest.main()
