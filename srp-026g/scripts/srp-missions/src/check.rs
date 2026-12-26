use std::fs;
use std::path::Path;

use mission::Mission;
use mission_content::{compile, scene_forms, warnings};

use crate::folder::Unusable;
use crate::given::Given;
use crate::proof::proof;
use crate::refusal::Refusal;

/// Compiles the mission, proves that it can be won, and writes it to the file `out`.
pub fn check(given: &Given, out: Option<&Path>) -> Result<Mission, Refusal> {
    let (sources, game) = given.read()?;
    let mission = compile(&sources, &game)?;
    for form in scene_forms(&mission) {
        eprintln!("note: {form}");
    }
    for warning in warnings(&sources) {
        eprintln!("warning: {warning}");
    }
    for remark in proof(&mission).map_err(Refusal::Unproven)? {
        eprintln!("warning: {remark}");
    }

    let saved = mission.save();
    let loaded = Mission::load(&saved)
        .unwrap_or_else(|why| panic!("a mission was compiled that does not load: {why}"));
    assert!(
        loaded == mission,
        "a mission was compiled that loads as another"
    );
    if let Some(out) = out {
        fs::write(out, saved).map_err(Unusable::new(out))?;
    }
    Ok(mission)
}
