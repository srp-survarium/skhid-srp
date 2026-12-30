//! Settings shared by the HUD, graphics and controls tabs. A checkbox
//! represents one switch. Crosshair visibility and static aiming are
//! distinct game options behind one list.
use super::*;
use ui_model::choice::{Action, Event, Markers};

const GAMEPLAY: Value = Number(1.);
const NAME_CROSS: Name = "srp_hide_crosshair";
const NAME_HITS: Name = "srp_hide_hit_markers";
const MENU_WIDTH: Value = Number(184.);

pub const CHECK: Panel = Panel {
    name: Controller::CHECK,
    base: "Object",
    interfaces: &[],
    shared: &[
        Field("GAMEPLAY_FRAME", Kind::Int),
        Field("CONTROLS_FRAME", Kind::Int),
    ],
    instance: &[
        Field("box", Kind::Reference),
        Field("name", Kind::String),
        Field("content", Kind::Reference),
        Field("frame", Kind::Int),
        Method("place", place_check),
        Method("answer", answer_check),
        Read("pending", pending_switch),
        Method("save", save_check),
        Method("revert", revert_check),
        Read("ready", ready),
        Read("savedOn", saved_on),
    ],
    start: Some(start_check),
    create: Some(build_check),
};

pub const CROSSHAIR: Panel = Panel {
    name: Controller::CROSSHAIR,
    base: "Object",
    interfaces: &[],
    shared: &[Field("NAME", Kind::String)],
    instance: &[
        Field("menu", Kind::Reference),
        Field("content", Kind::Reference),
        Field("stock", Kind::Reference),
        Method("texts", texts),
        Method("place", place_crosshair),
        Method("answer", answer_crosshair),
        Method("pick", pick_crosshair),
        Read("pending", pending_switch),
        Method("save", save_crosshair),
        Method("revert", revert_crosshair),
        Method("onStock", on_stock),
    ],
    start: Some(start_crosshair),
    create: Some(build_crosshair),
};

pub const HIT_MARKERS: Panel = Panel {
    name: Controller::MARKERS,
    base: "Object",
    interfaces: &[],
    shared: &[Field("NAME", Kind::String)],
    instance: &[
        Field("menu", Kind::Reference),
        Field("content", Kind::Reference),
        Method("place", place_markers),
        Method("answer", answer_markers),
        Read("pending", pending_markers),
        Method("save", save_markers),
        Method("revert", revert_markers),
    ],
    start: Some(start_markers),
    create: Some(build_markers),
};

fn start_check(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    u.set(this, "GAMEPLAY_FRAME", GAMEPLAY)?;
    u.set(this, "CONTROLS_FRAME", Number(2.))?;
    Ok(Undefined)
}

fn start_crosshair(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    u.set(this, "NAME", u.text(NAME_CROSS))?;
    Ok(Undefined)
}

fn start_markers(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    u.set(this, "NAME", u.text(NAME_HITS))?;
    Ok(Undefined)
}

fn to_front(u: &dyn Ui, content: Value, child: Value) -> Reply<()> {
    let count = u.int(u.get(content, "numChildren")?);
    u.send(
        content,
        "setChildIndex",
        &[child, Number(f64::from(count - 1))],
    )?;
    Ok(())
}

fn on_gameplay(u: &dyn Ui, content: Value) -> Reply<bool> {
    Ok(u.get(content, "currentFrame")? == GAMEPLAY)
}

fn toggle(value: &str) -> Option<bool> {
    match value {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
    }
}

fn encoded(u: &dyn Ui, on: bool) -> Value {
    u.text(if on { "1" } else { "0" })
}

fn pending_switch(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    Ok(Flag(u.controller(this)?.switch()?.pending()))
}

fn ready(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    Ok(Flag(u.controller(this)?.switch()?.saved().is_some()))
}

fn saved_on(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    Ok(Flag(u.controller(this)?.switch()?.saved() == Some(true)))
}

