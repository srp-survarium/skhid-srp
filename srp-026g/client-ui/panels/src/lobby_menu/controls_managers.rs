use super::*;

pub mod drag_manager {
    use super::*;
    pub const DRAG_MANAGER: Panel = Panel {
        name: "scaleform.clik.managers.DragManager",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("_stage", Kind::Reference),
            Field("_dragCanvas", Kind::Reference),
            Field("_initialized", Kind::Boolean),
            Field("_inDrag", Kind::Boolean),
            Field("_dragData", Kind::Reference),
            Field("_dragTarget", Kind::Reference),
            Field("_origDragSlot", Kind::Reference),
            Method("init", init),
            Method("getDragCanvas", get_drag_canvas),
            Method("inDrag", in_drag),
            Method("handleStartDragEvent", handle_start_drag_event),
            Method("handleEndDragEvent", handle_end_drag_event),
            Method("handleStageAddedEvent", handle_stage_added_event),
            Method("findSpriteAncestorOf", find_sprite_ancestor_of),
            Method("cloneDisplayObjectAsSprite", clone_display_object_as_sprite),
        ],
        instance: &[],
        start: None,
        create: None,
    };

    fn init(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let stage = Value::arg(args, 0);
        let layer = args.get(1).copied().unwrap_or(Null);
        if u.truth(u.get(this, "_initialized")?) {
            return Ok(Undefined);
        }
        u.set(this, "_initialized", Flag(true))?;
        u.set(
            u.class("scaleform.clik.managers.DragManager")?,
            "_stage",
            stage,
        )?;
        u.set(this, "_dragCanvas", u.construct(u.class("Sprite")?, &[])?)?;
        u.set(
            u.get(this, "_dragCanvas")?,
            "mouseEnabled",
            u.set(u.get(this, "_dragCanvas")?, "mouseChildren", Flag(false))?,
        )?;
        u.send(
            if u.truth(layer) {
                layer
            } else {
                u.get(this, "_stage")?
            },
            "addChild",
            &[u.get(this, "_dragCanvas")?],
        )?;
        u.send(
            u.get(this, "_stage")?,
            "addEventListener",
            &[
                u.text("dragStart"),
                u.get(
                    u.class("scaleform.clik.managers.DragManager")?,
                    "handleStartDragEvent",
                )?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn get_drag_canvas(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_dragCanvas")
    }

    fn in_drag(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_inDrag")?)))
    }

    fn handle_start_drag_event(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        if (u.get(e, "dragTarget")?.missing()) || (u.get(e, "dragSprite")?.missing()) {
            return Ok(Undefined);
        }
        let ref_sprite = u.get(e, "dragSprite")?;
        u.set(this, "_dragData", u.get(e, "dragData")?)?;
        u.set(this, "_dragTarget", u.path(e, &["dragData", "dragIcon"])?)?;
        u.set(this, "_origDragSlot", u.get(e, "dragTarget")?)?;
        let origin = u.construct(
            u.class("Point")?,
            &[u.get(ref_sprite, "x")?, u.get(ref_sprite, "y")?],
        )?;
        let dest = u.send(
            u.get(this, "_dragCanvas")?,
            "globalToLocal",
            &[u.send(ref_sprite, "localToGlobal", &[origin])?],
        )?;
        let mouse = u.send(
            u.get(this, "_dragCanvas")?,
            "globalToLocal",
            &[u.construct(
                u.class("Point")?,
                &[
                    u.path(this, &["_stage", "mouseX"])?,
                    u.path(this, &["_stage", "mouseY"])?,
                ],
            )?],
        )?;
        if u.truth(u.path(this, &["_dragCanvas", "numChildren"])?) {
            u.send(u.get(this, "_dragCanvas")?, "removeChildAt", &[Number(0.0)])?;
        }
        u.send(
            u.get(this, "_dragCanvas")?,
            "addChild",
            &[u.get(this, "_dragTarget")?],
        )?;
        let mut offset_x = Number(0.0);
        let mut offset_y = Number(0.0);
        if u.truth(u.get(this, "_dragTarget")?) {
            offset_x = Number(f64::from(u.int(Number(
                (u.number(u.path(this, &["_dragTarget", "width"])?)) / (2.0),
            ))));
            offset_y = Number(f64::from(u.int(Number(
                (u.number(u.path(this, &["_dragTarget", "height"])?)) / (2.0),
            ))));
        }
        let dst_x = Number(f64::from(u.int(Number(
            (u.number(u.plus(u.get(dest, "x")?, offset_x))) - (u.number(u.get(mouse, "x")?)),
        ))));
        let dst_y = Number(f64::from(u.int(Number(
            (u.number(u.plus(u.get(dest, "y")?, offset_y))) - (u.number(u.get(mouse, "y")?)),
        ))));
        u.set(u.get(this, "_dragTarget")?, "x", u.get(dest, "x")?)?;
        u.set(u.get(this, "_dragTarget")?, "y", u.get(dest, "y")?)?;
        let limit = Number(f64::from(u.int(Number(30.0))));
        if u.compare(dst_x, limit, Comparison::Greater) {
            {
                let target_obj = u.get(this, "_dragTarget")?;
                u.set(
                    target_obj,
                    "x",
                    Number(
                        (u.number(u.get(target_obj, "x")?))
                            - ((u.number(dst_x)) - (u.number(limit))),
                    ),
                )?
            };
        }
        if u.compare(dst_y, limit, Comparison::Greater) {
            {
                let target_obj = u.get(this, "_dragTarget")?;
                u.set(
                    target_obj,
                    "y",
                    Number(
                        (u.number(u.get(target_obj, "y")?))
                            - ((u.number(dst_y)) - (u.number(limit))),
                    ),
                )?
            };
        }
        u.set(this, "_inDrag", Flag(true))?;
        u.send(
            u.get(this, "_stage")?,
            "addEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                u.get(this, "handleEndDragEvent")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        let drag_mc = u.cast(u.get(this, "_dragTarget")?, u.class("MovieClip")?);
        u.send(drag_mc, "startDrag", &[])?;
        u.set(
            drag_mc,
            "mouseEnabled",
            u.set(drag_mc, "mouseChildren", Flag(false))?,
        )?;
        u.set(drag_mc, "trackAsMenu", Flag(true))?;
        Ok(Undefined)
    }

    fn handle_end_drag_event(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);

        u.send(
            u.get(this, "_stage")?,
            "removeEventListener",
            &[
                u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                u.get(this, "handleEndDragEvent")?,
                Flag(false),
            ],
        )?;
        u.set(this, "_inDrag", Flag(false))?;
        let dragged = u.get(this, "_dragTarget")?;
        let origin = u.get(this, "_origDragSlot")?;
        let mut is_valid_drop = Flag(false);
        let drop_target = u.cast(
            u.send(
                this,
                "findSpriteAncestorOf",
                &[u.get(dragged, "dropTarget")?],
            )?,
            u.class("scaleform.clik.interfaces.IDragSlot")?,
        );
        u.send(dragged, "stopDrag", &[])?;
        u.set(
            dragged,
            "mouseEnabled",
            u.set(dragged, "mouseChildren", Flag(true))?,
        )?;
        u.set(
            u.cast(dragged, u.class("MovieClip")?),
            "trackAsMenu",
            Flag(false),
        )?;
        u.send(u.get(this, "_dragCanvas")?, "removeChild", &[dragged])?;
        u.set(this, "_dragTarget", Null)?;
        u.set(this, "_origDragSlot", Null)?;
        let drag_end_event = u.construct(
            u.class("scaleform.clik.events.DragEvent")?,
            &[
                u.text("dragEnd"),
                u.get(this, "_dragData")?,
                origin,
                drop_target,
                dragged,
            ],
        )?;
        match (|| -> Reply<Option<Value>> {
            if (!drop_target.missing()) && (!u.equals(drop_target, origin)) {
                is_valid_drop = Flag(u.truth(u.send(
                    drop_target,
                    "handleDropEvent",
                    &[u.construct(
                        u.class("scaleform.clik.events.DragEvent")?,
                        &[
                            u.text("drop"),
                            u.get(this, "_dragData")?,
                            origin,
                            drop_target,
                            dragged,
                        ],
                    )?],
                )?));
            }
            if u.is(u.get(e, "target")?, u.class("Stage")?) {
                is_valid_drop = Flag(true);
                u.send(origin, "handleDropEvent", &[drag_end_event])?;
            }
            Ok(None)
        })() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => (),
            Err(fault) if fault.fatal() => return Err(fault),
            Err(fault) => return Err(fault),
        }
        u.send(
            origin,
            "handleDragEndEvent",
            &[drag_end_event, is_valid_drop],
        )?;
        u.send(origin, "dispatchEvent", &[drag_end_event])?;
        Ok(Undefined)
    }

    fn handle_stage_added_event(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn find_sprite_ancestor_of(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let mut obj = Value::arg(args, 0);

        while (u.truth(obj)) && (!(u.is(obj, u.class("scaleform.clik.interfaces.IDragSlot")?))) {
            u.iteration()?;
            obj = u.get(obj, "parent")?;
        }
        Ok(u.cast(obj, u.class("scaleform.clik.interfaces.IDragSlot")?))
    }

    fn clone_display_object_as_sprite(_: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let original = Value::arg(args, 0);
        Ok(original)
    }
}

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
            Field("layer", Kind::Reference),
            Read("host", get_host),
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

    fn get_host(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(if u.truth(u.get(this, "layer")?) {
            u.get(this, "layer")?
        } else {
            u.get(this, "_stage")?
        })
    }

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
            u.get(this, "host")?,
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
            u.get(this, "host")?,
            "setChildIndex",
            &[
                u.get(this, "_defaultPopupCanvas")?,
                Number((u.number(u.path(this, &["host", "numChildren"])?)) - (1.0)),
            ],
        )?;
        u.send(
            u.get(this, "host")?,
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
            u.get(this, "host")?,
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
            u.get(this, "host")?,
            "setChildIndex",
            &[
                u.get(this, "_defaultPopupCanvas")?,
                Number((u.number(u.path(this, &["host", "numChildren"])?)) - (1.0)),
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
                u.get(this, "host")?,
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
