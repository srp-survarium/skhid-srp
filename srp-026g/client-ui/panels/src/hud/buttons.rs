use super::*;

pub mod button_styled_label_profile {
    use super::*;
    pub const BUTTON_STYLED_LABEL_PROFILE: Panel = Panel {
        name: "survarium.buttons.ButtonStyledLabelProfile",
        base: "survarium.buttons.ButtonStyledLabel",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("iconDisabled", Kind::Reference),
            Field("textFieldLevel", Kind::Reference),
            Field("btnChangeName", Kind::Reference),
            Method("configUI", config_ui),
            Method("onRenameClick", on_rename_click),
            Method("updateAfterStateChange", update_after_state_change),
            Method("updateText", update_text),
        ],
        start: None,
        create: None,
    };

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "survarium.buttons.ButtonStyledLabel", "configUI", &[])?;
        if (!(u.truth(u.get(this, "constraintsDisabled")?)))
            && (u.truth(u.get(this, "constraints")?))
        {
            u.send(
                u.get(this, "constraints")?,
                "addElement",
                &[
                    u.text("iconDisabled"),
                    u.get(this, "iconDisabled")?,
                    Number(32.0),
                ],
            )?;
            u.send(
                u.get(this, "constraints")?,
                "addElement",
                &[
                    u.text("textFieldLevel"),
                    u.get(this, "textFieldLevel")?,
                    Number(1.0),
                ],
            )?;
            u.send(
                u.get(this, "constraints")?,
                "addElement",
                &[
                    u.text("btnChangeName"),
                    u.get(this, "btnChangeName")?,
                    Number(2.0),
                ],
            )?;
        }
        u.set(
            u.get(this, "textFieldLevel")?,
            "styleSheet",
            u.get(u.class("MainScene")?, "textStyleSheet")?,
        )?;
        u.send(
            u.get(this, "btnChangeName")?,
            "addEventListener",
            &[u.text("buttonClick"), u.get(this, "onRenameClick")?],
        )?;
        u.set(
            this,
            "tooltipRendererName",
            u.text("SrvTextHintRendererTip"),
        )?;
        u.set(this, "tipEnabled", Flag(true))?;
        Ok(Undefined)
    }

    fn on_rename_click(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(u.class("Event")?, &[u.text("rename"), Flag(true)])?],
        )?;
        Ok(Undefined)
    }

    fn update_after_state_change(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "survarium.buttons.ButtonStyledLabel",
            "updateAfterStateChange",
            &[],
        )?;
        if !(u.truth(u.get(this, "initialized")?)) {
            return Ok(Undefined);
        }
        if ((!u.get(this, "constraints")?.missing())
            && (!(u.truth(u.get(this, "constraintsDisabled")?))))
            && (!u.get(this, "iconDisabled")?.missing())
        {
            u.send(
                u.get(this, "constraints")?,
                "updateElement",
                &[u.text("iconDisabled"), u.get(this, "iconDisabled")?],
            )?;
            u.send(
                u.get(this, "constraints")?,
                "updateElement",
                &[u.text("textFieldLevel"), u.get(this, "textFieldLevel")?],
            )?;
            u.send(
                u.get(this, "constraints")?,
                "updateElement",
                &[u.text("btnChangeName"), u.get(this, "btnChangeName")?],
            )?;
        }
        u.set(this, "mouseChildren", Flag(true))?;
        u.set(u.get(this, "textField")?, "mouseEnabled", Flag(false))?;
        u.set(u.get(this, "iconDisabled")?, "mouseEnabled", Flag(false))?;
        u.set(u.get(this, "textFieldLevel")?, "mouseEnabled", Flag(false))?;
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let offset: Value;
        u.base_send(
            this,
            "survarium.buttons.ButtonStyledLabel",
            "updateText",
            &[],
        )?;

        u.set(
            u.get(this, "btnChangeName")?,
            "alpha",
            if u.equals(u.get(this, "state")?, u.text("over")) {
                Number(1.0)
            } else {
                Number(0.5)
            },
        )?;
        u.set(u.get(this, "btnChangeName")?, "visible", {
            let test = {
                let test = {
                    let test = u.get(this, "enabled")?;
                    if !u.truth(test) {
                        test
                    } else {
                        u.get(this, "_data")?
                    }
                };
                if !u.truth(test) {
                    test
                } else {
                    Flag(u.path(this, &["_data", "enabled"])?.missing())
                }
            };
            if !u.truth(test) {
                test
            } else {
                u.path(this, &["_data", "editable"])?
            }
        })?;
        if (u.truth(u.get(this, "_data")?)) && (u.truth(u.get(this, "textFieldLevel")?)) {
            u.set(
                u.get(this, "textFieldLevel")?,
                "text",
                u.path(this, &["_data", "levelLabel"])?,
            )?;
        }
        if u.truth(u.get(this, "iconDisabled")?) {
            u.set(
                u.get(this, "iconDisabled")?,
                "visible",
                Flag(!(u.truth(u.get(this, "enabled")?))),
            )?;
            if u.truth(u.path(this, &["iconDisabled", "visible"])?) {
                offset = Number(f64::from(u.int(Number(
                    (((u.number(u.path(this, &["textField", "width"])?))
                        * (u.number(u.get(this, "scaleX")?)))
                        - (u.number(u.path(this, &["textField", "textWidth"])?)))
                        / (2.0),
                ))));
                u.set(
                    u.get(this, "iconDisabled")?,
                    "x",
                    Number(
                        ((1.0) / (u.number(u.get(this, "scaleX")?)))
                            * ((u.number(offset))
                                - (u.number(u.path(this, &["iconDisabled", "width"])?))),
                    ),
                )?;
            }
        }
        Ok(Undefined)
    }
}
