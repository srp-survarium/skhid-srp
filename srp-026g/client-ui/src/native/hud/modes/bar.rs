//! The match bar at the top of the screen: what two teams have, the match's
//! time and the respawn line, and under it a mode's own row (`rows.rs`) and
//! the countdown to the start. It is drawn from the modes' state and keeps
//! only its handles.
#![forbid(unsafe_code)]

mod caption;
mod countdown;
mod rows;
mod slot_row;
mod teams;

use super::{Bar, Mode, Modes, Times};
use crate::native::hud::frame::{self, Align, Frame, Hang, Slot};
use crate::ui::{Area, Clip, Item, Point, Scene};
use caption::Caption;
use countdown::{Countdown, Place};
use rows::{Now, Rows};
use slot_row::SlotRow;
use teams::{Side, Teams};
use ui_model::Reply;

/// The bar's art is one clip with a frame for each of its pictures and two
/// that no mode shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ArtFrame {
    Unused = 0,
    Slots = 2,
    Teams = 4,
}

impl ArtFrame {
    /// With all its nodes as the art has them. From one picture straight to
    /// the other the respawn line's would stay as the last text stretched it.
    fn show(self, scene: &Scene<'_>, art: Clip) -> Reply<()> {
        scene.stop_at(art, Self::Unused as usize)?;
        scene.stop_at(art, self as usize)
    }
}

/// The two lines every mode has, on the picture that shows.
struct Lines {
    time: Caption,
    respawn: Caption,
}

impl Lines {
    fn new(scene: &Scene<'_>, art: Clip, time: &str) -> Reply<Self> {
        Ok(Self {
            time: Caption::boxed(scene, art, time)?,
            respawn: Caption::centred(scene, art, "respawn_time")?,
        })
    }

    fn tell(&mut self, scene: &Scene<'_>, times: &Times) -> Reply<()> {
        self.time.tell(scene, &times.match_time)?;
        self.respawn.tell(scene, &times.respawn)
    }

    fn blank(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.time.blank(scene)?;
        self.respawn.blank(scene)
    }
}

/// The protective device's.
struct SlotsPicture {
    row: SlotRow,
    lines: Lines,
}

impl SlotsPicture {
    fn new(scene: &Scene<'_>, art: Clip) -> Reply<Self> {
        ArtFrame::Slots.show(scene, art)?;
        Ok(Self {
            row: SlotRow::new(scene, art)?,
            lines: Lines::new(scene, art, "match_time_2")?,
        })
    }
}

/// Every other mode's, also of those without teams.
struct TeamsPicture {
    teams: Teams,
    lines: Lines,
    /// Where the art puts the time.
    time: f64,
    /// The room Artifact Hunt's next wave takes after it.
    wave: f64,
    /// Under the middle of what shows, in the art: a mode's row hangs from
    /// there.
    foot: (f64, f64),
}

impl TeamsPicture {
    fn new(scene: &Scene<'_>, art: Clip) -> Reply<Self> {
        ArtFrame::Teams.show(scene, art)?;
        let teams = Teams::new(scene, art)?;
        let lines = Lines::new(scene, art, "match_time_2_tdm")?;
        // The wave is counted in whole seconds, smaller than the time.
        const SIZE: f64 = 20.;
        const GAP: f64 = 3.;
        Ok(Self {
            teams,
            time: scene.position(lines.time.clip())?.x,
            wave: scene.line_room(lines.time.words(), SIZE, "00")?.ceil() + GAP,
            foot: (0., 0.),
            lines,
        })
    }

    /// The middle of what shows and where it ends, from the bar's own. The
    /// numbers stand in their gauges.
    fn find_foot(&self, scene: &Scene<'_>, art: Clip, sides: [Side; 2]) -> (f64, f64) {
        // In the movie's order: another one ends another twentieth of a
        // unit aside.
        let area = |part: Clip| scene.area_in(part, art);
        let join = |all: Area, part: Area| {
            let x = all.x.min(part.x);
            let right = (all.x + all.width).max(part.x + part.width);
            let y = all.y.min(part.y);
            let bottom = (all.y + all.height).max(part.y + part.height);
            Area {
                x,
                y,
                width: right - x,
                height: bottom - y,
            }
        };
        let gauges = self.teams.gauges(sides).map(area);
        let time = area(self.lines.time.clip());
        let all = match gauges.reduce(join) {
            Some(gauges) => join(gauges, time),
            None => time,
        };
        let heads = self.teams.head_rows(sides).map(area);
        let all = heads.fold(all, join);
        (all.x + all.width / 2., all.y + all.height)
    }
}