fn build_check(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    u.base_init(this, "Object", &[])?;
    let [content, name, x, y, tail @ ..] = args else {
        return Err(Fault::Argument);
    };
    u.set(this, "content", *content)?;
    u.set(this, "name", *name)?;
    u.set(this, "frame", tail.first().copied().unwrap_or(GAMEPLAY))?;
    let button = u.construct(u.class("CheckBoxSkinned")?, &[])?;
    u.set(this, "box", button)?;
    u.set(button, "name", u.text(&format!("_{}", u.label(*name))))?;
    u.set(button, "autoSize", u.text("none"))?;
    u.set(button, "enableInitCallback", Flag(false))?;
    u.set(button, "focusable", Flag(true))?;
    u.set(button, "selected", Flag(false))?;
    u.set(button, "x", *x)?;
    u.set(button, "y", *y)?;
    u.set(button, "alpha", Number(1.))?;
    u.set(button, "visible", Flag(false))?;
    u.send(
        button,
        "addEventListener",
        &[u.text("select"), u.bind(this, select_check)],
    )?;
    u.send(*content, "addChild", &[button])?;
    Ok(Undefined)
}

fn select_check(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    let on = u.truth(u.path(this, &["box", "selected"])?);
    u.controller(this)?.switch()?.dispatch(Event::Pick(on));
    Ok(Undefined)
}

fn check_tab(u: &dyn Ui, this: Value) -> Reply<bool> {
    Ok(u.path(this, &["content", "currentFrame"])? == u.get(this, "frame")?)
}

fn place_check(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    let button = u.get(this, "box")?;
    to_front(u, u.get(this, "content")?, button)?;
    let active = check_tab(u, this)?;
    u.set(
        button,
        "visible",
        Flag(active && u.controller(this)?.switch()?.saved().is_some()),
    )?;
    if active {
        request(u, u.get(this, "name")?, Null)?;
    }
    Ok(Undefined)
}

pub(super) fn request(u: &dyn Ui, name: Value, value: Value) -> Reply<()> {
    u.send(u.class("SrpExe")?, "call", &[name, value])?;
    Ok(())
}

fn answer_check(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    let values = u.elements(Value::arg(args, 0))?;
    let [label, value, ..] = values.as_slice() else {
        return Ok(Undefined);
    };
    set_check(u, this, *label, *value)
}

fn set_check(u: &dyn Ui, this: Value, label: Value, value: Value) -> Reply {
    let Some(on) = toggle(&u.label(value)) else {
        return Ok(Undefined);
    };
    let button = u.get(this, "box")?;
    let action = u.controller(this)?.switch()?.dispatch(Event::Answer(on));
    u.set(button, "label", label)?;
    if let Action::Show(pick) = action {
        u.set(button, "selected", Flag(pick))?;
    }
    u.set(button, "visible", Flag(check_tab(u, this)?))?;
    Ok(Undefined)
}

fn save_check(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    if let Action::Write(on) = u.controller(this)?.switch()?.dispatch(Event::Save) {
        request(u, u.get(this, "name")?, encoded(u, on))?;
    }
    Ok(Undefined)
}

fn revert_check(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    if let Action::Show(on) = u.controller(this)?.switch()?.dispatch(Event::Revert) {
        u.set(u.get(this, "box")?, "selected", Flag(on))?;
    }
    Ok(Undefined)
}

fn menu(u: &dyn Ui, this: Value, content: Value, name: Name, direction: Name) -> Reply {
    u.set(this, "content", content)?;
    let list = u.construct(u.class("DropdownMenuSkinned")?, &[])?;
    u.set(this, "menu", list)?;
    for (field, text) in [
        ("name", name),
        ("autoSize", "none"),
        ("dropdown", "OptionScrollingList"),
        ("itemRenderer", "OptionsListRenderer"),
        ("menuDirection", direction),
        ("menuWrapping", "normal"),
        ("scrollBar", ""),
    ] {
        u.set(list, field, u.text(text))?;
    }
    u.set(list, "menuMargin", Number(0.))?;
    u.set(list, "menuRowsFixed", Flag(false))?;
    u.set(list, "menuWidth", MENU_WIDTH)?;
    u.set(list, "focusable", Flag(true))?;
    u.set(list, "width", MENU_WIDTH)?;
    u.set(list, "alpha", Number(1.))?;
    u.set(list, "visible", Flag(false))?;
    u.send(content, "addChild", &[list])?;
    Ok(list)
}

