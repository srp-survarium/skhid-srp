"""built.py against small projects: the converter's empty srp_* tables are refused, then taken out.

Run with: python3 -I -m unittest discover -s srp-026g/scripts/range-069 -p test_built.py
"""
import os
import subprocess
import sys
import tempfile
import unittest

import built

c = built.c


def project(root):
    """A binary config of `root` (a dict; {} an empty named table)."""
    buf = bytearray(24)
    buf[:24] = c.value_record(buf, c.append(buf, b'\0'), '', root)
    return buf


# The range's project as the converter made it over the players' base (2026-12-19's local pack).
CONVERTED = {'project_name': 'level_21', 'camera': {'x': 1.0}, 'srp_lamps': {}, 'server_objects': {'a': 1},
             'srp_sound_environments': {}, 'victory_item_spawn_points': {}}


class Built(unittest.TestCase):
    def test_the_converters_empty_tables_are_refused(self):
        found = built.problems(project(CONVERTED))
        self.assertEqual(len(found), 2)
        self.assertTrue(any(line.startswith('srp_lamps: an empty table') and 'panics' in line for line in found))
        self.assertTrue(any(line.startswith('srp_sound_environments: an empty table') for line in found))

    def test_strip_takes_them_out_and_keeps_every_other_key(self):
        buf = project(CONVERTED)
        self.assertEqual(sorted(built.strip(buf)), ['srp_lamps', 'srp_sound_environments'])
        self.assertEqual(built.problems(buf), [])
        keys = {name for name, _, _ in built.root_keys(buf)}
        self.assertEqual(keys, {'project_name', 'camera', 'server_objects', 'victory_item_spawn_points'})
        self.assertEqual(c.value_of(buf, c.find(buf, 'project_name')), 'level_21')
        self.assertEqual(c.walk(buf), c.walk(project({k: v for k, v in CONVERTED.items()
                                                      if not k.startswith('srp_')})))
        self.assertEqual(built.strip(buf), [])

    def test_a_filled_table_is_not_stripped(self):
        buf = project(dict(CONVERTED, srp_lamps={'version': 1, 'lamps': {'a': {'x': 1}}}))
        with self.assertRaises(ValueError):
            built.strip(buf)
        self.assertTrue(any(line.startswith('srp_lamps: a value') for line in built.problems(buf)))

    def test_cli_check_fails_before_strip_and_passes_after(self):
        script = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'built.py')
        with tempfile.TemporaryDirectory() as folder:
            path = os.path.join(folder, 'client_project')
            with open(path, 'wb') as f:
                f.write(project(CONVERTED))
            run = lambda *a: subprocess.run([sys.executable, '-I', script, *a, path], capture_output=True, text=True)
            self.assertEqual(run('check').returncode, 1)
            stripped = run('strip')
            self.assertEqual(stripped.returncode, 0, stripped.stdout + stripped.stderr)
            self.assertIn('took out srp_lamps, srp_sound_environments', stripped.stdout)
            self.assertEqual(run('check').returncode, 0)


if __name__ == '__main__':
    unittest.main()
