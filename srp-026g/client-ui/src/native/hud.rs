//! The HUD in a match.
//!
//! Written so far: the game's calls into it (`message.rs` and each part's
//! own), the frame the parts are built into (`frame.rs`), the corner shades,
//! the fps line, the player's body, stamina and hits, and the ammunition.
//! The rest is listed in `unwritten.rs`, and players see the converted
//! panels until that list is empty.
#![forbid(unsafe_code)]
#![allow(
    dead_code,
    unused_imports,
    reason = "the frame and the messages are ahead of their parts"
)]

mod chat;
mod crosshair;
mod effects;
mod feed;
mod frame;
mod ids;
mod kits;
mod maps;
mod message;
mod player;
mod prompt;
mod quick_slots;
mod read;
mod readout;
mod row_menu;
mod shades;
mod speakers;
mod status;
mod tab_list;
mod tasks;
mod unwritten;
mod warning;
mod weapon;

use crate::Value;
use crate::ui::{Scene, Screen};
use frame::{Frame, Look};
use message::Message;
use player::Player;
use shades::Shades;
use status::Status;
use ui_model::{Fault, Reply};
use unwritten::Unwritten;

/// How many parts are still missing. Players cannot get the screen before
/// this is 0 (`ui/native.rs`).
pub(crate) const MISSING: usize = Unwritten::ALL.len();

/// A part's place in the frame, its handles and its state are its own. Two
/// parts meet only here, where a message is for both.
pub(crate) struct Hud {
    frame: Frame,
    shades: Shades,
    status: Status,
    player: Player,
    ammunition: weapon::Panel,
}

pub(crate) fn open(scene: &Scene<'_>) -> Reply<Box<dyn Screen>> {
    let frame = Frame::new(scene)?;
    let player = Player::new(scene, &frame)?;
    let hud = Hud {
        shades: Shades::new(scene, &frame)?,
        status: Status::new(scene, &frame)?,
        ammunition: weapon::Panel::new(scene, player.block())?,
        player,
        frame,
    };
    // The slots were empty when the frame hung them.
    hud.frame.reflow(scene)?;
    Ok(Box::new(hud))
}

impl Hud {
    fn look(&mut self, scene: &Scene<'_>, look: Look) -> Reply<()> {
        self.frame.change(scene, self.frame.interface().look(look))
    }

    fn handle(&mut self, scene: &Scene<'_>, message: Message) -> Reply<Value> {
        match message {
            Message::Frame(message) => return self.whole(scene, message),
            Message::Status(message) => self.status.handle(scene, message)?,
            Message::Player(message) => self.player.handle(scene, message)?,
            Message::Weapon(message) => {
                self.ammunition.handle(scene, &message.ammunition)?;
                Unwritten::Crosshair.take(message.aim)?;
            }
            Message::Crosshair(message) => {
                if let crosshair::Message::Charge(charge) = message {
                    Unwritten::QuickSlots.take(charge)?;
                }
                Unwritten::Crosshair.take(message)?;
            }
            Message::Effects(message) => Unwritten::Effects.take(message)?,
            Message::QuickSlots(message) => Unwritten::QuickSlots.take(message)?,
            Message::Maps(message) => {
                if let maps::Message::Own(own) = message {
                    // The marks of hits turn with the player.
                    self.player.turn(scene, own.turn)?;
                }
                Unwritten::Maps.take(message)?;
            }
            Message::TabList(message) => {
                match &message {
                    tab_list::Message::Show(shown) => {
                        self.look(scene, Look::List(*shown))?;
                        Unwritten::RowMenu.take(*shown)?;
                    }
                    // Both maps name their players by these.
                    tab_list::Message::Players(players) => Unwritten::Maps.take(players)?,
                    _ => {}
                }
                Unwritten::TabList.take(message)?;
            }
            Message::RowMenu(message) => Unwritten::RowMenu.take(message)?,
            Message::Speakers(message) => Unwritten::Speakers.take(message)?,
            Message::Kits(message) => {
                if let kits::Message::Show(shown) = message {
                    self.look(scene, Look::Kits(shown))?;
                    // An offer waits under the kits.
                    Unwritten::Prompt.take(shown)?;
                }
                Unwritten::Kits.take(message)?;
            }
            Message::Chat(chat::Message::AskTab) => return Unwritten::Chat.ask(),
            Message::Chat(message) => {
                if let chat::Message::Focus(typing) = message {
                    self.look(scene, Look::Typing(typing))?;
                    // An offer waits while a line is typed.
                    Unwritten::Prompt.take(typing)?;
                }
                Unwritten::Chat.take(message)?;
            }
            Message::Feed(message) => Unwritten::Feed.take(message)?,
            Message::Prompt(message) => Unwritten::Prompt.take(message)?,
            Message::Warning(message) => Unwritten::Warning.take(message)?,
            Message::Readout(message) => Unwritten::Readout.take(message)?,
            Message::Tasks(message) => Unwritten::Tasks.take(message)?,
        }
        Ok(Value::Undefined)
    }

    /// The calls about the whole interface.
    fn whole(&mut self, scene: &Scene<'_>, message: frame::Message) -> Reply<Value> {
        let interface = self.frame.interface();
        match message {
            frame::Message::NewMatch => self.new_match(scene)?,
            frame::Message::Texts(texts) => {
                self.frame.install(texts);
                // What is on the screen is written again.
                Unwritten::Prompt.take(self.frame.texts())?;
            }
            frame::Message::Key { hidden } => self.frame.change(scene, interface.key(hidden))?,
            frame::Message::AskHidden => return Ok(interface.hidden().into()),
            frame::Message::Options(options) => {
                Unwritten::Crosshair.take(options)?;
                Unwritten::TabList.take(options)?;
                Unwritten::Maps.take(options)?;
            }
            frame::Message::OwnName(name) => {
                Unwritten::Chat.take(&name)?;
                Unwritten::TabList.take(&name)?;
            }
            frame::Message::Unseen => {}
        }
        Ok(Value::Undefined)
    }

    /// Every part as a match finds it: a part with a match's state gets its
    /// `new_match` here. What the game sends only once stays: the texts, the
    /// settings, the items, the fps line.
    fn new_match(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.player.new_match(scene)?;
        self.ammunition.new_match(scene)?;
        self.frame.change(scene, self.frame.interface().new_match())
    }
}

impl Screen for Hud {
    fn call(&mut self, scene: &Scene<'_>, path: &str, args: &[Value]) -> Reply<Value> {
        self.handle(scene, Message::parse(path, args)?)
    }

    fn set(&mut self, scene: &Scene<'_>, path: &str, value: &Value) -> Reply<()> {
        self.handle(scene, Message::parse_field(path, value)?)
            .map(drop)
    }

    fn resize(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.frame.resize(scene)?;
        self.shades.resize(scene, &self.frame)
    }

    fn frame(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.status.frame(scene)?;
        self.player.frame(scene)?;
        self.ammunition.frame(scene)
    }

    fn tick(&mut self, _: &Scene<'_>) -> Reply<()> {
        Ok(())
    }
}