/// The handles are to the art's nodes on that frame, and go with them.
enum Picture {
    /// Before the first match.
    None,
    Slots(SlotsPicture),
    Teams(TeamsPicture),
}

impl Picture {
    fn lines(&mut self) -> Option<&mut Lines> {
        match self {
            Self::None => None,
            Self::Slots(picture) => Some(&mut picture.lines),
            Self::Teams(picture) => Some(&mut picture.lines),
        }
    }

    fn time(&self) -> Option<Clip> {
        match self {
            Self::None => None,
            Self::Slots(picture) => Some(picture.lines.time.clip()),
            Self::Teams(picture) => Some(picture.lines.time.clip()),
        }
    }
}

/// How the bar stands across the screen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stands {
    /// By its box, hidden parts counted.
    Box,
    /// With the middle of what shows of it on the screen's.
    Shown,
}

impl Stands {
    fn of(mode: &Mode) -> Self {
        match mode {
            Mode::Research(_)
            | Mode::ArtifactHunt(_)
            | Mode::CatchTheArtifact { .. }
            | Mode::ArmsRace(_) => Self::Shown,
            Mode::ProtectiveDevice { .. }
            | Mode::ChargingStations { .. }
            | Mode::TeamDeathmatch { .. }
            | Mode::FreeForAll
            | Mode::FreezeTag(_) => Self::Box,
        }
    }
}

pub(in crate::native::hud) struct MatchBar {
    art: Clip,
    picture: Picture,
    countdown: Countdown,
    rows: Rows,
}

impl MatchBar {
    pub fn new(scene: &Scene<'_>, frame: &Frame) -> Reply<Self> {
        let art = scene.spawn(
            frame.slot(Slot::MatchBar),
            scene.symbol("SrvMatchProgress")?,
            "bar",
        )?;
        // Both now, so that what the art lacks is found when the HUD opens.
        SlotsPicture::new(scene, art)?;
        TeamsPicture::new(scene, art)?;
        // The frame hangs the slot by this one's width. It keeps that place
        // until the points are told, which can be long: the game does not
        // repeat those it told last, not even to another match's HUD.
        scene.stop_at(art, ArtFrame::Unused as usize)?;
        scene.show(art, false)?;
        Ok(Self {
            art,
            picture: Picture::None,
            countdown: Countdown::new(scene, frame)?,
            rows: Rows::new(scene, frame)?,
        })
    }

    /// What the mode counts, after a change of it, of who holds the
    /// interface or of the screen's size.
    pub fn draw(&mut self, scene: &Scene<'_>, frame: &mut Frame, modes: &Modes) -> Reply<()> {
        let Some(mode) = modes.mode() else {
            // The next match's countdown shows no time of the last one.
            if let Some(lines) = self.picture.lines() {
                lines.blank(scene)?;
            }
            return scene.show(self.art, false);
        };
        let bar = modes.bar();
        scene.show(self.art, bar.is_some())?;
        // A mode that holds the interface leaves the time alone.
        let whole = frame.interface().bar() == frame::Bar::Whole;
        let last = std::mem::replace(&mut self.picture, Picture::None);
        self.picture = match bar {
            None => last,
            Some(Bar::Slots { slots, points }) => {
                let mut picture = match last {
                    Picture::Slots(picture) => picture,
                    _ => SlotsPicture::new(scene, self.art)?,
                };
                picture.row.draw(scene, slots, points)?;
                picture.row.show(scene, whole)?;
                Picture::Slots(picture)
            }
            Some(Bar::Teams { goal, own, enemy }) if whole => {
                let sides = [own, enemy].map(|side| Side::of(side, goal));
                self.draw_teams(scene, frame, modes, last, sides)?
            }
            Some(Bar::Teams { .. } | Bar::Time) => {
                self.draw_teams(scene, frame, modes, last, [Side::Absent; 2])?
            }
        };
        if let Some(lines) = self.picture.lines() {
            scene.show(lines.respawn.clip(), whole && !mode.has_row())?;
        }
        self.hang_row(scene)
    }

    fn draw_teams(
        &self,
        scene: &Scene<'_>,
        frame: &mut Frame,
        modes: &Modes,
        last: Picture,
        sides: [Side; 2],
    ) -> Reply<Picture> {
        let mut picture = match last {
            Picture::Teams(picture) => picture,
            _ => TeamsPicture::new(scene, self.art)?,
        };
        if let Some(standing) = modes.standing() {
            picture.teams.count(scene, standing)?;
        }
        picture.teams.draw(scene, sides)?;
        // Artifact Hunt's next wave stands right of the time, and all three
        // make room for it.
        let now = scene.moment();
        let half = match modes.mode() {
            Some(Mode::ArtifactHunt(Some(hunt))) if hunt.wave(now).is_some() => picture.wave / 2.,
            _ => 0.,
        };
        picture.teams.spread(scene, half)?;
        scene.place_x(picture.lines.time.clip(), picture.time - half)?;
        if modes.mode().map(Stands::of) == Some(Stands::Shown) {
            picture.foot = picture.find_foot(scene, self.art, sides);
            let x = frame.middle(scene) - picture.foot.0;
            self.hang(scene, frame, Align::Start(x))?;
        }
        Ok(Picture::Teams(picture))
    }

