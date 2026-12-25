use mission::cast::Missing;

use super::*;
use crate::v026g::missions::posts::Stand;

fn name(word: &str) -> Name {
    Name::new(word).expect("a name")
}

/// The man at the gate, the one at the fire and the one at the yard, whose post counts for more than the fire.
const GATE: usize = 1;
const FIRE: usize = 2;
const YARD: usize = 3;

/// The gate of a camp is relieved every hundred seconds.
fn gate() -> Reliefs {
    let line = Line {
        site: name("camp"),
        post: name("gate"),
        every: Span { low: 100.0, high: 100.0 },
        others: vec![(name("yard"), 20), (name("fire"), 10)],
        draws: Draws::named(7, &["camp", "gate", "relief"]),
        state: State::Waits { until: Duration::from_secs(70) },
    };
    Reliefs { lines: vec![line] }
}

fn camp() -> Posts {
    let held = [("gate", GATE), ("fire", FIRE), ("yard", YARD)].map(|(post, man)| (name(post), Some(man)));
    [(name("camp"), PostTable::filled(held))].into()
}

/// The match at `s` seconds. `come`: whether he who is on his way is there. `troubled` and `dead` name men.
struct Scene {
    reliefs: Reliefs,
    posts: Posts,
    /// How the men miss one who does not come.
    missing: Option<Missing>,
    /// Whom a holder has missed so far.
    missed: Vec<Missed>,
}

impl Scene {
    fn new() -> Scene {
        Scene { reliefs: gate(), posts: camp(), missing: None, missed: Vec::new() }
    }

    fn look(&mut self, s: u64, come: bool, troubled: &[usize], dead: &[usize]) -> Vec<usize> {
        // The match says nothing of a death that nobody knows of: a dead man is at ease as far as his group knows.
        let is_at_ease = |man: usize| !troubled.contains(&man);
        let is_alive = |man: usize| !dead.contains(&man);
        let has_come = |_: usize, _: usize, _: &Name, _: &Name| come;
        let missing = |_: usize| self.missing;
        let at = Duration::from_secs(s);
        let look = Look { at, is_at_ease: &is_at_ease, is_alive: &is_alive, has_come: &has_come, missing: &missing };
        let looked = self.reliefs.look(&look, &mut self.posts);
        self.missed.extend(looked.missed);
        looked.changed
    }

    /// Who holds the gate and the fire, and who is on his way to the gate.
    fn told(&self) -> [Option<usize>; 3] {
        let camp = &self.posts[&name("camp")];
        [camp.holder(&name("gate")), camp.holder(&name("fire")), camp.claimant(&name("gate"))]
    }

    /// The man from the fire is on his way.
    fn walking() -> Scene {
        Scene::sets_out(Scene::new())
    }

    /// As [`Scene::walking`], with men who miss one who does not come after twenty seconds and send two to look.
    fn walking_counted() -> Scene {
        let mut scene = Scene::new();
        scene.missing = Some(Missing { after: Span { low: 20.0, high: 20.0 }, send: 2 });
        Scene::sets_out(scene)
    }

    fn sets_out(mut scene: Scene) -> Scene {
        assert!(scene.look(70, false, &[], &[]).is_empty());
        assert_eq!(scene.look(100, false, &[], &[]), [FIRE]);
        scene
    }
}

/// Thirty seconds ahead it is known that the man from the fire comes, whose post counts for least. He stands with the
/// other for six seconds, and only then the post is his, and the other goes to the fire.
#[test]
fn the_new_man_comes_first_stands_with_the_old_one_and_then_the_old_one_goes() {
    let mut scene = Scene::new();
    assert!(scene.look(69, false, &[], &[]).is_empty());
    assert_eq!(scene.reliefs.takes_part(FIRE, &scene.posts), None);
    assert!(scene.look(70, false, &[], &[]).is_empty());
    let from = Some(Duration::from_secs(100));
    assert_eq!([GATE, FIRE, YARD].map(|man| scene.reliefs.takes_part(man, &scene.posts)), [from, from, None]);
    assert!(scene.look(99, false, &[], &[]).is_empty());
    assert_eq!(scene.reliefs.goes_to(FIRE), None);
    assert_eq!(scene.look(100, false, &[], &[]), [FIRE]);
    assert_eq!(scene.reliefs.goes_to(FIRE), Some((&name("camp"), &name("gate"))));
    assert_eq!(scene.reliefs.changing_with(FIRE, &scene.posts), None);
    assert_eq!(scene.look(110, true, &[], &[]), [GATE, FIRE]);
    assert_eq!([GATE, FIRE, YARD].map(|man| scene.reliefs.changing_with(man, &scene.posts)), [Some(FIRE), Some(GATE), None]);
    assert!(scene.look(115, true, &[], &[]).is_empty());
    assert_eq!(scene.told(), [Some(GATE), Some(FIRE), Some(FIRE)], "the post is its holder's while they stand together");
    assert_eq!(scene.look(116, true, &[], &[]), [GATE, FIRE]);
    assert_eq!(scene.told(), [Some(FIRE), Some(GATE), None]);
    assert_eq!(scene.reliefs.takes_part(GATE, &scene.posts), None);
    // The next one comes in its time, again from the fire, at which the old one sits now.
    assert!(scene.look(186, false, &[], &[]).is_empty());
    assert_eq!(scene.look(216, false, &[], &[]), [GATE]);
}

