//! Every call that says what a mode does, parsed once: the fourteen of our
//! patches, and the game's own for the match bar and the short message,
//! which every mode uses. The domains are the senders'.
use super::freeze::{self, Reveals, Score};
use super::hunt;
use super::interface::{Factions, Force};
use super::notice::Word;
use super::research;
use super::solo::{Artefacts, Held, Kills, Ladder};
use super::values::{
    Goal, Heads, Millis, Places, Points, Standing, at_most, exactly, flag, goal, text, uint,
};
use crate::Value;
use ui_model::{Fault, Reply};

/// The game's number for a match's mode. Blackout and Faction Wars are
/// `ProtectiveDevice` with a forced interface, and a mission has none of
/// its own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum GameType {
    ProtectiveDevice,
    ChargingStations,
    TeamDeathmatch,
    Research,
    FreeForAll,
    FreezeTag,
    ArtifactHunt,
    CatchTheArtifact,
    ArmsRace,
}

impl GameType {
    fn parse(value: &Value) -> Reply<Self> {
        match uint(value)? {
            2 => Ok(Self::ProtectiveDevice),
            3 => Ok(Self::ChargingStations),
            4 => Ok(Self::TeamDeathmatch),
            5 => Ok(Self::Research),
            8 => Ok(Self::FreeForAll),
            12 => Ok(Self::FreezeTag),
            13 => Ok(Self::ArtifactHunt),
            19 => Ok(Self::CatchTheArtifact),
            20 => Ok(Self::ArmsRace),
            _ => Err(Fault::Argument),
        }
    }
}

/// A short message of the game over the middle of the screen: a welcome,
/// an event of the mode, its end.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Said {
    pub text: String,
    /// The text's size, and how far down the screen its first line is, in
    /// percent. 33 and 20 but for a resynchronisation's, 66 and 50.
    pub size: u32,
    pub down: u32,
    /// Without one it stays until the next.
    pub hold: Option<Millis>,
}

impl Said {
    fn parse(args: &[Value]) -> Reply<Self> {
        let [said, size, down, hold] = exactly(args)?;
        let hold = Millis::parse(hold)?;
        Ok(Self {
            // A text can name its own time on the screen.
            text: text(said)?.replace("%s", &hold.seconds_up().get().to_string()),
            size: at_most(size, u32::from(u8::MAX))?,
            down: at_most(down, 100)?,
            hold: (hold > Millis::default()).then_some(hold),
        })
    }
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Message {
    /// A match's mode, right after `root.reset`.
    GameType(GameType),
    /// The artefacts to bring, in both modes of the protective device.
    Slots(u32),
    /// Team Deathmatch's.
    Tickets(Goal),
    ShowBar(bool),
    ShowCountdown(bool),
    Countdown(String),
    MatchTime(String),
    /// Until the viewed player comes back, empty when he does not wait.
    RespawnTime(String),
    Points(Points),
    /// Team Deathmatch's.
    Standing(Standing),
    Said(Said),
    Research(research::Report),
    Hunt(hunt::Report),
    Artefacts(Artefacts),
    Held(Held),
    Ladder(Ladder),
    Kills(Kills),
    FreezeScore(Score),
    Freeze(freeze::Report),
    Frozen(Places),
    Revealed(Places),
    Reveals(Reveals),
    Force(Force),
    Factions(Factions),
    Notice(Word),
}

impl Message {
    /// A call by its name under the root. `None` for a name that is no
    /// mode's; a fault for a mode's with other arguments than its sender
    /// gives.
    pub fn parse(path: &str, args: &[Value]) -> Option<Reply<Self>> {
        fn one(args: &[Value]) -> Reply<&Value> {
            exactly(args).map(|[value]| value)
        }
        Some(match path {
            "set_game_type" => one(args).and_then(GameType::parse).map(Self::GameType),
            "set_artifacts_required" => one(args).and_then(uint).map(Self::Slots),
            "set_tickets_required" => one(args).and_then(goal).map(Self::Tickets),
            "show_game_info" => one(args).and_then(flag).map(Self::ShowBar),
            "show_pregame" => one(args).and_then(flag).map(Self::ShowCountdown),
            "set_pregame" => one(args).and_then(text).map(Self::Countdown),
            "set_match_time" => one(args).and_then(text).map(Self::MatchTime),
            "set_respawn_time" => one(args).and_then(text).map(Self::RespawnTime),
            "set_game_progress" => points(args).map(Self::Points),
            "set_last_players" => standing(args).map(Self::Standing),
            "set_parameterized_message" => Said::parse(args).map(Self::Said),
            "research_update" => research::Report::parse(args).map(Self::Research),
            "artefact_hunt_update" => hunt::Report::parse(args).map(Self::Hunt),
            "catch_battery_update" => Artefacts::parse(args).map(Self::Artefacts),
            "catch_battery_held" => Held::parse(args).map(Self::Held),
            "arms_race_kills" => Ladder::parse(args).map(Self::Ladder),
            "set_ffa_progress" => Kills::parse(args).map(Self::Kills),
            "freeze_tag_score" => Score::parse(args).map(Self::FreezeScore),
            "freeze_tag_update" => freeze::Report::parse(args).map(Self::Freeze),
            "freeze_tag_rows" => one(args).and_then(Places::parse).map(Self::Frozen),
            "freeze_tag_revealed" => one(args).and_then(Places::parse).map(Self::Revealed),
            "freeze_tag_reveal" => Reveals::parse(args).map(Self::Reveals),
            "force_interface_hidden" => Force::parse(args).map(Self::Force),
            "srp_faction_wars_teams" => Factions::parse(args).map(Self::Factions),
            "mode_notice" => one(args).and_then(word).map(Self::Notice),
            _ => return None,
        })
    }
}

fn points(args: &[Value]) -> Reply<Points> {
    let [own, enemy] = exactly(args)?;
    Ok(Points {
        own: uint(own)?,
        enemy: uint(enemy)?,
    })
}

fn standing(args: &[Value]) -> Reply<Standing> {
    let [own, own_total, enemy, enemy_total] = exactly(args)?;
    Ok(Standing {
        own: Heads::parse(own, own_total)?,
        enemy: Heads::parse(enemy, enemy_total)?,
    })
}

fn word(value: &Value) -> Reply<Word> {
    Ok(if flag(value)? { Word::Show } else { Word::Skip })
}

#[cfg(test)]
mod tests {
    use super::super::tests::numbers;
    use super::*;

