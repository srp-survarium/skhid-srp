//! When and where a mission's people come into the match, and what became of each.
//!
//! Each man has a body from his entry to his death. If the match has none for him he waits for a dead man's, or for the body of one
//! who is far from every player ([`super::lending`], [`super::far`]). Who gave his body up is away until a player is near him again
//! or the story needs him. The men are told by their places in the mission's list ([`mission::cast::Cast::men`]).

use std::collections::BTreeSet;
use std::slice;

use mission::borrowed::BRING_WAITS_MS;
use mission::map::Position;
use mission::{Drawn, Name};

use super::cast::{Begins, Out, begins};
use super::posts::Posts;
use super::story_clock::StoryTime;
use super::entries::{APART, Field, Ways};

/// A man comes into the match at this point.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub man: usize,
    pub at: Name,
}

/// How it stands with one of a mission's people.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    /// The mission began without him, and the story has not asked for him: he is neither alive nor dead.
    Awaited,
    /// The story has asked for him, and he is not in the match yet: he is still to come, and none of the living.
    Coming,
    /// Whoever belongs to the mission from its start lives from then on, with or without a body.
    Alive,
    Dead,
    /// He could not come into the match and never will. Nobody killed him.
    NeverCame,
    /// The story has sent him out of it for good. Nobody killed him.
    Dismissed,
}

/// What a world that the match trusts shows of the mission's people. The times are the match's, in milliseconds, but for
/// `story`.
pub struct News {
    pub time: u32,
    /// The story's time at the world's.
    pub story: StoryTime,
    /// No game can change any more what it played up to this time. None: it can change everything.
    pub settled: Option<u32>,
    /// In the order of the mission's list.
    pub men: Vec<Stands>,
}

/// How a world shows a man.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stands {
    /// He is not in the match.
    Nowhere,
    /// He is in the match, and the world does not say more.
    Unread,
    Dead,
    At(Position),
}

/// The bodies of a mission that is being played, by the men they are for.
#[derive(Clone, Debug, PartialEq)]
pub struct Bodies(Vec<Member>);

/// One of the mission's people.
#[derive(Clone, Debug, PartialEq)]
struct Member {
    state: State,
    /// He is one of the living whether the match has him or not.
    is_from_the_start: bool,
    /// He has given up his body before, and comes back to where he was.
    returns: bool,
    /// The story cannot do without him: the cast says so, or the story has brought him.
    is_needed: bool,
    /// The points of the map at which he would come in on a trap.
    trapped: BTreeSet<Name>,
    /// The point to which the story sends him, wherever he comes in. None: it names none.
    goes_to: Option<Name>,
    /// The story is done with him. A body that he has goes out of the match when no player sees it.
    is_dismissed: bool,
    /// The wave that sent him is a patient one: [`Wave::patient`].
    is_patient: bool,
    /// The wave that sent him goes on without him if the match has no body for him after this time.
    body_by: Option<StoryTime>,
}

/// The waits are by the story's time; the times at which he was told to come in and came in are the match's, in milliseconds.
#[derive(Clone, Debug, PartialEq)]
enum State {
    /// He has no body and does not wait for one.
    Out(Out),
    /// He stands at this point when the match begins.
    First { at: Name },
    /// He had a body at the checkpoint and comes back at this point once he has one, seen or not.
    Returns { at: Name },
    /// He comes at this point when the man before him has gone on by `gap` metres from where he came in.
    Behind { man: usize, stop: Name, gap: f64 },
    /// The story has sent him in a wave, which comes at the time `due`; None: the director has not let it come yet.
    Sent { due: Option<StoryTime>, wave: Wave },
    /// He is wanted at one of these points and comes where no player can see it.
    Looks { at: Vec<Name>, search: Search },
    /// The games were told to let him in at this point and time. No world has shown yet that they did.
    Told { at: Name, time: u32 },
    /// He came in at this point and time.
    In { at: Name, since: u32 },
    Dead,
    NeverCame,
    /// The story has sent him out, and he has no body.
    Gone,
    /// He lives and has given up his body: no player is near the point at which he was.
    Away { at: Name },
}

/// How the men of a wave come in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wave {
    /// The entries that the story names for it, the first of them first.
    pub from: Vec<Name>,
    /// So long only those will do, in milliseconds.
    pub entry_wait: u32,
    /// For so long it waits for bodies.
    pub body_wait: u32,
    /// Its men wait for as long as it takes for one of its points or an entry that no player sees, and take no other.
    pub patient: bool,
}

/// Where a man may come in besides the points where he is wanted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Search {
    /// Nowhere, until this time: he takes the first of those points that lets him in. `wait`: how long that is in all.
    AsNamed { until: StoryTime, wait: u32 },
    /// At any entry of the map, until this time.
    Entries { until: StoryTime },
    /// At any point of the map, however long it lasts.
    AnyPoint,
    /// At any entry of the map, however long it lasts: he was there before, and comes back to where he was.
    Back,
    /// At the points where he is wanted or any entry of the map, however long it lasts.
    Patient,
}

/// In milliseconds. A man who looks for an entry unseen for so long and finds none does not come; one whom the story
/// needs takes any point of the map that no player sees, however long that lasts.
const LOOKS_FOR_AN_ENTRY: u32 = 60_000;

impl Bodies {
    pub fn begin(mission: &Drawn, posts: &Posts) -> Bodies {
        let men = mission.cast.men().into_iter().zip(begins(mission, posts));
        let members = men.map(|(man, begins)| Member {
            is_from_the_start: !matches!(begins, Begins::Out(Out::Awaited | Out::NoPlace)),
            is_needed: man.character.is_some_and(|own| own.needed.is_some()),
            returns: false,
            trapped: trapped(mission, &mission.cast.groups[man.group].side),
            goes_to: None,
            is_dismissed: false,
            is_patient: false,
            body_by: None,
            state: match begins {
                Begins::At(point) => State::First { at: point.clone() },
                Begins::Behind { man, stop, gap } => State::Behind {
                    man,
                    stop: stop.clone(),
                    gap,
                },
                Begins::Out(why) => State::Out(why),
            },
        });
        Bodies(members.collect())
    }

    /// The men as a restart puts them back: the bodies are all gone by then, and whoever had one, or was to stand
    /// there when the match began, comes back where he came in. No tick of the match stays in it.
    pub fn as_kept(&self) -> Bodies {
        Bodies(self.0.iter().map(Member::as_kept).collect())
    }

    /// Who has no body and does not wait for one, and why.
    pub fn out(&self) -> impl Iterator<Item = (usize, Out)> {
        let members = self.0.iter().enumerate();
        members.filter_map(|(man, member)| match member.state {
            State::Out(why) => Some((man, why)),
            _ => None,
        })
    }

