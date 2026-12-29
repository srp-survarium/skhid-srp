//! Freeze Tag's state in the player's language.
#![forbid(unsafe_code)]
use super::super::freeze::{FreezeTag, Line, Message, Outcome, Revealed, Verdict, Who};
use super::super::{Modes, values::Seconds};
use crate::native::hud::{frame::Texts, prompt};
use std::num::NonZeroI32;

/// What the mode says in the use prompt's place, if anything.
pub(in crate::native::hud) fn line(texts: &Texts, modes: &Modes) -> Option<prompt::Line> {
    let (text, done) = match modes.freeze_tag().and_then(FreezeTag::line)? {
        Line::Frozen { thawed, alone } => {
            let left = alone.seconds_up().short();
            (texts.format("st_srp_hud_freeze_frozen", &[&left]), thawed)
        }
        Line::Thawing(thawed) => (texts.get("st_srp_hud_freeze_thawing").into_owned(), thawed),
        Line::Countdown(left) => {
            let left = left.seconds_up().long();
            let text = format!("{} {left}", texts.get("st_final_countdown"));
            return Some(prompt::Line {
                text,
                progress: None,
            });
        }
    };
    Some(prompt::Line {
        text,
        progress: NonZeroI32::new(done.get().into()),
    })
}

pub(super) fn message(texts: &Texts, message: &Message) -> String {
    match message {
        Message::Verdict(verdict) => decided(texts, *verdict),
        Message::Reveals(reveals) => {
            let lines: Vec<_> = reveals.iter().map(|&line| reveal(texts, line)).collect();
            lines.join("\n")
        }
    }
}

fn decided(texts: &Texts, verdict: Verdict) -> String {
    match verdict {
        Verdict::Match(outcome) => texts
            .get(match outcome {
                Outcome::Won => "st_srp_hud_freeze_win",
                Outcome::Lost => "st_srp_hud_freeze_lose",
                Outcome::Drawn => "st_srp_hud_freeze_draw",
            })
            .into_owned(),
        Verdict::Round { outcome, next } => {
            let key = match outcome {
                Outcome::Won => "st_srp_hud_freeze_round_win",
                Outcome::Lost => "st_srp_hud_freeze_round_lose",
                Outcome::Drawn => "st_srp_hud_freeze_round_draw",
            };
            texts.format(key, &[&count(next)])
        }
    }
}

fn reveal(texts: &Texts, Revealed { who, after }: Revealed) -> String {
    match after {
        Some(after) => {
            let key = match who {
                Who::Viewer => "st_srp_hud_freeze_reveal_self",
                Who::Teammate => "st_srp_hud_freeze_reveal_teammate",
                Who::Enemy => "st_srp_hud_freeze_reveal_enemy",
            };
            texts.format(key, &[&count(after)])
        }
        None => texts
            .get(match who {
                Who::Viewer => "st_srp_hud_freeze_revealed_self",
                Who::Teammate => "st_srp_hud_freeze_revealed_teammate",
                Who::Enemy => "st_srp_hud_freeze_revealed_enemy",
            })
            .into_owned(),
    }
}

/// Seconds alone: the texts say what they are.
fn count(seconds: Seconds) -> String {
    seconds.get().to_string()
}
