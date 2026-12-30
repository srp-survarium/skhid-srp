//! [fix-team logging] One record per death, a bot's or a human's, for the match log and the bot trace: who died and who killed,
//! the range, the kill's kind and the killer's weapon, each side's posture and pace, whether a bot victim had its killer in its
//! senses, and who took the first hit. Logging only: no decision reads it.
//!
//! Why: in 14 local matches the human outscored every bot (1st of his team 12 of 14, 1.88x the best bot mate), and nothing
//! recorded who killed whom, so his fights could not be split by aim, movement or position
//! (`owner-final-local-matches-20261122.md` section 6, row 1).
//!
//! Every field is the server's own, read from the worlds:
//! - the killer: the one hand the kill feed gives the death to (`view::KillFeed`: the world's own table, a teammate's hand too), and
//!   whether the table gives it to no other player: the world's, or the victim's own hand;
//! - the kind: which of the statistics' kill events rose with it for the killer (`HEADSHOT_KILL`, `MELEE_KILL`,
//!   `GRENADE_KILL`, `SILENT_KILL`; none of them: a plain kill), or that he was a teammate (no kill event);
//! - the weapon: the kind of the weapon the worlds show in each side's hands (`MatchFeatures::weapons`);
//! - the posture: each body's keys (crouch, sprint) as its last input held them;
//! - the pace (TR1): each body's ground speed in the last world that showed it alive, the world's own
//!   (`m_linear_horizontal_speed`), else as the reckoning had it then (`body::AliveSpeed`). The world that shows the death
//!   has the victim dead and the reckoning gone, so the speed is the one kept from the world before (a killer's is the death
//!   world's, unless the killer died in it too);
//! - the spots: the victim's from the kill feed (where it was last reckoned alive), the killer's from the view, or where it
//!   was last reckoned alive when it died in the same world; none for a body never placed (then no range);
//! - the senses: a bot victim's memory of its killer (last sensed, how), none for a human victim;
//! - the hits: each side's hits taken this life (`m_recent_hits` of its worlds), from when both were alive.

use mapdata::Vec3;

use super::body::AliveSpeed;
use super::know::Source;
use super::reflex::WeaponKind;
use super::view::{Killers, Place, PlaceView};
use crate::v026g::drive::key;

/// The start of every death line ([`Death::line`]): the bench's decision digest leaves these lines out (they are the log's,
/// made from what the worlds and the bots already hold; `tests/tallies/decisions.rs`).
pub(super) const PREFIX: &str = "death: ";

/// [S3] A death line (its text begins with [`PREFIX`]) as a log-only note ([`super::NoteKind::Log`]).
pub(super) fn note(place: usize, time: u32, text: String) -> super::Note {
    super::Note::log(place, time, text)
}

/// How the statistics booked the kill (the killer's kill events that rose with the death).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum KillKind {
    Headshot,
    Melee,
    Grenade,
    Silent,
    /// A kill and none of the kinds above.
    Plain,
    /// A teammate's hand: the statistics book no kill.
    Teammate,
}

impl KillKind {
    /// The order of [`KillCounts`]' fields: headshot, melee, grenade, silent.
    pub(super) fn of(rose: [bool; 4]) -> KillKind {
        match rose {
            [true, ..] => KillKind::Headshot,
            [_, true, ..] => KillKind::Melee,
            [_, _, true, _] => KillKind::Grenade,
            [.., true] => KillKind::Silent,
            _ => KillKind::Plain,
        }
    }

    fn name(self) -> &'static str {
        match self {
            KillKind::Headshot => "headshot",
            KillKind::Melee => "melee",
            KillKind::Grenade => "grenade",
            KillKind::Silent => "silent",
            KillKind::Plain => "plain",
            KillKind::Teammate => "teammate",
        }
    }
}

/// By place, the statistics' kill events of the kinds [`KillKind`] reads: headshot, melee, grenade, silent kills.
pub(super) type KillCounts = [u32; 4];

