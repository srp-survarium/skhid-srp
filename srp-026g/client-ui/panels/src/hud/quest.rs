use super::*;

pub mod quest_list_render_hud {
    use super::*;
    pub const QUEST_LIST_RENDER_HUD: Panel = Panel {
        name: "survarium.quest.QuestListRenderHUD",
        base: "scaleform.clik.controls.ListItemRenderer",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("questIcon", Kind::Reference),
            Field("questProgressLine", Kind::Reference),
            Field("sectionIndicator", Kind::Reference),
            Field("_start_time", Kind::Int),
            Method("setData", set_data),
            Read("width", get_width),
            Read("height", get_height),
            Method("configUI", config_ui),
            Method("updateText", update_text),
        ],
        start: None,
        create: Some(build),
    };

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let data = Value::arg(args, 0);
        u.set(this, "data", data)?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn get_width(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Number(255.0))
    }

    fn get_height(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Number(187.0))
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "scaleform.clik.controls.ListItemRenderer",
            "configUI",
            &[],
        )?;
        u.set(this, "preventAutosizing", Flag(true))?;
        u.set(this, "constraintsDisabled", Flag(true))?;
        u.set(
            u.get(this, "textField")?,
            "defaultTextFormat",
            u.send(u.get(this, "textField")?, "getTextFormat", &[])?,
        )?;
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "data")?)) {
            u.set(u.get(this, "questIcon")?, "visible", Flag(false))?;
            u.set(
                u.get(this, "textField")?,
                "defaultTextFormat",
                u.send(u.get(this, "textField")?, "getTextFormat", &[])?,
            )?;
            u.set(u.get(this, "textField")?, "text", u.text(" "))?;
            return Ok(Undefined);
        }
        let is_ratio = Flag(u.truth(u.path(this, &["_data", "is_ratio"])?));
        let current_progress = Number(
            (u.number(u.send(
                u.class("Math")?,
                "floor",
                &[Number(
                    (u.number(
                        u.plus(u.path(this, &["_data", "current_progress"])?, Number(0.005)),
                    )) / (0.1),
                )],
            )?)) * (0.1),
        );
        let required = Number(
            (u.number(u.send(
                u.class("Math")?,
                "floor",
                &[Number(
                    (u.number(u.plus(u.path(this, &["_data", "required"])?, Number(0.005))))
                        / (0.1),
                )],
            )?)) * (0.1),
        );
        let progress_label: Value =
            if !u.equals(Number(f64::from(u.int(current_progress))), current_progress) {
                u.coerce(
                    u.send(current_progress, "toFixed", &[Number(1.0)])?,
                    Kind::String,
                )
            } else {
                u.coerce(u.send(current_progress, "toString", &[])?, Kind::String)
            };
        u.set(
            u.get(this, "textField")?,
            "defaultTextFormat",
            u.send(u.get(this, "textField")?, "getTextFormat", &[])?,
        )?;
        if (!(u.truth(is_ratio))) || (u.compare(required, Number(10.0), Comparison::Less)) {
            u.set(u.get(this, "textField")?, "text", progress_label)?;
        } else {
            u.set(
                u.get(this, "textField")?,
                "text",
                u.plus(progress_label, u.text("%")),
            )?;
        }
        u.set(u.get(this, "questIcon")?, "visible", Flag(true))?;
        u.send(
            u.get(this, "questIcon")?,
            "gotoAndStop",
            &[u.plus(u.path(this, &["_data", "quest_icon"])?, Number(1.0))],
        )?;
        u.set(
            u.get(this, "sectionIndicator")?,
            "useSections",
            Flag(!(u.truth(is_ratio))),
        )?;
        u.set(u.get(this, "sectionIndicator")?, "minimum", Number(0.0))?;
        u.set(u.get(this, "sectionIndicator")?, "maximum", required)?;
        u.set(u.get(this, "sectionIndicator")?, "value", current_progress)?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "scaleform.clik.controls.ListItemRenderer", &[])?;
        u.set(
            u.get(this, "sectionIndicator")?,
            "renderer",
            u.text("SectionRenderer"),
        )?;
        u.send(u.get(this, "questIcon")?, "stop", &[])?;
        Ok(Undefined)
    }
}

pub mod task_renderer_hud {
    use super::*;
    pub const TASK_RENDERER_HUD: Panel = Panel {
        name: "survarium.quest.TaskRendererHUD",
        base: "scaleform.clik.controls.ListItemRenderer",
        interfaces: &[],
        shared: &[],
        instance: &[
            Field("selectSprite", Kind::Reference),
            Write("data", set_data),
            Method("configUI", config_ui),
            Method("updateText", update_text),
        ],
        start: None,
        create: None,
    };

    fn set_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let data = Value::arg(args, 0);
        u.base_set(
            this,
            "scaleform.clik.controls.ListItemRenderer",
            "data",
            data,
        )?;
        u.send(this, "invalidateData", &[])?;
        Ok(Undefined)
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(
            this,
            "scaleform.clik.controls.ListItemRenderer",
            "configUI",
            &[],
        )?;
        u.send(u.get(this, "constraints")?, "removeAllElements", &[])?;
        u.set(this, "constraintsDisabled", Flag(true))?;
        u.set(this, "preventAutosizing", Flag(true))?;
        let style = u.construct(u.class("StyleSheet")?, &[])?;
        let style_object = u.construct(u.class("Object")?, &[])?;
        u.set(style_object, "color", u.text("#5b6261"))?;
        u.set(style_object, "size", Number(7.0))?;
        u.set(style_object, "fontSize", Number(7.0))?;
        u.send(style, "setStyle", &[u.text("small"), style_object])?;
        u.set(u.get(this, "textField")?, "styleSheet", style)?;
        Ok(Undefined)
    }

    fn update_text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.truth(u.get(this, "_label")?) {
            u.set(this, "visible", Flag(true))?;
            if !u.equals(
                u.path(this, &["textField", "text"])?,
                u.get(this, "_label")?,
            ) {
                u.set(u.get(this, "textField")?, "height", Number(28.0))?;
                u.set(
                    u.get(this, "textField")?,
                    "autoSize",
                    u.get(u.class("TextFieldAutoSize")?, "RIGHT")?,
                )?;
                u.set(
                    u.get(this, "textField")?,
                    "text",
                    u.cast(u.get(this, "_label")?, u.class("String")?),
                )?;
                u.set(
                    u.get(this, "textField")?,
                    "y",
                    Number(
                        (((86.0) - (u.number(u.path(this, &["textField", "textHeight"])?)))
                            / (2.0))
                            - (5.0),
                    ),
                )?;
                u.set(
                    u.get(this, "selectSprite")?,
                    "height",
                    u.path(this, &["textField", "textHeight"])?,
                )?;
            }
        } else {
            u.set(this, "visible", Flag(false))?;
        }
        Ok(Undefined)
    }
}
