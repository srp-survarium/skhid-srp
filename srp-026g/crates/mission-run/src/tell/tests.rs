use std::collections::BTreeMap;
use std::time::Duration;

use mission::map::Position;
use mission::story::Happening;
use mission::text::Translated;
use mission::{Language, Name, Played, Seconds, Spot};

use super::super::carried::ThingAt;
use super::super::meadow::{self, Bell, Play, name};
use super::super::run::{Use, UseDoes};
use super::super::watch::Offer;
use super::{Around, Moment, Teller};

mod circles;
mod notes;
mod pins;
mod standing;
mod tasks;
mod thing;

pub struct Nobody;

impl Around for Nobody {
    fn place_of(&self, _: &Name) -> Option<usize> {
        None
    }

    fn distance(&self, _: usize, _: &Name) -> Option<f64> {
        None
    }

    fn is_foe_alarmed_within(&self, _: Position, _: f64) -> bool {
        false
    }

    fn is_foe_within(&self, _: Position, _: f64) -> bool {
        false
    }

    fn away(&self, _: usize, _: Position) -> Option<f64> {
        None
    }
}

/// The one character has the body at place 7, as far as this from the player at place 3 and ten times as far from others.
struct Baker {
    metres: f64,
}

impl Around for Baker {
    fn place_of(&self, _: &Name) -> Option<usize> {
        Some(7)
    }

    fn distance(&self, player: usize, _: &Name) -> Option<f64> {
        Some(if player == 3 {
            self.metres
        } else {
            self.metres * 10.0
        })
    }

    fn is_foe_alarmed_within(&self, _: Position, _: f64) -> bool {
        false
    }

    fn is_foe_within(&self, _: Position, _: f64) -> bool {
        false
    }

    fn away(&self, _: usize, _: Position) -> Option<f64> {
        None
    }
}

/// A story and what the players' panels are told of it.
struct Show {
    play: Play,
    teller: Teller,
    /// How many of the story's deeds the teller knows.
    deeds: usize,
    around: Box<dyn Around>,
    /// What the player at place 3 looks at.
    looks_at: Option<Spot>,
    /// The things at which a man works now.
    at_work: Vec<(Name, Duration)>,
    /// Every line, behind the second at which it was told, and for whom if he is not the player at place 3.
    lines: String,
}

impl Show {
    fn of(play: Play) -> Show {
        Show {
            play,
            teller: Teller::default(),
            deeds: 0,
            around: Box::new(Nobody),
            looks_at: None,
            at_work: Vec::new(),
            lines: String::new(),
        }
    }

    fn after(&mut self, does: impl FnOnce(&mut Play)) {
        does(&mut self.play);
        let deeds = &self.play.round.deeds;
        let offered = offered(&self.play, self.looks_at.as_ref());
        let moment = Moment { at_work: &self.at_work, ..moment(&self.play, &*self.around, &offered) };
        let told = self.teller.round(&deeds[self.deeds..], &[], moment);
        self.deeds = deeds.len();
        self.keep(told);
    }

    fn wait_until(&mut self, second: u32) {
        let now = self.play.run.state().time.as_secs();
        for second in now + 1..=u64::from(second) {
            self.after(|play| play.wait_until(u32::try_from(second).unwrap()));
        }
    }

    fn hears(&mut self, from: usize, line: &str) {
        let offered = offered(&self.play, self.looks_at.as_ref());
        let moment = Moment { at_work: &self.at_work, ..moment(&self.play, &*self.around, &offered) };
        let told = self.teller.hears(from, line, moment);
        self.keep(told);
    }

    fn keep(&mut self, told: Vec<super::Told>) {
        let now = self.play.run.state().time.as_secs_f64();
        for told in told {
            let to = if told.to == 3 {
                String::new()
            } else {
                format!("to {}: ", told.to)
            };
            self.lines += &format!("{now:5.1} {to}{}\n", told.line);
        }
    }

    /// The lines since the last time this was asked.
    fn lines(&mut self) -> String {
        std::mem::take(&mut self.lines)
    }
}

