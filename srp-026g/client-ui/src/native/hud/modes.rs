//! What the game's modes do to the HUD: the calls parsed into types, one
//! state for the match's mode with exactly what that mode has, and its
//! times. The parts read the state, and a step says which of them changed.
//! Only the parts draw, those of the modes alone in their own files here:
//! the match bar (`bar.rs`), the notices and the black (`notices.rs`).
#![forbid(unsafe_code)]

pub(super) mod bar;
pub(crate) mod forced;
pub(crate) mod freeze;
pub(crate) mod hunt;
mod message;
pub(crate) mod notice;
pub(super) mod notices;
pub(crate) mod research;
mod round;
pub(crate) mod solo;
pub(crate) mod timed;
pub(crate) mod values;

pub(crate) use message::{GameType, Message, Said};

use super::frame;
use forced::{Faction, Forced};
use freeze::FreezeTag;
use hunt::Hunt;
use notice::{Notice, Subject};
use research::Research;
use solo::{Field, Held, Ladder};
use std::time::Duration;
use timed::Timed;
use ui_model::{Fault, Reply};
use values::{Goal, Heads, Moment, Points, Standing};

/// The match's mode. What a mode is told at its first frame is `None` until
/// then.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Mode {
    ProtectiveDevice { slots: u32 },
    ChargingStations { slots: u32 },
    TeamDeathmatch { tickets: Option<Goal> },
    Research(Option<Research>),
    FreeForAll,
    FreezeTag(FreezeTag),
    ArtifactHunt(Option<Hunt>),
    CatchTheArtifact { field: Option<Field>, held: Held },
    ArmsRace(Ladder),
}

impl Mode {
    fn new(game_type: GameType) -> Self {
        match game_type {
            GameType::ProtectiveDevice => Self::ProtectiveDevice { slots: 0 },
            GameType::ChargingStations => Self::ChargingStations { slots: 0 },
            GameType::TeamDeathmatch => Self::TeamDeathmatch { tickets: None },
            GameType::Research => Self::Research(None),
            GameType::FreeForAll => Self::FreeForAll,
            GameType::FreezeTag => Self::FreezeTag(FreezeTag::new()),
            GameType::ArtifactHunt => Self::ArtifactHunt(None),
            GameType::CatchTheArtifact => Self::CatchTheArtifact {
                field: None,
                held: Held::default(),
            },
            GameType::ArmsRace => Self::ArmsRace(Ladder::default()),
        }
    }

    /// Everyone for himself: one ranking, no team's names, no team's chat.
    pub fn solo(&self) -> bool {
        matches!(
            self,
            Self::FreeForAll | Self::CatchTheArtifact { .. } | Self::ArmsRace(_)
        )
    }

    /// A row of its own under the bar. The countdown and the respawn line
    /// go under it.
    pub fn has_row(&self) -> bool {
        matches!(
            self,
            Self::Research(_) | Self::ArtifactHunt(_) | Self::CatchTheArtifact { .. }
        )
    }
}

/// What a team shows of itself in the bar.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Side {
    /// Its gauge and its number.
    Points(u32),
    Heads(Heads),
}

/// What the bar counts beside the match's time.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Bar {
    /// The slots of the protective device, filled from both ends.
    Slots { slots: u32, points: Points },
    /// Two gauges as full as the goal says, which a mode can tell late.
    Teams {
        goal: Option<Goal>,
        own: Side,
        enemy: Side,
    },
    /// Nothing: a mode without teams, or one whose points the game has not
    /// told yet.
    Time,
}

/// The lines of time the game writes itself.
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub(crate) struct Times {
    countdown: String,
    counting: bool,
    pub match_time: String,
    pub respawn: String,
}

impl Times {
    /// To the match's start, while it is counted down. Its text and whether
    /// it shows are told apart.
    pub fn countdown(&self) -> Option<&str> {
        self.counting.then_some(&self.countdown)
    }
}

/// What can happen to the modes' state.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Event {
    /// `root.reset`: the last match is over, and the next one's mode follows
    /// at once.
    Reset,
    Told(Message),
    /// The kits came, whose first is named by the own faction in Faction
    /// Wars.
    Own(Option<Faction>),
    /// The dictionary's texts came (`root.set_localization_data`).
    Texts,
    /// A frame of the movie. What has had its time ends.
    Frame,
}

/// A part of the HUD that a mode has a hand in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Part {
    /// Every part: another match, or another mode.
    All,
    Bar,
    Times,
    /// Under the bar: Research's units, the artefacts.
    Row,
    /// On both maps.
    Marks,
    TabList,
    /// Freeze Tag's line in the use prompt's place.
    Prompt,
    Black,
    /// The paragraph of the mode.
    Notice,
    /// The game's short message.
    Said,
    /// Freeze Tag's own.
    FreezeMessage,
}

