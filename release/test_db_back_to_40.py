"""db-back-to-40.py on a small srp.db with step 41: what it changes, what it keeps, and when it does nothing. The step's own
table, made by a server, is the session crate's test."""
import importlib.util
import os
from pathlib import Path
import sqlite3
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("back", Path(__file__).with_name("db-back-to-40.py"))
back = importlib.util.module_from_spec(spec)
spec.loader.exec_module(back)

TABLES = """
CREATE TABLE g26_meta (key TEXT PRIMARY KEY, value INTEGER NOT NULL);
INSERT INTO g26_meta VALUES ('schema', 41);
CREATE TABLE g26_matches (
    id INTEGER PRIMARY KEY, kind TEXT NOT NULL CHECK (kind IN ('public', 'private', 'vs_bots', 'mission')));
CREATE TABLE g26_match_players (
    match_id INTEGER NOT NULL REFERENCES g26_matches(id) ON DELETE CASCADE, account_id INTEGER NOT NULL);
INSERT INTO g26_matches VALUES (1, 'public'), (2, 'mission'), (3, 'vs_bots');
INSERT INTO g26_match_players VALUES (1, 10), (2, 10), (2, 11), (3, 12);
CREATE TABLE accounts (id INTEGER PRIMARY KEY, name TEXT NOT NULL);
CREATE UNIQUE INDEX accounts_unique_nickname ON accounts(name COLLATE skhid_nickname);
INSERT INTO accounts VALUES (1, 'one'), (2, 'two'), (3, 'three');
"""


class StepBackTests(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.path = os.path.join(folder.name, "srp.db")
        self.server = sqlite3.connect(self.path)
        self.server.execute("PRAGMA journal_mode = WAL")
        # The nickname index has an order of srp's own, which no other program knows: here the names read backwards.
        self.server.create_collation("skhid_nickname", lambda a, b: (a[::-1] > b[::-1]) - (a[::-1] < b[::-1]))
        self.server.executescript(TABLES)
        self.addCleanup(self.server.close)

    def read(self, path, query):
        connection = sqlite3.connect(path)
        try:
            return connection.execute(query).fetchall()
        finally:
            connection.close()

    def step(self, path):
        return self.read(path, "SELECT value FROM g26_meta WHERE key = 'schema'")[0][0]

    def kinds(self, path):
        return [kind for (kind,) in self.read(path, "SELECT kind FROM g26_matches ORDER BY id")]

    def test_the_step_goes_and_every_match_and_line_stays(self):
        self.server.close()
        copy, found = back.step_back(self.path)
        self.assertEqual(found, (3, 4))
        self.assertEqual(self.step(self.path), 40)
        self.assertEqual(self.kinds(self.path), ["public", "private", "vs_bots"])
        self.assertEqual(len(self.read(self.path, "SELECT * FROM g26_match_players")), 4)
        # The check is the older one again.
        connection = sqlite3.connect(self.path)
        with self.assertRaisesRegex(sqlite3.IntegrityError, "CHECK"):
            connection.execute("INSERT INTO g26_matches VALUES (4, 'mission')")
        connection.close()
        # As it was, in a file for its owner alone; a second go does nothing.
        self.assertEqual(self.step(copy), 41)
        self.assertEqual(self.kinds(copy), ["public", "mission", "vs_bots"])
        if os.name == "posix":
            self.assertEqual(os.stat(copy).st_mode & 0o777, 0o600)
        with self.assertRaisesRegex(back.Refused, "is there already"):
            back.step_back(self.path)
        os.remove(copy)
        with self.assertRaisesRegex(back.Refused, "at step 40, not 41"):
            back.step_back(self.path)
        self.assertFalse(os.path.exists(copy))

    def test_a_step_that_fails_half_way_leaves_the_file_as_it_was_and_no_copy(self):
        self.server.close()
        with patch.object(back, "STEP_BACK", back.STEP_BACK + "UPDATE g26_matches SET none_such = 1;\n"):
            with self.assertRaisesRegex(sqlite3.OperationalError, "none_such"):
                back.step_back(self.path)
        self.assertEqual(self.step(self.path), 41)
        self.assertEqual(self.kinds(self.path), ["public", "mission", "vs_bots"])
        self.assertFalse(os.path.exists(self.path + ".at-step-41"))
        back.step_back(self.path)
        self.assertEqual(self.step(self.path), 40)

    def test_a_server_that_runs_is_left_alone(self):
        self.server.execute("SELECT count(*) FROM g26_matches").fetchone()
        with self.assertRaisesRegex(back.Refused, "stop srp26 first"):
            back.step_back(self.path)
        self.assertEqual(self.step(self.path), 41)
        self.assertFalse(os.path.exists(self.path + ".at-step-41"))

    def test_a_later_step_is_not_touched(self):
        self.server.execute("UPDATE g26_meta SET value = 42")
        self.server.commit()
        self.server.close()
        with self.assertRaisesRegex(back.Refused, "at step 42, not 41"):
            back.step_back(self.path)
        self.assertEqual(self.step(self.path), 42)
        self.assertFalse(os.path.exists(self.path + ".at-step-41"))


if __name__ == "__main__":
    unittest.main()
