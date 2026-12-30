//! The players of a match as its report lists them: two teams, or one
//! ranking of all in the modes without teams.
use super::super::ids::Level;
use super::super::rooms::terms::Mode;
use super::super::wire::{Fields, uint};
use std::cmp::Reverse;
use std::time::Duration;
use ui_model::{Fault, Reply};

/// The match's number of a player, by which their kits are asked.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct PlayerId(pub u32);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Whose {
    /// The player's own, in its own colour.
    Own,
    Another,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Player {
    pub id: PlayerId,
    /// With the clan's tag, `[VG] name`.
    pub name: String,
    pub whose: Whose,
    pub kills: u32,
    pub deaths: u32,
    pub level: Level,
}

/// A row with what its last column counts.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Row<S> {
    pub player: Player,
    pub score: S,
}

/// What a match's play is worth.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) struct Points(pub u32);

/// The kills that counted for Arms Race's ladder.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct LadderKills(pub u32);

/// How long the artefact was held, in whole seconds: `m:ss`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Held(pub Duration);

/// The first is the best: the server's order.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Ranking {
    Kills(Vec<Row<Points>>),
    /// Catch the Artifact.
    Held(Vec<Row<Held>>),
    /// Arms Race.
    Ladder(Vec<Row<LadderKills>>),
}

/// What the plate shows of the teams.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Plate {
    /// The report's points.
    Points,
    /// A Team Deathmatch at 0:0: a bar a team, of its rows out of so many.
    Bars([u32; 2]),
}

/// The player's own side first. The best of a team is its first.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Teams {
    pub own: Vec<Row<Points>>,
    pub enemy: Vec<Row<Points>>,
    pub plate: Plate,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Listing {
    Teams(Teams),
    Ranking(Ranking),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Own,
    Enemy,
}

/// A row as the game tells it, whatever its score counts.
struct Told {
    player: Player,
    side: Side,
    score: u32,
}

impl Told {
    fn read(row: &Fields<'_>) -> Reply<Self> {
        Ok(Self {
            player: Player {
                id: PlayerId(row.uint("id")?),
                name: row.text("name")?,
                // The game gives a colour to this row alone, by the name
                // without the tag (0x29CD2B).
                whose: match row.optional("color", uint)? {
                    Some(_) => Whose::Own,
                    None => Whose::Another,
                },
                kills: row.uint("kills")?,
                deaths: row.uint("deaths")?,
                level: Level(row.uint("rank")?),
            },
            side: match row.uint("team")? {
                1 => Side::Own,
                2 => Side::Enemy,
                _ => return Err(Fault::Argument),
            },
            score: row.uint("score")?,
        })
    }

    fn scored<S>(self, score: impl FnOnce(u32) -> S) -> Row<S> {
        Row {
            player: self.player,
            score: score(self.score),
        }
    }
}

fn scored<S>(told: Vec<Told>, score: impl Fn(u32) -> S) -> Vec<Row<S>> {
    told.into_iter().map(|row| row.scored(&score)).collect()
}

fn team(told: Vec<Told>) -> Vec<Row<Points>> {
    let mut rows = scored(told, Points);
    rows.sort_by_key(|Row { player, score }| {
        Reverse((*score, player.level, player.kills, player.deaths))
    });
    rows
}

impl Listing {
    /// Of a report with these points. In a mode without teams the sides
    /// are but the halves of the ranking.
    pub fn read(row: &Fields<'_>, points: [u32; 2]) -> Reply<Self> {
        let mode = row.uint("game_mode")?;
        let is = |of: Mode| mode == u32::from(of.number());
        let told = row.rows("players", Told::read)?;
        Ok(if is(Mode::FreeForAll) {
            Self::Ranking(Ranking::Kills(scored(told, Points)))
        } else if is(Mode::CatchTheArtefact) {
            let held = |seconds: u32| Held(Duration::from_secs(seconds.into()));
            Self::Ranking(Ranking::Held(scored(told, held)))
        } else if is(Mode::ArmsRace) {
            Self::Ranking(Ranking::Ladder(scored(told, LadderKills)))
        } else {
            let (own, enemy): (Vec<_>, Vec<_>) =
                told.into_iter().partition(|row| row.side == Side::Own);
            Self::Teams(Teams {
                own: team(own),
                enemy: team(enemy),
                plate: if is(Mode::TeamDeathmatch) && points == [0, 0] {
                    Plate::Bars([row.uint("team1_param")?, row.uint("team2_param")?])
                } else {
                    Plate::Points
                },
            })
        })
    }

    /// All of them, from the first row of the first column on.
    pub fn players(&self) -> Vec<&Player> {
        fn of<S>(rows: &[Row<S>]) -> impl Iterator<Item = &Player> {
            rows.iter().map(|row| &row.player)
        }
        match self {
            Self::Teams(teams) => of(&teams.own).chain(of(&teams.enemy)).collect(),
            Self::Ranking(Ranking::Kills(rows)) => of(rows).collect(),
            Self::Ranking(Ranking::Held(rows)) => of(rows).collect(),
            Self::Ranking(Ranking::Ladder(rows)) => of(rows).collect(),
        }
    }

    pub fn player(&self, id: PlayerId) -> Option<&Player> {
        self.players().into_iter().find(|player| player.id == id)
    }

    /// The player's own row.
    pub fn own(&self) -> Option<&Player> {
        let is_own = |player: &&Player| player.whose == Whose::Own;
        self.players().into_iter().find(is_own)
    }
}
