use mission::Name;

use crate::compile::tests::compiled;
use crate::files::Texts;
use crate::rules::tests::texts_with;

const HALT: &str = include_str!("the_halt.kdl");
const QUESTIONS: &str = include_str!("halt_questions.kdl");

const POINTS: &str = "format 1
map \"meadow\"
point tree_1 x=0 y=0 z=0
point bridge x=5 y=0 z=0
point gate_mark x=20 y=0 z=0
point gate_porter x=20 y=0 z=6
point gate_near_1 x=20 y=0 z=4.8
point gate_near_2 x=21.5 y=0 z=4
point gate_near_3 x=18.5 y=0 z=3.6
respawn-group meadow_start {
    tree_1
}
project \"valley/day\"
";

const SHOW: &str = "    on entered {\n        show the_halt\n    }";

fn files(scene: &str, talk: &str) -> Texts {
    let more = [("maps/meadow/points.kdl", POINTS), ("first/scenes/halt.kdl", scene), ("first/talks/halt.kdl", talk)];
    texts_with("", SHOW, &more)
}

/// What the compiler says of the small mission with this scene and this talk.
fn told(scene: &str, talk: &str) -> Vec<String> {
    compiled(&files(scene, talk)).err().unwrap_or_default()
}

fn says(told: &[String], words: &str) -> bool {
    told.iter().any(|one| one.contains(words))
}

#[test]
fn the_example_compiles_and_the_scene_has_the_shots_of_the_talks_topics() {
    assert_eq!(told(HALT, QUESTIONS), Vec::<String>::new());
    let mission = compiled(&files(HALT, QUESTIONS)).expect("compiles");
    let [name, who, oven] = ["the_halt", "halt_questions", "oven"].map(|word| Name::new(word).expect("a name"));
    let scene = &mission.cutscenes[&name];
    assert_eq!((scene.shots.len(), scene.filmed().count()), (3, 4));
    assert!(scene.topic_shot(&who, &Name::new("who").expect("a name")).is_some_and(|(place, _)| place == 3));
    assert!(scene.topic_shot(&who, &oven).is_none(), "a topic without a shot keeps the camera");
    assert_eq!(scene.run_up_to(3).len(), 3, "two of the run, up to the talk, and the topic's own");
    let talk = &mission.talks[&who];
    assert!(talk.staged.is_some_and(|staged| staged.lasts.0 == 50.0 && staged.idle.0 == 12.0));
    assert_eq!(talk.leave.label.written(), "Nothing else.");
}

#[test]
fn a_staged_talk_has_done_and_topics_alone() {
    let without = told(HALT, &QUESTIONS.replace("done \"Nothing else.\"", ""));
    assert!(says(&without, "needs 'done'"), "{without:?}");
    let greeted = told(HALT, &QUESTIONS.replace("done \"Nothing else.\"", "done \"Nothing else.\"\n    greet {\n        say porter \"Halt.\"\n    }"));
    assert!(says(&greeted, "a staged talk has no 'greet'"), "{greeted:?}");
    let again = told(HALT, &QUESTIONS.replace("\"Is the oven lit?\"", "\"Is the oven lit?\" repeat=#true"));
    assert!(says(&again, "asked once"), "{again:?}");
    let plain = told(HALT, &QUESTIONS.replace("staged first-press for=50 idle=12", ""));
    assert!(says(&plain, "a talk needs 'leave'") && says(&plain, "'shot' belongs to a staged talk"), "{plain:?}");
}

#[test]
fn a_topic_with_a_shot_has_everything_inside_a_plain_shot() {
    let beside = told(HALT, &QUESTIONS.replace("        shot close=porter for=3 {", "        say porter \"Well.\"\n        shot close=porter for=3 {"));
    assert!(says(&beside, "inside the shot"), "{beside:?}");
    let black = told(HALT, &QUESTIONS.replace("shot close=porter for=3 {", "shot close=porter for=3 through=black {"));
    assert!(says(&black, "takes no 'through'"), "{black:?}");
}

#[test]
fn only_a_shot_of_a_scene_opens_a_staged_talk_and_one_does() {
    let captions = told(&HALT.replace("    captions-only {\n", "    captions-only {\n        talk halt_questions\n"), QUESTIONS);
    assert!(says(&captions, "only a 'talk' in a shot"), "{captions:?}");
    let never = told(&HALT.replace("        talk halt_questions\n", ""), QUESTIONS);
    assert!(says(&never, "no shot of a cutscene opens it"), "{never:?}");
}

#[test]
fn a_scene_is_as_long_as_its_talks_and_questions_can_wait() {
    let short = told(&HALT.replace("most=150", "most=60"), QUESTIONS);
    assert!(says(&short, "most="), "{short:?}");
}
