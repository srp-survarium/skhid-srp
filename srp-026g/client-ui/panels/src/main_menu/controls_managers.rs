use super::*;

pub mod pop_up_manager {
    use super::*;
    pub const POP_UP_MANAGER: Panel = Panel {
        name: "scaleform.clik.managers.PopUpManager",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("initialized", Kind::Boolean),
            Field("_stage", Kind::Reference),
            Field("_defaultPopupCanvas", Kind::Reference),
            Field("_modalMc", Kind::Reference),
            Field("_modalBg", Kind::Reference),
            Method("init", init),
            Method("show", show),
            Method("showModal", show_modal),
            Method("handleStageAddedEvent", handle_stage_added_event),
            Method("handleRemovePopup", handle_remove_popup),
            Method("handleRemoveModalMc", handle_remove_modal_mc),
            Method("removeAddedToStageListener", remove_added_to_stage_listener),
        ],
        instance: &[],
        start: None,
        create: None,
    };

    fn init(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let stage = Value::arg(args, 0);
        if u.truth(u.get(this, "initialized")?) {
            return Ok(Undefined);
        }
        u.set(
            u.class("scaleform.clik.managers.PopUpManager")?,
            "_stage",
            stage,
        )?;
        u.set(
            this,
            "_defaultPopupCanvas",
            u.construct(u.class("MovieClip")?, &[])?,
        )?;
        u.send(
            u.get(this, "_defaultPopupCanvas")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "REMOVED")?,
                u.get(this, "handleRemovePopup")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            u.get(this, "_stage")?,
            "addChild",
            &[u.get(this, "_defaultPopupCanvas")?],
        )?;
        u.set(this, "initialized", Flag(true))?;
        Ok(Undefined)
    }

    fn show(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mc = Value::arg(args, 0);
        let x = Number(u.number(args.get(1).copied().unwrap_or(Number(0.0))));
        let y = Number(u.number(args.get(2).copied().unwrap_or(Number(0.0))));
        let mut scope_ = args.get(3).copied().unwrap_or(Null);

        if !(u.truth(u.get(this, "_stage")?)) {
            return Ok(Undefined);
        }
        if u.truth(u.get(mc, "parent")?) {
            u.send(u.get(mc, "parent")?, "removeChild", &[mc])?;
        }
        u.send(this, "handleStageAddedEvent", &[Null])?;
        u.send(u.get(this, "_defaultPopupCanvas")?, "addChild", &[mc])?;
        if !(u.truth(scope_)) {
            scope_ = u.get(this, "_stage")?;
        }
        let origin = u.send(
            scope_,
            "localToGlobal",
            &[u.construct(u.class("Point")?, &[Number(0.0), Number(0.0)])?],
        )?;
        u.set(
            u.get(this, "_defaultPopupCanvas")?,
            "scaleX",
            u.send(
                u.class("Math")?,
                "max",
                &[
                    Number(1.0),
                    Number(
                        ((u.number(u.get(
                            u.send(
                                scope_,
                                "localToGlobal",
                                &[u.construct(u.class("Point")?, &[Number(100.0), Number(0.0)])?],
                            )?,
                            "x",
                        )?)) - (u.number(u.get(origin, "x")?)))
                            / (100.0),
                    ),
                ],
            )?,
        )?;
        u.set(
            u.get(this, "_defaultPopupCanvas")?,
            "scaleY",
            u.send(
                u.class("Math")?,
                "max",
                &[
                    Number(1.0),
                    Number(
                        ((u.number(u.get(
                            u.send(
                                scope_,
                                "localToGlobal",
                                &[u.construct(u.class("Point")?, &[Number(0.0), Number(100.0)])?],
                            )?,
                            "y",
                        )?)) - (u.number(u.get(origin, "y")?)))
                            / (100.0),
                    ),
                ],
            )?,
        )?;
        let mut p = u.construct(u.class("Point")?, &[x, y])?;
        p = u.send(
            u.get(this, "_defaultPopupCanvas")?,
            "globalToLocal",
            &[u.send(scope_, "localToGlobal", &[p])?],
        )?;
        u.set(mc, "x", u.get(p, "x")?)?;
        u.set(mc, "y", u.get(p, "y")?)?;
        u.send(
            u.get(this, "_stage")?,
            "setChildIndex",
            &[
                u.get(this, "_defaultPopupCanvas")?,
                Number((u.number(u.path(this, &["_stage", "numChildren"])?)) - (1.0)),
            ],
        )?;
        u.send(
            u.get(this, "_stage")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "ADDED")?,
                u.get(
                    u.class("scaleform.clik.managers.PopUpManager")?,
                    "handleStageAddedEvent",
                )?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn show_modal(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mc = Value::arg(args, 0);
        let mc_x = Number(u.number(args.get(1).copied().unwrap_or(Number(0.0))));
        let mc_y = Number(u.number(args.get(2).copied().unwrap_or(Number(0.0))));
        let mut bg = args.get(3).copied().unwrap_or(Null);
        let controller_idx = Number(f64::from(
            u.int(args.get(4).copied().unwrap_or(Number(0.0))) as u32,
        ));
        let new_focus = args.get(5).copied().unwrap_or(Null);
        if !(u.truth(u.get(this, "_stage")?)) {
            return Ok(Undefined);
        }
        if u.truth(u.get(this, "_modalMc")?) {
            u.send(
                u.get(this, "_defaultPopupCanvas")?,
                "removeChild",
                &[u.get(this, "_modalMc")?],
            )?;
        }
        if mc.missing() {
            return Ok(Undefined);
        }
        if bg.missing() {
            bg = u.construct(u.class("Sprite")?, &[])?;
            u.send(
                u.get(bg, "graphics")?,
                "lineStyle",
                &[Number(0.0), Number(16777215.0), Number(0.0)],
            )?;
            u.send(
                u.get(bg, "graphics")?,
                "beginFill",
                &[Number(16777215.0), Number(0.0)],
            )?;
            u.send(
                u.get(bg, "graphics")?,
                "drawRect",
                &[
                    Number(0.0),
                    Number(0.0),
                    u.path(this, &["_stage", "stageWidth"])?,
                    u.path(this, &["_stage", "stageHeight"])?,
                ],
            )?;
            u.send(u.get(bg, "graphics")?, "endFill", &[])?;
        }
        u.set(this, "_modalMc", mc)?;
        u.set(this, "_modalBg", bg)?;
        u.set(u.get(this, "_modalMc")?, "x", mc_x)?;
        u.set(u.get(this, "_modalMc")?, "y", mc_y)?;
        u.send(
            u.get(this, "_defaultPopupCanvas")?,
            "addChild",
            &[u.get(this, "_modalBg")?],
        )?;
        u.send(
            u.get(this, "_defaultPopupCanvas")?,
            "addChild",
            &[u.get(this, "_modalMc")?],
        )?;
        u.send(
            u.send(
                u.class("scaleform.clik.managers.FocusHandler")?,
                "getInstance",
                &[],
            )?,
            "setFocus",
            &[new_focus, controller_idx, Flag(false)],
        )?;
        u.send(
            u.class("scaleform.gfx.FocusManager")?,
            "setModalClip",
            &[u.get(this, "_modalMc")?, controller_idx],
        )?;
        u.send(
            u.get(this, "_modalMc")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "REMOVED_FROM_STAGE")?,
                u.get(this, "handleRemoveModalMc")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            u.get(this, "_stage")?,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "ADDED")?,
                u.get(
                    u.class("scaleform.clik.managers.PopUpManager")?,
                    "handleStageAddedEvent",
                )?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn handle_stage_added_event(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "_stage")?,
            "setChildIndex",
            &[
                u.get(this, "_defaultPopupCanvas")?,
                Number((u.number(u.path(this, &["_stage", "numChildren"])?)) - (1.0)),
            ],
        )?;
        Ok(Undefined)
    }

    fn handle_remove_popup(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "removeAddedToStageListener", &[])?;
        Ok(Undefined)
    }

    fn handle_remove_modal_mc(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            u.get(this, "_modalBg")?,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "REMOVED_FROM_STAGE")?,
                u.get(this, "handleRemoveModalMc")?,
                Flag(false),
            ],
        )?;
        if u.truth(u.get(this, "_modalBg")?) {
            u.send(
                u.get(this, "_defaultPopupCanvas")?,
                "removeChild",
                &[u.get(this, "_modalBg")?],
            )?;
        }
        u.set(this, "_modalMc", Null)?;
        u.set(this, "_modalBg", Null)?;
        u.send(this, "removeAddedToStageListener", &[])?;
        Ok(Undefined)
    }

    fn remove_added_to_stage_listener(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.equals(
            u.path(this, &["_defaultPopupCanvas", "numChildren"])?,
            Number(0.0),
        )) && (u.get(this, "_modalMc")?.missing())
        {
            u.send(
                u.get(this, "_stage")?,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "ADDED")?,
                    u.get(
                        u.class("scaleform.clik.managers.PopUpManager")?,
                        "handleStageAddedEvent",
                    )?,
                    Flag(false),
                ],
            )?;
        }
        Ok(Undefined)
    }
}
