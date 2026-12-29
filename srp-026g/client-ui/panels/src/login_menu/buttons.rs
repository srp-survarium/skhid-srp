use super::*;

pub mod button_link {
    use super::*;
    pub const BUTTON_LINK: Panel = Panel {
        name: "survarium.buttons.ButtonLink",
        base: "survarium.buttons.ButtonClick",
        interfaces: &[],
        shared: &[],
        instance: &[Method("updateText", update_text)],
        start: None,
        create: None,
    };

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let format = u.send(u.get(this, "textField")?, "getTextFormat", &[])?;
        u.set(format, "underline", Flag(true))?;
        u.set(u.get(this, "textField")?, "defaultTextFormat", format)?;
        u.base_send(this, "survarium.buttons.ButtonClick", "updateText", &[])?;
        u.send(u.get(this, "textField")?, "setTextFormat", &[format])?;
        Ok(Undefined)
    }
}