fn rows(u: &dyn Ui, list: Value, choices: &[Value]) -> Reply<()> {
    let provider = u.construct(
        u.class("scaleform.clik.data.DataProvider")?,
        &[u.list(choices)],
    )?;
    u.set(list, "dataProvider", provider)?;
    u.set(list, "menuRowCount", Number(choices.len() as f64))?;
    Ok(())
}

fn build_markers(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    u.base_init(this, "Object", &[])?;
    let list = menu(u, this, Value::arg(args, 0), "_srp_hit_markers", "down")?;
    // Only the open dropdown dispatches this event. Rebinding its data
    // while closed must never become a player edit.
    u.send(
        list,
        "addEventListener",
        &[u.text("listIndexChange"), u.bind(this, pick_markers)],
    )?;
    Ok(Undefined)
}

fn place_markers(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    let content = u.get(this, "content")?;
    let list = u.get(this, "menu")?;
    to_front(u, content, list)?;
    let active = on_gameplay(u, content)?;
    u.set(
        list,
        "visible",
        Flag(active && u.controller(this)?.markers()?.saved().is_some()),
    )?;
    if active {
        request(u, u.text(NAME_HITS), Null)?;
    }
    Ok(Undefined)
}

fn pick_markers(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    let index = u.int(u.path(this, &["menu", "selectedIndex"])?);
    if let Some(pick) = Markers::from_index(index) {
        u.controller(this)?.markers()?.dispatch(Event::Pick(pick));
    }
    Ok(Undefined)
}

fn answer_markers(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    let values = u.elements(Value::arg(args, 0))?;
    let [_, index, _, all, kill, hidden, ..] = values.as_slice() else {
        return Ok(Undefined);
    };
    let Some(value) = Markers::parse(&u.label(*index)) else {
        return Ok(Undefined);
    };
    let list = u.get(this, "menu")?;
    let action = u
        .controller(this)?
        .markers()?
        .dispatch(Event::Answer(value));
    rows(u, list, &[*all, *kill, *hidden])?;
    if let Action::Show(pick) = action {
        u.set(list, "selectedIndex", Number(pick.index().into()))?;
    }
    u.set(
        list,
        "visible",
        Flag(on_gameplay(u, u.get(this, "content")?)?),
    )?;
    Ok(Undefined)
}

fn pending_markers(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    Ok(Flag(u.controller(this)?.markers()?.pending()))
}

fn save_markers(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    if let Action::Write(pick) = u.controller(this)?.markers()?.dispatch(Event::Save) {
        request(u, u.text(NAME_HITS), u.text(pick.argument()))?;
    }
    Ok(Undefined)
}

fn revert_markers(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    if let Action::Show(pick) = u.controller(this)?.markers()?.dispatch(Event::Revert) {
        u.set(
            u.get(this, "menu")?,
            "selectedIndex",
            Number(pick.index().into()),
        )?;
    }
    Ok(Undefined)
}

fn build_crosshair(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    u.base_init(this, "Object", &[])?;
    menu(u, this, Value::arg(args, 0), "_srp_crosshair", "down")?;
    Ok(Undefined)
}

fn show_crosshair(u: &dyn Ui, this: Value) -> Reply {
    let list = u.get(this, "menu")?;
    let data = u.get(list, "dataProvider")?;
    let visible = on_gameplay(u, u.get(this, "content")?)?
        && u.controller(this)?.switch()?.saved().is_some()
        && !data.missing()
        && u.int(u.get(data, "length")?) == 3;
    u.set(list, "visible", Flag(visible))?;
    Ok(Undefined)
}

fn texts(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    let choices = args.get(..3).ok_or(Fault::Argument)?;
    rows(u, u.get(this, "menu")?, choices)?;
    show_crosshair(u, this)
}

