use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use mission::map::Position;
use mission::story::Deed;
use mission::words::Audience;
use mission::{Name, Played, Speaker};

use super::super::in_play::Scene;
use super::super::meadow::{Bell, Play, name};
use super::super::tell::Around;
use super::super::watch::{Eye, Player, Sight};
use super::WorldScenes;

/// The only player, at this place of the match.
const PLAYER: usize = 0;
/// Where those who play in the scene are in the match.
const SPEAKER: usize = 7;
/// The man who holds the post `door`.
const KEEPER: usize = 3;

const LOW: &str = "
    on entered {
        play chat
    }
    on enter=bank {
        goto high
    }";

const HIGH: &str = "
    on use=tree prompt=\"Leave\" if=\"rung == 99 and tolled == 99\" {
        set rung 0
        set tolled 0
        win
    }";

/// A scene with these settings: a line, a wait of a minute, and a count.
fn chat(settings: &str) -> String {
    format!(
        "
    actors baker
    role keeper holder-of=door if-nobody=skip
    {settings}
    cleanup {{
        set tolled 9
    }}
    say baker \"One.\"
    wait 60
    add tolled 1"
    )
}

/// How it stands around the scene.
#[derive(Clone, Copy)]
struct Now {
    /// How far the player is from those who play in it, in metres.
    metres: f64,
    is_fought: bool,
    is_keeper_dead: bool,
}

const CALM: Now = Now { metres: 3.0, is_fought: false, is_keeper_dead: false };

struct Ground(f64);

impl Around for Ground {
    fn place_of(&self, _: &Name) -> Option<usize> {
        Some(SPEAKER)
    }

    fn distance(&self, _: usize, _: &Name) -> Option<f64> {
        Some(self.0)
    }

    fn away(&self, _: usize, _: Position) -> Option<f64> {
        None
    }

    fn is_foe_alarmed_within(&self, _: Position, _: f64) -> bool {
        false
    }

    fn is_foe_within(&self, _: Position, _: f64) -> bool {
        false
    }
}

struct Show {
    play: Play,
    heed: WorldScenes,
}

impl Show {
    fn begins(settings: &str) -> Show {
        let scene = chat(settings);
        let bell = Bell {
            head: "fact rung 0 min=0 max=99\nfact tolled 0 min=0 max=99",
            stages: &[("low", LOW), ("high", HIGH)],
            scene: Some(("chat", &scene)),
            ..Bell::default()
        };
        let play = Play::with_posts(&bell, [("door", KEEPER)]);
        Show { play, heed: WorldScenes::default() }
    }

    /// The story and the heed of its scenes, at this second.
    fn look(&mut self, second: u64, now: Now) {
        let at = Duration::from_secs(second);
        self.play.round(at, Vec::new());
        let eye = Position { x: 0.0, y: 1.5, z: 0.0 };
        let player = Player {
            feet: Position { y: 0.0, ..eye },
            eye: Eye { at: eye, ahead: Position { x: 1.0, y: 0.0, z: 0.0 } },
            medkit: false,
            aims: false,
            health: 1.0,
            presses: Vec::new(),
        };
        let around = Ground(now.metres);
        let scene = Scene {
            sight: Sight {
                at,
                players: BTreeMap::from([(PLAYER, player)]),
                down: Default::default(),
                dead: Default::default(),
                dead_men: now.is_keeper_dead.then_some(KEEPER).into_iter().collect(),
                men: Default::default(),
                doors: Default::default(),
                waiting: Default::default(),
                under_fire: Default::default(),
                speaking: Default::default(),
                shots: Default::default(),
                blasts: Default::default(),
                characters: BTreeMap::new(),
                friends: BTreeMap::new(),
                groups_call: Vec::new(),
                threatened: now.is_fought.then_some(SPEAKER).into_iter().collect::<BTreeSet<_>>(), alerted: Default::default(),
                threatened_men: Default::default(),
                things: BTreeMap::new(),
                is_clear: &|_, _| true,
            },
            world: &self.play.world,
            around: &around,
            done: &[],
            at_work: &[],
            workers: &[],
            calling: &[],
            wrecked: &[],
            held_for: Duration::ZERO,
        };
        let mut round = Default::default();
        self.heed.round(&mut self.play.run, &scene, &mut round);
        self.play.round.append(round);
    }

    fn is_held(&self) -> bool {
        self.play.run.is_held(&Played::Scene(name("chat")))
    }

    fn plays(&self) -> bool {
        self.play.run.playing_now().count() > 0
    }

    fn said(&self) -> Vec<&str> {
        let lines = self.play.round.deeds.iter().filter_map(|deed| match deed {
            Deed::Say { line, .. } => Some(line.written()),
            _ => None,
        });
        lines.collect()
    }
}

#[test]
fn a_fight_holds_a_scene_until_it_has_been_quiet_and_then_it_says_resume() {
    let mut show = Show::begins("on-fight pause resume=\"As I said.\"");
    let fought = Now { is_fought: true, ..CALM };
    show.look(1, fought);
    assert!(show.is_held());
    show.look(5, CALM);
    assert!(show.is_held(), "not quiet long enough");
    show.look(6, CALM);
    assert!(!show.is_held());
    show.look(7, CALM);
    assert_eq!(show.said(), ["One.", "As I said."]);
}

#[test]
fn a_fight_cuts_a_scene_that_stops_at_one() {
    let mut show = Show::begins("on-fight stop");
    show.look(1, Now { is_fought: true, ..CALM });
    assert!(!show.plays());
    assert_eq!(show.play.fact("tolled"), 9);
}

#[test]
fn a_scene_that_ignores_a_fight_goes_on() {
    let mut show = Show::begins("on-fight ignore");
    show.look(1, Now { is_fought: true, ..CALM });
    assert!(show.plays() && !show.is_held());
}

#[test]
fn who_walks_away_is_called_and_the_scene_stops_after_a_time() {
    let mut show = Show::begins("on-away distance=20 stop-after=10 call=\"Wait.\"");
    let far = Now { metres: 30.0, ..CALM };
    show.look(1, far);
    show.look(2, far);
    assert!(show.is_held());
    assert_eq!(show.said(), ["One.", "Wait."]);
    show.look(3, CALM);
    assert!(!show.is_held(), "he came back");
    show.look(4, far);
    show.look(14, far);
    assert!(!show.plays());
    assert_eq!(show.play.fact("tolled"), 9);
}

#[test]
fn the_death_of_one_who_plays_a_part_cuts_the_scene() {
    let mut show = Show::begins("on-dead stop goto=high");
    show.look(1, Now { is_keeper_dead: true, ..CALM });
    assert!(!show.plays());
    assert_eq!(show.play.run.state().stage.as_str(), "high");
}

#[test]
fn a_line_of_a_scene_heard_near_is_marked_and_no_other() {
    let near = Show::begins("");
    assert_eq!(near.play.round.near.len(), 1);
    assert!(matches!(&near.play.round.near[0].0, Speaker::Character(who) if *who == name("baker")));
    let scene = "
    actors baker
    say baker \"One.\"";
    let bell = Bell {
        stages: &[("low", LOW), ("high", crate::meadow::WAY_OUT)],
        scene: Some(("chat", scene)),
        ..Bell::default()
    };
    let mut mission = bell.compiled();
    mission.scenes.get_mut(&name("chat")).unwrap().heard = Audience::All;
    let all = Play::begin(mission);
    assert_eq!((all.round.deeds.len(), all.round.near.len()), (1, 0));
}