impl Part {
    /// What `All` is. The game's short message is no mode's: it stays from
    /// one match to the next until its time is over.
    pub const EACH: [Self; 9] = [
        Self::Bar,
        Self::Times,
        Self::Row,
        Self::Marks,
        Self::TabList,
        Self::Prompt,
        Self::Black,
        Self::Notice,
        Self::FreezeMessage,
    ];
}

/// What a step asks of the HUD. A part whose times run draws itself each
/// frame while they do; a step names it only when the state changed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Effect {
    Draw(Part),
    /// Every part of the HUD hangs anew, by the size it has now. The movie
    /// did that at each word on the points and at none on the heads.
    LayOut,
    /// The mode that holds the interface from now on, for the HUD's frame.
    Force(Option<frame::Forced>),
    /// The game's sound 12: the viewed player froze.
    FreezeSound,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Modes {
    /// `None` until the first match, and between a reset and its mode.
    mode: Option<Mode>,
    bar_shown: bool,
    /// The game tells the points and the heads only when they differ from
    /// the last it told, in whatever match that was, and each match has a
    /// HUD of its own. So one that begins as the last one was left says
    /// nothing of them until they change: no points are made up for it. A
    /// late join's second reset leaves what was told.
    points: Option<Points>,
    standing: Standing,
    times: Times,
    /// It stands over a reset, until the next match's word on it.
    forced: Forced,
    /// By the kits, which can come before the match's word.
    own: Option<Faction>,
    notice: Notice,
    said: Option<Timed<Said>>,
}

impl Modes {
    pub fn new() -> Self {
        Self {
            mode: None,
            bar_shown: false,
            points: None,
            standing: Standing::default(),
            times: Times::default(),
            forced: Forced::Free,
            own: None,
            notice: Notice::NEW,
            said: None,
        }
    }

    /// The one way the state changes. A mode's call in a match of another
    /// mode is refused with `Fault::Target` and changes nothing: the game
    /// always tells the mode first.
    pub fn step(&mut self, event: Event, now: Duration) -> Reply<Vec<Effect>> {
        let now = Moment::at(now);
        match event {
            Event::Reset => {
                self.mode = None;
                self.bar_shown = false;
                self.times = Times::default();
                self.notice = self.notice.reset();
                Ok(draw(&[Part::All]))
            }
            Event::Told(message) => self.told(message, now),
            Event::Own(own) => {
                let before = self.own_faction();
                self.own = own;
                Ok(draw_if(
                    self.own_faction() != before,
                    &[Part::Times, Part::TabList],
                ))
            }
            Event::Texts => {
                self.notice = self.notice.texts();
                Ok(Vec::new())
            }
            Event::Frame => Ok(self.frame(now)),
        }
    }

