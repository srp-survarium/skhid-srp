use super::*;

pub mod button_no_resize {
    use super::*;
    pub const BUTTON_NO_RESIZE: Panel = Panel {
        name: "survarium.buttons.ButtonNoResize",
        base: "scaleform.clik.controls.Button",
        interfaces: &[],
        shared: &[],
        instance: &[Method("configUI", config_ui)],
        start: None,
        create: None,
    };

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.controls.Button", "configUI", &[])?;
        u.set(this, "preventAutosizing", Flag(true))?;
        Ok(Undefined)
    }
}
