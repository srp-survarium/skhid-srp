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
            u.get(this, "_stage")?,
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
        let dest = u.send(ref_sprite, "localToGlobal", &[origin])?;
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
            (u.number(u.plus(u.get(dest, "x")?, offset_x)))
                - (u.number(u.path(this, &["_stage", "mouseX"])?)),
        ))));
        let dst_y = Number(f64::from(u.int(Number(
            (u.number(u.plus(u.get(dest, "y")?, offset_y)))
                - (u.number(u.path(this, &["_stage", "mouseY"])?)),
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

        let drop_event: Value;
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
        let mut is_valid_drop = Flag(false);
        let drop_target = u.cast(
            u.send(
                this,
                "findSpriteAncestorOf",
                &[u.path(this, &["_dragTarget", "dropTarget"])?],
            )?,
            u.class("scaleform.clik.interfaces.IDragSlot")?,
        );
        if ((!drop_target.missing())
            && (u.is(drop_target, u.class("scaleform.clik.interfaces.IDragSlot")?)))
            && (!u.equals(drop_target, u.get(this, "_origDragSlot")?))
        {
            drop_event = u.construct(
                u.class("scaleform.clik.events.DragEvent")?,
                &[
                    u.text("drop"),
                    u.get(this, "_dragData")?,
                    u.get(this, "_origDragSlot")?,
                    drop_target,
                    u.get(this, "_dragTarget")?,
                ],
            )?;
            is_valid_drop = Flag(u.truth(u.send(drop_target, "handleDropEvent", &[drop_event])?));
        }
        u.send(u.get(this, "_dragTarget")?, "stopDrag", &[])?;
        u.set(
            u.get(this, "_dragTarget")?,
            "mouseEnabled",
            u.set(u.get(this, "_dragTarget")?, "mouseChildren", Flag(true))?,
        )?;
        u.set(
            u.cast(u.get(this, "_dragTarget")?, u.class("MovieClip")?),
            "trackAsMenu",
            Flag(false),
        )?;
        u.send(
            u.get(this, "_dragCanvas")?,
            "removeChild",
            &[u.get(this, "_dragTarget")?],
        )?;
        let drag_end_event = u.construct(
            u.class("scaleform.clik.events.DragEvent")?,
            &[
                u.text("dragEnd"),
                u.get(this, "_dragData")?,
                u.get(this, "_origDragSlot")?,
                drop_target,
                u.get(this, "_dragTarget")?,
            ],
        )?;
        if u.is(u.get(e, "target")?, u.class("Stage")?) {
            is_valid_drop = Flag(true);
            u.send(
                u.get(this, "_origDragSlot")?,
                "handleDropEvent",
                &[drag_end_event],
            )?;
        }
        u.send(
            u.get(this, "_origDragSlot")?,
            "handleDragEndEvent",
            &[drag_end_event, is_valid_drop],
        )?;
        u.send(
            u.get(this, "_origDragSlot")?,
            "dispatchEvent",
            &[drag_end_event],
        )?;
        u.set(this, "_dragTarget", Null)?;
        u.set(this, "_origDragSlot", Null)?;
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

pub mod drag_manager_login_menu {
    use super::*;
    pub const DRAG_MANAGER_LOGIN_MENU: Panel = Panel {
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
            u.get(this, "_stage")?,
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
        let dest = u.send(ref_sprite, "localToGlobal", &[origin])?;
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
            (u.number(u.plus(u.get(dest, "x")?, offset_x)))
                - (u.number(u.path(this, &["_stage", "mouseX"])?)),
        ))));
        let dst_y = Number(f64::from(u.int(Number(
            (u.number(u.plus(u.get(dest, "y")?, offset_y)))
                - (u.number(u.path(this, &["_stage", "mouseY"])?)),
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

        let drop_event: Value;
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
        let mut is_valid_drop = Flag(false);
        let drop_target = u.cast(
            u.send(
                this,
                "findSpriteAncestorOf",
                &[u.path(this, &["_dragTarget", "dropTarget"])?],
            )?,
            u.class("scaleform.clik.interfaces.IDragSlot")?,
        );
        if ((!drop_target.missing())
            && (u.is(drop_target, u.class("scaleform.clik.interfaces.IDragSlot")?)))
            && (!u.equals(drop_target, u.get(this, "_origDragSlot")?))
        {
            drop_event = u.construct(
                u.class("scaleform.clik.events.DragEvent")?,
                &[
                    u.text("drop"),
                    u.get(this, "_dragData")?,
                    u.get(this, "_origDragSlot")?,
                    drop_target,
                    u.get(this, "_dragTarget")?,
                ],
            )?;
            is_valid_drop = Flag(u.truth(u.send(drop_target, "handleDropEvent", &[drop_event])?));
        }
        u.send(u.get(this, "_dragTarget")?, "stopDrag", &[])?;
        u.set(
            u.get(this, "_dragTarget")?,
            "mouseEnabled",
            u.set(u.get(this, "_dragTarget")?, "mouseChildren", Flag(true))?,
        )?;
        u.set(
            u.cast(u.get(this, "_dragTarget")?, u.class("MovieClip")?),
            "trackAsMenu",
            Flag(false),
        )?;
        u.send(
            u.get(this, "_dragCanvas")?,
            "removeChild",
            &[u.get(this, "_dragTarget")?],
        )?;
        let drag_end_event = u.construct(
            u.class("scaleform.clik.events.DragEvent")?,
            &[
                u.text("dragEnd"),
                u.get(this, "_dragData")?,
                u.get(this, "_origDragSlot")?,
                drop_target,
                u.get(this, "_dragTarget")?,
            ],
        )?;
        if u.is(u.get(e, "target")?, u.class("Stage")?) {
            is_valid_drop = Flag(true);
            u.send(
                u.get(this, "_origDragSlot")?,
                "handleDropEvent",
                &[drag_end_event],
            )?;
        }
        u.send(
            u.get(this, "_origDragSlot")?,
            "handleDragEndEvent",
            &[drag_end_event, is_valid_drop],
        )?;
        u.send(
            u.get(this, "_origDragSlot")?,
            "dispatchEvent",
            &[drag_end_event],
        )?;
        u.set(this, "_dragTarget", Null)?;
        u.set(this, "_origDragSlot", Null)?;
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

pub mod focus_handler {
    use super::*;
    pub const FOCUS_HANDLER: Panel = Panel {
        name: "scaleform.clik.managers.FocusHandler",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("initialized", Kind::Boolean),
            Field("instance", Kind::Reference),
            Method("getInstance", get_instance),
            Method("init", init),
        ],
        instance: &[
            Field("_stage", Kind::Reference),
            Field("currentFocusLookup", Kind::Reference),
            Field("actualFocusLookup", Kind::Reference),
            Field("preventStageFocusChanges", Kind::Boolean),
            Field("mouseDown", Kind::Boolean),
            Write("stage", set_stage),
            Method("getFocus", get_focus),
            Method("setFocus", set_focus),
            Method("setSystemFocus", set_system_focus),
            Method("getSystemFocus", get_system_focus),
            Method("clearFocusPrevention", clear_focus_prevention),
            Method("input", input),
            Method("trackMouseDown", track_mouse_down),
            Method("handleInput", handle_input),
            Method("handleMouseFocusChange", handle_mouse_focus_change),
            Method("handleFocusChange", handle_focus_change),
            Method("updateActualFocus", update_actual_focus),
            Method("handleTextFieldInput", handle_text_field_input),
        ],
        start: None,
        create: Some(build),
    };

    fn get_instance(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.get(this, "instance")?.missing() {
            u.set(
                this,
                "instance",
                u.construct(u.class("scaleform.clik.managers.FocusHandler")?, &[])?,
            )?;
        }
        u.get(this, "instance")
    }

    fn init(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let stage = Value::arg(args, 0);

        if u.truth(u.get(this, "initialized")?) {
            return Ok(Undefined);
        }
        let focus_handler = u.send(
            u.class("scaleform.clik.managers.FocusHandler")?,
            "getInstance",
            &[],
        )?;
        u.set(focus_handler, "stage", stage)?;
        u.set(
            u.class("scaleform.gfx.FocusManager")?,
            "alwaysEnableArrowKeys",
            Flag(true),
        )?;
        u.set(
            u.class("scaleform.gfx.FocusManager")?,
            "disableFocusKeys",
            Flag(true),
        )?;
        u.set(this, "initialized", Flag(true))?;
        Ok(Undefined)
    }

    fn set_stage(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);

        if u.get(this, "_stage")?.missing() {
            u.set(this, "_stage", value)?;
        }
        u.set(u.get(this, "_stage")?, "stageFocusRect", Flag(false))?;
        if u.truth(u.get(u.class("scaleform.gfx.Extensions")?, "enabled")?) {
            u.send(
                u.get(this, "_stage")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
                    u.get(this, "trackMouseDown")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
            u.send(
                u.get(this, "_stage")?,
                "addEventListener",
                &[
                    u.get(u.class("MouseEvent")?, "MOUSE_UP")?,
                    u.get(this, "trackMouseDown")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
        }
        u.send(
            u.get(this, "_stage")?,
            "addEventListener",
            &[
                u.get(u.class("FocusEvent")?, "FOCUS_IN")?,
                u.get(this, "updateActualFocus")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            u.get(this, "_stage")?,
            "addEventListener",
            &[
                u.get(u.class("FocusEvent")?, "FOCUS_OUT")?,
                u.get(this, "updateActualFocus")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            u.get(this, "_stage")?,
            "addEventListener",
            &[
                u.get(u.class("FocusEvent")?, "KEY_FOCUS_CHANGE")?,
                u.get(this, "handleMouseFocusChange")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            u.get(this, "_stage")?,
            "addEventListener",
            &[
                u.get(u.class("FocusEvent")?, "MOUSE_FOCUS_CHANGE")?,
                u.get(this, "handleMouseFocusChange")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        let input_delegate = u.send(
            u.class("scaleform.clik.managers.InputDelegate")?,
            "getInstance",
            &[],
        )?;
        u.send(input_delegate, "initialize", &[u.get(this, "_stage")?])?;
        u.send(
            input_delegate,
            "addEventListener",
            &[
                u.text("input"),
                u.get(this, "handleInput")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn get_focus(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let focus_group_idx = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        Ok(u.cast(
            u.send(
                u.get(this, "currentFocusLookup")?,
                "getValue",
                &[focus_group_idx],
            )?,
            u.class("DisplayObject")?,
        ))
    }

    fn set_focus(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let mut focus = Value::arg(args, 0);
        let focus_group_idx = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(0.0))) as u32,
        ));
        let mouse_change = Flag(u.truth(args.get(2).copied().unwrap_or(Flag(false))));

        let mut focus_component = Null;

        let controller_mask: Value;
        let num_controllers: Value;
        let mut i: Value;
        let mut controller_value: Value;
        let focus_param = focus;
        if !focus.missing() {
            loop {
                u.iteration()?;
                focus_component = u.cast(focus, u.class("scaleform.clik.core.UIComponent")?);
                if focus_component.missing() {
                    break;
                }
                if !u.get(focus_component, "focusTarget")?.missing() {
                    focus = u.get(focus_component, "focusTarget")?;
                    continue;
                }
                break;
            }
        }
        if !focus_component.missing() && u.equals(u.get(focus_component, "focusable")?, Flag(false))
        {
            focus = Null;
        }
        let spr = u.cast(focus, u.class("Sprite")?);
        if ((u.truth(spr)) && (u.truth(mouse_change)))
            && (u.equals(u.get(spr, "tabEnabled")?, Flag(false)))
        {
            focus = Null;
        }
        if (u.truth(u.get(
            u.class("scaleform.clik.core.CLIK")?,
            "disableNullFocusMoves",
        )?)) && ((focus.missing()) || (u.equals(focus, u.get(this, "_stage")?)))
        {
            return Ok(Undefined);
        }
        let actual_focus = u.cast(
            u.send(
                u.get(this, "actualFocusLookup")?,
                "getValue",
                &[focus_group_idx],
            )?,
            u.class("DisplayObject")?,
        );
        let mut current_focus = u.cast(
            u.send(
                u.get(this, "currentFocusLookup")?,
                "getValue",
                &[focus_group_idx],
            )?,
            u.class("DisplayObject")?,
        );
        if !u.equals(current_focus, focus) {
            focus_component = u.cast(current_focus, u.class("scaleform.clik.core.UIComponent")?);
            if !focus_component.missing() {
                {
                    let target_obj = focus_component;
                    u.set(
                        target_obj,
                        "focused",
                        Number(f64::from(
                            u.int(u.get(target_obj, "focused")?)
                                & u.int(Number(f64::from(!u.int(Number(f64::from(
                                    (1_i32).wrapping_shl(u.int(focus_group_idx) as u32),
                                )))))),
                        )),
                    )?
                };
            }
            if !current_focus.missing() {
                u.send(
                    current_focus,
                    "dispatchEvent",
                    &[u.construct(
                        u.class("scaleform.clik.events.FocusHandlerEvent")?,
                        &[
                            u.text("CLIK_focusOut"),
                            Flag(true),
                            Flag(false),
                            focus_group_idx,
                        ],
                    )?],
                )?;
            }
            current_focus = focus;
            u.send(
                u.get(this, "currentFocusLookup")?,
                "setValue",
                &[focus_group_idx, focus],
            )?;
            focus_component = u.cast(current_focus, u.class("scaleform.clik.core.UIComponent")?);
            if !focus_component.missing() {
                {
                    let target_obj = focus_component;
                    u.set(
                        target_obj,
                        "focused",
                        Number(f64::from(
                            u.int(u.get(target_obj, "focused")?)
                                | u.int(Number(f64::from(
                                    (1_i32).wrapping_shl(u.int(focus_group_idx) as u32),
                                ))),
                        )),
                    )?
                };
            }
            if !current_focus.missing() {
                u.send(
                    current_focus,
                    "dispatchEvent",
                    &[u.construct(
                        u.class("scaleform.clik.events.FocusHandlerEvent")?,
                        &[
                            u.text("CLIK_focusIn"),
                            Flag(true),
                            Flag(false),
                            focus_group_idx,
                        ],
                    )?],
                )?;
            }
        }
        let is_actual_focus_text_field = Flag(u.is(actual_focus, u.class("TextField")?));
        let is_current_focus_ui_component =
            Flag(u.is(current_focus, u.class("scaleform.clik.core.UIComponent")?));
        if (!u.equals(actual_focus, current_focus))
            && ((!(u.truth(is_actual_focus_text_field)))
                || ((u.truth(is_actual_focus_text_field))
                    && (!(u.truth(is_current_focus_ui_component)))))
        {
            if ((u.is(focus_param, u.class("TextField")?)) && (!u.equals(focus_param, focus)))
                && (focus.missing())
            {
                focus = focus_param;
            }
            u.set(this, "preventStageFocusChanges", Flag(true))?;
            if u.truth(u.get(u.class("scaleform.gfx.Extensions")?, "isScaleform")?) {
                controller_mask = Number(u.number(u.send(
                    u.class("scaleform.gfx.FocusManager")?,
                    "getControllerMaskByFocusGroup",
                    &[focus_group_idx],
                )?));
                num_controllers = Number(f64::from(
                    u.int(u.get(u.class("scaleform.gfx.Extensions")?, "numControllers")?) as u32,
                ));
                i = Number(0.0);

                while u.compare(i, num_controllers, Comparison::Less) {
                    u.iteration()?;
                    controller_value = Flag(!u.equals(
                        Number(f64::from(
                            u.int(Number(f64::from(
                                (u.int(controller_mask)).wrapping_shr(u.int(i) as u32),
                            ))) & 1_i32,
                        )),
                        Number(0.0),
                    ));
                    if u.truth(controller_value) {
                        u.send(
                            this,
                            "setSystemFocus",
                            &[u.cast(focus, u.class("InteractiveObject")?), i],
                        )?;
                    }
                    i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
                }
            } else {
                u.send(
                    this,
                    "setSystemFocus",
                    &[u.cast(focus, u.class("InteractiveObject")?)],
                )?;
            }
            u.send(
                u.get(this, "_stage")?,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "ENTER_FRAME")?,
                    u.get(this, "clearFocusPrevention")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn set_system_focus(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let new_focus = Value::arg(args, 0);
        let controller_idx = Number(f64::from(
            u.int(args.get(1).copied().unwrap_or(Number(0.0))) as u32,
        ));
        if u.truth(u.get(u.class("scaleform.gfx.Extensions")?, "isScaleform")?) {
            u.send(
                u.class("scaleform.gfx.FocusManager")?,
                "setFocus",
                &[new_focus, controller_idx],
            )?;
        } else {
            u.set(u.get(this, "_stage")?, "focus", new_focus)?;
        }
        Ok(Undefined)
    }

    fn get_system_focus(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let controller_idx = Number(f64::from(
            u.int(args.first().copied().unwrap_or(Number(0.0))) as u32,
        ));
        if u.truth(u.get(u.class("scaleform.gfx.Extensions")?, "isScaleform")?) {
            return u.send(
                u.class("scaleform.gfx.FocusManager")?,
                "getFocus",
                &[controller_idx],
            );
        }
        u.get(u.get(this, "_stage")?, "focus")
    }

    fn clear_focus_prevention(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "preventStageFocusChanges", Flag(false))?;
        u.send(
            u.get(this, "_stage")?,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "clearFocusPrevention")?,
                Flag(false),
            ],
        )?;
        Ok(Undefined)
    }

    fn input(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let details = Value::arg(args, 0);

        let event = u.construct(
            u.class("scaleform.clik.events.InputEvent")?,
            &[u.text("input"), details],
        )?;
        u.send(this, "handleInput", &[event])?;
        Ok(Undefined)
    }

    fn track_mouse_down(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let e = Value::arg(args, 0);
        u.set(this, "mouseDown", u.get(e, "buttonDown")?)?;
        Ok(Undefined)
    }

    fn handle_input(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let focus_prop: Value;
        let controller_idx = Number(u.number(u.path(event, &["details", "controllerIndex"])?));
        let focus_group_idx = Number(u.number(u.send(
            u.class("scaleform.gfx.FocusManager")?,
            "getControllerFocusGroup",
            &[controller_idx],
        )?));
        let mut component = u.cast(
            u.send(
                u.get(this, "currentFocusLookup")?,
                "getValue",
                &[focus_group_idx],
            )?,
            u.class("InteractiveObject")?,
        );
        if component.missing() {
            component = u.get(this, "_stage")?;
        }
        let new_event = u.cast(
            u.send(event, "clone", &[])?,
            u.class("scaleform.clik.events.InputEvent")?,
        );
        let ok = Flag(u.truth(u.send(component, "dispatchEvent", &[new_event])?));
        if (!(u.truth(ok))) || (u.truth(u.get(new_event, "handled")?)) {
            return Ok(Undefined);
        }
        if u.equals(u.path(event, &["details", "value"])?, u.text("keyUp")) {
            return Ok(Undefined);
        }
        let nav = u.coerce(u.path(event, &["details", "navEquivalent"])?, Kind::String);
        if nav.missing() {
            return Ok(Undefined);
        }
        let mut focused_element = u.cast(
            u.send(
                u.get(this, "currentFocusLookup")?,
                "getValue",
                &[focus_group_idx],
            )?,
            u.class("InteractiveObject")?,
        );
        let actual_focus = u.cast(
            u.send(
                u.get(this, "actualFocusLookup")?,
                "getValue",
                &[focus_group_idx],
            )?,
            u.class("InteractiveObject")?,
        );
        let stage_focused_element = u.send(this, "getSystemFocus", &[focus_group_idx])?;
        if ((u.is(actual_focus, u.class("TextField")?))
            && (u.equals(actual_focus, focused_element)))
            && (u.truth(u.send(this, "handleTextFieldInput", &[nav, controller_idx])?))
        {
            return Ok(Undefined);
        }
        if (u.is(actual_focus, u.class("TextField")?))
            && (u.truth(u.send(this, "handleTextFieldInput", &[nav, controller_idx])?))
        {
            return Ok(Undefined);
        }
        let dir_x = Flag(u.truth({
            let test = Flag(u.equals(
                nav,
                u.get(u.class("scaleform.clik.constants.NavigationCode")?, "LEFT")?,
            ));
            if u.truth(test) {
                test
            } else {
                Flag(u.equals(
                    nav,
                    u.get(u.class("scaleform.clik.constants.NavigationCode")?, "RIGHT")?,
                ))
            }
        }));
        let dir_y = Flag(u.truth({
            let test = Flag(u.equals(
                nav,
                u.get(u.class("scaleform.clik.constants.NavigationCode")?, "UP")?,
            ));
            if u.truth(test) {
                test
            } else {
                u.get(u.class("scaleform.clik.constants.NavigationCode")?, "DOWN")?
            }
        }));
        if focused_element.missing()
            && (u.truth(stage_focused_element))
            && (u.is(
                stage_focused_element,
                u.class("scaleform.clik.core.UIComponent")?,
            ))
        {
            focused_element = u.cast(
                stage_focused_element,
                u.class("scaleform.clik.core.UIComponent")?,
            );
        }
        if focused_element.missing()
            && (u.truth(actual_focus))
            && (u.is(actual_focus, u.class("scaleform.clik.core.UIComponent")?))
        {
            focused_element = u.cast(actual_focus, u.class("scaleform.clik.core.UIComponent")?);
        }
        if focused_element.missing() {
            return Ok(Undefined);
        }
        let mut focus_context = u.get(focused_element, "parent")?;
        let mut focus_mode = u.text("default");
        if (u.truth(dir_x)) || (u.truth(dir_y)) {
            focus_prop = u.coerce(
                if u.truth(dir_x) {
                    u.text("focusModeHorizontal")
                } else {
                    u.text("focusModeVertical")
                },
                Kind::String,
            );

            while !focus_context.missing() {
                u.iteration()?;
                if u.has(focus_prop, focus_context) {
                    focus_mode = u.coerce(u.at(focus_context, focus_prop)?, Kind::String);
                    if (!focus_mode.missing()) && (!u.equals(focus_mode, u.text("default"))) {
                        break;
                    }
                    focus_context = u.get(focus_context, "parent")?;
                    continue;
                }
                break;
            }
        }
        if (u.is(actual_focus, u.class("TextField")?))
            && (u.equals(u.get(actual_focus, "parent")?, focused_element))
        {
            focused_element = u.send(this, "getSystemFocus", &[controller_idx])?;
        }
        let new_focus = u.send(
            u.class("scaleform.gfx.FocusManager")?,
            "findFocus",
            &[
                nav,
                Null,
                Flag(u.equals(focus_mode, u.text("loop"))),
                focused_element,
                Flag(false),
                controller_idx,
            ],
        )?;
        if !new_focus.missing() {
            u.send(this, "setFocus", &[new_focus, focus_group_idx])?;
        }
        Ok(Undefined)
    }

    fn handle_mouse_focus_change(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        u.send(
            this,
            "handleFocusChange",
            &[
                u.cast(u.get(event, "target")?, u.class("InteractiveObject")?),
                u.cast(
                    u.get(event, "relatedObject")?,
                    u.class("InteractiveObject")?,
                ),
                event,
            ],
        )?;
        Ok(Undefined)
    }

    fn handle_focus_change(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let old_focus = Value::arg(args, 0);
        let new_focus = Value::arg(args, 1);
        let event = Value::arg(args, 2);

        let focus_tf: Value;
        if (u.truth(u.get(this, "mouseDown")?)) && (u.is(new_focus, u.class("TextField")?)) {
            u.send(event, "preventDefault", &[])?;
            return Ok(Undefined);
        }
        if (u.truth(u.get(
            u.class("scaleform.clik.core.CLIK")?,
            "disableDynamicTextFieldFocus",
        )?)) && (u.is(new_focus, u.class("TextField")?))
        {
            focus_tf = u.cast(new_focus, u.class("TextField")?);
            if u.equals(u.get(focus_tf, "type")?, u.text("dynamic")) {
                u.send(event, "stopImmediatePropagation", &[])?;
                u.send(event, "stopPropagation", &[])?;
                u.send(event, "preventDefault", &[])?;
                return Ok(Undefined);
            }
        }
        if u.is(new_focus, u.class("scaleform.clik.core.UIComponent")?) {
            u.send(event, "preventDefault", &[])?;
        }
        if ((u.is(old_focus, u.class("TextField")?)) && (new_focus.missing()))
            && (u.truth(u.get(
                u.class("scaleform.clik.core.CLIK")?,
                "disableTextFieldToNullFocusMoves",
            )?))
        {
            u.send(event, "preventDefault", &[])?;
            return Ok(Undefined);
        }
        let sf_event = u.cast(event, u.class("scaleform.gfx.FocusEventEx")?);
        let controller_idx = Number(f64::from(u.int(if sf_event.missing() {
            Number(0.0)
        } else {
            u.get(sf_event, "controllerIdx")?
        }) as u32));
        let focus_group_idx = Number(f64::from(u.int(u.send(
            u.class("scaleform.gfx.FocusManager")?,
            "getControllerFocusGroup",
            &[controller_idx],
        )?) as u32));
        u.send(
            u.get(this, "actualFocusLookup")?,
            "setValue",
            &[focus_group_idx, new_focus],
        )?;
        u.send(
            this,
            "setFocus",
            &[
                new_focus,
                focus_group_idx,
                Flag(u.equals(
                    u.get(event, "type")?,
                    u.get(u.class("FocusEvent")?, "MOUSE_FOCUS_CHANGE")?,
                )),
            ],
        )?;
        Ok(Undefined)
    }

    fn update_actual_focus(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        let old_focus: Value;
        let new_focus: Value;

        if u.equals(
            u.get(event, "type")?,
            u.get(u.class("FocusEvent")?, "FOCUS_IN")?,
        ) {
            old_focus = u.cast(
                u.get(event, "relatedObject")?,
                u.class("InteractiveObject")?,
            );
            new_focus = u.cast(u.get(event, "target")?, u.class("InteractiveObject")?);
        } else {
            old_focus = u.cast(u.get(event, "target")?, u.class("InteractiveObject")?);
            new_focus = u.cast(
                u.get(event, "relatedObject")?,
                u.class("InteractiveObject")?,
            );
        }
        if u.equals(
            u.get(event, "type")?,
            u.get(u.class("FocusEvent")?, "FOCUS_OUT")?,
        ) && u.truth(u.get(this, "preventStageFocusChanges")?)
        {
            u.send(event, "stopImmediatePropagation", &[])?;
            u.send(event, "stopPropagation", &[])?;
        }
        let sf_event = u.cast(event, u.class("scaleform.gfx.FocusEventEx")?);
        let controller_idx = Number(f64::from(u.int(if sf_event.missing() {
            Number(0.0)
        } else {
            u.get(sf_event, "controllerIdx")?
        }) as u32));
        let focus_group_idx = Number(f64::from(u.int(u.send(
            u.class("scaleform.gfx.FocusManager")?,
            "getControllerFocusGroup",
            &[controller_idx],
        )?) as u32));
        u.send(
            u.get(this, "actualFocusLookup")?,
            "setValue",
            &[focus_group_idx, new_focus],
        )?;
        let current_focus = u.cast(
            u.send(
                u.get(this, "currentFocusLookup")?,
                "getValue",
                &[focus_group_idx],
            )?,
            u.class("InteractiveObject")?,
        );
        if ((((!new_focus.missing()) && (u.is(new_focus, u.class("TextField")?)))
            && (!u.get(new_focus, "parent")?.missing()))
            && (u.equals(current_focus, u.get(new_focus, "parent")?)))
            && (u.equals(current_focus, old_focus))
        {
            return Ok(Undefined);
        }
        let is_actual_focus_text_field = Flag(u.is(new_focus, u.class("TextField")?));
        let is_current_focus_ui_component =
            Flag(u.is(current_focus, u.class("scaleform.clik.core.UIComponent")?));
        if !u.equals(new_focus, current_focus)
            && ((!((u.truth(is_actual_focus_text_field))
                && (u.truth(is_current_focus_ui_component))))
                || (new_focus.missing()))
            && ((!(u.truth(u.get(this, "preventStageFocusChanges")?)))
                || (u.truth(is_actual_focus_text_field)))
        {
            u.send(this, "setFocus", &[new_focus, focus_group_idx])?;
        }
        Ok(Undefined)
    }

    fn handle_text_field_input(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let nav = u.coerce(Value::arg(args, 0), Kind::String);
        let controller_idx = Number(f64::from(u.int(Value::arg(args, 1)) as u32));

        let actual_focus = u.cast(
            u.send(
                u.get(this, "actualFocusLookup")?,
                "getValue",
                &[controller_idx],
            )?,
            u.class("TextField")?,
        );
        if actual_focus.missing() {
            return Ok(Flag(false));
        }
        let position = Number(f64::from(u.int(u.get(actual_focus, "caretIndex")?)));

        {
            let case_value = nav;
            let choice = if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "UP")?
            {
                0
            } else if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "LEFT")?
            {
                1
            } else if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "DOWN")?
            {
                2
            } else if case_value
                == u.get(u.class("scaleform.clik.constants.NavigationCode")?, "RIGHT")?
            {
                3
            } else {
                4
            };
            if choice == 0 && !(u.truth(u.get(actual_focus, "multiline")?)) {
                return Ok(Flag(false));
            }
            if choice <= 1 {
                return Ok(Flag(u.compare(position, Number(0.0), Comparison::Greater)));
            }
            if choice <= 2 && !(u.truth(u.get(actual_focus, "multiline")?)) {
                return Ok(Flag(false));
            }
            if choice <= 3 {
                return Ok(Flag(u.compare(
                    position,
                    u.get(actual_focus, "length")?,
                    Comparison::Less,
                )));
            }
        }
        Ok(Flag(false))
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "Object", &[])?;
        u.set(
            this,
            "currentFocusLookup",
            u.construct(u.class("scaleform.clik.utils.WeakRefDictionary")?, &[])?,
        )?;
        u.set(
            this,
            "actualFocusLookup",
            u.construct(u.class("scaleform.clik.utils.WeakRefDictionary")?, &[])?,
        )?;
        Ok(Undefined)
    }
}

pub mod input_delegate {
    use super::*;
    pub const INPUT_DELEGATE: Panel = Panel {
        name: "scaleform.clik.managers.InputDelegate",
        base: "EventDispatcher",
        interfaces: &[],
        shared: &[
            Field("GAMEPAD_A", Kind::Uint),
            Field("GAMEPAD_B", Kind::Uint),
            Field("GAMEPAD_X", Kind::Uint),
            Field("GAMEPAD_Y", Kind::Uint),
            Field("GAMEPAD_L1", Kind::Uint),
            Field("GAMEPAD_L2", Kind::Uint),
            Field("GAMEPAD_L3", Kind::Uint),
            Field("GAMEPAD_R1", Kind::Uint),
            Field("GAMEPAD_R2", Kind::Uint),
            Field("GAMEPAD_R3", Kind::Uint),
            Field("GAMEPAD_START", Kind::Uint),
            Field("GAMEPAD_BACK", Kind::Uint),
            Field("instance", Kind::Reference),
            Field("MAX_KEY_CODES", Kind::Uint),
            Field("KEY_PRESSED", Kind::Uint),
            Field("KEY_SUPRESSED", Kind::Uint),
            Method("getInstance", get_instance),
        ],
        instance: &[
            Field("stage", Kind::Reference),
            Field("externalInputHandler", Kind::Reference),
            Field("keyHash", Kind::Reference),
            Method("initialize", initialize),
            Method("setKeyRepeat", set_key_repeat),
            Method("inputToNav", input_to_nav),
            Method("readInput", read_input),
            Method("handleKeyDown", handle_key_down),
            Method("handleKeyUp", handle_key_up),
            Method("handleKeyPress", handle_key_press),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn get_instance(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if u.get(this, "instance")?.missing() {
            u.set(
                this,
                "instance",
                u.construct(u.class("scaleform.clik.managers.InputDelegate")?, &[])?,
            )?;
        }
        u.get(this, "instance")
    }

    fn initialize(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let stage = Value::arg(args, 0);
        u.set(this, "stage", stage)?;
        u.send(
            stage,
            "addEventListener",
            &[
                u.get(u.class("KeyboardEvent")?, "KEY_DOWN")?,
                u.get(this, "handleKeyDown")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        u.send(
            stage,
            "addEventListener",
            &[
                u.get(u.class("KeyboardEvent")?, "KEY_UP")?,
                u.get(this, "handleKeyUp")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }

    fn set_key_repeat(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let code = Number(u.number(Value::arg(args, 0)));
        let repeat = Flag(u.truth(Value::arg(args, 1)));
        let controller_index = Number(f64::from(
            u.int(args.get(2).copied().unwrap_or(Number(0.0))) as u32,
        ));

        let index = Number(f64::from(u.int(u.plus(
            Number(
                (u.number(controller_index))
                    * (u.number(u.get(
                        u.class("scaleform.clik.managers.InputDelegate")?,
                        "MAX_KEY_CODES",
                    )?)),
            ),
            code,
        )) as u32));
        if u.truth(repeat) {
            {
                let target_obj = u.get(this, "keyHash")?;
                let key_at = index;
                u.put(
                    target_obj,
                    key_at,
                    Number(f64::from(
                        u.int(u.at(target_obj, key_at)?)
                            & u.int(Number(f64::from(!u.int(u.get(
                                u.class("scaleform.clik.managers.InputDelegate")?,
                                "KEY_SUPRESSED",
                            )?)))),
                    )),
                )?
            };
        } else {
            {
                let target_obj = u.get(this, "keyHash")?;
                let key_at = index;
                u.put(
                    target_obj,
                    key_at,
                    Number(f64::from(
                        u.int(u.at(target_obj, key_at)?)
                            | u.int(u.get(
                                u.class("scaleform.clik.managers.InputDelegate")?,
                                "KEY_SUPRESSED",
                            )?),
                    )),
                )?
            };
        }
        Ok(Undefined)
    }

    fn input_to_nav(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let type_ = u.coerce(Value::arg(args, 0), Kind::String);
        let code = Number(u.number(Value::arg(args, 1)));
        let shift_key = Flag(u.truth(args.get(2).copied().unwrap_or(Flag(false))));
        let value = args.get(3).copied().unwrap_or(Null);
        if !u.get(this, "externalInputHandler")?.missing() {
            return Ok(u.coerce(
                u.send(this, "externalInputHandler", &[type_, code, value])?,
                Kind::String,
            ));
        }
        if u.equals(type_, u.text("key")) {
            {
                let case_value = code;
                let choice = if case_value == u.get(u.class("Keyboard")?, "UP")? {
                    0
                } else if case_value == u.get(u.class("Keyboard")?, "DOWN")? {
                    1
                } else if case_value == u.get(u.class("Keyboard")?, "LEFT")? {
                    2
                } else if case_value == u.get(u.class("Keyboard")?, "RIGHT")? {
                    3
                } else if case_value == u.get(u.class("Keyboard")?, "ENTER")? {
                    4
                } else if case_value == u.get(u.class("Keyboard")?, "SPACE")? {
                    5
                } else if case_value == u.get(u.class("Keyboard")?, "BACKSPACE")? {
                    6
                } else if case_value == u.get(u.class("Keyboard")?, "TAB")? {
                    7
                } else if case_value == u.get(u.class("Keyboard")?, "HOME")? {
                    8
                } else if case_value == u.get(u.class("Keyboard")?, "END")? {
                    9
                } else if case_value == u.get(u.class("Keyboard")?, "PAGE_DOWN")? {
                    10
                } else if case_value == u.get(u.class("Keyboard")?, "PAGE_UP")? {
                    11
                } else if case_value == u.get(u.class("Keyboard")?, "ESCAPE")? {
                    12
                } else if case_value
                    == u.get(
                        u.class("scaleform.clik.managers.InputDelegate")?,
                        "GAMEPAD_A",
                    )?
                {
                    13
                } else if case_value
                    == u.get(
                        u.class("scaleform.clik.managers.InputDelegate")?,
                        "GAMEPAD_B",
                    )?
                {
                    14
                } else if case_value
                    == u.get(
                        u.class("scaleform.clik.managers.InputDelegate")?,
                        "GAMEPAD_X",
                    )?
                {
                    15
                } else if case_value
                    == u.get(
                        u.class("scaleform.clik.managers.InputDelegate")?,
                        "GAMEPAD_Y",
                    )?
                {
                    16
                } else if case_value
                    == u.get(
                        u.class("scaleform.clik.managers.InputDelegate")?,
                        "GAMEPAD_L1",
                    )?
                {
                    17
                } else if case_value
                    == u.get(
                        u.class("scaleform.clik.managers.InputDelegate")?,
                        "GAMEPAD_L2",
                    )?
                {
                    18
                } else if case_value
                    == u.get(
                        u.class("scaleform.clik.managers.InputDelegate")?,
                        "GAMEPAD_L3",
                    )?
                {
                    19
                } else if case_value
                    == u.get(
                        u.class("scaleform.clik.managers.InputDelegate")?,
                        "GAMEPAD_R1",
                    )?
                {
                    20
                } else if case_value
                    == u.get(
                        u.class("scaleform.clik.managers.InputDelegate")?,
                        "GAMEPAD_R2",
                    )?
                {
                    21
                } else if case_value
                    == u.get(
                        u.class("scaleform.clik.managers.InputDelegate")?,
                        "GAMEPAD_R3",
                    )?
                {
                    22
                } else if case_value
                    == u.get(
                        u.class("scaleform.clik.managers.InputDelegate")?,
                        "GAMEPAD_START",
                    )?
                {
                    23
                } else if case_value
                    == u.get(
                        u.class("scaleform.clik.managers.InputDelegate")?,
                        "GAMEPAD_BACK",
                    )?
                {
                    24
                } else {
                    25
                };
                if choice == 0 {
                    return Ok(u.coerce(
                        u.get(u.class("scaleform.clik.constants.NavigationCode")?, "UP")?,
                        Kind::String,
                    ));
                }
                if choice <= 1 {
                    return Ok(u.coerce(
                        u.get(u.class("scaleform.clik.constants.NavigationCode")?, "DOWN")?,
                        Kind::String,
                    ));
                }
                if choice <= 2 {
                    return Ok(u.coerce(
                        u.get(u.class("scaleform.clik.constants.NavigationCode")?, "LEFT")?,
                        Kind::String,
                    ));
                }
                if choice <= 3 {
                    return Ok(u.coerce(
                        u.get(u.class("scaleform.clik.constants.NavigationCode")?, "RIGHT")?,
                        Kind::String,
                    ));
                }
                if choice <= 5 {
                    return Ok(u.coerce(
                        u.get(u.class("scaleform.clik.constants.NavigationCode")?, "ENTER")?,
                        Kind::String,
                    ));
                }
                if choice <= 6 {
                    return Ok(u.coerce(
                        u.get(u.class("scaleform.clik.constants.NavigationCode")?, "BACK")?,
                        Kind::String,
                    ));
                }
                if choice <= 7 {
                    if u.truth(shift_key) {
                        return Ok(u.coerce(
                            u.get(
                                u.class("scaleform.clik.constants.NavigationCode")?,
                                "SHIFT_TAB",
                            )?,
                            Kind::String,
                        ));
                    }
                    return Ok(u.coerce(
                        u.get(u.class("scaleform.clik.constants.NavigationCode")?, "TAB")?,
                        Kind::String,
                    ));
                }
                if choice <= 8 {
                    return Ok(u.coerce(
                        u.get(u.class("scaleform.clik.constants.NavigationCode")?, "HOME")?,
                        Kind::String,
                    ));
                }
                if choice <= 9 {
                    return Ok(u.coerce(
                        u.get(u.class("scaleform.clik.constants.NavigationCode")?, "END")?,
                        Kind::String,
                    ));
                }
                if choice <= 10 {
                    return Ok(u.coerce(
                        u.get(
                            u.class("scaleform.clik.constants.NavigationCode")?,
                            "PAGE_DOWN",
                        )?,
                        Kind::String,
                    ));
                }
                if choice <= 11 {
                    return Ok(u.coerce(
                        u.get(
                            u.class("scaleform.clik.constants.NavigationCode")?,
                            "PAGE_UP",
                        )?,
                        Kind::String,
                    ));
                }
                if choice <= 12 {
                    return Ok(u.coerce(
                        u.get(
                            u.class("scaleform.clik.constants.NavigationCode")?,
                            "ESCAPE",
                        )?,
                        Kind::String,
                    ));
                }
                if choice <= 13 {
                    return Ok(u.coerce(
                        u.get(
                            u.class("scaleform.clik.constants.NavigationCode")?,
                            "GAMEPAD_A",
                        )?,
                        Kind::String,
                    ));
                }
                if choice <= 14 {
                    return Ok(u.coerce(
                        u.get(
                            u.class("scaleform.clik.constants.NavigationCode")?,
                            "GAMEPAD_B",
                        )?,
                        Kind::String,
                    ));
                }
                if choice <= 15 {
                    return Ok(u.coerce(
                        u.get(
                            u.class("scaleform.clik.constants.NavigationCode")?,
                            "GAMEPAD_X",
                        )?,
                        Kind::String,
                    ));
                }
                if choice <= 16 {
                    return Ok(u.coerce(
                        u.get(
                            u.class("scaleform.clik.constants.NavigationCode")?,
                            "GAMEPAD_Y",
                        )?,
                        Kind::String,
                    ));
                }
                if choice <= 17 {
                    return Ok(u.coerce(
                        u.get(
                            u.class("scaleform.clik.constants.NavigationCode")?,
                            "GAMEPAD_L1",
                        )?,
                        Kind::String,
                    ));
                }
                if choice <= 18 {
                    return Ok(u.coerce(
                        u.get(
                            u.class("scaleform.clik.constants.NavigationCode")?,
                            "GAMEPAD_L2",
                        )?,
                        Kind::String,
                    ));
                }
                if choice <= 19 {
                    return Ok(u.coerce(
                        u.get(
                            u.class("scaleform.clik.constants.NavigationCode")?,
                            "GAMEPAD_L3",
                        )?,
                        Kind::String,
                    ));
                }
                if choice <= 20 {
                    return Ok(u.coerce(
                        u.get(
                            u.class("scaleform.clik.constants.NavigationCode")?,
                            "GAMEPAD_R1",
                        )?,
                        Kind::String,
                    ));
                }
                if choice <= 21 {
                    return Ok(u.coerce(
                        u.get(
                            u.class("scaleform.clik.constants.NavigationCode")?,
                            "GAMEPAD_R2",
                        )?,
                        Kind::String,
                    ));
                }
                if choice <= 22 {
                    return Ok(u.coerce(
                        u.get(
                            u.class("scaleform.clik.constants.NavigationCode")?,
                            "GAMEPAD_R3",
                        )?,
                        Kind::String,
                    ));
                }
                if choice <= 23 {
                    return Ok(u.coerce(
                        u.get(
                            u.class("scaleform.clik.constants.NavigationCode")?,
                            "GAMEPAD_START",
                        )?,
                        Kind::String,
                    ));
                }
                if choice <= 24 {
                    return Ok(u.coerce(
                        u.get(
                            u.class("scaleform.clik.constants.NavigationCode")?,
                            "GAMEPAD_BACK",
                        )?,
                        Kind::String,
                    ));
                }
            }
        }
        Ok(Null)
    }

    fn read_input(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Null)
    }

    fn handle_key_down(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let sf_event = u.cast(event, u.class("scaleform.gfx.KeyboardEventEx")?);
        let controller_idx = Number(f64::from(u.int(if sf_event.missing() {
            Number(0.0)
        } else {
            u.get(sf_event, "controllerIdx")?
        }) as u32));
        let code = Number(u.number(u.get(event, "keyCode")?));
        let key_state_index = Number(f64::from(u.int(u.plus(
            Number(
                (u.number(controller_idx))
                    * (u.number(u.get(
                        u.class("scaleform.clik.managers.InputDelegate")?,
                        "MAX_KEY_CODES",
                    )?)),
            ),
            code,
        )) as u32));
        let key_state = Number(f64::from(
            u.int(u.at(u.get(this, "keyHash")?, key_state_index)?) as u32,
        ));
        if u.truth(Number(f64::from(
            u.int(key_state)
                & u.int(u.get(
                    u.class("scaleform.clik.managers.InputDelegate")?,
                    "KEY_PRESSED",
                )?),
        ))) {
            if u.equals(
                Number(f64::from(
                    u.int(key_state)
                        & u.int(u.get(
                            u.class("scaleform.clik.managers.InputDelegate")?,
                            "KEY_SUPRESSED",
                        )?),
                )),
                Number(0.0),
            ) {
                u.send(
                    this,
                    "handleKeyPress",
                    &[
                        u.text("keyHold"),
                        code,
                        controller_idx,
                        u.get(event, "ctrlKey")?,
                        u.get(event, "altKey")?,
                        u.get(event, "shiftKey")?,
                    ],
                )?;
            }
        } else {
            u.send(
                this,
                "handleKeyPress",
                &[
                    u.text("keyDown"),
                    code,
                    controller_idx,
                    u.get(event, "ctrlKey")?,
                    u.get(event, "altKey")?,
                    u.get(event, "shiftKey")?,
                ],
            )?;
            {
                let target_obj = u.get(this, "keyHash")?;
                let key_at = key_state_index;
                u.put(
                    target_obj,
                    key_at,
                    Number(f64::from(
                        u.int(u.at(target_obj, key_at)?)
                            | u.int(u.get(
                                u.class("scaleform.clik.managers.InputDelegate")?,
                                "KEY_PRESSED",
                            )?),
                    )),
                )?
            };
        }
        Ok(Undefined)
    }

    fn handle_key_up(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let sf_event = u.cast(event, u.class("scaleform.gfx.KeyboardEventEx")?);
        let controller_idx = Number(f64::from(u.int(if sf_event.missing() {
            Number(0.0)
        } else {
            u.get(sf_event, "controllerIdx")?
        }) as u32));
        let code = Number(u.number(u.get(event, "keyCode")?));
        let key_state_index = Number(f64::from(u.int(u.plus(
            Number(
                (u.number(controller_idx))
                    * (u.number(u.get(
                        u.class("scaleform.clik.managers.InputDelegate")?,
                        "MAX_KEY_CODES",
                    )?)),
            ),
            code,
        )) as u32));
        {
            let target_obj = u.get(this, "keyHash")?;
            let key_at = key_state_index;
            u.put(
                target_obj,
                key_at,
                Number(f64::from(
                    u.int(u.at(target_obj, key_at)?)
                        & u.int(Number(f64::from(!u.int(u.get(
                            u.class("scaleform.clik.managers.InputDelegate")?,
                            "KEY_PRESSED",
                        )?)))),
                )),
            )?
        };
        u.send(
            this,
            "handleKeyPress",
            &[
                u.text("keyUp"),
                code,
                controller_idx,
                u.get(event, "ctrlKey")?,
                u.get(event, "altKey")?,
                u.get(event, "shiftKey")?,
            ],
        )?;
        Ok(Undefined)
    }

    fn handle_key_press(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let type_ = u.coerce(Value::arg(args, 0), Kind::String);
        let code = Number(u.number(Value::arg(args, 1)));
        let controller_idx = Number(u.number(Value::arg(args, 2)));
        let ctrl = Flag(u.truth(Value::arg(args, 3)));
        let alt = Flag(u.truth(Value::arg(args, 4)));
        let shift = Flag(u.truth(Value::arg(args, 5)));

        let details = u.construct(
            u.class("scaleform.clik.ui.InputDetails")?,
            &[
                u.text("key"),
                code,
                type_,
                u.send(this, "inputToNav", &[u.text("key"), code, shift])?,
                controller_idx,
                ctrl,
                alt,
                shift,
            ],
        )?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("scaleform.clik.events.InputEvent")?,
                &[u.text("input"), details],
            )?],
        )?;
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "GAMEPAD_A", Number(96.0))?;
        u.set(this, "GAMEPAD_B", Number(97.0))?;
        u.set(this, "GAMEPAD_X", Number(98.0))?;
        u.set(this, "GAMEPAD_Y", Number(99.0))?;
        u.set(this, "GAMEPAD_L1", Number(100.0))?;
        u.set(this, "GAMEPAD_L2", Number(101.0))?;
        u.set(this, "GAMEPAD_L3", Number(102.0))?;
        u.set(this, "GAMEPAD_R1", Number(103.0))?;
        u.set(this, "GAMEPAD_R2", Number(104.0))?;
        u.set(this, "GAMEPAD_R3", Number(105.0))?;
        u.set(this, "GAMEPAD_START", Number(106.0))?;
        u.set(this, "GAMEPAD_BACK", Number(107.0))?;
        u.set(this, "MAX_KEY_CODES", Number(1000.0))?;
        u.set(this, "KEY_PRESSED", Number(1.0))?;
        u.set(this, "KEY_SUPRESSED", Number(2.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.base_init(this, "EventDispatcher", &[])?;
        u.set(this, "keyHash", u.list(&[]))?;
        Ok(Undefined)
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
        let mut p = u.construct(u.class("Point")?, &[x, y])?;
        p = u.send(scope_, "localToGlobal", &[p])?;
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