    /// Whose post is inside, and who has not been called out: they live without a body.
    pub fn asleep(&self) -> impl Iterator<Item = usize> {
        self.out().filter(|(_, why)| *why == Out::Inside).map(|(man, _)| man)
    }

    /// A man who sleeps inside comes out from this time on, at one of these points or as near as he may. Gives whether he slept.
    pub fn call_out(&mut self, man: usize, at: Vec<Name>, time: StoryTime) -> bool {
        let member = &mut self.0[man];
        let slept = member.state == State::Out(Out::Inside);
        if slept {
            member.state = State::looks(at, time);
        }
        slept
    }

    pub fn presence(&self, man: usize) -> Presence {
        self.0[man].presence()
    }

    /// The story wants him from this time on: he comes in at one of these points or as near as he may, and goes to the one
    /// that it names. Gives whether he comes for it: whoever has a body or waits for one goes on as he does, and nobody
    /// gets a second one.
    pub fn bring(&mut self, man: usize, at: Vec<Name>, goes_to: Option<Name>, time: StoryTime) -> bool {
        let member = &mut self.0[man];
        let is_out = matches!(member.state, State::Out(_));
        if is_out {
            member.is_needed = true;
            member.goes_to = goes_to;
            member.body_by = Some(time.saturating_add(BRING_WAITS_MS));
            member.state = State::looks(at, time);
        }
        is_out
    }

    /// The story sends him in this wave, which comes at the time `due`; None: when [`Bodies::let_come`] says. Gives whether
    /// he comes with it: as with [`Bodies::bring`], nobody gets a second body.
    pub fn send(&mut self, man: usize, wave: &Wave, due: Option<StoryTime>) -> bool {
        let member = &mut self.0[man];
        let is_out = matches!(member.state, State::Out(_));
        if is_out {
            member.is_needed = true;
            member.is_patient = wave.patient;
            member.body_by = due.map(|due| due.saturating_add(wave.body_wait));
            member.state = State::Sent {
                due,
                wave: wave.clone(),
            };
        }
        is_out
    }

    /// His wave, which the director has held, comes at this time.
    pub fn let_come(&mut self, man: usize, time: StoryTime) {
        let member = &mut self.0[man];
        if let State::Sent { due: due @ None, wave } = &mut member.state {
            *due = Some(time);
            member.body_by = Some(time.saturating_add(wave.body_wait));
        }
    }

    /// Whoever has not set out, or is on his way and no game has been told to let him in, never comes.
    pub fn give_up(&mut self, man: usize) {
        let member = &mut self.0[man];
        if matches!(member.state, State::Out(_) | State::Sent { .. } | State::Looks { .. }) && !member.returns {
            member.state = State::NeverCame;
        }
    }

    /// The story sends him to this point, wherever he came in. None: he lives the life of his group.
    pub fn sends_to(&mut self, man: usize, point: Option<Name>) {
        self.0[man].goes_to = point;
    }

    /// Whether he has been sent and waits to be let come.
    pub fn is_held(&self, man: usize) -> bool {
        matches!(self.0[man].state, State::Sent { due: None, .. })
    }

    /// Whoever is still to come with a wave or by the story's word never comes. One whom the games have been told to let
    /// in comes all the same.
    pub fn call_off(&mut self, man: usize) {
        let member = &mut self.0[man];
        let is_to_come = matches!(member.state, State::Sent { .. } | State::Looks { .. });
        if is_to_come && !member.returns {
            member.state = State::NeverCame;
        }
    }

    /// Whoever was sent for this time or an earlier one looks for an entry from now on.
    pub fn waves_come(&mut self, now: StoryTime) {
        for member in &mut self.0 {
            if let State::Sent { due: Some(due), wave } = &member.state
                && *due <= now
            {
                let until = due.saturating_add(wave.entry_wait);
                let search = if wave.patient { Search::Patient } else { Search::AsNamed { until, wait: wave.entry_wait } };
                member.state = State::Looks { at: wave.from.clone(), search };
            }
        }
    }

    /// The match has no body for him at this time: his search for an entry begins when it has one. A man of a wave, or one
    /// whom the story brings, who has waited long enough for his does not come, unless a place is `promised` to him, which is
    /// only being emptied.
    pub fn has_nobody_for(&mut self, man: usize, now: StoryTime, promised: bool) {
        let member = &mut self.0[man];
        if let State::Looks { search, .. } = &mut member.state {
            if !promised && member.body_by.is_some_and(|body_by| now > body_by) {
                log::info!("The mission's man {man} finds no body in time: the story goes on without him");
                member.state = State::NeverCame;
            } else {
                *search = search.begun_at(now);
            }
        }
    }

    /// Takes what a world shows. Gives the men whose lives are over by it: whoever was let in and is not in the match, who
    /// comes again, and whoever has died. A man of whom the news says nothing stays as he was.
    pub fn hear(&mut self, news: &News) -> Vec<usize> {
        let members = self.0.iter_mut().zip(&news.men).enumerate();
        let over = members.filter_map(|(man, (member, &stands))| {
            let had_body = member.has_body();
            member.hears(man, stands, news);
            (had_body && !member.has_body()).then_some(man)
        });
        over.collect()
    }

    /// He goes out of the story and comes no more. Who has no body yet waits for none; who has one keeps it until he can
    /// go unseen ([`Bodies::leaving`]).
    pub fn dismiss(&mut self, man: usize) {
        let member = &mut self.0[man];
        member.is_dismissed = true;
        if !member.has_body() && member.state != State::Dead {
            member.state = State::Gone;
        }
    }

    /// Who is out of the story and still in the match.
    pub fn leaving(&self) -> impl Iterator<Item = usize> {
        let members = self.0.iter().enumerate();
        let is_leaving = |member: &Member| member.is_dismissed && matches!(member.state, State::In { .. });
        members.filter_map(move |(man, member)| is_leaving(member).then_some(man))
    }

    /// The match has taken his body from him, who was [`Bodies::leaving`].
    pub fn has_left(&mut self, man: usize) {
        self.0[man].state = State::Gone;
    }

    /// The match has taken his body from him while he lives, who stood by this point.
    pub fn gives_up(&mut self, man: usize, at: Name) {
        let member = &mut self.0[man];
        member.is_from_the_start = true;
        member.returns = true;
        member.body_by = None;
        member.state = State::Away { at };
    }

    /// Whether he has given up his body and nobody has called for it since.
    pub fn is_away(&self, man: usize) -> bool {
        matches!(self.0[man].state, State::Away { .. })
    }

    /// Whether the games have him in the match.
    pub fn is_in(&self, man: usize) -> bool {
        matches!(self.0[man].state, State::In { .. })
    }

