//! What a mode shows under the match bar: Research's units, the artefact of
//! Artifact Hunt, those that lie in Catch the Artifact. The countdown and
//! the respawn line, which have their own places in the other modes, go
//! under it. All of it is drawn from the modes' state.
#![forbid(unsafe_code)]

mod field;
mod hunt;
mod line;
mod units;

use super::countdown::Countdown;
use crate::native::glyphs::{self, ARTEFACT, AlarmArt};
use crate::native::hud::frame::{Frame, Slot, Texts};
use crate::native::hud::modes::{Mode, Times};
use crate::ui::{Item, Letters, Moment, Pen, Point, Scene};
use field::FieldRow;
use hunt::HuntRow;
pub(super) use line::DARK_EDGE;
use line::Line;
use ui_model::{Fault, Reply};
use units::UnitRow;

/// From the end of the bar down to the middle of the circles, with room for
/// a larger one.
pub(super) const DOWN: f64 = 30.;

const RADIUS: f64 = 14.;
/// The ring round a circle.
const RING: f64 = 4.;
/// How much larger the circle is that the viewed player has a part in.
const LARGER: f64 = 34. / 24.;

/// Where one of so many circles stands across the row.
fn across(at: usize, count: usize) -> f64 {
    /// Room beside a larger one.
    const STEP: f64 = 48.;
    (at as f64 - (count as f64 - 1.) / 2.) * STEP
}

/// The circle of an artefact without its orb. `left` is the part that is
/// left of its time on this spot.
fn circle(pen: &mut Pen<'_>, colour: u32, cover: f64, left: f64) {
    pen.fill(0, 0.45);
    pen.circle(0., 0., RADIUS + RING);
    pen.end_fill();
    pen.fill(colour, cover);
    pen.circle(0., 0., RADIUS);
    pen.end_fill();
    if left > 0. {
        glyphs::ring(pen, RADIUS, RING, left, ARTEFACT);
    }
}

/// The orb in it.
const ORB: f64 = RADIUS * 0.62;

fn whole(at: f64) -> f64 {
    (at + 0.5).floor()
}

/// Puts a node on whole units. One that is there is not written again: a
/// row asks for this each frame.
pub(super) fn stand(
    scene: &Scene<'_>,
    node: impl Into<Item>,
    (x, y): (f64, f64),
) -> Reply<(f64, f64)> {
    let node = node.into();
    let at = (whole(x), whole(y));
    if <(f64, f64)>::from(scene.position(node)?) != at {
        scene.place(node, at.0, at.1)?;
    }
    Ok(at)
}

/// What the rows take of the art.
struct Art {
    alarms: AlarmArt,
    /// The match time's letters.
    time: Letters,
    /// The countdown's.
    countdown: Letters,
    /// The respawn line's.
    respawn: Letters,
}

impl Art {
    /// `room` is any group: the art's labels are looked at there once.
    fn new(scene: &Scene<'_>, room: Item) -> Reply<Self> {
        let letters = |symbol: &str, field: &str| -> Reply<Letters> {
            let sample = scene.spawn(room, scene.symbol(symbol)?, "sample")?;
            let letters = scene.letters(scene.label(sample, field).ok_or(Fault::Artwork)?)?;
            scene.remove(sample)?;
            Ok(letters.coloured(0xFFFFFF))
        };
        Ok(Self {
            alarms: AlarmArt::new(scene)?,
            time: letters("DefaultLabel3", "textField")?,
            countdown: letters("SrvContextInfoPregame", "contextText")?,
            respawn: letters("DefaultLabel33", "textField")?,
        })
    }
}

/// What a row reads beside its mode.
pub(super) struct Now<'a> {
    pub at: Moment,
    pub texts: &'a Texts,
    /// Where the match's time ends and the line it stands on, in the row.
    /// `None` while no time shows.
    pub time_end: Option<(f64, f64)>,
}

/// A mode's own row.
enum Picture {
    Units(UnitRow),
    Hunt(HuntRow),
    Field(FieldRow),
}

impl Picture {
    /// Empty, for a mode that has one.
    fn new(scene: &Scene<'_>, node: Item, art: &Art, mode: &Mode) -> Reply<Option<Self>> {
        Ok(Some(match mode {
            Mode::Research(_) => Self::Units(UnitRow::new(node)),
            Mode::ArtifactHunt(_) => Self::Hunt(HuntRow::new(scene, node, art)?),
            Mode::CatchTheArtifact { .. } => Self::Field(FieldRow::new(node)),
            _ => return Ok(None),
        }))
    }

    fn is_of(&self, mode: &Mode) -> bool {
        matches!(
            (self, mode),
            (Self::Units(_), Mode::Research(_))
                | (Self::Hunt(_), Mode::ArtifactHunt(_))
                | (Self::Field(_), Mode::CatchTheArtifact { .. })
        )
    }

