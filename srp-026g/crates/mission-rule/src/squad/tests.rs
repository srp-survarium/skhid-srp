mod helper;

use super::*;
use crate::tables::{Character, Point};
use crate::value::Value;
use crate::{Command, Landing, PointRow, Verdict};

const FALLEN: usize = 0;
const MATE: usize = 1;
const THIRD: usize = 2;
/// A place of the story's.
const BODY: usize = 3;

fn place(at: usize) -> Place {
    Place::new(at as u8).unwrap()
}

fn tables() -> Tables {
    let bodies = [place(BODY)].into_iter().collect();
    let point = Point::at([0.0, 0.0, 0.0], 0.0).unwrap();
    Tables::of(bodies, &[point], &[Character::default()], &[]).unwrap()
}

/// A squad and the game about it. Each step is one of the game's ticks later.
struct Game {
    rule: State,
    members: [Member; PLACES as usize],
    now: u32,
}

impl Game {
    /// Players at these places, a metre from one another, each with a medkit.
    fn of(players: &[usize]) -> Self {
        let mut members = [Member::Absent; PLACES as usize];
        for &at in players {
            let feet = [at as f32, 0.0, 0.0];
            let alive = Alive { hit_dead: false, feet, ahead: [0.0, 1.0], uses: None, room: true, medkit: true };
            members[at] = Member::Alive(alive);
        }
        Self { rule: State::EMPTY, members, now: 1_000 }
    }

    fn player(&mut self, at: usize) -> &mut Alive {
        match &mut self.members[at] {
            Member::Alive(alive) => alive,
            other => panic!("place {at}: {other:?}"),
        }
    }

    /// One step, and what the game does with its word that the rule reads back: it takes the deferred death of one
    /// who rises back.
    fn steps(&mut self) -> Actions {
        let actions = self.rule.step_squad(&tables(), self.now, &self.members);
        for at in 0..PLACES as usize {
            if actions.act(place(at)) == Some(Act::Rise) {
                self.player(at).hit_dead = false;
            }
        }
        actions
    }

    /// What the step does with each of these places, `ms` later.
    fn after<const N: usize>(&mut self, ms: u32, of: [usize; N]) -> [Option<Act>; N] {
        self.now += ms;
        let actions = self.steps();
        of.map(|at| actions.act(place(at)))
    }

    fn step(&mut self, at: usize) -> Option<Act> {
        self.after(50, [at])[0]
    }

    fn stance(&self, at: usize) -> Stance {
        self.rule.stance(place(at))
    }

    /// The player at `at` is hit dead. What the step does with him.
    fn kill(&mut self, at: usize) -> Option<Act> {
        self.player(at).hit_dead = true;
        self.step(at)
    }

    fn command(&mut self, command: Command) {
        for value in command.values() {
            self.rule.step(&tables(), self.now, place(0), value);
        }
    }

    /// `by` holds the use key on the fallen player for so long, step by step: whether he got up in it, and whose medkit went.
    fn helped(&mut self, by: usize, ms: u32) -> (bool, Vec<usize>) {
        self.player(by).uses = Some(place(FALLEN));
        let until = self.now + ms;
        let mut spent = Vec::new();
        let mut rose = false;
        while self.now < until {
            self.now += 50;
            let actions = self.steps();
            rose |= actions.act(place(FALLEN)) == Some(Act::Rise);
            spent.extend((0..PLACES as usize).filter(|&at| actions.spends(place(at))));
        }
        // He lets go, and a step has seen it.
        self.player(by).uses = None;
        self.step(FALLEN);
        (rose, spent)
    }
}

#[test]
fn a_player_hit_dead_falls_only_beside_a_mate_who_stands_and_with_a_medkit_in_the_squad() {
    let mut pair = Game::of(&[FALLEN, MATE]);
    assert_eq!(pair.kill(FALLEN), Some(Act::Fall));
    assert!(matches!(pair.stance(FALLEN), Stance::Down { help: None, .. }));
    let mut alone = Game::of(&[FALLEN]);
    assert_eq!(alone.kill(FALLEN), Some(Act::Die));
    let mut without = Game::of(&[FALLEN, MATE]);
    (without.player(FALLEN).medkit, without.player(MATE).medkit) = (false, false);
    assert_eq!(without.kill(FALLEN), Some(Act::Die));
}

