"""Provenance of installed files left behind by retired pack operations."""
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from build_content import earlier_pack_source, sha256


class EarlierPacks(unittest.TestCase):
    def test_modified_surface_needs_its_original_and_matching_replacement(self):
        with tempfile.TemporaryDirectory() as folder:
            mesh, decal = (Path(folder) / name for name in ('mesh', 'decal'))
            mesh.write_bytes(b'mesh')
            decal.write_bytes(b'decal')
            add = ('models@13', mesh, None)
            replace = ('decals@2', decal, sha256(b'mesh'))
            self.assertEqual(earlier_pack_source([[add], [replace]], b'mesh'), 'models@13')
            self.assertEqual(earlier_pack_source([[add], [replace]], b'decal'), 'models@13 + decals@2')
            for groups in ([[replace]], [[replace], [add]], [[add, replace]]):
                self.assertIsNone(earlier_pack_source(groups, b'decal'))
            self.assertIsNone(earlier_pack_source([[add], [replace]], b'untracked'))
            mesh.write_bytes(b'different source')
            self.assertIsNone(earlier_pack_source([[add], [replace]], b'decal'))


if __name__ == '__main__':
    unittest.main()
