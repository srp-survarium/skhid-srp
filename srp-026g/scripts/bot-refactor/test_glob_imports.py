import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import glob_imports as gi  # noqa: E402


class NamesOf(unittest.TestCase):
    def test_in_this_scope(self):
        self.assertEqual(gi.names_of('cannot find function `plan_for` in this scope'), {'plan_for'})

    def test_unresolved_imports(self):
        self.assertEqual(gi.names_of('unresolved import `super::Orders`'), {'Orders'})
        self.assertEqual(gi.names_of('unresolved imports `super::super::A`, `super::B`'), {'A', 'B'})

    def test_paths(self):
        self.assertEqual(gi.names_of('cannot find function `steer` in module `super`'), {'steer'})
        self.assertEqual(gi.names_of('failed to resolve: could not find `drive_tick` in `super`'), {'drive_tick'})
        self.assertEqual(gi.names_of('cannot find `UnstickKind` in `super`'), {'UnstickKind'})

    def test_attribute_is_not_a_name(self):
        self.assertEqual(gi.names_of('cannot find attribute `serde` in this scope'), set())

    def test_other_errors(self):
        self.assertEqual(gi.names_of('mismatched types'), set())


class LinesFor(unittest.TestCase):
    def test_one_sorted_run_with_the_test_only_lines_gated_in_place(self):
        self.assertEqual(gi.lines_for('drive', {'b', 'a', 'Landed'}, {'c', 'a', 'JUMP_MS'}),
                         ['#[cfg(test)]\n', 'use drive::JUMP_MS;\n', 'use drive::Landed;\n', 'use drive::a;\n',
                          'use drive::b;\n', '#[cfg(test)]\n', 'use drive::c;\n'])

    def test_none(self):
        self.assertEqual(gi.lines_for('drive', set(), set()), [])


if __name__ == '__main__':
    unittest.main()
