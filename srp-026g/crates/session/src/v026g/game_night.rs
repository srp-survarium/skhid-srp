//! The players' next game night (`docs/notes/game-night.md`): planned and
//! signed up for in Discord, told to the page by the Discord bot, and said
//! by the lobby to each game that starts.

use std::time::{Duration, Instant};

/// How long a night stands after it was told. The bot tells it again every
/// 30 s and nothing says that the bot stopped, so a night no longer told is
/// forgotten after this.
pub const STANDS: Duration = Duration::from_secs(300);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameNight {
    Scheduled {
        /// Unix time, in seconds.
        start: u64,
        signed_up: u32,
    },
    /// Started in Discord and not ended.
    Running { signed_up: u32 },
}

impl GameNight {
    /// The bot's form: `state=none`, `state=running&signed_up=N` or
    /// `state=scheduled&start=<Unix seconds>&signed_up=N`. `Ok(None)`:
    /// nothing is planned.
    pub fn parse(state: &str, start: &str, signed_up: &str) -> Result<Option<Self>, &'static str> {
        let signed_up = || signed_up.parse().map_err(|_| "signed_up is not a count");
        match state {
            "none" => Ok(None),
            "running" => Ok(Some(Self::Running {
                signed_up: signed_up()?,
            })),
            "scheduled" => Ok(Some(Self::Scheduled {
                start: start.parse().map_err(|_| "start is not a Unix time")?,
                signed_up: signed_up()?,
            })),
            _ => Err("state is none, scheduled or running"),
        }
    }
}

/// The night last told, while it stands.
#[derive(Default)]
pub struct Told(Option<(GameNight, Instant)>);

impl Told {
    pub fn tell(&mut self, night: Option<GameNight>, now: Instant) {
        self.0 = night.map(|night| (night, now));
    }

    pub fn standing(&self, now: Instant) -> Option<GameNight> {
        self.0
            .filter(|(_, told)| now.duration_since(*told) < STANDS)
            .map(|(night, _)| night)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bots_form_is_one_of_three_states() {
        assert_eq!(GameNight::parse("none", "", ""), Ok(None));
        assert_eq!(
            GameNight::parse("running", "", "12"),
            Ok(Some(GameNight::Running { signed_up: 12 }))
        );
        assert_eq!(
            GameNight::parse("scheduled", "1798912800", "0"),
            Ok(Some(GameNight::Scheduled {
                start: 1798912800,
                signed_up: 0
            }))
        );
        for (state, start, signed_up) in [
            ("", "", ""),
            ("later", "1798912800", "3"),
            ("running", "", ""),
            ("running", "", "-1"),
            ("scheduled", "", "3"),
            ("scheduled", "soon", "3"),
            ("scheduled", "1798912800", "many"),
        ] {
            assert!(GameNight::parse(state, start, signed_up).is_err(), "{state} {start} {signed_up}");
        }
    }

    #[test]
    fn a_night_no_longer_told_is_forgotten() {
        let night = GameNight::Running { signed_up: 3 };
        let now = Instant::now();
        let mut told = Told::default();
        assert_eq!(told.standing(now), None);
        told.tell(Some(night), now);
        assert_eq!(told.standing(now + STANDS - Duration::from_secs(1)), Some(night));
        assert_eq!(told.standing(now + STANDS), None);
        told.tell(Some(night), now + STANDS);
        told.tell(None, now + STANDS);
        assert_eq!(told.standing(now + STANDS), None);
    }
}
