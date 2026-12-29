use super::*;

pub mod tool_tip {
    use super::*;
    pub const TOOL_TIP: Panel = Panel {
        name: "scaleform.clik.controls.ToolTip",
        base: "scaleform.clik.core.UIComponent",
        interfaces: &["scaleform.clik.interfaces.IToolTip"],
        shared: &[
            Field("_tip_interval", Kind::Reference),
            Field("_lastTarget", Kind::Reference),
            Write("delay", set_delay),
            Read("delay", get_delay),
        ],
        instance: &[
            Field("tipEnabled", Kind::Boolean),
            Field("_tip_content", Kind::Reference),
            Field("_tip_contentName", Kind::String),
            Field("_data", Kind::Reference),
            Field("_tooltipRenderer", Kind::Reference),
            Field("_tooltipRendererName", Kind::String),
            Field("_tipRenderer", Kind::Reference),
            Field("isOver", Kind::Boolean),
            Read("tooltipRendererName", get_tooltip_renderer_name),
            Write("tooltipRendererName", set_tooltip_renderer_name),
            Write("tipData", set_tip_data),
            Read("tipData", get_tip_data),
            Method("configUI", config_ui),
            Method("draw", draw),
            Method("showTip", show_tip),
            Method("handleMouseMoveOverTip", handle_mouse_move_over_tip),
            Method("handleMouseMoveOutTip", handle_mouse_move_out_tip),
            Method("handleMouseMoveTip", handle_mouse_move_tip),
            Method("handleDeleted", handle_deleted),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn set_delay(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(f64::from(u.int(Value::arg(args, 0))));
        u.set(u.get(this, "_tip_interval")?, "delay", value)?;
        Ok(Undefined)
    }

    fn get_delay(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(
            u.int(u.path(this, &["_tip_interval", "delay"])?),
        )))
    }

