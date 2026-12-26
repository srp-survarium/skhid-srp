//! What a compiled mission asks of its match that this server has nobody for yet. Such a mission is refused as the server starts:
//! its story would wait for ever for something that never comes, or go on by an answer that nobody gave. What only makes its
//! people a little other than their author wants is told in the log.
//!
//! This is the one list of both. Whoever builds a missing piece takes its line out.

#![forbid(unsafe_code)]

use std::fmt;

use mission::condition::{Condition, Quantity, Reading};
use mission::encounter::Encounter;
use mission::map::{Leg, Route, Stop};
use mission::shared::Said;
use mission::story::{Deed, Event, Led, Order, Rule, Step};
use mission::talk::Question;
use mission::words::{Gun, OnFight, Rest};
use mission_rule::{SoundKind, VoiceKind};
use mission_run::speech::speaker_named;
use mission::{DeadEnd, Mission, Name, Who};
use mission_rule::Track;

use super::motions::{act_row, gesture_row, pair_act, pose_row, why_unshown};
use crate::v026g::bots::Ground;

/// Something that a mission asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unmet {
    asks: Asks,
    /// The language's word for it.
    word: &'static str,
}

/// What of the mission asks for it.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Asks {
    Character(Name),
    Pastime(Name),
    Stop {
        route: Name,
        at: Name,
    },
    Talk(Name),
    Scene(Name),
    Cutscene(Name),
    Encounter(Name),
    Remark(Name),
    Clock(Name),
    Rule {
        layer: Layer,
        /// Where it begins in the file of its layer.
        line: u32,
    },
}

/// Where rules stand.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Layer {
    Stage(Name),
    Chapter(Name),
    Track(Name),
}

/// The first thing that nobody here answers or does.
pub(super) fn first_unmet(mission: &Mission) -> Option<Unmet> {
    in_cast(mission)
        .or_else(|| in_pastimes(mission))
        .or_else(|| in_routes(mission))
        .or_else(|| in_layers(mission))
        .or_else(|| in_clocks(mission))
        .or_else(|| in_talks(mission))
        .or_else(|| in_scenes(mission))
        .or_else(|| in_cutscenes(mission))
        .or_else(|| in_encounters(mission))
        .or_else(|| in_remarks(mission))
}

/// How calm men are to hold themselves at a pastime. The checker refuses the same with its file and line, but for a clip
/// that the game's list lacks.
fn in_pastimes(mission: &Mission) -> Option<Unmet> {
    mission.shared.pastimes.iter().find_map(|(name, pastime)| {
        let each = pastime.each.as_ref()?;
        let word = in_calm_bearing(mission, &each.pose, each.gun, each.holding.as_ref())?;
        Some(Unmet { asks: Asks::Pastime(name.clone()), word })
    })
}

fn in_calm_bearing(mission: &Mission, pose: &Name, gun: Option<Gun>, holding: Option<&Name>) -> Option<&'static str> {
    // With no gun to be seen on him a man takes no part in his group's alarm: not a thing for a calm man to do by himself.
    if gun == Some(Gun::Hidden) {
        return Some("gun=hidden");
    }
    // A seat has a row of its own, without the thing.
    let is_sat = mission.shared.motions.poses.values().any(|of| of.on == Some(Rest::Seat) && of.stands_for.as_ref() == Some(pose));
    if holding.is_some() && is_sat {
        return Some("holding=<a thing in a pose that a man takes on a seat>");
    }
    why_unshown(&mission.shared, Some(pose), gun, holding)
}

/// Where a man's gun is at a stop of a route. At one where he keeps it ready he is not shown calm, and makes no motion.
fn in_routes(mission: &Mission) -> Option<Unmet> {
    mission.map.routes.iter().find_map(|(route, of)| {
        stops_of(of).find_map(|stop| {
            let word = match stop.gun? {
                Gun::Down => return None,
                Gun::Ready if stop.act.is_some() || stop.meet => "gun=ready <at a stop with do= or meet=>",
                Gun::Ready => return None,
                Gun::Up => "gun=up",
                Gun::Hidden => "gun=hidden",
            };
            Some(Unmet { asks: Asks::Stop { route: route.clone(), at: stop.at.clone() }, word })
        })
    })
}

/// What a clock runs while is asked as a rule's condition is.
fn in_clocks(mission: &Mission) -> Option<Unmet> {
    mission.clocks.iter().find_map(|(name, runs)| {
        let word = in_condition(&runs.condition)?;
        let asks = Asks::Clock(name.clone());
        Some(Unmet { asks, word })
    })
}

/// A remark waits as a rule does, and asks as one.
fn in_remarks(mission: &Mission) -> Option<Unmet> {
    mission.remarks.iter().find_map(|(name, remark)| {
        let word = in_event(&remark.on).or_else(|| remark.only_if.as_ref().and_then(in_condition))?;
        let asks = Asks::Remark(name.clone());
        Some(Unmet { asks, word })
    })
}

/// The steps of a talk are taken as those of a rule are, and ask for the same.
fn in_talks(mission: &Mission) -> Option<Unmet> {
    mission.talks.iter().find_map(|(name, talk)| {
        let questions = talk.questions.iter().map(|question| match question {
            Question::Topic(topic) => &topic.ask.steps,
            Question::Job(job) => &job.start.steps,
        });
        let mut steps = [&talk.greet, &talk.leave.steps, &talk.cleanup]
            .into_iter()
            .chain(questions)
            .flatten();
        let conditions = talk.questions.iter().filter_map(Question::only_if);
        let word = steps
            .find_map(|step| in_step(mission, step))
            .or_else(|| conditions.into_iter().find_map(in_condition))?;
        let asks = Asks::Talk(name.clone());
        Some(Unmet { asks, word })
    })
}

