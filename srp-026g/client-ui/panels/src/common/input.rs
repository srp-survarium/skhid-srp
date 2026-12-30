use super::*;

pub mod display_object_ex {
    use super::*;
    pub const DISPLAY_OBJECT_EX: Panel = Panel {
        name: "scaleform.gfx.DisplayObjectEx",
        base: "Object",
        interfaces: &[],
        shared: &[
            Method("disableBatching", disable_batching),
            Method("isBatchingDisabled", is_batching_disabled),
            Method("setRendererString", set_renderer_string),
            Method("getRendererString", get_renderer_string),
            Method("setRendererFloat", set_renderer_float),
            Method("getRendererFloat", get_renderer_float),
        ],
        instance: &[],
        start: None,
        create: None,
    };

    fn disable_batching(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn is_batching_disabled(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Flag(false))
    }

    fn set_renderer_string(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn get_renderer_string(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Null)
    }

    fn set_renderer_float(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn get_renderer_float(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(u.class("Number")?, "NaN")?)))
    }
}

pub mod extensions {
    use super::*;
    pub const EXTENSIONS: Panel = Panel {
        name: "scaleform.gfx.Extensions",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("scene", Kind::Reference),
            Field("over", Kind::Reference),
            Field("kinds", Kind::Reference),
            Write("host", set_host),
            Method("observe", observe),
            Method("getTopMostEntity", get_top_most_entity),
            Field("CLIK_addedToStageCallback", Kind::Reference),
            Write("enabled", set_enabled),
            Read("enabled", get_enabled),
            Read("isScaleform", get_is_scaleform),
            Read("numControllers", get_num_controllers),
            Read("visibleRect", get_visible_rect),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn set_host(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        let mut kind: Value;
        if u.equals(u.get(this, "scene")?, value) {
            return Ok(Undefined);
        }
        if !u.get(this, "scene")?.missing() {
            {
                let iteration_values = u.get(this, "kinds")?;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    kind = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                    u.send(
                        u.get(this, "scene")?,
                        "removeEventListener",
                        &[kind, u.get(this, "observe")?, Flag(true)],
                    )?;
                    u.send(
                        u.get(this, "scene")?,
                        "removeEventListener",
                        &[kind, u.get(this, "observe")?, Flag(false)],
                    )?;
                }
            }
        }
        u.set(this, "over", Null)?;
        u.set(this, "scene", value)?;
        if !u.get(this, "scene")?.missing() {
            {
                let iteration_values = u.get(this, "kinds")?;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    kind = u.coerce(u.at(iteration_values, key_of)?, Kind::String);
                    u.send(
                        u.get(this, "scene")?,
                        "addEventListener",
                        &[
                            kind,
                            u.get(this, "observe")?,
                            Flag(true),
                            u.get(u.class("int")?, "MAX_VALUE")?,
                        ],
                    )?;
                    u.send(
                        u.get(this, "scene")?,
                        "addEventListener",
                        &[
                            kind,
                            u.get(this, "observe")?,
                            Flag(false),
                            u.get(u.class("int")?, "MAX_VALUE")?,
                        ],
                    )?;
                }
            }
        }
        Ok(Undefined)
    }

    fn observe(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if u.equals(
            u.get(event, "eventPhase")?,
            u.get(u.class("EventPhase")?, "BUBBLING_PHASE")?,
        ) {
            return Ok(Undefined);
        }
        u.set(
            this,
            "over",
            if u.equals(
                u.get(event, "type")?,
                u.get(u.class("MouseEvent")?, "MOUSE_OUT")?,
            ) {
                u.get(event, "relatedObject")?
            } else {
                u.cast(u.get(event, "target")?, u.class("DisplayObject")?)
            },
        )?;
        Ok(Undefined)
    }

    fn get_top_most_entity(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if (u.get(this, "over")?.missing())
            || (!u.equals(u.path(this, &["over", "stage"])?, u.get(this, "scene")?))
        {
            return Ok(Null);
        }
        let mut item = u.get(this, "over")?;
        while !u.equals(item, u.get(this, "scene")?) {
            u.iteration()?;
            if !(u.truth(u.get(item, "visible")?)) {
                return Ok(Null);
            }
            item = u.get(item, "parent")?;
        }
        u.get(this, "over")
    }

    fn set_enabled(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn get_enabled(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Flag(false))
    }

    fn get_is_scaleform(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Flag(false))
    }

    fn get_num_controllers(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(Number(1.0)) as u32)))
    }

    fn get_visible_rect(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.construct(
            u.class("Rectangle")?,
            &[
                Number(0.0),
                Number(0.0),
                u.path(this, &["scene", "stageWidth"])?,
                u.path(this, &["scene", "stageHeight"])?,
            ],
        )
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "kinds",
            u.list(&[
                u.get(u.class("MouseEvent")?, "MOUSE_OVER")?,
                u.get(u.class("MouseEvent")?, "MOUSE_OUT")?,
                u.get(u.class("MouseEvent")?, "MOUSE_MOVE")?,
                u.get(u.class("MouseEvent")?, "MOUSE_DOWN")?,
            ]),
        )?;
        Ok(Undefined)
    }
}

