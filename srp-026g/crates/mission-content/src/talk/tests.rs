use mission::condition::{Comparison, Condition, Quantity, Reading};
use mission::story::{Deed, Step};
use mission::talk::{Answer, Away, BriefLine, Fight, Job, Question, Row, Talk, Topic};
use mission::words::{OnDead, OnFight};
use mission::{Metres, Name, Seconds, Speaker, Text};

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
        }
        start \"Start\" {
            set bell_rung 1
        }
        back \"Back\"
    }
    topic what \"What is in it?\" if=\"asked(who) == 1\" closed=\"Ask what he bakes first.\" {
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
        })
    };
    let answer = |label, steps| Answer {
        label: text(label),
        steps,
    };
    let who = Topic {
        name: name("who"),
        ask: answer("What do you bake?", vec![say("Rye bread.")]),
        only_if: None,
        closed: None,
    };
    let what = Topic {
        name: name("what"),
        ask: answer("What is in it?", vec![]),
        only_if: Some(Condition::Numbers {
            left: Quantity::Reading(Reading::Asked(name("who"))),
            is: Comparison::Equal,
            right: Quantity::Number(1.0),
        }),
        closed: Some(text("Ask what he bakes first.")),
    };
    let set = Step::Set {
        fact: name("bell_rung"),
        value: 1,
    };
    let take = Job {
        name: name("take"),
        ask: text("I buy one."),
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
        start: answer("Start", vec![set]),
        back: text("Back"),
    };
    let meet = Talk {
        with: name("baker"),
        greet: vec![say("Good morning.")],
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
    assert_eq!(
        compiled(&texts(TALK), super::read),
        Ok([(name("buy"), meet)].into())
    );
    let missed = asked::missed("talk-file");
    // The steps have a test of their own.
    let missed: Vec<_> = missed
        .iter()
        .filter(|missed| !missed.starts_with("steps:"))
        .collect();
    assert_eq!(missed, ["talk-file: format"]);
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
    for (line, block, told) in [
        (
            "    leave \"Goodbye.\" {\n        hint \"Tomorrow.\"\n    }\n",
            "talk",
            "2: the block 'talk' needs a line 'leave'",
        ),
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
    for (old, new, line, form) in [
        (
            "who \"What do you bake?\"",
            "who \"What do you bake?\" repeat=#true",
            12,
            "topic repeat=",
        ),
        (
            "take \"I buy one.\"",
            "take \"I buy one.\" closed=\"No.\"",
            15,
            "job closed=",
        ),
        (
            "on-dead stop",
            "on-dead stop goto=crossing",
            5,
            "on-dead goto=",
        ),
        (
            "            row where \"The mill\"\n",
            "            lens at=bridge\n",
            17,
            "lens",
        ),
        (
            "\"Fresh today.\"",
            "\"Fresh today.\" at=bridge",
            18,
            "say at=",
        ),
        (
            "\"Fresh today.\"",
            "\"Fresh today.\" {\n                at-share 5 {\n                }\n            }",
            19,
            "at-share",
        ),
    ] {
        assert_eq!(TALK.matches(old).count(), 1, "{old}");
        let told = format!("{PATH}:{line}: '{form}' cannot be compiled yet: nothing plays it");
        let talk = compiled(&texts(&TALK.replace(old, new)), super::read);
        assert_eq!(talk, Err(vec![told]), "{new}");
    }
}
