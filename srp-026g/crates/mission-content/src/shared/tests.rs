use std::collections::BTreeSet;

use mission::motions::{Act, Gesture, HandPlace, Opening, Pair, Pose, Work};
use mission::shared::{Heeds, 
    BarkRule, Bearing, Calm, Chat, Difficulty, Faction, Fight, Follow, Gear, Look, Pastime,
    Profile, Prop, Said, SaidBy, ShownName, Skill, SmallAct, SmallNoise, Tough, WornArtefact,
};
use mission::words::{
    Armour, Artefact, ArtefactWhen, BarePart, Bark, Base, BodyPart, Bracket, Caption, Gun, Noise, OpensFire, PropKind, Rest,
    Role, SkillFrom, Way,
};
use mission::{Metres, Name, Seconds, Shared, Span, Text};

use crate::files::Texts;
use crate::files::tests::{compiled, files, said};
use crate::read::asked;

pub(crate) const FACTIONS: &str = "format 1
faction loners emblem=\"loner\" dress=\"loner\" voice=\"loner\"
faction none
";
pub(crate) const PROPS: &str = "format 1
prop bottle hand model=\"bottle\" lies=\"bottle\"
prop jars find model=\"bottle\"
";
pub(crate) const LOOKS: &str = "format 1
name villager \"Villager\" faction=loners
look villager faction=loners role=camper tier-up=1 gun=\"carbine\" armour=heavy mask=#false wears=\"Pack-01 Pack-01\" without=\"back\" grenades=#true smoke=#true
look plain faction=loners role=rusher
";
pub(crate) const PROFILES: &str = "format 1
profile man {
    skill mid from=dial
    senses sight=70
    alertness notice=0.7 starts=wary
    fight leave-post=40 run-to-alarm=#true fire=free keep-behind=#true chosen-last=#true spots=#true unnoticed=#true grenade-first=#true
    follow near=4 far=9 wait-beyond=25 ahead=15
    calm stop=\"4 15\" turn=0.9
}
profile guide base=man {
    follow near=6
}
profile lookout base=guide {
    heeds near=4 noises=#true ducks=#true last=#true
    senses sight=90
    alertness starts=calm
}
profile nobody {
}
";
pub(crate) const DIFFICULTIES: &str = "format 1
difficulty normal {
    enemies skill=mid notice=1.0 startle=2 search=30 count=1.0
    humans respawn=10
}
difficulty hard {
    enemies skill=high notice=0.8 startle=1.2 search=45 count=1.5
    humans respawn=20
}
";
pub(crate) const PASTIMES: &str = "format 1
pastime talk men=\"2 4\" lasts=\"40 120\" {
    each pose=sit gun=down holding=bottle
    talk every=\"6 14\" gesture=wave
    act look every=\"5 9\"
    act sit_down every=\"15 30\"
    line kind=chat
    noise cough every=\"15 40\"
}
pastime rest men=\"2 2\" lasts=\"5 5.5\" {
}
";
pub(crate) const MOTIONS: &str = "format 1
pose stand
pose sit clip=\"sit_idle\" base=crouch for=stand on=seat gun=hidden height=\"0.38 0.56\" room=0.75 in=sit_down out=look alarm=look
gesture wave clip=\"sit_idle\" length=6 body=whole
gesture nod length=1.2
act look
act sit_down clip=\"sit_down\" length=3.5 mark=2 from=stand to=sit gun=ready
work mend clip=\"sit_idle\" round=5.2 base=crouch apart=0.6 usual=#true
work stir clip=\"sit_idle\" round=3 apart=0.5
pair delivery clip=\"sit_idle\" second=\"sit_down\" length=4.5 mark=2.5 apart=1 aside=0.5 usual=#true
pair pass clip=\"sit_idle\" second=\"sit_down\" length=6 mark=2.7 apart=1 wait-mark=0.4
opening pull clip=\"sit_idle\" length=1.6 mark=0.9 way=pull-right face=0.5 aside=-0.6 handle=0.1 gun=down usual=#true
opening push length=1.6 mark=0.9 face=0.36 aside=0.12 handle=0.12
";
pub(crate) const BARKS: &str = "event\twho\tvoice\tline\tcaption\tcooldown\tgroup
saw-you\tloners\tcalm\t\talarm\t30\tx
saw-you\tfriend\t\tThere!\tnone\t2.5
chat\tloners\t\tCold today.\tnone\t0
";

