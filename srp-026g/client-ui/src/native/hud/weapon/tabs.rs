//! A tab for each kind of ammunition, the first at the right: a plate
//! with the kind's icon, and the chosen one open with its name.
#![forbid(unsafe_code)]
use super::Kind;
use crate::ui::{Clip, Label, Scene, Symbol};
use std::time::Duration;
use ui_model::{Fault, Reply};

/// All that moves of a tab, in its own units.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Shape {
    plate: (f64, f64),
    icon: (f64, f64),
    icon_scale: f64,
    name: (f64, f64),
    name_width: f64,
    name_alpha: f64,
}

impl Shape {
    const SHUT: Self = Self {
        plate: (15., 23.),
        icon: (5., 3.),
        icon_scale: 0.8,
        ..Self::NARROW
    };

    /// As high as an open one and as narrow as a shut one: on the way
    /// from either to the other.
    const NARROW: Self = Self {
        plate: (15., 28.),
        icon: (5., 4.),
        icon_scale: 1.,
        name: (5., 1.),
        name_width: 5.,
        name_alpha: 0.,
    };

    fn open(text_width: f64) -> Self {
        let width = open_width(text_width);
        Self {
            plate: (width, 28.),
            icon: (width - 18., 4.),
            icon_scale: 1.,
            name: (10., 1.),
            name_width: text_width + 5.,
            name_alpha: 1.,
        }
    }

    fn towards(self, to: Self, share: f64) -> Self {
        let on = |from: f64, to: f64| (to - from) * share + from;
        let both = |from: (f64, f64), to: (f64, f64)| (on(from.0, to.0), on(from.1, to.1));
        Self {
            plate: both(self.plate, to.plate),
            icon: both(self.icon, to.icon),
            icon_scale: on(self.icon_scale, to.icon_scale),
            name: both(self.name, to.name),
            name_width: on(self.name_width, to.name_width),
            name_alpha: on(self.name_alpha, to.name_alpha),
        }
    }
}

/// An open tab's width, in whole units.
fn open_width(text_width: f64) -> f64 {
    (text_width + 37.).trunc()
}

/// Fast at first, slow at its end.
fn ease_out(share: f64) -> f64 {
    let rest = 1. - share;
    1. - rest * rest
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Leg {
    to: Shape,
    lasts: Duration,
}

/// A tab on its way, from what was drawn when the leg began. So a tab
/// told otherwise half way turns round where it is.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Motion {
    from: Shape,
    began: Duration,
    leg: Leg,
    then: Option<Leg>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    Shut,
    Open,
}

struct Tab {
    node: Clip,
    plate: Clip,
    icon: Clip,
    name: Label,
    text: String,
    state: State,
    motion: Option<Motion>,
}

impl Tab {
    const FIRST: Duration = Duration::from_millis(200);
    const SECOND: Duration = Duration::from_millis(300);

    fn new(scene: &Scene<'_>, panel: Clip, art: Symbol, y: f64) -> Reply<Self> {
        let node = scene.spawn(panel.into(), art, "tab")?;
        let part = |name| scene.clip(node, name).ok_or(Fault::Artwork);
        let tab = Self {
            node,
            plate: part("background")?,
            icon: part("ammoTypeIcon")?,
            // The art has two fields of this name in one place. The other
            // stays blank.
            name: scene.label(node, "textField").ok_or(Fault::Artwork)?,
            text: String::new(),
            state: State::Shut,
            motion: None,
        };
        scene.stop(tab.icon)?;
        scene.fade(tab.name, 0.)?;
        scene.place_y(node, y)?;
        Ok(tab)
    }

    fn set(&mut self, scene: &Scene<'_>, kind: &Kind, state: State, now: Duration) -> Reply<()> {
        let renamed = self.text != kind.name;
        if renamed {
            self.text.clone_from(&kind.name);
            scene.set_text(self.name, &kind.name)?;
        }
        scene.stop_at(self.icon, kind.icon as usize)?;
        let changed = self.state != state;
        self.state = state;
        let (first, second) = match state {
            // Another name opens it anew, at its own width.
            State::Open if changed || renamed => {
                let open = Shape::open(scene.text_width(self.name)?);
                ((Shape::NARROW, Self::FIRST), (open, Self::SECOND))
            }
            State::Shut if changed => ((Shape::NARROW, Self::SECOND), (Shape::SHUT, Self::FIRST)),
            State::Open | State::Shut => return Ok(()),
        };
        let leg = |(to, lasts)| Leg { to, lasts };
        self.motion = Some(Motion {
            from: self.drawn(scene)?,
            began: now,
            leg: leg(first),
            then: Some(leg(second)),
        });
        Ok(())
    }

    fn drawn(&self, scene: &Scene<'_>) -> Reply<Shape> {
        Ok(Shape {
            plate: scene.size(self.plate),
            icon: scene.position(self.icon)?,
            icon_scale: scene.scale_now(self.icon)?.0,
            name: scene.position(self.name)?,
            name_width: scene.size(self.name).0,
            name_alpha: scene.alpha(self.name)?,
        })
    }