/// So are the steps of a scene.
fn in_scenes(mission: &Mission) -> Option<Unmet> {
    mission.scenes.iter().find_map(|(name, scene)| {
        let word = in_steps(mission, &scene.steps).or_else(|| in_steps(mission, &scene.cleanup))?;
        let asks = Asks::Scene(name.clone());
        Some(Unmet { asks, word })
    })
}

/// And those of the short scenes.
fn in_cutscenes(mission: &Mission) -> Option<Unmet> {
    mission.cutscenes.iter().find_map(|(name, cutscene)| {
        let shots = cutscene.filmed().flat_map(|shot| &shot.steps);
        let mut steps = shots.chain(&cutscene.captions_only);
        let word = steps.find_map(|step| {
            let mut found = None;
            Step::walk(std::slice::from_ref(step), &mut |step| found = found.or_else(|| in_step(mission, step)));
            found
        })?;
        let asks = Asks::Cutscene(name.clone());
        Some(Unmet { asks, word })
    })
}

fn in_cast(mission: &Mission) -> Option<Unmet> {
    let men = mission.cast.men().into_iter();
    let mut characters = men.filter_map(|man| man.character);
    characters.find_map(|character| {
        let of_start = character.starts.as_ref().and_then(|start| why_unshown(&mission.shared, start.pose.as_ref(), start.gun, None));
        let of_death = || match character.needed.as_ref()? {
            DeadEnd::Fail(_) | DeadEnd::Restart(_) => None,
            DeadEnd::Stage(_) => Some("if-dead=<stage>"),
        };
        let word = of_start.or_else(of_death)?;
        let asks = Asks::Character(character.name.clone());
        Some(Unmet { asks, word })
    })
}

/// The rules of the chapters, the stages and the tracks.
fn in_layers(mission: &Mission) -> Option<Unmet> {
    let chapters = mission.chapters.iter();
    let chapters = chapters.map(|(name, chapter)| (Layer::Chapter(name.clone()), &chapter.rules));
    let stages = mission.stages.iter();
    let stages = stages.map(|(name, stage)| (Layer::Stage(name.clone()), &stage.rules));
    let tracks = mission.tracks.iter();
    let tracks = tracks.map(|(name, track)| (Layer::Track(name.clone()), &track.rules));
    chapters.chain(stages).chain(tracks).find_map(|(layer, rules)| {
        rules.iter().find_map(|rule| {
            let word = in_rule(mission, rule)?;
            let asks = Asks::Rule { layer: layer.clone(), line: rule.line };
            Some(Unmet { asks, word })
        })
    })
}

fn in_encounters(mission: &Mission) -> Option<Unmet> {
    mission.encounters.iter().find_map(|(name, encounter)| {
        let word = in_encounter(mission, encounter)?;
        Some(Unmet { asks: Asks::Encounter(name.clone()), word })
    })
}

/// The players' friends fight as the players do, and have no plan of their own.
fn in_encounter(mission: &Mission, encounter: &Encounter) -> Option<&'static str> {
    let of_friends = mission.cast.groups.iter().any(|(name, group)| {
        let is_it = *name == encounter.group || can_be_drawn_as(mission, &encounter.group, name);
        is_it && group.side == mission.cast.players
    });
    if of_friends {
        return Some("a group on the players' side");
    }
    let of_broken = encounter.broken.as_ref().and_then(|broken| in_condition(&broken.when));
    if of_broken.is_some() {
        return of_broken;
    }
    encounter.tasks.iter().find_map(|task| {
        let in_task = task.only_while.as_ref().and_then(in_condition);
        in_task.or_else(|| in_task_order(mission, &task.order)).or_else(|| in_steps(mission, &task.done))
    })
}

/// Of a group on watch.
fn in_task_order(mission: &Mission, order: &Order) -> Option<&'static str> {
    match order {
        Order::Man(_) | Order::CallHelp { .. } => None,
        Order::Hold(_) | Order::Attack(_) | Order::AttackThem { .. } => in_order(mission, order),
        Order::Stay { .. } => Some("stay"),
        Order::Follow { .. } => Some("follow"),
        Order::Walk { .. } => Some("walk"),
        Order::Wreck { .. } => Some("wreck"),
        Order::Carry { .. } => Some("carry"),
        Order::Ambush(_) => Some("ambush"),
        Order::Hunt(_) => Some("hunt"),
    }
}

fn in_rule(mission: &Mission, rule: &Rule) -> Option<&'static str> {
    in_event(&rule.on)
        .or_else(|| rule.only_if.as_ref().and_then(in_condition))
        .or_else(|| in_steps(mission, &rule.steps))
}

fn in_event(event: &Event) -> Option<&'static str> {
    match event {
        Event::When(condition) => in_condition(condition),
        // The match tells of everything that happens.
        Event::Happening(_) | Event::Entered | Event::Timer(_) | Event::NoProgress(_) => None,
    }
}