    fn draw(&mut self, scene: &Scene<'_>, art: &Art, mode: &Mode, now: &Now<'_>) -> Reply<()> {
        match (self, mode) {
            (Self::Units(row), Mode::Research(told)) => row.draw(scene, art, told.as_ref()),
            (Self::Hunt(row), Mode::ArtifactHunt(told)) => row.draw(scene, told.as_ref(), now),
            (Self::Field(row), Mode::CatchTheArtifact { field, .. }) => {
                row.draw(scene, art, field.as_ref(), now.at)
            }
            _ => Err(Fault::Target),
        }
    }

    /// A frame of the movie: the times run on. A unit's stands still until
    /// the next report.
    fn run(&mut self, scene: &Scene<'_>, art: &Art, mode: &Mode, now: &Now<'_>) -> Reply<()> {
        match (&*self, mode) {
            (Self::Units(row), Mode::Research(told)) => row.pulse(scene, told.as_ref(), now.at),
            _ => self.draw(scene, art, mode, now),
        }
    }

    /// How far down what shows of it reaches.
    fn foot(&self) -> f64 {
        match self {
            Self::Units(row) => row.foot(),
            Self::Hunt(row) => row.foot(),
            Self::Field(row) => row.foot(),
        }
    }
}

struct Row {
    /// Its middle is that of the circles.
    node: Item,
    picture: Picture,
    /// In the bar's slot, as the bar's own is.
    respawn: Line,
}

pub(super) struct Rows {
    slot: Item,
    bar: Item,
    art: Art,
    row: Option<Row>,
}

impl Rows {
    pub fn new(scene: &Scene<'_>, frame: &Frame) -> Reply<Self> {
        let slot = frame.slot(Slot::Rows);
        Ok(Self {
            slot,
            bar: frame.slot(Slot::MatchBar),
            art: Art::new(scene, slot)?,
            row: None,
        })
    }

    pub fn slot(&self) -> Item {
        self.slot
    }

    /// The row there is. Its box counts what it hides.
    pub fn node(&self) -> Option<Item> {
        self.row.as_ref().map(|row| row.node)
    }

    /// The row of the match's mode, empty when the mode begins. Another
    /// mode's goes.
    pub fn follow(&mut self, scene: &Scene<'_>, mode: Option<&Mode>) -> Reply<()> {
        if let (Some(row), Some(mode)) = (&self.row, mode)
            && row.picture.is_of(mode)
        {
            return Ok(());
        }
        if let Some(row) = self.row.take() {
            scene.remove(row.node)?;
            row.respawn.remove(scene)?;
        }
        let Some(mode) = mode.filter(|mode| mode.has_row()) else {
            return Ok(());
        };
        let node = scene.group(self.slot, "row")?;
        let letters = self.art.respawn.clone().sized(Countdown::SIZE_UNDER_ROW);
        self.row = match Picture::new(scene, node, &self.art, mode)? {
            Some(picture) => Some(Row {
                node,
                picture,
                respawn: Line::new(scene, self.bar, &letters, "respawn")?,
            }),
            None => None,
        };
        Ok(())
    }

    /// What the mode told.
    pub fn draw(&mut self, scene: &Scene<'_>, mode: Option<&Mode>, now: &Now<'_>) -> Reply<()> {
        match (&mut self.row, mode) {
            (Some(row), Some(mode)) => row.picture.draw(scene, &self.art, mode, now),
            _ => Ok(()),
        }
    }

    pub fn run(&mut self, scene: &Scene<'_>, mode: Option<&Mode>, now: &Now<'_>) -> Reply<()> {
        match (&mut self.row, mode) {
            (Some(row), Some(mode)) => row.picture.run(scene, &self.art, mode, now),
            _ => Ok(()),
        }
    }

    /// The countdown and the respawn line stand under what the row shows,
    /// from the next word on them or the next frame on.
    pub fn lay(&mut self, scene: &Scene<'_>, countdown: &Countdown, times: &Times) -> Reply<()> {
        let Some(row) = &mut self.row else {
            return Ok(());
        };
        let x = scene.position(row.node)?.x;
        let foot = Point {
            x: 0.,
            y: row.picture.foot(),
        };
        let mut y = scene.point_in(row.node, foot, self.slot).y + 4.;
        if let Some(text) = times.countdown() {
            let height = countdown.stand(scene, (x, y))?;
            if !text.is_empty() {
                y += height + 6.;
            }
        }
        let at = scene.point_in(self.slot, Point { x, y }, self.bar);
        row.respawn.say(scene, &times.respawn, at.into())?;
        Ok(())
    }
}
