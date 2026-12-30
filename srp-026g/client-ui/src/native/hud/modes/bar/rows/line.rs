//! A line of text in a row.
#![forbid(unsafe_code)]
use super::stand;
use crate::ui::{Glow, Item, Label, Letters, Scene};
use ui_model::Reply;

pub(in super::super) const DARK_EDGE: Glow = Glow {
    rgb: 0,
    alpha: 0.9,
    blur: 3.,
    strength: 3.,
};

/// A text held by its middle, hidden while it says nothing.
pub(super) struct Line {
    label: Label,
    /// Where it ends, while it shows.
    foot: Option<f64>,
}

/// A hidden text with a dark edge.
pub(super) fn text(scene: &Scene<'_>, parent: Item, letters: &Letters, name: &str) -> Reply<Label> {
    let label = scene.caption(parent, letters, name)?;
    scene.center_text(label)?;
    scene.surround(label, DARK_EDGE)?;
    scene.show(label, false)?;
    Ok(label)
}

impl Line {
    pub fn new(scene: &Scene<'_>, parent: Item, letters: &Letters, name: &str) -> Reply<Self> {
        Ok(Self {
            label: text(scene, parent, letters, name)?,
            foot: None,
        })
    }

    pub fn label(&self) -> Label {
        self.label
    }

    pub fn remove(self, scene: &Scene<'_>) -> Reply<()> {
        scene.remove(self.label)
    }

    /// With the middle of its upper edge here. Says where it ends.
    pub fn say(&mut self, scene: &Scene<'_>, text: &str, (x, y): (f64, f64)) -> Reply<Option<f64>> {
        let says = !text.is_empty();
        if says != self.foot.is_some() {
            scene.show(self.label, says)?;
        }
        scene.rewrite(self.label, text)?;
        self.foot = if says {
            let (width, height) = scene.size(self.label);
            let (_, top) = stand(scene, self.label, (x - width / 2., y))?;
            Some(top + height)
        } else {
            None
        };
        Ok(self.foot)
    }
}
