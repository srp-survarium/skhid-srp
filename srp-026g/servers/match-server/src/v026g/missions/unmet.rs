//! What a compiled mission asks of its match that this server has nobody for yet. Such a mission is refused as the server starts:
//! its story would wait for ever for something that never comes, or go on by an answer that nobody gave. What only makes its
//! people a little other than their author wants is told in the log.
//!
//! This is the one list of both. Whoever builds a missing piece takes its line out.

#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::fmt;

use mission::condition::{Condition, Quantity, Reading};
use mission::cast::Routine;
use mission::encounter::Encounter;
use mission::map::{PostPlace, Site};
use mission::shared::Profile;
use mission::story::{Deed, Event, Led, Order, Rule, Step};
use mission::talk::Question;
use mission::words::OnFight;
use mission::{DeadEnd, Draw, Drawn, ForMatch, Mission, Name, Who};

use super::cast::{post_of, posts_at_start};
use super::folder::matches_of;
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
    Head,
    Character(Name),
    Talk(Name),
    Stage(Name),
    Chapter(Name),
    /// In some match that the mission offers a man of this group can hold it.
    Post { group: Name, post: Name },
    Encounter(Name),
    Rule {
        stage: Name,
        /// Where it begins in the file of its stage.
        line: u32,
    },
}

/// The first thing that nobody here answers or does.
pub(super) fn first_unmet(mission: &Mission) -> Option<Unmet> {
    in_head(mission)
        .or_else(|| in_cast(mission))
        .or_else(|| in_chapters(mission))
        .or_else(|| in_stages(mission))
        .or_else(|| in_talks(mission))
        .or_else(|| in_encounters(mission))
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
        let conditions = talk.questions.iter().filter_map(|question| match question {
            Question::Topic(topic) => topic.only_if.as_ref(),
            Question::Job(_) => None,
        });
        let word = steps
            .find_map(|step| in_step(mission, step))
            .or_else(|| conditions.into_iter().find_map(in_condition))?;
        let asks = Asks::Talk(name.clone());
        Some(Unmet { asks, word })
    })
}

fn in_head(mission: &Mission) -> Option<Unmet> {
    let word = if mission.head.restarts > 0 {
        "restarts"
    } else if !mission.head.tracks.is_empty() {
        "tracks"
    } else {
        return None;
    };
    Some(Unmet {
        asks: Asks::Head,
        word,
    })
}

fn in_cast(mission: &Mission) -> Option<Unmet> {
    let men = mission.cast.men().into_iter();
    let mut characters = men.filter_map(|man| man.character);
    let of_character = characters.find_map(|character| {
        let word = match character.needed.as_ref()? {
            DeadEnd::Fail(_) => return None,
            DeadEnd::Restart(_) => "if-dead=restart",
            DeadEnd::Stage(_) => "if-dead=<stage>",
        };
        let asks = Asks::Character(character.name.clone());
        Some(Unmet { asks, word })
    });
    of_character.or_else(|| in_posts(mission))
}

/// Whoever holds a post inside has no body, and one that a fight calls out is not built.
fn in_posts(mission: &Mission) -> Option<Unmet> {
    let mut drawn = matches_of(mission).flat_map(|(_, _, of_match)| in_each_draw(of_match));
    drawn.find_map(|mission| {
        let posts = posts_at_start(&mission);
        let mut men = mission.cast.men().into_iter().enumerate();
        men.find_map(|(number, man)| {
            let (post, _) = post_of(&mission, &posts, number).filter(|(post, _)| post.place == PostPlace::Inside)?;
            let (group, post) = (man.group.clone(), post.name.clone());
            Some(Unmet {
                asks: Asks::Post { group, post },
                word: "inside",
            })
        })
    })
}

/// The match drawn so often that every option of every variant comes up, and with each of them every post that can be manned.
/// What two variants draw together does not matter to the posts: the site of a group hangs on one variant.
fn in_each_draw(of_match: ForMatch) -> impl Iterator<Item = Drawn> {
    let options = of_match.head.variants.iter();
    let options = options.map(|variant| variant.options.iter().map(|option| option.weight.unwrap_or(1)));
    let posts = of_match.map.sites.values();
    let posts = posts.map(|site| site.manned_while_calm().filter(|post| !post.always).map(|post| post.weight));
    let (options, posts) = (numbers_of_each(options), numbers_of_each(posts));
    options.into_iter().flat_map(move |option| {
        let of_match = of_match.clone();
        posts.clone().into_iter().map(move |post| {
            of_match.clone().draw(&mut |which, all| match which {
                Draw::Options => option % all,
                Draw::Posts => post % all,
                Draw::Routes => 0,
            })
        })
    })
}