/// One side of a death, as the worlds last showed it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Party {
    pub(super) place: Place,
    pub(super) bot: bool,
    /// Where it was (alive); none when no world placed it.
    pub(super) at: Option<Vec3>,
    /// Its ground speed when last alive ([`AliveSpeed`]); none when no world placed it.
    pub(super) speed: Option<AliveSpeed>,
    pub(super) crouched: bool,
    pub(super) sprint_key: bool,
    pub(super) weapon: Option<WeaponKind>,
    /// The hits it took this life from when both were alive (the worlds' ms), oldest first.
    pub(super) hits: Vec<u32>,
}

impl Party {
    /// The side of `p` in the view, at `at` with `speed` (the body's, not the view's: [`Party::speed`]).
    pub(super) fn of(p: &PlaceView, (at, speed): (Option<Vec3>, Option<AliveSpeed>), weapon: Option<WeaponKind>, hits: Vec<u32>) -> Party {
        Party {
            place: p.place,
            bot: p.bot,
            at,
            speed,
            crouched: p.keys & key::CROUCH != 0,
            sprint_key: p.keys & key::SPRINT != 0,
            weapon,
            hits,
        }
    }

    fn who(&self) -> String {
        format!("{} {}", if self.bot { "bot" } else { "human" }, self.place)
    }

    fn pose(&self) -> String {
        format!(
            "{}{}, {}, {}",
            if self.crouched { "crouched" } else { "standing" },
            if self.sprint_key { ", sprint key" } else { "" },
            match self.speed {
                Some(AliveSpeed { speed, from_world: true }) => format!("{speed:.1} m/s"),
                Some(AliveSpeed { speed, from_world: false }) => format!("{speed:.1} m/s reckoned"),
                None => "speed unknown".to_string(),
            },
            self.weapon.map_or_else(|| "weapon unknown".to_string(), |w| format!("{w:?}"))
        )
    }

    fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "place": self.place,
            "bot": self.bot,
            "at": self.at.map(|at| [at.x, at.y, at.z]),
            "speed": self.speed.map(|s| s.speed),
            "speed_from": self.speed.map(|s| if s.from_world { "world" } else { "reckoned" }),
            "crouched": self.crouched,
            "sprint_key": self.sprint_key,
            "weapon": self.weapon.map(|w| format!("{w:?}")),
            "hits": self.hits,
        })
    }
}

/// What a bot victim's senses held of its killer at the death.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Senses {
    /// The victim is not a bot: no memory to read.
    Human,
    /// The bot had no track of him.
    Unknown,
    /// Its track of him: last sensed at `time`, by `source`; `sight_since`: in sight without a break since then.
    Track { time: u32, source: Source, sight_since: Option<u32> },
}

/// Who took the first hit, from each side's hits taken since both were alive (the killer's hits are those it took from
/// anyone: who hit it is not in the worlds).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FirstHit {
    /// The victim was hit first (or the killer was never hit): the killer opened.
    Killer,
    /// The killer was hit before the victim was.
    Victim,
    /// Neither was hit (a one-shot kill the worlds did not list, a grenade's blast).
    Neither,
}

impl FirstHit {
    fn of(victim: &[u32], killer: &[u32]) -> FirstHit {
        match (victim.first(), killer.first()) {
            (None, None) => FirstHit::Neither,
            (Some(_), None) => FirstHit::Killer,
            (None, Some(_)) => FirstHit::Victim,
            (Some(v), Some(k)) => {
                if v <= k {
                    FirstHit::Killer
                } else {
                    FirstHit::Victim
                }
            }
        }
    }
}

/// One death's record.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Death {
    pub(super) time: u32,
    pub(super) victim: Party,
    /// The paired killer; none when the kill feed did not pair one (`killers` then says why: all it could be, no other player, or
    /// not told).
    pub(super) killer: Option<Party>,
    pub(super) killers: Killers,
    pub(super) kind: Option<KillKind>,
    pub(super) senses: Senses,
}

impl Death {
    /// Whether its paired killer opened the fight: the victim took the first hit.
    pub(super) fn killer_hit_first(&self) -> bool {
        self.first_hit() == Some(FirstHit::Killer)
    }

    /// None without a paired killer, or when either side was never placed.
    fn range_m(&self) -> Option<f32> {
        let killer = self.killer.as_ref()?;
        Some((killer.at? - self.victim.at?).length())
    }