    /// Who has given up his body and has no new one yet, with the point by which he was.
    pub fn away(&self) -> impl Iterator<Item = (usize, &Name)> {
        let members = self.0.iter().enumerate();
        members.filter_map(|(man, member)| match &member.state {
            State::Away { at } => Some((man, at)),
            State::Looks { at, search: Search::Back } => at.first().map(|at| (man, at)),
            _ => None,
        })
    }

    /// Whether he is `wanted` back at this time: who is away looks for an entry, and who looks for one and is wanted no more
    /// stays away.
    pub fn wakes(&mut self, man: usize, is_wanted: bool, time: StoryTime) {
        let member = &mut self.0[man];
        match &member.state {
            State::Away { at } if is_wanted => {
                log::info!("The mission's man {man} is wanted back at {time}: he waits for an entry");
                member.state = State::Looks { at: vec![at.clone()], search: Search::Back };
            }
            State::Looks { at, search: Search::Back } if !is_wanted => {
                if let Some(at) = at.first() {
                    member.state = State::Away { at: at.clone() };
                }
            }
            _ => {}
        }
    }

    /// Where he came into the match, or its games were told to let him in. None: he has no body.
    pub fn entry_of(&self, man: usize) -> Option<&Name> {
        match &self.0[man].state {
            State::Told { at, .. } | State::In { at, .. } => Some(at),
            State::Out(_)
            | State::First { .. }
            | State::Behind { .. }
            | State::Sent { .. }
            | State::Looks { .. }
            | State::Returns { .. }
            | State::Dead
            | State::NeverCame
            | State::Gone
            | State::Away { .. } => None,
        }
    }

    /// Whether the match has him, or its games were told to let him in.
    pub fn has_body(&self, man: usize) -> bool {
        self.0[man].has_body()
    }

    /// Who stands somewhere when the match begins: they come in at once, for no player is about yet.
    pub fn first(&mut self, has_place: &dyn Fn(usize) -> bool, enters: u32) -> Vec<Entry> {
        self.let_in(enters, |bodies, man| match &bodies.0[man].state {
            State::First { at } => Some(at.clone()),
            State::Returns { at } => Some(at.clone()).filter(|_| has_place(man)),
            _ => None,
        })
    }

    /// Who comes in now, to stand there at the time `enters`: only where no player could see it. `has_place`: whether the match has a
    /// body for this man.
    pub fn round(&mut self, field: &Field, has_place: &dyn Fn(usize) -> bool, enters: u32) -> Vec<Entry> {
        self.let_in(enters, |bodies, man| bodies.comes_in(man, field).filter(|_| has_place(man)))
    }

    /// Those who are wanted in the match now, whoever comes back to it first.
    pub fn wanted(&self) -> impl Iterator<Item = usize> {
        let in_state = |is: fn(&State) -> bool| {
            let members = self.0.iter().enumerate();
            members.filter(move |(_, member)| is(&member.state)).map(|(man, _)| man)
        };
        self.returning().chain(in_state(|state| matches!(state, State::Behind { .. } | State::Looks { .. })))
    }

    /// Those who had a body at the checkpoint that the match was put back to and have none yet.
    pub fn returning(&self) -> impl Iterator<Item = usize> {
        let members = self.0.iter().enumerate();
        members.filter(|(_, member)| matches!(member.state, State::Returns { .. })).map(|(man, _)| man)
    }

    /// A man who is to come back does so at this point.
    pub fn returns_at(&mut self, man: usize, point: &Name) {
        if let State::Returns { at } = &mut self.0[man].state {
            at.clone_from(point);
        }
    }

    /// One after the other: nobody comes in where a man of the same round does.
    fn let_in(&mut self, enters: u32, place: impl Fn(&Bodies, usize) -> Option<Name>) -> Vec<Entry> {
        let mut entries = Vec::new();
        for man in 0..self.0.len() {
            if let Some(at) = place(self, man) {
                self.0[man].state = State::Told {
                    at: at.clone(),
                    time: enters,
                };
                entries.push(Entry { man, at });
            }
        }
        entries
    }

    /// The games were told that he enters at this time.
    pub fn enters(&mut self, man: usize, at: u32) {
        if let State::Told { time, .. } = &mut self.0[man].state {
            *time = at;
        }
    }

    /// The point to which the story brought him. None: it named none.
    pub fn goes_to(&self, man: usize) -> Option<&Name> {
        self.0[man].goes_to.as_ref()
    }

    /// The match has no life for him.
    pub fn refuse(&mut self, man: usize) {
        self.0[man].state = State::NeverCame;
    }

    /// Whether somebody waits to come in.
    pub fn is_anybody_waiting(&self) -> bool {
        let is_waiting = |state: &State| matches!(state, State::Behind { .. } | State::Looks { .. } | State::Returns { .. });
        self.0.iter().any(|member| is_waiting(&member.state))
    }

    /// Whether the games were told to let somebody in and no world has shown him yet.
    pub fn is_anybody_told(&self) -> bool {
        let is_told = |state: &State| matches!(state, State::Told { .. });
        self.0.iter().any(|member| is_told(&member.state))
    }

    /// Nobody can be let in any more while players are about: whoever waits to come in never comes.
    pub fn shut(&mut self) {
        for member in &mut self.0 {
            let waits = matches!(
                member.state,
                State::Behind { .. } | State::Sent { .. } | State::Looks { .. } | State::Returns { .. }
            );
            if waits {
                member.state = State::NeverCame;
            }
        }
    }

    fn comes_in(&self, man: usize, field: &Field) -> Option<Name> {
        let (wanted_at, ways) = match &self.0[man].state {
            State::Behind { man, stop, gap } if self.has_gone_on(*man, *gap, field) => {
                (slice::from_ref(stop), Ways::Entries)
            }
            State::Looks { at, search } => (at.as_slice(), search.ways()),
            _ => return None,
        };
        let is_shut = |point: &Name| self.0[man].trapped.contains(point) || self.is_taken(point, field);
        let entry = field.entry_for(wanted_at, ways, &is_shut);
        entry.cloned()
    }

    fn has_gone_on(&self, man: usize, gap: f64, field: &Field) -> bool {
        match &self.0[man].state {
            State::Out(_)
            | State::First { .. }
            | State::Behind { .. }
            | State::Sent { .. }
            | State::Looks { .. }
            | State::Returns { .. } => false,
            State::Told { at, .. } | State::In { at, .. } => {
                away(field, man, at).is_some_and(|gone| gone >= gap)
            }
            State::Dead | State::NeverCame | State::Gone | State::Away { .. } => true,
        }
    }

    /// Whether somebody stands at the point. One whom no game has shown yet is where he came in.
    fn is_taken(&self, point: &Name, field: &Field) -> bool {
        let mut members = self.0.iter().enumerate();
        members.any(|(man, member)| match &member.state {
            State::Told { at, .. } | State::In { at, .. } => {
                away(field, man, point).map_or(at == point, |away| away < APART)
            }
            _ => false,
        })
    }
}