pub mod focus_event_ex {
    use super::*;
    pub const FOCUS_EVENT_EX: Panel = Panel {
        name: "scaleform.gfx.FocusEventEx",
        base: "FocusEvent",
        interfaces: &[],
        shared: &[],
        instance: &[Field("controllerIdx", Kind::Uint)],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let type_ = u.coerce(Value::arg(args, 0), Kind::String);
        u.base_init(this, "FocusEvent", &[type_])?;
        Ok(Undefined)
    }
}

pub mod focus_manager {
    use super::*;
    pub const FOCUS_MANAGER: Panel = Panel {
        name: "scaleform.gfx.FocusManager",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("owner", Kind::Reference),
            Read("host", get_host),
            Write("host", set_host),
            Method("nativeFocus", native_focus),
            Field("disableFocusKeys", Kind::Boolean),
            Field("alwaysEnableArrowKeys", Kind::Boolean),
            Field("modal", Kind::Reference),
            Read("numFocusGroups", get_num_focus_groups),
            Method("getControllerFocusGroup", get_controller_focus_group),
            Method(
                "getControllerMaskByFocusGroup",
                get_controller_mask_by_focus_group,
            ),
            Method("setControllerFocusGroup", set_controller_focus_group),
            Method("getFocusGroupMask", get_focus_group_mask),
            Method("setFocusGroupMask", set_focus_group_mask),
            Method("getFocus", get_focus),
            Method("setFocus", set_focus),
            Method("getModalClip", get_modal_clip),
            Method("setModalClip", set_modal_clip),
            Method("collect", collect),
            Method("findFocus", find_focus),
            Method("moveFocus", move_focus),
        ],
        instance: &[],
        start: None,
        create: None,
    };

    fn get_host(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "owner")
    }

    fn set_host(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        if u.equals(value, u.get(this, "owner")?) {
            return Ok(Undefined);
        }
        if u.truth(u.get(this, "owner")?) {
            u.send(
                u.get(this, "owner")?,
                "removeEventListener",
                &[
                    u.get(u.class("FocusEvent")?, "KEY_FOCUS_CHANGE")?,
                    u.get(this, "nativeFocus")?,
                    Flag(true),
                ],
            )?;
            u.send(
                u.get(this, "owner")?,
                "removeEventListener",
                &[
                    u.get(u.class("FocusEvent")?, "KEY_FOCUS_CHANGE")?,
                    u.get(this, "nativeFocus")?,
                ],
            )?;
        }
        u.set(this, "owner", value)?;
        if u.truth(u.get(this, "owner")?) {
            u.send(
                u.get(this, "owner")?,
                "addEventListener",
                &[
                    u.get(u.class("FocusEvent")?, "KEY_FOCUS_CHANGE")?,
                    u.get(this, "nativeFocus")?,
                    Flag(true),
                    Number(100.0),
                ],
            )?;
            u.send(
                u.get(this, "owner")?,
                "addEventListener",
                &[
                    u.get(u.class("FocusEvent")?, "KEY_FOCUS_CHANGE")?,
                    u.get(this, "nativeFocus")?,
                    Flag(false),
                    Number(100.0),
                ],
            )?;
        }
        Ok(Undefined)
    }

    fn native_focus(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if !(u.truth(u.get(this, "disableFocusKeys")?)) {
            return Ok(Undefined);
        }
        u.send(event, "preventDefault", &[])?;
        u.send(event, "stopImmediatePropagation", &[])?;
        Ok(Undefined)
    }

    fn get_num_focus_groups(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(Number(1.0)) as u32)))
    }

    fn get_controller_focus_group(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Number(0.0))
    }

    fn get_controller_mask_by_focus_group(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let group = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        Ok(Number(f64::from(u.int(if u.equals(group, Number(0.0)) {
            Number(1.0)
        } else {
            Number(0.0)
        }) as u32)))
    }

    fn set_controller_focus_group(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let index = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let group = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        Ok(Flag(u.truth({
            let test = Flag(u.equals(index, Number(0.0)));
            if !u.truth(test) {
                test
            } else {
                Flag(u.equals(group, Number(0.0)))
            }
        })))
    }

    fn get_focus_group_mask(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Number(f64::from(u.int(Number(1.0)) as u32)))
    }

    fn set_focus_group_mask(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn get_focus(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(if u.truth(u.get(this, "host")?) {
            u.path(this, &["host", "focus"])?
        } else {
            Null
        })
    }

    fn set_focus(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let target = Value::arg(args, 0);
        if (u.truth(target)) && (u.truth(u.get(target, "stage")?)) {
            u.set(this, "host", u.get(target, "stage")?)?;
        }
        if (u.truth(u.get(this, "host")?))
            && ((!(u.truth(target))) || (u.truth(u.get(target, "stage")?)))
        {
            u.set(u.get(this, "host")?, "focus", target)?;
        }
        Ok(Undefined)
    }

    fn get_modal_clip(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(
            if (u.truth(u.get(this, "modal")?)) && (u.truth(u.path(this, &["modal", "stage"])?)) {
                u.get(this, "modal")?
            } else {
                Null
            },
        )
    }

    fn set_modal_clip(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let target = Value::arg(args, 0);
        u.set(this, "modal", target)?;
        if (u.truth(target)) && (u.truth(u.get(target, "stage")?)) {
            u.set(this, "host", u.get(target, "stage")?)?;
        }
        Ok(Undefined)
    }

    fn collect(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let root = Value::arg(args, 0);
        let choices = Value::arg(args, 1);

        let mut child: Value;
        let mut r: Value;
        if !(u.truth(u.get(root, "tabChildren")?)) {
            return Ok(Undefined);
        }
        let mut i = Number(0.0);
        while u.compare(i, u.get(root, "numChildren")?, Comparison::Less) {
            u.iteration()?;
            child = u.cast(
                u.send(root, "getChildAt", &[i])?,
                u.class("InteractiveObject")?,
            );
            if (!(u.truth(child))) || (!(u.truth(u.get(child, "visible")?))) {
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                continue;
            }
            if (u.is(child, u.class("TextField")?))
                && (!u.equals(
                    u.get(u.cast(child, u.class("TextField")?), "type")?,
                    u.get(u.class("TextFieldType")?, "INPUT")?,
                ))
            {
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                continue;
            }
            if u.truth(u.get(child, "tabEnabled")?) {
                r = u.send(child, "getBounds", &[u.get(this, "host")?])?;
                u.send(
                    choices,
                    "push",
                    &[u.record(&[
                        ("target", child),
                        ("x", u.get(r, "x")?),
                        ("y", u.get(r, "y")?),
                        ("order", u.get(child, "tabIndex")?),
                    ])],
                )?;
            } else if u.is(child, u.class("DisplayObjectContainer")?) {
                u.send(
                    this,
                    "collect",
                    &[u.cast(child, u.class("DisplayObjectContainer")?), choices],
                )?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(Undefined)
    }

    fn find_focus(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let direction = u.coerce(Value::arg(args, 0), Kind::String);
        let mut parent = args.get(1).copied().unwrap_or(Null);
        let loop_ = Flag(u.truth(args.get(2).copied().unwrap_or(Flag(false))));
        let start = args.get(3).copied().unwrap_or(Null);

        let mut target: Value;
        let mut next: Value;

        let mut dx: Value;
        let mut dy: Value;
        let mut along: Value;
        let mut distance: Value;
        if (((((!u.equals(direction, u.text("tab")))
            && (!u.equals(direction, u.text("shifttab"))))
            && (!u.equals(direction, u.text("up"))))
            && (!u.equals(direction, u.text("down"))))
            && (!u.equals(direction, u.text("left"))))
            && (!u.equals(direction, u.text("right")))
        {
            return Ok(Null);
        }
        if (u.truth(start)) && (u.truth(u.get(start, "stage")?)) {
            u.set(this, "host", u.get(start, "stage")?)?;
        }
        if !(u.truth(parent)) {
            parent = {
                let test = u.send(this, "getModalClip", &[])?;
                if u.truth(test) {
                    test
                } else {
                    u.get(this, "host")?
                }
            };
        }
        if !(u.truth(parent)) {
            return Ok(Null);
        }
        let choices = u.list(&[]);
        u.send(this, "collect", &[parent, choices])?;
        if !(u.truth(u.get(choices, "length")?)) {
            return Ok(Null);
        }
        u.send(
            choices,
            "sortOn",
            &[
                u.list(&[u.text("order"), u.text("y"), u.text("x")]),
                u.list(&[
                    u.get(u.class("Array")?, "NUMERIC")?,
                    u.get(u.class("Array")?, "NUMERIC")?,
                    u.get(u.class("Array")?, "NUMERIC")?,
                ]),
            ],
        )?;
        let mut current = Number(f64::from(u.int(Number(-1.0))));
        let mut i = Number(0.0);
        while u.compare(i, u.get(choices, "length")?, Comparison::Less) {
            u.iteration()?;
            target = u.get(u.at(choices, i)?, "target")?;
            if (u.equals(target, start))
                || (((u.truth(start)) && (u.is(target, u.class("DisplayObjectContainer")?)))
                    && (u.truth(u.send(
                        u.cast(target, u.class("DisplayObjectContainer")?),
                        "contains",
                        &[start],
                    )?)))
            {
                current = Number(f64::from(u.int(i)));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        if ((u.equals(direction, u.text("tab"))) || (u.equals(direction, u.text("shifttab"))))
            || (u.compare(current, Number(0.0), Comparison::Less))
        {
            next = Number(f64::from(u.int(
                if u.equals(direction, u.text("shifttab")) {
                    Number((u.number(current)) - (1.0))
                } else {
                    u.plus(current, Number(1.0))
                },
            )));
            if u.compare(next, Number(0.0), Comparison::Less) {
                next = Number(f64::from(
                    u.int(Number((u.number(u.get(choices, "length")?)) - (1.0))),
                ));
            }
            return u.get(
                u.at(
                    choices,
                    Number((u.number(next)) % (u.number(u.get(choices, "length")?))),
                )?,
                "target",
            );
        }
        let horizontal = Flag(u.truth({
            let test = Flag(u.equals(direction, u.text("left")));
            if u.truth(test) {
                test
            } else {
                Flag(u.equals(direction, u.text("right")))
            }
        }));
        let sign = Number(f64::from(u.int(
            if (u.equals(direction, u.text("left"))) || (u.equals(direction, u.text("up"))) {
                Number(-1.0)
            } else {
                Number(1.0)
            },
        )));
        let mut best = Number(f64::INFINITY);
        let mut candidate = Null;
        i = Number(0.0);
        while u.compare(i, u.get(choices, "length")?, Comparison::Less) {
            u.iteration()?;
            if u.equals(i, current) {
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                continue;
            }
            dx = Number(
                (u.number(u.get(u.at(choices, i)?, "x")?))
                    - (u.number(u.get(u.at(choices, current)?, "x")?)),
            );
            dy = Number(
                (u.number(u.get(u.at(choices, i)?, "y")?))
                    - (u.number(u.get(u.at(choices, current)?, "y")?)),
            );
            along =
                Number((u.number(sign)) * (u.number(if u.truth(horizontal) { dx } else { dy })));
            if u.compare(along, Number(0.0), Comparison::LessEqual) {
                if !(u.truth(loop_)) {
                    i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
                    continue;
                }
                along = Number(u.number(u.plus(
                    along,
                    if u.truth(horizontal) {
                        u.path(this, &["host", "stageWidth"])?
                    } else {
                        u.path(this, &["host", "stageHeight"])?
                    },
                )));
            }
            distance = Number(u.number(u.plus(
                along,
                Number(
                    (2.0)
                        * (u.number(u.send(
                            u.class("Math")?,
                            "abs",
                            &[if u.truth(horizontal) { dy } else { dx }],
                        )?)),
                ),
            )));
            if u.compare(distance, best, Comparison::Less) {
                best = Number(u.number(distance));
                candidate = u.get(u.at(choices, i)?, "target")?;
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0))));
        }
        Ok(candidate)
    }

    fn move_focus(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let direction = u.coerce(Value::arg(args, 0), Kind::String);
        let start = args.get(1).copied().unwrap_or(Null);
        let include_all = Flag(u.truth(args.get(2).copied().unwrap_or(Flag(false))));
        let index = Number(f64::from(
            u.int(args.get(3).copied().unwrap_or(Number(0.0))) as u32,
        ));

        let target = u.send(
            this,
            "findFocus",
            &[
                direction,
                Null,
                Flag(true),
                {
                    let test = start;
                    if u.truth(test) {
                        test
                    } else {
                        u.send(this, "getFocus", &[])?
                    }
                },
                include_all,
                index,
            ],
        )?;
        if u.truth(target) {
            u.send(this, "setFocus", &[target])?;
        }
        Ok(target)
    }
}

pub mod interactive_object_ex {
    use super::*;
    pub const INTERACTIVE_OBJECT_EX: Panel = Panel {
        name: "scaleform.gfx.InteractiveObjectEx",
        base: "scaleform.gfx.DisplayObjectEx",
        interfaces: &[],
        shared: &[
            Method("setHitTestDisable", set_hit_test_disable),
            Method("getHitTestDisable", get_hit_test_disable),
            Method("setTopmostLevel", set_topmost_level),
            Method("getTopmostLevel", get_topmost_level),
        ],
        instance: &[],
        start: None,
        create: None,
    };

    fn set_hit_test_disable(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn get_hit_test_disable(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Flag(false))
    }

    fn set_topmost_level(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn get_topmost_level(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Flag(false))
    }
}

pub mod keyboard_event_ex {
    use super::*;
    pub const KEYBOARD_EVENT_EX: Panel = Panel {
        name: "scaleform.gfx.KeyboardEventEx",
        base: "KeyboardEvent",
        interfaces: &[],
        shared: &[],
        instance: &[Field("controllerIdx", Kind::Uint)],
        start: None,
        create: Some(build),
    };

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let type_ = u.coerce(Value::arg(args, 0), Kind::String);
        u.base_init(this, "KeyboardEvent", &[type_])?;
        Ok(Undefined)
    }
}

