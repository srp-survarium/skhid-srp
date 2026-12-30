//! The HUD in a match.
//!
//! Written so far: the game's calls into it (`message.rs` and each part's
//! own), the frame the parts are built into (`frame.rs`), the state of the
//! match's mode (`modes.rs`), the match bar with the modes' rows under it
//! (`modes/bar.rs`), the modes' notices and the black between rounds
//! (`modes/notices.rs`), the corner
//! shades, the fps line, the two maps, the player's body, stamina and hits,
//! the ammunition, the quick slots, the crosshair with its marker and a held
//! key's charge, the effects over the scene with the death view, the kill
//! feed, the use prompt, the warning, the performance readout, the tasks and
//! the Tab list.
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
mod modes;
mod player;
mod prompt;
mod quick_slots;
mod read;
mod readout;
mod request;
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
use crate::native::game::Sound;
use crate::ui::{Scene, Screen, Told};
use crosshair::Crosshair;
use effects::Effects;
use feed::Feed;
use frame::{Frame, Interface, Look};
use maps::Maps;
use message::Message;
use modes::{Effect, Event, Modes, Part, bar::MatchBar, forced::Faction, notices::Notices};
use player::Player;
use prompt::Prompt;
use quick_slots::QuickSlots;
use readout::Readout;
use request::Request;
use shades::Shades;
use status::Status;
use tab_list::TabList;
use tasks::Tasks;
use ui_model::{Fault, Reply};
use unwritten::Unwritten;
use warning::Warning;

/// How many parts are still missing. Players cannot get the screen before
/// this is 0 (`ui/native.rs`).
pub(crate) const MISSING: usize = Unwritten::ALL.len();

/// A part's place in the frame, its handles and its state are its own. Two
/// parts meet only here, where a message is for both.
pub(crate) struct Hud {
    frame: Frame,
    shades: Shades,
    status: Status,
    crosshair: Crosshair,
    effects: Effects,
    /// The match's mode. Several parts draw from it.
    modes: Modes,
    bar: MatchBar,
    notices: Notices,
    maps: Maps,
    player: Player,
    ammunition: weapon::Panel,
    feed: Feed,
    prompt: Prompt,
    warning: Warning,
    readout: Readout,
    quick_slots: QuickSlots,
    tasks: Tasks,
    tab_list: TabList,
}

pub(crate) fn open(scene: &Scene<'_>) -> Reply<Box<dyn Screen>> {
    let mut frame = Frame::new(scene)?;
    let tab = tab_list::Art::new(scene, &frame)?;
    let player = Player::new(scene, &frame)?;
    let hud = Hud {
        shades: Shades::new(scene, &frame)?,
        status: Status::new(scene, &frame)?,
        crosshair: Crosshair::new(scene, &frame)?,
        effects: Effects::new(scene, &frame)?,
        modes: Modes::new(),
        bar: MatchBar::new(scene, &frame)?,
        notices: Notices::new(scene, &frame)?,
        maps: Maps::new(scene, &mut frame, tab.map)?,
        ammunition: weapon::Panel::new(scene, player.block())?,
        feed: Feed::new(scene, &mut frame)?,
        prompt: Prompt::new(scene, &frame)?,
        warning: Warning::new(scene, &frame)?,
        readout: Readout::new(scene, &frame)?,
        tasks: Tasks::new(scene, &frame)?,
        tab_list: TabList::new(scene, tab.teams)?,
        player,
        quick_slots: QuickSlots::new(scene, &frame)?,
        frame,
    };
    // The slots were empty when the frame hung them.
    hud.frame.reflow(scene)?;
    Ok(Box::new(hud))
}

impl Hud {
    fn change(&mut self, scene: &Scene<'_>, next: Interface) -> Reply<()> {
        let bar = self.frame.interface().bar();
        self.frame.change(scene, next)?;
        if next.bar() != bar {
            self.draw_mode(scene, Part::Bar)?;
        }
        Unwritten::HeldParts.take(next.holds_chat())
    }

    fn look(&mut self, scene: &Scene<'_>, look: Look) -> Reply<()> {
        self.change(scene, self.frame.interface().look(look))
    }

