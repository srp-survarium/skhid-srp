//! An account's skill builds (`crate::v026g::skill_builds`, `skill-loadouts.md`): its rows in
//! `g26_skills`, a rank of a build each (`build` the build's place, 0 for build 1), and a row in
//! `g26_preset_builds` for each loadout that carries a build other than build 1, and a row in
//! `g26_skill_build_icons` for each build whose icon the player picked, and a row in
//! `g26_set_skills` for each rank a build bought with armour sets' skill points
//! (`set-skill-points.md`).

use rusqlite::{Connection, params};
use survarium::v026g::skills::{BuildId, SKILL_BUILDS};

use super::bad_row;
use crate::persist::PersistError;
use crate::v026g::presets::PRESETS;
use crate::v026g::skill_builds::SkillBuilds;

/// The schema step that keeps several builds: every rank there was is build 1's, and every
/// loadout carries build 1 (no rows), so nothing changes for anyone until they choose.
pub(super) const MIGRATION: &str = "
    ALTER TABLE g26_skills ADD COLUMN build INTEGER NOT NULL DEFAULT 0;
    CREATE TABLE g26_preset_builds (
        account_id INTEGER NOT NULL REFERENCES g26_accounts(account_id) ON DELETE CASCADE,
        preset     INTEGER NOT NULL,
        build      INTEGER NOT NULL,
        PRIMARY KEY (account_id, preset)
    );
    ";

/// The schema step that keeps the icon a player picks for a build (none: no row).
pub(super) const ICONS_MIGRATION: &str = "
    CREATE TABLE g26_skill_build_icons (
        account_id INTEGER NOT NULL REFERENCES g26_accounts(account_id) ON DELETE CASCADE,
        build      INTEGER NOT NULL,
        skill      INTEGER NOT NULL,
        PRIMARY KEY (account_id, build)
    );
    ";

/// The schema step that keeps the ranks a build buys with sets' skill points (none: no rows).
pub(super) const SET_RANKS_MIGRATION: &str = "
    CREATE TABLE g26_set_skills (
        account_id INTEGER NOT NULL REFERENCES g26_accounts(account_id) ON DELETE CASCADE,
        build      INTEGER NOT NULL,
        skill_id   INTEGER NOT NULL,
        points     INTEGER NOT NULL,
        PRIMARY KEY (account_id, build, skill_id)
    );
    ";

/// The build at place `value`; another number is a bad row.
fn build_at(account_id: u32, value: i64, what: &str) -> Result<BuildId, PersistError> {
    u32::try_from(value)
        .ok()
        .and_then(|index| BuildId::from_number(index + 1))
        .ok_or_else(|| bad_row(account_id, what, &value.to_string()))
}

/// The account's builds and each loadout's pick.
pub(super) fn load(connection: &Connection, account_id: u32) -> Result<SkillBuilds, PersistError> {
    let mut builds = SkillBuilds::default();
    let mut statement = connection.prepare_cached(
        "SELECT build, skill_id, points FROM g26_skills WHERE account_id = ?1 ORDER BY seq",
    )?;
    let rows = statement.query_map([account_id], |row| {
        Ok((row.get::<_, i64>(0)?, row.get::<_, u16>(1)?, row.get::<_, u8>(2)?))
    })?;
    for row in rows {
        let (build, skill, points) = row?;
        builds
            .build_mut(build_at(account_id, build, "skill build")?)
            .push((skill, points));
    }
    let mut statement = connection
        .prepare_cached("SELECT preset, build FROM g26_preset_builds WHERE account_id = ?1")?;
    let rows = statement.query_map([account_id], |row| {
        Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?))
    })?;
    for row in rows {
        let (preset, build) = row?;
        let number = u8::try_from(preset)
            .ok()
            .filter(|&index| usize::from(index) < PRESETS)
            .ok_or_else(|| bad_row(account_id, "loadout's skill build", &preset.to_string()))?;
        builds.set_pick(number + 1, build_at(account_id, build, "loadout's skill build")?);
    }
    let mut statement = connection
        .prepare_cached("SELECT build, skill FROM g26_skill_build_icons WHERE account_id = ?1")?;
    let rows = statement.query_map([account_id], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, u16>(1)?)))?;
    for row in rows {
        let (build, skill) = row?;
        builds.set_icon(build_at(account_id, build, "skill build's icon")?, Some(skill));
    }
    let mut statement = connection.prepare_cached(
        "SELECT build, skill_id, points FROM g26_set_skills WHERE account_id = ?1 ORDER BY build, skill_id",
    )?;
    let rows = statement.query_map([account_id], |row| {
        Ok((row.get::<_, i64>(0)?, row.get::<_, u16>(1)?, row.get::<_, u8>(2)?))
    })?;
    for row in rows {
        let (build, skill, points) = row?;
        builds
            .set_ranks_mut(build_at(account_id, build, "set skill build")?)
            .push((skill, points));
    }
    Ok(builds)
}

