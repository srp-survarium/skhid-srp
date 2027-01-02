//! Patch 612: the match connection is `client_runtime::link`.
//!
//! The game's match client (`survarium::match_client`, the live implementation of its
//! `base_match_client`) keeps building its messages and keeps its handlers; what carried them, the
//! engine's reliable-UDP transport, is the link for this one connection. The lobby's link stays the
//! engine's. Each hook answers for the link, or lets the game's own code run when the connection is
//! the game's own: the default for now; `SKHID_MATCH_LINK=rust` gives a connection to the link.
#![forbid(unsafe_code)]

use crate::vostok::match_link::{self, Asked};
use crate::vostok::{
    Context, Flow, MatchLinkOnConnectExit, MatchLinkOnDisconnectExit, MatchLinkOnEnqueueExit, MatchLinkOnFlushExit,
    MatchLinkOnIsConnectedExit, MatchLinkOnIsDisconnectedExit, MatchLinkOnLastReceivedExit, MatchLinkOnPortsExit,
    NoExit, Reg,
};

pub fn on_connecting(ctx: &mut Context<'_>) -> Flow<NoExit> {
    match_link::connecting(ctx);
    Flow::Continue
}

pub fn on_connect(ctx: &mut Context<'_>) -> Flow<MatchLinkOnConnectExit> {
    if match_link::connect(ctx) { Flow::Exit(MatchLinkOnConnectExit::Returned) } else { Flow::Continue }
}

pub fn on_disconnect(ctx: &mut Context<'_>) -> Flow<MatchLinkOnDisconnectExit> {
    if match_link::disconnect(ctx) { Flow::Exit(MatchLinkOnDisconnectExit::Returned) } else { Flow::Continue }
}

pub fn on_ports(ctx: &mut Context<'_>) -> Flow<MatchLinkOnPortsExit> {
    if match_link::ports(ctx) { Flow::Exit(MatchLinkOnPortsExit::Returned) } else { Flow::Continue }
}

pub fn on_enqueue(ctx: &mut Context<'_>) -> Flow<MatchLinkOnEnqueueExit> {
    if match_link::enqueue(ctx) { Flow::Exit(MatchLinkOnEnqueueExit::Returned) } else { Flow::Continue }
}

pub fn on_flush(ctx: &mut Context<'_>) -> Flow<MatchLinkOnFlushExit> {
    if match_link::flush(ctx) { Flow::Exit(MatchLinkOnFlushExit::Returned) } else { Flow::Continue }
}

pub fn on_is_connected(ctx: &mut Context<'_>) -> Flow<MatchLinkOnIsConnectedExit> {
    match match_link::answer(Asked::Connected) {
        Some(answer) => {
            ctx.set_reg(Reg::Eax, answer);
            Flow::Exit(MatchLinkOnIsConnectedExit::Returned)
        }
        None => Flow::Continue,
    }
}

pub fn on_is_disconnected(ctx: &mut Context<'_>) -> Flow<MatchLinkOnIsDisconnectedExit> {
    match match_link::answer(Asked::Disconnected) {
        Some(answer) => {
            ctx.set_reg(Reg::Eax, answer);
            Flow::Exit(MatchLinkOnIsDisconnectedExit::Returned)
        }
        None => Flow::Continue,
    }
}

pub fn on_last_received(ctx: &mut Context<'_>) -> Flow<MatchLinkOnLastReceivedExit> {
    match match_link::answer(Asked::HeardAt) {
        Some(answer) => {
            ctx.set_reg(Reg::Eax, answer);
            Flow::Exit(MatchLinkOnLastReceivedExit::Returned)
        }
        None => Flow::Continue,
    }
}

pub fn on_dispatch(ctx: &mut Context<'_>) -> Flow<NoExit> {
    match_link::dispatch(ctx);
    Flow::Continue
}

pub fn on_network_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    match_link::network_turn(ctx);
    Flow::Continue
}