    /// The modes' state changes here alone, and all that follows from it
    /// happens here.
    fn step(&mut self, scene: &Scene<'_>, event: Event) -> Reply<()> {
        for effect in self.modes.step(event, scene.moment())? {
            match effect {
                Effect::Draw(part) => self.draw_mode(scene, part)?,
                Effect::LayOut => self.bar.lay_out(scene, &mut self.frame, &self.modes)?,
                Effect::Force(forced) => {
                    self.change(scene, self.frame.interface().force(forced))?;
                }
                Effect::FreezeSound => {
                    self.ask(scene, Request::Play(Sound::Frozen))?;
                }
            }
        }
        Ok(())
    }

    /// A mode changed what a part shows. The part reads it from the modes'
    /// state.
    fn draw_mode(&mut self, scene: &Scene<'_>, part: Part) -> Reply<()> {
        let modes = &self.modes;
        match part {
            Part::All => {
                for part in Part::EACH {
                    self.draw_mode(scene, part)?;
                }
                // Without teams the chat has no team's tab.
                Unwritten::Chat.take(self.modes.mode().map(modes::Mode::solo))
            }
            Part::Bar => self.bar.draw(scene, &mut self.frame, modes),
            Part::Times => {
                self.bar.tell(scene, &mut self.frame, modes)?;
                self.effects.respawn(scene, &modes.times().respawn)
            }
            Part::Row => self.bar.draw_row(scene, &self.frame, modes),
            Part::Marks => self.maps.mark(scene, modes),
            Part::TabList => {
                self.tab_list.mode(scene, modes)?;
                Unwritten::ModeTabList.take((modes.mode(), modes.forced()))
            }
            Part::Prompt => {
                let line = modes::notices::line(self.frame.texts(), modes);
                self.prompt.mode(scene, &self.frame, line)
            }
            Part::Black => self.notices.darken(scene, modes),
            Part::Notice => self
                .notices
                .explain(scene, &mut self.frame, modes, &self.bar),
            Part::Said => self.notices.say(scene, &mut self.frame, modes),
            Part::FreezeMessage => self.notices.say_freeze(scene, &mut self.frame, modes),
        }
    }

    /// Asks the game, and applies what it tells the HUD meanwhile.
    fn ask(&mut self, scene: &Scene<'_>, request: Request) -> Reply<()> {
        scene
            .ask(request.name(), &request.arguments())
            .hear(|told| self.told(scene, told).map(drop))
    }

    fn told(&mut self, scene: &Scene<'_>, told: Told<'_>) -> Reply<Value> {
        let message = match told {
            Told::Call(path, args) => Message::parse(path, args)?,
            Told::Set(path, value) => Message::parse_field(path, value)?,
        };
        self.handle(scene, message)
    }

