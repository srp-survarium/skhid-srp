//! Adapt room controls and the ranking callback to the per-window controller.
//! Claim a click before changing any widgets: even an in-process answer can
//! arrive while the call to the game is still on the stack.
#![forbid(unsafe_code)]
use super::*;
use ui_model::rooms::{
    self as protocol, Action, Command, Creation, Event, Join, Key, Need, Offer, Origin, Page, Pin,
    PinReceipt, Poll, Report, Seat,
};

pub(super) fn key(u: &dyn Ui, room: Value) -> Reply<Key> {
    Key::new(u.int(u.get(room, "key")?) as u32).ok_or(Fault::Argument)
}

pub(super) fn ask(u: &dyn Ui, window: Value, first: u32, count: u32) -> Reply {
    u.controller(window)?
        .rooms()?
        .schedule
        .sent(first, u.elapsed());
    send(u, first, count)
}

fn send(u: &dyn Ui, first: u32, count: u32) -> Reply {
    u.send(
        u.class("survarium.rooms.RoomsWire")?,
        "send",
        &[Number(first.into()), Number(count.into())],
    )
}

pub(super) fn press(u: &dyn Ui, window: Value, event: Event, button: Option<Value>) -> Reply {
    let owner = u.controller(window)?;
    let requests = owner.rooms()?;
    let choosing = requests.suggestion().is_some();
    let action = requests.dispatch(event, u.elapsed());
    match action {
        Action::Send(first) => {
            if let Some(target) = button {
                u.set(target, "enabled", Flag(false))?;
            }
            u.set(window, "_code", Number(0.0))?;
            if matches!(event, Event::Play(_) | Event::Command(Command::Play))
                && !u.truth(u.get(window, "_shown")?)
            {
                u.send(window, "show", &[Flag(true)])?;
            } else if choosing {
                u.send(window, "render", &[])?;
            }
            u.send(window, "applyPlay", &[])?;
            ask(u, window, first, 1)?;
        }
        Action::Show(_) => {
            u.send(window, "applyPlay", &[])?;
            if u.truth(u.get(window, "_shown")?) {
                u.send(window, "render", &[])?;
            } else {
                u.send(window, "show", &[Flag(true)])?;
            }
            u.send(window, "enterOfferModal", &[])?;
        }
        Action::Close => {
            u.send(window, "show", &[Flag(false)])?;
        }
        Action::Refresh => {
            u.send(window, "applyPlay", &[])?;
            u.send(window, "render", &[])?;
        }
        Action::Ignore => {}
        Action::Create | Action::Created(_) => return Err(Fault::Argument),
    }
    Ok(Undefined)
}

pub(super) fn cancel(u: &dyn Ui, window: Value) -> Reply {
    let owner = u.controller(window)?;
    let requests = owner.rooms()?;
    requests.schedule.clear_click();
    if requests.dispatch(Event::Cancel, u.elapsed()) == Action::Refresh {
        u.send(window, "applyPlay", &[])?;
    }
    Ok(Undefined)
}

pub(super) fn select(u: &dyn Ui, list: Value, new_key: Value) -> Reply {
    if !u.equals(u.get(list, "_selKey")?, new_key) {
        cancel(u, u.get(list, "win")?)?;
        // A redraw otherwise restores the old field into the next row.
        clear_pin(u, list)?;
        u.set(list, "_selKey", new_key)?;
    }
    Ok(Undefined)
}

pub(super) fn clear_pin(u: &dyn Ui, list: Value) -> Reply {
    u.set(list, "_pinText", u.text(""))?;
    let input = u.get(list, "_joinPin")?;
    if !input.missing() {
        u.set(input, "text", u.text(""))?;
    }
    Ok(Undefined)
}

pub(super) fn join(u: &dyn Ui, list: Value, room: Value, button: Option<Value>) -> Reply {
    if room.missing() {
        return Ok(Undefined);
    }
    let win = u.get(list, "win")?;
    if u.truth(u.send(list, "queuedFor", &[room])?) {
        return press(u, win, Event::Command(Command::LeaveQueue), button);
    }
    if !u.truth(u.send(list, "joins", &[room])?)
        || !u.truth(u.send(
            u.class("survarium.player.LocalPlayerProfile")?,
            "mayEnter",
            &[u.get(room, "max")?],
        )?)
    {
        return Ok(Undefined);
    }
    let pin = if u.truth(u.send(
        u.class("survarium.constants.RoomKind")?,
        "hasPin",
        &[u.get(room, "kind")?],
    )?) {
        let field = u.get(list, "_joinPin")?;
        let typed = if field.missing() {
            u.get(list, "_pinText")?
        } else {
            u.get(field, "text")?
        };
        let Some(pin) = Pin::parse(&u.label(typed)) else {
            return u.send(win, "pinRefused", &[]);
        };
        Some(pin)
    } else {
        None
    };
    let seat = if u.truth(u.get(room, "rosterFull")?)
        || u.int(u.get(room, "players")?) >= u.int(u.get(room, "size")?).saturating_mul(2)
    {
        Seat::Queue
    } else {
        Seat::Join
    };
    press(
        u,
        win,
        Event::Join(Join {
            key: key(u, room)?,
            seat,
            pin,
        }),
        button,
    )
}

