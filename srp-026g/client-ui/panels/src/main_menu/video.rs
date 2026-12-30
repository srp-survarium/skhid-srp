//! Native graphics controls. The menu and the Vulkan popup use the same
//! report format. The frame limit and low latency belong to the main tab.
//! Store the game's values on the row, leaving the unsaved value on its
//! control. A new list is installed only after validating the whole report.
#![forbid(unsafe_code)]

use super::options::request;
use super::*;
use ui_model::video::{Index, Report, Row, Vulkan};

pub(super) const RENDERER: Name = "srp_dxvk";
pub(super) const LIMIT: Name = "srp_dxvk_frame_limit";
pub(super) const SCALE: Name = "srp_render_scale";
pub(super) const OCCLUSION: Name = "srp_occlusion";
pub(super) const BORDERLESS: Name = "srp_borderless";
pub(super) const LOW_LATENCY: Name = "srp_dxvk_low_latency";

#[derive(Clone, Copy)]
pub(super) enum Widget {
    Menu(Value),
    Box(Value),
    // The engine orders the modes as accurate, fast. The stepper
    // displays them in reverse order.
    Occlusion(Value),
    Effect(Value),
}

impl Widget {
    fn control(self) -> Value {
        match self {
            Self::Box(c) | Self::Menu(c) | Self::Occlusion(c) | Self::Effect(c) => c,
        }
    }

    fn displayed(self, u: &dyn Ui) -> Reply<i32> {
        match self {
            Self::Box(c) => Ok(i32::from(u.truth(u.get(c, "selected")?))),
            Self::Occlusion(c) => Ok(match u.int(u.get(c, "selectedIndex")?) {
                0 => 1,
                1 => 0,
                n => n,
            }),
            Self::Menu(c) | Self::Effect(c) => Ok(u.int(u.get(c, "selectedIndex")?)),
        }
    }

    fn display(self, u: &dyn Ui, owner: Value, index: Index) -> Reply<()> {
        let c = self.control();
        let value = Number(f64::from(index.number()));
        match self {
            Self::Box(_) => {
                u.set(c, "selected", Flag(index.number() == 1))?;
            }
            Self::Menu(_) => {
                u.set(c, "selectedIndex", value)?;
            }
            Self::Occlusion(_) | Self::Effect(_) => {
                let occlusion = matches!(self, Self::Occlusion(_));
                let listener = u.get(owner, if occlusion { "onPick" } else { "select" })?;
                let hook = [u.text("clikIndexChange"), listener];
                u.send(c, "removeEventListener", &hook)?;
                let update: Reply<()> = (|| {
                    let pick = if occlusion {
                        Number(f64::from(u32::from(index.number() == 0)))
                    } else {
                        value
                    };
                    u.set(c, "selectedIndex", pick)?;
                    u.send(c, "invalidateSelectedIndex", &[])?;
                    u.send(c, "validateNow", &[])?;
                    if !occlusion {
                        let class = u.class(Controller::EFFECT)?;
                        for (name, width) in [("textField", 160.), ("textField2", 88.)] {
                            u.send(class, "fit", &[u.get(c, name)?, Number(width)])?;
                        }
                    }
                    Ok(())
                })();
                u.send(c, "addEventListener", &hook)?;
                update?;
            }
        }
        Ok(())
    }

    fn answer(
        self,
        u: &dyn Ui,
        owner: Value,
        row: &Row,
        report: Report,
        label: Value,
        choices: &[Value],
    ) -> Reply<()> {
        let pick = row.answer(report, self.displayed(u)?);
        let c = self.control();
        u.set(c, "label", label)?;
        if !choices.is_empty() && different(u, c, choices)? {
            let options = u.list(choices);
            if matches!(self, Self::Effect(_)) {
                u.set(owner, "labels", options)?;
            }
            let provider = u.construct(u.class("scaleform.clik.data.DataProvider")?, &[options])?;
            u.set(c, "dataProvider", provider)?;
            if matches!(self, Self::Menu(_)) {
                u.set(c, "menuRowCount", Number(choices.len() as f64))?;
            }
        }
        self.display(u, owner, pick)
    }

    fn pending(self, u: &dyn Ui, row: &Row) -> Reply<bool> {
        Ok(row.pending(self.displayed(u)?))
    }

    fn apply(self, u: &dyn Ui, row: &Row, name: Value) -> Reply<()> {
        if let Some(value) = row.apply(self.displayed(u)?) {
            request(u, name, u.text(&value.number().to_string()))?;
        }
        Ok(())
    }

    fn revert(self, u: &dyn Ui, owner: Value, row: &Row) -> Reply<()> {
        if let Some(value) = row.saved() {
            self.display(u, owner, value)?;
        }
        Ok(())
    }
}