fn moment<'a>(
    play: &'a Play,
    around: &'a dyn Around,
    offered: &'a BTreeMap<usize, Offer<'a>>,
) -> Moment<'a> {
    Moment {
        run: &play.run,
        world: &play.world,
        around,
        offered,
        friends: const { &BTreeMap::new() },
        things: const { &BTreeMap::new() },
        at_work: &[],
        workers: &[],
        calling: &[],
    }
}

/// What the player at place 3 could use now, who looks at this.
fn offered<'a>(play: &'a Play, looks_at: Option<&Spot>) -> BTreeMap<usize, Offer<'a>> {
    let uses = play.run.uses(play.run.state().time, &play.world);
    let before = uses.into_iter().find(|one| Some(one.spot) == looks_at);
    before.map(|one| (3, Offer::Use(one))).into_iter().collect()
}

/// A stage without a goal that says these steps when a player comes to the bank.
fn says(steps: &str) -> Show {
    let ring = format!(
        "
    on enter=bank {{
        {steps}
    }}
    on enter=orchard {{
        win
    }}"
    );
    let mut show = Show::of(Play::of(&Bell {
        stages: &[("ring", &ring)],
        ..Bell::default()
    }));
    show.wait_until(1);
    show.hears(3, "L en");
    show.lines();
    show
}

/// The kept lines have one of each kind that the server writes.
#[test]
fn a_whole_mission_is_shown() {
    let mut show = Show::of(meadow::whole());
    show.around = Box::new(Baker { metres: 30.0 });
    show.wait_until(1);
    show.hears(3, "L en");
    show.wait_until(26);
    show.looks_at = Some(Spot::Character(name("baker")));
    show.after(|play| play.enter(30, "bank"));
    show.around = Box::new(Baker { metres: 2.0 });
    let chat = Played::Talk(name("chat"));
    show.play.run.talk_ends(&name("chat"));
    show.looks_at = Some(Spot::Point(name("bridge")));
    show.after(|play| play.happens(Duration::from_secs(41), Happening::Done(chat)));
    let rings = Happening::Use {
        spot: Spot::Point(name("bridge")),
        hold: Some(Seconds(2.0)),
    };
    show.after(|play| play.happens(Duration::from_secs(50), rings));
    assert_eq!(show.lines(), include_str!("tests/whole.txt"));
}

/// At the verdict the clock stands and every panel reads how the mission ended, once. The teller answers a panel that
/// says its language afterwards with it; the match asks the teller nothing more once its story has ended.
#[test]
fn the_verdict_is_told_once_where_the_hint_stands() {
    let cases = [
        ("win", "en", "H 7|Victory"),
        ("hint \"The bell hangs at the bridge.\"\n        fail \"The bell is gone.\"", "en", "H 7|Defeat. The bell is gone."),
        ("win", "de", "H 7|Sieg"),
    ];
    for (steps, language, hint) in cases {
        let mut show = says(steps);
        show.hears(3, &format!("L {language}"));
        show.lines();
        show.after(|play| play.enter(3, "bank"));
        let told = show.lines();
        assert!(told.contains(hint), "{steps}: {told}");
        assert!(!told.contains("The bell hangs"), "the verdict has the hint's place: {told}");
        assert!(told.contains(" s|"), "the clock stands: {told}");
        show.wait_until(12);
        assert_eq!(show.lines(), "", "told once");
        show.hears(3, &format!("L {language}"));
        assert!(show.lines().contains(hint), "a panel that says its language again");
    }
}

#[test]
fn a_panel_is_told_nothing_before_it_has_said_its_language() {
    let mut show = Show::of(meadow::whole());
    for line in ["hello", "L", "L ", "L english", "L EN", "P 1 2"] {
        show.hears(3, line);
        show.wait_until(2);
        assert_eq!(show.lines(), "", "{line}");
    }
    show.hears(3, "L uk");
    assert!(show.lines().contains("Find the baker."));
}

#[test]
fn whoever_comes_into_a_place_that_was_left_says_his_language_first() {
    let mut show = says("say baker \"Mind the rope.\"");
    show.hears(4, "L en");
    show.lines();
    show.teller.leaves(3);
    show.after(|play| play.enter(2, "bank"));
    assert_eq!(
        show.lines(),
        "  2.0 to 4: S 2 loner r|Villager|Mind the rope.\n"
    );
    show.hears(3, "L uk");
    assert!(show.lines().contains("G 0 - -|"));
}

