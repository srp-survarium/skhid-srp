#!/usr/bin/env python3
"""Take step 40 of the 0.26g accounts back in srp.db, so that a server of revision 114 or before opens it again.

  python3 db-back-to-39.py <srp.db>

For a rollback that keeps today's srp.db (release/rollback --keep-db, or one by hand): such a server refuses the
tables of a newer one and does not start. On the host: stop srp26, run this, then the rollback. A rollback that puts
back the srp.db of before the release needs none of it. The same lines typed into sqlite3 fail: it does not know the
order of srp's nickname index.

Step 40 (crates/session/src/v026g/persist/room_settings.rs, BOTS_MIGRATION) keeps whether an account's last room
made by hand had bots, their team size and version. That is all that is lost: such a room comes back as one of
players alone. A server with the step makes it again at its next start.

It does nothing, and says why, unless the tables are at step 40 exactly, and while another program has the file open.
It first keeps a copy, <srp.db>.at-step-40, and never writes over an earlier one. Python 3, stdlib only.
"""
import os
import sqlite3
import sys

# The session crate's test runs these very lines on a database a server made
# (persist.rs, the_step_of_a_last_room_with_bots_can_be_taken_back).
STEP_BACK = """
ALTER TABLE g26_room_settings DROP COLUMN bots_size;
ALTER TABLE g26_room_settings DROP COLUMN bots_version;
UPDATE g26_meta SET value = 39 WHERE key = 'schema';
"""


class Refused(Exception):
    """Nothing was changed, and why."""


def step(connection):
    return int(connection.execute("SELECT value FROM g26_meta WHERE key = 'schema'").fetchone()[0])


def rows(connection):
    return connection.execute("SELECT count(*) FROM g26_accounts").fetchone()[0], \
        connection.execute("SELECT count(*) FROM g26_room_settings").fetchone()[0]


def step_back(path):
    """Takes the step back in the file `path`; the copy's path and the accounts and last rooms in it."""
    if sqlite3.sqlite_version_info < (3, 35):
        raise Refused(f"SQLite {sqlite3.sqlite_version} here can not drop a column: 3.35 or newer is needed")
    if not os.path.isfile(path):
        raise Refused(f"there is no {path}")
    copy = path + ".at-step-40"
    if os.path.exists(copy):
        raise Refused(f"{copy} is there already")
    copied = False
    connection = sqlite3.connect(path, timeout=0, isolation_level=None)
    try:
        # The whole file, not its tables alone: refused while a server has it open, writing or not.
        connection.execute("PRAGMA locking_mode = EXCLUSIVE")
        # The nickname index has an order of srp's own. SQLite reads every definition of the file to drop a column and
        # wants that order known by name. This one only tells when it is used: the step compares no nickname.
        compared = []
        connection.create_collation("skhid_nickname", lambda a, b: compared.append((a, b)) or (a > b) - (a < b))
        try:
            connection.execute("BEGIN EXCLUSIVE")
        except sqlite3.OperationalError as error:
            raise Refused(f"another program has {path} open ({error}): stop srp26 first") from error
        try:
            found = step(connection)
            if found != 40:
                raise Refused(f"the 0.26g accounts are at step {found}, not 40")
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
            if step(connection) != 39 or rows(connection) != before or compared:
                raise Refused("the accounts are not as they must be afterwards")
            connection.execute("COMMIT")
        except BaseException:
            if connection.in_transaction:
                connection.execute("ROLLBACK")
            if copied:
                os.remove(copy)  # this run's own: the file is as it was, and the next run makes its copy anew
            raise
        # The changed table alone: the check of the whole file would compare nicknames, in the wrong order.
        if (found := connection.execute("PRAGMA integrity_check(g26_room_settings)").fetchone()[0]) != "ok":
            raise SystemExit(f"{path} is damaged now ({found}): put {copy} back")
    finally:
        connection.close()
    return copy, before


def main(arguments):
    if len(arguments) != 1:
        raise SystemExit(__doc__)
    try:
        copy, (accounts, last_rooms) = step_back(arguments[0])
    except (Refused, sqlite3.Error) as error:
        raise SystemExit(f"nothing was changed: {error}") from error
    print(f"{arguments[0]}: at step 39 again, {accounts} accounts and {last_rooms} last rooms in it; as it was: {copy}")


if __name__ == "__main__":
    main(sys.argv[1:])
