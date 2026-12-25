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

# The number of the step taken back: its place among the server's steps (persist.rs, MIGRATIONS). Should another step
# take this number before it is released, only this and the file's name (with its test's, and their rows of
# tools/checks.tsv) change.
STEP = 41

# The session crate's test runs these very statements on a database a server made (persist/history.rs,
# the_step_of_a_mission_in_the_history_can_be_taken_back). No semicolon inside a statement. They run with foreign keys
# off: dropping the old table with them on would delete every row that refers to a match.
STEP_BACK = """
UPDATE g26_matches SET kind = 'private' WHERE kind = 'mission';
CREATE TABLE g26_matches_new (
    id            INTEGER PRIMARY KEY,
    game_match_id INTEGER NOT NULL,
    replay_id     TEXT NOT NULL UNIQUE,
    ended_at      INTEGER NOT NULL,
    duration_ms   INTEGER NOT NULL,
    map_id        INTEGER NOT NULL,
    game_mode     INTEGER NOT NULL,
    match_level   INTEGER NOT NULL,
    kind          TEXT NOT NULL CHECK (kind IN ('public', 'private', 'vs_bots')),
    eligibility   TEXT CHECK (eligibility IN
        ('counted', 'with_bots', 'few_players', 'short', 'no_result')),
    winner        TEXT NOT NULL
        CHECK (winner IN ('team0', 'team1', 'draw', 'unknown', 'most_kills')),
    team0_points  INTEGER NOT NULL,
    team1_points  INTEGER NOT NULL,
    source        TEXT NOT NULL DEFAULT 'live' CHECK (source IN ('live', 'recording')),
    played_ms     INTEGER,
    match_end     TEXT CHECK (match_end IN ('mode_rule', 'time_limit', 'deserted')),
    team_size     INTEGER,
    revision      INTEGER,
    gear_level    INTEGER,
    CHECK ((kind = 'public') = (eligibility IS NOT NULL))
);
INSERT INTO g26_matches_new (id, game_match_id, replay_id, ended_at, duration_ms, map_id, game_mode, match_level,
    kind, eligibility, winner, team0_points, team1_points, source, played_ms, match_end, team_size, revision,
    gear_level)
SELECT id, game_match_id, replay_id, ended_at, duration_ms, map_id, game_mode, match_level, kind, eligibility,
    winner, team0_points, team1_points, source, played_ms, match_end, team_size, revision, gear_level
FROM g26_matches;
DROP TABLE g26_matches;
ALTER TABLE g26_matches_new RENAME TO g26_matches;
CREATE INDEX g26_matches_by_end ON g26_matches (ended_at);
CREATE INDEX g26_matches_public ON g26_matches (ended_at, id) WHERE kind = 'public';
CREATE INDEX g26_matches_by_source ON g26_matches (source, ended_at) WHERE kind = 'public';
CREATE INDEX g26_matches_bot_runs ON g26_matches (id)
    WHERE kind = 'vs_bots' AND played_ms IS NOT NULL;
UPDATE g26_meta SET value = value - 1 WHERE key = 'schema';
"""


class Refused(Exception):
    """Nothing was changed, and why."""


def step(connection):
    return int(connection.execute("SELECT value FROM g26_meta WHERE key = 'schema'").fetchone()[0])


def rows(connection):
    return connection.execute("SELECT count(*) FROM g26_matches").fetchone()[0], \
        connection.execute("SELECT count(*) FROM g26_match_players").fetchone()[0]


def broken(connection):
    """The rows that refer to a row that is not there."""
    return connection.execute("SELECT count(*) FROM pragma_foreign_key_check").fetchone()[0]


def step_back(path):
    """Takes the step back in the file `path`; the copy's path and the matches and their lines in it."""
    if sqlite3.sqlite_version_info < (3, 35):
        raise Refused(f"SQLite {sqlite3.sqlite_version} here is too old: 3.35 or newer is needed")
    if not os.path.isfile(path):
        raise Refused(f"there is no {path}")
    copy = f"{path}.at-step-{STEP}"
    if os.path.exists(copy):
        raise Refused(f"{copy} is there already")
    copied = False
    connection = sqlite3.connect(path, timeout=0, isolation_level=None)
    try:
        # The whole file, not its tables alone: refused while a server has it open, writing or not.
        connection.execute("PRAGMA locking_mode = EXCLUSIVE")
        # Off before the transaction: the old table is dropped, and the rows that refer to its matches stay.
        connection.execute("PRAGMA foreign_keys = OFF")
        # The nickname index has an order of srp's own. SQLite reads every definition of the file to rename a table and
        # wants that order known by name. This one only tells when it is used: no nickname is compared.
        compared = []
        connection.create_collation("skhid_nickname", lambda a, b: compared.append((a, b)) or (a > b) - (a < b))
        try:
            connection.execute("BEGIN EXCLUSIVE")
        except sqlite3.OperationalError as error:
            raise Refused(f"another program has {path} open ({error}): stop srp26 first") from error
        try:
            found = step(connection)
            if found != STEP:
                raise Refused(f"the 0.26g accounts are at step {found}, not {STEP}")
            definition = "SELECT sql FROM sqlite_schema WHERE type = 'table' AND name = 'g26_matches'"
            if "'mission'" not in connection.execute(definition).fetchone()[0]:
                raise Refused(f"step {STEP} of this file is not the history's missions")
            before, loose = rows(connection), broken(connection)
            with open(os.open(copy, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), "wb"):
                copied = True
            connection.execute("COMMIT")
            with sqlite3.connect(copy) as kept:
                connection.backup(kept)
            kept.close()
            connection.execute("BEGIN EXCLUSIVE")
            for statement in STEP_BACK.split(";"):
                if statement.strip():
                    connection.execute(statement)
            if step(connection) != STEP - 1 or rows(connection) != before or broken(connection) > loose or compared:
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
    print(f"{arguments[0]}: at step {STEP - 1} again, {matches} matches and {lines} of their lines in it; "
          f"as it was: {copy}")


if __name__ == "__main__":
    main(sys.argv[1:])
