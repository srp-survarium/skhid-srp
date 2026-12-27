"""build_content.py's keeper_check: a map project's hidden Keeper pool holds every kind Keeper gives."""
import contextlib
import io
import json
import sys
import unittest
from pathlib import Path
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parent))
import build_content as bc  # noqa: E402

TREE = Path(__file__).resolve().parent.parent
LIST = json.loads((bc.edits_dir(TREE) / bc.KEEPER_EDIT).read_text(encoding='utf-8'))
ANOMALY = LIST['append_entry'][0]['value']
PROJECT = 'projects/v021d_level_04/rain_4/client_project'
ce = bc.own_content_edit()


def project(kinds):
    """A client_project whose pool holds the first `kinds` kinds."""
    root = {'client_objects': [dict(ANOMALY, artefacts=ANOMALY['artefacts'][:kinds])]}
    buf = bytearray(ce.REC.size)
    buf[:ce.REC.size] = ce.value_record(buf, 0, '', ce.as_table(root, vectors=True))
    return buf


class World(dict):
    def data(self, path):
        return bytes(self[path])


def check(buf):
    with contextlib.redirect_stdout(io.StringIO()):
        bc.keeper_check([('edit', bc.KEEPER_EDIT)], TREE, SimpleNamespace(of={}), World({PROJECT: buf}))


class KeeperPool(unittest.TestCase):
    def test_a_packed_pool_of_three_kinds_is_refused_until_the_list_completes_it(self):
        buf = project(3)
        with self.assertRaises(bc.Problem):
            check(buf)
        for entry in LIST['set_entry']:
            if entry['file'] == PROJECT:
                ce.set_entry(buf, entry['list'], entry['where'], entry['from'], entry['to'])
        check(buf)


if __name__ == '__main__':
    unittest.main()
