//! Patch 293: the processor's instruction sets, read once at the process's
//! start, and each hot function with variants pointed at the best one it
//! runs (vostok::cpu has how and why). `SKHID_SIMD=sse2` keeps every
//! baseline (`sse4.1` caps there), for tests; one log line says what was
//! found and chosen.

#![forbid(unsafe_code)]

use crate::vostok::cpu::{self, Cap, NotStarted};
use crate::vostok::log::{Piece::*, line};
use crate::vostok::memory_profile::environment;
use crate::vostok::{Context, Flow, InstallRefused, NoExit};

/// The variable that caps the instruction sets.
const VARIABLE: &[u8] = b"SKHID_SIMD\0";

/// `SKHID_SIMD` as the game was started with it; None for a value it does
/// not know (then everything found is used).
fn cap(value: Option<&[u8]>) -> Option<Cap> {
    match value {
        None => Some(Cap::Found),
        Some(v) if v.eq_ignore_ascii_case(b"sse2") => Some(Cap::Sse2),
        Some(v) if v.eq_ignore_ascii_case(b"sse4.1") || v.eq_ignore_ascii_case(b"sse41") => Some(Cap::Sse41),
        Some(_) => None,
    }
}

pub fn on_start(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let mut value = [0u8; 16];
    let asked = cap(environment(ctx.thread(), VARIABLE, &mut value));
    if asked.is_none() {
        line(&[Text("simd: SKHID_SIMD is sse2 or sse4.1; its value ignored")]);
    }
    let started = match cpu::start(ctx, asked.unwrap_or(Cap::Found)) {
        Ok(started) => started,
        Err(NotStarted::NotTheStart) => {
            line(&[Text("simd: not at the start; every baseline kept")]);
            return Flow::Continue;
        }
    };
    let mut pieces = [Text(""); 40];
    let mut n = 0;
    let mut put = |piece| {
        if n < pieces.len() {
            pieces[n] = piece;
            n += 1;
        }
    };
    put(Text("simd: the processor has"));
    for (name, has) in started.read.named() {
        put(Text(if has { " " } else { " no " }));
        put(Text(name));
    }
    put(Text(if started.read.ymm_saved() { ", the OS saves ymm" } else { ", ymm not saved" }));
    put(Text("; level "));
    put(Text(started.features.level().name()));
    if asked != Some(Cap::Found) && asked.is_some() {
        put(Text(" (capped by SKHID_SIMD)"));
    }
    put(Text(", "));
    put(Dec(started.installed));
    put(Text(" variants installed"));
    line(&pieces[..n]);
    if let Some(InstallRefused::Changed { site } | InstallRefused::Protect { site }) = started.refused {
        line(&[Text("simd: the jump at "), Hex(site), Text(" was not the build's or not writable; its baseline kept")]);
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_variable() {
        assert_eq!(cap(None), Some(Cap::Found));
        assert_eq!(cap(Some(b"SSE2")), Some(Cap::Sse2));
        assert_eq!(cap(Some(b"sse4.1")), Some(Cap::Sse41));
        assert_eq!(cap(Some(b"avx")), None);
    }
}
