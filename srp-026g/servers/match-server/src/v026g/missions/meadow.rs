//! For tests: missions, written as an author writes them, and the match around their stories.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use mission::condition::Reading;
use mission::story::Happening;
use mission::words::{Alarm, Alert, Relation};
use mission::{Drawn, Mission, Name};
use mission_content::{FileFault, GameData, compile, files};

use super::run::{Happened, Round, Run, World};

/// What every mission here is made of, beside what it has of its own.
const FILES: &[(&str, &str)] = &[
    (
        "shared/factions.kdl",
        "faction loners emblem=\"loner\" dress=\"loner\"\n",
    ),
    (
        "shared/looks.kdl",
        "name villager \"Villager\" faction=loners
look villager faction=loners role=camper wears=\"Pack-01\"
",
    ),
    ("shared/profiles.kdl", "profile man {\n}\n"),
    (
        "shared/difficulty.kdl",
        "difficulty normal {
    enemies skill=mid notice=1.0 count=1.0
    humans respawn=10
}
",
    ),
    (
        "maps/meadow/points.kdl",
        "map \"meadow\"
project \"valley/day\"
point tree x=0 y=0 z=0
point bridge x=5 y=0 z=0
respawn-group meadow_start {
    tree
}
",
    ),
    (
        "maps/meadow/areas.kdl",
        "map \"meadow\"
area bank circle at=bridge r=5
area orchard circle at=tree r=5
",
    ),
    (
        "bell/cast.kdl",
        "side locals with-players=#true
group villagers side=locals {
    character baker name=villager look=villager profile=man {
        starts at=bridge
    }
}
",
    ),
];

/// The game has whatever these missions name.
struct Game;

impl GameData for Game {
    fn has(&self, _: &str, _: &str) -> bool {
        true
    }

    fn width(&self, _: char) -> Option<u32> {
        Some(1024)
    }
}

/// What a mission here has of its own. A stage is a name and the lines of its block.
#[derive(Default)]
pub struct Bell<'a> {
    /// Lines of the mission's head.
    pub head: &'a str,
    pub tasks: &'a str,
    pub stages: &'a [(&'a str, &'a str)],
}

impl Bell<'_> {
    pub fn compiled(&self) -> Mission {
        let mut texts: BTreeMap<String, String> = BTreeMap::new();
        let mut write = |path: &str, lines: &str| {
            texts.insert(path.to_owned(), format!("format 1\n{lines}\n"));
        };
        for (path, lines) in FILES {
            write(path, lines);
        }
        write("bell/mission.kdl", &self.head());
        write("bell/objectives.kdl", self.tasks);
        for (name, lines) in self.stages {
            let stage = format!("stage {name} {{{lines}\n}}");
            write(&format!("bell/stages/{name}.kdl"), &stage);
        }
        let sources = files::read(&texts, "bell", &Game).unwrap_or_else(|faults| refuse(&faults));
        compile(&sources, &Game).unwrap_or_else(|faults| refuse(&faults))
    }

    fn head(&self) -> String {
        let stages: Vec<_> = self.stages.iter().map(|(name, _)| *name).collect();
        format!(
            "mission bell version=1 {{
    title \"The bell\"
    about \"Ring it.\"
    map \"meadow\"
    humans 1 1
    time-limit 600
    restarts 0
    start at=meadow_start
    difficulties normal
    {}
    stages {}
}}",
            self.head,
            stages.join(" ")
        )
    }
}

fn refuse(faults: &[FileFault]) -> ! {
    let lines: Vec<_> = faults.iter().map(ToString::to_string).collect();
    panic!("{}", lines.join("\n"))
}

/// The match as these stories see it: nothing in it is so.
pub struct Meadow;

impl World for Meadow {
    fn number(&self, _: &Reading) -> f64 {
        0.0
    }

    fn alert(&self, _: &Name) -> Alert {
        Alert::Calm
    }

    fn alarm(&self, _: &Name) -> Alarm {
        Alarm::Calm
    }

    fn relation(&self, _: &[Name; 2]) -> Relation {
        Relation::Neutral
    }

    fn answer(&self, _: &Name) -> Option<Name> {
        None
    }
}

/// A mission under way in its meadow, and all that came of it so far.
pub struct Play {
    pub run: Run,
    pub round: Round,
}

impl Play {
    pub fn of(bell: &Bell) -> Play {
        let begun = Run::begin(drawn(bell.compiled()), name("normal"), &Meadow);
        let (run, round) = begun.unwrap_or_else(|why| panic!("{why}"));
        Play { run, round }
    }

    /// The story goes on to this second in rounds of a tenth, and nothing happens.
    pub fn wait_until(&mut self, second: u32) {
        let begins = self.run.state().time.as_millis() / 100 + 1;
        for tenth in begins..=u128::from(second * 10) {
            let now = Duration::from_millis(100) * u32::try_from(tenth).unwrap();
            self.round(now, Vec::new());
        }
    }

    /// At this second a player comes into the area.
    pub fn enter(&mut self, second: u32, area: &str) {
        let at = Duration::from_secs(second.into());
        self.happens(at, Happening::Enter(name(area)));
    }

    pub fn happens(&mut self, at: Duration, what: Happening) {
        self.round(at, vec![Happened { at, what }]);
    }

    pub fn round(&mut self, now: Duration, happened: Vec<Happened>) {
        let came = self.run.round(now, happened, &Meadow);
        self.round.deeds.extend(came.deeds);
        self.round.noted.extend(came.noted);
    }

    pub fn fact(&self, fact: &str) -> i64 {
        self.run.state().facts[&name(fact)]
    }

    pub fn timeline(&self) -> String {
        let lines = self.round.noted.iter().map(|entry| format!("{entry}\n"));
        lines.collect()
    }
}

/// The mission as a match plays it: of each variant the first option is drawn.
pub fn drawn(mission: Mission) -> Arc<Drawn> {
    Arc::new(mission.draw(&mut |_| 0))
}

pub fn name(word: &str) -> Name {
    Name::new(word).unwrap()
}