    fn parse(path: &str, values: &[f64]) -> Option<Reply<Message>> {
        Message::parse(path, &numbers(values))
    }

    #[test]
    fn a_name_that_is_no_modes_is_left_to_the_hud() {
        assert_eq!(parse("update_players", &[1.]), None);
        assert_eq!(parse("reset", &[]), None);
        assert_eq!(parse("root.set_game_type", &[4.]), None);
        // In the old movie, and called by nobody.
        for path in [
            "set_capture_progress",
            "set_match_time_progress",
            "setTeams",
        ] {
            assert_eq!(parse(path, &[0., 1.]), None);
        }
    }

    #[test]
    fn the_nine_modes_have_their_numbers_and_no_other_has() {
        let modes: Vec<_> = (0..=30u32)
            .filter(|&n| matches!(parse("set_game_type", &[n.into()]), Some(Ok(_))))
            .collect();
        assert_eq!(modes, [2, 3, 4, 5, 8, 12, 13, 19, 20]);
    }

    #[test]
    fn a_known_name_with_other_arguments_is_a_fault() {
        let refused = Some(Err(Fault::Argument));
        for path in [
            "set_game_type",
            "set_artifacts_required",
            "set_tickets_required",
            "show_game_info",
            "show_pregame",
            "set_pregame",
            "set_match_time",
            "set_respawn_time",
            "set_game_progress",
            "set_last_players",
            "set_parameterized_message",
            "research_update",
            "artefact_hunt_update",
            "catch_battery_update",
            "catch_battery_held",
            "arms_race_kills",
            "set_ffa_progress",
            "freeze_tag_score",
            "freeze_tag_update",
            "freeze_tag_rows",
            "freeze_tag_revealed",
            "freeze_tag_reveal",
            "force_interface_hidden",
            "srp_faction_wars_teams",
            "mode_notice",
        ] {
            assert_eq!(parse(path, &[]), refused, "{path}");
            let nulls = [const { Value::Null }; 4];
            for count in 1..=4 {
                let parsed = Message::parse(path, &nulls[..count]);
                assert_eq!(parsed, refused, "{path}, {count}");
            }
        }
        for (path, values) in [
            ("show_pregame", &[1.][..]),
            ("mode_notice", &[0.]),
            ("set_tickets_required", &[0.]),
            ("set_artifacts_required", &[-1.]),
            ("set_game_progress", &[1., 2., 3.]),
            ("set_last_players", &[6., 5., 0., 4.]),
            ("set_last_players", &[1., 21., 0., 4.]),
            ("freeze_tag_rows", &[1_048_576.]),
            ("freeze_tag_revealed", &[4_294_967_296.]),
        ] {
            assert_eq!(parse(path, values), refused, "{path} {values:?}");
        }
        assert!(matches!(
            parse("freeze_tag_rows", &[1_048_575.]),
            Some(Ok(Message::Frozen(_)))
        ));
    }

    #[test]
    fn a_short_message_says_its_own_time() {
        let said = |text: &str, ms: u32| {
            let args = [text.into(), 33u32.into(), 20u32.into(), ms.into()];
            match Message::parse("set_parameterized_message", &args) {
                Some(Ok(Message::Said(said))) => said,
                other => panic!("{other:?}"),
            }
        };
        let onyx = said("Active for %s s", 2500);
        assert_eq!(onyx.text, "Active for 3 s");
        assert_eq!(onyx.hold, Some(Millis::new(2500)));
        assert_eq!(said("Until the next", 0).hold, None);
    }
}
