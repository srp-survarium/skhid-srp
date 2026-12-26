use mission::condition::{Comparison, Condition, Quantity, Reading};
use mission::story::{AtShare, Deed, Step};
use mission::talk::{Answer, Away, BriefLine, Fight, Job, Question, Row, Talk, Topic};
use mission::words::{OnDead, OnFight};
use mission::{Metres, Name, Percent, Seconds, Speaker, Text};

use crate::files::Texts;
use crate::files::tests::{compiled, files, said};
use crate::read::asked;

const PATH: &str = "first/talks/buy.kdl";
pub(crate) const TALK: &str = "format 1
talk buy with=baker {
    on-fight pause resume=\"So.\"
    on-away distance=18 stop-after=15 call=\"Your change!\"
    on-dead stop
    cleanup {
        hint \"The shop is closed.\"
    }
    greet {
        say baker \"Good morning.\"
    }
    topic who \"What do you bake?\" {
        say baker \"Rye bread.\"
    }
    job take \"I buy one.\" {
        brief {
            row where \"The mill\"
            say baker \"Fresh today.\"
            row who \"One baker\"
            row time
            row pay \"A bun\"
            lens at=bridge
        }
        start \"Start\" {
            set bell_rung 1
        }
        back \"Back\"
    }
    topic what \"What is in it?\" repeat=#true if=\"asked(who) == 1\" {
    }
    leave \"Goodbye.\" {
        hint \"Tomorrow.\"
    }
}
";

fn texts(talk: &str) -> Texts {
    let mut texts = files();
    texts.insert(PATH.to_owned(), talk.to_owned());
    texts
}

fn name(word: &str) -> Name {
    Name::new(word).unwrap()
}

fn text(text: &str) -> Text {
    Text::read(text).unwrap()
}

fn hint(line: &str) -> Vec<Step> {
    vec![Step::Deed(Deed::Hint(text(line)))]
}

#[test]
fn a_talk_is_questions_and_what_ends_it() {
    let baker = || Speaker::Character(name("baker"));
    let say = |line| {
        Step::Deed(Deed::Say {
            speaker: baker(),
            line: text(line),
            gesture: None,
            shares: Vec::new(),
        })
    };
    let answer = |label, steps| Answer {
        label: text(label),
        steps,
    };
    let who = Topic {
        name: name("who"),
        ask: answer("What do you bake?", vec![say("Rye bread.")]),
        repeat: false,
        only_if: None,
    };
    let what = Topic {
        name: name("what"),
        ask: answer("What is in it?", vec![]),
        repeat: true,
        only_if: Some(Condition::Numbers {
            left: Quantity::Reading(Reading::Asked(name("who"))),
            is: Comparison::Equal,
            right: Quantity::Number(1.0),
        }),
    };
    let set = Step::Set {
        fact: name("bell_rung"),
        value: 1,
    };
    let take = Job {
        name: name("take"),
        ask: text("I buy one."),
        only_if: None,
        brief: vec![
            BriefLine::Row(Row::Where(text("The mill"))),
            BriefLine::Say {
                speaker: baker(),
                line: text("Fresh today."),
                gesture: None,
            },
            BriefLine::Row(Row::Who(text("One baker"))),
            BriefLine::Row(Row::Time(None)),
            BriefLine::Row(Row::Pay(Some(text("A bun")))),
        ],
        lens: Some(name("bridge")),
        start: answer("Start", vec![set]),
        back: text("Back"),
    };
    let meet = Talk {
        with: name("baker"),
        staged: None,
        greet: vec![Step::Deed(Deed::Say {
            speaker: baker(),
            line: text("Good morning."),
            gesture: None,
            shares: vec![AtShare {
                percent: Percent(50.0),
                steps: hint("He waves."),
            }],
        })],
        questions: vec![
            Question::Topic(who),
            Question::Job(take),
            Question::Topic(what),
        ],
        leave: answer("Goodbye.", hint("Tomorrow.")),
        on_fight: Some(Fight {
            does: OnFight::Pause,
            resume: Some(text("So.")),
        }),
        on_away: Some(Away {
            distance: Metres(18.0),
            stop_after: Seconds(15.0),
            call: Some(text("Your change!")),
        }),
        on_dead: Some(OnDead::Stop),
        cleanup: hint("The shop is closed."),
    };
    // A reply's line is timed, so something can happen at a share of it.
    let waves = "say baker \"Good morning.\" {\nat-share 50 {\nhint \"He waves.\"\n}\n}";
    let talk = TALK.replace("say baker \"Good morning.\"", waves);
    assert_eq!(
        compiled(&texts(&talk), super::read),
        Ok([(name("buy"), meet)].into())
    );
    // What a staged talk alone may say.
    let staged = "format 1\ntalk ask with=baker {\nstaged first-press for=50 idle=12\ndone \"No more.\"\n}\n";
    compiled(&texts(staged), super::read).unwrap();
    let missed = asked::missed("talk-file");
    // The steps have a test of their own, wherever they stand.
    let missed: Vec<_> = missed
        .iter()
        .filter(|missed| !missed.starts_with("steps:") && !missed.starts_with("topic:"))
        .collect();
    // There is one way of taking the picks of a staged talk, so nobody asks which.
    assert_eq!(missed, ["talk-file: format", "talk: staged mode"]);
}

