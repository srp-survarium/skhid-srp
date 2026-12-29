//! One hover owner per view. A list can recycle many controls while the
//! pointer is still on another one. Only the owner may cancel the delay.
//! The timer holds a single listener for the life of the view.
#![forbid(unsafe_code)]

use super::*;

const CLASS: &str = "scaleform.clik.controls.ToolTip";
const COMPONENT: &str = "scaleform.clik.core.UIComponent";

const fn shared(position: Handler) -> [Member; 7] {
    [
        Field("tipContainer", Kind::Reference),
        Field("_tip_interval", Kind::Reference),
        Field("_lastTarget", Kind::Reference),
        Write("delay", set_delay),
        Read("delay", delay),
        Method("expired", expired),
        Method("position", position),
    ]
}

pub const STANDARD: Panel = Panel {
    name: CLASS,
    base: COMPONENT,
    interfaces: &["scaleform.clik.interfaces.IToolTip"],
    shared: &shared(beside_pointer),
    instance: &[
        Field("_tipEnabled", Kind::Boolean),
        Read("tipEnabled", enabled),
        Write("tipEnabled", set_enabled),
        Field("_tip_content", Kind::Reference),
        Field("_data", Kind::Reference),
        Field("_tooltipRenderer", Kind::Reference),
        Field("_tooltipRendererName", Kind::String),
        Read("tooltipRendererName", renderer_name),
        Write("tooltipRendererName", set_renderer),
        Write("tipData", set_data),
        Read("tipData", data),
        Method("configUI", configure),
        Method("draw", draw),
        Method("showTip", show),
        Method("handleMouseMoveOverTip", enter),
        Method("handleMouseMoveOutTip", leave),
        Method("handleDeleted", leave),
    ],
    start: Some(start),
    create: Some(create),
};

pub const MENU: Panel = Panel {
    shared: &shared(below_control),
    ..STANDARD
};

pub const DEBUG: Panel = Panel {
    shared: &shared(above_pointer),
    ..STANDARD
};

fn start(u: &dyn Ui, class: Value, _: &[Value]) -> Reply {
    let timer = u.construct(u.class("Timer")?, &[Number(300.), Number(1.)])?;
    u.set(class, "_tip_interval", timer)?;
    u.send(
        timer,
        "addEventListener",
        &[u.text("timerComplete"), u.get(class, "expired")?],
    )
}

fn delay(u: &dyn Ui, class: Value, _: &[Value]) -> Reply {
    u.path(class, &["_tip_interval", "delay"])
}

fn set_delay(u: &dyn Ui, class: Value, args: &[Value]) -> Reply {
    let ms = u.int(Value::arg(args, 0));
    u.set(
        u.get(class, "_tip_interval")?,
        "delay",
        Number(f64::from(ms)),
    )?;
    Ok(Undefined)
}

fn create(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    u.set(this, "_tipEnabled", Flag(true))?;
    u.base_init(this, COMPONENT, &[])?;
    Ok(Undefined)
}

fn configure(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    u.base_send(this, COMPONENT, "configUI", &[])?;
    for (event, name) in [
        ("mouseOver", "handleMouseMoveOverTip"),
        ("rollOut", "handleMouseMoveOutTip"),
        ("removedFromStage", "handleDeleted"),
    ] {
        u.send(
            this,
            "addEventListener",
            &[
                u.text(event),
                u.get(this, name)?,
                Flag(false),
                Number(0.),
                Flag(true),
            ],
        )?;
    }
    Ok(Undefined)
}

fn enabled(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    u.get(this, "_tipEnabled")
}

fn set_enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    let enabled = u.truth(Value::arg(args, 0));
    u.set(this, "_tipEnabled", Flag(enabled))?;
    if !enabled {
        hide(u, this)?;
    }
    Ok(Undefined)
}

fn renderer_name(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    u.get(this, "_tooltipRendererName")
}

fn set_renderer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    let name = u.coerce(Value::arg(args, 0), Kind::String);
    if !u.truth(name) {
        return Ok(Undefined);
    }
    let class = match u.builtin(Builtin::Definition, &[name]) {
        Ok(class) => u.cast(class, u.class("Class")?),
        Err(fault) if fault.fatal() => return Err(fault),
        Err(_) => return Ok(Undefined),
    };
    if !class.missing() {
        u.set(this, "_tooltipRenderer", class)?;
        u.set(this, "_tooltipRendererName", name)?;
    }
    Ok(Undefined)
}