pub(super) fn create(u: &dyn Ui, view: Value, button: Value, typed: Value, text: Value) -> Reply {
    let win = u.get(view, "win")?;
    let form = u
        .send(view, "kept", &[typed])?
        .id()
        .ok_or(Fault::Argument)?;
    let plan = if u.get(button, "data")? == Flag(true) {
        Creation::Start(form)
    } else {
        Creation::Open(form)
    };
    if u.controller(win)?
        .rooms()?
        .dispatch(Event::Create(plan), u.elapsed())
        == Action::Create
    {
        u.set(button, "enabled", Flag(false))?;
        u.set(win, "_code", Number(0.0))?;
        u.send(u.class("survarium.rooms.RoomsWire")?, "sendCreate", &[text])?;
    }
    Ok(Undefined)
}

pub(super) fn play(u: &dyn Ui, win: Value, _: &[Value]) -> Reply {
    let event = if !u.get(win, "_room")?.missing() || u.int(u.get(win, "_queueKey")?) != 0 {
        Event::Command(Command::Play)
    } else if u.truth(u.get(win, "_shown")?) {
        Event::Play(Origin::Browsing)
    } else {
        Event::Play(Origin::OpenedByPlay)
    };
    press(u, win, event, None)
}

pub(super) fn reply(u: &dyn Ui, win: Value, place: u32, row: &str) -> Reply {
    if let Some(event) = Offer::parse(place, row)
        .map(Event::Offer)
        .or_else(|| PinReceipt::parse(place, row).map(Event::Acknowledged))
    {
        return press(u, win, event, None);
    }
    Ok(Undefined)
}

/// R/N are authoritative snapshots, even after Back. Settle the relevant
/// request before rendering. A plain poll cannot consume a join or its PIN.
pub(super) fn settle(u: &dyn Ui, win: Value, report: Report) -> Reply<Action> {
    let owner = u.controller(win)?;
    let requests = owner.rooms()?;
    requests.schedule.received_state();
    let action = requests.dispatch(Event::State(report), u.elapsed());
    if let Action::Created(form) = action {
        u.set(win, "_form", Object(form.form()))?;
    }
    Ok(action)
}

pub(super) fn members(u: &dyn Ui, win: Value, args: &[Value]) -> Reply {
    let room = if u.get(win, "_view")? == u.text("room") {
        u.get(win, "_room")?
    } else {
        u.send(u.get(win, "listView")?, "chosenRoom", &[])?
    };
    if !room.missing() {
        let key = key(u, room)?;
        let force = u.truth(Value::arg(args, 0));
        if u.controller(win)?
            .rooms()?
            .schedule
            .request_members(key, u.elapsed(), force)
        {
            send(u, protocol::MEMBERS + key.get(), 1)?;
        }
    }
    Ok(Undefined)
}

pub(super) fn timer(u: &dyn Ui, win: Value, _: &[Value]) -> Reply {
    press(u, win, Event::Tick, None)?;
    let owner = u.controller(win)?;
    let requests = owner.rooms()?;
    let page = if !u.truth(u.get(win, "_shown")?) {
        Page::Hidden
    } else {
        match &*u.label(u.get(win, "_view")?) {
            "room" => Page::Room,
            "list" => Page::List,
            _ => Page::Create,
        }
    };
    if !requests.waiting_for_pin() {
        let following = !u.get(win, "_room")?.missing() || u.int(u.get(win, "_queueKey")?) != 0;
        let need = if !u.truth(u.send(win, "poolIn", &[])?) {
            Need::Pool
        } else if u.truth(u.get(win, "_formWanted")?) {
            Need::Form
        } else {
            Need::Ready
        };
        match requests.schedule.next(u.elapsed(), page, following, need) {
            Some(Poll::Pool) => return u.send(win, "askPool", &[]),
            Some(Poll::Form) => return u.send(win, "askForm", &[]),
            Some(Poll::State) => {
                ask(u, win, protocol::STATE, 1)?;
            }
            Some(Poll::List) => {
                u.send(win, "askList", &[])?;
            }
            None => {}
        }
        if matches!(page, Page::List | Page::Room) {
            members(u, win, &[])?;
        }
    }
    u.send(win, "tabLabel", &[])?;
    if page == Page::Room {
        u.send(u.get(win, "roomView")?, "banner", &[])?;
    }
    Ok(Undefined)
}
