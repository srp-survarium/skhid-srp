//! The keys played against a small copy of the game: its two sets of keys,
//! the holds of `hold_keys.rs`, and the replies each call brings, through
//! `Message::parse`.
use super::super::message::Message;
use super::*;
use std::collections::BTreeMap;

/// `rows.py rows` and `names`: the rows the game lists, in its order, each
/// with its default key.
const ROWS: [(u32, u32, u32, &str, &str); 70] = [
    (11, 2, 1, "Forward", "kW"),
    (12, 2, 1, "Backward", "kS"),
    (13, 2, 1, "Strafe left", "kA"),
    (14, 2, 1, "Strafe right", "kD"),
    (4, 2, 1, "Jump", "kSPACE"),
    (5, 2, 1, "Crouch (hold)", "kLCONTROL"),
    (6, 2, 1, "Crouch", "kC"),
    (7, 2, 1, "Sprint (hold)", "kLSHIFT"),
    (8, 2, 1, "Sprint ", "kX"),
    (38, 2, 1, "Shoot", "mouse1"),
    (40, 2, 1, "Aim (hold)", "mouse2"),
    (41, 2, 1, "Aim ", "mouse3"),
    (90, 2, 1, "Switch sight", "kY"),
    (92, 2, 1, "Next reticle", "kPRIOR"),
    (97, 2, 1, "Previous reticle", "kNEXT"),
    (93, 2, 1, "Reticle size", "kEND"),
    (94, 2, 1, "Reticle color", "kHOME"),
    (95, 2, 1, "Brighten reticle", "kINSERT"),
    (96, 2, 1, "Dim reticle", "kDELETE"),
    (42, 2, 1, "Breath hold", "kLSHIFT"),
    (39, 2, 1, "Reload", "kR"),
    (98, 2, 1, "Pump / Wind Weapon", ""),
    (9, 2, 1, "Change firing mode", "kN"),
    (10, 2, 1, "Change ammo type", "kM"),
    (29, 2, 1, "Weapon 1", "k1"),
    (30, 2, 1, "Weapon 2", "k2"),
    (36, 2, 1, "Next weapon", "mouse_wheel_up"),
    (37, 2, 1, "Previous weapon", "mouse_wheel_down"),
    (33, 2, 1, "Close combat", "kF"),
    (53, 2, 1, "Use", "kE"),
    (54, 2, 1, "Drop", "kV"),
    (35, 2, 1, "Hold or drop artifact", "kH"),
    (32, 2, 1, "Next grenade", "kG"),
    (89, 2, 1, "Next medkit", ""),
    (88, 2, 1, "Next artifact", ""),
    (57, 2, 1, "Item 1", "k3"),
    (58, 2, 1, "Item 2", "k4"),
    (59, 2, 1, "Item 3", "k5"),
    (60, 2, 1, "Item 4", "k6"),
    (61, 2, 1, "Item 5", "k7"),
    (62, 2, 1, "Item 6", "k8"),
    (74, 2, 1, "Use Onyx", ""),
    (75, 2, 1, "Use Spring", ""),
    (76, 2, 1, "Use Larkspur", ""),
    (77, 2, 1, "Use bandages", ""),
    (78, 2, 1, "Use Medikit", ""),
    (79, 2, 1, "Use Military Medkit", ""),
    (80, 2, 1, "Use Black Market Medkit", ""),
    (81, 2, 1, "Use Science Medkit", ""),
    (82, 2, 1, "Use Antitoxin", ""),
    (83, 2, 1, "Use Anesthetic", ""),
    (84, 2, 1, "Throw RGD-5 grenade", ""),
    (85, 2, 1, "Throw smoke grenade", ""),
    (86, 2, 1, "Use trap", ""),
    (87, 2, 1, "Use oxygen tank", "kZ"),
    (34, 2, 1, "Enemy spotted", "kQ"),
    (63, 2, 1, "Chat", "kT"),
    (55, 2, 1, "Talk nearby", "kO"),
    (71, 2, 1, "Talk on team radio", "kP"),
    (91, 2, 1, "Talk to all", "kI"),
    (25, 2, 1, "Hide interface", "kF9"),
    (26, 2, 1, "Screenshot", "kF11"),
    (27, 2, 1, "Screenshot without UI", "kF12"),
    (64, 0, 1, "Character window", "kC"),
    (65, 0, 1, "Inventory", "kI"),
    (66, 0, 1, "Shop", "kS"),
    (67, 0, 1, "Options", "kO"),
    (68, 0, 1, "Friends", "kF"),
    (69, 1, 0, "Send message", "kRETURN"),
    (70, 1, 0, "Select recepient", "kTAB"),
];