/// The order of the places changes nothing.
#[test]
fn two_hit_dead_at_once_with_nobody_else_standing_both_die() {
    let mut pair = Game::of(&[FALLEN, MATE]);
    (pair.player(FALLEN).hit_dead, pair.player(MATE).hit_dead) = (true, true);
    assert_eq!(pair.after(50, [FALLEN, MATE]), [Some(Act::Die); 2]);
    let mut three = Game::of(&[FALLEN, MATE, THIRD]);
    (three.player(FALLEN).hit_dead, three.player(MATE).hit_dead) = (true, true);
    assert_eq!(three.after(50, [FALLEN, MATE]), [Some(Act::Fall); 2]);
}

#[test]
fn a_mate_who_holds_the_use_key_for_five_seconds_gets_him_up() {
    let mut game = Game::of(&[FALLEN, MATE]);
    game.kill(FALLEN);
    assert_eq!(game.helped(MATE, HELP_MS - 100), (false, vec![]));
    assert_eq!(game.helped(MATE, HELP_MS - 100), (false, vec![]), "a help that was let go starts anew");
    assert_eq!(game.helped(MATE, HELP_MS + 100), (true, vec![FALLEN]), "his own medkit first");
    let Stance::Rising { since, by: None } = game.stance(FALLEN) else { panic!("{:?}", game.stance(FALLEN)) };
    // The game keeps his mark until he stands.
    assert_eq!(game.after(since + SquadClip::Alone.ms() - game.now - 50, [FALLEN]), [None]);
    assert_eq!(game.step(FALLEN), Some(Act::Stand));
    assert_eq!(game.stance(FALLEN), Stance::Stands);
}

/// One who is getting up counts as standing, though the game keeps his mark until he stands.
#[test]
fn a_mate_hit_dead_while_the_other_gets_up_falls() {
    let mut game = Game::of(&[FALLEN, MATE]);
    game.kill(FALLEN);
    assert_eq!(game.helped(MATE, HELP_MS + 100), (true, vec![FALLEN]));
    assert!(matches!(game.stance(FALLEN), Stance::Rising { .. }));
    assert_eq!(game.kill(MATE), Some(Act::Fall));
}

/// A squad whose mate has just helped the fallen player up, who is on his way to his feet.
fn rising(players: &[usize]) -> Game {
    let mut game = Game::of(players);
    game.kill(FALLEN);
    assert!(game.helped(MATE, HELP_MS + 100).0);
    assert!(matches!(game.stance(FALLEN), Stance::Rising { .. }));
    game
}

/// The game's deferred death spares one who lies from every other hit: the rule hears of none that would end him.
#[test]
fn a_hit_on_one_who_lies_changes_nothing() {
    let mut game = Game::of(&[FALLEN, MATE]);
    game.kill(FALLEN);
    let lies = game.stance(FALLEN);
    game.rule.hit(place(FALLEN));
    assert_eq!(game.step(FALLEN), None);
    assert_eq!(game.stance(FALLEN), lies);
}

#[test]
fn a_hit_on_one_who_is_pulled_up_leaves_him_getting_up() {
    let mut game = rising(&[FALLEN, MATE]);
    let up = game.stance(FALLEN);
    game.rule.hit(place(FALLEN));
    assert_eq!(game.step(FALLEN), None);
    assert_eq!(game.stance(FALLEN), up);
}

/// He falls anew while a mate stands and the squad has a medkit: that is another fall of the same life, and nobody has
/// died. His helper is free.
#[test]
fn one_hit_dead_while_he_is_pulled_up_falls_anew() {
    let mut game = rising(&[FALLEN, MATE]);
    let blow = Blow { by: Some(place(THIRD)), ..Blow::default() };
    game.rule.hit_dead(place(FALLEN), blow);
    assert_eq!(game.kill(FALLEN), Some(Act::Fall));
    assert!(matches!(game.stance(FALLEN), Stance::Down { help: None, .. }));
    assert_eq!((game.rule.got_up(place(FALLEN)), game.rule.engaged(place(MATE))), (1, None));
    assert_eq!(game.after(DOWN_MS, [FALLEN]), [Some(Act::Die)], "his time runs anew");
}