/// The small mission with these shared files.
fn texts() -> Texts {
    let mut texts = files();
    for (path, text) in [
        ("shared/factions.kdl", FACTIONS),
        ("shared/props.kdl", PROPS),
        ("shared/looks.kdl", LOOKS),
        ("shared/profiles.kdl", PROFILES),
        ("shared/difficulty.kdl", DIFFICULTIES),
        ("shared/pastimes.kdl", PASTIMES),
        ("shared/motions.kdl", MOTIONS),
        ("shared/barks.tsv", BARKS),
    ] {
        texts.insert(path.to_owned(), text.to_owned());
    }
    texts
}

fn shared() -> Shared {
    compiled(&texts(), super::read).unwrap()
}

fn name(word: &str) -> Name {
    Name::new(word).unwrap()
}

fn text(text: &str) -> String {
    text.to_owned()
}

fn span(low: f64, high: f64) -> Span {
    Span { low, high }
}

#[test]
fn everything_the_lists_have_for_the_shared_files_is_read() {
    shared();
    for block in [
        "factions",
        "props",
        "looks",
        "profiles",
        "difficulties",
        "pastimes",
        "motions",
    ] {
        // The format is read before the lines are.
        assert_eq!(asked::missed(block), [format!("{block}: format")]);
    }
    assert_eq!(asked::missed("barks"), [""; 0]);
}

#[test]
fn a_short_line_has_its_words_its_caption_and_its_pause() {
    let loners = || SaidBy::Faction(name("loners"));
    let expected = [
        BarkRule {
            event: Bark::SawYou,
            by: loners(),
            said: Said::Take(text("calm")),
            caption: Caption::Alarm,
            cooldown: Seconds(30.0),
            one_of_group: true,
        },
        BarkRule {
            event: Bark::SawYou,
            by: SaidBy::Friend,
            said: Said::Texts(vec![Text::read("There!").unwrap()]),
            caption: Caption::Nothing,
            cooldown: Seconds(2.5),
            one_of_group: false,
        },
        BarkRule {
            event: Bark::Chat,
            by: loners(),
            said: Said::Texts(vec![Text::read("Cold today.").unwrap()]),
            caption: Caption::Nothing,
            cooldown: Seconds(0.0),
            one_of_group: false,
        },
    ];
    assert_eq!(shared().barks, expected);
}

#[test]
fn a_short_line_is_a_take_of_somebody_with_a_voice_or_a_text() {
    let told = |more: &str| {
        let mut texts = texts();
        texts.insert("shared/barks.tsv".to_owned(), format!("{BARKS}{more}\n"));
        compiled(&texts, super::read).map(|shared| shared.barks)
    };
    let fits = |more: &str| told(more).is_ok();
    let slip = |slip: &str| Err(vec![format!("shared/barks.tsv:5: {slip}")]);
    let one = "a short line is a recorded take or a text: one of the cells 'voice' and 'line'";
    assert_eq!(told("shout\tloners\tcalm\tThere!\tnone\t5"), slip(one));
    assert_eq!(told("shout\tloners\t\t\tnone\t5"), slip(one));
    let voiceless = "the faction 'none' has no voice= for a recorded take: its short lines are texts, in the cell 'line'";
    assert_eq!(told("shout\tnone\tcalm\t\tnone\t5"), slip(voiceless));
    assert!(fits("shout\tnone\t\tThere!\tnone\t5"));
    let friend = "a friend of the players may be of a faction without a voice: his short lines are texts, in the cell 'line'";
    assert_eq!(told("shout\tfriend\tcalm\t\tnone\t5"), slip(friend));
    // Several texts for one event and the same men are one rule, with one pause.
    let chat = told("chat\tloners\t\tCold again.\tnone\t0").unwrap();
    let two = ["Cold today.", "Cold again."].map(|line| Text::read(line).unwrap());
    assert_eq!(chat.len(), 3);
    assert_eq!(chat[2].said, Said::Texts(two.to_vec()));
    let differs = "a line to choose from with the one at line 4: both have the same caption, cooldown and group";
    for how in ["alarm\t0", "none\t5", "none\t0\tx"] {
        let row = format!("chat\tloners\t\tCold again.\t{how}");
        assert_eq!(told(&row), slip(differs), "{how}");
    }
    let twice = |first| {
        slip(&format!(
            "this event has a rule for these men already (line {first}): only rows that all have a text are lines to choose from"
        ))
    };
    assert_eq!(told("chat\tloners\tcalm\t\tnone\t0"), twice(4));
    assert_eq!(told("saw-you\tloners\t\tThere!\tnone\t5"), twice(2));
    assert_eq!(told("saw-you\tloners\tcalm\t\tnone\t5"), twice(2));
}