/// Replaces the account's rows (`g26_skills` is cleared with the other child tables).
pub(super) fn save(
    connection: &Connection,
    account_id: u32,
    builds: &SkillBuilds,
) -> Result<(), PersistError> {
    connection.execute("DELETE FROM g26_preset_builds WHERE account_id = ?1", [account_id])?;
    connection.execute("DELETE FROM g26_skill_build_icons WHERE account_id = ?1", [account_id])?;
    connection.execute("DELETE FROM g26_set_skills WHERE account_id = ?1", [account_id])?;
    for build in BuildId::ALL {
        for &(skill, points) in builds.set_ranks(build) {
            connection.execute(
                "INSERT INTO g26_set_skills (account_id, build, skill_id, points) VALUES (?1, ?2, ?3, ?4)",
                params![account_id, build.index() as i64, skill, points],
            )?;
        }
    }
    for build in BuildId::ALL {
        if let Some(skill) = builds.icon(build) {
            connection.execute(
                "INSERT INTO g26_skill_build_icons (account_id, build, skill) VALUES (?1, ?2, ?3)",
                params![account_id, build.index() as i64, skill],
            )?;
        }
    }
    let ranks = builds
        .iter()
        .flat_map(|(build, ranks)| ranks.iter().map(move |&(skill, points)| (build, skill, points)));
    // `seq` is the table's key with the account: one count over every build.
    for (seq, (build, skill, points)) in ranks.enumerate() {
        connection.execute(
            "INSERT INTO g26_skills (account_id, seq, skill_id, points, build)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![account_id, seq as i64, skill, points, build.index() as i64],
        )?;
    }
    for number in 1..=PRESETS as u8 {
        let build = builds.pick(number);
        if build != BuildId::FIRST {
            connection.execute(
                "INSERT INTO g26_preset_builds (account_id, preset, build) VALUES (?1, ?2, ?3)",
                params![account_id, i64::from(number - 1), build.index() as i64],
            )?;
        }
    }
    Ok(())
}

// The step's bounds are the builds' and the presets' counts.
const _: () = assert!(SKILL_BUILDS == 5 && PRESETS == 5);

#[cfg(test)]
mod tests {
    use rusqlite::Connection;
    use survarium::v026g::skills::BuildId;

    use super::super::{GameRepository, SqliteGameRepository};
    use crate::persist::DB_FILE;
    use crate::v026g::account::Account;
    use crate::v026g::{presets, rules};

    fn dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "srp-g26-{name}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_builds_and_each_loadouts_pick_come_back_with_the_account() {
        let dir = dir("skill-builds");
        let mut account = Account::new("Alice");
        account.exp_total = 1_000_000;
        rules::set_skills(&mut account, &[(101, 5), (201, 2)], &[]).unwrap();
        // Loadout 2 carries build 3, with its own ranks.
        presets::choose(&mut account, 2, 0).unwrap();
        assert!(presets::choose_skill_build(&mut account, BuildId::ALL[2]));
        rules::set_skills(&mut account, &[(102, 4)], &[]).unwrap();
        assert!(presets::choose_skill_icon(&mut account, BuildId::ALL[2], Some(102)));
        presets::choose(&mut account, 1, 0).unwrap();
        assert_eq!(account.skills(), [(101, 5), (201, 2)]);
        {
            let mut repository = SqliteGameRepository::open_in(&dir).unwrap();
            repository.save(7, &account).unwrap();
        }
        let mut repository = SqliteGameRepository::open_in(&dir).unwrap();
        let loaded = repository.load_all().unwrap();
        assert_eq!(loaded.len(), 1);
        let back = &loaded[0].1;
        assert_eq!(back.skill_builds, account.skill_builds);
        assert_eq!(back.skill_builds.pick(2), BuildId::ALL[2]);
        assert_eq!(back.skill_builds.build(BuildId::ALL[2]), [(102, 4)]);
        assert_eq!(back.skill_builds.icon(BuildId::ALL[2]), Some(102));
        assert_eq!(back.skill_builds.icon(BuildId::FIRST), None);
        assert_eq!(back.skills(), [(101, 5), (201, 2)]);
        // A row naming a build there is not is refused, as every bad row.
        drop(repository);
        let connection = Connection::open(dir.join(DB_FILE)).unwrap();
        connection
            .execute("UPDATE g26_preset_builds SET build = 5 WHERE account_id = 7", [])
            .unwrap();
        drop(connection);
        let mut repository = SqliteGameRepository::open_in(&dir).unwrap();
        assert!(repository.load_all().is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The step on a table of before: every rank there was is build 1's, no loadout has a row.
    #[test]
    fn the_step_makes_every_rank_there_was_build_ones() {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(
                "CREATE TABLE g26_accounts (account_id INTEGER PRIMARY KEY);
                 CREATE TABLE g26_skills (
                     account_id INTEGER NOT NULL REFERENCES g26_accounts(account_id) ON DELETE CASCADE,
                     seq INTEGER NOT NULL, skill_id INTEGER NOT NULL, points INTEGER NOT NULL,
                     PRIMARY KEY (account_id, seq));
                 INSERT INTO g26_accounts VALUES (3);
                 INSERT INTO g26_skills VALUES (3, 0, 101, 3), (3, 1, 201, 2);",
            )
            .unwrap();
        connection.execute_batch(super::MIGRATION).unwrap();
        connection.execute_batch(super::ICONS_MIGRATION).unwrap();
        connection.execute_batch(super::SET_RANKS_MIGRATION).unwrap();
        let builds = super::load(&connection, 3).unwrap();
        assert_eq!(builds, crate::v026g::skill_builds::SkillBuilds::single(vec![(101, 3), (201, 2)]));
        for number in 1..=5 {
            assert_eq!(builds.pick(number), BuildId::FIRST);
        }
    }
}