fn place_crosshair(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    let content = u.get(this, "content")?;
    let button = u.send(content, "getChildByName", &[u.text("_setter_static_cross")])?;
    let old = u.get(this, "stock")?;
    if old != button {
        let listener = [u.text("select"), u.get(this, "onStock")?];
        if !old.missing() {
            u.send(old, "removeEventListener", &listener)?;
        }
        u.set(this, "stock", button)?;
        if !button.missing() {
            u.send(button, "addEventListener", &listener)?;
            u.set(button, "visible", Flag(false))?;
        }
    }
    to_front(u, content, u.get(this, "menu")?)?;
    show_crosshair(u, this)?;
    if on_gameplay(u, content)? {
        request(u, u.text(NAME_CROSS), Null)?;
    }
    Ok(Undefined)
}

const DYNAMIC: Value = Number(0.);
const STATIC: Value = Number(1.);
const HIDDEN: Value = Number(2.);

fn update_crosshair(u: &dyn Ui, this: Value, hidden: bool) -> Reply<()> {
    let stock = u.get(this, "stock")?;
    let selection = if hidden {
        HIDDEN
    } else if !stock.missing() && u.truth(u.get(stock, "selected")?) {
        STATIC
    } else {
        DYNAMIC
    };
    u.set(u.get(this, "menu")?, "selectedIndex", selection)?;
    Ok(())
}

fn answer_crosshair(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    let values = u.elements(Value::arg(args, 0))?;
    let [_, value, ..] = values.as_slice() else {
        return Ok(Undefined);
    };
    let Some(on) = toggle(&u.label(*value)) else {
        return Ok(Undefined);
    };
    if let Action::Show(hidden) = u.controller(this)?.switch()?.dispatch(Event::Answer(on)) {
        update_crosshair(u, this, hidden)?;
    }
    show_crosshair(u, this)
}

fn on_stock(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    if u.path(this, &["menu", "selectedIndex"])? != HIDDEN {
        update_crosshair(u, this, false)?;
    }
    Ok(Undefined)
}

fn pick_crosshair(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    let pick = u.path(this, &["menu", "selectedIndex"])?;
    if pick != DYNAMIC && pick != STATIC && pick != HIDDEN {
        return Ok(Undefined);
    }
    u.controller(this)?
        .switch()?
        .dispatch(Event::Pick(pick == HIDDEN));
    let stock = u.get(this, "stock")?;
    if !stock.missing() && pick != HIDDEN {
        u.set(stock, "selected", Flag(pick == STATIC))?;
    }
    Ok(Undefined)
}

fn save_crosshair(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    if let Action::Write(hidden) = u.controller(this)?.switch()?.dispatch(Event::Save) {
        request(u, u.text(NAME_CROSS), encoded(u, hidden))?;
    }
    Ok(Undefined)
}

fn revert_crosshair(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    if let Action::Show(hidden) = u.controller(this)?.switch()?.dispatch(Event::Revert) {
        update_crosshair(u, this, hidden)?;
    }
    Ok(Undefined)
}
pub const CHECK_GROUP: Panel = Panel {
    name: "SrpCheckGroup",
    base: "Object",
    interfaces: &[],
    shared: &[],
    instance: &[
        Field("heading", Kind::Reference),
        Field("options", Kind::Reference),
        Field("content", Kind::Reference),
        Method("option", option),
        Method("place", place_group),
        Method("answer", answer_group),
        Method("title", title),
        Method("layout", layout_group),
    ],
    start: None,
    create: Some(build_group),
};

fn build_group(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    u.base_init(this, "Object", &[])?;
    let [content, style, names, ..] = args else {
        return Err(Fault::Argument);
    };
    u.set(this, "content", *content)?;
    let heading = text(
        u,
        Undefined,
        &[
            u.get(*style, "defaultTextFormat")?,
            u.get(*style, "width")?,
            u.get(*style, "height")?,
        ],
    )?;
    for prop in ["embedFonts", "filters"] {
        u.set(heading, prop, u.get(*style, prop)?)?;
    }
    u.set(heading, "name", u.text("_srp_check_group"))?;
    u.set(heading, "visible", Flag(false))?;
    u.set(this, "heading", heading)?;
    u.send(*content, "addChild", &[heading])?;
    let class = u.class(Controller::CHECK)?;
    let options = u
        .elements(*names)?
        .into_iter()
        .map(|name| u.construct(class, &[*content, name, Number(0.), Number(0.)]))
        .collect::<Reply<Vec<_>>>()?;
    u.set(this, "options", u.list(&options))?;
    Ok(Undefined)
}

