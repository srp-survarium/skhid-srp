//! For tests: missions, written as an author writes them, and the match around their stories.

use crate::doors::DoorNow;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use mission::condition::Reading;
use mission::story::Happening;
use mission::shared::{BarkRule, Said, SaidBy};
use mission::words::{Alarm, Alert, Bark, Caption, Relation};
use mission::{Company, Drawn, Member, Mission, Name, Played, Seconds, Who};
use mission_content::{FileFault, GameData, compile, files};

use super::run::{Happened, Round, Run, WaveMen, World};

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
    ("shared/props.kdl", "prop drum target model=\"relay\"\n"),
    (
        "shared/motions.kdl",
        "work untie clip=\"untie\" round=5.0 base=crouch apart=0.5
gesture nod length=1.0
act bow clip=\"srp_nod\" length=4.0
act pick clip=\"srp_nod\" length=6.0 mark=2.0
",
    ),
    (
        "shared/difficulty.kdl",
        "difficulty normal {
    enemies skill=mid notice=1.0 startle=2 search=30 count=1.0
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
point far_shed x=500 y=0 z=0
point weir x=40 y=0 z=0 on-ground=#true
leaf x=5 y=0 z=2 shut=90 open=0 width=1 height=2 model=pale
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
area shed circle at=far_shed r=5
",
    ),
    (
        "maps/meadow/sites.kdl",
        "map \"meadow\"
site mill center=bridge {
    post door guard always=#true prio=40 at=bridge
    post stove guard always=#true prio=39 at=bridge
    radio at=tree
}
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

/// A rule that ends the mission, for a stage that only watches what happens in it: a stage with no way out is refused.
/// The shed is too far for anybody to be offered it.
pub const WAY_OUT: &str = "
    on use=far_shed prompt=\"Leave\" {
        win
    }";

/// The villagers beside the baker, in a story that has a plan for their fight.
const FIGHTERS: &str = "    character miller name=villager look=villager profile=man {\n        starts at=bridge\n    }\n    character carter name=villager look=villager profile=man {\n        starts at=bridge\n    }\n    character thatcher name=villager look=villager profile=man {\n        starts at=bridge\n    }";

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

/// What a mission here has of its own. A stage and a talk are a name and the lines of its block.
#[derive(Default)]
pub struct Bell<'a> {
    /// Lines of the mission's head.
    pub head: &'a str,
    pub tasks: &'a str,
    /// Lines of `things.kdl`.
    pub things: &'a str,
    pub stages: &'a [(&'a str, &'a str)],
    /// Side tracks, each a name and the lines of its block. The head says which run from the start.
    pub tracks: &'a [(&'a str, &'a str)],
    pub talk: Option<(&'a str, &'a str)>,
    /// A scene in the world.
    pub scene: Option<(&'a str, &'a str)>,
    /// A short scene with the camera.
    pub cutscene: Option<(&'a str, &'a str)>,
    /// A second short scene, beside that one.
    pub second: Option<(&'a str, &'a str)>,
    pub chapter: Option<Chapter<'a>>,
    /// The lines of `remarks.kdl`; none: the mission has no such file.
    pub remarks: &'a str,
    /// The fewest players and the most; None: one player.
    pub humans: Option<(u8, u8)>,
    /// Of the villagers, by its name, and the lines of its block.
    pub encounter: Option<(&'a str, &'a str)>,
    /// An ambush, whole, in an encounters' file of its own.
    pub ambush: &'a str,
    /// Lines of the shared motions beside the meadow's own.
    pub motions: &'a str,
}

/// A folder of stages: its name, the lines of its `chapter.kdl`, and which of the mission's stages are in it.
pub struct Chapter<'a> {
    pub name: &'a str,
    pub lines: &'a str,
    pub stages: &'a [&'a str],
}

