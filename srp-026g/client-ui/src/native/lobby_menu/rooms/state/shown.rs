//! What the picture shows, read from the state.
use super::super::barred::{Loadouts, Reason};
use super::super::event::Squad;
use super::super::form::{Digits, Form, Missing};
use super::super::list::{self, Listing};
use super::super::members::Members;
use super::super::own::{Door, Hold, Queue, Room, WayIn};
use super::super::pool::Entry;
use super::super::refusal::{Refusal, Said};
use super::super::terms::{Cap, Clock, Fit, MapId, Phase};
use super::{Browse, Maps, Rooms, Target, View, Whereabouts};
use std::time::Duration;
use ui_model::rooms::{Command, Key, Page, Pending, Suggestion};

/// The create window: before the maps are in there is nothing to choose
/// from, and nothing wrong.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Making<'a> {
    Checking(Digits),
    Form(Form<'a>),
}

/// The line beside Create.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum MakingLine {
    Checking,
    Missing(Missing),
    /// None of the ticked maps has the chosen version.
    NoMapOfVersion,
    Said(Said),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PlayWord {
    /// The game's own label.
    Play,
    /// A squad's leader plays for it.
    InSquad,
    /// Red, as the next.
    LeaveRoom,
    LeaveQueue,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Light {
    Lit,
    Grey,
    /// Grey, and its tip says why: `Rooms::reasons`.
    Blocked,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum JoinWord {
    Join,
    Queue,
    LeaveQueue,
}

/// What the top menu's tab says.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum TabWord {
    Rooms,
    Queue { place: u32 },
    Vote(Clock),
    InMatch,
    Members { members: u8, places: u8 },
}

/// What an empty list says.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum EmptyList {
    PressPlay,
    MakeOne,
    /// Neither can be done now.
    Quiet,
}

/// The line of the banner of the player's room.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Hint {
    Unfit(Fit),
    Said(Said),
    /// Into the match by itself in this many seconds.
    GoesIn(u32),
    Held(Hold),
    /// The match is played: the next one, or a place in this one.
    LateToMatch,
    YouStart,
    OwnerStarts,
    /// Bots fill the match the vote leads to.
    VoteOrBots,
    MorePlayers,
}

impl Rooms {
    pub fn page(&self) -> Page {
        let browse = |page| match page {
            Browse::List => Page::List,
            Browse::Create => Page::Create,
        };
        match self.place {
            Whereabouts::Outside { shown: false, .. } | Whereabouts::Member(_, None) => {
                Page::Hidden
            }
            Whereabouts::Outside { page, .. } => browse(page),
            Whereabouts::Member(_, Some(View::OwnRoom)) => Page::Room,
            Whereabouts::Member(_, Some(View::Browse(page))) => browse(page),
        }
    }

    pub fn is_shown(&self) -> bool {
        self.page() != Page::Hidden
    }

    pub fn room(&self) -> Option<&Room> {
        self.own().map(|own| &*own.room)
    }

    pub fn queue(&self) -> Option<Queue> {
        match self.place {
            Whereabouts::Outside { queue, .. } => queue,
            Whereabouts::Member(..) => None,
        }
    }

    /// The tab is yellow, and Play is the rooms'.
    pub fn is_marked(&self) -> bool {
        self.room().is_some() || self.queue().is_some()
    }

    pub fn list(&self) -> &Listing {
        &self.list
    }

    pub fn chosen(&self) -> Option<&list::Room> {
        self.list.get(self.chosen?)
    }

    pub fn typed_pin(&self) -> Digits {
        self.pin
    }

    /// Those of the chosen room, once they are told.
    pub fn members(&self) -> Option<&Members> {
        let key = self.chosen()?.key;
        self.members.as_ref().filter(|members| members.key == key)
    }

    pub fn offer(&self) -> Option<Suggestion> {
        self.requests.suggestion()
    }

    /// The button whose press waits for its answer is grey until then.
    pub fn pending(&self, now: Duration) -> Option<Pending> {
        self.requests.pending(now)
    }

