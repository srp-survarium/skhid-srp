//! The modes the lobby shows (`docs/notes/maps-modes-table.md`): a row each of
//! `scripts/content-edit/lobby-modes.tsv`, which the content patch writes into
//! [`PATH`] and the lobby movie is built with. srp reads the game data's: the
//! key of each mode's name and the order the lobby lists them in, and stops at
//! start when a mode it can tell the lobby has no row ([`check`]): the lobby
//! would name it "" and leave it out of its lists' order.

use std::sync::OnceLock;

use binary_config_parser::tree::ConfigValue;

use super::twist::LobbyMode;

/// The modes' config in the game's files.
pub const PATH: &str = "gameplay/srp/lobby_modes.options";

/// A mode the lobby shows, by the number srp tells it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub number: u8,
    /// Its name's key in the dictionaries (`st_srp_mode_*`).
    pub name_key: String,
}

/// Every row, in the table's order: the create window's and the stats'.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LobbyModes(Vec<Row>);

impl LobbyModes {
    /// The rows of `config` ([`PATH`]): `modes[]` of `{mode, name, ...}`, each
    /// number once; the columns only the movie reads are not read here.
    pub fn parse(config: &[u8]) -> Result<Self, String> {
        let root = ConfigValue::parse(config).map_err(|cause| format!("{PATH}: {}", cause.0))?;
        let Some(ConfigValue::Indexed(entries)) = root.get("modes") else {
            return Err(format!("{PATH}: no list `modes`"));
        };
        let mut rows: Vec<Row> = Vec::new();
        for (at, entry) in entries.iter().enumerate() {
            let number = entry
                .get("mode")
                .and_then(ConfigValue::as_i32)
                .and_then(|n| u8::try_from(n).ok())
                .ok_or_else(|| format!("{PATH}: modes[{at}] has no `mode` of 0 to 255"))?;
            let name_key = entry
                .get("name")
                .and_then(ConfigValue::as_str)
                .ok_or_else(|| format!("{PATH}: mode {number} has no `name`"))?;
            if rows.iter().any(|row| row.number == number) {
                return Err(format!("{PATH}: mode {number} is there twice"));
            }
            rows.push(Row { number, name_key: name_key.to_owned() });
        }
        Ok(Self(rows))
    }

    /// The key of the name of mode `number`, if it has a row.
    pub fn name_key(&self, number: u8) -> Option<&str> {
        self.row(number).map(|row| row.name_key.as_str())
    }

    /// Where mode `number` stands in the lobby's lists, if it has a row.
    pub fn place(&self, number: u8) -> Option<usize> {
        self.0.iter().position(|row| row.number == number)
    }

    /// How many rows there are: past every row's [`Self::place`].
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn row(&self, number: u8) -> Option<&Row> {
        self.0.iter().find(|row| row.number == number)
    }
}

/// Every mode srp can tell the lobby (its modes and a free-for-all's twists:
/// [`LobbyMode::ALL`]) has a row.
pub fn check(modes: &LobbyModes) -> Result<(), String> {
    let missing: Vec<String> = LobbyMode::ALL
        .iter()
        .map(|mode| mode.number())
        .filter(|&number| modes.row(number).is_none())
        .map(|number| number.to_string())
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    Err(format!(
        "{PATH}: no row for mode {}, which srp tells the lobby (scripts/content-edit/lobby-modes.tsv)",
        missing.join(", ")
    ))
}

/// The game data's ([`super::game_data::shared`]), read once; [`check`]ed at start.
pub fn shared() -> &'static LobbyModes {
    static MODES: OnceLock<LobbyModes> = OnceLock::new();
    MODES.get_or_init(|| {
        LobbyModes::parse(super::game_data::file(PATH)).unwrap_or_else(|why| panic!("{why}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The table's rows in its order, each mode srp tells the lobby among them.
    #[test]
    fn every_mode_srp_tells_the_lobby_has_its_row() {
        let modes = shared();
        check(modes).unwrap();
        let order: Vec<u8> = modes.0.iter().map(|row| row.number).collect();
        assert_eq!(order[..8], [2, 3, 6, 4, 5, 12, 8, 13]);
        assert_eq!(modes.name_key(4), Some("st_srp_mode_team_deathmatch"));
        assert_eq!(modes.name_key(7), None);
    }
}
