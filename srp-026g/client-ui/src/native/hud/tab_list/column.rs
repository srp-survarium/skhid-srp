//! A team's column of the Tab list: ten rows, each a player's or empty.
#![forbid(unsafe_code)]
use super::name::Name;
use super::roster::{Row, Shows, Who};
use crate::ui::{Clip, Item, Label, Scene, Symbol, Tint};
use ui_model::{Fault, Reply};

const WHITE: u32 = 0xFF_FFFF;
const YELLOW: u32 = 0xF1_E545;
const GREY: u32 = 0x99_9999;
/// The own squad: its names and its letter.
const GREEN: u32 = 0xB3_EA97;
/// Another squad's letter, an ally's and an enemy's.
const BROWN: u32 = 0x9D_7E57;
const RED: u32 = 0xFF_0000;

fn name_colour(row: &Row) -> u32 {
    match row.who {
        _ if !row.online => GREY,
        Who::Own => YELLOW,
        Who::Squadmate => GREEN,
        Who::Ally | Who::Enemy => WHITE,
    }
}

fn squad_colour(who: Who) -> u32 {
    match who {
        Who::Own | Who::Squadmate => GREEN,
        Who::Ally => BROWN,
        Who::Enemy => RED,
    }
}

struct Line {
    /// Every other row is darkened.
    dark: bool,
    ground: Clip,
    name: Name,
    /// The points, the kills and the deaths, from left to right.
    scores: [Label; 3],
    /// From the name's left edge to the right one of the scores.
    whole: f64,
    /// Its frames are the squads' letters. Past the last it stays on that.
    squad: Clip,
    /// What is drawn. An empty row shows nothing.
    drawn: Option<(Row, Shows)>,
}

impl Line {
    fn new(scene: &Scene<'_>, rows: Item, symbol: Symbol, at: usize) -> Reply<Self> {
        const HEIGHT: f64 = 30.;
        let row = scene.spawn(rows, symbol, "row")?;
        // The art's other frames are for the pointer (HC8).
        scene.stop(row)?;
        scene.place_y(row, at as f64 * HEIGHT)?;
        let part = |name| scene.clip(row, name).ok_or(Fault::Artwork);
        let number = |name| scene.label(row, name).ok_or(Fault::Artwork);
        let name = Name::new(scene, row)?;
        let scores = [
            number("ui_rank")?,
            number("ui_kills")?,
            number("ui_deaths")?,
        ];
        let mut whole = name.width;
        for column in scores {
            whole = whole.max(scene.position(column)?.0 + scene.size(column).0);
        }
        let line = Self {
            dark: at.is_multiple_of(2),
            ground: part("background")?,
            name,
            scores,
            whole,
            squad: part("squad_icon")?,
            drawn: None,
        };
        line.clear(scene)?;
        Ok(line)
    }

    fn draw(&mut self, scene: &Scene<'_>, row: Option<&Row>, shows: Shows) -> Reply<()> {
        let drawn = self.drawn.as_ref().map(|(row, shows)| (row, *shows));
        if drawn == row.map(|row| (row, shows)) {
            return Ok(());
        }
        match row {
            Some(row) => self.write(scene, row, shows)?,
            None => self.clear(scene)?,
        }
        self.drawn = row.map(|row| (row.clone(), shows));
        Ok(())
    }

    fn clear(&self, scene: &Scene<'_>) -> Reply<()> {
        scene.show(self.ground, false)?;
        scene.show(self.squad, false)?;
        self.name.clear(scene)?;
        self.scores
            .into_iter()
            .try_for_each(|column| scene.set_text(column, ""))
    }

    fn write(&self, scene: &Scene<'_>, row: &Row, shows: Shows) -> Reply<()> {
        let own = row.who == Who::Own;
        let (tint, alpha) = if own {
            (Tint::Solid(WHITE), 0.15)
        } else {
            (Tint::Authored, 0.25)
        };
        scene.show(self.ground, own || self.dark)?;
        scene.tint(self.ground, tint)?;
        scene.fade(self.ground, alpha)?;
        let width = match shows {
            Shows::Scores => self.name.width,
            Shows::Names => self.whole,
        };
        self.name.write(scene, &row.name, width, name_colour(row))?;
        let score = row.score;
        let numbers = [
            score.points.to_string(),
            score.kills.to_string(),
            score.deaths.to_string(),
        ];
        for (column, number) in self.scores.into_iter().zip(numbers) {
            scene.show(column, shows == Shows::Scores)?;
            scene.set_text(column, &number)?;
        }
        scene.show(self.squad, row.squad.is_some())?;
        if let Some(squad) = row.squad {
            scene.stop_at(self.squad, usize::from(squad.get()) - 1)?;
            scene.tint(self.squad, Tint::Solid(squad_colour(row.who)))?;
        }
        Ok(())
    }
}

pub(super) struct Column {
    lines: Vec<Line>,
}

impl Column {
    const ROWS: usize = 10;

    /// In the art's own list, a square stretched to the column's size.
    pub fn new(scene: &Scene<'_>, list: Clip) -> Reply<Self> {
        scene.stop(list)?;
        let rows = scene.group(list.into(), "rows")?;
        let (across, down) = scene.scale_now(list)?;
        scene.stretch(rows, (1. / across, 1. / down))?;
        let symbol = scene.symbol("PlayerListRenderer")?;
        let lines = (0..Self::ROWS)
            .map(|at| Line::new(scene, rows, symbol, at))
            .collect::<Reply<_>>()?;
        Ok(Self { lines })
    }

    /// A team has no more than ten. Of more, the first ten show.
    pub fn draw(&mut self, scene: &Scene<'_>, rows: &[Row], shows: Shows) -> Reply<()> {
        self.lines
            .iter_mut()
            .enumerate()
            .try_for_each(|(at, line)| line.draw(scene, rows.get(at), shows))
    }
}