/// Numbers with which each thing of each row is drawn first out of its row, whatever its weight: for each its first number. They are as
/// many as the things at most.
fn numbers_of_each(rows: impl Iterator<Item = impl Iterator<Item = i64>>) -> BTreeSet<i64> {
    let first_numbers = rows.flat_map(|weights| {
        weights.scan(0, |next, weight| {
            let first = *next;
            *next += weight;
            Some(first)
        })
    });
    first_numbers.chain([0]).collect()
}

/// What the stages of a folder share is not yet live in them.
fn in_chapters(mission: &Mission) -> Option<Unmet> {
    let name = mission.chapters.keys().next()?;
    let asks = Asks::Chapter(name.clone());
    Some(Unmet { asks, word: "chapter" })
}

fn in_stages(mission: &Mission) -> Option<Unmet> {
    mission.stages.iter().find_map(|(name, stage)| {
        let of_its_own = stage.corpses.map(|_| "corpses").or_else(|| stage.goal.as_ref()?.timer.as_ref().map(|_| "timer="));
        if let Some(word) = of_its_own {
            let asks = Asks::Stage(name.clone());
            return Some(Unmet { asks, word });
        }
        stage.rules.iter().find_map(|rule| {
            let word = in_rule(mission, rule)?;
            let (stage, line) = (name.clone(), rule.line);
            Some(Unmet {
                asks: Asks::Rule { stage, line },
                word,
            })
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
        Order::Hold(_) | Order::Attack(_) => in_order(mission, order),
        Order::Stay(_) => Some("stay"),
        Order::Follow { .. } => Some("follow"),
        Order::Walk { .. } => Some("walk"),
        Order::Wreck { .. } => Some("wreck"),
    }
}

fn in_rule(mission: &Mission, rule: &Rule) -> Option<&'static str> {
    let on = match &rule.on {
        Event::When(condition) => in_condition(condition),
        // The match tells of everything that happens.
        Event::Happening(_) | Event::Entered | Event::Timer(_) | Event::NoProgress(_) => None,
    };
    on.or_else(|| rule.only_if.as_ref().and_then(in_condition))
        .or_else(|| in_steps(mission, &rule.steps))
}

fn in_condition(condition: &Condition) -> Option<&'static str> {
    match condition {
        Condition::All(parts) | Condition::Any(parts) => parts.iter().find_map(in_condition),
        Condition::Not(part) => in_condition(part),
        Condition::Numbers { left, is: _, right } => {
            [left, right].into_iter().find_map(in_quantity)
        }
        Condition::Answered { .. } => Some("answer"),
        Condition::Alert { .. }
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
        | Reading::Near(..)
        | Reading::Waiting(_)
        | Reading::Asked(_) => None,
        Reading::Carried(_) => Some("carried"),
        Reading::HeldBy { .. } => Some("held-by"),
        Reading::Delivered(_) => Some("delivered"),
        Reading::Found(_) => Some("found"),
        Reading::Armed(_) => Some("armed"),
        Reading::Open(_) => Some("open"),
        // The story keeps them.
        Reading::Lives(_) => None,
        Reading::Thrown(_) => Some("thrown"),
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
        Step::Checkpoint { .. } => return Some("checkpoint"),
        Step::Goto(_)
        | Step::Win
        | Step::Fail(_)
        | Step::Set { .. }
        | Step::Add { .. }
        | Step::Timer { .. }
        | Step::Cancel(_)
        | Step::Objective { .. }
        | Step::CutRadio(_)
        | Step::Encounter(_) => return None,
    };
    match deed {
        Deed::Hint(_) | Deed::Say { .. } | Deed::Talk(_) | Deed::Bring { .. } => None,
        Deed::Wave { order, .. } => order.as_ref().and_then(|order| in_order(mission, order)),
        Deed::Order { who: _, order } => in_order(mission, order),
        Deed::Release(_) => None,
        Deed::EndFight => Some("end-fight"),
    }
}

/// A man goes with the players or before them, and with nobody else yet.
fn in_order(mission: &Mission, order: &Order) -> Option<&'static str> {
    match order {
        Order::Stay(_) | Order::Follow { who: Who::Humans, .. } => None,
        Order::Follow { who: Who::Character(_) | Who::Company(_), .. } => Some("follow <who is no player>"),
        Order::Walk { led: None, .. } => Some("walk <with nobody>"),
        Order::Walk { led: Some(Led { who: Who::Character(_) | Who::Company(_), .. }), .. } => Some("walk with=<who is no player>"),
        Order::Walk { led: Some(Led { who: Who::Humans, .. }), .. } => None,
        Order::Hold(area) => has_no_floor(mission, area).then_some("hold <an area without a point in it>"),
        Order::Attack(area) => has_no_floor(mission, area).then_some("attack <an area without a point in it>"),
        Order::Man(_) => Some("man"),
        Order::CallHelp { .. } => Some("call-help"),
        Order::Wreck { .. } => None,
    }
}