/// With the medkit that was spent on him the last of the squad's: the death counts, with its blow.
#[test]
fn one_hit_dead_while_he_is_pulled_up_dies_when_no_medkit_is_left() {
    let mut game = Game::of(&[FALLEN, MATE]);
    game.player(MATE).medkit = false;
    game.kill(FALLEN);
    assert!(game.helped(MATE, HELP_MS + 100).0);
    game.player(FALLEN).medkit = false;
    let blow = Blow { by: Some(place(THIRD)), ..Blow::default() };
    game.rule.hit_dead(place(FALLEN), blow);
    game.player(FALLEN).hit_dead = true;
    game.now += 50;
    let actions = game.steps();
    assert_eq!((actions.act(place(FALLEN)), actions.blow(place(FALLEN))), (Some(Act::Die), Some(blow)));
}

/// He counts as standing while he is pulled up, until a deadly hit: with both hit dead at once nobody is left.
#[test]
fn a_helper_and_the_one_he_pulls_hit_dead_at_once_both_die() {
    let mut game = rising(&[FALLEN, MATE]);
    (game.player(FALLEN).hit_dead, game.player(MATE).hit_dead) = (true, true);
    assert_eq!(game.after(50, [FALLEN, MATE]), [Some(Act::Die); 2]);
}

/// Another who holds the key takes over at once, also when the time is over.
#[test]
fn a_second_helper_takes_over_when_the_first_breaks_off() {
    let mut game = Game::of(&[FALLEN, MATE, THIRD]);
    // On the fallen player's other side, so that both reach him.
    game.player(THIRD).feet = [-1.0, 0.0, 0.0];
    game.kill(FALLEN);
    game.after(DOWN_MS - 1_000, [FALLEN]);
    (game.player(MATE).uses, game.player(THIRD).uses) = (Some(place(FALLEN)), Some(place(FALLEN)));
    game.step(FALLEN);
    game.after(2_000, [FALLEN]);
    game.rule.hit(place(MATE));
    assert_eq!(game.step(FALLEN), None);
    assert!(matches!(game.stance(FALLEN), Stance::Down { help: Some(Help { by, .. }), .. } if by == place(THIRD)));
}

#[test]
fn a_hit_on_the_helper_or_a_step_out_of_reach_breaks_the_help() {
    let ways: [fn(&mut Game); 2] =
        [|game| game.rule.hit(place(MATE)), |game| game.player(MATE).feet = [REACH_M + 0.1, 0.0, 0.0]];
    for breaks in ways {
        let mut game = Game::of(&[FALLEN, MATE]);
        game.kill(FALLEN);
        game.player(MATE).uses = Some(place(FALLEN));
        game.step(FALLEN);
        assert!(matches!(game.stance(FALLEN), Stance::Down { help: Some(_), .. }));
        breaks(&mut game);
        game.step(FALLEN);
        assert!(matches!(game.stance(FALLEN), Stance::Down { help: None, .. }), "{:?}", game.stance(FALLEN));
    }
}

#[test]
fn the_medkit_is_asked_for_again_when_the_help_is_done() {
    let mut game = Game::of(&[FALLEN, MATE]);
    game.player(FALLEN).medkit = false;
    game.kill(FALLEN);
    assert_eq!(game.helped(MATE, HELP_MS + 100), (true, vec![MATE]), "the helper's, when he has none");
    let mut game = Game::of(&[FALLEN, MATE]);
    game.player(FALLEN).medkit = false;
    game.kill(FALLEN);
    game.helped(MATE, HELP_MS - 100);
    game.player(MATE).uses = Some(place(FALLEN));
    game.step(FALLEN);
    game.player(MATE).medkit = false;
    assert_eq!(game.helped(MATE, HELP_MS + 100), (false, vec![]));
    assert!(matches!(game.stance(FALLEN), Stance::Down { .. }));
}