/// The panel counts the clock down by itself: it hears of it as the clock starts, starts anew and is gone.
#[test]
fn a_goals_clock_that_cannot_run_is_told_standing_with_why() {
    let ring = "
    goal ring_it timer=dusk
    on entered {
        timer dusk 30 while=\"rung == 0\" why=\"The rope is cut\"
    }
    on enter=bank {
        set rung 1
    }
    on enter=shed {
        set rung 0
    }
    on enter=orchard {
        win
    }";
    let mut show = Show::of(Play::of(&Bell {
        head: "fact rung 0 min=0 max=1",
        tasks: "objective ring_it order=1 {\n    goal \"Ring the bell.\"\n}",
        stages: &[("ring", ring)],
        ..Bell::default()
    }));
    show.hears(3, "L en");
    assert!(show.lines().contains("G 0 30 -|Ring the bell.\n"));
    show.after(|play| play.enter(6, "bank"));
    assert_eq!(show.lines(), "  6.0 G 0 =24 -|Ring the bell.|The rope is cut\n");
    show.wait_until(20);
    assert_eq!(show.lines(), "");
    show.after(|play| play.enter(21, "shed"));
    assert_eq!(show.lines(), " 21.0 G 0 24 -|Ring the bell.\n");
}

#[test]
fn a_goal_shows_its_clock() {
    let ring = "
    goal ring_it timer=dusk
    on entered {
        timer dusk 30
    }
    on enter=bank {
        timer dusk 60
    }
    on enter=orchard {
        win
    }";
    let mut show = Show::of(Play::of(&Bell {
        tasks: "objective ring_it order=1 {\n    goal \"Ring the bell.\"\n}",
        stages: &[("ring", ring)],
        ..Bell::default()
    }));
    show.hears(3, "L en");
    assert!(show.lines().contains("G 0 30 -|Ring the bell.\n"));
    show.wait_until(5);
    assert_eq!(show.lines(), "");
    show.after(|play| play.enter(6, "bank"));
    assert_eq!(show.lines(), "  6.0 G 0 60 -|Ring the bell.\n");
    show.wait_until(65);
    assert_eq!(show.lines(), "");
    show.wait_until(66);
    assert_eq!(show.lines(), " 66.0 G 0 - -|Ring the bell.\n");
}

/// The bell can be rung again after two seconds.
#[test]
fn a_prompt_stands_while_the_player_can_use_what_he_looks_at() {
    let ring = "
    on use=bridge hold=1.5 again=2 prompt=\"Ring\" {
        hint \"It rings.\"
    }
    on enter=orchard {
        win
    }";
    let mut show = Show::of(Play::of(&Bell {
        stages: &[("ring", ring)],
        ..Bell::default()
    }));
    show.hears(4, "L en");
    show.hears(3, "L en");
    show.lines();
    show.looks_at = Some(Spot::Point(name("bridge")));
    show.wait_until(2);
    assert_eq!(show.lines(), "  1.0 U own 2|Ring\n");
    let rings = Happening::Use {
        spot: Spot::Point(name("bridge")),
        hold: Some(Seconds(1.5)),
    };
    show.after(|play| play.happens(Duration::from_secs(3), rings));
    assert_eq!(
        show.lines(),
        "  3.0 U - -|\n  3.0 H 2|It rings.\n  3.0 to 4: H 2|It rings.\n"
    );
    show.wait_until(6);
    assert_eq!(show.lines(), "  5.0 U own 2|Ring\n");
    show.hears(3, "L en");
    assert!(show.lines().contains("U own 2|Ring"));
    show.looks_at = None;
    show.wait_until(7);
    assert_eq!(show.lines(), "  7.0 U - -|\n");
}