/// Whether the area of this name, or one that the name can be drawn as, has no point of the map in it: nobody knows how high its floor is.
fn has_no_floor(mission: &Mission, name: &Name) -> bool {
    let mut areas = mission.map.areas.keys().filter(|area| *area == name || can_be_drawn_as(mission, name, area));
    areas.any(|area| Ground::of(&mission.map, area).is_none())
}

/// The sites where somebody lives; of a home that is drawn, each that can be.
fn homes_of(mission: &Mission) -> impl Iterator<Item = &Site> {
    let homes = mission.cast.groups.values().filter_map(|group| match &group.life {
        Some(Routine::Site(site)) => Some(site),
        Some(Routine::Patrol(_)) | None => None,
    });
    let is_home = move |site: &Name| {
        let mut homes = homes.clone();
        homes.any(|home| home == site || can_be_drawn_as(mission, home, site))
    };
    mission.map.sites.iter().filter(move |(name, _)| is_home(name)).map(|(_, site)| site)
}

/// Whether some option has this alias stand for the `thing`.
fn can_be_drawn_as(mission: &Mission, alias: &Name, thing: &Name) -> bool {
    let options = mission.head.variants.iter().flat_map(|variant| &variant.options);
    let mut aliases = options.flat_map(|option| &option.aliases);
    aliases.any(|own| own.name == *alias && own.names == *thing)
}

/// What the mission says of its people, their sites and its levels that changes nothing yet: its story goes on without it.
pub(super) fn without_effect(mission: &Mission) -> Vec<&'static str> {
    let shared = &mission.shared;
    let of_a_profile = |says: fn(&Profile) -> bool| shared.profiles.values().any(says);
    let homes = || homes_of(mission);
    let said = [
        (homes().any(|site| site.when_wary.as_ref().is_some_and(|wary| wary.boss_inside)), "the sites' `boss-inside`"),
        (of_a_profile(|his| his.fight.keep_behind), "the profiles' `keep-behind`"),
        (of_a_profile(|his| his.follow.wait_beyond.is_some()), "the profiles' `wait-beyond`"),
        (of_a_profile(|his| his.follow.ahead.is_some()), "the profiles' `ahead`"),
        (mission.head.distances.is_some(), "`distances`"),
        (!shared.pastimes.is_empty(), "the pastimes' poses, gestures, small acts and lines"),
        (!shared.barks.is_empty(), "the words and voices of the short lines"),
        (talks_of_a_fight(mission), "the talks' `on-fight`"),
        (is_voted_on(mission), "the vote on a talk's `start`: the first pick starts it"),
    ];
    let said = said.into_iter().filter(|(is_said, _)| *is_said);
    said.map(|(_, what)| what).collect()
}

/// Whether a talk says that a fight stops it or holds it: nobody here sees a fight begin, and the talk goes on.
fn talks_of_a_fight(mission: &Mission) -> bool {
    let mut fights = mission.talks.values().filter_map(|talk| talk.on_fight.as_ref());
    fights.any(|fight| fight.does != OnFight::Ignore)
}