    fn told(&mut self, message: Message, now: Moment) -> Reply<Vec<Effect>> {
        Ok(match message {
            Message::GameType(game_type) => {
                self.mode = Some(Mode::new(game_type));
                // The mode begins at none, and its score is told every frame.
                if game_type == GameType::FreezeTag {
                    self.points = Some(Points::default());
                }
                self.notice = self.notice.game_type(match game_type {
                    GameType::FreezeTag => Some(Subject::FreezeTag),
                    GameType::CatchTheArtifact => Some(Subject::CatchTheArtifact),
                    _ => None,
                });
                draw(&[Part::All])
            }
            Message::Slots(count) => {
                let (Some(Mode::ProtectiveDevice { slots })
                | Some(Mode::ChargingStations { slots })) = &mut self.mode
                else {
                    return Err(Fault::Target);
                };
                *slots = count;
                // All of them empty.
                self.points = Some(Points::default());
                vec![Effect::Draw(Part::Bar), Effect::LayOut]
            }
            Message::Tickets(goal) => {
                let Some(Mode::TeamDeathmatch { tickets }) = &mut self.mode else {
                    return Err(Fault::Target);
                };
                *tickets = Some(goal);
                draw(&[Part::Bar])
            }
            Message::ShowBar(shown) => {
                let changed = std::mem::replace(&mut self.bar_shown, shown) != shown;
                draw_if(changed, &[Part::Bar])
            }
            Message::Points(points) => {
                let mut effects = self.count(|modes| modes.points = Some(points));
                effects.push(Effect::LayOut);
                effects
            }
            // Heads that do not show are in the bar's width.
            Message::Standing(standing) => {
                let before = self.standing();
                self.standing = standing;
                draw_if(self.standing() != before, &[Part::Bar])
            }
            Message::ShowCountdown(shown) => {
                let changed = std::mem::replace(&mut self.times.counting, shown) != shown;
                let mut effects = draw_if(changed, &[Part::Times]);
                effects.extend(self.time_told(now));
                effects
            }
            Message::Countdown(text) => {
                self.times.countdown = text;
                draw(&[Part::Times])
            }
            Message::MatchTime(text) => {
                self.times.match_time = text;
                let mut effects = draw(&[Part::Times]);
                effects.extend(self.time_told(now));
                effects
            }
            Message::RespawnTime(text) => {
                self.times.respawn = text;
                draw(&[Part::Times])
            }
            Message::Said(said) => {
                let hold = said.hold;
                self.said = Some(Timed::show(self.said.as_ref(), said, hold, now));
                draw(&[Part::Said])
            }
            Message::Research(report) => {
                let Some(Mode::Research(research)) = &mut self.mode else {
                    return Err(Fault::Target);
                };
                let goal = research.as_ref().map(Research::goal);
                let next = Research::told(research.as_ref(), report, now);
                let mut effects = draw_if(goal != Some(next.goal()), &[Part::Bar]);
                *research = Some(next);
                effects.extend(draw(&[Part::Row, Part::Marks]));
                effects
            }
            Message::Hunt(report) => {
                let Some(Mode::ArtifactHunt(hunt)) = &mut self.mode else {
                    return Err(Fault::Target);
                };
                *hunt = Some(Hunt::told(report, now));
                draw(&[Part::Bar, Part::Row, Part::Marks, Part::Black])
            }
            Message::Artefacts(artefacts) => {
                let Some(Mode::CatchTheArtifact { field, .. }) = &mut self.mode else {
                    return Err(Fault::Target);
                };
                *field = Some(Field::told(artefacts, now));
                draw(&[Part::Row, Part::Marks])
            }
            Message::Held(told) => {
                let Some(Mode::CatchTheArtifact { held, .. }) = &mut self.mode else {
                    return Err(Fault::Target);
                };
                *held = told;
                draw(&[Part::TabList])
            }
            Message::Ladder(told) => {
                let Some(Mode::ArmsRace(ladder)) = &mut self.mode else {
                    return Err(Fault::Target);
                };
                *ladder = told;
                draw(&[Part::TabList])
            }
            Message::Kills(_) => match self.mode {
                Some(Mode::FreeForAll) => Vec::new(),
                _ => return Err(Fault::Target),
            },
            Message::FreezeScore(score) => {
                let before = self.bar();
                self.freeze()?.play_to(score.wins);
                self.points = Some(score.points);
                let changed = self.bar() != before;
                let mut effects = draw_if(changed, &[Part::Bar]);
                effects.extend(changed.then_some(Effect::LayOut));
                effects
            }
            Message::Freeze(report) => {
                let changed = self.freeze()?.report(report, now);
                [
                    (changed.froze, Effect::FreezeSound),
                    (changed.line, Effect::Draw(Part::Prompt)),
                    (changed.black, Effect::Draw(Part::Black)),
                    (changed.message, Effect::Draw(Part::FreezeMessage)),
                ]
                .into_iter()
                .filter_map(|(so, effect)| so.then_some(effect))
                .collect()
            }
            Message::Frozen(places) => {
                draw_if(self.freeze()?.freeze(places), &[Part::TabList, Part::Marks])
            }
            Message::Revealed(places) => draw_if(self.freeze()?.mark(places), &[Part::Marks]),
            Message::Reveals(reveals) => {
                draw_if(self.freeze()?.reveal(reveals, now), &[Part::FreezeMessage])
            }
            Message::Force(force) => {
                self.forced = Forced::by(force);
                self.notice = self.notice.force(force.map(|mode| match mode {
                    frame::Forced::Blackout => Subject::Blackout,
                    frame::Forced::FactionWars => Subject::FactionWars,
                }));
                // Faction Wars has no ally on the maps and the own faction
                // over the countdown; either mode has names only in the list.
                let mut effects = vec![Effect::Force(force)];
                effects.extend(draw(&[
                    Part::Marks,
                    Part::TabList,
                    Part::Times,
                    Part::Notice,
                ]));
                effects
            }
            Message::Factions(factions) => {
                self.forced = self.forced.between(factions)?;
                draw(&[Part::TabList])
            }
            Message::Notice(word) => {
                self.notice = self.notice.word(word);
                Vec::new()
            }
        })
    }

    fn frame(&mut self, now: Moment) -> Vec<Effect> {
        let notice = self.notice.at(now);
        let read = std::mem::replace(&mut self.notice, notice) != notice;
        let mut effects = draw_if(read, &[Part::Notice]);
        let over = self.said.take_if(|said| said.over(now)).is_some();
        effects.extend(draw_if(over, &[Part::Said]));
        if let Some(Mode::FreezeTag(freeze)) = &mut self.mode {
            effects.extend(draw_if(freeze.frame(now), &[Part::FreezeMessage]));
        }
        effects
    }