impl Member {
    fn presence(&self) -> Presence {
        match self.state {
            State::Dead => Presence::Dead,
            State::Gone => Presence::Dismissed,
            _ if self.is_dismissed => Presence::Dismissed,
            State::NeverCame => Presence::NeverCame,
            State::In { .. } | State::Returns { .. } | State::Away { .. } => Presence::Alive,
            _ if self.is_from_the_start => Presence::Alive,
            State::Out(_) => Presence::Awaited,
            State::First { .. }
            | State::Behind { .. }
            | State::Sent { .. }
            | State::Looks { .. }
            | State::Told { .. } => Presence::Coming,
        }
    }

    /// [`Bodies::as_kept`]. Every field is named: a new one has to be decided here.
    fn as_kept(&self) -> Member {
        let Member { state, is_from_the_start, is_needed, returns, trapped, goes_to, is_dismissed, is_patient, body_by } = self;
        let state = match state {
            State::First { at } | State::Told { at, .. } | State::In { at, .. } if !is_dismissed => State::Returns { at: at.clone() },
            State::Told { .. } | State::In { .. } => State::Gone,
            State::Out(_)
            | State::First { .. }
            | State::Returns { .. }
            | State::Behind { .. }
            | State::Sent { .. }
            | State::Looks { .. }
            | State::Dead
            | State::NeverCame
            | State::Gone
            | State::Away { .. } => state.clone(),
        };
        Member {
            state,
            is_from_the_start: *is_from_the_start,
            is_needed: *is_needed,
            returns: *returns,
            trapped: trapped.clone(),
            goes_to: goes_to.clone(),
            is_dismissed: *is_dismissed,
            is_patient: *is_patient,
            body_by: *body_by,
        }
    }

    fn has_body(&self) -> bool {
        matches!(self.state, State::Told { .. } | State::In { .. })
    }

    fn hears(&mut self, man: usize, stands: Stands, news: &News) {
        let is_settled = |time| news.settled.is_some_and(|settled| time <= settled);
        match &self.state {
            // A world from before his entry still shows the last man of his place.
            State::Told { at, time } if stands != Stands::Nowhere && news.time >= *time => {
                self.state = State::In {
                    at: at.clone(),
                    since: *time,
                };
            }
            State::Told { at, time } if is_settled(*time) => {
                log::warn!("The mission's man {man} was to enter at {time} ms and did not: he comes again");
                self.state = match () {
                    () if self.is_dismissed => State::Gone,
                    () if self.returns => State::Looks { at: vec![at.clone()], search: Search::Back },
                    () if self.is_patient => State::Looks { at: vec![at.clone()], search: Search::Patient },
                    () => State::looks(vec![at.clone()], news.story),
                };
            }
            State::Looks {
                at,
                search: Search::AsNamed { until, .. },
            } if news.story > *until => {
                log::info!("The mission's man {man} finds none of his wave's entries unseen: he comes by any");
                self.state = State::looks(at.clone(), news.story);
            }
            State::Looks {
                at,
                search: Search::Entries { until },
            } if news.story > *until => {
                self.state = if self.is_needed {
                    log::error!("The mission's man {man} finds no entry unseen: he comes at any point that is");
                    State::Looks {
                        at: at.clone(),
                        search: Search::AnyPoint,
                    }
                } else {
                    log::error!("The mission's man {man} found no entry unseen: he does not come");
                    State::NeverCame
                };
            }
            _ => {}
        }
        if matches!(self.state, State::In { since, .. } if news.time > since && stands == Stands::Dead) {
            self.state = State::Dead;
        }
    }
}

impl State {
    /// From this time on he looks for an entry near these points.
    fn looks(at: Vec<Name>, from: StoryTime) -> State {
        let until = from.saturating_add(LOOKS_FOR_AN_ENTRY);
        let search = Search::Entries { until };
        State::Looks { at, search }
    }
}

impl Search {
    /// The same search, had it begun at this time.
    fn begun_at(self, now: StoryTime) -> Search {
        match self {
            Search::AsNamed { wait, .. } => Search::AsNamed { until: now.saturating_add(wait), wait },
            Search::Entries { .. } => Search::Entries { until: now.saturating_add(LOOKS_FOR_AN_ENTRY) },
            Search::AnyPoint => Search::AnyPoint,
            Search::Back => Search::Back,
            Search::Patient => Search::Patient,
        }
    }

    fn ways(self) -> Ways {
        match self {
            Search::AsNamed { .. } => Ways::AsNamed,
            Search::Entries { .. } | Search::Back | Search::Patient => Ways::Entries,
            Search::AnyPoint => Ways::AnyPoint,
        }
    }
}

/// The points of the map at which a man of this side would come in on a trap.
fn trapped(mission: &Drawn, side: &Name) -> BTreeSet<Name> {
    let points = mission.map.points.iter();
    let points = points.filter(|(_, point)| mission.has_trap_for(side, point.position));
    points.map(|(name, _)| name.clone()).collect()
}