/// A job's `start` is voted on when more than one plays: nobody counts votes yet.
fn is_voted_on(mission: &Mission) -> bool {
    let mut questions = mission.talks.values().flat_map(|talk| &talk.questions);
    mission.head.humans.most > 1 && questions.any(|question| matches!(question, Question::Job(_)))
}

impl fmt::Display for Unmet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Unmet { asks, word } = self;
        match asks {
            Asks::Head => write!(f, "its head asks for `{word}`")?,
            Asks::Character(name) => write!(f, "its character '{name}' asks for `{word}`")?,
            Asks::Talk(name) => write!(f, "its talk '{name}' asks for `{word}`")?,
            Asks::Stage(name) => write!(f, "its stage '{name}' asks for `{word}`")?,
            Asks::Chapter(name) => write!(f, "its chapter '{name}' is a `{word}`")?,
            Asks::Post { group, post } => {
                write!(f, "its group '{group}' holds the post '{post}', which is `{word}`")?
            }
            Asks::Encounter(name) => write!(f, "its encounter '{name}' asks for `{word}`")?,
            Asks::Rule { stage, line } => {
                write!(f, "its stage '{stage}' asks for `{word}` at line {line}")?
            }
        }
        f.write_str(", and this server has nobody for it yet")
    }
}

#[cfg(test)]
mod tests {
    use mission::condition::Comparison;
    use mission::encounter::Broken;
    use mission::shared::Skill;
    use mission::words::{Bracket, How, OpensFire, SkillFrom};
    use mission::{Alias, Choice, Text, Variant};
    use mission::cast::People;
    use mission::kept_mission;

