use std::path::Path;

use mission::Head;
use mission_content::{Answer, FileFault, answer, players_start, project};

use crate::given::Given;
use crate::refusal::Refusal;
use crate::walked::Walked;

/// Asks the mission's `map` and its walk `grid` whether people can come to every place where the mission needs them, can stay where it has them stay, and
/// can walk its routes. With the head go remarks on what is allowed and may not be meant.
pub fn reach(given: &Given, grid: &Path, map: &Path) -> Result<(Head, Vec<FileFault>), Refusal> {
    let (sources, _) = given.read()?;
    let floors = Walked::read(grid, (map, &project(&sources)), players_start(&sources)?)?;
    let Answer { unreached, remarks } = answer(&sources, &floors);
    if unreached.is_empty() {
        Ok((sources.head().clone(), remarks))
    } else {
        Err(unreached.into())
    }
}
