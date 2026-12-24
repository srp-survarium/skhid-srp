use std::path::Path;

use mission::Head;
use mission_content::{players_start, unreached};

use crate::given::Given;
use crate::refusal::Refusal;
use crate::walked::Walked;

/// Asks the walk `grid` of the mission's map whether people can come to every place where the mission needs them.
pub fn reach(given: &Given, grid: &Path) -> Result<Head, Refusal> {
    let (sources, _) = given.read()?;
    let floors = Walked::read(grid, players_start(&sources)?)?;
    let faults = unreached(&sources, &floors);
    if faults.is_empty() {
        Ok(sources.head().clone())
    } else {
        Err(faults.into())
    }
}
