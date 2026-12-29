//! Range launch and its one cancellable lobby message. The controller
//! decides when to call the game. A class binding keeps the interval and
//! the dialog reachable for as long as they remain on this view.

use super::*;
use ui_model::range::{Action, Answer, Event, PAGE, Request};

pub const RANGE_LAUNCH: Panel = Panel {
    name: "survarium.range.RangeLaunch",
    base: "Object",
    interfaces: &[],
    shared: &[
        Field("_interval", Kind::Any),
        Field("_dialog", Kind::Reference),
        Method("ownedText", owned_text),
        Method("canGo", can_go),
        Read("running", running),
        Read("shownText", shown_text),
        Method("start", start),
        Method("tick", tick),
        Method("take", take),
        Method("answer", answer),
        Method("lobbyGone", lobby_gone),
        Method("takeResults", take_results),
    ],
    instance: &[],
    start: None,
    create: None,
};

fn owned_text(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
    let weapon = u.int(Value::arg(args, 0)) as u32;
    let item = u.int(Value::arg(args, 1)) as u32;
    Ok(u.text(&format!("SR1;{weapon};{item}")))
}

fn can_go(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
    if u.lobby()?.range.running() {
        return Ok(Flag(false));
    }
    let rooms = u.get(u.class("survarium.rooms.RoomsWindow")?, "me")?;
    let unavailable = (!rooms.missing() && u.truth(u.send(rooms, "marked", &[])?))
        || u.truth(u.get(u.class("MainScene")?, "activeMatchMaking")?)
        || u.truth(u.get(u.class("survarium.controls.PlayerInfo")?, "isInSquad")?);
    Ok(Flag(!unavailable))
}

fn running(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
    Ok(Flag(u.lobby()?.range.running()))
}

fn shown_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    let dialog = u.get(this, "_dialog")?;
    if dialog.missing() {
        return Ok(Null);
    }
    u.path(dialog, &["data", "text"])
}

fn start(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    let text = u.label(Value::arg(args, 0));
    let Some(request) = Request::parse(&text) else {
        return Ok(Flag(false));
    };
    dispatch(u, this, Event::Start(request))
}

fn ask(u: &dyn Ui, this: Value, request: Request<'_>) -> Reply<()> {
    // The timer and the box have to be installed before the game can
    // synchronously stop the launch or send a refusal.
    let setup = || -> Reply {
        present(u, this, Notice::Preparing)?;
        let interval = u.builtin(Builtin::Interval, &[u.bind(this, tick), Number(1000.)])?;
        u.set(this, "_interval", interval)?;
        game(u, &[u.text("find_players"), u.text(request.text())])
    };
    if let Err(fault) = setup() {
        dispatch(u, this, Event::Cancel)?;
        return Err(fault);
    }
    Ok(())
}

fn tick(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    dispatch(u, this, Event::Tick)
}

fn take(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    let rows = Value::arg(args, 0);
    if rows.missing() {
        return Ok(Flag(false));
    }
    let first = u.at(rows, Number(0.))?;
    if first.missing() || u.number(u.get(first, "place")?) != f64::from(PAGE) {
        return Ok(Flag(false));
    }
    answer(u, this, &[u.get(first, "nickname")?])?;
    Ok(Flag(true))
}

fn answer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    if let Some(reply) = Answer::parse(&u.label(Value::arg(args, 0))) {
        dispatch(u, this, Event::Reply(reply))?;
    }
    Ok(Undefined)
}

fn lobby_gone(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    dispatch(u, this, Event::LobbyGone)
}

fn take_results(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    dispatch(u, this, Event::Results)
}

fn dispatch(u: &dyn Ui, this: Value, event: Event<'_>) -> Reply {
    let action = u.lobby()?.range.dispatch(event, u.elapsed());
    match action {
        Action::Ignore => {}
        Action::Poll => {
            game(
                u,
                &[
                    u.text("request_players_range"),
                    Number(PAGE.into()),
                    Number(1.),
                ],
            )?;
        }
        Action::OpenLink => {
            game(u, &[u.text("video_tutorial_link_clicked")])?;
        }
        Action::Close | Action::TakeResults => {
            stop_timer(u, this)?;
            drop_dialog(u, this)?;
        }
        Action::Explain(key) => {
            stop_timer(u, this)?;
            present(u, this, Notice::Explanation(key))?;
        }
        Action::Ask(request) => ask(u, this, request)?,
    }
    Ok(match event {
        Event::Start(_) => Flag(matches!(action, Action::Ask(_))),
        Event::Results => Flag(action == Action::TakeResults),
        _ => Undefined,
    })
}

fn game(u: &dyn Ui, args: &[Value]) -> Reply {
    u.send(u.class("ExternalInterface")?, "call", args)
}

fn stop_timer(u: &dyn Ui, this: Value) -> Reply<()> {
    let interval = u.get(this, "_interval")?;
    if !interval.missing() {
        u.set(this, "_interval", Null)?;
        u.builtin(Builtin::CancelInterval, &[interval])?;
    }
    Ok(())
}

fn cancel(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    // The button is already closing this dialog. Never close another
    // one in response to its own exit animation.
    u.set(this, "_dialog", Null)?;
    dispatch(u, this, Event::Cancel)
}

enum Notice {
    Preparing,
    Explanation(&'static str),
}

fn present(u: &dyn Ui, this: Value, notice: Notice) -> Reply<()> {
    drop_dialog(u, this)?;
    let language = u.class("survarium.data.LocalizationData")?;
    let translate = |key| u.send(language, "getName", &[u.text(key)]);
    let (text, close) = match notice {
        Notice::Preparing => (translate("st_srp_range_preparing")?, Null),
        Notice::Explanation(key) => (translate(key)?, translate("close")?),
    };
    let dismiss = u.bind(this, cancel);
    let data = u.record(&[
        ("text", text),
        ("label_cancel", close),
        ("onYes", dismiss),
        ("onNo", dismiss),
    ]);
    let message = u.send(
        u.class("survarium.controls.Message")?,
        "showMessage",
        &[u.text("apply"), data, Flag(true)],
    )?;
    if message.missing() {
        return Ok(());
    }
    u.set(
        this,
        "_dialog",
        u.record(&[("message", message), ("data", data)]),
    )?;
    u.send(message, "validateNow", &[])?;
    let ok = u.get(message, "btnAccept")?;
    let cancel = u.get(message, "btnCancel")?;
    let background = u.get(message, "background")?;
    if !ok.missing() && !cancel.missing() && !background.missing() {
        u.set(ok, "visible", Flag(false))?;
        u.set(ok, "enabled", Flag(false))?;
        let width = |target| u.get(target, "width").map(|v| u.number(v));
        let x = u.number(u.get(background, "x")?) + (width(background)? - width(cancel)?) / 2.;
        u.set(cancel, "x", Number(x.trunc()))?;
    }
    Ok(())
}

fn drop_dialog(u: &dyn Ui, this: Value) -> Reply<()> {
    let dialog = u.get(this, "_dialog")?;
    if !dialog.missing() {
        u.set(this, "_dialog", Null)?;
        let data = u.get(dialog, "data")?;
        u.set(data, "onYes", Null)?;
        u.set(data, "onNo", Null)?;
        let id = u.send(u.get(dialog, "message")?, "getMessageId", &[])?;
        u.send(
            u.class("survarium.controls.Message")?,
            "close",
            &[id, Flag(true)],
        )?;
    }
    Ok(())
}