#[test]
fn he_dies_when_his_time_is_over_unless_somebody_is_helping_him_then() {
    let mut left = Game::of(&[FALLEN, MATE]);
    left.kill(FALLEN);
    assert_eq!(left.after(DOWN_MS - 50, [FALLEN]), [None]);
    assert_eq!(left.after(50, [FALLEN]), [Some(Act::Die)]);
    let mut late = Game::of(&[FALLEN, MATE]);
    late.kill(FALLEN);
    late.after(DOWN_MS - 1_000, [FALLEN]);
    assert_eq!(late.helped(MATE, 3_000), (false, vec![]));
    assert!(matches!(late.stance(FALLEN), Stance::Dying), "the help broke off after his time: {:?}", late.stance(FALLEN));
    let mut held = Game::of(&[FALLEN, MATE]);
    held.kill(FALLEN);
    held.after(DOWN_MS - 1_000, [FALLEN]);
    assert_eq!(held.helped(MATE, HELP_MS + 100), (true, vec![FALLEN]));
}

#[test]
fn giving_up_kills_one_who_lies_and_one_whom_his_own_key_hit_dead() {
    let mut lies = Game::of(&[FALLEN, MATE]);
    lies.kill(FALLEN);
    lies.rule.gives_up(place(FALLEN));
    assert_eq!(lies.step(FALLEN), Some(Act::Die));
    let mut stands = Game::of(&[FALLEN, MATE]);
    stands.rule.gives_up(place(FALLEN));
    assert_eq!(stands.kill(FALLEN), Some(Act::Die), "he does not fall by his own key");
    let mut protected = Game::of(&[FALLEN, MATE]);
    protected.rule.gives_up(place(FALLEN));
    protected.step(FALLEN);
    assert_eq!(protected.kill(FALLEN), Some(Act::Fall), "a key that hit nobody is forgotten with the step");
}

#[test]
fn after_the_fight_no_clock_and_no_key_kills() {
    for end in [Command::FightEnded, Command::End(Verdict::Won)] {
        let mut game = Game::of(&[FALLEN, MATE]);
        game.kill(FALLEN);
        game.command(end);
        game.rule.gives_up(place(FALLEN));
        assert_eq!(game.after(2 * DOWN_MS, [FALLEN]), [None], "{end:?}");
        assert!(matches!(game.stance(FALLEN), Stance::Down { .. }));
    }
    let mut game = Game::of(&[FALLEN, MATE, THIRD]);
    game.command(Command::FightEnded);
    assert_eq!(game.kill(FALLEN), Some(Act::Fall), "one hit dead then is judged as before");
    assert_eq!(Value::parse(0x14).map(Value::byte), Some(0x14));
}

#[test]
fn a_player_who_is_gone_is_forgotten_and_the_storys_bodies_never_fall() {
    let mut game = Game::of(&[FALLEN, MATE, BODY]);
    assert_eq!(game.kill(BODY), None);
    assert!(!game.rule.holds(&tables(), place(BODY), true));
    assert!(game.rule.holds(&tables(), place(FALLEN), true), "a player is held until the rule has decided");
    game.kill(FALLEN);
    game.members[FALLEN] = Member::Absent;
    game.step(FALLEN);
    assert_eq!(game.stance(FALLEN), Stance::Stands);
    assert_eq!(game.kill(MATE), Some(Act::Die), "neither the one who left nor the story's body stands by him");
}

/// What the games show a player is what the step lets him do.
#[test]
fn who_is_told_that_he_could_help_can_and_nobody_else() {
    type Change = fn(&mut Game);
    let cases: [(&str, Change, Option<Medkit>); 8] = [
        ("the fallen player has a medkit", |_| {}, Some(Medkit::TheFallens)),
        ("the helper alone has one", |game| game.player(FALLEN).medkit = false, Some(Medkit::TheHelpers)),
        ("neither has one", |game| (game.player(FALLEN).medkit, game.player(MATE).medkit) = (false, false), Some(Medkit::Nobodys)),
        ("too far", |game| game.player(MATE).feet = [REACH_M + 1.1, 0.0, 0.0], None),
        ("he is hit dead himself", |game| game.player(MATE).hit_dead = true, None),
        ("the other stands", |game| game.rule.squad.stances[FALLEN] = Stance::Stands, None),
        ("the other gets up", |game| game.rule.squad.stances[FALLEN] = Stance::Rising { since: 0, by: None }, None),
        ("he gets up himself", |game| game.rule.squad.stances[MATE] = Stance::Rising { since: 0, by: None }, None),
    ];
    for (what, change, told) in cases {
        let mut game = Game::of(&[FALLEN, MATE, THIRD]);
        game.kill(FALLEN);
        change(&mut game);
        let (lies, helper) = (*game.player(FALLEN), *game.player(MATE));
        assert_eq!(game.rule.could_help(place(MATE), &helper, place(FALLEN), &lies), told, "{what}");
        game.player(MATE).uses = Some(place(FALLEN));
        game.step(FALLEN);
        let begins = matches!(game.stance(FALLEN), Stance::Down { help: Some(Help { by, .. }), .. } if by == place(MATE));
        assert_eq!(begins, told.is_some_and(|medkit| medkit != Medkit::Nobodys), "{what}");
    }
}

