//! The parts of a short scene are cast when it starts, from whoever holds their posts; the match waits for that only so
//! long. A scene shown as a stage begins, with a part whose post nobody can ever hold, will be given up every time.

use std::collections::BTreeSet;
use std::fmt;

use mission::Name;

use super::Breach;
use super::stages::StageFile;
use crate::files::{FileFault, Sources};
use crate::forms::StepKind;
use crate::read::{Given, Lines};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartSlip {
    pub scene: Name,
    pub part: Name,
    pub post: Name,
}

impl fmt::Display for PartSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let PartSlip { scene, part, post } = self;
        write!(
            f,
            "nobody can ever hold '{post}', the post of the part '{part}' of '{scene}': no group lives at its site or is \
             ordered there, so the scene is given up"
        )
    }
}

/// The posts that some group can hold: those of the sites where a group lives or is ordered to.
fn held_posts(sources: &Sources) -> BTreeSet<Name> {
    let every = || sources.files().iter().flat_map(|file| file.checked.lines().deep());
    let is_held: BTreeSet<Name> = every()
        .filter_map(|line: Given| match line.word() {
            "group" => Some(line),
            "man" if line.has("site") => Some(line),
            _ => None,
        })
        .flat_map(|line| match line.word() {
            "man" => vec![line.one::<Name>("site")],
            _ => {
                let lives = line.block().at_most_once("life");
                let site = lives.and_then(|life| life.block().at_most_once("site"));
                site.map(|site| site.one("id")).into_iter().collect()
            }
        })
        .collect();
    let sites = every().filter(|line| line.word() == "site" && line.inner().is_some() && is_held.contains(&line.one("id")));
    sites.flat_map(|site| site.block().all("post").map(|post| post.one("id"))).collect()
}

pub(super) fn warnings(sources: &Sources) -> Vec<FileFault> {
    let held = held_posts(sources);
    let scenes: Vec<Given> = sources
        .own_files()
        .flat_map(|file| file.checked.lines().every().filter(|line| line.word() == "cutscene"))
        .collect();
    let unheld = |name: &Name| -> Option<PartSlip> {
        let scene = scenes.iter().find(|scene| scene.one::<Name>("id") == *name)?;
        let roles = scene.block().all("role");
        let mut parts = roles.filter_map(|role| Some((role.one::<Name>("id"), role.at_most_one::<Name>("holder-of")?)));
        let (part, post) = parts.find(|(_, post)| !held.contains(post))?;
        Some(PartSlip { scene: name.clone(), part, post })
    };
    let mut warnings = Vec::new();
    for stage in StageFile::all(sources) {
        let block: Lines = stage.line.block();
        let entries = block.deep().into_iter().filter(|line| line.word() == "on" && line.event().word() == "entered");
        let shows = entries.flat_map(|on| on.block().deep()).filter(|line| line.step() == Some(StepKind::Show));
        for show in shows {
            if let Some(slip) = unheld(&show.one("c")) {
                warnings.push(stage.file.fault(show.node.line, Breach::Part(slip)));
            }
        }
    }
    warnings
}