    /// What went wrong, for the list.
    pub fn said(&self) -> Option<Said> {
        self.word.said()
    }

    pub fn making(&self) -> Making<'_> {
        match &self.maps {
            Maps::Loading { pin, .. } => Making::Checking(*pin),
            Maps::Ready { pool, draft, .. } => Making::Form(Form {
                pool,
                settings: *draft,
            }),
        }
    }

    pub fn making_line(&self) -> Option<MakingLine> {
        let form = match self.making() {
            Making::Checking(_) => return Some(MakingLine::Checking),
            Making::Form(form) => form,
        };
        if let Some(missing) = form.missing() {
            return Some(MakingLine::Missing(missing));
        }
        Some(match self.said()? {
            Said::Refused(Refusal::NoMap) if form.made().version.is_some() => {
                MakingLine::NoMapOfVersion
            }
            said => MakingLine::Said(said),
        })
    }

    /// What a card, a room or a match is played on.
    pub fn map(&self, map: MapId) -> Option<&Entry> {
        match &self.maps {
            Maps::Loading { .. } => None,
            Maps::Ready { pool, .. } => pool.entry(map),
        }
    }

    /// The server plays no matches with bots now.
    pub fn has_no_bots(&self) -> bool {
        matches!(&self.maps, Maps::Ready { pool, .. } if pool.bots.is_none())
    }

    /// The game's search panel is not shown to a member, whom the server
    /// sends to its room's match, nor right after a press.
    pub fn hides_search(&self, now: Duration) -> bool {
        self.room().is_some() || self.asks_play(now) || self.requests.schedule.fast(now)
    }

    /// Whether the results of the match just played take a drop card.
    pub fn takes_drop_card(&self) -> bool {
        self.room().is_none_or(|room| room.kind().takes_drop_card())
    }

    pub fn may_play(&self) -> bool {
        self.squad != Squad::Soldier && self.loadouts == Loadouts::Ready
    }

    pub fn may_make(&self) -> bool {
        self.squad != Squad::Soldier && self.loadouts.may_make()
    }

    /// Whether a room of this cap may be asked for.
    pub fn may_enter(&self, cap: Cap) -> bool {
        self.squad != Squad::Soldier && self.loadouts.may_enter(cap)
    }

    /// The tip of a button that is `Light::Blocked`, a line each. None before
    /// the loadouts are told.
    pub fn reasons(&self) -> Vec<Reason> {
        let soldier = (self.squad == Squad::Soldier).then_some(Reason::NotSquadLeader);
        soldier.into_iter().chain(self.loadouts.reasons()).collect()
    }

    /// Play was pressed, whatever it said, and its answer is not here yet.
    pub fn asks_play(&self, now: Duration) -> bool {
        self.requests.asking_play(now)
    }

    pub(super) fn queues_for(&self, key: Key) -> bool {
        self.queue().is_some_and(|queue| queue.key == key)
    }

    /// A member goes to no full room, and is in its own.
    pub(super) fn is_way_to(&self, target: &Target) -> bool {
        self.room()
            .is_none_or(|own| own.key != target.key && !target.is_full)
    }

    /// What Play is the way out of.
    pub(super) fn leave(&self) -> Option<(PlayWord, Command)> {
        match &self.place {
            Whereabouts::Member(own, _) if !own.room.keeps_seat() => {
                Some((PlayWord::LeaveRoom, Command::Leave))
            }
            Whereabouts::Outside { queue: Some(_), .. } => {
                Some((PlayWord::LeaveQueue, Command::LeaveQueue))
            }
            Whereabouts::Member(..) | Whereabouts::Outside { queue: None, .. } => None,
        }
    }

    pub fn play(&self, now: Duration) -> (PlayWord, Light) {
        let asking = self.asks_play(now);
        let lit = |on| {
            if on && !asking {
                Light::Lit
            } else {
                Light::Grey
            }
        };
        if let Some((word, _)) = self.leave() {
            return (word, lit(true));
        }
        let word = match self.squad {
            Squad::Soldier => PlayWord::InSquad,
            Squad::NoneOrLeader => PlayWord::Play,
        };
        let lit = if self.may_play() {
            lit(self.game_plays)
        } else {
            Light::Blocked
        };
        (word, lit)
    }

    /// None: no room is chosen, and there is no such button.
    pub fn join(&self, now: Duration) -> Option<(JoinWord, Light)> {
        let room = self.chosen()?;
        let waits = matches!(
            self.pending(now),
            Some(Pending::Enter | Pending::Command(Command::LeaveQueue))
        );
        let lit = |on| {
            if on && !waits {
                Light::Lit
            } else {
                Light::Grey
            }
        };
        if self.queues_for(room.key) {
            return Some((JoinWord::LeaveQueue, lit(true)));
        }
        let target = Target::from(room);
        // A member queues for no room.
        let word = if target.is_full && self.room().is_none() {
            JoinWord::Queue
        } else {
            JoinWord::Join
        };
        let lit = if !self.is_way_to(&target) {
            Light::Grey
        } else if self.may_enter(target.cap) {
            lit(true)
        } else {
            Light::Blocked
        };
        Some((word, lit))
    }

    /// The list's New room.
    pub fn new_room(&self) -> Light {
        if self.may_make() {
            Light::Lit
        } else {
            Light::Blocked
        }
    }

    pub fn empty_list(&self, now: Duration) -> EmptyList {
        let (word, lit) = self.play(now);
        let plays = matches!(word, PlayWord::Play | PlayWord::InSquad);
        if plays && lit == Light::Lit {
            EmptyList::PressPlay
        } else if self.may_make() {
            EmptyList::MakeOne
        } else {
            EmptyList::Quiet
        }
    }

    pub fn tab(&self, now: Duration) -> TabWord {
        if self.is_shown() {
            return TabWord::Rooms;
        }
        match &self.place {
            Whereabouts::Outside { queue, .. } => queue.map_or(TabWord::Rooms, |queue| {
                TabWord::Queue { place: queue.place }
            }),
            Whereabouts::Member(own, _) => match own.room.phase {
                Phase::Vote { left } => TabWord::Vote(Clock(left.saturating_sub(own.passed(now)))),
                Phase::Match { .. } => TabWord::InMatch,
                Phase::Waiting => TabWord::Members {
                    members: own.room.humans(),
                    places: own.room.seats.places(),
                },
            },
        }
    }

    /// The banner's clock: what is left of the vote, or how long the match
    /// is played. A room that waits counts its members instead.
    pub fn room_clock(&self, now: Duration) -> Option<Clock> {
        let own = self.own()?;
        let passed = own.passed(now);
        match own.room.phase {
            Phase::Waiting => None,
            Phase::Vote { left } => Some(Clock(left.saturating_sub(passed))),
            Phase::Match { played } => Some(Clock(played.saturating_add(passed))),
        }
    }

    pub fn hint(&self, now: Duration) -> Option<Hint> {
        let own = self.own()?;
        let room = &own.room;
        let unfit = room.unfit().map(Hint::Unfit);
        let said = self.said().map(Hint::Said);
        match room.phase {
            Phase::Vote { .. } => unfit.or(said),
            Phase::Match { .. } => Some(match room.way_in {
                Some(WayIn::Opens(secs)) => Hint::GoesIn(secs.saturating_sub(own.passed(now))),
                Some(WayIn::Held(hold)) => Hint::Held(hold),
                None => unfit.unwrap_or(Hint::LateToMatch),
            }),
            Phase::Waiting => match room.door {
                // The kit is marked at the member's own row alone.
                Door::Public(None) => said.or(Some(Hint::MorePlayers)),
                Door::Public(Some(_)) => said.or(Some(Hint::VoteOrBots)),
                Door::Private(..) => unfit.or(said).or(Some(if room.is_mine() {
                    Hint::YouStart
                } else {
                    Hint::OwnerStarts
                })),
            },
        }
    }
}