/// The first stage hints as it begins, before any panel has said its language.
#[test]
fn a_hint_that_was_given_before_a_panel_spoke_is_told_to_it() {
    let ring = "
    on entered {
        hint \"The bell hangs at the bridge.\"
    }
    on enter=orchard {
        win
    }";
    let mut show = Show::of(Play::of(&Bell {
        stages: &[("ring", ring)],
        ..Bell::default()
    }));
    show.wait_until(1);
    show.hears(3, "L en");
    assert!(show.lines().contains("H 3|The bell hangs at the bridge."));
    show.wait_until(5);
    show.hears(3, "L en");
    assert!(!show.lines().contains("H "), "its time is over");
}

/// Of the hint nobody has a Ukrainian line yet. The player at place 4 reads English.
#[test]
fn each_player_reads_in_his_own_language_what_is_translated() {
    let ring = "
    goal find_baker
    on enter=bank {
        hint \"The bell hangs at the bridge.\"
        say baker \"Mind the rope.\"
    }
    on enter=orchard {
        win
    }";
    let bell = Bell {
        tasks: "objective find_baker order=1 {
    goal \"Find the baker.\"
}",
        stages: &[("ring", ring)],
        ..Bell::default()
    };
    let mut mission = bell.compiled();
    let translated = [
        ("Find the baker.", "Знайдіть пекаря."),
        ("Mind the rope.", "Обережно з мотузкою."),
        ("Villager", "Селянин"),
    ];
    let lines = translated.map(|(english, own)| (english.to_owned(), Translated::read(own).unwrap()));
    mission
        .translations
        .insert(Language::Ukrainian, lines.into_iter().collect());
    let mut show = Show::of(Play::begin(mission));
    show.hears(3, "L uk");
    show.hears(4, "L en");
    let shown = show.lines();
    assert!(shown.contains("|Знайдіть пекаря.\n"), "{shown}");
    assert!(shown.contains("to 4: G 0 - -|Find the baker.\n"), "{shown}");

    show.after(|play| play.enter(1, "bank"));
    let shown = show.lines();
    for line in [
        "  1.0 H 3|The bell hangs at the bridge.\n",
        "  1.0 to 4: H 3|The bell hangs at the bridge.\n",
        "|Селянин|Обережно з мотузкою.\n",
        "|Villager|Mind the rope.\n",
    ] {
        assert!(shown.contains(line), "{line} in {shown}");
    }

    show.hears(3, "L en");
    let shown = show.lines();
    assert!(shown.contains("|Find the baker.\n"), "{shown}");
}

#[test]
fn a_game_that_comes_back_gets_the_goal_and_the_rest_of_what_is_being_said() {
    let mut show = says(
        "hint \"The bell hangs at the bridge.\"\n        say baker \"Come here, all of you, and mind the rope.\"",
    );
    show.after(|play| play.enter(2, "bank"));
    let told = "  2.0 H 3|The bell hangs at the bridge.
  2.0 S 4 loner r|Villager|Come here, all of you, and mind the rope.
";
    assert_eq!(show.lines(), told);
    show.after(|play| play.round(Duration::from_millis(4500), Vec::new()));
    show.hears(3, "L en");
    let told = "  4.5 G 0 - -|
  4.5 N 596 r|
  4.5 U - -|
  4.5 H 1|The bell hangs at the bridge.
  4.5 S 2 loner r|Villager|Come here, all of you, and mind the rope.
";
    assert_eq!(show.lines(), told);
    show.wait_until(6);
    show.hears(3, "L en");
    assert_eq!(
        show.lines(),
        "  6.0 G 0 - -|\n  6.0 N 594 r|\n  6.0 U - -|\n"
    );
}

#[test]
fn each_player_hears_a_man_himself_or_by_radio() {
    let mut show = says("say baker \"Mind the rope.\"");
    show.around = Box::new(Baker { metres: 20.0 });
    show.hears(4, "L uk");
    show.lines();
    show.after(|play| play.enter(2, "bank"));
    // the baker has a body now, so both panels are told where the named friend is (this one's lines come first)
    let told = "  2.0 F 7 - - -|
  2.0 S 2 loner n|Villager|Mind the rope.
  2.0 to 4: S 2 loner r|Villager|Mind the rope.
";
    assert_eq!(show.lines(), told);
}

