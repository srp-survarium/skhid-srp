//! How many men the groups of a mission have in its largest match: the most players, the level with the most enemies, and
//! every wave that comes; and how many of them stand there at the start of its smallest one. The match's own sum counts them.

use std::collections::{BTreeMap, BTreeSet};

use mission::cast::Standing;
use mission::{Cast, Name, men_of_line};

use crate::files::Sources;
use crate::forms::StepKind;
use crate::read::{Given, Mention};
use crate::shared;

/// A group or a side that the director keeps feeding has no most.
#[derive(Default)]
pub(crate) struct Men {
    /// By group: the men with a body from the start.
    pub at_start: BTreeMap<String, i64>,
    /// The same in the smallest match: the fewest players, the level with the fewest enemies.
    pub fewest_at_start: BTreeMap<String, i64>,
    /// By group, by side and by alias: the most that will ever be.
    most: BTreeMap<String, i64>,
    /// Everybody.
    everybody: Option<i64>,
}

impl Men {
    pub fn most(&self, name: &str) -> Option<i64> {
        self.most.get(name).copied()
    }

    pub fn everybody(&self) -> Option<i64> {
        self.everybody
    }

    /// Read from the files' lines, so it can be asked of a mission that other rules refuse.
    pub fn of(sources: &Sources) -> Men {
        let Some(cast) = sides(sources) else {
            return Men::default();
        };
        let levels = shared::difficulties(&mut sources.definitions());
        let head = sources.head();
        let players = u8::try_from(head.humans.most).unwrap_or(u8::MAX);
        let offered = head.difficulties.iter();
        let factors = offered
            .filter_map(|level| levels.get(level))
            .map(|level| level.count);
        let factor = factors.clone().fold(0.0, f64::max);
        let least_factor = factors.reduce(f64::min).unwrap_or(1.0);
        let fewest_players = u8::try_from(head.humans.least).unwrap_or(u8::MAX);
        let foes = cast.foes();
        let waves = waves(sources);
        let pressed = pressed(sources);
        let mut men = Men::default();
        let mut groups = BTreeMap::new();
        for (_, group) in sources.groups() {
            let name = group.one::<Name>("id").to_string();
            let side: Name = group.one("side");
            let [factor, least_factor] = [factor, least_factor]
                .map(|factor| if foes.contains(&side) { factor } else { 1.0 });
            let count = |count, per_player| men_of_line(count, per_player, players, factor);
            let fewest =
                |count, per_player| men_of_line(count, per_player, fewest_players, least_factor);
            let (mut at_start, mut fewest_at_start, mut all) = (0, 0, 0);
            for line in group.block().in_order(&["character", "characters"]) {
                if line.word() == "characters" {
                    let (written, per_player) = (line.one("n"), line.at_most_one("per-player"));
                    let n = count(written, per_player);
                    at_start += n;
                    fewest_at_start += fewest(written, per_player);
                    all += n;
                } else {
                    let starts = line.block().at_most_once("starts");
                    let has_body = starts.and_then(|starts| starts.at_most_one("body"));
                    let now = i64::from(has_body.unwrap_or(true));
                    at_start += now;
                    fewest_at_start += now;
                    all += 1;
                }
            }
            for wave in waves.iter().filter(|wave| wave.group == name) {
                all += count(wave.count, wave.per_player) * wave.times;
            }
            men.at_start.insert(name.clone(), at_start);
            men.fewest_at_start.insert(name.clone(), fewest_at_start);
            let most = (!pressed.contains(&name)).then_some(all);
            groups.insert(name, (side.to_string(), most));
        }
        men.add(&groups, &cast, i64::from(players));
        men.name_aliases(sources);
        men
    }

    /// The players are on their own side, as the match counts it.
    fn add(&mut self, groups: &BTreeMap<String, (String, Option<i64>)>, cast: &Cast, players: i64) {
        for (name, (_, most)) in groups {
            self.most.extend(most.map(|most| (name.clone(), most)));
        }
        for side in &cast.sides {
            let own = groups.values().filter(|(own, _)| own == side.as_str());
            let total: Option<i64> = own.map(|(_, most)| *most).sum();
            let with = if *side == cast.players { players } else { 0 };
            self.most
                .extend(total.map(|total| (side.to_string(), total + with)));
        }
        self.everybody = groups.values().map(|(_, most)| *most).sum();
    }

    /// An alias has as many as the most of what it can stand for.
    fn name_aliases(&mut self, sources: &Sources) {
        let mut stands: BTreeMap<String, Vec<Option<i64>>> = BTreeMap::new();
        for variant in &sources.head().variants {
            for alias in variant.options.iter().flat_map(|option| &option.aliases) {
                let most = self.most(alias.names.as_str());
                stands.entry(alias.name.to_string()).or_default().push(most);
            }
        }
        for (name, most) in stands {
            let most: Option<Vec<i64>> = most.into_iter().collect();
            if let Some(most) = most.and_then(|most| most.into_iter().max()) {
                self.most.insert(name, most);
            }
        }
    }
}

/// The cast without its people: which sides there are, and how they stand to each other. None: no side is the
/// players' own, which another rule tells.
pub(super) fn sides(sources: &Sources) -> Option<Cast> {
    let mut sides = BTreeSet::new();
    let mut players = None;
    for (_, side) in sources.lines_of("cast", "side") {
        let name: Name = side.one("id");
        if side.flag("with-players") {
            players = Some(name.clone());
        }
        sides.insert(name);
    }
    let relations = sources.lines_of("cast", "relation");
    let relations = relations.map(|(_, line)| Standing {
        sides: [line.one("a"), line.one("b")],
        relation: line.one("kind"),
    });
    Some(Cast {
        players: players?,
        sides,
        relations: relations.collect(),
        roll_calls: Vec::new(),
        joined: BTreeMap::new(),
        groups: BTreeMap::new(),
    })
}

struct Wave {
    group: String,
    count: i64,
    per_player: Option<f64>,
    times: i64,
}

fn waves(sources: &Sources) -> Vec<Wave> {
    let mut waves = Vec::new();
    for_each_step(sources, StepKind::Wave, |line| {
        let Mention(group) = line.one("g");
        waves.push(Wave {
            group,
            count: line.one("count"),
            per_player: line.at_most_one("per-player"),
            times: line.at_most_one("times").unwrap_or(1),
        });
    });
    waves
}

/// The groups that the director keeps a number of in the fight.
fn pressed(sources: &Sources) -> Vec<String> {
    let mut groups = Vec::new();
    for_each_step(sources, StepKind::Pressure, |line| {
        let Mention(group) = line.one("g");
        groups.push(group);
    });
    groups
}

fn for_each_step(sources: &Sources, kind: StepKind, mut each: impl FnMut(Given)) {
    for file in sources.own_files() {
        let lines = file.checked.lines().deep().into_iter();
        for line in lines.filter(|line| line.step() == Some(kind)) {
            each(line);
        }
    }
}