fn in_condition(condition: &Condition) -> Option<&'static str> {
    match condition {
        Condition::All(parts) | Condition::Any(parts) => parts.iter().find_map(in_condition),
        Condition::Not(part) => in_condition(part),
        Condition::Numbers { left, is: _, right } => {
            [left, right].into_iter().find_map(in_quantity)
        }
        // The story keeps the answers itself.
        Condition::Answered { .. }
        | Condition::Alert { .. }
        | Condition::Alarm { .. }
        | Condition::Relation { .. }
        | Condition::Drawn { .. }
        | Condition::Difficulty(_) => None,
    }
}

fn in_quantity(quantity: &Quantity) -> Option<&'static str> {
    match quantity {
        Quantity::Reading(reading) => in_reading(reading),
        Quantity::Number(_)
        | Quantity::Fact(_)
        | Quantity::Done(_)
        | Quantity::Failed(_)
        | Quantity::RestartsUsed => None,
    }
}

fn in_reading(reading: &Reading) -> Option<&'static str> {
    match reading {
        Reading::Alive(_)
        | Reading::Counted(_)
        | Reading::Killed(_)
        | Reading::Left(_)
        | Reading::Humans
        | Reading::HumansIn(_)
        | Reading::HumansStanding
        | Reading::HumansDown
        | Reading::FoesIn(_)
        | Reading::Health(_)
        | Reading::Radio(_)
        | Reading::Found(_)
        | Reading::Thrown(_)
        | Reading::Stashes
        | Reading::Sees { .. }
        | Reading::Near(..)
        | Reading::Waiting(_)
        | Reading::Asked(_)
        | Reading::Carried(_)
        | Reading::HeldBy { .. }
        | Reading::Delivered(_)
        | Reading::Open(_) => None,
        Reading::Armed(_) => Some("armed"),
        // The story keeps them.
        Reading::Lives(_) | Reading::There(_) => None,
    }
}

/// The first of these steps, or of those behind their "if"s, that nobody here does.
fn in_steps(mission: &Mission, steps: &[Step]) -> Option<&'static str> {
    let mut found = None;
    Step::walk(steps, &mut |step| found = found.or_else(|| in_step(mission, step)));
    found
}

/// What this one step asks itself: the sides of an "if" are steps of their own.
fn in_step(mission: &Mission, step: &Step) -> Option<&'static str> {
    let deed = match step {
        Step::Deed(deed) => deed,
        Step::If { only_if, .. } => return in_condition(only_if),
        Step::Checkpoint { .. }
        | Step::Goto(_)
        | Step::Win
        | Step::Fail(_)
        | Step::Set { .. }
        | Step::Add { .. }
        | Step::Timer { .. }
        | Step::Cancel(_)
        | Step::Objective { .. }
        | Step::Mark { .. }
        | Step::Unmark(_)
        | Step::Reveal { .. }
        | Step::CutRadio(_)
        | Step::Treat { .. }
        | Step::Relation { .. }
        | Step::Track { .. }
        | Step::Encounter(_)
        | Step::Switch { .. }
        // The panels ask it and the story waits: nobody in the match does anything.
        | Step::Ready(_)
        // The story's own: the walk goes through a `do` and a choice's answers, and a scene's steps are looked at with the scenes.
        | Step::Sequence(_)
        | Step::Wait(_)
        | Step::Go { .. }
        | Step::Play(_)
        | Step::Show(_)
        | Step::Beside { .. }
        | Step::Ask(_) => return None,
    };
    match deed {
        Deed::Hint(_) | Deed::Say { .. } | Deed::Talk(_) | Deed::Bring { .. } | Deed::Teleport { .. } | Deed::Blast { .. } => None,
        Deed::Sound { name, at: _ } | Deed::SoundOff { name, at: _ } => SoundKind::named(name.as_str()).is_none().then_some("a sound that no game plays"),
        Deed::Gesture { .. } | Deed::Face { .. } | Deed::Pastime { .. } | Deed::PastimeFree(_) => None,
        // An act without a clip is one that the game makes of itself, and nobody here commands those.
        Deed::Act { act, .. } => {
            let clip = mission.shared.motions.acts.get(act).and_then(|act| act.clip.as_ref());
            if clip.is_none() {
                return Some("act <one without a clip>");
            }
            let into = mission.shared.motions.acts.get(act).and_then(|act| act.to.as_ref());
            why_unshown(&mission.shared, into, None, None)
        }
        Deed::Pose { who: _, bearing } => why_unshown(&mission.shared, Some(&bearing.pose), bearing.gun, bearing.holding.as_ref()),
        Deed::Wave { order, .. } => order.as_ref().and_then(|order| in_order(mission, order)),
        Deed::Order { who: _, order } => in_order(mission, order),
        Deed::Release(_) | Deed::Dismiss(_) | Deed::EndFight | Deed::Go { .. } | Deed::Door { .. } | Deed::MusicOff { .. } | Deed::Light { .. } => None,
        Deed::NightVision(_) | Deed::Goggles(_) | Deed::Wear { .. } => None,
        Deed::Spring(_) => None,
        Deed::Pair(pairing) => {
            let act = pair_act(&mission.shared.motions, pairing.motion.as_ref(), pairing.thing.as_ref());
            act.is_none().then_some("pair <without clips that show its thing>")
        }
        Deed::Music { track, fade: _ } => Track::named(track.as_str()).is_none().then_some("a track that no game has"),
    }
}

