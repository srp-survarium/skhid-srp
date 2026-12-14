//! The animation set an account plays (`docs/notes/weapon-handling-021.md`):
//! the lobby's side of its wire (`survarium::v026g::lobby::animation_sets`,
//! `lobby.md` §2.16.10). The movie asks for the state and chooses a set; the
//! account's set goes into every kit of its next match's profile
//! (`play::match_profile`).

use session::LockExt;
use srp_modifier_kinds::AnimationSet;
use survarium::v026g::lobby::animation_sets::{self as wire, AnimationSetDone, AnimationSetRequest};

use super::core::{Core, Who};

impl Core<'_> {
    /// An animation sets request (`3B` at their starts): answered with the
    /// state.
    pub(super) fn animation_set_request(&mut self, who: &Who, request: AnimationSetRequest) {
        let done = match request {
            AnimationSetRequest::State => AnimationSetDone::Stated,
            AnimationSetRequest::Choose(set) => self.animation_set_choose(who, set),
        };
        let set = who.account.locked().animations;
        self.send_made(who.addr, wire::animation_set_state(done, set));
    }

    /// `set` the asker's, not while it is in a match or on its way to one
    /// (as a face: the match was made with its set, one for the whole match).
    fn animation_set_choose(&mut self, who: &Who, set: AnimationSet) -> AnimationSetDone {
        let free = self
            .player(who.addr)
            .is_some_and(|player| player.in_match.is_none() && player.connect.is_none());
        if !free {
            log::info!("{}: choose the animation set {set:?}: refused in a match", who.name);
            return AnimationSetDone::Refused;
        }
        let changed = {
            let mut account = who.account.locked();
            let changed = account.animations != set;
            account.animations = set;
            changed
        };
        if changed {
            log::info!("{}: animation set {set:?}", who.name);
            self.accounts.mark_dirty(who.account_id);
        }
        AnimationSetDone::Chosen
    }
}
