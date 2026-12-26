//! A short scene with the camera: black, two bars, the players' keys held and everybody safe, shot after shot.

mod film;
mod timing;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::names::{Asks, NameKind};
use crate::scene::Dead;
use crate::story::{Deed, Step};
use crate::units::{Degrees, Metres, Seconds};
use crate::words::CamSide;
use crate::{Name, Spot};

pub use film::{Filming, LampSpot, ShotLamp, ShotMen, ShotMix};
pub use timing::{BLACK_FOR, OWN_FOR};

impl Cutscene {
    /// Whether any of its shots starts or ends a track.
    pub fn touches_the_music(&self) -> bool {
        let mut touches = false;
        for shot in &self.shots {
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
    /// What it waits for; None: it begins at once.
    pub needs: Option<Needs>,
    /// The characters who cannot be hurt while it runs. The players never can.
    pub protect: Vec<Name>,
    /// The parts that whoever holds a post plays: the post of each part's name.
    pub roles: BTreeMap<Name, Name>,
    /// So long it waits for someone to hold the post of each part; then it is given up.
    pub cast_wait: Seconds,
    /// The characters who play in it.
    pub actors: Vec<Name>,
    pub on_dead: Option<Dead>,
    pub shots: Vec<Shot>,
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
    pub film: Filming,
    /// The steps of its run. What stands `at` a second, or at a share of a line, is a [`Step::Beside`] among them.
    pub steps: Vec<Step>,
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
}

impl Asks for Cutscene {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Cutscene {
            most: _,
            always: _,
            mark,
            needs: _,
            protect,
            roles,
            cast_wait: _,
            actors,
            on_dead,
            shots,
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
            film,
            steps,
        } = self;
        film.asks(each);
        match eye {
            Eye::With { who, .. } | Eye::Close(who) => each(NameKind::Character, who),
            // No option of a variant draws a camera point.
            Eye::Along(_) => {}
        }
        if let Some(look) = look {
            look.asks(each);
        }
        steps.asks(each);
    }
}
