//! The parts of a scene are cast when it starts, from whoever holds their posts, and a scene with a part that nobody
//! holds is skipped. Two ways to meet that in a match are told here: a post that is filled only if the draw falls on it,
//! and, for a short scene shown as a stage begins, a post that nobody can ever hold.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use mission::Name;

use super::Breach;
use super::stages::StageFile;
use crate::files::{FileFault, Sources};
use mission::words::IfNobody;
use crate::forms::StepKind;
use crate::read::{Given, Lines};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartSlip {
    pub scene: Name,
    pub part: Name,
    pub post: Name,
    pub why: Unheld,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unheld {
    /// No group lives at the post's site or is ordered there.
    Never,
    /// The post is not `always=#true`, so a match may draw it empty. A warning.
    SomeMatches,
    /// The same, of a scene after which the story goes on (`on done=`). An error.
    SomeMatchesOfAStoryStep,
}

impl fmt::Display for PartSlip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let PartSlip { scene, part, post, why } = self;
        match why {
            Unheld::Never => write!(
                f,
                "nobody can ever hold '{post}', the post of the part '{part}' of '{scene}': no group lives at its site or \
                 is ordered there, so the scene is given up"
            ),
            Unheld::SomeMatches | Unheld::SomeMatchesOfAStoryStep => {
                write!(
                    f,
                    "the part '{part}' of '{scene}' is held by the post '{post}', which is not always=#true: in a match \
                     that draws it empty the whole scene is skipped"
                )?;
                if *why == Unheld::SomeMatchesOfAStoryStep {
                    write!(f, ", and 'on done={scene}' leads the story on")?;
                }
                write!(f, ". Write always=#true at the post, take one that has it, or let the part be missing (if-nobody=without)")
            }
        }
    }
}

/// The posts of all sites, and whether each is filled in every match.
fn posts(sources: &Sources) -> BTreeMap<Name, bool> {
    let lines = sources.files().iter().flat_map(|file| file.checked.lines().deep());
    let sites = lines.filter(|line: &Given| line.word() == "site" && line.inner().is_some());
    sites
        .flat_map(|site| site.block().all("post"))
        .map(|post| (post.one("id"), post.at_most_one::<bool>("always") == Some(true)))
        .collect()
}

/// Whether the story goes on from a rule that waits for this scene's end.
fn leads_on(sources: &Sources, scene: &Name) -> bool {
    let rules = sources.own_files().flat_map(|file| file.checked.lines().deep());
    let mut after = rules.filter(|line: &Given| {
        line.word() == "on" && line.event().word() == "done" && line.event().one::<Name>("done") == *scene
    });
    after.any(|rule| {
        rule.block().deep().into_iter().any(|step| {
            matches!(
                step.step(),
                Some(
                    StepKind::Goto
                        | StepKind::Win
                        | StepKind::Fail
                        | StepKind::Checkpoint
                        | StepKind::Objective
                        | StepKind::Set
                        | StepKind::Add
                        | StepKind::Timer
                        | StepKind::Track
                        | StepKind::Play
                        | StepKind::Show
                        | StepKind::Talk
                )
            )
        })
    })
}

/// Every part whose post a match may draw empty, at the line of its `role`.
fn drawn_empty(sources: &Sources) -> impl Iterator<Item = (Unheld, FileFault)> {
    let posts = posts(sources);
    let mut found = Vec::new();
    for file in sources.own_files() {
        let scenes = file.checked.lines().every().filter(|line| matches!(line.word(), "scene" | "cutscene"));
        for scene in scenes {
            let name: Name = scene.one("id");
            for role in scene.block().all("role") {
                let Some(post) = role.at_most_one::<Name>("holder-of") else {
                    continue;
                };
                if role.at_most_one::<IfNobody>("if-nobody") == Some(IfNobody::Without) {
                    continue;
                }
                if posts.get(&post) != Some(&false) {
                    continue;
                }
                let why = if leads_on(sources, &name) {
                    Unheld::SomeMatchesOfAStoryStep
                } else {
                    Unheld::SomeMatches
                };
                let slip = PartSlip { scene: name.clone(), part: role.one("id"), post, why };
                found.push((why, file.fault(role.node.line, Breach::Part(slip))));
            }
        }
    }
    found.into_iter()
}

pub(super) fn faults(sources: &Sources) -> Vec<FileFault> {
    let errors = drawn_empty(sources).filter(|(why, _)| *why == Unheld::SomeMatchesOfAStoryStep);
    errors.map(|(_, fault)| fault).collect()
}

/// The posts that some group can hold: those of the sites where a group lives or is ordered to.
fn held_posts(sources: &Sources) -> BTreeSet<Name> {
    let every = || sources.files().iter().flat_map(|file| file.checked.lines().deep());
    let is_held: BTreeSet<Name> = every()
        .filter(|line: &Given| line.word() == "group" || (line.word() == "man" && line.has("site")))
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
        Some(PartSlip { scene: name.clone(), part, post, why: Unheld::Never })
    };
    let drawn = drawn_empty(sources).filter(|(why, _)| *why == Unheld::SomeMatches);
    let mut warnings: Vec<FileFault> = drawn.map(|(_, fault)| fault).collect();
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
