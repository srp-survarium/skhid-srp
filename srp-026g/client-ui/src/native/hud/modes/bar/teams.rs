//! The two teams on both sides of the time: a gauge with its number, or
//! the heads of who still plays.
#![forbid(unsafe_code)]
use crate::native::hud::modes;
use crate::native::hud::modes::values::{Goal, Heads, Standing};
use crate::ui::{Clip, Item, Label, Scene, Symbol};
use ui_model::{Fault, Reply};

/// Frame `0` of the gauge is empty and its last one full.
fn fill(points: u32, goal: Option<Goal>) -> usize {
    const FRAMES: f64 = 101.;
    let part = goal.map_or(0., |goal| {
        f64::from(points.min(goal.get())) / f64::from(goal.get())
    });
    ((part * FRAMES + 0.5).floor() as usize).saturating_sub(1)
}

/// What a team shows of itself.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Side {
    /// Nothing, in a mode without teams.
    Absent,
    Points {
        points: u32,
        goal: Option<Goal>,
    },
    Heads,
}

impl Side {
    pub fn of(side: modes::Side, goal: Option<Goal>) -> Self {
        match side {
            modes::Side::Points(points) => Self::Points { points, goal },
            modes::Side::Heads(_) => Self::Heads,
        }
    }

    fn has_points(self) -> bool {
        matches!(self, Self::Points { .. })
    }

    fn has_heads(self) -> bool {
        self == Self::Heads
    }
}

struct HeadRow {
    row: Clip,
    art: Symbol,
    heads: Vec<Clip>,
}

impl HeadRow {
    const STEP: f64 = 20.;

    fn new(scene: &Scene<'_>, bar: Clip, name: &str, head: &str) -> Reply<Self> {
        Ok(Self {
            row: scene.clip(bar, name).ok_or(Fault::Artwork)?,
            art: scene.symbol(head)?,
            heads: Vec::new(),
        })
    }

    /// The living first.
    fn draw(&mut self, scene: &Scene<'_>, heads: Heads) -> Reply<()> {
        while self.heads.len() > heads.total as usize {
            if let Some(head) = self.heads.pop() {
                scene.remove(head)?;
            }
        }
        while self.heads.len() < heads.total as usize {
            let head = scene.spawn(self.row.into(), self.art, "head")?;
            scene.place_x(head, self.heads.len() as f64 * Self::STEP)?;
            self.heads.push(head);
        }
        self.heads
            .iter()
            .zip(0..)
            .try_for_each(|(&head, at)| scene.stop_at(head, usize::from(at >= heads.alive)))
    }
}

struct Team {
    gauge: Clip,
    number: Label,
    heads: HeadRow,
    /// Where the art puts the three, and which way is outwards.
    places: [(Item, f64); 3],
    outwards: f64,
}

impl Team {
    fn new(
        scene: &Scene<'_>,
        bar: Clip,
        [gauge, number, heads]: [&str; 3],
        head: &str,
        outwards: f64,
    ) -> Reply<Self> {
        let gauge = scene.clip(bar, gauge).ok_or(Fault::Artwork)?;
        let number = scene.label(bar, number).ok_or(Fault::Artwork)?;
        let heads = HeadRow::new(scene, bar, heads, head)?;
        scene.stop(gauge)?;
        let place = |part: Item| -> Reply<_> { Ok((part, scene.position(part)?.0)) };
        Ok(Self {
            places: [
                place(gauge.into())?,
                place(number.into())?,
                place(heads.row.into())?,
            ],
            gauge,
            number,
            heads,
            outwards,
        })
    }

    fn draw(&self, scene: &Scene<'_>, side: Side) -> Reply<()> {
        if let Side::Points { points, goal } = side {
            scene.stop_at(self.gauge, fill(points, goal))?;
            scene.set_text(self.number, &points.to_string())?;
        }
        scene.show(self.gauge, side.has_points())?;
        scene.show(self.number, side.has_points())?;
        scene.show(self.heads.row, side.has_heads())
    }

    fn spread(&self, scene: &Scene<'_>, by: f64) -> Reply<()> {
        self.places
            .iter()
            .try_for_each(|&(part, x)| scene.place_x(part, x + self.outwards * by))
    }
}

pub(super) struct Teams {
    own: Team,
    enemy: Team,
}

impl Teams {
    pub fn new(scene: &Scene<'_>, bar: Clip) -> Reply<Self> {
        Ok(Self {
            own: Team::new(
                scene,
                bar,
                ["team_1_score", "team1Progress", "team1LastPlayers"],
                "WhiteDead",
                -1.,
            )?,
            enemy: Team::new(
                scene,
                bar,
                ["team_2_score", "team2Progress", "team2LastPlayers"],
                "RedDead",
                1.,
            )?,
        })
    }

    pub fn draw(&self, scene: &Scene<'_>, [own, enemy]: [Side; 2]) -> Reply<()> {
        self.own.draw(scene, own)?;
        self.enemy.draw(scene, enemy)
    }

    /// Who still plays, also under the points: the bar is centred by its
    /// width, and a long row of heads is in it.
    pub fn count(&mut self, scene: &Scene<'_>, standing: Standing) -> Reply<()> {
        self.own.heads.draw(scene, standing.own)?;
        self.enemy.heads.draw(scene, standing.enemy)
    }

    /// Both apart by this much each.
    pub fn spread(&self, scene: &Scene<'_>, by: f64) -> Reply<()> {
        self.own.spread(scene, by)?;
        self.enemy.spread(scene, by)
    }

    /// The gauges that show.
    pub fn gauges(&self, [own, enemy]: [Side; 2]) -> impl Iterator<Item = Clip> {
        [(own, self.own.gauge), (enemy, self.enemy.gauge)]
            .into_iter()
            .filter_map(|(side, gauge)| side.has_points().then_some(gauge))
    }

    /// The rows of heads that show.
    pub fn head_rows(&self, [own, enemy]: [Side; 2]) -> impl Iterator<Item = Clip> {
        [(own, self.own.heads.row), (enemy, self.enemy.heads.row)]
            .into_iter()
            .filter_map(|(side, row)| side.has_heads().then_some(row))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gauge_is_empty_without_points_and_full_at_the_goal() {
        let goal = Goal::new(150);
        assert_eq!(fill(0, goal), 0);
        // The first frames look the same: one point is less than half of one.
        assert_eq!((fill(1, goal), fill(2, goal), fill(3, goal)), (0, 0, 1));
        assert_eq!((fill(75, goal), fill(150, goal)), (50, 100));
        assert_eq!(fill(151, goal), 100);
        assert_eq!(fill(7, None), 0);
    }
}