    fn draw(&self, scene: &Scene<'_>, shape: Shape) -> Reply<()> {
        scene.set_width(self.plate, shape.plate.0)?;
        scene.set_height(self.plate, shape.plate.1)?;
        scene.scale(self.icon, shape.icon_scale)?;
        scene.place(self.icon, shape.icon.0, shape.icon.1)?;
        scene.set_field_width(self.name, shape.name_width)?;
        scene.place(self.name, shape.name.0, shape.name.1)?;
        scene.fade(self.name, shape.name_alpha)
    }

    fn frame(&mut self, scene: &Scene<'_>, now: Duration) -> Reply<()> {
        while let Some(motion) = self.motion {
            let Motion { leg, began, .. } = motion;
            let gone = now.saturating_sub(began);
            if gone < leg.lasts {
                let share = ease_out(gone.as_secs_f64() / leg.lasts.as_secs_f64());
                return self.draw(scene, motion.from.towards(leg.to, share));
            }
            self.draw(scene, motion.from.towards(leg.to, 1.))?;
            self.motion = match motion.then {
                Some(leg) => Some(Motion {
                    from: self.drawn(scene)?,
                    began: began + motion.leg.lasts,
                    leg,
                    then: None,
                }),
                None => None,
            };
        }
        Ok(())
    }
}

pub(super) struct Tabs {
    panel: Clip,
    art: Symbol,
    y: f64,
    /// By the place of their kinds.
    tabs: Vec<Tab>,
    /// The clock at the movie's last frame. A motion counts from there, so
    /// it is under way in the first frame after the game's word.
    frame: Duration,
}

impl Tabs {
    /// The right edge of the first.
    const RIGHT: f64 = 234.;
    const GAP: f64 = 2.;

    pub fn new(scene: &Scene<'_>, panel: Clip, y: f64) -> Reply<Self> {
        let mut tabs = Self {
            panel,
            art: scene.symbol("ResAmmo")?,
            y,
            tabs: Vec::new(),
            frame: scene.now(),
        };
        // The art of a tab is looked at now, not at the first weapon.
        tabs.fit(scene, 1)?;
        tabs.fit(scene, 0)?;
        Ok(tabs)
    }

    /// Those that stay keep their shapes for the next weapon. A new one is
    /// drawn over them, the first over all.
    fn fit(&mut self, scene: &Scene<'_>, count: usize) -> Reply<()> {
        while self.tabs.len() > count {
            if let Some(tab) = self.tabs.pop() {
                scene.remove(tab.node)?;
            }
        }
        let mut new = (self.tabs.len()..count)
            .map(|_| Tab::new(scene, self.panel, self.art, self.y))
            .collect::<Reply<Vec<_>>>()?;
        new.reverse();
        self.tabs.append(&mut new);
        Ok(())
    }

    pub fn set(&mut self, scene: &Scene<'_>, kinds: &[Kind], chosen: usize) -> Reply<()> {
        self.fit(scene, kinds.len())?;
        for (at, (tab, kind)) in self.tabs.iter_mut().zip(kinds).enumerate() {
            let state = if at == chosen {
                State::Open
            } else {
                State::Shut
            };
            tab.set(scene, kind, state, self.frame)?;
        }
        // By their widths now: they move on only at the game's next word,
        // which comes with each step of the crosshair.
        let mut taken = 0.;
        for tab in &self.tabs {
            let width = scene.size(tab.node).0;
            scene.place_x(tab.node, Self::RIGHT - taken - width)?;
            taken = (taken + width + Self::GAP).trunc();
        }
        Ok(())
    }

    /// Where the fire mode stands: left of the tabs with the longest open.
    pub fn room_left(&self, scene: &Scene<'_>) -> Reply<f64> {
        let mut widest = 0f64;
        for tab in &self.tabs {
            widest = widest.max(open_width(scene.text_width(tab.name)?));
        }
        let tabs = self.tabs.len() as f64 * 15. + widest - 15.;
        Ok((204. - tabs).min(115.))
    }

    pub fn frame(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.frame = scene.now();
        for tab in &mut self.tabs {
            tab.frame(scene, self.frame)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shape_ends_where_it_was_sent() {
        let open = Shape::open(60.45);
        assert_eq!(open.plate, (97., 28.));
        assert_eq!(open.icon, (79., 4.));
        let half = Shape::NARROW.towards(open, ease_out(0.5));
        assert_eq!(half.plate, (15. + 82. * 0.75, 28.));
        assert_eq!(half.name_alpha, 0.75);
        assert_eq!(Shape::NARROW.towards(open, ease_out(0.)), Shape::NARROW);
        assert_eq!(Shape::SHUT.towards(open, 1.).plate, open.plate);
    }
}
