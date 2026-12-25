use std::path::Path;

use mission::Head;
use mission_content::{players_start, project, unreached};

use crate::given::Given;
use crate::refusal::Refusal;
use crate::walked::Walked;

/// Asks the mission's `map` and its walk `grid` whether people can come to every place where the mission needs them, and can stay where it has them stay.
pub fn reach(given: &Given, grid: &Path, map: &Path) -> Result<Head, Refusal> {
    let (sources, _) = given.read()?;
    let floors = Walked::read(grid, (map, &project(&sources)), players_start(&sources)?)?;
    let faults = unreached(&sources, &floors);
    if faults.is_empty() {
        Ok(sources.head().clone())
    } else {
        Err(faults.into())
    }
}
