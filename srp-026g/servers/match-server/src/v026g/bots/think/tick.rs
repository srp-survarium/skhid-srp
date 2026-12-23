//! What the stages of a bot's tick share ([`super::Bots::ticks`] runs them in order, once for each tick due): the match's
//! parts they work on ([`TickCtx`]) and what one stage hands the next ([`Reckoned`], [`Encoded`]).

#[cfg(feature = "jump-test")]
use super::super::jump_test::JumpTest;
use super::super::side_states::SideState;
use super::super::{Clock, Made, MatchView, PlaceView, PlayerInput, Searching, Tactics, Tracker, Tuning, World, body};

/// What the ticks of one bot work on besides the bot itself: borrowed once for all its ticks of the poll, and named as in
/// [`super::Bots`], but for its side's state.
pub(super) struct TickCtx<'a> {
    /// What the bot's side shares.
    pub(super) state: &'a mut SideState,
    /// The tuning of its side.
    pub(super) tuning: &'a Tuning,
    pub(super) clock: &'a Clock,
    pub(super) view: &'a MatchView,
    pub(super) tracker: &'a mut Tracker,
    pub(super) tactics: &'a Option<Tactics>,
    /// The map the body is reckoned on.
    pub(super) world: Option<&'a World>,
    pub(super) searching: &'a mut Searching,
    pub(super) press: &'a mut body::PressMatch,
    /// TEST ONLY: the jump test for the real client (`jump_test.rs`).
    #[cfg(feature = "jump-test")]
    pub(super) jump_test: &'a mut Option<JumpTest>,
    /// The inputs the poll's bots made.
    pub(super) made: &'a mut Vec<Made>,
}

/// Where the bot is before the tick's decision.
pub(super) struct Reckoned<'a> {
    /// Its reckoned body.
    pub(super) estimate: Option<body::Estimate>,
    /// Its place in the view, alive.
    pub(super) me: Option<&'a PlaceView>,
    /// Whether a jump this tick would go.
    pub(super) may_jump: bool,
}

/// The tick's decision as the client would send it.
pub(super) struct Encoded {
    /// The input to send, if one is needed.
    pub(super) input: Option<PlayerInput>,
    pub(super) keys: u32,
    pub(super) turn: (f32, f32),
    /// The part of the pitch turn the kick takes.
    pub(super) taken: f32,
}