    fn get_tooltip_renderer_name(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(u.get(this, "_tooltipRendererName")?, Kind::String))
    }

    fn set_tooltip_renderer_name(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = u.coerce(Value::arg(args, 0), Kind::String);
        let mut class_ref = Null;
        if ((u.truth(u.get(this, "_inspector")?)) && (u.equals(value, u.text(""))))
            || (u.equals(value, u.text("")))
        {
            return Ok(Undefined);
        }
        match (|| -> Reply<Option<Value>> {
            class_ref = u.cast(u.builtin(Builtin::Definition, &[value])?, u.class("Class")?);
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(_) => {}
        }

        if !class_ref.missing() {
            u.set(this, "_tooltipRenderer", class_ref)?;
        }
        Ok(Undefined)
    }

    fn set_tip_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        if u.equals(u.get(this, "_data")?, value) {
            return Ok(Undefined);
        }
        u.set(this, "_data", value)?;
        Ok(Undefined)
    }

    fn get_tip_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_data")
    }

    fn config_ui(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.core.UIComponent", "configUI", &[])?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_OVER")?,
                u.get(this, "handleMouseMoveOverTip")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "ROLL_OUT")?,
                u.get(this, "handleMouseMoveOutTip")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "REMOVED_FROM_STAGE")?,
                u.get(this, "handleDeleted")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn draw(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_send(this, "scaleform.clik.core.UIComponent", "draw", &[])?;
        if u.truth(u.send(this, "isInvalid", &[u.text("data")])?)
            && u.truth(u.get(this, "_tooltipRenderer")?)
        {
            if u.get(this, "_data")?.missing() {
                u.send(
                    u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?,
                    "reset",
                    &[],
                )?;
            }
            if (u.truth(u.get(this, "_tipRenderer")?)) && (u.truth(u.get(this, "_data")?)) {
                u.set(u.get(this, "_tipRenderer")?, "data", u.get(this, "_data")?)?;
            }
        }
        Ok(Undefined)
    }

    fn show_tip(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "tipEnabled")?)) {
            return Ok(Undefined);
        }
        if !(u.truth(u.get(this, "_tooltipRenderer")?)) {
            return Ok(Undefined);
        }
        if !(u.truth(u.get(this, "_data")?)) {
            return Ok(Undefined);
        }
        if u.truth(u.get(this, "_tooltipRenderer")?) {
            u.set(
                this,
                "_tipRenderer",
                u.construct(u.get(this, "_tooltipRenderer")?, &[])?,
            )?;
        }
        if !(u.truth(u.get(this, "_tipRenderer")?)) {
            return Ok(Undefined);
        }
        if (!(u.truth(u.get(this, "_data")?)))
            || (u.truth(u.send(
                u.class("scaleform.clik.managers.DragManager")?,
                "inDrag",
                &[],
            )?))
        {
            u.send(
                u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?,
                "reset",
                &[],
            )?;
            return Ok(Undefined);
        }
        u.send(
            u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?,
            "reset",
            &[],
        )?;
        if !(u.truth(u.get(this, "_tip_content")?)) {
            if u.truth(u.get(this, "_data")?) {
                u.set(u.get(this, "_tipRenderer")?, "data", u.get(this, "_data")?)?;
            }
            u.set(
                this,
                "_tip_content",
                u.cast(u.get(this, "_tipRenderer")?, u.class("Sprite")?),
            )?;
            u.send(
                u.get(this, "stage")?,
                "addChild",
                &[u.get(this, "_tip_content")?],
            )?;
            u.set(u.get(this, "_tip_content")?, "mouseEnabled", Flag(false))?;
            u.set(u.get(this, "_tip_content")?, "mouseChildren", Flag(false))?;
        } else {
            u.set(
                this,
                "_tip_content",
                u.cast(u.get(this, "_tipRenderer")?, u.class("Sprite")?),
            )?;
            u.set(u.get(this, "_tipRenderer")?, "data", u.get(this, "_data")?)?;
            u.send(
                u.get(this, "stage")?,
                "addChild",
                &[u.get(this, "_tip_content")?],
            )?;
            u.set(u.get(this, "_tip_content")?, "mouseEnabled", Flag(false))?;
            u.set(u.get(this, "_tip_content")?, "mouseChildren", Flag(false))?;
        }
        u.set(
            u.get(this, "_tip_content")?,
            "x",
            u.plus(u.path(this, &["stage", "mouseX"])?, Number(20.0)),
        )?;
        u.set(
            u.get(this, "_tip_content")?,
            "y",
            u.plus(u.path(this, &["stage", "mouseY"])?, Number(20.0)),
        )?;
        if u.compare(
            u.path(this, &["_tip_content", "y"])?,
            Number(0.0),
            Comparison::Less,
        ) {
            u.set(u.get(this, "_tip_content")?, "y", Number(4.0))?;
        }
        if u.compare(
            u.path(this, &["_tip_content", "x"])?,
            Number(0.0),
            Comparison::Less,
        ) {
            u.set(u.get(this, "_tip_content")?, "x", Number(4.0))?;
        }
        if u.compare(
            u.path(this, &["_tip_content", "y"])?,
            Number(0.0),
            Comparison::Less,
        ) {
            u.set(u.get(this, "_tip_content")?, "y", Number(4.0))?;
        }
        if u.compare(
            u.plus(
                u.path(this, &["_tip_content", "x"])?,
                u.path(this, &["_tip_content", "width"])?,
            ),
            u.path(this, &["stage", "stageWidth"])?,
            Comparison::Greater,
        ) {
            u.set(
                u.get(this, "_tip_content")?,
                "x",
                u.plus(
                    Number(
                        (u.number(u.path(this, &["stage", "mouseX"])?))
                            - (u.number(u.path(this, &["_tip_content", "width"])?)),
                    ),
                    Number(4.0),
                ),
            )?;
        }
        if u.compare(
            u.plus(
                u.path(this, &["_tip_content", "y"])?,
                u.path(this, &["_tip_content", "height"])?,
            ),
            u.path(this, &["stage", "stageHeight"])?,
            Comparison::Greater,
        ) {
            u.set(
                u.get(this, "_tip_content")?,
                "y",
                Number(
                    ((u.number(u.path(this, &["stage", "mouseY"])?))
                        - (u.number(u.path(this, &["_tip_content", "height"])?)))
                        - (4.0),
                ),
            )?;
        }
        Ok(Undefined)
    }

    fn handle_mouse_move_over_tip(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if !(u.truth(u.get(this, "_tooltipRenderer")?)) {
            return Ok(Undefined);
        }
        if !(u.truth(u.send(
            u.class("scaleform.clik.managers.DragManager")?,
            "inDrag",
            &[],
        )?)) {
            if (u.truth(u.get(u.class("scaleform.clik.controls.ToolTip")?, "_lastTarget")?))
                && (!u.equals(
                    u.get(u.class("scaleform.clik.controls.ToolTip")?, "_lastTarget")?,
                    this,
                ))
            {
                u.send(
                    u.get(u.class("scaleform.clik.controls.ToolTip")?, "_lastTarget")?,
                    "handleDeleted",
                    &[Null],
                )?;
            }
            if (u.truth(u.get(this, "_tip_content")?))
                && (u.truth(u.get(this, "stage")?))
                && u.truth(u.send(
                    u.get(this, "stage")?,
                    "contains",
                    &[u.get(this, "_tip_content")?],
                )?)
            {
                u.send(
                    u.get(this, "stage")?,
                    "removeChild",
                    &[u.get(this, "_tip_content")?],
                )?;
            }
            u.set(
                u.class("scaleform.clik.controls.ToolTip")?,
                "_lastTarget",
                this,
            )?;
            u.send(
                u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?,
                "start",
                &[],
            )?;
            u.send(
                u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?,
                "addEventListener",
                &[
                    u.get(u.class("TimerEvent")?, "TIMER_COMPLETE")?,
                    u.get(this, "showTip")?,
                ],
            )?;
            u.send(event, "stopPropagation", &[])?;
        }
        u.set(this, "isOver", Flag(true))?;
        Ok(Undefined)
    }

    fn handle_mouse_move_out_tip(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "_tooltipRenderer")?)) {
            return Ok(Undefined);
        }
        u.set(this, "isOver", Flag(false))?;
        if u.truth(u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?) {
            u.send(
                u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?,
                "reset",
                &[],
            )?;
        }
        if u.truth(u.get(this, "_tip_content")?)
            && (u.truth(u.get(this, "stage")?))
            && (u.truth(u.send(
                u.get(this, "stage")?,
                "contains",
                &[u.get(this, "_tip_content")?],
            )?))
        {
            u.send(
                u.get(this, "stage")?,
                "removeChild",
                &[u.get(this, "_tip_content")?],
            )?;
        }
        if u.truth(u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?) {
            u.send(
                u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?,
                "removeEventListener",
                &[
                    u.get(u.class("TimerEvent")?, "TIMER_COMPLETE")?,
                    u.get(this, "showTip")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn handle_mouse_move_tip(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "isOver")?)) {
            return Ok(Undefined);
        }
        if !(u.truth(u.get(this, "_tipRenderer")?)) {
            return Ok(Undefined);
        }
        if u.truth(u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?) {
            u.send(
                u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?,
                "reset",
                &[],
            )?;
            u.send(
                u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?,
                "start",
                &[],
            )?;
        }
        if u.truth(u.get(this, "_tip_content")?)
            && u.truth(u.send(
                u.get(this, "stage")?,
                "contains",
                &[u.get(this, "_tip_content")?],
            )?)
        {
            u.send(
                u.get(this, "stage")?,
                "removeChild",
                &[u.get(this, "_tip_content")?],
            )?;
        }
        Ok(Undefined)
    }

    fn handle_deleted(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if ((u.truth(u.get(this, "_tip_content")?))
            && (u.truth(u.path(this, &["_tip_content", "parent"])?)))
            && (u.truth(u.send(
                u.path(this, &["_tip_content", "parent"])?,
                "contains",
                &[u.get(this, "_tip_content")?],
            )?))
        {
            u.send(
                u.path(this, &["_tip_content", "parent"])?,
                "removeChild",
                &[u.get(this, "_tip_content")?],
            )?;
        }
        if u.truth(u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?) {
            u.send(
                u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?,
                "reset",
                &[],
            )?;
            u.send(
                u.get(u.class("scaleform.clik.controls.ToolTip")?, "_tip_interval")?,
                "removeEventListener",
                &[
                    u.get(u.class("TimerEvent")?, "TIMER_COMPLETE")?,
                    u.get(this, "showTip")?,
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_tip_interval",
            u.construct(u.class("Timer")?, &[Number(300.0)])?,
        )?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "tipEnabled", Flag(true))?;
        u.set(this, "_tip_contentName", u.text("name"))?;
        u.base_init(this, "scaleform.clik.core.UIComponent", &[])?;
        u.set(
            u.class("scaleform.clik.controls.ToolTip")?,
            "delay",
            Number(300.0),
        )?;
        Ok(Undefined)
    }
}
