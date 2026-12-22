//! Patch 493: the item cook's assertion "applying several modifiers to the
//! same key: [model]" explains itself (the owner, 2026-12-22: the line should
//! say what made it the next time it comes). item_config_cook::translate_query
//! (0x2F1750) asserts when a second modifier replaces a key the query set
//! already; without a debugger it goes on, the first value kept and the
//! second dropped. At the assertion's start (`item_cook.second_replace`,
//! 0x2F1C25, reached only while the engine writes it: ten a run), the game's
//! log (and srp_patches.log) gets, before the engine's lines:
//!
//! ```text
//! srp: item cook: a second replace of object/model on 3 ak_74m: the first stays, the second is dropped; its 4 modifications, in the cook's order:
//! srp:  1. default 1103: modification 1103
//! srp:  2. upgrade 603 decals_1_1 (item 810, slot 0): modification 990603
//! srp:  3. upgrade 3269 camo_own_ak_74m_victoryday2020 (item 812, slot 2): modification 993269, sets object/model: stays
//! srp:  4. upgrade 2006 fit_ak_74m_pso_1 (item 813, slot 3): modification 992006, sets object/model: dropped
//! ```
//!
//! The cook's map of keys keeps no origin of the first value: the
//! modification that set it is the first before the one applied with a
//! modifier of the same path. Nothing changes what the cook does.

#![forbid(unsafe_code)]

use crate::vostok::console::{self, Line};
use crate::vostok::item_cook::{Applied, Clash, Found, Origin, Path, Step, TOLD};
use crate::vostok::log::{self, Piece};
use crate::vostok::{Context, Flow, NoExit, Thread};

pub fn on_second_replace(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let ctx = &*ctx;
    if let Some(clash) = Clash::at(ctx) {
        for line in lines(&clash) {
            write(ctx.thread(), &line);
        }
    }
    Flow::Continue
}

/// The game's log's mark of a patch's line; srp_patches.log puts its own.
const MARK: &str = "srp: ";

/// One line to the game's log and to srp_patches.log.
fn write(thread: &Thread, line: &Line) {
    console::game_line(thread, line.c_str());
    let text = line.text();
    log::line(&[Piece::Text(text.strip_prefix(MARK).unwrap_or(text))]);
}

/// What became of a modification's value of the key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fate {
    /// It sets the key and its value stays: the first to set it.
    Stays,
    /// It sets the key after the first: its value is dropped.
    Dropped,
    /// It does not set the key, or nothing says so.
    Other,
}

/// The fate of each told modification: the first that sets the key before
/// the one applied stays; the one applied, and any other after the first,
/// is dropped. A modification that sets the key twice itself is the one
/// applied and the first both: it stays (its second modifier is dropped).
fn fates(clash: &Clash<'_>) -> [Fate; TOLD] {
    let mut fates = [Fate::Other; TOLD];
    let sets = |applied: &Applied<'_>| matches!(applied.found, Found::Modification { sets: true, .. });
    let first = clash.applied().iter().position(sets);
    for (i, applied) in clash.applied().iter().enumerate() {
        fates[i] = match (first, clash.applying) {
            (Some(first), _) if i == first => Fate::Stays,
            (_, Some(applying)) if i == applying => Fate::Dropped,
            (Some(first), _) if i > first && sets(applied) => Fate::Dropped,
            _ => Fate::Other,
        };
    }
    fates
}

/// The lines telling `clash`: the item and the key, then each modification.
fn lines<'a>(clash: &'a Clash<'_>) -> impl Iterator<Item = Line> + 'a {
    let mut head = Line::new();
    head.push(MARK);
    head.push("item cook: a second replace of ");
    path(&mut head, &clash.key);
    head.push(" on ");
    head.number(clash.item);
    if let Some(name) = clash.name {
        head.push(" ");
        head.push(name.to_str().unwrap_or("?"));
    }
    head.push(": the first stays, the second is dropped; its ");
    head.number(clash.count as u32);
    head.push(if clash.count == 1 { " modification" } else { " modifications" });
    head.push(", in the cook's order:");
    let fates = fates(clash);
    let more = clash.count.saturating_sub(clash.applied().len());
    let tail = (more > 0).then(|| {
        let mut line = Line::new();
        line.push(MARK);
        line.push(" and ");
        line.number(more as u32);
        line.push(" more");
        line
    });
    core::iter::once(head)
        .chain(clash.applied().iter().enumerate().map(move |(i, applied)| modification(i, applied, fates[i], &clash.key)))
        .chain(tail)
}

/// The line of the `i`th modification.
fn modification(i: usize, applied: &Applied<'_>, fate: Fate, key: &Path<'_>) -> Line {
    let mut line = Line::new();
    line.push(MARK);
    line.push(" ");
    line.number(i as u32 + 1);
    line.push(". ");
    match applied.origin {
        Origin::Default { id } => {
            line.push("default ");
            line.number(id);
        }
        Origin::Own { id, state } => {
            line.push("own record ");
            line.number(id);
            line.push(", state ");
            line.number(u32::from(state));
        }
        Origin::Upgrade { item, dict, name, slot } => {
            line.push("upgrade ");
            line.number(dict);
            if let Some(name) = name {
                line.push(" ");
                line.push(name.to_str().unwrap_or("?"));
            }
            line.push(" (item ");
            line.number(item);
            line.push(", slot ");
            line.number(u32::from(slot));
            line.push(")");
        }
        Origin::Unplaced => line.push("not placed"),
    }
    line.push(": ");
    match applied.found {
        Found::Missing => line.push("no modification of this id"),
        Found::Modification { id, sets } => {
            line.push("modification ");
            line.number(id);
            if sets {
                line.push(", sets ");
                path(&mut line, key);
            }
        }
    }
    match fate {
        Fate::Stays => line.push(": stays"),
        Fate::Dropped => line.push(": dropped"),
        Fate::Other => {}
    }
    line
}

/// `path` as `object/model` (an index as its number).
fn path(line: &mut Line, path: &Path<'_>) {
    for (i, step) in path.steps().iter().enumerate() {
        if i > 0 {
            line.push("/");
        }
        match step {
            Step::Name(name) => line.push(name.to_str().unwrap_or("?")),
            Step::Index(index) => line.number(*index),
        }
    }
}