#[test]
fn a_talk_may_be_nothing_but_its_speaker_and_the_way_out() {
    let talk = compiled(
        &texts("format 1\ntalk buy with=baker {\n    leave \"Goodbye.\"\n}\n"),
        super::read,
    )
    .unwrap();
    let nothing = Talk {
        with: name("baker"),
        staged: None,
        greet: vec![],
        questions: vec![],
        leave: Answer {
            label: text("Goodbye."),
            steps: vec![],
        },
        on_fight: None,
        on_away: None,
        on_dead: None,
        cleanup: vec![],
    };
    assert_eq!(talk, [(name("buy"), nothing)].into());
}

#[test]
fn a_player_can_always_leave_a_talk_and_go_back_from_a_brief() {
    // A talk without 'leave' is told by the rules of staged talks ([`crate::rules`]).
    for (line, block, told) in [
        (
            "        back \"Back\"\n",
            "job",
            "15: the block 'job' needs a line 'back'",
        ),
    ] {
        assert_eq!(TALK.matches(line).count(), 1, "{block}");
        let told = format!("{PATH}:{told}");
        assert_eq!(said(&texts(&TALK.replace(line, ""))), [told]);
    }
}

#[test]
fn a_row_without_a_text_is_about_the_time_or_the_pay() {
    for (row, line) in [("where \"The mill\"", 17), ("who \"One baker\"", 19)] {
        let word = row.split(' ').next().unwrap();
        let talk = TALK.replace(row, word);
        let told = format!(
            "{PATH}:{line}: this row needs a text: only 'time' and 'pay' have one of the mission's own"
        );
        let talk = compiled(&texts(&talk), super::read);
        assert_eq!(talk, Err(vec![told]));
    }
}

#[test]
fn what_a_talk_cannot_hold_yet_is_told_with_its_line() {
    let (old, new) = ("on-dead stop", "on-dead stop goto=crossing");
    assert_eq!(TALK.matches(old).count(), 1, "{old}");
    let told = format!("{PATH}:5: 'on-dead goto=' cannot be compiled yet: nothing plays it");
    let talk = compiled(&texts(&TALK.replace(old, new)), super::read);
    assert_eq!(talk, Err(vec![told]), "{new}");
}

/// A brief stands until its reader goes on, so nothing in it has a share of a line's time.
#[test]
fn a_briefs_line_has_no_steps_at_a_share_of_its_time() {
    let line = "\"Fresh today.\"";
    let with = "\"Fresh today.\" {\n                at-share 5 {\n                }\n            }";
    assert_eq!(TALK.matches(line).count(), 1);
    let told = compiled(&texts(&TALK.replace(line, with)), super::read).unwrap_err();
    assert!(told[0].contains("at-share belongs to a line that is timed"), "{told:?}");
}