#[test]
fn a_voice_without_a_body_has_no_name() {
    let mut show = says("say radio \"Go on.\"");
    show.after(|play| play.enter(2, "bank"));
    assert_eq!(show.lines(), "  2.0 S 2 - v||Go on.\n");
}

#[test]
fn a_goal_is_told_again_when_its_pin_or_its_number_changes() {
    let ring = "
    goal find_baker marker=baker
    on enter=bank again=0 {
        add traces 1
    }
    on when=\"traces == 9\" {
        win
    }";
    let mut show = Show::of(Play::of(&Bell {
        head: "fact traces 0 min=0 max=9",
        tasks: "objective find_baker order=1 {\n    goal \"Find him: one trace.|Find him: {now:traces} traces.\"\n}",
        stages: &[("ring", ring)],
        ..Bell::default()
    }));
    show.wait_until(1);
    show.hears(3, "L en");
    show.lines();
    show.wait_until(2);
    assert_eq!(show.lines(), "");
    show.around = Box::new(Baker { metres: 2.0 });
    show.wait_until(3);
    show.after(|play| play.enter(4, "bank"));
    let told = "  3.0 F 7 - - 7|
  3.0 G 0 - @7|Find him: 0 traces.
  4.0 G 0 - @7|Find him: one trace.
";
    assert_eq!(show.lines(), told);
}

#[test]
fn the_pin_of_a_thing_is_where_it_lies_or_on_whoever_carries_it() {
    let ring = "
    goal find marker=thing:box
    on use=box hold=2 {
        win
    }";
    let play = Play::of(&Bell {
        tasks: "objective find order=1 {\n    goal \"Find it.\"\n}",
        things: "thing box carried at=\"tree\" title=\"A box\" carriers=\"baker\"",
        stages: &[("ring", ring)],
        ..Bell::default()
    });
    let spot = Spot::Thing(name("box"));
    let hold = Some(Seconds(2.0));
    let using = Offer::Use(Use { spot: &spot, hold, does: UseDoes::Fires(None), lacks: None, motion: None, opens_talk: false });
    let offered = BTreeMap::from([(3, using)]);
    let at = Position { x: 1.0, y: 0.5, z: 2.0 };
    for (is, pin) in [
        (ThingAt::Nowhere, "-"),
        (ThingAt::Ground(at), "100,50,200"),
        (ThingAt::Hands(7), "@7"),
        (ThingAt::Delivered { at, by: 7 }, "100,50,200"),
    ] {
        let things = [(name("box"), is)].into();
        let moment = Moment { things: &things, ..moment(&play, &Nobody, &offered) };
        let goal = super::ShownGoal::of(None, moment);
        assert_eq!(super::goal_line(goal.as_ref(), moment.run.state().time), format!("G 0 - {pin}|Find it."));
        assert_eq!(super::prompt_line(3, None, moment), "U own 2|A box");
    }
}

#[test]
fn unreached_outcomes_are_omitted_from_report() {
    let head = "
    fact reached 0 min=0 max=1
    outcome \"Always\" if=\"reached == 1\" good=\"Yes\" other=\"No\"
    outcome \"Gated\" when=\"reached == 1\" if=\"reached == 1\" good=\"Yes\" other=\"No\"";
    let mut play = Play::of(&Bell {
        head,
        tasks: "objective wait order=1 {\n    goal \"Wait.\"\n}",
        stages: &[("ring", "\n    goal wait\n    on enter=bank {\n        set reached 1\n    }\n    on enter=orchard {\n        win\n    }")],
        ..Bell::default()
    });
    let offered = BTreeMap::new();
    let before = super::report::facts(None, moment(&play, &Nobody, &offered), &[]);
    assert_eq!(before.outcomes.iter().map(|o| o.label.as_str()).collect::<Vec<_>>(), vec!["Always"]);
    play.enter(4, "bank");
    let after = super::report::facts(None, moment(&play, &Nobody, &offered), &[]);
    assert_eq!(after.outcomes.iter().map(|o| o.label.as_str()).collect::<Vec<_>>(), vec!["Always", "Gated"]);
}
