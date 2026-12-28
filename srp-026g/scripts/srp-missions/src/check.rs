use std::fs;
use std::path::Path;

use mission::{Mission, Proof};
use mission_content::{compile, scene_forms, warnings};

use crate::folder::Unusable;
use crate::given::Given;
use crate::proof::proof;
use crate::refusal::Refusal;

/// Compiles the mission, proves that it can be won, and writes it to the file `out`. For a trial ([`Proof::ForTrial`])
/// the search for a win is left out, and the file says so.
pub fn check(given: &Given, out: Option<&Path>, proves: Proof) -> Result<Mission, Refusal> {
    let (sources, game) = given.read()?;
    let mission = compile(&sources, &game)?;
    for form in scene_forms(&mission) {
        eprintln!("note: {form}");
    }
    for warning in warnings(&sources) {
        eprintln!("warning: {warning}");
    }
    match proves {
        Proof::Won => {
            for remark in proof(&mission).map_err(Refusal::Unproven)? {
                eprintln!("warning: {remark}");
            }
        }
        Proof::ForTrial => eprintln!("warning: NOT PROVEN WINNABLE: for a trial only"),
    }

    let saved = mission.save_as(proves);
    let loaded = Mission::load_as(&saved, proves)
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
