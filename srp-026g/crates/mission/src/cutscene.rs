//! A short scene with the camera: black, two bars, the players' keys held and everybody safe, shot after shot.

mod asked;
mod film;
mod players;
mod timing;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::names::{Asks, NameKind};
use crate::scene::Dead;
use crate::story::{Deed, Step};
use crate::units::{Degrees, Metres, Seconds};
use crate::words::CamSide;
use crate::{Name, Spot};

pub use asked::{Asked, TopicShot};
pub use players::{MOST_ACTORS, player_name, player_number, players_in_mission, players_in_shot, players_in_step};
pub use film::{Filming, LampSpot, ShotLamp, ShotMen, ShotMix};
pub use timing::{ACTORS_BLACK_AFTER, ACTORS_BLACK_LEAD, BLACK_FOR, BLACK_STANDS_AFTER, LIT_FOR, OPEN_FOR, OWN_FOR};

impl Cutscene {
    /// Whether any of its shots starts or ends a track.
    pub fn touches_the_music(&self) -> bool {
        let mut touches = false;
        for shot in self.filmed() {
            Step::walk(&shot.steps, &mut |step| {
                touches |= matches!(step, Step::Deed(Deed::Music { .. } | Deed::MusicOff { .. }));
            });
        }
        touches
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cutscene {
    /// So long it lasts at the most, in any language.
    pub most: Seconds,
    /// A mission's last scene: it plays wherever the players stand.
    pub always: bool,
    /// Where the players gather for it.
    pub mark: Option<Name>,
    /// A player who stood farther from the mark than this when it began is put back where he stood when it ends.
    pub far_return: Option<Metres>,
    /// What it waits for; None: it begins at once.
    pub needs: Option<Needs>,
    /// The characters who cannot be hurt while it runs. The players never can.
    pub protect: Vec<Name>,
    /// The parts that whoever holds a post plays: the post of each part's name.
    pub roles: BTreeMap<Name, Name>,
    /// Those of the parts that may go without a man (`if-nobody=without`); the scene does not wait for them.
    pub may_miss: BTreeSet<Name>,
    /// So long it waits for someone to hold the post of each part; then it is given up.
    pub cast_wait: Seconds,
    /// The characters who play in it.
    pub actors: Vec<Name>,
    pub on_dead: Option<Dead>,
    /// So many players can be actors of it, `player_1` to `player_3` in its steps; 0: none.
    pub players: u8,
    pub shots: Vec<Shot>,
    /// The staged talks that its shots open, with the shots of their topics.
    pub asked: Vec<Asked>,
    /// What is done in its last black, also when it is skipped: each actor's place after it.
    pub after: Vec<Step>,
    /// The same words as plain captions, for when a fight keeps the scene from starting.
    pub captions_only: Vec<Step>,
}

/// What has to hold before a short scene begins: no player is down, no foe near its mark is alarmed, and all
/// living players stand near it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Needs {
    pub calm_within: Metres,
    pub together: Metres,
    /// So long it waits for that; then it is played as captions only.
    pub wait: Seconds,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shot {
    pub eye: Eye,
    /// None: at the man the camera is with.
    pub look: Option<Spot>,
    /// Over the shot the view angle goes to this one.
    pub zoom: Option<Degrees>,
    /// It lasts so long, or longer where its lines need it.
    pub lasts: Seconds,
    /// The cut to it goes through black.
    pub through_black: bool,
    /// It is shown only with so many actors, both ends counted; None: with any number with which the players that
    /// its camera names are there.
    pub with_players: Option<[u8; 2]>,
    /// It is shown only if somebody has a part that may be missing, or only if nobody has it.
    pub part: Option<PartShot>,
    pub film: Filming,
    /// The steps of its run. What stands `at` a second, or at a share of a line, is a [`Step::Beside`] among them.
    pub steps: Vec<Step>,
}

/// Which of the two forms of a picture a shot is, by a part that may be missing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum PartShot {
    There(Name),
    Missing(Name),
}

impl PartShot {
    /// The part that the two forms are of.
    pub fn part(&self) -> &Name {
        let (PartShot::There(part) | PartShot::Missing(part)) = self;
        part
    }
}

/// Where a shot's camera is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Eye {
    /// At one camera point, or on its way through several.
    Along(Vec<Name>),
    /// By a man, wherever he goes. `back` and `up` are the server's usual ones where they are left out.
    With {
        who: Name,
        side: CamSide,
        back: Option<Metres>,
        up: Option<Metres>,
    },
    /// Near his face.
    Close(Name),
    /// Each player's own eyes: his own picture, and the scene's still.
    OwnEyes,
}

impl Asks for Cutscene {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Cutscene {
            most: _,
            always: _,
            mark,
            far_return: _,
            needs: _,
            protect,
            roles,
            may_miss: _,
            cast_wait: _,
            actors,
            on_dead,
            players: _,
            shots,
            asked,
            after,
            captions_only,
        } = self;
        if let Some(mark) = mark {
            each(NameKind::Point, mark);
        }
        for character in protect.iter_mut().chain(actors) {
            each(NameKind::Character, character);
        }
        for post in roles.values_mut() {
            each(NameKind::Post, post);
        }
        if let Some(goto) = on_dead.as_mut().and_then(|dead| dead.goto.as_mut()) {
            each(NameKind::Stage, goto);
        }
        shots.iter_mut().for_each(|shot| shot.asks(each));
        asked.asks(each);
        after.asks(each);
        captions_only.asks(each);
    }
}

impl Asks for Shot {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Shot {
            eye,
            look,
            zoom: _,
            lasts: _,
            through_black: _,
            with_players: _,
            part,
            film,
            steps,
        } = self;
        if let Some(PartShot::There(part) | PartShot::Missing(part)) = part {
            each(NameKind::Character, part);
        }
        film.asks(each);
        match eye {
            Eye::With { who, .. } | Eye::Close(who) => each(NameKind::Character, who),
            // No option of a variant draws a camera point.
            Eye::Along(_) | Eye::OwnEyes => {}
        }
        if let Some(look) = look {
            look.asks(each);
        }
        steps.asks(each);
    }
}