    fn handle(&mut self, scene: &Scene<'_>, message: Message) -> Reply<Value> {
        match message {
            Message::Frame(message) => return self.whole(scene, message),
            Message::Status(message) => self.status.handle(scene, message)?,
            Message::Player(message) => self.player.handle(scene, message)?,
            Message::Weapon(message) => {
                self.ammunition.handle(scene, &message.ammunition)?;
                self.crosshair.aim(scene, message.aim)?;
            }
            Message::Crosshair(crosshair::Message::Charge(charge)) => {
                // A charge is on the cell of what the key will use, or round
                // the crosshair when the quick slots do not have that cell.
                let charge = charge.placed(|cell| self.quick_slots.has(cell));
                self.quick_slots.charge(scene, charge)?;
                self.crosshair
                    .handle(scene, crosshair::Message::Charge(charge))?;
            }
            Message::Crosshair(message) => self.crosshair.handle(scene, message)?,
            Message::Effects(message) => self.effects.handle(scene, message)?,
            Message::QuickSlots(message) => {
                self.quick_slots.handle(scene, &self.frame, message)?;
            }
            Message::Maps(message) => {
                if let maps::Message::Own(own) = message {
                    // The marks of hits turn with the player.
                    self.player.turn(scene, own.turn)?;
                }
                self.maps
                    .handle(scene, &mut self.frame, &self.modes, message)?;
            }
            Message::TabList(message) => {
                match &message {
                    tab_list::Message::Show(shown) => {
                        self.look(scene, Look::List(*shown))?;
                        self.maps.open(scene, &self.modes, *shown)?;
                        Unwritten::RowMenu.take(*shown)?;
                    }
                    // Both maps name their players by these.
                    tab_list::Message::Players(players) => self.maps.players(scene, players)?,
                    _ => {}
                }
                self.tab_list.handle(scene, message)?;
            }
            Message::RowMenu(message) => Unwritten::RowMenu.take(message)?,
            Message::Speakers(message) => Unwritten::Speakers.take(message)?,
            Message::Kits(message) => {
                match &message {
                    kits::Message::Show(shown) => {
                        self.look(scene, Look::Kits(*shown))?;
                        // An offer waits under the kits.
                        self.prompt.draw(scene, &self.frame)?;
                    }
                    kits::Message::Kits(kits) => {
                        let own = kits.first().and_then(|kit| Faction::of_kit(&kit.name));
                        self.step(scene, Event::Own(own))?;
                    }
                    _ => {}
                }
                Unwritten::Kits.take(message)?;
            }
            Message::Chat(chat::Message::AskTab) => return Unwritten::Chat.ask(),
            Message::Chat(message) => {
                if let chat::Message::Focus(typing) = message {
                    self.look(scene, Look::Typing(typing))?;
                    // An offer waits while a line is typed.
                    self.prompt.draw(scene, &self.frame)?;
                }
                Unwritten::Chat.take(message)?;
            }
            Message::Feed(message) => self.feed.handle(scene, &message)?,
            Message::Prompt(message) => self.prompt.handle(scene, &self.frame, message)?,
            Message::Warning(message) => self.warning.handle(scene, &self.frame, &message)?,
            Message::Readout(message) => self.readout.handle(scene, &self.frame, message)?,
            Message::Tasks(message) => {
                self.tasks.handle(scene, &message)?;
                if matches!(message, tasks::Message::Tasks(_)) {
                    // The feed hangs under them from then on, also under none.
                    let below = self.tasks.below(scene, &self.frame)?;
                    Feed::hang(scene, &mut self.frame, below)?;
                    self.frame.reflow(scene)?;
                }
            }
            Message::Modes(message) => self.step(scene, Event::Told(message))?,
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
                self.step(scene, Event::Texts)?;
                // What is on the screen is written again.
                self.draw_mode(scene, Part::Prompt)?;
                self.draw_mode(scene, Part::Times)?;
                self.draw_mode(scene, Part::Notice)?;
            }
            frame::Message::Key { hidden } => self.change(scene, interface.key(hidden))?,
            frame::Message::AskHidden => return Ok(interface.hidden().into()),
            frame::Message::Options(options) => {
                self.crosshair.set(scene, options)?;
                self.tab_list.options(scene, options, &self.modes)?;
                self.maps.options(scene, &options)?;
            }
            frame::Message::OwnName(name) => {
                Unwritten::Chat.take(&name)?;
                self.tab_list.own_name(scene, name)?;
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
        self.change(scene, self.frame.interface().new_match())?;
        self.maps.new_match(scene, &self.modes)?;
        self.crosshair.new_match(scene)?;
        self.effects.new_match(scene)?;
        self.feed.new_match(scene)?;
        self.prompt.new_match(scene, &self.frame)?;
        self.warning.new_match(scene)?;
        self.quick_slots.new_match(scene)?;
        self.step(scene, Event::Reset)
    }
}

impl Screen for Hud {
    fn call(&mut self, scene: &Scene<'_>, path: &str, args: &[Value]) -> Reply<Value> {
        self.told(scene, Told::Call(path, args))
    }

    fn set(&mut self, scene: &Scene<'_>, path: &str, value: &Value) -> Reply<()> {
        self.told(scene, Told::Set(path, value)).map(drop)
    }

    fn resize(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.frame.resize(scene)?;
        self.shades.resize(scene, &self.frame)?;
        self.effects.resize(scene)?;
        self.notices.resize(scene)?;
        self.draw_mode(scene, Part::Bar)
    }

    fn frame(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.step(scene, Event::Frame)?;
        self.bar.frame(scene, &self.frame, &self.modes)?;
        self.notices
            .frame(scene, &mut self.frame, &self.modes, &self.bar)?;
        self.ammunition.frame(scene)?;
        self.quick_slots.frame(scene)?;
        self.crosshair.frame(scene)?;
        self.effects.frame(scene)?;
        self.feed.frame(scene)?;
        self.warning.frame(scene)
    }

    fn tick(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.status.tick(scene)?;
        self.player.tick(scene)?;
        self.crosshair.tick(scene)?;
        self.warning.tick(scene)
    }
}

#[cfg(test)]
mod tests;
