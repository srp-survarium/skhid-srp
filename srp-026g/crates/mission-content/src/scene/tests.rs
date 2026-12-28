use mission::scene::{Dead, Scene};
use mission::story::{Deed, Step};
use mission::talk::{Away, Fight};
use mission::words::{Audience, GoPace, OnDead, OnFight};
use mission::{Metres, Name, Seconds, Speaker, Text};

use crate::files::Texts;
use crate::files::tests::{compiled, files, said};

const PATH: &str = "first/scenes/chat.kdl";
pub(crate) const SCENE: &str = "format 1
scene chat heard=all {
    actors baker weaver
    role lookout holder-of=door if-nobody=skip
    on-fight pause resume=\"So.\"
    on-away distance=18 stop-after=15 call=\"Come back!\"
    on-dead stop goto=mill
    cleanup {
        hint \"They are quiet now.\"
    }
    say lookout \"All is quiet.\"
    say baker \"Good.\"
}
";

fn texts(scene: &str) -> Texts {
    let mut texts = files();
    texts.insert(PATH.to_owned(), scene.to_owned());
    // Beside the small mission: the scene's second actor, and the post whose holder has its part.
    let sites = "format 1\nmap \"meadow\"\nsite mill center=bridge {\n    post door sit prio=10 at=bridge\n}\n";
    texts.insert("maps/meadow/sites.kdl".to_owned(), sites.to_owned());
    texts.insert("first/stages/mill.kdl".to_owned(), "format 1\nstage mill {\n}\n".to_owned());
    let group = "group villagers side=locals {\n";
    let weaver = "    character weaver name=villager look=villager profile=guide\n";
    let cast = texts.get_mut("first/cast.kdl").unwrap();
    assert_eq!(cast.matches(group).count(), 1, "{group}");
    *cast = cast.replace(group, &format!("{group}{weaver}"));
    texts
}

fn name(word: &str) -> Name {
    Name::new(word).unwrap()
}

fn text(text: &str) -> Text {
    Text::read(text).unwrap()
}

fn say(speaker: &str, line: &str) -> Step {
    Step::Deed(Deed::Say {
        speaker: Speaker::Character(name(speaker)),
        line: text(line),
        gesture: None,
        shares: Vec::new(),
        low: false,
    })
}

#[test]
fn a_scene_is_its_parts_its_settings_and_its_steps() {
    let chat = Scene {
        heard: Audience::All,
        roles: [(name("lookout"), name("door"))].into(),
        actors: vec![name("baker"), name("weaver")],
        on_fight: Some(Fight {
            does: OnFight::Pause,
            resume: Some(text("So.")),
        }),
        on_away: Some(Away {
            distance: Metres(18.0),
            stop_after: Seconds(15.0),
            call: Some(text("Come back!")),
        }),
        on_dead: Some(Dead {
            does: Some(OnDead::Stop),
            goto: Some(name("mill")),
        }),
        cleanup: vec![Step::Deed(Deed::Hint(text("They are quiet now.")))],
        steps: vec![say("lookout", "All is quiet."), say("baker", "Good.")],
    };
    assert_eq!(
        compiled(&texts(SCENE), super::read),
        Ok([(name("chat"), chat)].into())
    );
}

#[test]
fn a_scene_with_no_settings_is_heard_near_and_is_only_its_steps() {
    let scenes = compiled(
        &texts("format 1\nscene chat {\n    say baker \"Good.\"\n}\n"),
        super::read,
    )
    .unwrap();
    let chat = Scene {
        heard: Audience::Near,
        roles: [].into(),
        actors: vec![],
        on_fight: None,
        on_away: None,
        on_dead: None,
        cleanup: vec![],
        steps: vec![say("baker", "Good.")],
    };
    assert_eq!(scenes, [(name("chat"), chat)].into());
}

#[test]
fn a_part_for_any_one_of_a_group_is_told_as_not_built() {
    let scene = SCENE.replace("holder-of=door", "any-of=villagers");
    let later = "A scene's part played by any one of a group, and a scene that goes on without a part nobody can play";
    let told = format!("{PATH}:4: 'role any-of=' is proposed: a file of format 1 may not use it (built later: {later})");
    // The lists refuse it before anything is compiled.
    assert_eq!(said(&texts(&scene)), [told]);
}

#[test]
fn a_go_is_the_man_the_point_the_pace_the_time_and_what_comes_of_being_late() {
    let scene = SCENE.replace(
        "    say baker \"Good.\"\n",
        "    go lookout to=bridge timeout=30 pace=calm {
        on-timeout {
            hint \"Late.\"
        }
    }
",
    );
    let scenes = compiled(&texts(&scene), super::read).unwrap();
    let steps = &scenes[&name("chat")].steps;
    let go = Step::Go {
        who: name("lookout"),
        to: name("bridge"),
        pace: Some(GoPace::Calm),
        timeout: Seconds(30.0),
        on_timeout: vec![Step::Deed(Deed::Hint(text("Late.")))],
    };
    assert_eq!(steps.last(), Some(&go));
}