/// A man walks by himself, or goes with the players or before them, and with nobody else yet.
fn in_order(mission: &Mission, order: &Order) -> Option<&'static str> {
    match order {
        Order::Stay { at: _, pose } => why_unshown(&mission.shared, pose.as_ref(), None, None),
        Order::Carry { .. } | Order::Follow { who: Who::Humans, .. } => None,
        Order::Follow { who: Who::Character(_) | Who::Company(_), .. } => Some("follow <who is no player>"),
        Order::Walk { led: Some(Led { who: Who::Character(_) | Who::Company(_), .. }), .. } => Some("walk with=<who is no player>"),
        Order::Walk { led: None | Some(Led { who: Who::Humans, .. }), .. } => None,
        Order::Hold(area) => has_no_floor(mission, area).then_some("hold <an area without a point in it>"),
        Order::Attack(area) | Order::AttackThem { area: Some(area), .. } => has_no_floor(mission, area).then_some("attack <an area without a point in it>"),
        Order::AttackThem { area: None, .. } => None,
        Order::Man(_) => Some("man"),
        Order::CallHelp { .. } => Some("call-help"),
        // The checker lets a mission hunt the carrier only of the thing that it carries.
        Order::Wreck { .. } | Order::Hunt(_) => None,
        Order::Ambush(ambush) => {
            let kill = &mission.ambushes[ambush].kill;
            has_no_floor(mission, kill).then_some("ambush <whose killing area has no point in it>")
        }
    }
}

/// Whether the area of this name, or one that the name can be drawn as, has no point of the map in it: nobody knows how high its floor is.
fn has_no_floor(mission: &Mission, name: &Name) -> bool {
    let mut areas = mission.map.areas.keys().filter(|area| *area == name || can_be_drawn_as(mission, name, area));
    areas.any(|area| Ground::of(&mission.map, area).is_none())
}

/// Whether some option has this alias stand for the `thing`.
fn can_be_drawn_as(mission: &Mission, alias: &Name, thing: &Name) -> bool {
    let options = mission.head.variants.iter().flat_map(|variant| &variant.options);
    let mut aliases = options.flat_map(|option| &option.aliases);
    aliases.any(|own| own.name == *alias && own.names == *thing)
}

/// What the mission says of its people, their sites and its levels that changes nothing yet: its story goes on without it.
pub(super) fn without_effect(mission: &Mission) -> Vec<&'static str> {
    let said = [
        (lacks_calm_clips(mission), "a pose, gesture or small act of a pastime or a stop for which the game has no clip"),
        (has_unrecorded_lines(mission), "a voice or a kind of take that nobody has recorded"),
        (talks_of_a_fight(mission), "the talks' `on-fight`"),
    ];
    let said = said.into_iter().filter(|(is_said, _)| *is_said);
    said.map(|(_, what)| what).collect()
}

fn stops_of(route: &Route) -> impl Iterator<Item = &Stop> {
    route.way.iter().flat_map(|leg| match leg {
        Leg::Stop(stop) => vec![stop],
        Leg::Fork(ways) => ways.values().flatten().collect(),
    })
}

/// Whether something that calm men are to do by themselves shows nothing: the game has no clip for it.
fn lacks_calm_clips(mission: &Mission) -> bool {
    let motions = &mission.shared.motions;
    let pastimes = || mission.shared.pastimes.values();
    let mut poses = pastimes().filter_map(|pastime| pastime.each.as_ref()).map(|bearing| &bearing.pose);
    let mut gestures = pastimes().filter_map(|pastime| pastime.talk.as_ref()?.gesture.as_ref());
    let stops = mission.map.routes.values().flat_map(stops_of);
    let mut acts = pastimes().flat_map(|pastime| &pastime.acts).map(|small| &small.act).chain(stops.filter_map(|stop| stop.act.as_ref()));
    // The two stances are the game's own.
    poses.any(|pose| motions.poses[pose].clip.is_some() && pose_row(motions, pose.as_str()).is_none())
        || gestures.any(|gesture| gesture_row(motions, gesture.as_str()).is_none())
        || acts.any(|act| act_row(motions, act.as_str()).is_none())
}

/// Whether a faction speaks in a voice that nobody has recorded, or a short line names a kind of take that there is not.
fn has_unrecorded_lines(mission: &Mission) -> bool {
    let shared = &mission.shared;
    let mut voices = shared.factions.values().filter_map(|faction| faction.voice.as_deref());
    let mut takes = shared.barks.iter().filter_map(|rule| match &rule.said {
        Said::Take(take) => Some(take),
        Said::Texts(_) => None,
    });
    voices.any(|voice| speaker_named(voice).is_none()) || takes.any(|take| VoiceKind::named(take).is_none())
}

/// Whether a talk says that a fight stops it or holds it: nobody here sees a fight begin, and the talk goes on.
fn talks_of_a_fight(mission: &Mission) -> bool {
    let mut fights = mission.talks.values().filter_map(|talk| talk.on_fight.as_ref());
    fights.any(|fight| fight.does != OnFight::Ignore)
}

impl fmt::Display for Layer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Layer::Stage(name) => write!(f, "stage '{name}'"),
            Layer::Chapter(name) => write!(f, "chapter '{name}'"),
            Layer::Track(name) => write!(f, "track '{name}'"),
        }
    }
}

