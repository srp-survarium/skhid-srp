use std::path::Path;

use mission::Head;
use mission_content::{cut_short, players_start, unreached};

use crate::given::Given;
use crate::mode::match_time;
use crate::refusal::Refusal;
use crate::walked::Walked;

/// Asks what was made of the mission's map, its walk `grid` and the config of its `mode`, whether people can
/// come to every place where the mission needs them, and whether a match there is long enough.
pub fn reach(given: &Given, grid: &Path, mode: &Path) -> Result<Head, Refusal> {
    let (sources, _) = given.read()?;
    let floors = Walked::read(grid, players_start(&sources)?)?;
    let mut faults = unreached(&sources, &floors);
    faults.extend(cut_short(&sources, match_time(mode)?));
    if faults.is_empty() {
        Ok(sources.head().clone())
    } else {
        Err(faults.into())
    }
}
