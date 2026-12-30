//! The frame every part of the HUD is built into: the layers and their
//! order, the size of the HUD's unit, where each part hangs, what shows
//! while the interface is hidden or held by a mode, and the texts.
#![forbid(unsafe_code)]

mod interface;
mod layout;
mod slots;
mod texts;

pub(super) use interface::{Bar, Forced, Interface, Look};
pub(super) use layout::{Hang, Metrics};
pub(super) use slots::{Layer, Slot};
pub(super) use texts::Texts;

use super::read::{Row, bit, exactly, flag, list, text, uint};
use crate::Value;
pub(super) use crate::native::layout::Align;
use crate::ui::{Area, Item, Scene};
use ui_model::{Fault, Reply};

/// Which hits the crosshair marks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum HitMarkers {
    All,
    Kills,
    None,
}

/// The settings the HUD knows of. Several parts read them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Options {
    pub hit_markers: HitMarkers,
    pub scores_hidden: bool,
    pub crosshair_hidden: bool,
    /// Names on the Tab map without Alt. Alt hides them then.
    pub map_names: bool,
    pub minimap_names: bool,
}

/// The calls about the whole interface.
#[derive(Clone, PartialEq, Debug)]
pub(super) enum Message {
    /// A match starts, each in a HUD of its own. A late join tells it again
    /// once the match's world came.
    NewMatch,
    Texts(Texts),
    /// The key that hides the interface.
    Key {
        hidden: bool,
    },
    /// Asked on that key: whether the interface is hidden.
    AskHidden,
    Options(Options),
    /// The player's own name, for the chat and the Tab list.
    OwnName(String),
    /// A call the game makes and the HUD has nothing to show for: the
    /// match's old tutorial, the names of a panel that never shows.
    Unseen,
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "reset" => exactly(args).map(|[]| Self::NewMatch),
            "set_localization_data" => {
                let [texts] = exactly(args)?;
                let Value::Object(texts) = texts else {
                    return Err(Fault::Argument);
                };
                let texts = texts
                    .iter()
                    .map(|(key, value)| Ok((key.clone(), text(value)?)))
                    .collect::<Reply<_>>()?;
                Ok(Self::Texts(Texts::new(texts)))
            }
            "hide_interface" => {
                let [hidden] = exactly(args)?;
                flag(hidden).map(|hidden| Self::Key { hidden })
            }
            "interface_hidden" => exactly(args).map(|[]| Self::AskHidden),
            "srp_hud_options" => {
                let [markers, scores, crosshair, map, minimap] = exactly(args)?;
                Ok(Self::Options(Options {
                    hit_markers: match uint(markers)? {
                        0 => HitMarkers::All,
                        1 => HitMarkers::Kills,
                        2 => HitMarkers::None,
                        _ => return Err(Fault::Argument),
                    },
                    scores_hidden: bit(scores)?,
                    crosshair_hidden: bit(crosshair)?,
                    map_names: bit(map)?,
                    minimap_names: bit(minimap)?,
                }))
            }
            "set_local_player" => {
                let [name] = exactly(args)?;
                text(name).map(Self::OwnName)
            }
            "show_tutorial_slide" => {
                let [shown, slide] = exactly(args)?;
                flag(shown)?;
                uint(slide)?;
                Ok(Self::Unseen)
            }
            "damage_fill_names" => {
                let [names] = exactly(args)?;
                list(names, |row| {
                    let row = Row::of(row)?;
                    uint(row.get("index")?)?;
                    text(row.get("name")?)
                })?;
                Ok(Self::Unseen)
            }
            _ => Err(Fault::UnknownMethod),
        }
    }
}

#[derive(Clone, Copy)]
struct Place {
    group: Item,
    hang: Hang,
}

/// A part draws into its slot's group. The frame places, orders and hides
/// the groups, so no part does any of that for itself.
pub(super) struct Frame {
    metrics: Metrics,
    interface: Interface,
    texts: Texts,
    /// The interface's layer: its scale is the HUD's unit.
    units: Item,
    slots: [Place; Slot::ALL.len()],
}