#[test]
fn people_are_read_with_what_they_look_like() {
    let shared = shared();
    let loner = || Some(text("loner"));
    assert_eq!(
        shared.factions,
        [
            (
                name("loners"),
                Faction {
                    emblem: loner(),
                    dress: loner(),
                    voice: loner()
                }
            ),
            (
                name("none"),
                Faction {
                    emblem: None,
                    dress: None,
                    voice: None
                }
            ),
        ]
        .into()
    );
    let villager = ShownName {
        shown: Text::read("Villager").unwrap(),
        faction: name("loners"),
    };
    assert_eq!(shared.shown_names, [(name("villager"), villager)].into());
    let plain = Look {
        faction: name("loners"),
        role: Role::Rusher,
        gear: Gear::OfPlayers { tiers_up: 0 },
        gun: None,
        armour: None,
        mask: None,
        wears: vec![],
        without: BTreeSet::new(),
        grenades: None,
        smoke: None,
        tough: None,
        artefact: None,
    };
    let villager = Look {
        role: Role::Camper,
        gear: Gear::OfPlayers { tiers_up: 1 },
        gun: Some(text("carbine")),
        armour: Some(Armour::Heavy),
        mask: Some(false),
        wears: vec![text("Pack-01"), text("Pack-01")],
        without: [BarePart::Back].into(),
        grenades: Some(true),
        smoke: Some(true),
        tough: None,
        artefact: None,
        ..plain.clone()
    };
    assert_eq!(
        shared.looks,
        [(name("villager"), villager), (name("plain"), plain)].into()
    );
    let prop = |kind, lies| Prop {
        kind,
        model: text("bottle"),
        lies,
    };
    assert_eq!(
        shared.props,
        [
            (name("bottle"), prop(PropKind::Hand, Some(text("bottle")))),
            (name("jars"), prop(PropKind::Find, None)),
        ]
        .into()
    );
}

#[test]
fn a_profile_has_the_lines_of_its_bases_save_its_own() {
    let profiles = shared().profiles;
    let man = Profile {
        heeds: Default::default(),
        skill: Some(Skill {
            bracket: Bracket::Mid,
            from: Some(SkillFrom::Dial),
        }),
        sight: Some(Metres(70.0)),
        notice: Some(0.7),
        starts_wary: true,
        fight: Fight {
            leave_post: Some(Metres(40.0)),
            run_to_alarm: true,
            fire: Some(OpensFire::Free),
            keep_behind: true,
            chosen_last: true,
            spots: true,
            unnoticed: true,
            grenade_first: true,
        },
        follow: Follow {
            near: Some(Metres(4.0)),
            far: Some(Metres(9.0)),
            wait_beyond: Some(Metres(25.0)),
            ahead: Some(Metres(15.0)),
        },
        calm: Calm {
            stop: Some(span(4.0, 15.0)),
            turn: Some(0.9),
        },
    };
    // A line of its own is taken whole: nothing of the base's line is left in it.
    let guide = Profile {
        follow: Follow {
            near: Some(Metres(6.0)),
            ..Follow::default()
        },
        ..man.clone()
    };
    let lookout = Profile {
        sight: Some(Metres(90.0)),
        notice: None,
        starts_wary: false,
        heeds: Heeds { near: Some(Metres(4.0)), noises: true, ducks: true, last: true },
        ..guide.clone()
    };
    let nobody = Profile {
        heeds: Default::default(),
        skill: None,
        sight: None,
        notice: None,
        starts_wary: false,
        fight: Fight::default(),
        follow: Follow::default(),
        calm: Calm::default(),
    };
    let expected = [
        (name("man"), man),
        (name("guide"), guide),
        (name("lookout"), lookout),
        (name("nobody"), nobody),
    ];
    assert_eq!(profiles, expected.into());
}

