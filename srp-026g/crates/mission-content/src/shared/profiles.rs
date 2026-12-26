use std::collections::BTreeMap;

use mission::Name;
use mission::shared::{Calm, Fight, Follow, Heeds, Profile, Skill};
use mission::words::Alarm;

use crate::definitions::Definitions;
use crate::read::{Given, Lines};
use crate::{Fault, Unfit};

/// The kinds of person. One with a base has the base's lines, save those it writes itself.
pub(crate) fn read(definitions: &mut Definitions) -> BTreeMap<Name, Profile> {
    let blocks = definitions.all("profiles", "profile", Given::block);
    let bases = definitions.all("profiles", "profile", |line| line.at_most_one("base"));
    definitions.sound("profiles", "profile", |line| {
        let own = line.one::<Name>("id");
        let mut own_first = vec![own.clone()];
        while let Some(base) = &bases[&own_first[own_first.len() - 1]] {
            if *base == own {
                return Err(Fault::new(line.node.line, Unfit::BaseOfItself(own)));
            }
            if own_first.contains(base) {
                // The profiles whose bases go round are told, each in its own line; this one only leads there.
                break;
            }
            own_first.push(base.clone());
        }
        let own_first: Vec<Lines> = own_first.iter().map(|name| blocks[name]).collect();
        profile(&own_first)
    })
}

/// A profile out of its own lines and those of its bases, the nearest first.
fn profile(blocks: &[Lines]) -> Result<Profile, Fault> {
    let nearest = |word| blocks.iter().find_map(|block| block.at_most_once(word));
    let alertness = nearest("alertness");
    let starts_wary = match alertness.map(|line| (line, line.at_most_one("starts"))) {
        Some((line, Some(Alarm::Fighting))) => {
            return Err(Fault::new(line.node.line, Unfit::StartsRaised));
        }
        Some((_, Some(Alarm::Wary))) => true,
        Some((_, Some(Alarm::Calm) | None)) | None => false,
    };
    if let Some(line) = nearest("follow") {
        let own = follow(line);
        let (near, far) = (
            own.near.unwrap_or(Follow::NEAR).0,
            own.far.unwrap_or(Follow::FAR).0,
        );
        if near >= far {
            return Err(Fault::new(line.node.line, Unfit::FollowSpan { near, far }));
        }
    }
    Ok(Profile {
        skill: nearest("skill").map(|line| Skill {
            bracket: line.one("bracket"),
            from: line.at_most_one("from"),
        }),
        sight: nearest("senses").and_then(|line| line.at_most_one("sight")),
        notice: alertness.and_then(|line| line.at_most_one("notice")),
        starts_wary,
        fight: nearest("fight").map(fight).unwrap_or_default(),
        follow: nearest("follow").map(follow).unwrap_or_default(),
        calm: nearest("calm").map(calm).unwrap_or_default(),
        heeds: nearest("heeds").map(heeds).unwrap_or_default(),
    })
}

fn fight(line: Given) -> Fight {
    Fight {
        leave_post: line.at_most_one("leave-post"),
        run_to_alarm: line.flag("run-to-alarm"),
        fire: line.at_most_one("fire"),
        keep_behind: line.flag("keep-behind"),
        chosen_last: line.flag("chosen-last"),
        spots: line.flag("spots"),
        unnoticed: line.flag("unnoticed"),
        grenade_first: line.flag("grenade-first"),
    }
}

fn follow(line: Given) -> Follow {
    Follow {
        near: line.at_most_one("near"),
        far: line.at_most_one("far"),
        wait_beyond: line.at_most_one("wait-beyond"),
        ahead: line.at_most_one("ahead"),
    }
}

fn heeds(line: Given) -> Heeds {
    Heeds {
        near: line.at_most_one("near"),
        noises: line.flag("noises"),
        ducks: line.flag("ducks"),
        last: line.flag("last"),
    }
}

fn calm(line: Given) -> Calm {
    Calm {
        stop: line.at_most_one("stop"),
        turn: line.at_most_one("turn"),
    }
}
