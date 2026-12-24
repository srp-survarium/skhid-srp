// SPDX-License-Identifier: GPL-3.0-or-later
use game_files::lamps as file;
use game_files::project::{self, ObjectId};

use crate::ids::{Column, LampId, StillId};
use crate::lamps::{Lamp, Lamps, Piece};
use crate::space::OwnBox;
use crate::things::Thing;
use crate::{Stills, TooMany};

/// The project's lamps with the numbers of this map, and their names.
///
/// `extent` is of a placed model's model.
pub fn lamps(
    of: &file::Lamps<'_>,
    stills: &Stills,
    things: &[Option<Thing>],
    extent: impl Fn(StillId) -> OwnBox,
) -> Result<(Lamps, Column<LampId, String>), TooMany> {
    let still = |project::StillId(number): &project::StillId| {
        // `game-files` found it among the project's, and this map has all of those.
        (stills.models.id(*number as usize)).expect("a placed model of the project")
    };
    let object = |ObjectId(number): &ObjectId| {
        // `game-files` gives a lamp only what always stands and, of ambient lights, what is on.
        things[*number as usize].expect("an object that a match begins with")
    };
    let (mut lamps, mut names) = (Lamps::default(), Column::default());
    for file::Lamp {
        name,
        whole,
        broken,
        ..
    } in &of.lamps
    {
        let id = names.push(name.to_string())?;
        let pieces = (broken.pieces.iter())
            .map(|piece| {
                let still = still(&piece.still);
                lamps.pieces.push(Piece {
                    still,
                    lamp: id,
                    extent: extent(still),
                })
            })
            .collect::<Result<_, _>>()?;
        let stills = |of: &[project::StillId]| of.iter().map(still).map(Thing::Still).collect();
        let (mut before, mut after): (Vec<_>, Vec<_>) =
            (stills(&whole.stills), stills(&broken.stills));
        before.extend(whole.lights.iter().map(object));
        before.extend(whole.ambient_lights.iter().map(object));
        before.extend(whole.particles.iter().map(object));
        before.extend(whole.probes.iter().map(object));
        after.extend(broken.probes.iter().map(object));
        lamps.lamps.push(Lamp {
            whole: before.into(),
            broken: after.into(),
            pieces,
        })?;
    }
    Ok((lamps, names))
}