#[test]
fn a_profile_is_not_its_own_base_and_starts_no_fight() {
    let with = |old: &str, new: &str| {
        let mut texts = texts();
        let profiles = texts.get_mut("shared/profiles.kdl").unwrap();
        assert_eq!(profiles.matches(old).count(), 1);
        *profiles = profiles.replace(old, new);
        compiled(&texts, super::read).unwrap_err()
    };
    let own_base =
        |line, name| format!("shared/profiles.kdl:{line}: the profile '{name}' is its own base");
    assert_eq!(
        with("profile man {", "profile man base=lookout {"),
        [
            own_base(2, "man"),
            own_base(10, "guide"),
            own_base(13, "lookout")
        ]
    );
    assert_eq!(
        with("profile nobody {", "profile nobody base=nobody {"),
        [own_base(18, "nobody")]
    );
    // One whose base is its own base is not told for it.
    assert_eq!(
        with(
            "profile nobody {",
            "profile nobody base=nobody {\n}\nprofile heir base=nobody {"
        ),
        [own_base(18, "nobody")]
    );
    assert_eq!(
        with("starts=calm", "starts=fighting"),
        ["shared/profiles.kdl:16: a group starts calm or wary, never fighting"]
    );
}

#[test]
fn a_level_has_its_numbers() {
    let normal = Difficulty {
        skill: Bracket::Mid,
        notice: 1.0,
        startle: Seconds(2.0),
        search: Seconds(30.0),
        count: 1.0,
        respawn: Seconds(10.0),
    };
    let hard = Difficulty {
        skill: Bracket::High,
        notice: 0.8,
        startle: Seconds(1.2),
        search: Seconds(45.0),
        count: 1.5,
        respawn: Seconds(20.0),
    };
    let levels = [(name("normal"), normal), (name("hard"), hard)];
    assert_eq!(shared().difficulties, levels.into());
}

#[test]
fn a_pastime_says_what_calm_men_do() {
    let act = |act, low, high| SmallAct {
        act: name(act),
        every: span(low, high),
    };
    let talk = Pastime {
        men: span(2.0, 4.0),
        lasts: span(40.0, 120.0),
        each: Some(Bearing {
            pose: name("sit"),
            gun: Some(Gun::Down),
            holding: Some(name("bottle")),
        }),
        talk: Some(Chat {
            every: span(6.0, 14.0),
            gesture: Some(name("wave")),
        }),
        acts: vec![act("look", 5.0, 9.0), act("sit_down", 15.0, 30.0)],
        noises: vec![SmallNoise { noise: Noise::Cough, every: span(15.0, 40.0) }],
        line: Some(Bark::Chat),
    };
    let rest = Pastime {
        men: span(2.0, 2.0),
        lasts: span(5.0, 5.5),
        each: None,
        talk: None,
        acts: vec![],
        noises: vec![],
        line: None,
    };
    assert_eq!(
        shared().pastimes,
        [(name("talk"), talk), (name("rest"), rest)].into()
    );
}