pub mod mouse_cursor_event {
    use super::*;
    pub const MOUSE_CURSOR_EVENT: Panel = Panel {
        name: "scaleform.gfx.MouseCursorEvent",
        base: "Event",
        interfaces: &[],
        shared: &[Field("CURSOR_CHANGE", Kind::String)],
        instance: &[Field("cursor", Kind::String), Field("mouseIdx", Kind::Uint)],
        start: Some(init_shared),
        create: Some(build),
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "CURSOR_CHANGE", u.text("mouseCursorChange"))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "cursor", u.text("auto"))?;
        u.base_init(
            this,
            "Event",
            &[u.text("MouseCursorEvent"), Flag(false), Flag(true)],
        )?;
        Ok(Undefined)
    }
}

pub mod mouse_event_ex {
    use super::*;
    pub const MOUSE_EVENT_EX: Panel = Panel {
        name: "scaleform.gfx.MouseEventEx",
        base: "MouseEvent",
        interfaces: &[],
        shared: &[
            Field("LEFT_BUTTON", Kind::Uint),
            Field("RIGHT_BUTTON", Kind::Uint),
            Field("MIDDLE_BUTTON", Kind::Uint),
        ],
        instance: &[
            Field("mouseIdx", Kind::Uint),
            Field("nestingIdx", Kind::Uint),
            Field("buttonIdx", Kind::Uint),
        ],
        start: Some(init_shared),
        create: Some(build),
    };

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "RIGHT_BUTTON", Number(1.0))?;
        u.set(this, "MIDDLE_BUTTON", Number(2.0))?;
        Ok(Undefined)
    }

    fn build(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let type_ = u.coerce(Value::arg(args, 0), Kind::String);
        u.base_init(this, "MouseEvent", &[type_])?;
        Ok(Undefined)
    }
}

