//! Artifact Hunt's artefact at a glance: one circle with the orb in it, up
//! to three lines under it, and right of the match's time the seconds to
//! the next respawn wave.
#![forbid(unsafe_code)]
use super::line::{self, Line};
use super::{Art, LARGER, Now, ORB, RADIUS, RING, circle, stand};
use crate::native::glyphs::{self, ARTEFACT};
use crate::native::hud::frame::Texts;
use crate::native::hud::ids::Team;
use crate::native::hud::modes::hunt::{After, Artefact, Hunt, Stage};
use crate::native::hud::modes::values::{Millis, Seconds, Span};
use crate::ui::{Canvas, Item, Label, Pen, Scene};
use ui_model::Reply;

/// What the circle shows.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Circle {
    /// There is no artefact in the world.
    Nowhere,
    /// The part that is left of its life there.
    Lying(f64),
    /// Its carrier's team has this colour.
    Carried(u32),
}

impl Circle {
    fn of(artefact: Artefact, own: Team) -> Self {
        match artefact {
            Artefact::Nowhere => Self::Nowhere,
            Artefact::Lying { life, .. } => Self::Lying(life.part_left()),
            Artefact::Carried { team, .. } => Self::Carried(glyphs::colour(Some(team), Some(own))),
        }
    }

    fn draw(self, pen: &mut Pen<'_>) {
        let nobody = glyphs::colour::<Team>(None, None);
        match self {
            Self::Nowhere => {
                circle(pen, nobody, 0.5, 0.);
                glyphs::dim_orb(pen, ORB);
            }
            Self::Lying(left) => {
                circle(pen, nobody, 0.9, left);
                glyphs::orb(pen, ORB);
            }
            Self::Carried(colour) => {
                circle(pen, colour, 0.9, 0.);
                glyphs::orb(pen, ORB);
            }
        }
    }
}

/// The line right under the circle.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Caption {
    /// Until an artefact on the ground is gone.
    Left(Seconds),
    /// The viewed player has it.
    Carrying,
}

impl Caption {
    fn of(artefact: Artefact) -> Option<Self> {
        match artefact {
            Artefact::Lying { life, .. } if life.whole() > Millis::default() => {
                Some(Self::Left(life.left().seconds_up()))
            }
            Artefact::Carried { viewed: true, .. } => Some(Self::Carrying),
            Artefact::Nowhere | Artefact::Lying { .. } | Artefact::Carried { .. } => None,
        }
    }

    fn colour(self) -> u32 {
        match self {
            Self::Left(_) => 0xFFFFFF,
            Self::Carrying => ARTEFACT,
        }
    }

    fn words(self, texts: &Texts) -> String {
        match self {
            Self::Left(left) => left.short(),
            Self::Carrying => texts.get("st_srp_hud_artefact_hunt_carrying").into_owned(),
        }
    }
}

/// A round's own countdown: what it counts to and its time.
fn round(stage: Stage) -> Option<(&'static str, Span)> {
    match stage {
        Stage::Delivered {
            left,
            after: After::Round | After::SuddenDeath,
        } => Some(("st_round_restart_in", left)),
        Stage::Countdown { left, .. } => Some(("st_final_countdown", left)),
        Stage::BeforeStart
        | Stage::Hunt { .. }
        | Stage::Delivered {
            after: After::MatchEnd,
            ..
        }
        | Stage::Fade { .. }
        | Stage::Over => None,
    }
}

/// The seconds to the next respawn wave, on the line of the match's time.
struct Wave {
    label: Label,
    shown: bool,
}

impl Wave {
    fn new(scene: &Scene<'_>, row: Item, art: &Art) -> Reply<Self> {
        Ok(Self {
            label: line::text(scene, row, &art.time.clone().sized(20.), "wave")?,
            shown: false,
        })
    }