/// How far from this point the man stands, in metres. None: no game has shown him yet.
fn away(field: &Field, man: usize, point: &Name) -> Option<f64> {
    field.men[man].map(|stands| stands.distance(field.map.points[point].position))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use mission::cast::{People, Routine};
    use mission::things::Trap;
    use mission::words::Formation;
    use mission::map::{Entry as MayEnter, Position};
    use mission::kept_mission;

    use super::super::cast::posts_at_start;
    use mission_run::meadow::drawn;
    use super::*;

    const NOBODY: [(usize, String); 0] = [];
    const NO_MAN: [usize; 0] = [];
    /// In milliseconds.
    const SETTLES_AFTER: u32 = 950;

    fn name(word: &str) -> Name {
        Name::new(word).expect("a name")
    }

    fn at(man: usize, point: &str) -> (usize, String) {
        (man, point.to_owned())
    }

    fn told(entries: Vec<Entry>) -> Vec<(usize, String)> {
        let entries = entries.into_iter();
        entries
            .map(|entry| (entry.man, entry.at.to_string()))
            .collect()
    }

    /// The kept mission in play, whose one entry is the log, now 35 m from the bridge. Its people are the baker (0), whom
    /// the story brings, three villagers of a patrol in single file that begins at the bridge and whose gap is 3 to 6 m
    /// (1 to 3), and the weaver (4), who stands on the bridge and whom the games show far from it.
    struct Play {
        mission: Arc<Drawn>,
        bodies: Bodies,
        /// Of the newest world.
        now: u32,
        men: Vec<Stands>,
        /// The points that a player sees.
        seen: Vec<&'static str>,
    }

    impl Play {
        fn begin() -> Play {
            Play::with_entries(&["log"])
        }

        fn with_entries(entries: &[&str]) -> Play {
            Play::with_traps(entries, None)
        }

        /// The room stands far from everything.
        fn with_traps(entries: &[&str], trap: Option<Trap>) -> Play {
            let mut mission = kept_mission();
            mission.traps = trap.map(|trap| (name("snare"), trap)).into_iter().collect();
            for (name, point) in &mut mission.map.points {
                let is_entry = entries.contains(&name.as_str());
                point.entry = is_entry.then_some(MayEnter { min_distance: None });
                match name.as_str() {
                    "log" => point.position.x = 40.0,
                    "room" => point.position.x = 100.0,
                    _ => {}
                }
            }
            let villagers = mission.cast.groups.get_mut(&name("villagers")).expect("villagers");
            let Some(Routine::Patrol(patrol)) = &mut villagers.life else {
                panic!("the villagers walk a patrol");
            };
            patrol.formation = Some(Formation::Single);
            for people in &mut villagers.people {
                if let People::Unnamed { count, .. } = people {
                    *count = 3;
                }
            }
            let mission = drawn(mission);
            let mut bodies = Bodies::begin(&mission, &posts_at_start(&mission));
            let first = told(bodies.first(&|_| true, 500));
            assert_eq!(first, [at(1, "bridge"), at(4, "bridge")]);
            let mut play = Play {
                now: 1_000,
                men: vec![Stands::Unread; mission.cast.men().len()],
                seen: Vec::new(),
                bodies,
                mission,
            };
            play.show(4, 400.0, "bridge");
            play
        }

        fn point(&self, point: &str) -> Position {
            self.mission.map.points[&name(point)].position
        }

        /// The games show the man so many metres from this point.
        fn show(&mut self, man: usize, metres: f64, point: &str) {
            let from = self.point(point);
            let x = from.x - metres;
            self.men[man] = Stands::At(Position { x, ..from });
        }

        /// A world comes `ms` after the last one. Gives whose lives are over by it.
        fn hear(&mut self, ms: u32) -> Vec<usize> {
            self.now += ms;
            self.bodies.hear(&News {
                time: self.now,
                story: StoryTime(self.now),
                settled: self.now.checked_sub(SETTLES_AFTER),
                men: self.men.clone(),
            })
        }

        /// The next world shows him dead.
        fn kill(&mut self, man: usize) {
            self.men[man] = Stands::Dead;
            assert_eq!(self.hear(1_000), [man]);
        }

        /// What told the games to let him in got lost.
        fn lose(&mut self, man: usize) {
            self.men[man] = Stands::Nowhere;
            assert_eq!(self.hear(SETTLES_AFTER + 1_000), [man]);
        }

        /// The men who come in this round, each with his point.
        fn round(&mut self) -> Vec<(usize, String)> {
            let seen: Vec<Position> = self.seen.iter().map(|point| self.point(point)).collect();
            let far_away = Position {
                x: 5000.0,
                y: 0.0,
                z: 0.0,
            };
            let men = self.men.iter().map(|stands| match stands {
                Stands::At(position) => Some(*position),
                Stands::Nowhere | Stands::Unread | Stands::Dead => None,
            });
            let field = Field {
                map: &self.mission.map,
                players: vec![far_away],
                sees: &|_, man| seen.contains(&man),
                men: men.collect(),
            };
            told(self.bodies.round(&field, &|_| true, self.now + 500))
        }
    }

    /// The kept mission's two villagers without a name walk as a pair; the weaver stands at the bridge too.
    #[test]
    fn a_pair_stands_at_the_stop_when_the_match_starts() {
        let mission = drawn(kept_mission());
        let mut bodies = Bodies::begin(&mission, &posts_at_start(&mission));
        assert_eq!(told(bodies.first(&|_| true, 500)), [at(1, "bridge"), at(2, "bridge"), at(3, "bridge")]);
        assert!(!bodies.is_anybody_waiting());
    }

    #[test]
    fn a_patrols_men_come_in_one_behind_the_other() {
        let mut play = Play::begin();
        assert_eq!(play.round(), NOBODY, "no game has shown the first");
        play.show(1, 4.4, "bridge");
        assert_eq!(play.round(), NOBODY);
        play.show(1, 4.5, "bridge");
        assert_eq!(play.round(), [at(2, "bridge")]);
        assert_eq!(play.round(), NOBODY);
        play.show(2, 4.5, "bridge");
        assert_eq!(play.round(), [at(3, "bridge")]);
        assert!(!play.bodies.is_anybody_waiting());
    }

    #[test]
    fn whoever_had_a_body_comes_back_to_it_first_and_the_dead_stay_dead() {
        let mut play = Play::begin();
        play.show(1, 4.5, "bridge");
        play.kill(4);
        let living: Vec<usize> = (0..play.men.len()).filter(|&man| play.bodies.has_body(man)).collect();
        let mut kept = play.bodies.as_kept();
        assert_eq!(kept.presence(4), Presence::Dead);
        assert_eq!(kept.wanted().take(living.len()).collect::<Vec<_>>(), living);
        assert!(living.iter().all(|&man| !kept.has_body(man) && kept.presence(man) == Presence::Alive));
        assert_eq!(told(kept.first(&|_| false, 9_000)), NOBODY, "no body for him yet");
        let back: Vec<usize> = kept.first(&|_| true, 9_000).into_iter().map(|entry| entry.man).collect();
        assert_eq!(back, living);
    }

    /// A player sees the bridge, where the story wants the baker. Of the two entries the log is nearer to it, and has a trap.
    #[test]
    fn nobody_comes_in_on_a_trap_that_does_not_spare_him() {
        for (spares, comes_in) in [("millers", "room"), ("locals", "log")] {
            let trap = Trap {
                at: vec![name("log")],
                spares: [name(spares)].into(),
                told: Default::default(),
            };
            let mut play = Play::with_traps(&["log", "room"], Some(trap));
            play.seen = vec!["bridge"];
            play.bodies.bring(0, vec![name("bridge")], None, StoryTime(play.now));
            assert_eq!(play.round(), [at(0, comes_in)], "it spares the {spares}");
        }
    }

    /// The second had to take the log, 35 m from the bridge where the patrol begins.
    #[test]
    fn a_man_who_came_in_elsewhere_has_to_go_on_from_there() {
        let mut play = Play::begin();
        play.show(1, 4.5, "bridge");
        play.seen = vec!["bridge"];
        assert_eq!(play.round(), [at(2, "log")]);
        play.show(2, 4.4, "log");
        assert_eq!(play.round(), NOBODY);
        play.show(2, 4.5, "log");
        assert_eq!(play.round(), [at(3, "log")]);
    }

    #[test]
    fn whoever_is_dead_or_never_comes_holds_nobody_back() {
        let mut play = Play::begin();
        play.kill(1);
        assert_eq!(play.round(), [at(2, "bridge")]);
        play.bodies.refuse(2);
        assert_eq!(play.round(), [at(3, "bridge")]);
    }

    #[test]
    fn a_man_who_did_not_get_into_the_match_comes_again_by_the_same_rule() {
        let mut play = Play::begin();
        play.lose(1);
        assert!(play.bodies.is_anybody_waiting());
        play.seen = vec!["bridge", "log"];
        assert_eq!(
            play.round(),
            NOBODY,
            "the next man of the patrol waits, too"
        );
        play.seen = vec!["bridge"];
        assert_eq!(play.round(), [at(1, "log")]);
        assert_eq!(play.round(), NOBODY);
    }

    #[test]
    fn whom_the_story_wants_comes_by_the_same_rule() {
        let mut play = Play::begin();
        assert!(play.bodies.bring(0, vec![name("log")], None, StoryTime(play.now)));
        assert!(play.bodies.is_anybody_waiting());
        play.seen = vec!["log"];
        assert_eq!(play.round(), NOBODY, "the bridge is no entry");
        play.seen = Vec::new();
        assert_eq!(play.round(), [at(0, "log")]);
        assert_eq!(play.round(), NOBODY);
    }

    /// The bridge is seen, so he comes in at the log. He gets lost there and comes in once more.
    #[test]
    fn where_a_man_comes_in_changes_nothing_of_where_the_story_wants_him() {
        let mut play = Play::begin();
        let bridge = || name("bridge");
        play.bodies.bring(0, vec![bridge()], Some(bridge()), StoryTime(play.now));
        play.seen = vec!["bridge"];
        assert_eq!(play.round(), [at(0, "log")]);
        assert_eq!(play.bodies.goes_to(0), Some(&bridge()));
        play.lose(0);
        assert_eq!(play.round(), [at(0, "log")]);
        assert_eq!(play.bodies.goes_to(0), Some(&bridge()));
        assert_eq!(play.bodies.goes_to(1), None, "the story has nothing to do with him");
    }

    #[test]
    fn whoever_the_story_brings_lives_once_the_match_has_him() {
        let mut play = Play::begin();
        let baker = |play: &Play| play.bodies.presence(0);
        assert_eq!(baker(&play), Presence::Awaited);
        play.bodies.bring(0, vec![name("log")], None, StoryTime(play.now));
        assert_eq!(baker(&play), Presence::Coming);
        assert_eq!(play.round(), [at(0, "log")]);
        assert_eq!(baker(&play), Presence::Coming, "he may still get lost");
        play.lose(0);
        assert_eq!(play.round(), [at(0, "log")]);
        play.men[0] = Stands::Unread;
        assert_eq!(play.hear(1_000), NO_MAN);
        assert_eq!(baker(&play), Presence::Alive);
        play.kill(0);
        assert_eq!(baker(&play), Presence::Dead);
    }

    /// The second man of the patrol waits for the first one to go on.
    #[test]
    fn whoever_belongs_to_the_mission_from_its_start_lives_without_a_body() {
        let mut play = Play::begin();
        let patrol = |play: &Play| [1, 2].map(|man| play.bodies.presence(man));
        assert_eq!(patrol(&play), [Presence::Alive; 2]);
        play.lose(1);
        assert_eq!(patrol(&play), [Presence::Alive; 2]);
        play.bodies.refuse(1);
        assert_eq!(patrol(&play), [Presence::NeverCame, Presence::Alive]);
    }

    /// The games were told that he comes in at 2,000 ms.
    #[test]
    fn a_man_is_lost_when_no_game_can_have_him_any_more_and_never_dead_before_he_came() {
        let mut play = Play::begin();
        play.bodies.bring(0, vec![name("log")], None, StoryTime(play.now));
        assert_eq!(play.round(), [at(0, "log")]);
        play.bodies.enters(0, 2_000);
        play.men[0] = Stands::Dead;
        assert_eq!(play.hear(1_000), NO_MAN);
        assert_eq!(play.bodies.presence(0), Presence::Alive, "his old body");

        let mut play = Play::begin();
        play.bodies.bring(0, vec![name("log")], None, StoryTime(play.now));
        play.round();
        play.bodies.enters(0, 2_000);
        play.men[0] = Stands::Nowhere;
        assert_eq!(play.hear(SETTLES_AFTER + 999), NO_MAN, "it may still come");
        assert!(play.bodies.is_anybody_told());
        assert_eq!(play.hear(1), [0]);
        assert!(!play.bodies.is_anybody_told());
    }

    /// A man of the patrol got lost, and the story has brought the baker, whom it needs. A player sees every entry, but not
    /// the room, which is none.
    #[test]
    fn whoever_finds_no_entry_for_a_minute_never_comes_unless_the_story_needs_him() {
        let mut play = Play::begin();
        play.lose(1);
        play.bodies.bring(0, vec![name("log")], None, StoryTime(play.now));
        play.seen = vec!["bridge", "log"];
        play.hear(60_000);
        assert_eq!(play.round(), NOBODY);
        assert_eq!(play.bodies.presence(1), Presence::Alive);
        play.hear(1);
        assert_eq!(play.bodies.presence(1), Presence::NeverCame);
        assert_eq!(play.bodies.presence(0), Presence::Coming);
        let came: Vec<usize> = play.round().into_iter().map(|(man, _)| man).collect();
        assert!(came.contains(&0), "{came:?}");
    }

    #[test]
    fn who_gave_up_his_body_lives_on_and_comes_back_only_when_he_is_wanted() {
        let mut play = Play::begin();
        play.round();
        play.show(1, 0.0, "bridge");
        play.hear(SETTLES_AFTER);
        play.bodies.gives_up(1, name("log"));
        play.men[1] = Stands::Nowhere;
        play.hear(SETTLES_AFTER);
        assert_eq!(play.bodies.presence(1), Presence::Alive);
        assert!(!play.bodies.wanted().any(|man| man == 1));
        assert!(play.round().iter().all(|&(man, _)| man != 1));
        play.bodies.wakes(1, true, StoryTime(play.now));
        assert!(play.bodies.wanted().any(|man| man == 1));
        play.bodies.wakes(1, false, StoryTime(play.now));
        assert!(play.bodies.is_away(1) && !play.bodies.wanted().any(|man| man == 1));
    }

    #[test]
    fn who_comes_back_finds_an_entry_however_long_it_takes() {
        let mut play = Play::begin();
        play.round();
        play.show(1, 0.0, "bridge");
        play.hear(SETTLES_AFTER);
        play.bodies.gives_up(1, name("log"));
        play.men[1] = Stands::Nowhere;
        play.bodies.wakes(1, true, StoryTime(play.now));
        play.bodies.call_off(1);
        play.seen = vec!["bridge", "log"];
        play.hear(3 * LOOKS_FOR_AN_ENTRY);
        assert!(play.round().iter().all(|&(man, _)| man != 1), "in sight");
        assert_eq!(play.bodies.presence(1), Presence::Alive);
        play.seen.clear();
        play.hear(SETTLES_AFTER);
        assert!(play.round().contains(&at(1, "log")));
    }

    /// The second man of the patrol waits for the first one, and the baker for the story.
    #[test]
    fn whoever_waits_never_comes_once_nobody_can_be_let_in_any_more() {
        let mut play = Play::begin();
        play.bodies.shut();
        let presence = [0, 1, 2].map(|man| play.bodies.presence(man));
        assert_eq!(presence, [Presence::Awaited, Presence::Alive, Presence::NeverCame]);
        play.bodies.bring(0, vec![name("log")], None, StoryTime(play.now));
        play.bodies.shut();
        assert_eq!(play.bodies.presence(0), Presence::NeverCame);
    }

    /// A wave comes from the bridge and then the log, 5 s after it is sent, and waits 20 s for these two. The room is an entry
    /// too.
    #[test]
    fn a_wave_comes_at_its_time_by_its_own_entries_and_later_by_any() {
        let mut play = Play::with_entries(&["log", "room"]);
        play.kill(1);
        assert_eq!(play.round(), [at(2, "bridge")]);
        play.show(2, 0.0, "bridge");
        let wave = Wave {
            from: vec![name("bridge"), name("log")],
            entry_wait: 20_000,
            body_wait: 30_000,
            patient: false,
        };
        let due = play.now + 5_000;
        assert!(play.bodies.send(0, &wave, Some(StoryTime(due))));
        assert_eq!(play.bodies.presence(0), Presence::Coming);
        assert!(!play.bodies.send(0, &wave, Some(StoryTime(due))), "he comes once");
        play.bodies.waves_come(StoryTime(due - 1));
        assert_eq!(play.round(), NOBODY);
        play.bodies.waves_come(StoryTime(due));
        play.seen = vec!["log"];
        play.hear(25_000);
        assert_eq!(play.round(), NOBODY, "the bridge is taken and the log seen");
        play.hear(1);
        assert_eq!(play.round(), [at(0, "room")]);
    }

    /// A wave that the director holds is coming, waits for no entry and loses nobody, however long that lasts.
    #[test]
    fn a_wave_that_the_director_holds_waits_until_it_is_let_come() {
        let mut play = Play::with_entries(&["log", "room"]);
        let wave = Wave { from: vec![name("log")], entry_wait: 20_000, body_wait: 30_000, patient: false };
        assert!(play.bodies.send(0, &wave, None));
        for _ in 0..100 {
            play.bodies.waves_come(StoryTime(play.now));
            play.bodies.has_nobody_for(0, StoryTime(play.now), false);
            play.hear(1_000);
        }
        assert_eq!(play.round(), NOBODY);
        assert_eq!(play.bodies.presence(0), Presence::Coming);
        play.bodies.let_come(0, StoryTime(play.now));
        play.bodies.waves_come(StoryTime(play.now));
        assert_eq!(play.round(), [at(0, "log")]);
    }

    /// While the match has no body for him, and his wave still waits for one, the time goes on without him. Once it has one
    /// he looks for an entry as if his wave had just come.
    #[test]
    fn a_man_who_waited_long_for_a_body_still_comes_by_the_entries_of_his_wave() {
        let mut play = Play::with_entries(&["log", "room"]);
        play.bodies.send(0, &Wave { from: vec![name("log")], entry_wait: 20_000, body_wait: 300_000, patient: false }, Some(StoryTime(play.now)));
        play.bodies.waves_come(StoryTime(play.now));
        play.seen = vec!["log"];
        for _ in 0..200 {
            play.bodies.has_nobody_for(0, StoryTime(play.now), false);
            play.hear(1_000);
        }
        assert_eq!(play.round(), NOBODY, "the log is seen, and no other entry is his yet");
        play.seen = Vec::new();
        assert_eq!(play.round(), [at(0, "log")]);
    }

    #[test]
    fn a_man_who_is_sent_out_before_he_came_waits_for_nothing() {
        let mut play = Play::with_entries(&["log"]);
        play.bodies.bring(0, vec![name("log")], None, StoryTime(play.now));
        play.bodies.dismiss(0);
        assert_eq!(play.bodies.presence(0), Presence::Dismissed);
        assert_eq!(play.round(), NOBODY);
        assert!(!play.bodies.bring(0, vec![name("log")], None, StoryTime(play.now)), "the story is done with him");
    }

    #[test]
    fn a_man_who_is_sent_out_keeps_his_body_until_it_has_left_and_comes_no_more() {
        let mut play = Play::with_entries(&["log"]);
        play.bodies.bring(0, vec![name("log")], None, StoryTime(play.now));
        assert_eq!(play.round(), [at(0, "log")]);
        play.show(0, 0.0, "log");
        play.hear(5_000);
        assert_eq!(play.bodies.presence(0), Presence::Alive);

        play.bodies.dismiss(0);
        assert_eq!(play.bodies.presence(0), Presence::Dismissed);
        assert!(play.bodies.has_body(0));
        assert_eq!(play.bodies.leaving().collect::<Vec<_>>(), [0]);
        play.bodies.has_left(0);
        assert!(!play.bodies.has_body(0));
        assert_eq!(play.bodies.leaving().count(), 0);
        assert_eq!(play.bodies.presence(0), Presence::Dismissed);
    }

    #[test]
    fn a_wave_comes_without_the_man_for_whom_the_match_finds_no_body_in_time() {
        let mut play = Play::with_entries(&["log"]);
        let due = StoryTime(play.now);
        play.bodies.send(0, &Wave { from: vec![name("log")], entry_wait: 20_000, body_wait: 30_000, patient: false }, Some(due));
        play.bodies.waves_come(due);
        play.bodies.has_nobody_for(0, due.saturating_add(30_000), false);
        assert_eq!(play.bodies.presence(0), Presence::Coming);
        play.bodies.has_nobody_for(0, due.saturating_add(30_001), true);
        assert_eq!(play.bodies.presence(0), Presence::Coming, "a place is being emptied for him");
        play.bodies.has_nobody_for(0, due.saturating_add(30_001), false);
        assert_eq!(play.bodies.presence(0), Presence::NeverCame);
        assert_eq!(play.round(), NOBODY);
    }

    /// Room in time, room late and no room at all, at ticks of 25 and of 20 ms.
    #[test]
    fn a_man_whom_the_story_brings_waits_for_a_body_so_long_and_no_longer() {
        for step in [25, 20] {
            let waits = |room_after: u32| {
                let mut play = Play::with_entries(&["log"]);
                let began = play.now;
                play.bodies.bring(0, vec![name("log")], None, StoryTime(began));
                while play.now - began < room_after {
                    play.bodies.has_nobody_for(0, StoryTime(play.now), false);
                    play.now += step;
                }
                (play.bodies.presence(0), play.round())
            };
            assert_eq!(waits(0), (Presence::Coming, vec![Entry { man: 0, at: name("log") }]));
            assert_eq!(waits(BRING_WAITS_MS), (Presence::Coming, vec![Entry { man: 0, at: name("log") }]));
            assert_eq!(waits(BRING_WAITS_MS + 100), (Presence::NeverCame, Vec::new()));
        }
    }

    #[test]
    fn a_world_from_before_his_entry_does_not_show_a_man() {
        let mut play = Play::with_entries(&["log"]);
        play.bodies.bring(0, vec![name("log")], None, StoryTime(play.now));
        assert_eq!(play.round(), [at(0, "log")]);
        play.bodies.enters(0, play.now + 5_000);
        let late = News { time: play.now + 1_000, story: StoryTime(play.now + 1_000), settled: None, men: vec![Stands::Dead; play.bodies.0.len()] };
        play.bodies.hear(&late);
        assert_eq!(play.bodies.presence(0), Presence::Coming);
    }

    #[test]
    fn a_wave_that_is_called_off_never_comes() {
        let mut play = Play::begin();
        let from = vec![name("log")];
        let due = StoryTime(play.now + 5_000);
        play.bodies.send(0, &Wave { from, entry_wait: 20_000, body_wait: 30_000, patient: false }, Some(due));
        play.bodies.call_off(0);
        play.bodies.waves_come(due);
        assert_eq!(play.round(), NOBODY);
        assert_eq!(play.bodies.presence(0), Presence::NeverCame);
    }

    /// A patient wave takes none of the other ways in that a late one takes: it waits until a point of its own or an entry
    /// is unseen, at whatever pace the worlds come, and a restart does not change that.
    #[test]
    fn a_patient_man_waits_for_an_unseen_way_in_however_long_it_takes() {
        for step in [25, 20] {
            let mut play = Play::with_entries(&["log", "room"]);
            let wave = Wave { from: vec![name("log")], entry_wait: 0, body_wait: u32::MAX, patient: true };
            assert!(play.bodies.send(0, &wave, Some(StoryTime(play.now))));
            play.bodies.waves_come(StoryTime(play.now));
            play.seen = vec!["log", "room"];
            let began = play.now;
            while play.now - began < 3 * LOOKS_FOR_AN_ENTRY {
                play.hear(step);
                assert_eq!(play.round(), NOBODY);
            }
            assert_eq!(play.bodies.presence(0), Presence::Coming);
            play.bodies = play.bodies.as_kept();
            play.seen = vec!["log"];
            play.hear(step);
            assert_eq!(play.round(), [at(0, "room")]);
        }
    }

    #[test]
    fn a_man_who_is_given_up_does_not_come_and_one_who_is_in_stays() {
        let mut play = Play::with_entries(&["log"]);
        let wave = Wave { from: vec![name("log")], entry_wait: 0, body_wait: u32::MAX, patient: true };
        play.bodies.send(0, &wave, Some(StoryTime(play.now)));
        play.bodies.waves_come(StoryTime(play.now));
        play.seen = vec!["log"];
        assert_eq!(play.round(), NOBODY);
        play.bodies.give_up(0);
        play.seen = Vec::new();
        assert_eq!(play.round(), NOBODY);
        assert_eq!(play.bodies.presence(0), Presence::NeverCame);

        play.bodies.give_up(1);
        assert!(play.bodies.has_body(1), "he stands on the bridge");
    }

    #[test]
    fn the_men_of_a_wave_take_the_entry_that_is_named_first() {
        let mut play = Play::begin();
        let from = vec![name("log"), name("bridge")];
        let entry_wait = 20_000;
        play.bodies.send(0, &Wave { from, entry_wait, body_wait: 30_000, patient: false }, Some(StoryTime(play.now)));
        play.bodies.waves_come(StoryTime(play.now));
        assert_eq!(play.round(), [at(0, "log")]);
    }

    #[test]
    fn a_man_who_is_inside_lives_while_the_story_brings_him_out() {
        let mut mission = kept_mission();
        let man = mission.cast.groups[&name("villagers")].people[1].clone();
        let herd = mission.cast.groups.get_mut(&name("herd"));
        herd.expect("the herd of the barn").people = vec![man];
        let mission = drawn(mission);
        let mut bodies = Bodies::begin(&mission, &posts_at_start(&mission));
        let inside = bodies.asleep().next().expect("one of the herd has the post inside");
        assert!(bodies.bring(inside, vec![name("log")], None, StoryTime(0)));
        assert_eq!(bodies.presence(inside), Presence::Alive);
    }

    #[test]
    fn people_without_a_place_wait_for_the_story() {
        let mut mission = kept_mission();
        let villagers = mission.cast.groups.get_mut(&name("villagers"));
        villagers.expect("villagers").life = None;
        let mission = drawn(mission);
        let bodies = Bodies::begin(&mission, &posts_at_start(&mission));
        let presence = [0, 1, 2, 3].map(|man| bodies.presence(man));
        let (awaited, alive) = (Presence::Awaited, Presence::Alive);
        assert_eq!(presence, [awaited, awaited, awaited, alive]);
    }

    #[test]
    fn nobody_is_brought_who_has_a_body_waits_for_one_or_is_dead() {
        let mut play = Play::begin();
        play.bodies.refuse(0);
        play.kill(4);
        for man in 0..5 {
            let is_brought = play.bodies.bring(man, vec![name("log")], None, StoryTime(play.now));
            assert!(!is_brought, "man {man}");
        }
        assert_eq!(play.round(), NOBODY);
    }

    #[test]
    fn a_man_waits_for_as_long_as_a_player_could_see_him_come() {
        let mut play = Play::begin();
        play.kill(1);
        play.seen = vec!["bridge", "log"];
        for _ in 0..1000 {
            assert_eq!(play.round(), NOBODY);
        }
        assert!(play.bodies.is_anybody_waiting());
        play.seen = vec!["bridge"];
        assert_eq!(play.round(), [at(2, "log")]);
    }

    #[test]
    fn nobody_comes_in_where_somebody_stands() {
        let mut play = Play::begin();
        play.kill(1);
        play.show(4, 1.4, "bridge");
        assert_eq!(play.round(), [at(2, "log")]);
        play.kill(2);
        play.show(4, 1.5, "bridge");
        assert_eq!(play.round(), [at(3, "bridge")]);
    }
}