impl fmt::Display for Unmet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Unmet { asks, word } = self;
        match asks {
            Asks::Character(name) => write!(f, "its character '{name}' asks for `{word}`")?,
            Asks::Pastime(name) => write!(f, "its pastime '{name}' asks for `{word}`")?,
            Asks::Stop { route, at } => write!(f, "its route '{route}' asks for `{word}` at the stop '{at}'")?,
            Asks::Remark(name) => write!(f, "its remark '{name}' asks for `{word}`")?,
            Asks::Clock(name) => write!(f, "its clock '{name}' asks for `{word}`")?,
            Asks::Talk(name) => write!(f, "its talk '{name}' asks for `{word}`")?,
            Asks::Scene(name) => write!(f, "its scene '{name}' asks for `{word}`")?,
            Asks::Cutscene(name) => write!(f, "its short scene '{name}' asks for `{word}`")?,
            Asks::Encounter(name) => write!(f, "its encounter '{name}' asks for `{word}`")?,
            Asks::Rule { layer, line } => write!(f, "its {layer} asks for `{word}` at line {line}")?,
        }
        f.write_str(", and this server has nobody for it yet")
    }
}

#[cfg(test)]
mod tests {
    use mission::condition::Comparison;
    use mission::encounter::Broken;
    use mission::shared::{BarkRule, Faction, SaidBy, Skill};
    use mission::Seconds;
    use mission::words::{Bark, Bracket, Caption, How, OpensFire, SkillFrom};
    use mission::Text;
    use mission::cast::{People, Routine};
    use mission::map::PostPlace;
    use mission::kept_mission;
    use mission::motions::{Act, Pose};
    use mission::shared::{Bearing, Prop};
    use mission::words::{Base, Gun, PropKind};

    use mission_run::meadow::{self, Bell, Chapter, name};
    use super::*;
    use super::super::motions::{held_row, pose_row, rows_of};