fn data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    u.get(this, "_data")
}

fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    let data = Value::arg(args, 0);
    if u.get(this, "_data")? != data {
        u.set(this, "_data", data)?;
        if data.missing() {
            hide(u, this)?;
        }
    }
    Ok(Undefined)
}

fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    u.base_send(this, COMPONENT, "draw", &[])?;
    let content = u.get(this, "_tip_content")?;
    if !content.missing() && u.truth(u.send(this, "isInvalid", &[u.text("data")])?) {
        let data = u.get(this, "_data")?;
        if data.missing() {
            hide(u, this)?;
        } else {
            u.set(content, "data", data)?;
        }
    }
    Ok(Undefined)
}

fn dragging(u: &dyn Ui) -> Reply<bool> {
    Ok(u.truth(u.send(
        u.class("scaleform.clik.managers.DragManager")?,
        "inDrag",
        &[],
    )?))
}

fn claim(u: &dyn Ui, class: Value, this: Value) -> Reply<()> {
    let previous = u.get(class, "_lastTarget")?;
    if previous != this {
        if !previous.missing() {
            hide(u, previous)?;
        }
        u.set(class, "_lastTarget", this)?;
    }
    Ok(())
}

fn hide(u: &dyn Ui, this: Value) -> Reply<()> {
    let class = u.class(CLASS)?;
    if u.get(class, "_lastTarget")? == this {
        u.set(class, "_lastTarget", Null)?;
        u.send(u.get(class, "_tip_interval")?, "reset", &[])?;
    }
    let content = u.get(this, "_tip_content")?;
    if !content.missing() {
        // Detaching can synchronously dispatch removal to other controls.
        u.set(this, "_tip_content", Null)?;
        let parent = u.get(content, "parent")?;
        if !parent.missing() {
            u.send(parent, "removeChild", &[content])?;
        }
    }
    Ok(())
}

fn enter(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    if u.get(this, "_tooltipRenderer")?.missing()
        || !u.truth(u.get(this, "tipEnabled")?)
        || dragging(u)?
    {
        return Ok(Undefined);
    }
    let class = u.class(CLASS)?;
    // Crossing from the label to the arrow of a stepper is still the
    // same hover. Keep both the pending delay and any visible content.
    if u.get(class, "_lastTarget")? != this {
        claim(u, class, this)?;
        u.send(u.get(class, "_tip_interval")?, "start", &[])?;
    }
    u.send(Value::arg(args, 0), "stopPropagation", &[])
}

fn leave(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    hide(u, this)?;
    Ok(Undefined)
}

fn expired(u: &dyn Ui, class: Value, _: &[Value]) -> Reply {
    let owner = u.get(class, "_lastTarget")?;
    if !owner.missing() {
        u.send(owner, "showTip", &[])?;
    }
    Ok(Undefined)
}

fn show(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    let renderer = u.get(this, "_tooltipRenderer")?;
    let data = u.get(this, "_data")?;
    let stage = u.get(this, "stage")?;
    if !u.truth(u.get(this, "tipEnabled")?)
        || renderer.missing()
        || !u.truth(data)
        || stage.missing()
        || dragging(u)?
    {
        return leave(u, this, &[]);
    }
    // A visible weight explanation also refreshes directly from the
    // owner's kit update, without waiting for another mouse event.
    let class = u.class(CLASS)?;
    claim(u, class, this)?;
    u.send(u.get(class, "_tip_interval")?, "reset", &[])?;
    let container = u.get(class, "tipContainer")?;
    let layer = if container.missing() {
        stage
    } else {
        container
    };
    let mut content = u.get(this, "_tip_content")?;
    if content.missing() {
        content = u.construct(renderer, &[])?;
        u.set(this, "_tip_content", content)?;
        u.set(content, "mouseEnabled", Flag(false))?;
        u.set(content, "mouseChildren", Flag(false))?;
    }
    u.set(content, "data", data)?;
    if u.get(content, "parent")? != layer {
        u.send(layer, "addChild", &[content])?;
    }
    position(u, this, content, stage, layer)
}