/// What he was hit dead with is his death's as he dies of it, whoever hit him is gone by then, and nobody's if he is helped up.
#[test]
fn a_death_is_told_with_its_blow_when_he_dies_and_only_then() {
    let blow = Blow { by: Some(place(9)), headshot: true, ..Blow::default() };
    let fallen = |players: &[usize]| {
        let mut game = Game::of(players);
        game.rule.hit_dead(place(FALLEN), blow);
        game.kill(FALLEN);
        game
    };
    let told = |game: &mut Game| {
        game.now += 50;
        let actions = game.rule.step_squad(&tables(), game.now, &game.members);
        (actions.act(place(FALLEN)), actions.blow(place(FALLEN)))
    };
    let mut game = fallen(&[FALLEN, MATE]);
    assert_eq!(told(&mut game), (None, None), "he lies");
    game.now += DOWN_MS;
    assert_eq!(told(&mut game), (Some(Act::Die), Some(blow)));
    assert_eq!(told(&mut game), (None, None), "once");

    let mut game = fallen(&[FALLEN, MATE]);
    game.helped(MATE, HELP_MS + 100);
    game.player(FALLEN).hit_dead = false;
    game.after(SquadClip::Alone.ms(), []);
    assert_eq!((game.stance(FALLEN), game.rule.got_up(place(FALLEN))), (Stance::Stands, 1));
    game.player(FALLEN).hit_dead = true;
    game.now += 50;
    game.rule.gives_up(place(FALLEN));
    assert_eq!(told(&mut game), (Some(Act::Die), None), "the blow that he was helped up from is not what he dies of");

    let mut game = Game::of(&[FALLEN, MATE]);
    game.rule.hit_dead(place(FALLEN), blow);
    assert_eq!((told(&mut game), game.rule), ((None, None), State::EMPTY), "he stands, so nobody hit him dead");

    let mut game = fallen(&[FALLEN, MATE]);
    game.members[FALLEN] = Member::Absent;
    told(&mut game);
    assert_eq!(game.rule, State::EMPTY, "he left as he lay");
}

/// How far past one who lies at the origin somebody looks who has his eye 1.6 m above the ground, 1.5 m away from him.
fn looking(look: [f32; 3]) -> Option<f32> {
    let length = look.iter().map(|n| n * n).sum::<f32>().sqrt();
    looks_past([0.0, 1.6, -1.5], look.map(|n| n / length), [0.0; 3])
}

#[test]
fn a_mate_looks_at_a_fallen_player_from_his_boots_to_his_middle() {
    for look in [[0.0, -1.6, 1.5], [0.0, -0.6, 1.5], [0.2, -1.0, 1.5]] {
        assert!(looking(look).is_some_and(|past| past < 0.05), "{look:?}");
    }
}

#[test]
fn a_mate_who_looks_over_him_past_him_or_away_does_not() {
    for look in [[0.0, 0.0, 1.0], [0.8, -0.6, 1.5], [0.0, 1.0, 1.0], [0.0, -0.6, -1.5], [1.0, 0.0, 0.0]] {
        assert_eq!(looking(look), None, "{look:?}");
    }
}

#[test]
fn a_mate_who_stands_over_him_looks_down_at_him() {
    let past = looks_past([0.1, 1.6, 0.0], [0.0, -1.0, 0.0], [0.0; 3]);
    assert!(past.is_some_and(|past| past < 0.02));
}