#[test]
fn a_mark_lies_inside_its_motion() {
    for (line, old, new) in [
        (7, "length=3.5 mark=2", "length=3.5 mark=3.6"),
        (7, "length=3.5 mark=2", "mark=2"),
        (10, "length=4.5 mark=2.5", "length=4.5 mark=5"),
        (12, "mark=0.9 way=pull-right", "mark=2 way=pull-right"),
    ] {
        let mut texts = texts();
        let motions = texts.get_mut("shared/motions.kdl").unwrap();
        assert_eq!(motions.matches(old).count(), 1, "{old}");
        *motions = motions.replace(old, new);
        let told = "the mark lies inside the motion: it needs length=, and is not after it";
        let told = vec![format!("shared/motions.kdl:{line}: {told}")];
        assert_eq!(compiled(&texts, super::read), Err(told));
    }
    let mut texts = texts();
    let motions = texts.get_mut("shared/motions.kdl").unwrap();
    *motions = motions.replace("length=3.5 mark=2", "length=3.5 mark=3.5");
    assert!(compiled(&texts, super::read).is_ok());
}

#[test]
fn every_kind_of_motion_is_read() {
    let motions = shared().motions;
    let idle = || text("sit_idle");
    let stand = Pose {
        clip: None,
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
    let sit = Pose {
        clip: Some(idle()),
        base: Base::Crouch,
        stands_for: Some(name("stand")),
        on: Some(Rest::Seat),
        gun: Some(Gun::Hidden),
        height: Some(span(0.38, 0.56)),
        room: Some(Metres(0.75)),
        into: Some(name("sit_down")),
        out: Some(name("look")),
        alarm: Some(name("look")),
    };
    assert_eq!(
        motions.poses,
        [(name("stand"), stand), (name("sit"), sit)].into()
    );
    let gesture = |clip, length, body| Gesture {
        clip,
        length: Seconds(length),
        body,
    };
    assert_eq!(
        motions.gestures,
        [
            (name("wave"), gesture(Some(idle()), 6.0, BodyPart::Whole)),
            (name("nod"), gesture(None, 1.2, BodyPart::Arms)),
        ]
        .into()
    );
    let look = Act {
        clip: None,
        length: None,
        mark: None,
        from: None,
        to: None,
        gun: None,
    };
    let sit_down = Act {
        clip: Some(text("sit_down")),
        length: Some(Seconds(3.5)),
        mark: Some(Seconds(2.0)),
        from: Some(name("stand")),
        to: Some(name("sit")),
        gun: Some(Gun::Ready),
    };
    assert_eq!(
        motions.acts,
        [(name("look"), look), (name("sit_down"), sit_down)].into()
    );
    let work = |round, base, apart, usual| Work {
        clip: idle(),
        round: Seconds(round),
        base,
        apart: Metres(apart),
        usual,
    };
    assert_eq!(
        motions.works,
        [
            (name("mend"), work(5.2, Base::Crouch, 0.6, true)),
            (name("stir"), work(3.0, Base::Stand, 0.5, false)),
        ]
        .into()
    );
    let pair = |length, mark, aside, usual, wait_mark: Option<f64>| Pair {
        clips: [idle(), text("sit_down")],
        length: Seconds(length),
        mark: Seconds(mark),
        apart: Metres(1.0),
        aside: Metres(aside),
        usual,
        wait_mark: wait_mark.map(Seconds),
    };
    assert_eq!(
        motions.pairs,
        [
            (name("delivery"), pair(4.5, 2.5, 0.5, true, None)),
            (name("pass"), pair(6.0, 2.7, 0.0, false, Some(0.4))),
        ]
        .into()
    );
    let opening = |clip, way, [face, aside, handle]: [f64; 3], gun, usual| Opening {
        clip,
        length: Seconds(1.6),
        mark: Seconds(0.9),
        way,
        stand: Some(HandPlace { face: Metres(face), aside: Metres(aside), handle: Metres(handle) }),
        gun,
        usual,
    };
    assert_eq!(
        motions.openings,
        [
            (name("pull"), opening(Some(idle()), Way::PullRight, [0.5, -0.6, 0.1], Some(Gun::Down), true)),
            (name("push"), opening(None, Way::Push, [0.36, 0.12, 0.12], None, false)),
        ]
        .into()
    );
}

#[test]
fn a_look_is_dressed_for_the_players_or_for_one_level_always() {
    let look = |values: &str| {
        let mut texts = texts();
        let looks = LOOKS.replace("role=rusher", &format!("role=rusher {values}"));
        texts.insert("shared/looks.kdl".to_owned(), looks);
        compiled(&texts, super::read).map(|shared| shared.looks[&name("plain")].clone())
    };
    let gear = |values: &str| look(values).unwrap().gear;
    assert_eq!(gear("tier-up=2"), Gear::OfPlayers { tiers_up: 2 });
    assert_eq!(gear("gear=0"), Gear::OfLevel(0));
    let both = "shared/looks.kdl:4: gear= is the level that a look is always dressed for, and tier-up= counts from the players' own: one of the two";
    assert_eq!(look("gear=6 tier-up=1"), Err(vec![both.to_owned()]));
    let bare = look("without=\"gloves helmet\"").unwrap().without;
    assert_eq!(bare, [BarePart::Helmet, BarePart::Gloves].into());
}

#[test]
fn a_look_says_how_tough_its_man_is_and_which_artefact_he_fires() {
    let written = |values: &str| {
        let mut texts = texts();
        let looks = LOOKS.replace("role=rusher", &format!("role=rusher {values}"));
        texts.insert("shared/looks.kdl".to_owned(), looks);
        texts
    };
    let look = |values: &str| compiled(&written(values), super::read).map(|shared| shared.looks[&name("plain")].clone());
    let boss = look("tough=2.25 artefact=onyx artefact-when=hit").unwrap();
    assert_eq!(boss.tough, Some(Tough(225)));
    assert_eq!(boss.artefact, Some(WornArtefact { kind: Artefact::Onyx, when: ArtefactWhen::Hit }));
    let unsaid = look("artefact=larkspur").unwrap().artefact.unwrap();
    assert_eq!((unsaid.kind, unsaid.when), (Artefact::Larkspur, ArtefactWhen::Hurt));
    for beyond in ["tough=0.9", "tough=2.8", "artefact=sponge"] {
        assert_eq!(said(&written(beyond)).len(), 1, "{beyond}");
    }
    let alone = "shared/looks.kdl:4: artefact-when= says when a man fires his artifact: give him one with artefact=";
    assert_eq!(look("artefact-when=hit"), Err(vec![alone.to_owned()]));
}

/// The servers ask for a factor above nothing, a very small number is nothing to them, and a very large one is a time
/// that they cannot count.
#[test]
fn a_factor_on_the_time_to_be_sure_or_to_turn_has_a_floor_and_a_ceiling() {
    for (path, written) in [
        ("shared/profiles.kdl", "notice=0.7"),
        ("shared/profiles.kdl", "turn=0.9"),
        ("shared/difficulty.kdl", "notice=0.8"),
    ] {
        for (beyond, bound) in [("0.01", "0.1"), ("11", "over 10")] {
            let mut texts = texts();
            let file = texts.get_mut(path).unwrap();
            let (key, _) = written.split_once('=').unwrap();
            *file = file.replace(written, &format!("{key}={beyond}"));
            let told = said(&texts);
            assert_eq!(told.len(), 1, "{path} {key}={beyond}: {told:?}");
            assert!(told[0].contains(bound), "{}", told[0]);
        }
    }
}

#[test]
fn a_follower_keeps_from_near_to_far() {
    let told = |follow: &str| {
        let mut texts = texts();
        let profiles =
            format!("format 1\nprofile man {{\n    follow {follow}\n}}\nprofile guide {{\n}}\n");
        texts.insert("shared/profiles.kdl".to_owned(), profiles);
        compiled(&texts, super::read).err().unwrap_or_default()
    };
    let refused = |near: u32, far: u32| {
        vec![format!(
            "shared/profiles.kdl:3: he follows from {near} m on, and no further than {far} m: near= is under far="
        )]
    };
    assert_eq!(told("near=4 far=9"), [""; 0]);
    // What is left out is the usual distance.
    assert_eq!(told("near=12"), refused(12, 9));
    assert_eq!(told("far=4"), refused(4, 4));
}