fn position(u: &dyn Ui, this: Value, content: Value, stage: Value, layer: Value) -> Reply {
    if u.get(this, "_tip_content")? == content {
        u.send(u.class(CLASS)?, "position", &[this, content, stage, layer])?;
    }
    Ok(Undefined)
}

// The weight explanation resizes as soon as the renderer lays out its
// final rows. Recheck attachment because removal can run inside layout.
pub(super) fn reposition(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    let content = u.get(this, "_tip_content")?;
    let stage = u.get(this, "stage")?;
    if !content.missing() && !stage.missing() {
        let layer = u.get(content, "parent")?;
        if !layer.missing() {
            return position(u, this, content, stage, layer);
        }
    }
    Ok(Undefined)
}

fn number(u: &dyn Ui, target: Value, field: Name) -> Reply<f64> {
    Ok(u.number(u.get(target, field)?))
}

fn local(u: &dyn Ui, layer: Value, stage: Value, x: Name, y: Name) -> Reply<(f64, f64)> {
    if stage == layer {
        return Ok((number(u, stage, x)?, number(u, stage, y)?));
    }
    let point = u.construct(u.class("Point")?, &[u.get(stage, x)?, u.get(stage, y)?])?;
    let at = u.send(layer, "globalToLocal", &[point])?;
    Ok((number(u, at, "x")?, number(u, at, "y")?))
}

fn move_to(u: &dyn Ui, content: Value, x: f64, y: f64) -> Reply {
    u.set(content, "x", Number(x))?;
    u.set(content, "y", Number(y))?;
    Ok(Undefined)
}

fn beside_pointer(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
    at_pointer(u, args, Placement::Beside)
}

fn above_pointer(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
    at_pointer(u, args, Placement::Above)
}

enum Placement {
    Beside,
    Above,
}

fn at_pointer(u: &dyn Ui, args: &[Value], placement: Placement) -> Reply {
    let &[_, content, stage, layer] = args else {
        return Err(Fault::Argument);
    };
    // Measure both corners in the layer's units. At 4K the lobby has
    // twice as many physical pixels per unit as the stage.
    let (mx, my) = local(u, layer, stage, "mouseX", "mouseY")?;
    let (right, bottom) = local(u, layer, stage, "stageWidth", "stageHeight")?;
    let w = number(u, content, "width")?;
    let h = number(u, content, "height")?;
    let (mut x, mut y) = match placement {
        Placement::Beside => (mx + 20., my + 20.),
        Placement::Above => (mx, my - h),
    };
    if x + w > right {
        x = mx - w + 4.;
    }
    if y + h > bottom {
        y = my - h - 4.;
    }
    move_to(
        u,
        content,
        if x < 0. { 4. } else { x },
        if y < 0. { 4. } else { y },
    )
}

// Settings sits on the stage above the popup canvas. Keep the whole
// control visible and draw at the scale of the menu that owns it.
fn below_control(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
    let &[control, content, stage, _] = args else {
        return Err(Fault::Argument);
    };
    let top = number(u, stage, "numChildren")? - 1.;
    u.send(stage, "setChildIndex", &[content, Number(top)])?;
    let parent = u.get(control, "parent")?;
    let scale = if parent.missing() {
        1.
    } else {
        u.number(u.path(parent, &["transform", "concatenatedMatrix", "a"])?)
            .max(1.)
    };
    u.set(content, "scaleX", Number(scale))?;
    u.set(content, "scaleY", Number(scale))?;
    let bounds = u.send(control, "getBounds", &[stage])?;
    let gap = 4. * scale;
    let width = number(u, content, "width")?;
    let height = number(u, content, "height")?;
    let right = number(u, stage, "stageWidth")? - width - gap;
    let x = (number(u, stage, "mouseX")? + 16. * scale)
        .min(right)
        .max(gap);
    let below = number(u, bounds, "bottom")? + gap;
    let y = if below + height <= number(u, stage, "stageHeight")? {
        below
    } else {
        (number(u, bounds, "top")? - gap - height).max(gap)
    };
    move_to(u, content, x, y)
}