impl Bell<'_> {
    pub fn compiled(&self) -> Mission {
        let mut texts: BTreeMap<String, String> = BTreeMap::new();
        let mut write = |path: &str, lines: &str| {
            texts.insert(path.to_owned(), format!("format 1\n{lines}\n"));
        };
        for (path, lines) in FILES {
            match (*path, self.encounter) {
                // A plan counts men, and the baker alone is no group that it can be about.
                ("bell/cast.kdl", Some(_)) => write(path, &lines.replacen("    character baker", &format!("{FIGHTERS}\n    character baker"), 1)),
                ("shared/motions.kdl", _) => write(path, &format!("{lines}{}", self.motions)),
                _ => write(path, lines),
            }
        }
        write("bell/mission.kdl", &self.head());
        write("bell/objectives.kdl", self.tasks);
        if !self.things.is_empty() {
            write("bell/things.kdl", self.things);
        }
        for (name, lines) in self.stages {
            let stage = format!("stage {name} {{{lines}\n}}");
            let folder = self.chapter.as_ref().filter(|chapter| chapter.stages.contains(name));
            let folder = folder.map(|chapter| format!("{}/", chapter.name)).unwrap_or_default();
            write(&format!("bell/stages/{folder}{name}.kdl"), &stage);
        }
        for (name, lines) in self.tracks {
            write(&format!("bell/tracks/{name}.kdl"), &format!("track {name} {{{lines}\n}}"));
        }
        if let Some(Chapter { name, lines, .. }) = &self.chapter {
            let chapter = format!("chapter {name} {{{lines}\n}}");
            write(&format!("bell/stages/{name}/chapter.kdl"), &chapter);
        }
        if let Some((name, lines)) = self.talk {
            let talk = format!("talk {name} with=baker {{{lines}\n}}");
            write(&format!("bell/talks/{name}.kdl"), &talk);
        }
        if let Some((name, lines)) = self.scene {
            write(&format!("bell/scenes/{name}.kdl"), &format!("scene {name} {{{lines}\n}}"));
        }
        for (name, lines) in self.cutscene.into_iter().chain(self.second) {
            write(&format!("bell/scenes/{name}.kdl"), &format!("cutscene {name} most=60 {{{lines}\n}}"));
        }
        if !self.remarks.is_empty() {
            write("bell/remarks.kdl", self.remarks);
        }
        if let Some((name, lines)) = self.encounter {
            let encounter = format!("encounter {name} group=villagers {{{lines}\n}}");
            write(&format!("bell/encounters/{name}.kdl"), &encounter);
        }
        if !self.ambush.is_empty() {
            write("bell/encounters/ambush.kdl", self.ambush);
        }
        let sources = files::read(&texts, "bell", &Game).unwrap_or_else(|faults| refuse(&faults));
        compile(&sources, &Game).unwrap_or_else(|faults| refuse(&faults))
    }

    fn head(&self) -> String {
        let stages: Vec<_> = self.stages.iter().map(|(name, _)| *name).collect();
        let (least, most) = self.humans.unwrap_or((1, 1));
        format!(
            "mission bell version=1 {{
    title \"The bell\"
    about \"Ring it.\"
    map \"meadow\"
    humans {least} {most}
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

/// The match as these stories see it: the baker and one player live, who are of one side.
#[derive(Default)]
pub struct Meadow {
    /// The areas where a player is.
    pub inside: Vec<Name>,
    pub ended: Vec<Played>,
    /// The man who holds each post.
    pub holders: BTreeMap<Name, usize>,
    /// The characters who are dead.
    pub dead: Vec<Name>,
    /// How many players are in the match, and how many of them stand.
    pub squad: (u8, u8),
    /// The groups that fight.
    pub fighting: Vec<Name>,
    /// How alert every group is (none: calm), and on how many men it counts.
    pub alert: Option<Alert>,
    pub counted: u8,
    /// How many of a group live beside the one that there always is, and how many of it are dead.
    pub mates: u8,
    pub fallen: u8,
    /// Who has the one thing that is carried.
    pub carrier: Option<Who>,
    /// Where the men of the waves stand.
    pub waves: BTreeMap<u16, WaveMen>,
    /// The doors that have been told of; every other stands shut.
    pub doors: BTreeMap<Name, DoorNow>,
}

impl World for Meadow {
    fn number(&self, reading: &Reading) -> f64 {
        match reading {
            Reading::HumansIn(area) => f64::from(u8::from(self.inside.contains(area))),
            Reading::Killed(Who::Character(name)) => f64::from(u8::from(self.dead.contains(name))),
            Reading::Alive(Company::Group(_)) => 1.0 + f64::from(self.mates),
            Reading::Killed(Who::Company(Company::Group(_))) => f64::from(self.fallen),
            Reading::Alive(Company::Side(_)) => 2.0,
            Reading::Counted(Member::Group(_)) => f64::from(self.counted),
            Reading::Humans => f64::from(self.squad.0),
            Reading::HumansStanding => f64::from(self.squad.1),
            other => panic!("no story here asks for {other:?}"),
        }
    }

    fn door(&self, door: &Name) -> DoorNow {
        self.doors.get(door).copied().unwrap_or_default()
    }

    fn alert(&self, group: &Name) -> Alert {
        if self.fighting.contains(group) {
            return Alert::Fighting;
        }
        self.alert.unwrap_or(Alert::Calm)
    }

    fn alarm(&self, _: &Name) -> Alarm {
        Alarm::Calm
    }

    fn relation(&self, _: &[Name; 2]) -> Relation {
        Relation::Neutral
    }

    fn holder(&self, post: &Name) -> Option<usize> {
        self.holders.get(post).copied()
    }

    fn is_so(&self, happening: &Happening) -> bool {
        match happening {
            Happening::Enter { area, who: Who::Humans } => self.inside.contains(area),
            Happening::Enter { .. } => false,
            Happening::Done(played) => self.ended.contains(played),
            Happening::Taken { by, .. } => self.carrier.is_some() && (by.is_none() || *by == self.carrier),
            Happening::Arrived { .. } | Happening::Destroyed(_) | Happening::Delivered { .. } => false,
            Happening::Killed(_) => panic!("the story asks by the reading"),
            Happening::Use { .. }
            | Happening::Seen(_)
            | Happening::Missing(_)
            | Happening::BodyFound(_)
            | Happening::Human(_)
            | Happening::Damaged(_)
            | Happening::Mended(_)
            | Happening::Tripped(_)
            | Happening::Dropped(_)
            | Happening::Shot(_)
            | Happening::Grenade(_)
            | Happening::Look { .. }
            | Happening::Pulled { .. }
            | Happening::Opened { .. }
            | Happening::Shouted { .. } => {
                panic!("{happening:?} does not last")
            }
            Happening::Found(_) | Happening::Sprung(_) | Happening::Thrown(_) | Happening::Spent(_) | Happening::Loses(_) | Happening::Does { .. } => panic!("{happening:?} is the story's to know"),
        }
    }

    fn wave(&self, wave: u16) -> WaveMen {
        self.waves.get(&wave).copied().unwrap_or_default()
    }
}

/// A mission under way in its meadow, and all that came of it so far.
pub struct Play {
    pub run: Run,
    pub world: Meadow,
    pub round: Round,
}

impl Play {
    pub fn of(bell: &Bell) -> Play {
        Play::begin(bell.compiled())
    }

    /// The same with these posts held, each by the man of this number.
    pub fn with_posts(bell: &Bell, held: impl IntoIterator<Item = (&'static str, usize)>) -> Play {
        let holders = held.into_iter().map(|(post, man)| (name(post), man)).collect();
        let world = Meadow { holders, ..Meadow::default() };
        Play::in_world(bell.compiled(), world)
    }

    pub fn begin(mission: Mission) -> Play {
        Play::in_world(mission, Meadow::default())
    }

    fn in_world(mission: Mission, world: Meadow) -> Play {
        let begun = Run::begin(drawn(mission), &world);
        let (run, round) = begun.unwrap_or_else(|why| panic!("{why}"));
        Play { run, world, round }
    }

    /// The story goes on to this second in rounds of a tenth, and nothing happens.
    pub fn wait_until(&mut self, second: u32) {
        let begins = self.run.state().time.as_millis() / 100 + 1;
        for tenth in begins..=u128::from(second * 10) {
            let now = Duration::from_millis(100) * u32::try_from(tenth).unwrap();
            self.round(now, Vec::new());
        }
    }

    /// At this second a player comes into the area and stays there.
    pub fn enter(&mut self, second: u32, area: &str) {
        let at = Duration::from_secs(second.into());
        self.world.inside.push(name(area));
        self.happens(at, Happening::Enter { area: name(area), who: Who::Humans });
    }

    pub fn happens(&mut self, at: Duration, what: Happening) {
        self.round(at, vec![Happened { at, what }]);
    }

    pub fn round(&mut self, now: Duration, happened: Vec<Happened>) {
        let came = self.run.round(now, happened, &self.world);
        self.round.append(came);
    }

    pub fn fact(&self, fact: &str) -> i64 {
        self.run.state().facts[&name(fact)]
    }

    pub fn timeline(&self) -> String {
        let lines = self.round.noted.iter().map(|entry| format!("{entry}\n"));
        lines.collect()
    }
}

/// What the villagers do in a fight, for [`Bell::encounter`]. A server takes it of the players' foes alone ([`with_a_foe`]).
pub const PLANS: &str = "
    task posts prio=1 {
        man site=mill
    }
    task out prio=3 while=\"alert(villagers) >= fighting and counted(villagers) >= 4\" {
        hold area=bank
    }
    task in prio=3 count=2 while=\"alert(villagers) >= fighting and counted(villagers) < 4\" {
        hold area=orchard
    }";

/// A mission from its beginning to its end: find the baker, ask him, ring the bell.
pub fn whole() -> Play {
    let walk = "
    goal find_baker marker=bridge
    on entered {
        timer waits 25
    }
    on timer=waits {
        hint \"He waits at the bridge.\"
        say baker \"Over here!\"
    }
    on enter=bank {
        goto ask
    }";
    let ask = "
    on entered {
        objective done find_baker
        talk chat
    }
    on use=baker again=0 {
        talk chat
    }
    on done=chat {
        goto ring
    }";
    let ring = "
    goal ring_it marker=baker
    on done=chat {
        say baker \"Mind the rope.\"
    }
    on use=bridge hold=2 prompt=\"Ring\" {
        say radio \"Well rung.\"
        win
    }";
    Play::of(&Bell {
        tasks: "objective find_baker order=1 {
    short \"The baker\"
    goal \"Find the baker.\"
}
objective ring_it order=2 {
    short \"The bell\"
    goal \"Ring the bell.\"
}",
        stages: &[("walk", walk), ("ask", ask), ("ring", ring)],
        talk: Some((
            "chat",
            "\n    greet {\n        say baker \"Ring it for me.\"\n    }\n    leave \"Yes.\"",
        )),
        ..Bell::default()
    })
}