#[test]
fn trouble_of_either_calls_the_relief_off_and_the_next_one_comes_in_its_time() {
    for troubled in [GATE, FIRE] {
        let mut scene = Scene::walking();
        assert_eq!(scene.look(101, false, &[troubled], &[]), [FIRE], "{troubled}");
        assert_eq!((scene.told(), scene.reliefs.goes_to(FIRE)), ([Some(GATE), Some(FIRE), None], None));
        assert!(scene.look(170, false, &[], &[]).is_empty());
        assert!(scene.look(171, false, &[], &[]).is_empty(), "drawn anew, thirty seconds ahead");
        assert_eq!(scene.look(201, false, &[], &[]), [FIRE]);
    }
}

#[test]
fn nothing_is_drawn_while_the_holder_knows_of_trouble() {
    let mut scene = Scene::new();
    assert!(scene.look(70, false, &[GATE], &[]).is_empty());
    assert_eq!(scene.reliefs.takes_part(FIRE, &scene.posts), None);
}

/// The one who comes stands at the post as with a man who lives, and they are mates while they should stand together:
/// that he gives no answer is for him to find. Nothing is handed over.
#[test]
fn a_new_man_stands_by_a_holder_who_was_killed_unseen_and_takes_nothing_from_him() {
    let mut scene = Scene::walking();
    assert_eq!(scene.look(110, true, &[], &[GATE]), [GATE, FIRE]);
    assert_eq!(scene.reliefs.changing_with(FIRE, &scene.posts), Some(GATE));
    assert!(scene.look(115, true, &[], &[GATE]).is_empty());
    assert_eq!(scene.look(116, true, &[], &[GATE]), [FIRE]);
    assert_eq!(scene.told(), [Some(GATE), Some(FIRE), None]);
}

/// He has missed the one who gave no answer, and is not at ease any more.
#[test]
fn a_relief_is_off_when_the_one_who_comes_misses_the_holder() {
    let mut scene = Scene::walking();
    let _ = scene.look(110, true, &[], &[GATE]);
    assert_eq!(scene.look(115, true, &[FIRE], &[GATE]), [FIRE]);
    assert_eq!((scene.reliefs.changing_with(FIRE, &scene.posts), scene.told()), (None, [Some(GATE), Some(FIRE), None]));
}

#[test]
fn whom_nobody_comes_to_relieve_stays() {
    let mut scene = Scene::walking();
    assert!(scene.look(219, false, &[], &[FIRE]).is_empty());
    assert_eq!(scene.look(220, false, &[], &[FIRE]), [FIRE]);
    assert_eq!(scene.told(), [Some(GATE), Some(FIRE), None]);
}

/// The guard's places are taken while the man is on his way, and the table drops his claim.
#[test]
fn a_relief_is_off_when_the_places_at_the_site_change_under_it() {
    let mut scene = Scene::walking();
    let camp = scene.posts.get_mut(&name("camp")).expect("the camp");
    let _ = camp.take(&[(YARD, Stand::At(name("gate"))), (GATE, Stand::At(name("yard")))]);
    assert_eq!(scene.look(101, true, &[], &[]), [FIRE]);
    assert_eq!(scene.told(), [Some(YARD), Some(FIRE), None]);
}

#[test]
fn a_holder_misses_the_one_who_does_not_come_in_time_and_sends_to_his_post() {
    let mut scene = Scene::walking_counted();
    assert!(scene.look(119, false, &[], &[]).is_empty() && scene.missed.is_empty());
    assert_eq!(scene.look(120, false, &[], &[]), [FIRE]);
    let missed = Missed { by: GATE, mate: FIRE, site: name("camp"), from: name("fire"), send: 2 };
    assert_eq!((scene.missed.as_slice(), scene.told()), ([missed].as_slice(), [Some(GATE), Some(FIRE), None]));
}

/// The match says nothing of a man killed unseen: who waits for him knows only that he does not come.
#[test]
fn a_man_killed_on_his_way_is_waited_for_until_he_is_missed() {
    let mut scene = Scene::walking_counted();
    assert!(scene.look(110, true, &[], &[FIRE]).is_empty());
    assert_eq!(scene.look(120, true, &[], &[FIRE]), [FIRE]);
    assert_eq!(scene.missed.len(), 1);
}

#[test]
fn a_relief_is_off_and_nobody_is_missed_once_the_group_knows_of_the_death_of_the_man_on_his_way() {
    let mut scene = Scene::walking_counted();
    assert_eq!(scene.look(110, false, &[FIRE], &[FIRE]), [FIRE]);
    assert!(scene.look(120, false, &[FIRE], &[FIRE]).is_empty());
    assert!(scene.missed.is_empty());
}

#[test]
fn nobody_is_missed_where_the_holder_knows_of_trouble_or_nobody_counts_the_time() {
    let mut troubled = Scene::walking_counted();
    assert_eq!(troubled.look(120, false, &[GATE], &[]), [FIRE]);
    assert!(troubled.missed.is_empty());

    let mut uncounted = Scene::walking();
    assert!(uncounted.look(219, false, &[], &[]).is_empty());
    assert_eq!(uncounted.look(220, false, &[], &[]), [FIRE]);
    assert!(uncounted.missed.is_empty());
}