    fn first_hit(&self) -> Option<FirstHit> {
        self.killer.as_ref().map(|k| FirstHit::of(&self.victim.hits, &k.hits))
    }

    fn senses_text(&self) -> String {
        match self.senses {
            Senses::Human => "a human: senses not recorded".to_string(),
            Senses::Unknown => "the victim had no track of its killer".to_string(),
            Senses::Track { time, source, sight_since } => format!(
                "the victim last sensed its killer {:.1} s before ({source:?}{})",
                self.time.saturating_sub(time) as f32 / 1000.0,
                sight_since.map_or_else(String::new, |since| format!(", in sight for {:.1} s", time.saturating_sub(since) as f32 / 1000.0))
            ),
        }
    }

    /// The match log's line (after "the bots at T ms: ").
    pub(super) fn line(&self) -> String {
        let hits = |s: &Party| match (s.hits.first(), s.hits.last()) {
            (Some(a), Some(b)) => format!("{} hits taken {:.1}-{:.1} s before", s.hits.len(), (self.time.saturating_sub(*a)) as f32 / 1000.0, (self.time.saturating_sub(*b)) as f32 / 1000.0),
            _ => "no hit taken".to_string(),
        };
        match &self.killer {
            Some(k) => format!(
                "{PREFIX}{} killed by {} at {}, {} kill; victim {}, {}; killer {}, {}; first hit {:?}; {}",
                self.victim.who(),
                k.who(),
                self.range_m().map_or_else(|| "an unknown range".to_string(), |m| format!("{m:.1} m")),
                self.kind.map_or("kind not read", KillKind::name),
                self.victim.pose(),
                hits(&self.victim),
                k.pose(),
                hits(k),
                self.first_hit().unwrap_or(FirstHit::Neither),
                self.senses_text()
            ),
            None if self.killers == Killers::NoOthers => format!(
                "{PREFIX}{} killed by the world or its own hand; victim {}, {}",
                self.victim.who(),
                self.victim.pose(),
                hits(&self.victim)
            ),
            None => format!(
                "{PREFIX}{} killed, no paired killer ({}); victim {}, {}; {}",
                self.victim.who(),
                match self.killers.places() {
                    [] => "the world does not say".to_string(),
                    places => format!("one of {places:?}"),
                },
                self.victim.pose(),
                hits(&self.victim),
                self.senses_text()
            ),
        }
    }