    fn freeze(&mut self) -> Reply<&mut FreezeTag> {
        match &mut self.mode {
            Some(Mode::FreezeTag(freeze)) => Ok(freeze),
            _ => Err(Fault::Target),
        }
    }

    /// A count that the mode does not show changes no picture.
    fn count(&mut self, change: impl FnOnce(&mut Self)) -> Vec<Effect> {
        let before = self.bar();
        change(self);
        draw_if(self.bar() != before, &[Part::Bar])
    }

    /// The mode's paragraph comes and goes with the match's time, and stands
    /// under it: each word on the time places it again.
    fn time_told(&mut self, now: Moment) -> Vec<Effect> {
        let before = self.notice.shown();
        self.notice = self.notice.time_told(self.times.counting, now);
        draw_if(before.or(self.notice.shown()).is_some(), &[Part::Notice])
    }

    pub fn mode(&self) -> Option<&Mode> {
        self.mode.as_ref()
    }

    /// Freeze Tag's own state, in a match of it.
    pub fn freeze_tag(&self) -> Option<&FreezeTag> {
        match self.mode.as_ref()? {
            Mode::FreezeTag(freeze) => Some(freeze),
            _ => None,
        }
    }

    /// What the bar shows, once it does.
    pub fn bar(&self) -> Option<Bar> {
        let mode = self.mode.as_ref().filter(|_| self.bar_shown)?;
        let teams = |goal, points: Points| Bar::Teams {
            goal,
            own: Side::Points(points.own),
            enemy: Side::Points(points.enemy),
        };
        let told = |bar: &dyn Fn(Points) -> Bar| self.points.map_or(Bar::Time, bar);
        Some(match mode {
            Mode::ProtectiveDevice { slots } | Mode::ChargingStations { slots } => Bar::Slots {
                slots: *slots,
                points: self.points.unwrap_or_default(),
            },
            // A team without tickets left shows who of it still plays.
            Mode::TeamDeathmatch { tickets } => told(&|points| {
                let side = |points, heads| match points {
                    0 => Side::Heads(heads),
                    points => Side::Points(points),
                };
                Bar::Teams {
                    goal: *tickets,
                    own: side(points.own, self.standing.own),
                    enemy: side(points.enemy, self.standing.enemy),
                }
            }),
            Mode::Research(research) => {
                told(&|points| teams(research.as_ref().map(Research::goal), points))
            }
            Mode::FreezeTag(freeze) => told(&|points| teams(freeze.wins(), points)),
            Mode::ArtifactHunt(None) => Bar::Time,
            Mode::ArtifactHunt(Some(hunt)) => match hunt.standing() {
                None => teams(Some(hunt.goal()), hunt.points()),
                Some(standing) => Bar::Teams {
                    goal: Some(hunt.goal()),
                    own: Side::Heads(standing.own),
                    enemy: Side::Heads(standing.enemy),
                },
            },
            Mode::FreeForAll | Mode::CatchTheArtifact { .. } | Mode::ArmsRace(_) => Bar::Time,
        })
    }

    /// Who still plays, where the mode tells it: also of a team that shows
    /// its points.
    pub fn standing(&self) -> Option<Standing> {
        match self.mode.as_ref()? {
            Mode::TeamDeathmatch { .. } => Some(self.standing),
            Mode::ArtifactHunt(Some(hunt)) => hunt.standing(),
            _ => None,
        }
    }

    pub fn times(&self) -> &Times {
        &self.times
    }

    pub fn forced(&self) -> Forced {
        self.forced
    }

    /// The own side in Faction Wars, once its kits came.
    pub fn own_faction(&self) -> Option<Faction> {
        match self.forced {
            Forced::FactionWars(_) => self.own,
            Forced::Free | Forced::Blackout => None,
        }
    }

    /// The mode's paragraph, while it shows.
    pub fn notice(&self) -> Option<Subject> {
        self.notice.shown()
    }

    pub fn said(&self) -> Option<&Timed<Said>> {
        self.said.as_ref()
    }

    /// How black the screen is under the HUD, 0 to 1.
    pub fn black(&self, now: Duration) -> f64 {
        match &self.mode {
            Some(Mode::ArtifactHunt(Some(hunt))) => hunt.black(Moment::at(now)),
            Some(Mode::FreezeTag(freeze)) => freeze.black(),
            _ => 0.,
        }
    }
}

fn draw(parts: &[Part]) -> Vec<Effect> {
    parts.iter().copied().map(Effect::Draw).collect()
}

fn draw_if(changed: bool, parts: &[Part]) -> Vec<Effect> {
    if changed { draw(parts) } else { Vec::new() }
}

#[cfg(test)]
pub(super) mod tests;