fn option(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    let name = Value::arg(args, 0);
    for button in u.elements(u.get(this, "options")?)? {
        if u.get(button, "name")? == name {
            return Ok(button);
        }
    }
    Ok(Null)
}

fn show_heading(u: &dyn Ui, this: Value) -> Reply {
    let heading = u.get(this, "heading")?;
    let visible = on_gameplay(u, u.get(this, "content")?)? && u.int(u.get(heading, "length")?) > 0;
    u.set(heading, "visible", Flag(visible))?;
    Ok(Undefined)
}

fn place_group(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    let content = u.get(this, "content")?;
    to_front(u, content, u.get(this, "heading")?)?;
    for control in u.elements(u.get(this, "options")?)? {
        place_check(u, control, &[])?;
    }
    show_heading(u, this)?;
    if on_gameplay(u, content)? {
        request(u, u.text("srp_hud_texts"), Null)?;
    }
    Ok(Undefined)
}

fn answer_group(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    let values = u.elements(Value::arg(args, 0))?;
    if let [name, label, value, ..] = values.as_slice() {
        let control = option(u, this, &[*name])?;
        if !control.missing() {
            set_check(u, control, *label, *value)?;
        }
    }
    Ok(Undefined)
}

fn title(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    u.set(u.get(this, "heading")?, "text", Value::arg(args, 0))?;
    show_heading(u, this)
}

fn layout_group(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    let [style, x, y, ..] = args else {
        return Err(Fault::Argument);
    };
    let heading = u.get(this, "heading")?;
    restyle(u, Undefined, &[heading, *style])?;
    u.set(heading, "x", *x)?;
    u.set(heading, "y", *y)?;
    Ok(Undefined)
}
pub const LANGUAGE: Panel = Panel {
    name: Controller::LANGUAGE,
    base: "Object",
    interfaces: &[],
    shared: &[
        Method("restyle", restyle),
        Method("noteFormat", note_format),
        Method("text", text),
    ],
    instance: &[
        Field("menu", Kind::Reference),
        Field("label", Kind::Reference),
        Field("content", Kind::Reference),
        Method("place", place_language),
        Method("answer", answer_language),
        Read("pending", pending_language),
        Read("restart", restart),
        Method("save", save_language),
        Method("revert", revert_language),
        Method("layout", layout),
    ],
    start: None,
    create: Some(build_language),
};

fn build_language(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    u.base_init(this, "Object", &[])?;
    let [content, style, ..] = args else {
        return Err(Fault::Argument);
    };
    let label = text(
        u,
        Undefined,
        &[
            u.get(*style, "defaultTextFormat")?,
            u.get(*style, "width")?,
            u.get(*style, "height")?,
        ],
    )?;
    restyle(u, Undefined, &[label, *style])?;
    u.set(this, "label", label)?;
    u.set(label, "visible", Flag(false))?;
    u.send(*content, "addChild", &[label])?;
    let list = menu(u, this, *content, "_srp_language", "up")?;
    u.send(
        list,
        "addEventListener",
        &[u.text("listIndexChange"), u.bind(this, pick_language)],
    )?;
    Ok(Undefined)
}

fn show_language(u: &dyn Ui, this: Value) -> Reply<()> {
    let visible =
        Flag(on_gameplay(u, u.get(this, "content")?)? && u.controller(this)?.languages()?.ready());
    u.set(u.get(this, "label")?, "visible", visible)?;
    u.set(u.get(this, "menu")?, "visible", visible)?;
    Ok(())
}

fn place_language(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    let content = u.get(this, "content")?;
    to_front(u, content, u.get(this, "label")?)?;
    to_front(u, content, u.get(this, "menu")?)?;
    show_language(u, this)?;
    if on_gameplay(u, content)? {
        request(u, u.text("srp_language"), Null)?;
    }
    Ok(Undefined)
}

