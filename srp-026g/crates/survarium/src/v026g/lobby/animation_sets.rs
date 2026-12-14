//! The animation set a player chooses (`weapon-handling-021.md`): srp's own
//! wire, on the ranking page's request (`3B`) at reserved starts and its
//! reply (`91`), as the faces are (`faces.rs`, `lobby.md` §2.16.10). Only
//! srp's changed lobby movie asks; a stock game never does.
//!
//! [`ANIMATION_SETS_FIRST`] asks for the account's set,
//! [`ANIMATION_SETS_FIRST`] + 1 + [`AnimationSet::code`] chooses one; each
//! is answered with the state ([`animation_set_state`]) at
//! [`ANIMATION_SETS_FIRST`].

use srp_modifier_kinds::AnimationSet;

use super::push::{Ranked, elo_rows};
use super::{ServerMessage, WireError};

/// The start that asks for the account's set; the next two choose one.
pub const ANIMATION_SETS_FIRST: u32 = 2_097_100_000;
/// The first field of the answer's row.
pub const ANIMATION_SETS_VERSION: &str = "A1";

/// A request of the animation sets, by its start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimationSetRequest {
    State,
    Choose(AnimationSet),
}

/// The request a reserved start is, if it is one of the animation sets'.
pub fn animation_set_request(start: u32) -> Option<AnimationSetRequest> {
    if start == ANIMATION_SETS_FIRST {
        return Some(AnimationSetRequest::State);
    }
    AnimationSet::ALL
        .into_iter()
        .find(|set| start == ANIMATION_SETS_FIRST + 1 + u32::from(set.code()))
        .map(AnimationSetRequest::Choose)
}

/// What a request did, said in the answer.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimationSetDone {
    /// Only the state.
    Stated = 0,
    /// The set asked for is the account's now.
    Chosen = 1,
    /// Nothing changed: asked in a match or on the way to one, which plays
    /// the set it was made with.
    Refused = 2,
}

/// `91` at [`ANIMATION_SETS_FIRST`], one row: `A1;<done>;<set>` (`done` an
/// [`AnimationSetDone`], `set` the account's [`AnimationSet::code`]).
pub fn animation_set_state(
    done: AnimationSetDone,
    set: AnimationSet,
) -> Result<ServerMessage, WireError> {
    let row = Ranked {
        name: state_name(done, set),
        favourite: None,
    };
    elo_rows(&[(ANIMATION_SETS_FIRST, &row)])
}

fn state_name(done: AnimationSetDone, set: AnimationSet) -> String {
    format!("{ANIMATION_SETS_VERSION};{};{}", done as u8, set.code())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_start_is_one_request_between_the_faces_and_the_action_mark() {
        const {
            assert!(ANIMATION_SETS_FIRST > super::super::faces::FACES_LAST);
            assert!(ANIMATION_SETS_FIRST + 2 < super::super::push::ACTION_MARK_START);
        }
        assert_eq!(
            animation_set_request(ANIMATION_SETS_FIRST),
            Some(AnimationSetRequest::State)
        );
        assert_eq!(
            animation_set_request(ANIMATION_SETS_FIRST + 1),
            Some(AnimationSetRequest::Choose(AnimationSet::V026))
        );
        assert_eq!(
            animation_set_request(ANIMATION_SETS_FIRST + 2),
            Some(AnimationSetRequest::Choose(AnimationSet::V021))
        );
        for start in [ANIMATION_SETS_FIRST - 1, ANIMATION_SETS_FIRST + 3] {
            assert_eq!(animation_set_request(start), None);
        }
    }

    #[test]
    fn the_state_is_one_row_at_the_first_start() {
        assert_eq!(state_name(AnimationSetDone::Chosen, AnimationSet::V021), "A1;1;1");
        assert_eq!(state_name(AnimationSetDone::Stated, AnimationSet::V026), "A1;0;0");
        let mut client = super::super::client_model::Client::signed_in();
        let answer = animation_set_state(AnimationSetDone::Refused, AnimationSet::V026).unwrap();
        assert_eq!(
            client.receive(&answer).unwrap(),
            super::super::client_model::Decoded::EloList(vec![(
                "A1;2;0".to_owned(),
                ANIMATION_SETS_FIRST,
                0,
                0
            )])
        );
    }
}