fn reported(u: &dyn Ui, values: &[Value], count: usize) -> Option<Report> {
    let [_, _, saved, running, ..] = values else {
        return None;
    };
    Report::parse(count, &u.label(*saved), Some(&u.label(*running)))
}

fn menu(u: &dyn Ui, owner: Value) -> Reply<Widget> {
    Ok(Widget::Menu(u.get(owner, "menu")?))
}

fn borderless(u: &dyn Ui, owner: Value) -> Reply<Widget> {
    Ok(Widget::Box(u.get(owner, "box")?))
}

fn occlusion(u: &dyn Ui, owner: Value) -> Reply<Widget> {
    Ok(Widget::Occlusion(u.get(owner, "picker")?))
}

fn effect(u: &dyn Ui, owner: Value) -> Reply<Widget> {
    Ok(Widget::Effect(u.get(owner, "picker")?))
}

pub(super) fn ready(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    Ok(Flag(u.controller(this)?.video()?.saved().is_some()))
}

pub(super) fn restart(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    Ok(Flag(u.controller(this)?.video()?.restart()))
}

pub(super) fn unavailable(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    u.controller(this)?.video()?.withdraw();
    u.set(u.get(this, "menu")?, "visible", Flag(false))?;
    Ok(Undefined)
}

fn list_answer(u: &dyn Ui, owner: Value, widget: Widget, row: &Row, values: &[Value]) -> Reply<()> {
    let Some(choices) = values.get(4..) else {
        return Ok(());
    };
    if let Some(report) = reported(u, values, choices.len()) {
        widget.answer(u, owner, row, report, values[1], choices)?;
    }
    Ok(())
}

pub(super) fn answer_list(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    let values = u.elements(Value::arg(args, 0))?;
    list_answer(
        u,
        this,
        menu(u, this)?,
        u.controller(this)?.video()?,
        &values,
    )?;
    Ok(Undefined)
}

pub(super) fn answer_borderless(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    let values = u.elements(Value::arg(args, 0))?;
    if let Some(report) = reported(u, &values, 2) {
        borderless(u, this)?.answer(
            u,
            this,
            u.controller(this)?.video()?,
            report,
            values[1],
            &[],
        )?;
    }
    Ok(Undefined)
}

pub(super) fn answer_occlusion(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    let values = u.elements(Value::arg(args, 0))?;
    if let [_, label, saved, _, accurate, fast] = values.as_slice()
        && let Some(report) = Report::parse(2, &u.label(*saved), None)
    {
        occlusion(u, this)?.answer(
            u,
            this,
            u.controller(this)?.video()?,
            report,
            *label,
            &[*fast, *accurate],
        )?;
    }
    Ok(Undefined)
}

pub(super) fn answer_effect(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    let values = u.elements(Value::arg(args, 0))?;
    let choices = u.elements(Value::arg(args, 1))?;
    let controller = u.controller(this)?;
    let row = controller.video()?;
    let [name, label, saved, tail @ ..] = values.as_slice() else {
        return Ok(Undefined);
    };
    // A monitor without HDR withdraws the row. A malformed index or
    // missing description of the choices is not a withdrawal.
    if !u.truth(*label) {
        row.withdraw();
        u.set(this, "visible", Flag(false))?;
        return Ok(Undefined);
    }
    let running = tail.first().map(|&v| u.label(v));
    if choices.len() >= 2 {
        if let Some(report) = Report::parse(choices.len(), &u.label(*saved), running.as_deref()) {
            effect(u, this)?.answer(u, this, row, report, *label, &choices)?;
        }
    } else if choices.is_empty()
        && ![TONE_MAPPING, HDR_OUTPUT]
            .iter()
            .any(|id| id.to_bytes() == u.label(*name).as_bytes())
        && let Some(report) = Report::parse(2, &u.label(*saved), running.as_deref())
    {
        row.defer(report);
        u.set(u.get(this, "picker")?, "label", *label)?;
    }
    Ok(Undefined)
}

pub(super) fn switch_captions(u: &dyn Ui, owner: Value, choices: &[Value]) -> Reply<()> {
    let controller = u.controller(owner)?;
    let row = controller.video()?;
    if let Some(report) = row.report() {
        let picker = effect(u, owner)?;
        let label = u.get(picker.control(), "label")?;
        picker.answer(u, owner, row, report, label, choices)?;
    }
    Ok(())
}

// Replacing a provider while a popup is open detaches listeners, resets
// the highlighted row and invalidates the entire list.
pub(super) fn different(u: &dyn Ui, control: Value, choices: &[Value]) -> Reply<bool> {
    let provider = u.get(control, "dataProvider")?;
    Ok(provider.missing() || u.elements(provider)? != choices)
}

// Binding the widget type in the panel's method table also covers
// skinned subclasses. No type tests or member probing on each change.
pub(super) trait Binding {
    fn control(u: &dyn Ui, this: Value) -> Reply<Widget>;
    fn command(u: &dyn Ui, this: Value) -> Reply;