impl Frame {
    pub fn new(scene: &Scene<'_>) -> Reply<Self> {
        let root = scene.root();
        let behind = scene.group(root, "behind")?;
        let units = scene.group(root, "interface")?;
        let over = scene.group(root, "over")?;
        scene.measure_art_in(units);
        let place = |slot: Slot| {
            let layer = match slot.layer() {
                Layer::Behind => behind,
                Layer::Interface => units,
                Layer::Over => over,
            };
            Ok(Place {
                group: scene.group(layer, slot.name())?,
                hang: slot.hangs(),
            })
        };
        let mut slots = Vec::with_capacity(Slot::ALL.len());
        for slot in Slot::ALL {
            slots.push(place(slot)?);
        }
        let slots = slots.try_into().map_err(|_| Fault::Limit)?;
        let mut frame = Self {
            metrics: Metrics::of(scene.window_size()),
            interface: Interface::default(),
            texts: Texts::default(),
            units,
            slots,
        };
        frame.resize(scene)?;
        frame.change(scene, frame.interface)?;
        Ok(frame)
    }

    /// The group a part draws in, in the unit of the slot's layer.
    pub fn slot(&self, slot: Slot) -> Item {
        self.slots[slot as usize].group
    }

    pub fn metrics(&self) -> Metrics {
        self.metrics
    }

    /// The middle of the screen from its left edge, in HUD units, as
    /// rounded as the scale the interface is drawn at.
    pub fn middle(&self, scene: &Scene<'_>) -> f64 {
        scene.window_centre(self.units).x
    }

    /// A node's box on the screen in HUD units, hidden or not.
    pub fn area(&self, scene: &Scene<'_>, node: impl Into<Item>) -> Area {
        scene.area_in(node, self.units)
    }

    pub fn interface(&self) -> Interface {
        self.interface
    }

    pub fn texts(&self) -> &Texts {
        &self.texts
    }

    pub fn install(&mut self, texts: Texts) {
        self.texts = texts;
    }

    /// The screen's size changed: the unit, then every slot.
    pub fn resize(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.metrics = Metrics::of(scene.window_size());
        scene.scale(self.units, self.metrics.scale)?;
        self.reflow(scene)
    }

    /// Hangs every slot again by the box it has now. A box that grows
    /// stays where it is until then: a part asks for this where its own
    /// change should move it.
    pub fn reflow(&self, scene: &Scene<'_>) -> Reply<()> {
        Slot::ALL
            .into_iter()
            .try_for_each(|slot| self.place(scene, slot))
    }

    /// Hangs a slot otherwise than its table says.
    pub fn hang(&mut self, scene: &Scene<'_>, slot: Slot, hang: Hang) -> Reply<()> {
        self.slots[slot as usize].hang = hang;
        self.place(scene, slot)
    }

    fn place(&self, scene: &Scene<'_>, slot: Slot) -> Reply<()> {
        let Place { group, hang } = self.slots[slot as usize];
        let room = match slot.layer() {
            Layer::Interface => self.metrics.units(),
            Layer::Behind | Layer::Over => self.metrics.screen,
        };
        let pose = hang.pose(self.metrics, room, scene.size(group));
        scene.stretch(group, pose.scale)?;
        scene.place(group, pose.at.0, pose.at.1)
    }

    /// Over every other part of the slot's layer from now on, as the
    /// warning and the short messages come over the kits.
    pub fn raise(&self, scene: &Scene<'_>, slot: Slot) -> Reply<()> {
        scene.raise(self.slot(slot))
    }

    /// The interface's next state, and everything shown by it.
    pub fn change(&mut self, scene: &Scene<'_>, next: Interface) -> Reply<()> {
        self.interface = next;
        Slot::ALL
            .into_iter()
            .try_for_each(|slot| scene.show(self.slot(slot), next.shows(slot)))
    }
}