    /// A mission whose one stage has this rule before those that ring the bell and win.
    fn with(rule: &str) -> Mission {
        let ring = format!(
            "
    {rule}
    on use=tree prompt=\"Ring\" {{
        add rung 1
        hint \"Once more.\"
    }}
    on enter=bank if=\"rung == 2\" {{
        win
    }}"
        );
        let mission = Bell {
            head: "fact rung 0 min=0 max=9",
            stages: &[("ring", &ring)],
            ..Bell::default()
        };
        mission.compiled()
    }

    /// Something that nobody on this server answers.
    fn is_armed() -> Condition {
        let [left, right] = [Quantity::Reading(Reading::Armed(name("wire"))), Quantity::Number(1.0)];
        Condition::Numbers { left, is: Comparison::Equal, right }
    }

    fn rule_of(mission: &mut Mission) -> &mut Rule {
        &mut mission.stages.get_mut(&name("ring")).expect("its stage").rules[0]
    }

    fn told(mission: &Mission) -> Option<String> {
        first_unmet(mission).map(|unmet| unmet.to_string())
    }

    #[test]
    fn what_the_match_has_somebody_for_is_taken() {
        assert_eq!(told(&with("")), None);
        let counts = "on enter=orchard if=\"alive(villagers) > 0\" {\n        add rung 1\n    }";
        assert_eq!(told(&with(counts)), None);
    }

    #[test]
    fn an_act_that_the_game_makes_of_itself_is_told() {
        let mut mission = with("");
        let own = Act { clip: None, length: None, mark: None, from: None, to: None, gun: None };
        mission.shared.motions.acts.insert(name("reload"), own.clone());
        mission.shared.motions.acts.insert(name("bow"), Act { clip: Some("srp_nod".to_owned()), ..own });
        let acts = |act: &str| Step::Deed(Deed::Act { who: name("baker"), act: name(act) });
        rule_of(&mut mission).steps.insert(0, acts("bow"));
        assert_eq!(told(&mission), None);
        rule_of(&mut mission).steps.insert(0, acts("reload"));
        let why = told(&mission).expect("nobody commands a reload");
        assert!(why.contains("act <one without a clip>"), "{why}");
    }

    #[test]
    fn a_pose_that_the_games_cannot_show_is_told_and_one_that_they_can_has_a_row_with_its_thing() {
        let mut mission = with("");
        let pose = |clip: &str| Pose {
            clip: Some(clip.to_owned()),
            base: Base::Stand,
            stands_for: None,
            on: None,
            gun: None,
            height: None,
            room: None,
            into: None,
            out: None,
            alarm: None,
        };
        mission.shared.motions.poses.insert(name("wait"), pose("srp_talk_long"));
        mission.shared.motions.poses.insert(name("kneel"), pose("man_kneels"));
        let cigarette = Prop { kind: PropKind::Hand, model: "cigarette".to_owned(), lies: None };
        mission.shared.props.insert(name("cigarette"), cigarette);
        let poses = |pose: &str, holding: Option<&str>| {
            let bearing = Bearing { pose: name(pose), gun: Some(Gun::Down), holding: holding.map(name) };
            Step::Deed(Deed::Pose { who: name("baker"), bearing })
        };
        rule_of(&mut mission).steps.insert(0, poses("wait", Some("cigarette")));
        assert_eq!(told(&mission), None);
        let held = held_row(&mission, &name("wait"), &name("cigarette")).expect("a row");
        assert_eq!(usize::from(held.get()) + 1, rows_of(&mission).len(), "behind the shared rows");
        assert_ne!(Some(held), pose_row(&mission.shared.motions, "wait"));
        rule_of(&mut mission).steps.insert(0, poses("kneel", None));
        let why = told(&mission).expect("the game has no clip of it");
        assert!(why.contains("pose <one whose clip the game has not>"), "{why}");
    }

    #[test]
    fn a_calm_mans_gun_and_thing_are_taken_or_refused_by_name() {
        let mut mission = with("");
        let cigarette = Prop { kind: PropKind::Hand, model: "cigarette".to_owned(), lies: None };
        mission.shared.props.insert(name("cigarette"), cigarette);
        let lean = Pose { clip: Some("srp_talk_long".to_owned()), base: Base::Stand, stands_for: None, on: None, gun: None, height: None, room: None, into: None, out: None, alarm: None };
        mission.shared.motions.poses.insert(name("lean"), lean);
        mission.shared.motions.poses.insert(name("idle"), Pose { clip: None, base: Base::Stand, stands_for: None, on: None, gun: None, height: None, room: None, into: None, out: None, alarm: None });
        mission.shared.pastimes = kept_mission().shared.pastimes;
        mission.shared.pastimes.retain(|pastime, _| pastime.as_str() == "talk");
        let with_each = |mission: &Mission, pose: &str, gun: Gun, holding: Option<&str>| {
            let mut mission = mission.clone();
            let bearing = Bearing { pose: name(pose), gun: Some(gun), holding: holding.map(name) };
            mission.shared.pastimes.get_mut(&name("talk")).expect("a pastime").each = Some(bearing);
            mission
        };
        let smokes = with_each(&mission, "lean", Gun::Down, Some("cigarette"));
        assert_eq!(told(&smokes), None);
        assert!(held_row(&smokes, &name("lean"), &name("cigarette")).is_some(), "a pastime's thing has its row");
        assert_eq!(told(&with_each(&mission, "idle", Gun::Ready, None)), None);
        for (pose, gun, holding, word) in [
            ("idle", Gun::Up, None, "gun=up"),
            ("idle", Gun::Hidden, None, "gun=hidden"),
            ("lean", Gun::Ready, None, "gun=ready <in a pose with a clip>"),
            ("idle", Gun::Down, Some("cigarette"), "holding=<a thing in a pose without a clip>"),
        ] {
            let why = format!("its pastime 'talk' asks for `{word}`, and this server has nobody for it yet");
            assert_eq!(told(&with_each(&mission, pose, gun, holding)), Some(why));
        }
    }

    #[test]
    fn a_stops_gun_is_low_or_ready_and_nothing_else() {
        let at_a_stop = |gun: Gun, meet: bool| {
            let mut mission = with("");
            mission.map.routes = kept_mission().map.routes;
            let stops = mission.map.routes.values_mut().flat_map(|route| &mut route.way);
            for leg in stops {
                match leg {
                    Leg::Stop(stop) => (stop.gun, stop.act, stop.meet) = (Some(gun), None, meet),
                    Leg::Fork(ways) => ways.values_mut().flatten().for_each(|stop| (stop.gun, stop.act, stop.meet) = (Some(gun), None, meet)),
                }
            }
            first_unmet(&mission).map(|unmet| unmet.word)
        };
        assert_eq!([Gun::Down, Gun::Ready].map(|gun| at_a_stop(gun, false)), [None, None]);
        assert_eq!(at_a_stop(Gun::Up, false), Some("gun=up"));
        assert_eq!(at_a_stop(Gun::Hidden, false), Some("gun=hidden"));
        assert_eq!(at_a_stop(Gun::Ready, true), Some("gun=ready <at a stop with do= or meet=>"));
    }

    #[test]
    fn a_group_that_sleeps_inside_is_taken() {
        let mut mission = with("");
        mission.map.sites = kept_mission().map.sites;
        let lodge = mission.map.sites.get_mut(&name("lodge")).expect("a lodge");
        lodge.posts.retain(|post| post.place == PostPlace::Inside);
        mission.cast.groups.get_mut(&name("villagers")).expect("villagers").life = Some(Routine::Site(name("lodge")));
        assert_eq!(told(&mission), None);
    }

    #[test]
    fn what_nobody_answers_is_told_by_its_word_and_line() {
        let mut mission = with("on enter=orchard {\n        add rung 1\n    }");
        rule_of(&mut mission).only_if = Some(is_armed());
        let why = "its stage 'ring' asks for `armed` at line 3, and this server has nobody for it yet";
        assert_eq!(told(&mission).as_deref(), Some(why));
    }

    /// A chapter is looked through as a stage is: its goal's clock, its end of the fight and its word of the dead are played.
    #[test]
    fn a_chapters_lines_are_looked_at_as_a_stages_are() {
        let compiled = |more: &str| {
            let lines = format!("\n    goal ring_it{more}");
            let bell = Bell {
                tasks: "objective ring_it order=1 {\n    goal \"Ring the bell.\"\n}",
                stages: &[("ring", "\n    on enter=bank {\n        win\n    }")],
                chapter: Some(Chapter { name: "tower", lines: &lines, stages: &["ring"] }),
                ..Bell::default()
            };
            bell.compiled()
        };
        let told_of = |more: &str| told(&compiled(more));
        let clocked = " timer=dusk\n    on entered {\n        timer dusk 30\n        end-fight\n    }";
        assert_eq!(told_of(clocked), None);
        let why = |asks| Some(format!("its chapter 'tower' asks for {asks}, and this server has nobody for it yet"));
        assert_eq!(told_of("\n    corpses fade=20"), None);
        let asks = "\n    on enter=orchard {\n        fail \"No.\"\n    }";
        let mut mission = compiled(asks);
        mission.chapters.get_mut(&name("tower")).expect("its chapter").rules[0].only_if = Some(is_armed());
        assert_eq!(told(&mission), why("`armed` at line 4"));
    }

    #[test]
    fn a_tracks_lines_are_looked_at_as_a_stages_are() {
        let compiled = |track: &str| {
            let bell = Bell {
                head: "tracks side",
                stages: &[("ring", "\n    on enter=bank {\n        win\n    }")],
                tracks: &[("side", track)],
                ..Bell::default()
            };
            bell.compiled()
        };
        let told_of = |track: &str| told(&compiled(track));
        assert_eq!(told_of("\n    on killed=baker {\n        track side off\n    }"), None);
        let asks = "\n    on enter=orchard {\n        fail \"No.\"\n    }";
        let mut mission = compiled(asks);
        mission.tracks.get_mut(&name("side")).expect("its track").rules[0].only_if = Some(is_armed());
        let why = "its track 'side' asks for `armed` at line 3, and this server has nobody for it yet";
        assert_eq!(told(&mission).as_deref(), Some(why));
    }

    #[test]
    fn a_voice_and_a_take_that_nobody_recorded_are_said_to_change_nothing() {
        let said = |mission: &Mission| without_effect(mission).iter().any(|what| what.contains("recorded"));
        let speaking = |voice: &str, take: &str| {
            let mut mission = with("");
            let faction = Faction { emblem: None, dress: None, voice: Some(voice.into()) };
            mission.shared.factions.insert(name("loners"), faction);
            mission.shared.barks.push(BarkRule {
                event: Bark::SawYou,
                by: SaidBy::Faction(name("loners")),
                said: Said::Take(take.into()),
                caption: Caption::Alarm,
                cooldown: Seconds(30.0),
                one_of_group: false,
            });
            mission
        };
        assert!(!said(&speaking("bandit", "calm")));
        assert!(said(&speaking("child", "calm")));
        assert!(said(&speaking("bandit", "chatter")));
    }

    #[test]
    fn a_condition_is_looked_through_to_its_last_part() {
        let mut mission = with("on enter=orchard if=\"counted(villagers) > 0\" {\n        add rung 1\n    }");
        assert_eq!(told(&mission), None);
        let rule = rule_of(&mut mission);
        rule.only_if = Some(Condition::All(vec![rule.only_if.clone().expect("a condition"), is_armed()]));
        let unmet = first_unmet(&mission).expect("a part that nobody answers");
        assert_eq!(unmet.word, "armed");
    }

    #[test]
    fn a_remark_that_asks_what_nobody_answers_is_told_by_its_name() {
        let bell = Bell {
            stages: &[("ring", "\n    on enter=bank {\n        win\n    }")],
            remarks: "remark view baker enter=bank {\n    line \"Look.\"\n}",
            ..Bell::default()
        };
        let mut mission = bell.compiled();
        mission.remarks.get_mut(&name("view")).expect("its remark").only_if = Some(is_armed());
        let why = "its remark 'view' asks for `armed`, and this server has nobody for it yet";
        assert_eq!(told(&mission).as_deref(), Some(why));
    }

    #[test]
    fn a_talk_is_led_and_a_step_in_it_that_nobody_does_is_told() {
        assert_eq!(first_unmet(meadow::whole().run.mission()), None);
        let talk = "
    topic who \"Who?\" {
        say baker \"Me.\"
    }
    leave \"Yes.\"";
        let stage = "
    on entered {
        talk chat
    }
    on enter=bank {
        win
    }";
        let bell = Bell {
            stages: &[("walk", stage)],
            talk: Some(("chat", talk)),
            ..Bell::default()
        };
        let mut mission = bell.compiled();
        let Question::Topic(topic) = &mut mission.talks.get_mut(&name("chat")).expect("a talk").questions[0] else {
            panic!("a topic");
        };
        topic.only_if = Some(is_armed());
        let unmet = first_unmet(&mission).expect("nobody knows of a trap");
        assert_eq!(unmet.word, "armed");
        assert!(matches!(unmet.asks, Asks::Talk(name) if name.as_str() == "chat"));
    }

    #[test]
    fn a_group_that_is_not_the_players_holds_its_ground() {
        let of = |mission: Mission, change: &dyn Fn(&mut Encounter)| {
            let mut mission = mission;
            change(mission.encounters.get_mut(&name("defence")).expect("an encounter"));
            told(&mission).map(|told| told.replace(", and this server has nobody for it yet", ""))
        };
        let defence = || {
            let stage = "\n    on entered {\n        encounter defence\n    }\n    on enter=bank {\n        win\n    }";
            let bell = Bell { stages: &[("ring", stage)], encounter: Some(("defence", meadow::PLANS)), ..Bell::default() };
            bell.compiled()
        };
        let foes = || meadow::with_a_foe(defence());
        assert_eq!(of(foes(), &|_| {}), None);
        let asks = |word: &str| Some(format!("its encounter 'defence' asks for `{word}`"));
        assert_eq!(of(defence(), &|_| {}), asks("a group on the players' side"));
        assert_eq!(of(foes(), &|defence| defence.tasks[0].order = Order::Attack(name("bank"))), None);
        assert_eq!(of(foes(), &|defence| defence.tasks[0].only_while = Some(is_armed())), asks("armed"));
        let broken = Broken { when: is_armed(), lasts: mission::Seconds(20.0) };
        assert_eq!(of(foes(), &|defence| defence.broken = Some(broken.clone())), asks("armed"));
        let mut far = foes();
        let corners = vec![[90.0, 90.0], [99.0, 90.0], [99.0, 99.0]];
        far.map.areas.get_mut(&name("bank")).expect("an area").ground = mission::map::Ground::Polygon(corners);
        assert_eq!(of(far.clone(), &|_| {}), asks("hold <an area without a point in it>"));
        assert_eq!(of(far, &|defence| defence.tasks[0].order = Order::Attack(name("bank"))), asks("attack <an area without a point in it>"));
    }

    #[test]
    fn a_man_goes_with_the_players_and_with_nobody_else() {
        let wave = |order| {
            let mut mission = with("");
            let rules = &mut mission.stages.get_mut(&name("ring")).expect("its stage").rules;
            rules[0].steps.push(Step::Deed(Deed::Wave {
                wave: 0,
                group: name("villagers"),
                from: vec![name("bridge")],
                after: None,
                entry_wait: mission::Seconds(20.0),
                wait_at_most: mission::Seconds(30.0),
                timing: mission::story::Timing::Now,
                order,
                count: 1,
                per_player: None,
            }));
            first_unmet(&mission).map(|unmet| unmet.word)
        };
        assert_eq!(wave(Some(Order::Stay { at: name("tree"), pose: None })), None);
        assert_eq!(wave(Some(Order::Carry { thing: name("box"), to: None, trail: None })), None);
        let follow = |who| Order::Follow { who, listens: true };
        assert_eq!(wave(Some(follow(Who::Humans))), None);
        let baker = Who::Character(name("baker"));
        assert_eq!(wave(Some(follow(baker.clone()))), Some("follow <who is no player>"));
        let led = |who, how| Some(Led { who, wait_beyond: None, how, enemies: None, listens: true });
        let walk = |led| Some(Order::Walk { route: name("loop"), led });
        for (led, word) in [
            (led(Who::Humans, None), None),
            (led(Who::Humans, Some(How::Cover)), None),
            (led(Who::Humans, Some(How::Quiet)), None),
            (led(baker, None), Some("walk with=<who is no player>")),
            (None, None),
        ] {
            assert_eq!(wave(walk(led)), word);
        }
        assert_eq!([Order::Hold(name("bank")), Order::Attack(name("bank"))].map(|order| wave(Some(order))), [None, None]);
        for (order, word) in [
            (Order::Man(name("lodge")), "man"),
            (Order::CallHelp { at: name("tree"), seconds: mission::Seconds(6.0) }, "call-help"),
        ] {
            assert_eq!(wave(Some(order)), Some(word));
        }
    }

    #[test]
    fn of_all_ends_by_a_death_the_lost_mission_alone_is_taken() {
        let word = |end| {
            let mut mission = with("");
            let villagers = mission.cast.groups.get_mut(&name("villagers"));
            let People::Character(baker) = &mut villagers.expect("villagers").people[0] else {
                panic!("the baker is the first of them");
            };
            baker.needed = Some(end);
            first_unmet(&mission).map(|unmet| unmet.word)
        };
        let why = || Text::read("The baker is dead.").expect("a line");
        assert_eq!(word(DeadEnd::Fail(why())), None);
        assert_eq!(word(DeadEnd::Restart(why())), None);
        assert_eq!(word(DeadEnd::Stage(name("ring"))), Some("if-dead=<stage>"));
    }

    /// The sight of a man, his quickness, his guard, his stay at a calm stop and how he holds his post are gone by; what nobody goes by is
    /// named.
    #[test]
    fn what_a_profile_says_to_no_effect_is_named_word_by_word() {
        let mut mission = kept_mission();
        mission.shared.pastimes.clear();
        mission.shared.barks.clear();
        mission.traps.clear();
        mission.talks.clear();
        // Nor do its routes and factions say anything here.
        mission.map.routes.clear();
        mission.shared.factions.values_mut().for_each(|faction| faction.voice = None);
        for his in mission.shared.profiles.values_mut() {
            (his.skill, his.fight, his.follow, his.calm) = Default::default();
            his.sight = Some(mission::Metres(90.0));
            his.notice = Some(0.7);
            his.starts_wary = true;
            his.calm.stop = Some(mission::Span { low: 1.0, high: 2.0 });
            his.fight.leave_post = Some(mission::Metres(0.0));
            his.fight.run_to_alarm = true;
            his.fight.fire = Some(OpensFire::WithHumans);
            (his.fight.unnoticed, his.fight.chosen_last) = (true, true);
        }
        assert_eq!(without_effect(&mission), Vec::<&str>::new());
        let his = mission.shared.profiles.values_mut().next().expect("a profile");
        his.skill = Some(Skill { bracket: Bracket::Mid, from: Some(SkillFrom::Dial) });
        his.fight.spots = true;
        his.fight.keep_behind = true;
        his.fight.fire = Some(OpensFire::Free);
        assert_eq!(without_effect(&mission), Vec::<&str>::new(), "every one of these is gone by");
    }
}
