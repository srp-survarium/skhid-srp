//! What the runner leaves behind: the results file (one row per try), the printed test card, and the log lines.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::run::{Action, Provenance, Row};
use super::step::{Cond, End, Group, Step};

/// The results file's columns: the match, the commit and the tuning the server ran on, the step and its try, the verdict, the times
/// on the match clock and the measures.
pub(super) const HEADER: &str = "match\tsha\ttuning\ttuning_source\tstep\tpackage\ttry\ttries\tresult\tended_by\tstart_ms\tend_ms\tvalues";

/// Where the plan's files are written, and the progress of its steps across matches.
#[derive(Debug)]
pub(super) struct Output {
    results: PathBuf,
    card: PathBuf,
    /// Tries used up per step id.
    used: Mutex<Vec<(&'static str, u8)>>,
}

impl Output {
    /// Files named after the plan, in `dir` (made if it is not there).
    pub(super) fn new(dir: &Path, plan: &str) -> std::io::Result<Self> {
        fs::create_dir_all(dir)?;
        let name = plan.replace(|c: char| !c.is_ascii_alphanumeric() && c != '-', "_");
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        Ok(Self {
            results: dir.join(format!("client-test-results-{name}-{stamp}.tsv")),
            card: dir.join(format!("client-test-card-{name}-{stamp}.md")),
            used: Mutex::new(Vec::new()),
        })
    }

    pub(super) fn results_path(&self) -> &Path {
        &self.results
    }

    pub(super) fn card_path(&self) -> &Path {
        &self.card
    }

    /// The steps' tries used up so far.
    pub(super) fn used(&self, id: &str) -> u8 {
        self.used
            .lock()
            .map_or(0, |used| used.iter().find(|(step, _)| *step == id).map_or(0, |(_, n)| *n))
    }

    /// Writes the card of the whole plan.
    pub(super) fn write_card(&self, text: &str) -> std::io::Result<()> {
        fs::write(&self.card, text)
    }

    /// Carries out what the runner asked for; the owner's words go back to the caller.
    pub(super) fn apply(&self, actions: Vec<Action>) -> Vec<String> {
        let mut said = Vec::new();
        for action in actions {
            match action {
                Action::Log(line) => log::info!("{line}"),
                Action::Tell(text) => {
                    log::info!("CLIENT_TEST tell: {text}");
                    said.push(text);
                }
                Action::Row(row) => {
                    if let Err(error) = self.append(&row) {
                        log::warn!("CLIENT_TEST: the results file {} cannot be written: {error}", self.results.display());
                    }
                    if row.outcome.counts()
                        && let Ok(mut used) = self.used.lock()
                    {
                        match used.iter_mut().find(|(id, _)| *id == row.step) {
                            Some((_, n)) => *n += 1,
                            None => used.push((row.step, 1)),
                        }
                    }
                }
            }
        }
        said
    }

    fn append(&self, row: &Row) -> std::io::Result<()> {
        let fresh = !self.results.exists();
        let mut file = OpenOptions::new().create(true).append(true).open(&self.results)?;
        if fresh {
            writeln!(file, "{HEADER}")?;
        }
        writeln!(file, "{}", line_of(row))
    }
}

/// One results line.
pub(super) fn line_of(row: &Row) -> String {
    let values: Vec<String> = row
        .values
        .iter()
        .map(|(name, value)| match value {
            Some(v) => format!("{name}={}", trim(*v)),
            None => format!("{name}=-"),
        })
        .collect();
    format!(
        "{:#x}\t{}\t{:08x}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
        row.match_id,
        row.provenance.sha,
        row.provenance.tuning,
        row.provenance.tuning_source.replace(['\t', '\n'], " "),
        row.step,
        row.package,
        row.try_no,
        row.tries,
        row.outcome.text(),
        row.ended_by,
        row.start.0,
        row.end.0,
        values.join(";")
    )
}

fn trim(v: f64) -> String {
    let text = format!("{v:.3}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// The printed card: the steps in the order they run, by match, with what the owner does.
pub(super) fn card(plan: &str, provenance: &Provenance, matches: &[(Group, Vec<&Step>)]) -> String {
    let mut text = format!(
        "# Client test card: {plan}\n\nServer build {}, bots' tuning {:08x} ({}). The steps run by themselves, one after another, in the match for their group.\n",
        provenance.sha,
        provenance.tuning,
        provenance.tuning_source
    );
    for (n, (group, steps)) in matches.iter().enumerate() {
        text.push_str(&format!("\n## Match {}: {}\n\nStart Player vs Bots on this map and mode.\n\n", n + 1, group.describe()));
        for step in steps {
            text.push_str(&format!("- **{}** ({}, {} s, {} {}): {}\n", step.id, step.package, step.budget.as_ms() / 1_000, step.tries, if step.tries == 1 { "try" } else { "tries" }, step.instruction));
            text.push_str(&format!("  - starts when: {}\n", describe_start(&step.start)));
            if let Some(mark) = step.guide() {
                let landmark = mark.landmark().map_or(String::new(), |l| format!(": {l}"));
                text.push_str(&format!("  - {} {}{landmark} (the chat says how far and which way)\n", mark.name(), mark.describe()));
            }
            if !step.end.is_empty() {
                text.push_str(&format!("  - ends at: {} or after {} s\n", describe_end(&step.end), step.budget.as_ms() / 1_000));
            }
        }
    }
    text
}

fn describe_start(conds: &[Cond]) -> String {
    let parts: Vec<String> = conds
        .iter()
        .map(|cond| match cond {
            Cond::OwnerNear { at, r_m } => format!("you are within {r_m} m of ({:.0}, {:.0}, {:.0})", at.0[0], at.0[1], at.0[2]),
            Cond::BotsInPlace => "the bots are in place".to_string(),
            Cond::After(span) if span.as_ms() == 0 => "at once".to_string(),
            Cond::After(span) => format!("{} s after the instruction", span.as_ms() / 1_000),
            Cond::Custom(wait) => wait.describe.to_string(),
        })
        .collect();
    parts.join(" and ")
}

fn describe_end(ends: &[End]) -> String {
    let parts: Vec<String> = ends
        .iter()
        .map(|end| match end {
            End::OwnerDied => "you die".to_string(),
            End::OwnerKills(n) => format!("you have {n} kills"),
            End::OwnerLeft { r_m, .. } => format!("you leave the spot by {r_m} m"),
            End::ScriptedDied(_) => "the scripted bot dies".to_string(),
            End::Custom(when) => when.describe.to_string(),
        })
        .collect();
    parts.join(", ")
}
