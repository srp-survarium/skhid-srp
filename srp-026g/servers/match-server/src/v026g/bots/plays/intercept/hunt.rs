//! Intercept by a man who was told to hunt whoever carries the thing of a mission (`hunt carrier-of=`). The match says who has it, where he
//! brings it and where those who hunt last knew the thing to be ([`Hunt`], his duty). The play is Artifact Hunt's, and only this differs:
//! whom it goes for, where that one brings it and how many are sent. A man who knows where the carrier is takes a post at him
//! ([`super::armed`]); one who has no post goes to where the thing was last known and searches round it. Nobody is told where it is: who
//! loses the carrier searches, and finds him only by his own senses or a mate's word.

use super::super::duty::Duty;
use super::super::search_area::{next_spot, search_spots, walk_at, walk_to};
use super::super::{Candidate, Ctx, Input, Place, PlayKind, Step, TargetRef, Vec3};
use super::posts::Post;
use super::{Carry, armed};
use crate::v026g::bots::body::Carried;

/// What a man on a hunt is told.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Hunt {
    /// Who has the thing in both hands. None: it lies, or it is put down for good.
    pub(crate) holder: Option<Place>,
    /// Where he brings it. None: nobody can say.
    pub(crate) to: Option<Vec3>,
    /// Where those who hunt it last knew it to be.
    pub(crate) known: Vec3,
}

/// The search round the place where the thing was last known goes this far, metres (chosen).
const SEARCH_M: f32 = 12.0;
/// He looks about him on the way when he is this near a spot of it, metres (chosen).
const NEAR_M: f32 = 8.0;

/// The walk round the place where the thing was last known.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Search {
    centre: Option<Vec3>,
    spots: Vec<Vec3>,
    next: usize,
}

impl<'a> Ctx<'a> {
    /// His hunt, if he is on one.
    pub(super) fn hunt(&self) -> Option<&'a Hunt> {
        match self.bot.duty? {
            Duty::Hunt(hunt) => Some(hunt),
            Duty::Post(_) | Duty::Round(_) | Duty::Follow(_) | Duty::Lead(_) | Duty::Carry(_) | Duty::LieInWait(_) | Duty::Meet(_) => None,
        }
    }

    /// The carry that he goes against: a mission's thing is gone for as the artefact is, a post each, whatever its carrier's hands can do.
    pub(super) fn hunt_carry(&self, hunt: &Hunt) -> Option<Carry> {
        let who = hunt.holder.filter(|&holder| self.intercept_is_enemy(holder))?;
        Some(Carry { item: Carried::Artefact, carrier: Some(who) })
    }

    /// How many are sent after him: every man of the hunt's group who lives.
    pub(super) fn hunters_sent(&self) -> usize {
        self.view.mates_of(self.me.scope()).filter(|mate| mate.bot && mate.alive).count()
    }
}

/// The posts for `sent` men: whoever there is none for of `posts` follows him.
pub(super) fn with_followers(mut posts: Vec<(u32, Post)>, sent: usize) -> Vec<(u32, Post)> {
    /// The keys below are the named posts'.
    const FIRST: u32 = 4;
    let more = sent.saturating_sub(posts.len());
    posts.extend((FIRST..).take(more).map(|key| (key, Post::Behind)));
    posts
}

/// The posts at the carrier, and the way to where the thing was last known for whoever gets none. A hunter goes whatever his character,
/// and there however far it is.
pub(super) fn candidates(cx: &Ctx, hunt: &Hunt, out: &mut Vec<Candidate>) {
    if let Some(carry) = cx.hunt_carry(hunt) {
        armed::candidates(cx, &carry, true, out);
    }
    let whoever_wherever = [(Input::Personality, 1.0), (Input::PathDist, 0.0)];
    out.extend(cx.candidate_given(PlayKind::Intercept, TargetRef::Point(hunt.known), None, &whoever_wherever));
}

/// To the spots round where the thing was last known, one after another, and round them again.
pub(super) fn search(search: &mut Search, hunt: &Hunt, cx: &Ctx) -> Step {
    if search.centre != Some(hunt.known) {
        let spots = search_spots(cx, hunt.known, SEARCH_M);
        *search = Search { centre: Some(hunt.known), spots, next: 0 };
    }
    if let Some(spot) = next_spot(cx, &search.spots, &mut search.next) {
        return walk_to(cx, spot, NEAR_M);
    }
    search.next = 0;
    walk_at(cx, hunt.known, NEAR_M)
}

#[cfg(test)]
mod tests;