/// The actions `hold_keys.rs` lets a held key fire. Use is held down for
/// what it does, and is the only one that is no press.
const HOLDS: [u32; 28] = [
    57, 58, 59, 60, 61, 62, 74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 32, 34,
    29, 30, 39, 53,
];

/// Some keys of the binder with their codes and their texts.
const KEYS: [(&str, u32, &str); 51] = [
    ("kESCAPE", 1, "Esc"),
    ("k1", 2, "1"),
    ("k2", 3, "2"),
    ("k3", 4, "3"),
    ("k4", 5, "4"),
    ("k5", 6, "5"),
    ("k6", 7, "6"),
    ("k7", 8, "7"),
    ("k8", 9, "8"),
    ("kTAB", 15, "Tab"),
    ("kQ", 16, "Q"),
    ("kW", 17, "W"),
    ("kE", 18, "E"),
    ("kR", 19, "R"),
    ("kT", 20, "T"),
    ("kY", 21, "Y"),
    ("kU", 22, "U"),
    ("kI", 23, "I"),
    ("kO", 24, "O"),
    ("kP", 25, "P"),
    ("kRETURN", 28, "Enter"),
    ("kLCONTROL", 29, "LCtrl"),
    ("kA", 30, "A"),
    ("kS", 31, "S"),
    ("kD", 32, "D"),
    ("kF", 33, "F"),
    ("kG", 34, "G"),
    ("kH", 35, "H"),
    ("kLSHIFT", 42, "LShift"),
    ("kZ", 44, "Z"),
    ("kX", 45, "X"),
    ("kC", 46, "C"),
    ("kV", 47, "V"),
    ("kN", 49, "N"),
    ("kM", 50, "M"),
    ("kSPACE", 57, "Space"),
    ("kF9", 67, "F9"),
    ("kF11", 87, "F11"),
    ("kF12", 88, "F12"),
    // Two keys that read alike.
    ("kNUMPAD1", 79, "1"),
    ("kHOME", 199, "Home"),
    ("kPRIOR", 201, "PgUp"),
    ("kEND", 207, "End"),
    ("kNEXT", 209, "PgDn"),
    ("kINSERT", 210, "Insert"),
    ("kDELETE", 211, "Delete"),
    ("mouse1", 337, "LMB"),
    ("mouse2", 338, "RMB"),
    ("mouse3", 339, "MMB"),
    ("mouse4", 340, "Mouse 4"),
    ("mouse_wheel_up", 345, "Wheel up"),
];

#[derive(Clone, Copy)]
enum Ended {
    Settled,
    Refused(u32),
    Taken { action: u32, code: u32, by: u32 },
}

struct Game {
    keys: BTreeMap<u32, &'static str>,
    holds: BTreeMap<u32, u32>,
    holds_changed: bool,
    key_for: Option<u32>,
    hold_for: Option<u32>,
    /// The key that has other actions, and the action it is wanted for.
    conflict: Option<(u32, &'static str)>,
}

fn text_of(name: &str) -> &'static str {
    KEYS.iter()
        .find(|(key, ..)| *key == name)
        .map_or("", |(.., text)| text)
}

