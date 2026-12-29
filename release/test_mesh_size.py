"""The content build refuses a model surface too large for the game's stack (mesh_size.py)."""
import contextlib
import io
import struct
import sys
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import content_checks as cc  # noqa: E402
import mesh_size  # noqa: E402
from players_data import Problem  # noqa: E402

PATH = 'models/props/a.model/render/a_0_s/converted_model'


def surface(count, vertex_bytes=12):
    vertices = bytes(vertex_bytes)
    return struct.pack('<II', 3, len(vertices)) + vertices + struct.pack('<III', 4, 4, count * 3)


class Data:
    def __init__(self, made):
        self.made = made

    def bytes(self, path):
        return self.made[path]


class MeshSize(unittest.TestCase):
    def test_the_triangles_are_read_past_the_vertices(self):
        self.assertEqual(mesh_size.triangles(surface(63736, 100)), 63736)

    def test_the_limit_itself_passes_and_one_more_does_not(self):
        self.assertEqual(mesh_size.problems({PATH: surface(mesh_size.MOST_TRIANGLES)}), [])
        said = mesh_size.problems({PATH: surface(mesh_size.MOST_TRIANGLES + 1)})
        self.assertEqual(len(said), 1)
        self.assertIn(PATH, said[0])

    def test_a_file_without_indices_is_refused(self):
        self.assertEqual(len(mesh_size.problems({PATH: b'\x03\x00\x00\x00'})), 1)

    def test_the_build_stops_and_names_the_surface(self):
        out = io.StringIO()
        with contextlib.redirect_stdout(out), self.assertRaises(Problem):
            cc.mesh_check(Data({PATH: surface(63736), 'gameplay/other': b''}))
        self.assertIn(PATH, out.getvalue())

    def test_a_fit_content_passes(self):
        cc.mesh_check(Data({PATH: surface(20000)}))


if __name__ == '__main__':
    unittest.main()
