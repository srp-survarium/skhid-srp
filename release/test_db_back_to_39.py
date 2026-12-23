"""db-back-to-39.py on a small srp.db with step 40: what it changes, what it keeps, and when it does nothing. The step's own
tables, made by a server, are the session crate's test."""
import importlib.util
import os
from pathlib import Path
import sqlite3
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("back", Path(__file__).with_name("db-back-to-39.py"))
back = importlib.util.module_from_spec(spec)
spec.loader.exec_module(back)

TABLES = """
CREATE TABLE g26_meta (key TEXT PRIMARY KEY, value INTEGER NOT NULL);
INSERT INTO g26_meta VALUES ('schema', 40);
CREATE TABLE g26_accounts (account_id INTEGER PRIMARY KEY, name TEXT NOT NULL);
INSERT INTO g26_accounts VALUES (1, 'one'), (2, 'two'), (3, 'three');
CREATE TABLE g26_room_settings (
    account_id INTEGER PRIMARY KEY REFERENCES g26_accounts(account_id) ON DELETE CASCADE, size INTEGER NOT NULL);
ALTER TABLE g26_room_settings ADD COLUMN pin INTEGER;
ALTER TABLE g26_room_settings ADD COLUMN bots_size INTEGER;
ALTER TABLE g26_room_settings ADD COLUMN bots_version INTEGER;
INSERT INTO g26_room_settings VALUES (1, 6, 42, 8, 9), (2, 10, NULL, NULL, NULL);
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

    def test_the_step_goes_and_everything_else_stays(self):
        self.server.close()
        copy, found = back.step_back(self.path)
        self.assertEqual(found, (3, 2))
        self.assertEqual(self.step(self.path), 39)
        self.assertEqual(self.read(self.path, "SELECT * FROM g26_room_settings"), [(1, 6, 42), (2, 10, None)])
        self.assertEqual(len(self.read(self.path, "SELECT * FROM g26_accounts")), 3)
        # As it was, in a file for its owner alone; a second go does nothing.
        self.assertEqual(self.step(copy), 40)
        self.assertEqual(self.read(copy, "SELECT * FROM g26_room_settings")[0], (1, 6, 42, 8, 9))
        if os.name == "posix":
            self.assertEqual(os.stat(copy).st_mode & 0o777, 0o600)
        with self.assertRaisesRegex(back.Refused, "is there already"):
            back.step_back(self.path)
        os.remove(copy)
        with self.assertRaisesRegex(back.Refused, "at step 39, not 40"):
            back.step_back(self.path)
        self.assertFalse(os.path.exists(copy))

    def test_a_step_that_fails_half_way_leaves_the_file_as_it_was_and_no_copy(self):
        self.server.close()
        with patch.object(back, "STEP_BACK", back.STEP_BACK + "ALTER TABLE g26_room_settings DROP COLUMN none_such;\n"):
            with self.assertRaisesRegex(sqlite3.OperationalError, "none_such"):
                back.step_back(self.path)
        self.assertEqual(self.step(self.path), 40)
        self.assertEqual(self.read(self.path, "SELECT * FROM g26_room_settings")[0], (1, 6, 42, 8, 9))
        self.assertFalse(os.path.exists(self.path + ".at-step-40"))
        back.step_back(self.path)
        self.assertEqual(self.step(self.path), 39)

    def test_a_server_that_runs_is_left_alone(self):
        self.server.execute("SELECT count(*) FROM g26_accounts").fetchone()
        with self.assertRaisesRegex(back.Refused, "stop srp26 first"):
            back.step_back(self.path)
        self.assertEqual(self.step(self.path), 40)
        self.assertFalse(os.path.exists(self.path + ".at-step-40"))

    def test_a_later_step_is_not_touched(self):
        self.server.execute("UPDATE g26_meta SET value = 41")
        self.server.commit()
        self.server.close()
        with self.assertRaisesRegex(back.Refused, "at step 41, not 40"):
            back.step_back(self.path)
        self.assertEqual(self.step(self.path), 41)
        self.assertFalse(os.path.exists(self.path + ".at-step-40"))


if __name__ == "__main__":
    unittest.main()