    fn hang(&self, scene: &Scene<'_>, frame: &mut Frame, across: Align) -> Reply<()> {
        /// From the screen's top to the bar's own line.
        const DOWN: f64 = 56.;
        let down = Align::Start(DOWN);
        frame.hang(scene, Slot::MatchBar, Hang::Box { across, down })
    }

    /// The whole HUD hangs anew, the bar by the width it has now. The art's
    /// middle is not the box's: half of it, in whole units, brings it there.
    pub fn lay_out(&self, scene: &Scene<'_>, frame: &mut Frame, modes: &Modes) -> Reply<()> {
        if modes.mode().map(Stands::of) == Some(Stands::Box) {
            let half = (scene.size(self.art).0 / 2.).ceil();
            self.hang(scene, frame, Align::Centre(half))?;
        }
        frame.reflow(scene)
    }

    /// Where the lowest of the time, the countdown and the mode's row ends,
    /// in HUD units. The row's box counts what it hides, as the movie's.
    pub fn bottom(&self, scene: &Scene<'_>, frame: &Frame, times: &Times) -> f64 {
        let countdown = times.countdown().map(|_| self.countdown.clip());
        let ends = |part: Item| {
            let area = frame.area(scene, part);
            area.y + area.height
        };
        let clips = countdown.into_iter().chain(self.picture.time());
        let parts = clips.map(Item::from).chain(self.rows.node());
        parts.map(ends).fold(0., f64::max)
    }

    /// The lines of time, and the countdown.
    pub fn tell(&mut self, scene: &Scene<'_>, frame: &mut Frame, modes: &Modes) -> Reply<()> {
        let times = modes.times();
        if let Some(lines) = self.picture.lines() {
            lines.tell(scene, times)?;
        }
        let place = if modes.mode().is_some_and(Mode::has_row) {
            Place::UnderRow
        } else {
            Place::Own
        };
        self.countdown.go(scene, frame, place)?;
        self.countdown.show(scene, times.countdown().is_some())?;
        if let Some(countdown) = times.countdown() {
            match modes.own_faction() {
                Some(own) if !countdown.is_empty() => {
                    let side = frame.texts().get(own.key());
                    self.countdown
                        .tell(scene, &format!("{side}\n{countdown}"))?;
                }
                _ => self.countdown.tell(scene, countdown)?,
            }
        }
        self.rows.lay(scene, &self.countdown, times)
    }

    /// The mode's row, after its word.
    pub fn draw_row(&mut self, scene: &Scene<'_>, frame: &Frame, modes: &Modes) -> Reply<()> {
        self.rows.follow(scene, modes.mode())?;
        self.hang_row(scene)?;
        let now = self.now(scene, frame)?;
        self.rows.draw(scene, modes.mode(), &now)
    }

    /// The times in the row run on, and what is under it goes with it.
    pub fn frame(&mut self, scene: &Scene<'_>, frame: &Frame, modes: &Modes) -> Reply<()> {
        let now = self.now(scene, frame)?;
        self.rows.run(scene, modes.mode(), &now)?;
        self.rows.lay(scene, &self.countdown, modes.times())
    }

    /// The row stands in the middle under what shows of the bar.
    fn hang_row(&self, scene: &Scene<'_>) -> Reply<()> {
        let (Some(row), Picture::Teams(picture)) = (self.rows.node(), &self.picture) else {
            return Ok(());
        };
        let (x, y) = picture.foot;
        let under = Point {
            x,
            y: y + rows::DOWN,
        };
        let at = scene.point_in(self.art, under, self.rows.slot());
        rows::stand(scene, row, at.into()).map(drop)
    }

    fn now<'a>(&self, scene: &Scene<'_>, frame: &'a Frame) -> Reply<Now<'a>> {
        let time_end = match (self.rows.node(), &self.picture) {
            (Some(row), Picture::Teams(picture)) => picture.lines.time.end_in(scene, row)?,
            _ => None,
        };
        Ok(Now {
            at: scene.moment(),
            texts: frame.texts(),
            time_end,
        })
    }
}