    fn pending(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(
            Self::control(u, this)?.pending(u, u.controller(this)?.video()?)?,
        ))
    }

    fn save(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Self::control(u, this)?.apply(u, u.controller(this)?.video()?, Self::command(u, this)?)?;
        Ok(Undefined)
    }

    fn revert(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Self::control(u, this)?.revert(u, this, u.controller(this)?.video()?)?;
        Ok(Undefined)
    }
}

pub(super) struct List;
impl Binding for List {
    fn control(u: &dyn Ui, this: Value) -> Reply<Widget> {
        menu(u, this)
    }
    fn command(u: &dyn Ui, this: Value) -> Reply {
        u.get(this, "command")
    }
}
pub(super) struct Effect;
impl Binding for Effect {
    fn control(u: &dyn Ui, this: Value) -> Reply<Widget> {
        effect(u, this)
    }
    fn command(u: &dyn Ui, this: Value) -> Reply {
        u.get(this, "command")
    }
}
pub(super) struct Borderless;
impl Binding for Borderless {
    fn control(u: &dyn Ui, this: Value) -> Reply<Widget> {
        borderless(u, this)
    }
    fn command(u: &dyn Ui, _: Value) -> Reply {
        Ok(u.text(BORDERLESS))
    }
}
pub(super) struct Occlusion;
impl Binding for Occlusion {
    fn control(u: &dyn Ui, this: Value) -> Reply<Widget> {
        occlusion(u, this)
    }
    fn command(u: &dyn Ui, _: Value) -> Reply {
        Ok(u.text(OCCLUSION))
    }
}

fn vulkan_control(u: &dyn Ui, this: Value, option: Vulkan) -> Reply<Widget> {
    let control = u.path(this, &["controls", option.name()])?;
    Ok(match option {
        Vulkan::Overlay => Widget::Menu(control),
        Vulkan::TearFree | Vulkan::DedicatedGpu => Widget::Box(control),
    })
}

pub(super) fn vulkan_names(u: &dyn Ui) -> Value {
    u.list(&Vulkan::ALL.map(|opt| u.text(opt.name())))
}

pub(super) fn vulkan_named(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
    Ok(Flag(Vulkan::named(&u.label(Value::arg(args, 0))).is_some()))
}

pub(super) fn vulkan_texts(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    let [label, hints] = args else {
        return Err(Fault::Argument);
    };
    u.set(u.get(this, "button")?, "label", *label)?;
    u.send(this, "size", &[])?;
    for (row, hint) in Vulkan::ALL.into_iter().zip(u.elements(*hints)?) {
        let c = vulkan_control(u, this, row)?.control();
        u.send(u.class(Controller::RENDERER)?, "hint", &[c, hint])?;
    }
    Ok(Undefined)
}

pub(super) fn vulkan_ready(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    let controller = u.controller(this)?;
    let choices = controller.vulkan()?;
    Ok(Flag(
        u.truth(u.path(this, &["button", "label"])?)
            && Vulkan::ALL
                .iter()
                .all(|&key| choices.row(key).saved().is_some()),
    ))
}

pub(super) fn vulkan_answer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    let values = u.elements(Value::arg(args, 0))?;
    let Some(key) = Vulkan::named(&u.label(Value::arg(&values, 0))) else {
        return Ok(Undefined);
    };
    let widget = vulkan_control(u, this, key)?;
    let controller = u.controller(this)?;
    let row = controller.vulkan()?.row(key);
    match key {
        Vulkan::Overlay => list_answer(u, this, widget, row, &values)?,
        Vulkan::TearFree | Vulkan::DedicatedGpu => {
            if let Some(report) = reported(u, &values, 2) {
                widget.answer(u, this, row, report, values[1], &[])?;
            }
        }
    }
    Ok(Undefined)
}

pub(super) fn vulkan_ask(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
    for option in Vulkan::ALL {
        request(u, u.text(option.name()), Null)?;
    }
    Ok(Undefined)
}

pub(super) fn vulkan_pending(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    let controller = u.controller(this)?;
    let rows = controller.vulkan()?;
    for option in Vulkan::ALL {
        if vulkan_control(u, this, option)?.pending(u, rows.row(option))? {
            return Ok(Flag(true));
        }
    }
    Ok(Flag(false))
}

pub(super) fn vulkan_restart(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    let controller = u.controller(this)?;
    let rows = controller.vulkan()?;
    Ok(Flag(Vulkan::ALL.iter().any(|&key| rows.row(key).restart())))
}

pub(super) fn vulkan_save(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    let controller = u.controller(this)?;
    let rows = controller.vulkan()?;
    for option in Vulkan::ALL {
        vulkan_control(u, this, option)?.apply(u, rows.row(option), u.text(option.name()))?;
    }
    Ok(Undefined)
}

