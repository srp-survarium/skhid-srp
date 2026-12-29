//! The paragraph under the match time that says what a mode is about, in an
//! account's first matches of it. One a match at most.
use super::values::Millis;
use crate::ui::Moment;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Subject {
    Blackout,
    FactionWars,
    FreezeTag,
    CatchTheArtifact,
}

impl Subject {
    /// The dictionary's key of its text.
    pub fn key(self) -> &'static str {
        match self {
            Self::Blackout => "st_srp_hud_blackout_start",
            Self::FactionWars => "st_srp_hud_faction_wars_start",
            Self::FreezeTag => "st_srp_hud_freeze_start",
            Self::CatchTheArtifact => "st_srp_hud_catch_artifact_start",
        }
    }

    /// Whether the game's number for the mode names it. The others come
    /// with the forced interface.
    fn by_game_type(self) -> bool {
        matches!(self, Self::FreezeTag | Self::CatchTheArtifact)
    }

    /// To read it once play began.
    fn reading(self) -> Millis {
        Millis::new(match self {
            Self::FreezeTag => 20_000,
            Self::Blackout | Self::FactionWars | Self::CatchTheArtifact => 10_000,
        })
    }
}

/// The game's word on this account in this match.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Word {
    Show,
    Skip,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stage {
    None,
    /// For the word, the texts and the next word of the match's time.
    Waiting(Subject),
    /// Through the countdown to play.
    Counting(Subject),
    Reading {
        subject: Subject,
        until: Moment,
    },
    /// No other begins in this match.
    Read(Subject),
}

