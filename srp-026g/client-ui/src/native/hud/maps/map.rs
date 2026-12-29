//! One map: a picture of the ground, the players' dots on it, the match's
//! objects over them and the own player's arrow.
#![forbid(unsafe_code)]
use super::{Art, Crowd, Dot, Ground, Icon, Mark, Object, Own, Pixel, Place, Seen, Sheet};
use crate::ui::{Clip, Item, Scene};
use ui_model::{Fault, Reply};

/// Which of the two maps it is: what keeps its place on the screen.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Stand {
    /// The own player, in the middle of the corner map. The ground moves.
    Centred(Pixel),
    /// The ground, on the Tab map. The arrow moves over it.
    Still,
}

/// What turns with the player.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Turns {
    Arrow,
    /// The ground, the other way round, and all that stands on it stays
    /// upright.
    Ground,
}

struct Laid {
    picture: Item,
    ground: Ground,
}

pub(super) struct Map {
    art: Clip,
    /// The ground with everything on it: what turns.
    field: Clip,
    ground: Clip,
    /// Under the edge of the corner map's round frame.
    room: Clip,
    arrow: Clip,
    stand: Stand,
    turns: Turns,
    /// `None` until the first match's map. The map hides until then.
    laid: Option<Laid>,
    /// Out of sight by the setting or without Tab, it lets the players pass
    /// and catches up when it shows.
    follows: bool,
    named: bool,
    players: Crowd<Place, Dot, Icon>,
    objects: Crowd<u32, Mark, Clip>,
}

impl Map {
    pub fn new(scene: &Scene<'_>, art: Clip, stand: Stand) -> Reply<Self> {
        let part = |parent, name| scene.clip(parent, name).ok_or(Fault::Artwork);
        let field = part(art, "minimap")?;
        let ground = part(field, "map_ground")?;
        // Where a first match's ground lies until its first tick.
        scene.place_y(ground, 0.)?;
        let room = part(field, "_players")?;
        // The art's own frames of it are an empty glow.
        scene.stop(room)?;
        scene.show(art, false)?;
        Ok(Self {
            art,
            field,
            ground,
            room,
            arrow: part(field, "player")?,
            stand,
            turns: Turns::Arrow,
            laid: None,
            follows: matches!(stand, Stand::Centred(_)),
            named: false,
            players: Crowd::new(),
            objects: Crowd::new(),
        })
    }

    /// Lays another match's ground. It lies where the last one did until
    /// the game says where anyone is, a tick later.
    pub fn lay(&mut self, scene: &Scene<'_>, sheet: &Sheet) -> Reply<()> {
        if let Some(old) = self.laid.take() {
            scene.remove(old.picture)?;
        }
        self.laid = Some(Laid {
            picture: scene.hard_picture(self.ground, sheet.picture, "picture")?,
            ground: sheet.ground,
        });
        Ok(())
    }

    pub fn show(&self, scene: &Scene<'_>, shown: bool) -> Reply<()> {
        scene.show(self.art, shown && self.laid.is_some())
    }

    pub fn place(&self, scene: &Scene<'_>, x: f64, y: f64) -> Reply<()> {
        scene.place(self.art, x, y)
    }

    pub fn follow(
        &mut self,
        scene: &Scene<'_>,
        art: &Art,
        seen: &Seen,
        follows: bool,
    ) -> Reply<()> {
        let catches_up = follows && !self.follows;
        self.follows = follows;
        if catches_up {
            if let Some(own) = seen.own {
                self.own(scene, own)?;
            }
            self.players(scene, art, seen)?;
        }
        Ok(())
    }

    /// Whether the ground turns with the player, a setting of the corner
    /// map.
    pub fn turn_with_player(&mut self, scene: &Scene<'_>, turns: bool) -> Reply<()> {
        if turns {
            self.turns = Turns::Ground;
            Ok(())
        } else {
            self.turns = Turns::Arrow;
            self.turn(scene, 0.)
        }
    }

    pub fn own(&mut self, scene: &Scene<'_>, own: Own) -> Reply<()> {
        let Some(laid) = self.laid.as_ref().filter(|_| self.follows) else {
            return Ok(());
        };
        let here = laid.ground.pixel(own.at);
        match &mut self.stand {
            Stand::Centred(middle) => *middle = here,
            Stand::Still => {
                let at = here - laid.ground.corner;
                scene.place(self.arrow, at.x, at.y)?;
            }
        }
        let degrees = own.turn.to_degrees();
        match self.turns {
            Turns::Arrow => scene.turn(self.arrow, -degrees)?,
            Turns::Ground => self.turn(scene, degrees.trunc())?,
        }
        self.settle(scene)
    }

    /// A dot that comes after this stands as the ground does until the next
    /// one, a tick later.
    fn turn(&self, scene: &Scene<'_>, degrees: f64) -> Reply<()> {
        scene.turn(self.field, degrees)?;
        scene.turn(self.arrow, -degrees)?;
        self.players.turn(scene, -degrees)?;
        self.objects.turn(scene, -degrees)
    }

    pub fn players(&mut self, scene: &Scene<'_>, art: &Art, seen: &Seen) -> Reply<()> {
        if !self.follows {
            return Ok(());
        }
        let room = self.room;
        self.players.list(scene, seen.dots(), |place, &dot| {
            let name = format!("player{}", place.get());
            Icon::new(scene, room, &art.dots, dot, &name)
        })?;
        self.settle(scene)?;
        self.write_names(scene, art, seen)
    }

    /// Whether the players' names show.
    pub fn name(&mut self, scene: &Scene<'_>, art: &Art, seen: &Seen, named: bool) -> Reply<()> {
        self.named = named;
        self.write_names(scene, art, seen)
    }

    pub fn write_names(&mut self, scene: &Scene<'_>, art: &Art, seen: &Seen) -> Reply<()> {
        let named = self.named;
        self.players.each().try_for_each(|(place, &dot, icon)| {
            let name = seen.names.get(place).filter(|_| named);
            icon.name(scene, &art.dots, dot, name.map(String::as_str))
        })
    }

    pub fn objects(&mut self, scene: &Scene<'_>, art: &Art, objects: &[Object]) -> Reply<()> {
        let field = self.field;
        self.objects.list(
            scene,
            objects.iter().map(|one| (one.id, one.mark, one.at)),
            |id, &mark| {
                let picture = art.marks[mark as usize];
                scene.spawn(field.into(), picture, &format!("object{id}"))
            },
        )?;
        self.settle(scene)
    }

    /// Puts the ground, and everyone on it, where the game had them last.
    fn settle(&self, scene: &Scene<'_>) -> Reply<()> {
        let Some(Laid { ground, .. }) = &self.laid else {
            return Ok(());
        };
        let origin = match self.stand {
            Stand::Centred(middle) => middle,
            Stand::Still => ground.corner,
        };
        let corner = ground.corner - origin;
        scene.place(self.ground, corner.x, corner.y)?;
        self.players
            .settle(scene, |spot| ground.pixel(spot) - origin)?;
        self.objects.settle(scene, |spot| {
            let at = ground.pixel(spot) - origin;
            match self.stand {
                Stand::Centred(_) => at.kept_inside(),
                Stand::Still => at,
            }
        })
    }

    /// Nobody and nothing on it, as a match finds it. The ground stays.
    pub fn clear(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.players.clear(scene)?;
        self.objects.clear(scene)
    }
}
