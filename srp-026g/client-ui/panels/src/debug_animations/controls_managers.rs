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
        u.send(
            u.get(this, "_dragCanvas")?,
            "addChild",
            &[u.get(this, "_dragTarget")?],
        )?;
        u.set(u.get(this, "_dragTarget")?, "x", u.get(dest, "x")?)?;
        u.set(u.get(this, "_dragTarget")?, "y", u.get(dest, "y")?)?;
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
