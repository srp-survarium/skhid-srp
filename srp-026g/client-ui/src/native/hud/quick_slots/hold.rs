//! The charge of a held key on the cell of what it will use: a frame inside
//! the cell and a bar that fills along its top.
#![forbid(unsafe_code)]
use crate::native::hud::crosshair::{Charge, Spot, charge::Fill};
use crate::native::hud::ids::Cell;
use crate::ui::{Area, Canvas, Item, Scene};
use ui_model::Reply;

/// Where it was told to be. It stays there while it flashes, also when the
/// key took the last thing out of the cell.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Lit {
    area: Area,
    fill: Fill,
}

pub(super) struct Hold {
    canvas: Canvas,
    lit: Option<Lit>,
}

impl Hold {
    pub fn new(scene: &Scene<'_>, list: Item) -> Reply<Self> {
        Ok(Self {
            canvas: scene.canvas(list, "hold")?,
            lit: None,
        })
    }

    pub fn tell(
        &mut self,
        scene: &Scene<'_>,
        charge: Charge,
        area: impl Fn(Cell) -> Option<Area>,
    ) -> Reply<()> {
        let here = match charge {
            Charge::Filling { at, .. } | Charge::Fired { at } => match at {
                Spot::Cell(cell) => area(cell),
                Spot::Crosshair => None,
            },
            Charge::None => None,
        };
        let next = match (here, self.lit) {
            (Some(area), lit) => Some(Lit {
                area,
                fill: lit.map_or(Fill::None, |lit| lit.fill).told(charge),
            }),
            (None, lit) => lit.map(|lit| Lit {
                fill: lit.fill.told(Charge::None),
                ..lit
            }),
        };
        self.turn(scene, next)
    }

    pub fn frame(&mut self, scene: &Scene<'_>) -> Reply<()> {
        let next = self.lit.map(|lit| Lit {
            fill: lit.fill.frame(),
            ..lit
        });
        self.turn(scene, next)
    }

    pub fn end(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.turn(scene, None)
    }

    fn turn(&mut self, scene: &Scene<'_>, next: Option<Lit>) -> Reply<()> {
        let look = |lit: Option<Lit>| lit.and_then(|lit| Some((lit.area, lit.fill.look()?)));
        let shown = look(next);
        if shown != look(self.lit) {
            scene.draw(self.canvas, |pen| {
                let Some((area, look)) = shown else {
                    return;
                };
                pen.stroke(2., look.rgb, look.strength);
                pen.rect(inside(area, 1.));
                pen.no_stroke();
                pen.fill(look.rgb, look.strength);
                let bar = inside(area, 2.);
                pen.rect(Area {
                    width: bar.width * look.part,
                    height: 3.,
                    ..bar
                });
                pen.end_fill();
            })?;
        }
        self.lit = shown.and(next);
        Ok(())
    }
}

fn inside(area: Area, by: f64) -> Area {
    Area {
        x: area.x + by,
        y: area.y + by,
        width: area.width - 2. * by,
        height: area.height - 2. * by,
    }
}