pub(super) fn vulkan_revert(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    let controller = u.controller(this)?;
    let rows = controller.vulkan()?;
    for option in Vulkan::ALL {
        vulkan_control(u, this, option)?.revert(u, this, rows.row(option))?;
    }
    Ok(Undefined)
}

#[derive(Clone, Copy)]
enum Target {
    Renderer,
    LowLatency,
    Group(Name),
}

fn target(name: &str) -> Option<Target> {
    match name {
        RENDERER => Some(Target::Renderer),
        LOW_LATENCY => Some(Target::LowLatency),
        BORDERLESS => Some(Target::Group("borderless")),
        OCCLUSION => Some(Target::Group("occlusion")),
        SCALE => Some(Target::Group("renderScale")),
        LIMIT => Some(Target::Group("limit")),
        name if Vulkan::named(name).is_some() => Some(Target::Group("vulkan")),
        name if VIDEO_EFFECTS
            .iter()
            .any(|id| id.to_bytes() == name.as_bytes()) =>
        {
            Some(Target::Group("effects"))
        }
        _ => None,
    }
}

pub(super) fn renderer_named(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
    Ok(Flag(target(&u.label(Value::arg(args, 0))).is_some()))
}

pub(super) fn renderer_answer(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    let packet = Value::arg(args, 0);
    let name = u.at(packet, Number(0.))?;
    match target(&u.label(name)) {
        Some(Target::Group(group)) => {
            u.send(u.get(this, group)?, "answer", &[packet])?;
        }
        Some(Target::LowLatency) => {
            let fields = u.elements(packet)?;
            let Some([label, saved]) = fields.get(1..3) else {
                return Ok(Undefined);
            };
            u.send(
                u.get(this, "lowLatency")?,
                "answer",
                &[u.list(&[*label, *saved])],
            )?;
        }
        Some(Target::Renderer) => {
            let values = u.elements(packet)?;
            let Some(report) = reported(u, &values, 2) else {
                return Ok(Undefined);
            };
            menu(u, this)?.answer(
                u,
                this,
                u.controller(this)?.video()?,
                report,
                values[1],
                &[],
            )?;
        }
        None => return Ok(Undefined),
    }
    show(u, this, &[])
}

const CHILDREN: [Name; 7] = [
    "vulkan",
    "effects",
    "limit",
    "renderScale",
    "occlusion",
    "borderless",
    "lowLatency",
];

pub(super) fn renderer_pending(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    if menu(u, this)?.pending(u, u.controller(this)?.video()?)? {
        return Ok(Flag(true));
    }
    for group in CHILDREN {
        if u.truth(u.path(this, &[group, "pending"])?) {
            return Ok(Flag(true));
        }
    }
    Ok(Flag(false))
}

pub(super) fn renderer_restart(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    if u.controller(this)?.video()?.restart() {
        return Ok(Flag(true));
    }
    for group in ["vulkan", "effects", "limit", "renderScale", "borderless"] {
        if u.truth(u.path(this, &[group, "restart"])?) {
            return Ok(Flag(true));
        }
    }
    Ok(Flag(false))
}

pub(super) fn renderer_save(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    for group in CHILDREN {
        u.send(u.get(this, group)?, "save", &[])?;
    }
    menu(u, this)?.apply(u, u.controller(this)?.video()?, u.text(RENDERER))?;
    show(u, this, &[])
}

pub(super) fn renderer_revert(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    menu(u, this)?.revert(u, this, u.controller(this)?.video()?)?;
    for group in CHILDREN {
        u.send(u.get(this, group)?, "revert", &[])?;
    }
    show(u, this, &[])
}

pub(super) fn show(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    let menu = u.get(this, "menu")?;
    let provider = u.get(menu, "dataProvider")?;
    let visible = u.path(this, &["content", "currentFrame"])? == Number(3.)
        && u.controller(this)?.video()?.saved().is_some()
        && !provider.missing()
        && u.get(provider, "length")? == Number(2.);
    u.set(menu, "visible", Flag(visible))?;
    let vk = u.get(menu, "selectedIndex")? == Number(1.);
    u.send(u.get(this, "vulkan")?, "show", &[Flag(visible), Flag(vk)])?;
    for (owner, child) in [
        ("limit", "menu"),
        ("renderScale", "menu"),
        ("occlusion", "picker"),
        ("borderless", "box"),
        ("lowLatency", "box"),
    ] {
        let row = u.get(this, owner)?;
        let show = visible && u.truth(u.get(row, "ready")?);
        u.set(u.get(row, child)?, "visible", Flag(show))?;
    }
    u.send(u.get(this, "needs")?, "update", &[])?;
    u.send(u.get(this, "effects")?, "refresh", &[])?;
    Ok(Undefined)
}