    fn draw(
        &mut self,
        scene: &Scene<'_>,
        left: Option<Millis>,
        time_end: Option<(f64, f64)>,
    ) -> Reply<()> {
        let now = left.zip(time_end);
        if self.shown != now.is_some() {
            self.shown = now.is_some();
            scene.show(self.label, self.shown)?;
        }
        let Some((left, (right, line))) = now else {
            return Ok(());
        };
        scene.rewrite(self.label, &left.seconds_up().get().to_string())?;
        /// Over the letters in a text's box.
        const GUTTER: f64 = 2.;
        let top = line - GUTTER - scene.ascent(self.label)?;
        stand(scene, self.label, (right + 3., top)).map(drop)
    }
}

pub(super) struct HuntRow {
    node: Item,
    shown: bool,
    wave: Wave,
    circle: Canvas,
    /// What the circle was last drawn from.
    drawn: Option<Circle>,
    larger: bool,
    sudden_death: Line,
    caption: Line,
    round: Line,
    foot: f64,
}

impl HuntRow {
    /// Hidden until the match starts.
    pub fn new(scene: &Scene<'_>, node: Item, art: &Art) -> Reply<Self> {
        let wave = Wave::new(scene, node, art)?;
        let circle = scene.canvas(node, "circle")?;
        let small = art.time.clone().sized(16.);
        let warning = small.clone().coloured(0xFFB52E);
        scene.show(node, false)?;
        Ok(Self {
            node,
            shown: false,
            wave,
            circle,
            drawn: None,
            larger: false,
            sudden_death: Line::new(scene, node, &warning, "sudden_death")?,
            caption: Line::new(scene, node, &small, "caption")?,
            round: Line::new(scene, node, &art.countdown.clone().sized(18.), "round")?,
            foot: RADIUS + RING,
        })
    }

    /// As it is now: every time in it runs.
    pub fn draw(&mut self, scene: &Scene<'_>, told: Option<&Hunt>, now: &Now<'_>) -> Reply<()> {
        let told = told.map(|hunt| (hunt, hunt.stage(now.at)));
        let told = told.filter(|(_, stage)| *stage != Stage::BeforeStart);
        if self.shown != told.is_some() {
            self.shown = told.is_some();
            scene.show(self.node, self.shown)?;
        }
        let Some((hunt, stage)) = told else {
            return Ok(());
        };
        let artefact = if let Stage::Hunt { artefact, .. } = stage {
            artefact
        } else {
            Artefact::Nowhere
        };
        self.wave.draw(scene, hunt.wave(now.at), now.time_end)?;
        self.draw_circle(
            scene,
            Circle::of(artefact, hunt.own()),
            hunt.viewer_carries(),
        )?;

        let edge = (RADIUS + RING) * if self.larger { LARGER } else { 1. };
        let sudden_death = if hunt.names_sudden_death() {
            now.texts.get("st_srp_hud_artefact_hunt_sudden_death")
        } else {
            "".into()
        };
        let first = self
            .sudden_death
            .say(scene, &sudden_death, (0., edge + 2.))?;
        let y = first.unwrap_or(edge + 2.);
        let caption = Caption::of(artefact);
        let words = caption.map(|caption| caption.words(now.texts));
        let second = self
            .caption
            .say(scene, &words.unwrap_or_default(), (0., y))?;
        let y = second.unwrap_or(y);
        if let Some(caption) = caption
            && scene.text_color(self.caption.label())? != caption.colour()
        {
            scene.set_text_color(self.caption.label(), caption.colour())?;
        }
        let round = round(stage).map(|(to, left)| {
            let left = left.left().seconds_up().long();
            format!("{} {left}", now.texts.get(to))
        });
        let last = self
            .round
            .say(scene, &round.unwrap_or_default(), (0., y + 2.))?;
        // Each line is under the one before it.
        self.foot = last.or(second).or(first).unwrap_or(edge);
        Ok(())
    }

    fn draw_circle(&mut self, scene: &Scene<'_>, now: Circle, larger: bool) -> Reply<()> {
        if self.larger != larger {
            self.larger = larger;
            scene.scale(self.circle, if larger { LARGER } else { 1. })?;
        }
        if self.drawn.replace(now) != Some(now) {
            scene.draw(self.circle, |pen| now.draw(pen))?;
        }
        Ok(())
    }

    pub fn foot(&self) -> f64 {
        self.foot
    }
}