pub mod text_field_ex {
    use super::*;
    pub const TEXT_FIELD_EX: Panel = Panel {
        name: "scaleform.gfx.TextFieldEx",
        base: "scaleform.gfx.InteractiveObjectEx",
        interfaces: &[],
        shared: &[
            Field("VALIGN_NONE", Kind::String),
            Field("VALIGN_TOP", Kind::String),
            Field("VALIGN_CENTER", Kind::String),
            Field("VALIGN_BOTTOM", Kind::String),
            Field("TEXTAUTOSZ_NONE", Kind::String),
            Field("TEXTAUTOSZ_SHRINK", Kind::String),
            Field("TEXTAUTOSZ_FIT", Kind::String),
            Method("appendHtml", append_html),
            Method("setIMEEnabled", set_ime_enabled),
            Method("setVerticalAlign", set_vertical_align),
            Method("getVerticalAlign", get_vertical_align),
            Method("setTextAutoSize", set_text_auto_size),
            Method("getTextAutoSize", get_text_auto_size),
            Method("setImageSubstitutions", set_image_substitutions),
            Method("updateImageSubstitution", update_image_substitution),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn append_html(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let field = Value::arg(args, 0);
        if !field.missing() {
            let text = u.plus(u.get(field, "htmlText")?, Value::arg(args, 1));
            u.set(field, "htmlText", text)?;
        }
        Ok(Undefined)
    }

    fn set_ime_enabled(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let field = Value::arg(args, 0);
        if !field.missing() {
            u.set(field, "imeEnabled", Value::arg(args, 1))?;
        }
        Ok(Undefined)
    }

    fn set_vertical_align(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let field = Value::arg(args, 0);
        if !field.missing() {
            u.set(field, "verticalAlign", Value::arg(args, 1))?;
        }
        Ok(Undefined)
    }

    fn get_vertical_align(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        u.get(Value::arg(args, 0), "verticalAlign")
    }

    fn set_text_auto_size(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn get_text_auto_size(u: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(u.text("none"))
    }

    fn set_image_substitutions(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn update_image_substitution(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "VALIGN_NONE", u.text("none"))?;
        u.set(this, "VALIGN_TOP", u.text("top"))?;
        u.set(this, "VALIGN_CENTER", u.text("center"))?;
        u.set(this, "VALIGN_BOTTOM", u.text("bottom"))?;
        u.set(this, "TEXTAUTOSZ_NONE", u.text("none"))?;
        u.set(this, "TEXTAUTOSZ_SHRINK", u.text("shrink"))?;
        u.set(this, "TEXTAUTOSZ_FIT", u.text("fit"))?;
        Ok(Undefined)
    }
}