fn pick_language(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    let index = u.int(u.path(this, &["menu", "selectedIndex"])?);
    if let Ok(index) = usize::try_from(index) {
        u.controller(this)?.languages()?.pick(index);
    }
    Ok(Undefined)
}

// The first four fields are the heading, restart note and saved and
// running language names. The remaining name/label pairs are ordered.
fn answer_language(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    let values = u.elements(Value::arg(args, 0))?;
    let [heading, note, saved, running, pairs @ ..] = values.as_slice() else {
        return Ok(Undefined);
    };
    let (pairs, remainder) = pairs.as_chunks::<2>();
    if !remainder.is_empty() {
        return Ok(Undefined);
    }
    let names = pairs.iter().map(|[name, _]| u.label(*name)).collect();
    let Some(index) =
        u.controller(this)?
            .languages()?
            .bind(names, &u.label(*saved), &u.label(*running))
    else {
        return Ok(Undefined);
    };
    u.set(u.get(this, "label")?, "text", *heading)?;
    let list = u.get(this, "menu")?;
    let labels: Vec<_> = pairs.iter().map(|&[_, label]| label).collect();
    rows(u, list, &labels)?;
    u.set(list, "selectedIndex", Number(index as f64))?;
    show_language(u, this)?;
    Ok(*note)
}

fn pending_language(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    Ok(Flag(u.controller(this)?.languages()?.pending()))
}

fn restart(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    Ok(Flag(u.controller(this)?.languages()?.restart()))
}

fn save_language(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    if let Some(name) = u.controller(this)?.languages()?.save() {
        request(u, u.text("srp_language"), u.text(&name))?;
    }
    Ok(Undefined)
}

fn revert_language(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    if let Some(index) = u.controller(this)?.languages()?.revert() {
        u.set(u.get(this, "menu")?, "selectedIndex", Number(index as f64))?;
    }
    Ok(Undefined)
}

fn layout(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    let [style, x, control_x, y, first, ..] = args else {
        return Err(Fault::Argument);
    };
    let label = u.get(this, "label")?;
    let list = u.get(this, "menu")?;
    restyle(u, Undefined, &[label, *style])?;
    u.set(label, "x", *x)?;
    u.set(label, "y", *y)?;
    u.set(list, "x", *control_x)?;
    u.set(list, "y", Number(u.number(*y) + u.number(*first)))?;
    Ok(Undefined)
}

fn restyle(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
    let field = Value::arg(args, 0);
    let heading = Value::arg(args, 1);

    let format = u.send(heading, "getTextFormat", &[])?;
    u.set(field, "embedFonts", u.get(heading, "embedFonts")?)?;
    u.set(field, "filters", u.get(heading, "filters")?)?;
    u.set(field, "defaultTextFormat", format)?;
    u.send(field, "setTextFormat", &[format])?;
    Ok(Undefined)
}

fn note_format(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
    let content = Value::arg(args, 0);

    let stepper = u.cast(
        u.send(content, "getChildByName", &[u.text("_upload_speed")])?,
        u.class("OptionStepperCyclic2")?,
    );
    let format = if (!stepper.missing()) && (!u.get(stepper, "textField")?.missing()) {
        u.path(stepper, &["textField", "defaultTextFormat"])?
    } else {
        u.construct(
            u.class("TextFormat")?,
            &[u.text("$CalibriBold"), Number(15.0), Number(10264221.0)],
        )?
    };
    u.set(format, "align", u.get(u.class("TextFormatAlign")?, "LEFT")?)?;
    Ok(format)
}

fn text(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
    let format = Value::arg(args, 0);
    let width = Number(u.number(Value::arg(args, 1)));
    let height = Number(u.number(Value::arg(args, 2)));

    let field = u.construct(u.class("TextField")?, &[])?;
    u.set(field, "embedFonts", Flag(true))?;
    u.set(field, "selectable", Flag(false))?;
    u.set(field, "mouseEnabled", Flag(false))?;
    u.set(field, "defaultTextFormat", format)?;
    u.set(field, "width", width)?;
    u.set(field, "height", height)?;
    Ok(field)
}