fn name_of(code: u32) -> Option<&'static str> {
    let mut keys = KEYS.iter();
    keys.find(|(_, known, _)| *known == code)
        .map(|(name, ..)| *name)
}

type Replies = Vec<(&'static str, Vec<Raw>)>;

fn set(action: u32, name: &str, saved: bool) -> (&'static str, Vec<Raw>) {
    let args = vec![action.into(), text_of(name).into(), saved.into()];
    ("set_keybind", args)
}

impl Game {
    fn new() -> Self {
        Self {
            keys: ROWS.iter().map(|row| (row.0, row.4)).collect(),
            holds: BTreeMap::new(),
            holds_changed: false,
            key_for: None,
            hold_for: None,
            conflict: None,
        }
    }

    fn load() -> Replies {
        let rows = ROWS.iter().map(|&(action, group, kind, label, _)| {
            let fields = [
                ("action_id", action.into()),
                ("group_id", group.into()),
                ("type", kind.into()),
                ("label", label.into()),
            ];
            Raw::Object(fields.map(|(name, value)| (name.to_owned(), value)).into())
        });
        let mut replies = vec![("set_keybindings", vec![Raw::List(rows.collect())])];
        replies.extend(ROWS.iter().map(|row| set(row.0, row.4, true)));
        replies
    }

    fn table(&self, ended: Ended) -> Replies {
        let mut text = String::new();
        for (name, code, reads) in KEYS {
            text += &format!("K\t{name}\t{code}\t{reads}\n");
        }
        for (action, ..) in ROWS {
            text += &format!("A\t{action}\t{}\n", self.keys[&action]);
        }
        text += "T\thold\t(hold)\nT\tmove\tTake it from %s?\nT\tkey\tHold %s\n";
        if self.holds_changed {
            text += "P\n";
        }
        for action in HOLDS {
            let name = self.holds.get(&action).and_then(|&code| name_of(code));
            let tap = u32::from(action != 53);
            text += &format!("H\t{action}\t{}\t{tap}\n", name.unwrap_or(""));
        }
        if let Some(action) = self.hold_for {
            text += &format!("W\t{action}\n");
        }
        match ended {
            Ended::Settled => {}
            Ended::Refused(code) => text += &format!("R\t{code}\n"),
            Ended::Taken { action, code, by } => text += &format!("C\t{action}\t{code}\t{by}\n"),
        }
        vec![("srp_keys", vec![text.into()])]
    }

    fn give(&mut self, action: u32, code: u32, moved: bool) -> Replies {
        let own = |&(row, group, ..): &(u32, u32, u32, &str, &str)| {
            (group == 2 && Some(self.keys[&row]) == name_of(code)).then_some(row)
        };
        let taps = ROWS.iter().filter_map(own);
        let taps = taps
            .into_iter()
            .all(|row| row != 53 && HOLDS.contains(&row));
        if !(2..=255).contains(&code) || !taps {
            return self.table(Ended::Refused(code));
        }
        self.hold_for = None;
        let by = self.holds.iter().find(|(_, held)| **held == code);
        if let Some((&by, _)) = by.filter(|(by, _)| **by != action) {
            if !moved {
                return self.table(Ended::Taken { action, code, by });
            }
            self.holds.remove(&by);
        }
        self.holds.insert(action, code);
        self.holds_changed = true;
        self.table(Ended::Settled)
    }

    /// The player presses a key while the game waits for one.
    fn press(&mut self, code: u32) -> Replies {
        if let Some(action) = self.hold_for {
            if code == 1 {
                self.hold_for = None;
                return self.table(Ended::Settled);
            }
            return self.give(action, code, false);
        }
        let action = self.key_for.take().expect("the game waits for no key");
        let over = ("end_keybind", vec![]);
        if code == 1 {
            return vec![over];
        }
        let name = name_of(code).unwrap();
        let others = self
            .keys
            .iter()
            .filter(|(row, key)| **row != action && **key == name);
        if others.count() > 0 {
            self.conflict = Some((action, name));
            return vec![("show_reassign_message", vec!["Used already".into()]), over];
        }
        self.keys.insert(action, name);
        vec![set(action, name, false), over]
    }

    fn call(&mut self, call: &Call) -> Replies {
        let (name, args) = call.wire();
        let pair = || match &args[..] {
            [Raw::String(text)] => {
                let mut numbers = text.split(' ').map(|n| n.parse::<u32>().unwrap());
                (numbers.next().unwrap(), numbers.next())
            }
            _ => panic!("{name} {args:?}"),
        };
        match name {
            "start_bind_key" => {
                let [Raw::Number(action)] = args[..] else {
                    panic!()
                };
                self.key_for = Some(action as u32);
                vec![]
            }
            "reassign_cancel_clicked" => vec![],
            "reassign_ok_clicked" => {
                let (action, name) = self.conflict.take().unwrap();
                let rows = self.keys.iter_mut();
                let others: Vec<_> = rows.filter(|(_, key)| **key == name).collect();
                let mut replies = vec![];
                for (&other, key) in others {
                    *key = "";
                    replies.push(set(other, "", false));
                }
                self.keys.insert(action, name);
                replies.push(set(action, name, false));
                replies
            }
            "srp_keys" => self.table(Ended::Settled),
            "srp_hold_wait" => {
                self.hold_for = (*call != Call::StopHoldWait).then(|| pair().0);
                self.table(Ended::Settled)
            }
            "srp_unbind_hold" => {
                self.holds_changed |= self.holds.remove(&pair().0).is_some();
                self.hold_for = None;
                self.table(Ended::Settled)
            }
            "srp_bind_hold" | "srp_move_hold" => {
                let (action, code) = pair();
                self.give(action, code.unwrap(), name == "srp_move_hold")
            }
            _ => panic!("{name}"),
        }
    }
}

struct Play {
    keys: Keys,
    game: Game,
}

impl Play {
    fn new() -> Self {
        let mut play = Self {
            keys: Keys::new(),
            game: Game::new(),
        };
        play.hear(Game::load());
        let table = play.game.table(Ended::Settled);
        play.hear(table);
        play
    }

    fn hear(&mut self, replies: Replies) {
        for (path, args) in replies {
            let Ok(Message::Keys(told)) = Message::parse(path, &args) else {
                panic!("{path} {args:?}")
            };
            self.keys.told(told).unwrap();
        }
    }

    fn does(&mut self, event: Event) -> Vec<Call> {
        let calls = self.keys.step(event);
        for call in &calls {
            let replies = self.game.call(call);
            self.hear(replies);
        }
        calls
    }

    fn press(&mut self, code: u32) {
        let replies = self.game.press(code);
        self.hear(replies);
    }

    /// The frame after a key was set, on which the table is asked for.
    fn frame(&mut self) -> bool {
        let asks = self.keys.frame();
        if asks {
            let table = self.game.table(Ended::Settled);
            self.hear(table);
        }
        asks
    }

    fn row(&self, action: u32) -> &Row {
        self.keys.row(Action(action)).unwrap()
    }

    fn reads(&self, action: u32) -> String {
        self.keys.reads(Line::Own(self.row(action)))
    }
}

const JUMP: Action = Action(4);
const USE: Action = Action(53);
const GRENADE: Action = Action(32);
const RELOAD: Action = Action(39);
const MEDKIT: Action = Action(78);

#[test]
fn the_games_lines_are_sorted_by_kind_with_each_hold_under_its_action() {
    let play = Play::new();
    let sections = play.keys.sections();
    let sizes: Vec<_> = sections.iter().map(|section| section.lines.len()).collect();
    assert_eq!(sizes, [9, 27, 46, 6, 3]);
    let room = board::Room {
        width: 1920.,
        height: 1080.,
        key_text: 52.,
        hold_time: None,
    };
    assert_eq!(play.keys.board(room), Board::new(room, &sizes));
    let captions = |section: usize| -> Vec<_> {
        let lines = sections[section].lines.iter();
        lines
            .map(|line| match line {
                Line::Own(row) => row.listed.caption.as_str(),
                Line::Hold(..) => play.keys.mark().unwrap(),
            })
            .collect()
    };
    assert_eq!(sections[0].kind, Some(Kind::Movement));
    assert_eq!(captions(0)[8], "Sprint");
    assert_eq!(captions(2)[..3], ["Next grenade", "(hold)", "Next medkit"]);
    assert_eq!(captions(3)[..3], ["Enemy spotted", "(hold)", "Chat"]);
    // The lobby's keys are listed for reading, the chat's are not shown.
    let lobby: Vec<_> = play.keys.group(Group::Lobby).map(Row::key).collect();
    assert_eq!(lobby, ["C", "I", "S", "O", "F"]);
    // An action no kind knows comes last, under a heading of its own.
    let mut keys = Keys::new();
    let listed = |action| Listed {
        action,
        group: Group::Match,
        bindable: true,
        caption: "New".into(),
    };
    let rows = vec![listed(Action(99)), listed(JUMP)];
    keys.told(KeysTold::Listed(rows)).unwrap();
    let kinds: Vec<_> = keys.sections().iter().map(|section| section.kind).collect();
    assert_eq!(kinds, [Some(Kind::Movement), None]);
}

#[test]
fn a_key_is_waited_for_and_then_waits_for_apply() {
    let mut play = Play::new();
    assert!(!play.frame() && !play.keys.changed());
    assert_eq!(play.does(Event::PressRow(JUMP)), [Call::WaitForKey(JUMP)]);
    assert_eq!(*play.keys.wait(), Wait::Key(JUMP));
    // Nothing else is pressed under the box.
    for event in [
        Event::PressRow(USE),
        Event::PressHold(GRENADE),
        Event::PressKey(Code(34)),
        Event::Answer(true),
        Event::Dismiss,
    ] {
        assert_eq!(play.does(event), []);
    }
    play.press(22);
    assert_eq!(*play.keys.wait(), Wait::Nothing);
    assert_eq!(play.row(4).key(), "U");
    assert!(play.keys.changed());
    // The table is older than the key, and the text tells it all the same.
    let key = |play: &Play| play.keys.key_of(play.row(4)).unwrap().name.clone();
    assert_eq!(key(&play), "kU");
    assert!(play.frame() && !play.frame());
    assert_eq!(key(&play), "kU");
    // The table brings no news of the row: its key still waits.
    assert!(play.keys.changed());
    play.keys.accept();
    assert!(!play.keys.changed());
    assert_eq!(play.row(4).key(), "U");
}

#[test]
fn cancel_brings_the_saved_key_back_before_the_game_says_so() {
    let mut play = Play::new();
    play.does(Event::PressRow(JUMP));
    play.press(22);
    play.keys.cancel();
    assert_eq!(play.row(4).key(), "Space");
    assert!(!play.keys.changed());
    play.hear(vec![set(4, "kSPACE", true)]);
    assert_eq!(play.row(4).key(), "Space");
    // Esc ends a wait without a key.
    play.does(Event::PressRow(JUMP));
    play.press(1);
    assert_eq!(*play.keys.wait(), Wait::Nothing);
    assert!(!play.keys.changed());
}

#[test]
fn a_key_that_reads_like_the_old_one_is_still_another_key() {
    let mut play = Play::new();
    play.does(Event::PressRow(Action(29)));
    play.press(79);
    assert_eq!(play.row(29).key(), "1");
    assert!(play.keys.changed());
    play.frame();
    let key = play.keys.key_of(play.row(29)).unwrap();
    assert_eq!(key.name, "kNUMPAD1");
}

#[test]
fn fixed_and_unknown_actions_are_not_waited_for() {
    let mut play = Play::new();
    assert_eq!(play.does(Event::PressRow(Action(69))), []);
    assert_eq!(play.does(Event::PressRow(Action(1000))), []);
    let unknown = KeysTold::Key {
        action: Action(1000),
        text: "U".into(),
        saved: true,
    };
    assert_eq!(play.keys.told(unknown), Err(Fault::Target));
}

#[test]
fn a_drawn_key_starts_the_wait_of_its_first_action() {
    let mut play = Play::new();
    // LShift is Sprint (hold) and Breath hold.
    let shift = Code(42);
    assert_eq!(play.keys.owners(shift).len(), 2);
    let first = Call::WaitForKey(Action(7));
    assert_eq!(play.does(Event::PressKey(shift)), [first]);
    play.press(1);
    // A free key, one the binder does not know, and Esc do nothing.
    for code in [22, 999, 1] {
        assert_eq!(play.does(Event::PressKey(Code(code))), []);
    }
}

#[test]
fn a_key_in_use_is_asked_about_in_the_games_words() {
    for (answer, call, key) in [
        (Event::Answer(true), Some(Call::MoveKey), "G"),
        (Event::Answer(false), Some(Call::LeaveKey), "Space"),
        (Event::Dismiss, None, "Space"),
    ] {
        let mut play = Play::new();
        play.does(Event::PressRow(JUMP));
        play.press(34);
        // The end of the wait comes after the question, and leaves it.
        let question = Wait::Conflict("Used already".into());
        assert_eq!(*play.keys.wait(), question);
        assert_eq!(play.does(Event::PressRow(USE)), []);
        assert_eq!(play.does(answer), Vec::from_iter(call));
        assert_eq!(*play.keys.wait(), Wait::Nothing);
        assert_eq!(play.row(4).key(), key);
        let grenade = if key == "G" { "" } else { "G" };
        assert_eq!(play.row(32).key(), grenade);
    }
}

#[test]
fn a_hold_waits_and_takes_a_key_pressed_or_drawn() {
    let mut play = Play::new();
    assert_eq!(
        play.does(Event::PressHold(MEDKIT)),
        [Call::WaitForHold(MEDKIT)]
    );
    assert_eq!(*play.keys.wait(), Wait::Hold(MEDKIT));
    play.press(16);
    assert_eq!(*play.keys.wait(), Wait::Nothing);
    assert!(play.keys.changed());
    // Q is spot's own key and the medkit's when held.
    assert_eq!(play.keys.owners(Code(16))[0].listed.action, Action(34));
    assert_eq!(play.keys.held(Code(16))[0].listed.action, MEDKIT);
    let key = play.game.table(Ended::Settled);
    play.hear(key);
    let table = play.keys.table().unwrap();
    assert!(play.keys.shared(table.key("kQ").unwrap()));
    assert!(!play.keys.shared(table.key("kSPACE").unwrap()));
    // The medkit has no key of its own, so its box names the hold.
    assert_eq!(play.reads(MEDKIT.0), "Hold Q");
    assert_eq!(play.reads(34), "Q");
    assert_eq!(play.reads(77), "");
    assert!(play.keys.box_texts().contains(&"Hold Q".to_owned()));
    // Another wait takes the place of the first, a second press unbinds.
    play.does(Event::PressHold(GRENADE));
    play.does(Event::PressHold(MEDKIT));
    assert_eq!(*play.keys.wait(), Wait::Hold(MEDKIT));
    assert_eq!(
        play.does(Event::PressHold(MEDKIT)),
        [Call::UnbindHold(MEDKIT)]
    );
    assert_eq!(*play.keys.wait(), Wait::Nothing);
    assert_eq!(play.reads(MEDKIT.0), "");
    // A drawn key, and then an action's own key instead.
    play.does(Event::PressHold(MEDKIT));
    let bind = Call::BindHold(MEDKIT, Code(19));
    assert_eq!(play.does(Event::PressKey(Code(19))), [bind]);
    assert_eq!(play.reads(MEDKIT.0), "Hold R");
    play.does(Event::PressHold(GRENADE));
    assert_eq!(
        play.does(Event::PressRow(JUMP)),
        [Call::StopHoldWait, Call::WaitForKey(JUMP)]
    );
    assert_eq!(*play.keys.wait(), Wait::Key(JUMP));
    assert_eq!(play.game.hold_for, None);
}

#[test]
fn a_key_held_down_for_what_it_does_takes_no_hold() {
    let mut play = Play::new();
    // Reload is over with its press. Walking, use and the mouse are not.
    assert!(play.keys.takes_hold(Code(19)));
    assert!(play.keys.takes_hold(Code(22)));
    for code in [17, 18, 1, 337, 340] {
        assert!(!play.keys.takes_hold(Code(code)), "{code}");
    }
    play.does(Event::PressHold(MEDKIT));
    assert_eq!(play.does(Event::PressKey(Code::ESCAPE)), []);
    play.does(Event::PressKey(Code(17)));
    assert_eq!(play.keys.refused(), Some(Code(17)));
    assert_eq!(*play.keys.wait(), Wait::Hold(MEDKIT));
    assert!(!play.keys.changed());
    play.does(Event::PressKey(Code(19)));
    assert_eq!(play.keys.refused(), None);
}

#[test]
fn a_key_moves_from_one_hold_to_another_on_the_players_word() {
    let taken = || {
        let mut play = Play::new();
        play.does(Event::PressHold(GRENADE));
        play.press(19);
        play.does(Event::PressHold(MEDKIT));
        play.press(19);
        let moved = Move {
            action: MEDKIT,
            code: Code(19),
            owner: GRENADE,
        };
        assert_eq!(*play.keys.wait(), Wait::Move(moved));
        let question = play.keys.question(moved);
        assert_eq!(question.as_deref(), Some("Take it from Next grenade?"));
        // A table asked for meanwhile does not take the question away.
        let table = play.game.table(Ended::Settled);
        play.hear(table);
        assert_eq!(*play.keys.wait(), Wait::Move(moved));
        play
    };
    let mut play = taken();
    let call = Call::MoveHold(MEDKIT, Code(19));
    assert_eq!(play.does(Event::Answer(true)), [call]);
    assert_eq!(play.keys.held(Code(19))[0].listed.action, MEDKIT);
    for no in [Event::Answer(false), Event::Dismiss] {
        let mut play = taken();
        assert_eq!(play.does(no), []);
        assert_eq!(*play.keys.wait(), Wait::Nothing);
        assert_eq!(play.keys.held(Code(19))[0].listed.action, GRENADE);
    }
}

#[test]
fn the_window_closes_whatever_it_waited_for() {
    let mut play = Play::new();
    assert_eq!(play.keys.close(), None);
    play.does(Event::PressHold(RELOAD));
    assert_eq!(play.keys.close(), Some(Call::StopHoldWait));
    assert_eq!(*play.keys.wait(), Wait::Nothing);
    play.does(Event::PressRow(JUMP));
    assert_eq!(play.keys.close(), None);
    assert_eq!(*play.keys.wait(), Wait::Nothing);
}

#[test]
fn a_bound_key_that_is_not_drawn_stands_beside_the_mouse() {
    let mut play = Play::new();
    assert!(play.keys.strays().is_empty());
    play.does(Event::PressRow(Action(98)));
    play.press(79);
    play.frame();
    let strays: Vec<_> = play.keys.strays().iter().map(|key| key.code).collect();
    assert_eq!(strays, [Code(79)]);
}
