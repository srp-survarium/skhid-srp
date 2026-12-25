//! What a test player answers in an open talk: he reads the rows on his panel, and picks one by its words.

use mission::Mission;
use mission::talk::Question;
use mission::trial::Pick;

use super::super::encode::Decision;
use super::acted::Acted;
use super::player::Now;
use super::*;

/// So long he looks at the words of a talk before he goes on, ms.
const READS_MS: u32 = 1_500;
/// So long he waits for a talk to open, ms.
const LISTENS_MS: u32 = 10_000;

/// An open talk as his panel shows it.
struct Open<'a> {
    /// The number that a pick names.
    talk: &'a str,
    /// The rows to pick from, from the first; none while he reads.
    rows: Vec<Row<'a>>,
}

struct Row<'a> {
    can_be_picked: bool,
    label: &'a str,
}

impl<'a> Open<'a> {
    /// The talk that these lines leave open.
    fn of(lines: &'a [String]) -> Option<Self> {
        let mut open: Option<Self> = None;
        for line in lines {
            let (head, text) = line.split_once('|').unwrap_or((line, ""));
            let mut words = head.split(' ');
            match (words.next(), words.next(), &mut open) {
                (Some("T"), Some("-"), _) => open = None,
                (Some("T"), Some(talk), _) => open = Some(Self { talk, rows: Vec::new() }),
                // New words of the talk take its rows away.
                (Some("S"), Some("-"), Some(open)) => open.rows.clear(),
                (Some("A"), Some(row), Some(open)) => {
                    if row == "1" {
                        open.rows.clear();
                    }
                    let can_be_picked = matches!(words.next(), Some("y" | "w"));
                    open.rows.push(Row { can_be_picked, label: text.split('|').next().unwrap_or(text) });
                }
                _ => {}
            }
        }
        open
    }
}

/// Whether the line changes what an open talk shows.
fn is_of_a_talk(line: &str) -> bool {
    ["T ", "S - ", "Q|", "A ", "B "].iter().any(|begins| line.starts_with(begins))
}

/// He picks a row of the open talk.
pub(super) struct Answer {
    /// The words of the rows that would do.
    labels: Vec<String>,
    /// The lines of his panel that he has read, and since when nothing has come after them, ms.
    read: (usize, u32),
    has_picked: bool,
}

impl Answer {
    pub(super) fn topic(tick: u32, of: &Pick, mission: &Mission) -> Result<Self, String> {
        let Pick::Topic(name) = of else { return Err("no test player answers a question outside a talk".into()) };
        let labels = questions(mission).filter_map(|question| match question {
            Question::Topic(topic) => (topic.name == *name).then_some(&topic.ask.label),
            Question::Job(job) => (job.name == *name).then_some(&job.ask),
        });
        Ok(Self::one_of(tick, labels))
    }

    /// He takes the job whose brief he has read.
    pub(super) fn start(tick: u32, mission: &Mission) -> Self {
        Self::one_of(tick, jobs(mission).map(|job| &job.start.label))
    }

    /// He goes back from the brief to the questions.
    pub(super) fn back(tick: u32, mission: &Mission) -> Self {
        Self::one_of(tick, jobs(mission).map(|job| &job.back))
    }

    fn one_of<'a>(tick: u32, labels: impl Iterator<Item = &'a mission::Text>) -> Self {
        Self { labels: labels.map(|label| label.written().to_owned()).collect(), read: (0, tick), has_picked: false }
    }

    pub(super) fn goes_on(&mut self, tick: u32, player: Place, sees: &Acted) -> Now {
        let lines = sees.panel(player);
        let stands = Now::Goes(Decision::default());
        let is_new = lines.get(self.read.0..).is_some_and(|new| new.iter().any(|line| is_of_a_talk(line)));
        if is_new {
            // What he picked is answered, so whatever he picks next is not from the old rows.
            if self.has_picked {
                return Now::Done;
            }
            self.read = (lines.len(), tick);
        }
        let waits_ms = tick - self.read.1;
        if self.has_picked {
            return if waits_ms < LISTENS_MS { stands } else { Now::Fails("nothing comes of what he picked".into()) };
        }
        let Some(open) = Open::of(lines) else {
            return if waits_ms < LISTENS_MS { stands } else { Now::Fails("no talk is open".into()) };
        };
        if waits_ms < READS_MS {
            return stands;
        }
        self.read = (lines.len(), tick);
        if open.rows.is_empty() {
            return Now::Says(format!("P {} 0", open.talk));
        }
        let is_his = |row: &Row| row.can_be_picked && self.labels.iter().any(|label| label == row.label);
        let Some(row) = open.rows.iter().position(is_his) else {
            let rows: Vec<&str> = open.rows.iter().map(|row| row.label).collect();
            return Now::Fails(format!("he can pick none of {:?} from {rows:?}", self.labels));
        };
        self.has_picked = true;
        Now::Says(format!("P {} {}", open.talk, row + 1))
    }
}

fn questions(mission: &Mission) -> impl Iterator<Item = &Question> {
    mission.talks.values().flat_map(|talk| &talk.questions)
}

fn jobs(mission: &Mission) -> impl Iterator<Item = &mission::talk::Job> {
    questions(mission).filter_map(|question| match question {
        Question::Job(job) => Some(job),
        Question::Topic(_) => None,
    })
}