    use mission_run::meadow::{self, Bell, name};
    use super::*;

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
    fn is_open() -> Condition {
        let [left, right] = [Quantity::Reading(Reading::Open(name("door"))), Quantity::Number(1.0)];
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
    fn what_nobody_answers_is_told_by_its_word_and_line() {
        let mut mission = with("on enter=orchard {\n        add rung 1\n    }");
        rule_of(&mut mission).only_if = Some(is_open());
        let why = "its stage 'ring' asks for `open` at line 3, and this server has nobody for it yet";
        assert_eq!(told(&mission).as_deref(), Some(why));
    }

    #[test]
    fn a_condition_is_looked_through_to_its_last_part() {
        let mut mission = with("on enter=orchard if=\"counted(villagers) > 0\" {\n        add rung 1\n    }");
        assert_eq!(told(&mission), None);
        let rule = rule_of(&mut mission);
        rule.only_if = Some(Condition::All(vec![rule.only_if.clone().expect("a condition"), is_open()]));
        let unmet = first_unmet(&mission).expect("a part that nobody answers");
        assert_eq!(unmet.word, "open");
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
        topic.only_if = Some(is_open());
        let unmet = first_unmet(&mission).expect("nobody knows of a door");
        assert_eq!(unmet.word, "open");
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
        assert_eq!(of(foes(), &|defence| defence.tasks[0].only_while = Some(is_open())), asks("open"));
        let broken = Broken { when: is_open(), lasts: mission::Seconds(20.0) };
        assert_eq!(of(foes(), &|defence| defence.broken = Some(broken.clone())), asks("open"));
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
                order,
                count: 1,
                per_player: None,
            }));
            first_unmet(&mission).map(|unmet| unmet.word)
        };
        assert_eq!(wave(Some(Order::Stay(name("tree")))), None);
        let follow = |who| Order::Follow { who, listens: true };
        assert_eq!(wave(Some(follow(Who::Humans))), None);
        let baker = Who::Character(name("baker"));
        assert_eq!(wave(Some(follow(baker.clone()))), Some("follow <who is no player>"));
        let led = |who, how| Some(Led { who, wait_beyond: None, how, listens: true });
        let walk = |led| Some(Order::Walk { route: name("loop"), led });
        for (led, word) in [
            (led(Who::Humans, None), None),
            (led(Who::Humans, Some(How::Cover)), None),
            (led(Who::Humans, Some(How::Quiet)), None),
            (led(baker, None), Some("walk with=<who is no player>")),
            (None, Some("walk <with nobody>")),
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
        assert_eq!(word(DeadEnd::Restart(why())), Some("if-dead=restart"));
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
        mission.head.distances = None;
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
        assert_eq!(without_effect(&mission), ["the profiles' `keep-behind`"]);
    }

    #[test]
    fn what_a_site_says_to_no_effect_is_named() {
        let mut mission = kept_mission();
        let of_the_map = |mission: &Mission| {
            let said = without_effect(mission).into_iter();
            said.filter(|what| what.contains("sites'")).collect::<Vec<_>>()
        };
        assert_eq!(of_the_map(&mission), Vec::<&str>::new(), "nobody lives at the lodge");
        mission.cast.groups.get_mut(&name("herd")).expect("a herd").life = Some(Routine::Site(name("lodge")));
        let all = ["the sites' `boss-inside`"];
        assert_eq!(of_the_map(&mission), all);

        // The herd lives at the lodge or at a meadow, as it is drawn, and only the lodge has something to say.
        let lodge = mission.map.sites[&name("lodge")].clone();
        mission.map.sites.insert(name("meadow"), Site { when_wary: None, ..lodge });
        mission.cast.groups.get_mut(&name("herd")).expect("a herd").life = Some(Routine::Site(name("home")));
        let mut lives_at = |sites: &[&str]| {
            let option = |site: &&str| Choice {
                name: name(site),
                weight: None,
                aliases: vec![Alias { name: name("home"), names: name(site) }],
            };
            mission.head.variants = vec![Variant { name: name("where"), options: sites.iter().map(option).collect() }];
            of_the_map(&mission)
        };
        assert_eq!(lives_at(&["meadow"]), Vec::<&str>::new());
        assert_eq!(lives_at(&["meadow", "lodge"]), all);
    }

    #[test]
    fn a_restart_is_told_before_the_match_needs_it() {
        let mut mission = with("");
        mission.head.restarts = 1;
        let why = "its head asks for `restarts`, and this server has nobody for it yet";
        assert_eq!(told(&mission).as_deref(), Some(why));
    }

    /// The lodge has a door, three more posts to draw from, and one of those is a bed inside. How big the weights are does not matter.
    #[test]
    fn a_post_without_a_body_is_told_of_whoever_can_hold_it() {
        let mut mission = with("");
        mission.map.sites = kept_mission().map.sites;
        let lodge = mission.map.sites.get_mut(&name("lodge")).expect("a lodge");
        lodge.posts[0].always = true;
        lodge.posts.iter_mut().for_each(|post| post.weight = 1_000_000_000);
        let villagers = mission.cast.groups.get_mut(&name("villagers"));
        villagers.expect("villagers").life = Some(Routine::Site(name("lodge")));
        assert_eq!(told(&mission), None, "the only villager has the door");
        let lodge = mission.map.sites.get_mut(&name("lodge")).expect("a lodge");
        lodge.posts[0].always = false;
        let unmet = first_unmet(&mission).expect("a post inside");
        assert!(matches!(unmet.asks, Asks::Post { group, .. } if group == name("villagers")));
    }

    /// The villagers live at the lodge or at the cellar, as it is drawn, and only the cellar's post is inside.
    #[test]
    fn a_site_that_is_drawn_is_looked_at_in_each_option() {
        let mut mission = with("");
        let mut cellar = kept_mission().map.sites[&name("lodge")].clone();
        let mut lodge = cellar.clone();
        cellar.posts.retain(|post| post.place == PostPlace::Inside);
        lodge.posts.retain(|post| post.place != PostPlace::Inside);
        mission.map.sites = [(name("lodge"), lodge), (name("cellar"), cellar)].into();
        let villagers = mission.cast.groups.get_mut(&name("villagers"));
        villagers.expect("villagers").life = Some(Routine::Site(name("home")));
        let option = |option, site| Choice {
            name: name(option),
            weight: None,
            aliases: vec![Alias { name: name("home"), names: name(site) }],
        };
        let mut homes = vec![option("above", "lodge")];
        let mut asked = |homes: &[Choice]| {
            let (name, options) = (name("where"), homes.to_vec());
            mission.head.variants = vec![Variant { name, options }];
            first_unmet(&mission).map(|unmet| unmet.word)
        };
        assert_eq!(asked(&homes), None);
        homes.push(option("below", "cellar"));
        assert_eq!(asked(&homes), Some("inside"));
    }
}
