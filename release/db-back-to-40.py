#!/usr/bin/env python3
"""Take step 41 of the 0.26g accounts back in srp.db, so that a server of before missions in the history opens it again.

  python3 db-back-to-40.py <srp.db>

For a rollback that keeps today's srp.db (release/rollback --keep-db, or one by hand): such a server refuses the
tables of a newer one and does not start. On the host: stop srp26, run this, then the rollback. A rollback that puts
back the srp.db of before the release needs none of it.

Step 41 (crates/session/src/v026g/persist/history.rs, MISSION_MIGRATION) lets a match of the history be a mission's.
All that is lost is that a match was one: it is kept as a room's with a PIN, which the site serves no more than a
mission. A server with the step keeps new missions as such again from its next start.

It does nothing, and says why, unless the tables are at step 41 exactly, and while another program has the file open.
It first keeps a copy, <srp.db>.at-step-41, and never writes over an earlier one. Python 3, stdlib only.
"""
import os
import sqlite3
import sys

# The session crate's test runs these very lines on a database a server made
# (persist.rs, the_step_of_a_mission_in_the_history_can_be_taken_back). One statement a line.
STEP_BACK = """
UPDATE g26_matches SET kind = 'private' WHERE kind = 'mission';
PRAGMA writable_schema = ON;
UPDATE sqlite_schema SET sql = replace(sql, '''vs_bots'', ''mission'')', '''vs_bots'')') WHERE type = 'table' AND name = 'g26_matches';
PRAGMA writable_schema = RESET;
UPDATE g26_meta SET value = 40 WHERE key = 'schema';
"""


class Refused(Exception):
    """Nothing was changed, and why."""


def step(connection):
    return int(connection.execute("SELECT value FROM g26_meta WHERE key = 'schema'").fetchone()[0])


def rows(connection):
    return connection.execute("SELECT count(*) FROM g26_matches").fetchone()[0], \
        connection.execute("SELECT count(*) FROM g26_match_players").fetchone()[0]


def step_back(path):
    """Takes the step back in the file `path`; the copy's path and the matches and their lines in it."""
    if sqlite3.sqlite_version_info < (3, 35):
        raise Refused(f"SQLite {sqlite3.sqlite_version} here is too old: 3.35 or newer is needed")
    if not os.path.isfile(path):
        raise Refused(f"there is no {path}")
    copy = path + ".at-step-41"
    if os.path.exists(copy):
        raise Refused(f"{copy} is there already")
    copied = False
    connection = sqlite3.connect(path, timeout=0, isolation_level=None)
    try:
        # The whole file, not its tables alone: refused while a server has it open, writing or not.
        connection.execute("PRAGMA locking_mode = EXCLUSIVE")
        # The nickname index has an order of srp's own. SQLite reads every definition of the file again after one was
        # written and wants that order known by name. This one only tells when it is used: no nickname is compared.
        compared = []
        connection.create_collation("skhid_nickname", lambda a, b: compared.append((a, b)) or (a > b) - (a < b))
        try:
            connection.execute("BEGIN EXCLUSIVE")
        except sqlite3.OperationalError as error:
            raise Refused(f"another program has {path} open ({error}): stop srp26 first") from error
        try:
            found = step(connection)
            if found != 41:
                raise Refused(f"the 0.26g accounts are at step {found}, not 41")
            before = rows(connection)
            with open(os.open(copy, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), "wb"):
                copied = True
            connection.execute("COMMIT")
            with sqlite3.connect(copy) as kept:
                connection.backup(kept)
            kept.close()
            connection.execute("BEGIN EXCLUSIVE")
            for line in STEP_BACK.strip().splitlines():
                connection.execute(line)
            if step(connection) != 40 or rows(connection) != before or compared:
                raise Refused("the history is not as it must be afterwards")
            connection.execute("COMMIT")
        except BaseException:
            if connection.in_transaction:
                connection.execute("ROLLBACK")
            if copied:
                os.remove(copy)  # this run's own: the file is as it was, and the next run makes its copy anew
            raise
        # The changed table alone: the check of the whole file would compare nicknames, in the wrong order.
        if (found := connection.execute("PRAGMA integrity_check(g26_matches)").fetchone()[0]) != "ok":
            raise SystemExit(f"{path} is damaged now ({found}): put {copy} back")
    finally:
        connection.close()
    return copy, before


def main(arguments):
    if len(arguments) != 1:
        raise SystemExit(__doc__)
    try:
        copy, (matches, lines) = step_back(arguments[0])
    except (Refused, sqlite3.Error) as error:
        raise SystemExit(f"nothing was changed: {error}") from error
    print(f"{arguments[0]}: at step 40 again, {matches} matches and {lines} of their lines in it; as it was: {copy}")


if __name__ == "__main__":
    main(sys.argv[1:])