impl Stage {
    fn subject(self) -> Option<Subject> {
        match self {
            Self::None => None,
            Self::Waiting(subject)
            | Self::Counting(subject)
            | Self::Reading { subject, .. }
            | Self::Read(subject) => Some(subject),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Notice {
    /// The match's first word counts.
    word: Option<Word>,
    /// The dictionary's texts came. They stay from match to match.
    texts: bool,
    stage: Stage,
}

impl Notice {
    pub(super) const NEW: Self = Self {
        word: None,
        texts: false,
        stage: Stage::None,
    };

    pub(super) fn reset(self) -> Self {
        Self {
            texts: self.texts,
            ..Self::NEW
        }
    }

    pub(super) fn texts(self) -> Self {
        Self {
            texts: true,
            ..self
        }
    }

    pub(super) fn word(self, word: Word) -> Self {
        Self {
            word: self.word.or(Some(word)),
            ..self
        }
    }

    pub(super) fn game_type(self, subject: Option<Subject>) -> Self {
        self.about(subject, Subject::by_game_type)
    }

    pub(super) fn force(self, subject: Option<Subject>) -> Self {
        self.about(subject, |subject| !subject.by_game_type())
    }

    /// The two calls that begin a notice end only one that their own kind
    /// began: a match's game type and its forced interface are both told,
    /// one after the other.
    fn about(self, subject: Option<Subject>, own_kind: fn(Subject) -> bool) -> Self {
        let ended = self
            .stage
            .subject()
            .is_some_and(|now| own_kind(now) && Some(now) != subject);
        let stage = match (self.stage, subject) {
            (Stage::None, Some(subject)) => Stage::Waiting(subject),
            (_, Some(subject)) if ended => Stage::Waiting(subject),
            (_, None) if ended => Stage::None,
            (stage, _) => stage,
        };
        Self { stage, ..self }
    }

    /// The game told the match's time or its countdown, which shows or not.
    pub(super) fn time_told(self, countdown: bool, now: Moment) -> Self {
        let read = |subject: Subject| Stage::Reading {
            subject,
            until: subject.reading().past(now),
        };
        let stage = match self.stage {
            Stage::Waiting(subject) if self.texts && self.word == Some(Word::Show) => {
                if countdown {
                    Stage::Counting(subject)
                } else {
                    read(subject)
                }
            }
            Stage::Counting(subject) if !countdown => read(subject),
            stage => stage,
        };
        Self { stage, ..self }.at(now)
    }

    pub(super) fn at(self, now: Moment) -> Self {
        match self.stage {
            Stage::Reading { subject, until } if now >= until => Self {
                stage: Stage::Read(subject),
                ..self
            },
            _ => self,
        }
    }

    pub fn shown(self) -> Option<Subject> {
        match self.stage {
            Stage::Counting(subject) | Stage::Reading { subject, .. } => Some(subject),
            Stage::None | Stage::Waiting(_) | Stage::Read(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::ms;
    use super::*;

    fn ready(subject: Subject) -> Notice {
        let notice = Notice::NEW.texts().word(Word::Show);
        if subject.by_game_type() {
            notice.game_type(Some(subject))
        } else {
            notice.force(Some(subject))
        }
    }

    #[test]
    fn a_notice_waits_for_its_word_its_texts_and_the_matchs_time() {
        use Subject::FreezeTag;
        let begun = Notice::NEW.game_type(Some(FreezeTag));
        let shown = |notice: Notice| notice.time_told(true, ms(0)).shown();
        assert_eq!(shown(begun), None);
        assert_eq!(shown(begun.word(Word::Show)), None);
        assert_eq!(shown(begun.texts()), None);
        assert_eq!(begun.texts().word(Word::Show).shown(), None);
        assert_eq!(shown(begun.texts().word(Word::Show)), Some(FreezeTag));
        // The first word stands until the next match, whose texts are here.
        let skipped = begun.texts().word(Word::Skip).word(Word::Show);
        assert_eq!(shown(skipped), None);
        let next = skipped.reset().word(Word::Show);
        assert_eq!(shown(next), None, "no mode began one");
        assert_eq!(shown(next.game_type(Some(FreezeTag))), Some(FreezeTag));
    }

    #[test]
    fn it_shows_through_the_countdown_and_then_for_its_reading_time() {
        for (subject, reading) in [
            (Subject::FreezeTag, 20_000),
            (Subject::CatchTheArtifact, 10_000),
            (Subject::Blackout, 10_000),
            (Subject::FactionWars, 10_000),
        ] {
            let counting = ready(subject).time_told(true, ms(1000));
            assert_eq!(counting.at(ms(90_000)).shown(), Some(subject));
            let reading_from = counting.time_told(false, ms(90_000));
            let end = 90_000 + reading;
            // The match time is told on, and does not begin it again.
            let later = reading_from.time_told(false, ms(95_000));
            assert_eq!(later.at(ms(end - 1)).shown(), Some(subject));
            let read = later.at(ms(end));
            assert_eq!(read.shown(), None);
            // One a match.
            assert_eq!(read.time_told(false, ms(end + 1)).shown(), None);
            assert_eq!(read.game_type(Some(Subject::FreezeTag)).shown(), None);

            // A late join has no countdown.
            let joined = ready(subject).time_told(false, ms(0));
            assert_eq!(joined.at(ms(reading - 1)).shown(), Some(subject));
            assert_eq!(joined.at(ms(reading)).shown(), None);
        }
    }

    #[test]
    fn a_free_interface_ends_only_a_forced_ones_notice() {
        use Subject::{Blackout, CatchTheArtifact, FactionWars, FreezeTag};
        let shown = |notice: Notice| notice.time_told(false, ms(0)).shown();
        assert_eq!(shown(ready(FreezeTag).force(None)), Some(FreezeTag));
        assert_eq!(shown(ready(Blackout).force(None)), None);
        assert_eq!(shown(ready(FactionWars).force(None)), None);
        assert_eq!(
            shown(ready(Blackout).force(Some(FactionWars))),
            Some(FactionWars)
        );
        assert_eq!(shown(ready(Blackout).game_type(None)), Some(Blackout));
        assert_eq!(shown(ready(FreezeTag).game_type(None)), None);
        assert_eq!(
            shown(ready(FreezeTag).game_type(Some(CatchTheArtifact))),
            Some(CatchTheArtifact)
        );
    }
}