#[test]
fn a_fallen_player_plays_his_fall_and_then_lies() {
    let mut game = Game::of(&[FALLEN, MATE]);
    assert_eq!(game.rule.clip(place(FALLEN), game.now), None);
    game.kill(FALLEN);
    let fell = game.now;
    let lies_from = fell + SquadClip::Fall.ms();
    assert_eq!(game.rule.clip(place(FALLEN), fell), Some((SquadClip::Fall, fell)));
    assert_eq!(game.rule.clip(place(FALLEN), lies_from - 1), Some((SquadClip::Fall, fell)));
    assert_eq!(game.rule.clip(place(FALLEN), lies_from), Some((SquadClip::Lie, lies_from)));
    assert_eq!(game.rule.clip(place(FALLEN), lies_from + 20_000), Some((SquadClip::Lie, lies_from)));
}

/// He lies on his right with his chest ahead and to the left and his feet to the left, as he fell facing `ahead`.
#[test]
fn a_mate_at_his_belly_or_feet_pulls_him_up_and_one_behind_him_does_not() {
    // The way he faced as he fell, where the mate kneels from him (x, z), and the clip that he gets up by.
    let cases = [
        ([0.0, 1.0], [-1.0, 0.0], SquadClip::Pulled),
        ([0.0, 1.0], [0.0, 1.0], SquadClip::Pulled),
        ([0.0, 1.0], [1.0, 0.0], SquadClip::Alone),
        ([0.0, 1.0], [0.0, -1.0], SquadClip::Alone),
        // Turned a quarter to the right, his left is where ahead was.
        ([1.0, 0.0], [0.0, 1.0], SquadClip::Pulled),
        ([1.0, 0.0], [0.0, -1.0], SquadClip::Alone),
        ([0.0, -1.0], [1.0, 0.0], SquadClip::Pulled),
    ];
    for (ahead, [x, z], clip) in cases {
        let mut game = Game::of(&[FALLEN, MATE]);
        game.player(FALLEN).ahead = ahead;
        game.player(MATE).feet = [x, 0.0, z];
        game.kill(FALLEN);
        assert_eq!(game.helped(MATE, HELP_MS + 100), (true, vec![FALLEN]), "{ahead:?} {x} {z}");
        let by = (clip == SquadClip::Pulled).then_some(place(MATE));
        let Stance::Rising { since, by: pulled_by } = game.stance(FALLEN) else { panic!("{:?}", game.stance(FALLEN)) };
        assert_eq!((pulled_by, game.rule.clip(place(FALLEN), game.now)), (by, Some((clip, since))), "{ahead:?} {x} {z}");
        assert_eq!(game.after(since + clip.ms() - game.now - 50, [FALLEN]), [None], "{clip:?}");
        assert_eq!(game.step(FALLEN), Some(Act::Stand), "{clip:?}");
        assert_eq!(game.rule.clip(place(FALLEN), game.now), None);
    }
}

/// The content makes the clips and says how long each is and where it leaves him.
#[test]
fn the_clips_are_as_long_and_turn_him_as_the_content_says() {
    let rows = include_str!("../../../../scripts/downed/clips.tsv").lines().filter(|line| !line.starts_with('#'));
    let said: Vec<(u32, i16)> = rows
        .map(|row| {
            let cells: Vec<&str> = row.split('\t').collect();
            (cells[1].parse().unwrap(), cells[4].parse().unwrap())
        })
        .collect();
    assert_eq!(said, SquadClip::ALL.map(|clip| (clip.ms(), clip.turn_degrees())));
}

#[test]
fn a_helper_who_is_set_down_elsewhere_lets_go() {
    let mut game = Game::of(&[FALLEN, MATE]);
    game.kill(FALLEN);
    game.player(MATE).uses = Some(place(FALLEN));
    game.step(FALLEN);
    assert!(matches!(game.stance(FALLEN), Stance::Down { help: Some(_), .. }));
    let to = Some(Landing::on(PointRow::new(0).expect("a row")));
    game.command(Command::Teleport { place: place(MATE), to });
    // His game has not moved him yet: the help ends by the command alone.
    game.step(FALLEN);
    assert!(matches!(game.stance(FALLEN), Stance::Down { help: None, .. }), "{:?}", game.stance(FALLEN));
}
