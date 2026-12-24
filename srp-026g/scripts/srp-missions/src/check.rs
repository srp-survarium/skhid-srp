use std::fs;
use std::path::Path;

use mission::Mission;
use mission_content::compile;

use crate::folder::Unusable;
use crate::given::Given;
use crate::refusal::Refusal;

/// Compiles the mission, and writes it to the file `out`.
pub fn check(given: &Given, out: Option<&Path>) -> Result<Mission, Refusal> {
    let (sources, game) = given.read()?;
    let mission = compile(&sources, &game)?;

    let saved = mission.save();
    if Mission::load(&saved).as_ref() != Ok(&mission) {
        return Err(Refusal::LoadsOtherwise);
    }
    if let Some(out) = out {
        fs::write(out, saved).map_err(Unusable::new(out))?;
    }
    Ok(mission)
}
