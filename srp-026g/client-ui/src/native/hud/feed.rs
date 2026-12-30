//! The kill feed: who killed whom and how, and what became of the
//! batteries. A row stays for the length of its art's own animation, which
//! fades it at its end.
#![forbid(unsafe_code)]

mod row;
mod sponge;

use super::frame::{Align, Frame, Hang, Slot};
use super::ids::Side;
use super::read::{Row, bit, exactly, text, uint};
use crate::Value;
use crate::ui::{Clip, Scene};
use std::collections::VecDeque;
use ui_model::{Fault, Reply};

/// Whose name it is, which gives its colour.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Whose {
    Own,
    Other(Side),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Name {
    /// With the clan's tag before it.
    pub name: String,
    pub whose: Whose,
}

/// How someone died. The mastery's icon the game sends is always none.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Death {
    /// The weapon's own number of its icon, a battery's 200.
    pub weapon: u32,
    /// The cause's: none, a headshot, a fall and so on.
    pub cause: u32,
    pub through_wall: bool,
    pub ricochet: bool,
    pub pain: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Battery {
    Found,
    Lost,
    Brought,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) enum Message {
    Kill {
        killer: Name,
        victim: Name,
        death: Death,
    },
    Suicide {
        who: Name,
        death: Death,
    },
    Battery {
        who: Name,
        what: Battery,
    },
}

fn death(row: Row<'_>) -> Reply<Death> {
    Ok(Death {
        weapon: uint(row.get("object_icon")?)?,
        cause: uint(row.get("extra_icon")?)?,
        through_wall: bit(row.get("penetration_icon")?)?,
        ricochet: bit(row.get("ricochet_icon")?)?,
        pain: bit(row.get("pain_icon")?)?,
    })
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        if name != "add_log_message" {
            return Err(Fault::UnknownMethod);
        }
        let [row] = exactly(args)?;
        let row = Row::of(row)?;
        let named = |name, team| {
            Ok(Name {
                name: text(row.get(name)?)?,
                whose: match uint(row.get(team)?)? {
                    0 => Whose::Other(Side::Ally),
                    1 => Whose::Other(Side::Enemy),
                    2 => Whose::Own,
                    _ => return Err(Fault::Argument),
                },
            })
        };
        let who = named("who_name", "who_team")?;
        let battery = |who, what| Ok(Self::Battery { who, what });
        match uint(row.get("action_id")?)? {
            1 => Ok(Self::Kill {
                killer: who,
                victim: named("victim_name", "victim_team")?,
                death: death(row)?,
            }),
            2 => Ok(Self::Suicide {
                who,
                death: death(row)?,
            }),
            3 => battery(who, Battery::Found),
            4 => battery(who, Battery::Lost),
            5 => battery(who, Battery::Brought),
            _ => Err(Fault::Argument),
        }
    }
}

pub(super) struct Feed {
    list: Clip,
    art: row::Art,
    /// The oldest first, at the top. Each lasts as long as the others, so
    /// it is always the first that ends.
    rows: VecDeque<Clip>,
}

impl Feed {
    const MOST: usize = 10;
    const STEP: f64 = 30.;
    /// A row's last frame, on which nothing is left of it.
    const END: usize = 119;
    /// From the top of the screen, until the tasks push the feed down.
    const TOP: f64 = 120.;

    pub fn new(scene: &Scene<'_>, frame: &mut Frame) -> Reply<Self> {
        let symbol = scene.symbol("SrvCombatLogList")?;
        let list = scene.spawn(frame.slot(Slot::Feed), symbol, "list")?;
        let mut feed = Self {
            list,
            art: row::Art::new(scene)?,
            rows: VecDeque::new(),
        };
        // Every kind of row is drawn once now, so that what its art lacks
        // is found here and not at the first death.
        for row in row::samples() {
            feed.handle(scene, &row)?;
        }
        feed.new_match(scene)?;
        Self::hang(scene, frame, Self::TOP)?;
        Ok(feed)
    }

    /// So far below the screen's top, by the list's own box: a row with
    /// long names goes further to the left.
    pub fn hang(scene: &Scene<'_>, frame: &mut Frame, top: f64) -> Reply<()> {
        let hang = Hang::Sized {
            across: Align::End(-56.),
            down: Align::Start(top),
            size: (200., 300.),
        };
        frame.hang(scene, Slot::Feed, hang)
    }

    pub fn handle(&mut self, scene: &Scene<'_>, message: &Message) -> Reply<()> {
        self.rows
            .push_back(self.art.draw(scene, self.list, message)?);
        if self.rows.len() > Self::MOST {
            self.drop_first(scene)?;
        }
        self.settle(scene)
    }

    fn drop_first(&mut self, scene: &Scene<'_>) -> Reply<()> {
        match self.rows.pop_front() {
            Some(row) => scene.remove(row),
            None => Ok(()),
        }
    }

    fn settle(&self, scene: &Scene<'_>) -> Reply<()> {
        self.rows
            .iter()
            .enumerate()
            .try_for_each(|(at, &row)| scene.place_y(row, at as f64 * Self::STEP))
    }

    pub fn new_match(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.rows.drain(..).try_for_each(|row| scene.remove(row))
    }

    pub fn frame(&mut self, scene: &Scene<'_>) -> Reply<()> {
        while let Some(&first) = self.rows.front()
            && scene.frame(first)? == Self::END
        {
            self.drop_first(scene)?;
            self.settle(scene)?;
        }
        Ok(())
    }
}