/// The mission as a match of one player plays it at its first level: of each variant the first option is drawn.
pub fn drawn(mission: Mission) -> Arc<Drawn> {
    let level = mission.head.difficulties[0].clone();
    let mission = mission.for_match(&level, 1).unwrap();
    Arc::new(mission.draw(&mut |_, _| 0))
}

/// The baker's group is of the raiders, who are the players' enemies, and of these three things that one of it does the
/// players read the first of each man, the second of one for all, and nothing of the third.
pub fn with_a_foe(mut mission: Mission) -> Mission {
    let rule = |event, caption, one_of_group| BarkRule {
        event,
        by: SaidBy::Faction(name("loners")),
        said: Said::Texts(Vec::new()),
        caption,
        cooldown: Seconds(20.0),
        one_of_group,
    };
    mission.shared.barks = vec![
        rule(Bark::Suspicious, Caption::Noticed, false),
        rule(Bark::SawYou, Caption::Alarm, true),
        rule(Bark::ManDown, Caption::Nothing, true),
        rule(Bark::CallsHelp, Caption::CallingHelp, false),
    ];
    mission.cast.sides.insert(name("raiders"));
    let group = mission.cast.groups.get_mut(&name("villagers"));
    group.expect("the villagers").side = name("raiders");
    mission
}

pub fn name(word: &str) -> Name {
    Name::new(word).unwrap()
}