    /// The bot trace's line.
    pub(super) fn json(&self) -> serde_json::Value {
        let senses = match self.senses {
            Senses::Human => serde_json::Value::Null,
            Senses::Unknown => serde_json::json!({"track": false}),
            Senses::Track { time, source, sight_since } => {
                serde_json::json!({"track": true, "last_sensed": time, "source": format!("{source:?}"), "sight_since": sight_since})
            }
        };
        serde_json::json!({
            "t": self.time,
            "death": {
                "victim": self.victim.json(),
                "killer": self.killer.as_ref().map(Party::json),
                "killers": self.killers.places(),
                "no_other_player": self.killers == Killers::NoOthers,
                "range_m": self.range_m(),
                "kind": self.kind.map(KillKind::name),
                "first_hit": self.first_hit().map(|f| format!("{f:?}")),
                "senses": senses,
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn side(place: Place, bot: bool, x: f32, hits: Vec<u32>) -> Party {
        Party {
            place,
            bot,
            at: Some(Vec3::new(x, 0.0, 0.0)),
            speed: Some(AliveSpeed { speed: 3.5, from_world: true }),
            crouched: false,
            sprint_key: false,
            weapon: Some(WeaponKind::Rifle),
            hits,
        }
    }

    /// The kinds by the statistics' events that rose, and who was hit first by each side's hits taken.
    #[test]
    fn the_kill_kind_and_the_first_hit_come_from_the_worlds() {
        assert_eq!(KillKind::of([true, false, false, false]), KillKind::Headshot);
        assert_eq!(KillKind::of([false, false, true, false]), KillKind::Grenade);
        assert_eq!(KillKind::of([false; 4]), KillKind::Plain);
        assert_eq!(FirstHit::of(&[1_000, 1_200], &[1_100]), FirstHit::Killer);
        assert_eq!(FirstHit::of(&[1_000], &[]), FirstHit::Killer);
        assert_eq!(FirstHit::of(&[1_300], &[1_100]), FirstHit::Victim);
        assert_eq!(FirstHit::of(&[], &[]), FirstHit::Neither);
    }

    /// A bot shot by a human 20 m off: the line and the trace's record carry both sides, the range, the kind, the first hit
    /// and what the bot sensed of him.
    #[test]
    fn a_death_writes_its_line_and_its_trace_record() {
        let death = Death {
            time: 10_000,
            victim: side(3, true, 0.0, vec![9_000, 9_400]),
            killer: Some(side(9, false, 20.0, vec![])),
            killers: Killers::Places(vec![9]),
            kind: Some(KillKind::Headshot),
            senses: Senses::Track { time: 9_500, source: Source::Seen, sight_since: Some(9_000) },
        };
        assert_eq!(
            death.line(),
            "death: bot 3 killed by human 9 at 20.0 m, headshot kill; victim standing, 3.5 m/s, Rifle, 2 hits taken 1.0-0.6 s \
             before; killer standing, 3.5 m/s, Rifle, no hit taken; first hit Killer; the victim last sensed its killer 0.5 s \
             before (Seen, in sight for 0.5 s)"
        );
        let json = death.json();
        assert_eq!(json["death"]["range_m"], 20.0);
        assert_eq!(json["death"]["kind"], "headshot");
        assert_eq!(json["death"]["killer"]["bot"], false);
        assert_eq!(json["death"]["first_hit"], "Killer");
        assert_eq!(json["death"]["victim"]["speed"], 3.5);
        assert_eq!(json["death"]["victim"]["speed_from"], "world");
        let unpaired = Death { killer: None, killers: Killers::Places(vec![9, 11]), kind: None, senses: Senses::Human, ..death };
        assert!(unpaired.line().starts_with("death: bot 3 killed, no paired killer (one of [9, 11])"), "{}", unpaired.line());
        let untold = Death { killers: Killers::Untold, ..unpaired.clone() };
        assert!(untold.line().starts_with("death: bot 3 killed, no paired killer (the world does not say)"), "{}", untold.line());
        assert_eq!(untold.json()["death"]["no_other_player"], false);
        let fell = Death { killers: Killers::NoOthers, ..unpaired };
        assert_eq!(
            fell.line(),
            "death: bot 3 killed by the world or its own hand; victim standing, 3.5 m/s, Rifle, 2 hits taken 1.0-0.6 s before"
        );
        assert_eq!(fell.json()["death"]["no_other_player"], true);
    }

    /// [TR1] A speed the reckoning gave says so, and a side never placed has no speed, no spot and so no range (it used to be
    /// measured from the map's origin).
    #[test]
    fn a_reckoned_speed_and_a_side_never_placed_are_told_apart() {
        let mut killer = side(9, false, 20.0, vec![]);
        killer.at = None;
        killer.speed = None;
        let mut victim = side(3, true, 0.0, vec![]);
        victim.speed = Some(AliveSpeed { speed: 2.4, from_world: false });
        let death = Death {
            time: 10_000,
            victim,
            killer: Some(killer),
            killers: Killers::Places(vec![9]),
            kind: Some(KillKind::Plain),
            senses: Senses::Unknown,
        };
        assert_eq!(death.range_m(), None);
        let line = death.line();
        assert!(line.starts_with("death: bot 3 killed by human 9 at an unknown range, plain kill; victim standing, 2.4 m/s reckoned"), "{line}");
        assert!(line.contains("killer standing, speed unknown, Rifle"), "{line}");
        let json = death.json();
        assert_eq!(json["death"]["range_m"], serde_json::Value::Null);
        assert_eq!(json["death"]["victim"]["speed_from"], "reckoned");
        assert_eq!(json["death"]["killer"]["at"], serde_json::Value::Null);
        assert_eq!(json["death"]["killer"]["speed"], serde_json::Value::Null);
    }
}
