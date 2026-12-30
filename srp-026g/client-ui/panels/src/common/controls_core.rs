use super::*;

pub mod clik {
    use super::*;
    pub const CLIK: Panel = Panel {
        name: "scaleform.clik.core.CLIK",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("stage", Kind::Reference),
            Field("initialized", Kind::Boolean),
            Field("disableNullFocusMoves", Kind::Boolean),
            Field("disableDynamicTextFieldFocus", Kind::Boolean),
            Field("disableTextFieldToNullFocusMoves", Kind::Boolean),
            Field("useImmediateCallbacks", Kind::Boolean),
            Field("isInitListenerActive", Kind::Boolean),
            Field("firingInitCallbacks", Kind::Boolean),
            Field("initQueue", Kind::Reference),
            Field("validDictIndices", Kind::Reference),
            Method("initialize", initialize),
            Method("getTargetPathFor", get_target_path_for),
            Method("queueInitCallback", queue_init_callback),
            Method("fireInitCallback", fire_init_callback),
            Method("clearQueue", clear_queue),
            Method("sortFunc", sort_func),
            Method("getTargetPathImpl", get_target_path_impl),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn initialize(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let stage = Value::arg(args, 0);
        let component = Value::arg(args, 1);
        if u.truth(u.get(this, "initialized")?) {
            return Ok(Undefined);
        }
        u.set(u.class("scaleform.clik.core.CLIK")?, "stage", stage)?;
        u.set(u.class("scaleform.gfx.Extensions")?, "enabled", Flag(true))?;
        u.set(this, "initialized", Flag(true))?;
        u.send(
            u.class("scaleform.clik.managers.FocusHandler")?,
            "init",
            &[stage, component],
        )?;
        u.send(
            u.class("scaleform.clik.managers.PopUpManager")?,
            "init",
            &[stage],
        )?;
        u.set(
            this,
            "initQueue",
            u.construct(u.class("Dictionary")?, &[Flag(true)])?,
        )?;
        u.set(
            this,
            "validDictIndices",
            u.construct(u.class("Vector")?, &[])?,
        )?;
        Ok(Undefined)
    }

    fn get_target_path_for(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let clip = Value::arg(args, 0);

        if !(u.truth(u.get(clip, "parent")?)) {
            return Ok(u.coerce(u.get(clip, "name")?, Kind::String));
        }
        let target_path = u.coerce(u.get(clip, "name")?, Kind::String);
        Ok(u.coerce(
            u.send(
                this,
                "getTargetPathImpl",
                &[
                    u.cast(u.get(clip, "parent")?, u.class("DisplayObjectContainer")?),
                    target_path,
                ],
            )?,
            Kind::String,
        ))
    }

    fn queue_init_callback(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let ref_ = Value::arg(args, 0);

        let parents: Value;
        let num_parents: Value;
        let mut dict: Value;
        let path = u.coerce(u.send(this, "getTargetPathFor", &[ref_])?, Kind::String);
        if (u.truth(u.get(this, "useImmediateCallbacks")?))
            || (u.truth(u.get(this, "firingInitCallbacks")?))
        {
            u.send(
                u.class("scaleform.gfx.Extensions")?,
                "CLIK_addedToStageCallback",
                &[u.get(ref_, "name")?, path, ref_],
            )?;
        } else {
            parents = u.send(path, "split", &[u.text(".")])?;
            num_parents = Number(f64::from(
                u.int(Number((u.number(u.get(parents, "length")?)) - (1.0))) as u32,
            ));
            dict = u.at(u.get(this, "initQueue")?, num_parents)?;
            if dict.missing() {
                dict = u.construct(u.class("Dictionary")?, &[Flag(true)])?;
                u.put(u.get(this, "initQueue")?, num_parents, dict)?;
                u.send(u.get(this, "validDictIndices")?, "push", &[num_parents])?;
                if u.compare(
                    u.path(this, &["validDictIndices", "length"])?,
                    Number(1.0),
                    Comparison::Greater,
                ) {
                    u.send(
                        u.get(this, "validDictIndices")?,
                        "sort",
                        &[u.get(this, "sortFunc")?],
                    )?;
                }
            }
            u.put(dict, ref_, path)?;
            if !(u.truth(u.get(this, "isInitListenerActive")?)) {
                u.set(this, "isInitListenerActive", Flag(true))?;
                u.send(
                    u.get(this, "stage")?,
                    "addEventListener",
                    &[
                        u.get(u.class("Event")?, "EXIT_FRAME")?,
                        u.get(this, "fireInitCallback")?,
                        Flag(false),
                        Number(0.0),
                        Flag(true),
                    ],
                )?;
            }
        }
        Ok(Undefined)
    }

    fn fire_init_callback(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut i = Number(0.0);
        let mut depth: Value;
        let mut depth_queue: Value;
        let mut key: Value;
        let mut component: Value;
        u.set(this, "firingInitCallbacks", Flag(true))?;
        u.send(
            u.get(this, "stage")?,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "EXIT_FRAME")?,
                u.get(this, "fireInitCallback")?,
                Flag(false),
            ],
        )?;
        u.set(this, "isInitListenerActive", Flag(false))?;

        while u.compare(
            i,
            u.path(this, &["validDictIndices", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            depth = Number(f64::from(
                u.int(u.at(u.get(this, "validDictIndices")?, i)?) as u32
            ));
            depth_queue = u.cast(
                u.at(u.get(this, "initQueue")?, depth)?,
                u.class("Dictionary")?,
            );
            {
                let iteration_values = depth_queue;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    key = key_of;
                    component = u.cast(key, u.class("scaleform.clik.core.UIComponent")?);
                    u.send(
                        u.class("scaleform.gfx.Extensions")?,
                        "CLIK_addedToStageCallback",
                        &[
                            u.get(component, "name")?,
                            u.at(depth_queue, component)?,
                            component,
                        ],
                    )?;
                    u.put(depth_queue, component, Null)?;
                }
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        u.set(u.get(this, "validDictIndices")?, "length", Number(0.0))?;
        u.send(this, "clearQueue", &[])?;
        u.set(this, "firingInitCallbacks", Flag(false))?;
        Ok(Undefined)
    }

    fn clear_queue(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut num_dict: Value;
        {
            let iteration_values = u.get(this, "initQueue")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                num_dict = key_of;
                u.put(u.get(this, "initQueue")?, num_dict, Null)?;
            }
        }
        Ok(Undefined)
    }

    fn sort_func(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let a = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let b = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        if u.compare(a, b, Comparison::Less) {
            return Ok(Number(-1.0));
        }
        if u.compare(a, b, Comparison::Greater) {
            return Ok(Number(1.0));
        }
        Ok(Number(0.0))
    }

    fn get_target_path_impl(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let clip = Value::arg(args, 0);
        let mut target_path = u.coerce(args.get(1).copied().unwrap_or(u.text("")), Kind::String);

        if !(u.truth(clip)) {
            return Ok(u.coerce(target_path, Kind::String));
        }
        let v_name = u.coerce(
            if u.truth(u.get(clip, "name")?) {
                u.plus(u.get(clip, "name")?, u.text("."))
            } else {
                u.text("")
            },
            Kind::String,
        );
        target_path = u.coerce(u.plus(v_name, target_path), Kind::String);
        Ok(u.coerce(
            u.send(
                this,
                "getTargetPathImpl",
                &[
                    u.cast(u.get(clip, "parent")?, u.class("DisplayObjectContainer")?),
                    target_path,
                ],
            )?,
            Kind::String,
        ))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "disableTextFieldToNullFocusMoves", Flag(true))?;
        Ok(Undefined)
    }
}

pub mod clik_player_icons {
    use super::*;
    pub const CLIK_PLAYER_ICONS: Panel = Panel {
        name: "scaleform.clik.core.CLIK",
        base: "Object",
        interfaces: &[],
        shared: &[
            Field("stage", Kind::Reference),
            Field("initialized", Kind::Boolean),
            Field("disableNullFocusMoves", Kind::Boolean),
            Field("disableDynamicTextFieldFocus", Kind::Boolean),
            Field("disableTextFieldToNullFocusMoves", Kind::Boolean),
            Field("useImmediateCallbacks", Kind::Boolean),
            Field("isInitListenerActive", Kind::Boolean),
            Field("firingInitCallbacks", Kind::Boolean),
            Field("initQueue", Kind::Reference),
            Field("validDictIndices", Kind::Reference),
            Method("initialize", initialize),
            Method("getTargetPathFor", get_target_path_for),
            Method("queueInitCallback", queue_init_callback),
            Method("fireInitCallback", fire_init_callback),
            Method("clearQueue", clear_queue),
            Method("sortFunc", sort_func),
            Method("getTargetPathImpl", get_target_path_impl),
        ],
        instance: &[],
        start: Some(init_shared),
        create: None,
    };

    fn initialize(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let stage = Value::arg(args, 0);
        let component = Value::arg(args, 1);
        if u.truth(u.get(this, "initialized")?) {
            return Ok(Undefined);
        }
        u.set(u.class("scaleform.clik.core.CLIK")?, "stage", stage)?;
        u.set(u.class("scaleform.gfx.Extensions")?, "enabled", Flag(true))?;
        u.set(this, "initialized", Flag(true))?;
        u.send(
            u.class("scaleform.clik.managers.FocusHandler")?,
            "init",
            &[stage, component],
        )?;
        u.send(
            u.class("scaleform.clik.managers.PopUpManager")?,
            "init",
            &[stage],
        )?;
        u.set(
            this,
            "initQueue",
            u.construct(u.class("Dictionary")?, &[Flag(true)])?,
        )?;
        u.set(
            this,
            "validDictIndices",
            u.construct(u.class("Vector")?, &[])?,
        )?;
        Ok(Undefined)
    }

    fn get_target_path_for(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let clip = Value::arg(args, 0);

        if !(u.truth(u.get(clip, "parent")?)) {
            return Ok(u.coerce(u.get(clip, "name")?, Kind::String));
        }
        let target_path = u.coerce(u.get(clip, "name")?, Kind::String);
        Ok(u.coerce(
            u.send(
                this,
                "getTargetPathImpl",
                &[
                    u.cast(u.get(clip, "parent")?, u.class("DisplayObjectContainer")?),
                    target_path,
                ],
            )?,
            Kind::String,
        ))
    }

    fn queue_init_callback(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let ref_ = Value::arg(args, 0);

        let parents: Value;
        let num_parents: Value;
        let mut dict: Value;
        let path = u.coerce(u.send(this, "getTargetPathFor", &[ref_])?, Kind::String);
        if (u.truth(u.get(this, "useImmediateCallbacks")?))
            || (u.truth(u.get(this, "firingInitCallbacks")?))
        {
            u.send(
                u.class("scaleform.gfx.Extensions")?,
                "CLIK_addedToStageCallback",
                &[u.get(ref_, "name")?, path, ref_],
            )?;
        } else {
            parents = u.send(path, "split", &[u.text(".")])?;
            num_parents = Number(f64::from(
                u.int(Number((u.number(u.get(parents, "length")?)) - (1.0))) as u32,
            ));
            dict = u.at(u.get(this, "initQueue")?, num_parents)?;
            if dict.missing() {
                dict = u.construct(u.class("Dictionary")?, &[Flag(true)])?;
                u.put(u.get(this, "initQueue")?, num_parents, dict)?;
                u.send(u.get(this, "validDictIndices")?, "push", &[num_parents])?;
                if u.compare(
                    u.path(this, &["validDictIndices", "length"])?,
                    Number(1.0),
                    Comparison::Greater,
                ) {
                    u.send(
                        u.get(this, "validDictIndices")?,
                        "sort",
                        &[u.get(this, "sortFunc")?],
                    )?;
                }
            }
            u.put(dict, ref_, path)?;
            if !(u.truth(u.get(this, "isInitListenerActive")?)) {
                u.set(this, "isInitListenerActive", Flag(true))?;
                u.send(
                    u.get(this, "stage")?,
                    "addEventListener",
                    &[
                        u.get(u.class("Event")?, "EXIT_FRAME")?,
                        u.get(this, "fireInitCallback")?,
                        Flag(false),
                        Number(0.0),
                        Flag(true),
                    ],
                )?;
            }
        }
        Ok(Undefined)
    }

    fn fire_init_callback(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut i = Number(0.0);
        let mut num_parents: Value;
        let mut dict: Value;
        let mut ref_: Value;
        let mut comp: Value;
        u.set(this, "firingInitCallbacks", Flag(true))?;
        u.send(
            u.get(this, "stage")?,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "EXIT_FRAME")?,
                u.get(this, "fireInitCallback")?,
                Flag(false),
            ],
        )?;
        u.set(this, "isInitListenerActive", Flag(false))?;
        while u.compare(
            i,
            u.path(this, &["validDictIndices", "length"])?,
            Comparison::Less,
        ) {
            u.iteration()?;
            num_parents = Number(f64::from(
                u.int(u.at(u.get(this, "validDictIndices")?, i)?) as u32
            ));
            dict = u.cast(
                u.at(u.get(this, "initQueue")?, num_parents)?,
                u.class("Dictionary")?,
            );
            {
                let iteration_values = dict;
                for key_of in u.keys(iteration_values)? {
                    u.iteration()?;
                    ref_ = key_of;
                    comp = u.cast(ref_, u.class("scaleform.clik.core.UIComponent")?);
                    u.send(
                        u.class("scaleform.gfx.Extensions")?,
                        "CLIK_addedToStageCallback",
                        &[u.get(comp, "name")?, u.at(dict, comp)?, comp],
                    )?;
                    u.put(dict, comp, Null)?;
                }
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        u.set(u.get(this, "validDictIndices")?, "length", Number(0.0))?;
        u.send(this, "clearQueue", &[])?;
        u.set(this, "firingInitCallbacks", Flag(false))?;
        Ok(Undefined)
    }

    fn clear_queue(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut num_dict: Value;
        {
            let iteration_values = u.get(this, "initQueue")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                num_dict = key_of;
                u.put(u.get(this, "initQueue")?, num_dict, Null)?;
            }
        }
        Ok(Undefined)
    }

    fn sort_func(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let a = Number(f64::from(u.int(Value::arg(args, 0)) as u32));
        let b = Number(f64::from(u.int(Value::arg(args, 1)) as u32));
        if u.compare(a, b, Comparison::Less) {
            return Ok(Number(-1.0));
        }
        if u.compare(a, b, Comparison::Greater) {
            return Ok(Number(1.0));
        }
        Ok(Number(0.0))
    }

    fn get_target_path_impl(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let clip = Value::arg(args, 0);
        let mut target_path = u.coerce(args.get(1).copied().unwrap_or(u.text("")), Kind::String);

        if !(u.truth(clip)) {
            return Ok(u.coerce(target_path, Kind::String));
        }
        let v_name = u.coerce(
            if u.truth(u.get(clip, "name")?) {
                u.plus(u.get(clip, "name")?, u.text("."))
            } else {
                u.text("")
            },
            Kind::String,
        );
        target_path = u.coerce(u.plus(v_name, target_path), Kind::String);
        Ok(u.coerce(
            u.send(
                this,
                "getTargetPathImpl",
                &[
                    u.cast(u.get(clip, "parent")?, u.class("DisplayObjectContainer")?),
                    target_path,
                ],
            )?,
            Kind::String,
        ))
    }

    fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "disableTextFieldToNullFocusMoves", Flag(true))?;
        Ok(Undefined)
    }
}

pub mod ui_component {
    use super::*;
    pub const UI_COMPONENT: Panel = Panel {
        name: "scaleform.clik.core.UIComponent",
        base: "MovieClip",
        interfaces: &[],
        shared: &[Method("generateLabelHash", generate_label_hash)],
        instance: &[
            Field("initialized", Kind::Boolean),
            Field("_invalidHash", Kind::Reference),
            Field("_invalid", Kind::Boolean),
            Field("_width", Kind::Number),
            Field("_height", Kind::Number),
            Field("_originalWidth", Kind::Number),
            Field("_originalHeight", Kind::Number),
            Field("_focusTarget", Kind::Reference),
            Field("_focusable", Kind::Boolean),
            Field("_focused", Kind::Number),
            Field("_displayFocus", Kind::Boolean),
            Field("_mouseWheelEnabled", Kind::Boolean),
            Field("_inspector", Kind::Boolean),
            Field("_labelHash", Kind::Reference),
            Field("_layoutData", Kind::Reference),
            Field("_enableInitCallback", Kind::Boolean),
            Field("constraints", Kind::Reference),
            Method("preInitialize", pre_initialize),
            Method("initialize", initialize),
            Method("addedToStage", added_to_stage),
            Read("componentInspectorSetting", get_component_inspector_setting),
            Write("componentInspectorSetting", set_component_inspector_setting),
            Read("width", get_width),
            Write("width", set_width),
            Read("height", get_height),
            Write("height", set_height),
            Read("scaleX", get_scale_x),
            Write("scaleX", set_scale_x),
            Read("scaleY", get_scale_y),
            Write("scaleY", set_scale_y),
            Read("enabled", get_enabled),
            Write("enabled", set_enabled),
            Read("visible", get_visible),
            Write("visible", set_visible),
            Read("hasFocus", get_has_focus),
            Read("focusable", get_focusable),
            Write("focusable", set_focusable),
            Read("focused", get_focused),
            Write("focused", set_focused),
            Read("displayFocus", get_display_focus),
            Write("displayFocus", set_display_focus),
            Read("focusTarget", get_focus_target),
            Write("focusTarget", set_focus_target),
            Read("layoutData", get_layout_data),
            Write("layoutData", set_layout_data),
            Read("enableInitCallback", get_enable_init_callback),
            Write("enableInitCallback", set_enable_init_callback),
            Read("actualWidth", get_actual_width),
            Read("actualHeight", get_actual_height),
            Read("actualScaleX", get_actual_scale_x),
            Read("actualScaleY", get_actual_scale_y),
            Method("setSize", set_size),
            Method("setActualSize", set_actual_size),
            Method("setActualScale", set_actual_scale),
            Method("handleInput", handle_input),
            Method("dispatchEventToGame", dispatch_event_to_game),
            Method("toString", to_string),
            Method("configUI", config_ui),
            Method("draw", draw),
            Method("changeFocus", change_focus),
            Method("beforeInspectorParams", before_inspector_params),
            Method("afterInspectorParams", after_inspector_params),
            Method("initSize", init_size),
            Method("invalidate", invalidate),
            Method("validateNow", validate_now),
            Method("isInvalid", is_invalid),
            Method("invalidateSize", invalidate_size),
            Method("invalidateData", invalidate_data),
            Method("invalidateState", invalidate_state),
            Method("handleStageChange", handle_stage_change),
            Method("handleEnterFrameValidation", handle_enter_frame_validation),
            Method("getInvalid", get_invalid),
            Method("dispatchEventAndSound", dispatch_event_and_sound),
        ],
        start: None,
        create: Some(build),
    };

    fn generate_label_hash(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let target = Value::arg(args, 0);

        let hash = u.record(&[]);
        if !(u.truth(target)) {
            return Ok(hash);
        }
        let labels = u.get(target, "currentLabels")?;
        let l = Number(f64::from(u.int(u.get(labels, "length")?) as u32));
        let mut i = Number(0.0);

        while u.compare(i, l, Comparison::Less) {
            u.iteration()?;
            u.put(hash, u.get(u.at(labels, i)?, "name")?, Flag(true))?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(hash)
    }

    fn pre_initialize(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn initialize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_labelHash",
            u.send(
                u.class("scaleform.clik.core.UIComponent")?,
                "generateLabelHash",
                &[this],
            )?,
        )?;
        u.set(
            this,
            "_originalWidth",
            Number(
                (u.number(u.base_get(this, "MovieClip", "width")?))
                    / (u.number(u.base_get(this, "MovieClip", "scaleX")?)),
            ),
        )?;
        u.set(
            this,
            "_originalHeight",
            Number(
                (u.number(u.base_get(this, "MovieClip", "height")?))
                    / (u.number(u.base_get(this, "MovieClip", "scaleY")?)),
            ),
        )?;
        if u.equals(u.get(this, "_width")?, Number(0.0)) {
            u.set(this, "_width", u.base_get(this, "MovieClip", "width")?)?;
        }
        if u.equals(u.get(this, "_height")?, Number(0.0)) {
            u.set(this, "_height", u.base_get(this, "MovieClip", "height")?)?;
        }
        u.send(this, "invalidate", &[])?;
        Ok(Undefined)
    }

    fn added_to_stage(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "ADDED_TO_STAGE")?,
                u.get(this, "addedToStage")?,
                Flag(false),
            ],
        )?;
        if !(u.truth(u.get(u.class("scaleform.clik.core.CLIK")?, "initialized")?)) {
            u.send(
                u.class("scaleform.clik.core.CLIK")?,
                "initialize",
                &[u.get(this, "stage")?, this],
            )?;
        }
        if (u.truth(u.get(this, "_enableInitCallback")?))
            && (!u
                .get(
                    u.class("scaleform.gfx.Extensions")?,
                    "CLIK_addedToStageCallback",
                )?
                .missing())
        {
            u.send(
                u.class("scaleform.clik.core.CLIK")?,
                "queueInitCallback",
                &[this],
            )?;
        }
        Ok(Undefined)
    }

    fn get_component_inspector_setting(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_inspector")?)))
    }

    fn set_component_inspector_setting(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_inspector", value)?;
        if u.truth(value) {
            u.send(this, "beforeInspectorParams", &[])?;
        } else {
            u.send(this, "afterInspectorParams", &[])?;
        }
        Ok(Undefined)
    }

    fn get_width(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_width")?)))
    }

    fn set_width(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.send(this, "setSize", &[value, u.get(this, "_height")?])?;
        Ok(Undefined)
    }

    fn get_height(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_height")?)))
    }

    fn set_height(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.send(this, "setSize", &[u.get(this, "_width")?, value])?;
        Ok(Undefined)
    }

    fn get_scale_x(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(
            (u.number(u.get(this, "_width")?)) / (u.number(u.get(this, "_originalWidth")?)),
        ))
    }

    fn set_scale_x(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.base_set(this, "MovieClip", "scaleX", value)?;
        if u.equals(u.get(this, "rotation")?, Number(0.0)) {
            u.set(this, "width", u.base_get(this, "MovieClip", "width")?)?;
        }
        Ok(Undefined)
    }

    fn get_scale_y(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(
            (u.number(u.get(this, "_height")?)) / (u.number(u.get(this, "_originalHeight")?)),
        ))
    }

    fn set_scale_y(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.base_set(this, "MovieClip", "scaleY", value)?;
        if u.equals(u.get(this, "rotation")?, Number(0.0)) {
            u.set(this, "height", u.base_get(this, "MovieClip", "height")?)?;
        }
        Ok(Undefined)
    }

    fn get_enabled(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.base_get(this, "MovieClip", "enabled")?)))
    }

    fn set_enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if u.equals(value, u.base_get(this, "MovieClip", "enabled")?) {
            return Ok(Undefined);
        }
        u.base_set(this, "MovieClip", "enabled", value)?;
        u.set(
            this,
            "tabEnabled",
            if !(u.truth(u.get(this, "enabled")?)) {
                Flag(false)
            } else {
                u.get(this, "_focusable")?
            },
        )?;
        u.set(this, "mouseEnabled", value)?;
        Ok(Undefined)
    }

    fn get_visible(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.base_get(this, "MovieClip", "visible")?)))
    }

    fn set_visible(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.base_set(this, "MovieClip", "visible", value)?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("Event")?,
                &[if u.truth(value) {
                    u.text("show")
                } else {
                    u.text("hide")
                }],
            )?],
        )?;
        Ok(Undefined)
    }

    fn get_has_focus(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.compare(
            u.get(this, "_focused")?,
            Number(0.0),
            Comparison::Greater,
        )))
    }

    fn get_focusable(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_focusable")?)))
    }

    fn set_focusable(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));

        let changed = Flag(!u.equals(u.get(this, "_focusable")?, value));
        u.set(this, "_focusable", value)?;
        if (!(u.truth(u.get(this, "_focusable")?))) && (u.truth(u.get(this, "enabled")?)) {
            u.set(this, "tabEnabled", u.set(this, "tabChildren", Flag(false))?)?;
        } else if (u.truth(u.get(this, "_focusable")?)) && (u.truth(u.get(this, "enabled")?)) {
            u.set(this, "tabEnabled", Flag(true))?;
        }
        if u.truth(changed) {
            u.send(this, "changeFocus", &[])?;
        }
        Ok(Undefined)
    }

    fn get_focused(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_focused")?)))
    }

    fn set_focused(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        let num_focus_groups: Value;
        let num_controllers: Value;
        let mut i: Value;
        let mut is_focused: Value;
        let mut controller_mask1: Value;
        let mut j: Value;
        let mut controller_value1: Value;
        if (u.equals(value, u.get(this, "_focused")?)) || (!(u.truth(u.get(this, "_focusable")?))) {
            return Ok(Undefined);
        }
        u.set(this, "_focused", value)?;
        if u.truth(u.get(u.class("scaleform.gfx.Extensions")?, "isScaleform")?) {
            num_focus_groups = Number(f64::from(
                u.int(u.get(u.class("scaleform.gfx.FocusManager")?, "numFocusGroups")?) as u32,
            ));
            num_controllers = Number(f64::from(
                u.int(u.get(u.class("scaleform.gfx.Extensions")?, "numControllers")?) as u32,
            ));
            i = Number(0.0);

            while u.compare(i, num_focus_groups, Comparison::Less) {
                u.iteration()?;
                is_focused = Flag(!u.equals(
                    Number(f64::from(
                        u.int(Number(f64::from(
                            (u.int(u.get(this, "_focused")?)).wrapping_shr(u.int(i) as u32),
                        ))) & 1_i32,
                    )),
                    Number(0.0),
                ));
                if u.truth(is_focused) {
                    controller_mask1 = Number(u.number(u.send(
                        u.class("scaleform.gfx.FocusManager")?,
                        "getControllerMaskByFocusGroup",
                        &[i],
                    )?));
                    j = Number(0.0);

                    while u.compare(j, num_controllers, Comparison::Less) {
                        u.iteration()?;
                        controller_value1 = Flag(!u.equals(
                            Number(f64::from(
                                u.int(Number(f64::from(
                                    (u.int(controller_mask1)).wrapping_shr(u.int(j) as u32),
                                ))) & 1_i32,
                            )),
                            Number(0.0),
                        ));
                        if (u.truth(controller_value1))
                            && (!u.equals(
                                u.send(u.class("scaleform.gfx.FocusManager")?, "getFocus", &[j])?,
                                this,
                            ))
                        {
                            u.send(
                                u.class("scaleform.gfx.FocusManager")?,
                                "setFocus",
                                &[this, j],
                            )?;
                        }
                        j = Number((u.number(j)) + 1.0);
                    }
                }
                i = Number((u.number(i)) + 1.0);
            }
        } else if (!u.get(this, "stage")?.missing())
            && (u.compare(u.get(this, "_focused")?, Number(0.0), Comparison::Greater))
        {
            u.set(u.get(this, "stage")?, "focus", this)?;
        }
        u.send(this, "changeFocus", &[])?;
        Ok(Undefined)
    }

    fn get_display_focus(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_displayFocus")?)))
    }

    fn set_display_focus(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if u.equals(value, u.get(this, "_displayFocus")?) {
            return Ok(Undefined);
        }
        u.set(this, "_displayFocus", value)?;
        u.send(this, "changeFocus", &[])?;
        Ok(Undefined)
    }

    fn get_focus_target(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_focusTarget")
    }

    fn set_focus_target(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_focusTarget", value)?;
        Ok(Undefined)
    }

    fn get_layout_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_layoutData")
    }

    fn set_layout_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_layoutData", value)?;
        Ok(Undefined)
    }

    fn get_enable_init_callback(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_enableInitCallback")?)))
    }

    fn set_enable_init_callback(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if u.equals(value, u.get(this, "_enableInitCallback")?) {
            return Ok(Undefined);
        }
        u.set(this, "_enableInitCallback", value)?;
        if ((u.truth(u.get(this, "_enableInitCallback")?)) && (!u.get(this, "stage")?.missing()))
            && (!u
                .get(
                    u.class("scaleform.gfx.Extensions")?,
                    "CLIK_addedToStageCallback",
                )?
                .missing())
        {
            if !(u.truth(u.get(u.class("scaleform.clik.core.CLIK")?, "initialized")?)) {
                u.send(
                    u.class("scaleform.clik.core.CLIK")?,
                    "initialize",
                    &[u.get(this, "stage")?, this],
                )?;
            }
            u.send(
                u.class("scaleform.clik.core.CLIK")?,
                "queueInitCallback",
                &[this],
            )?;
        }
        Ok(Undefined)
    }

    fn get_actual_width(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.base_get(this, "MovieClip", "width")?)))
    }

    fn get_actual_height(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.base_get(this, "MovieClip", "height")?)))
    }

    fn get_actual_scale_x(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.base_get(this, "MovieClip", "scaleX")?)))
    }

    fn get_actual_scale_y(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.base_get(this, "MovieClip", "scaleY")?)))
    }

    fn set_size(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let width = Number(u.number(Value::arg(args, 0)));
        let height = Number(u.number(Value::arg(args, 1)));
        u.set(this, "_width", width)?;
        u.set(this, "_height", height)?;
        u.send(this, "invalidateSize", &[])?;
        Ok(Undefined)
    }

    fn set_actual_size(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let new_width = Number(u.number(Value::arg(args, 0)));
        let new_height = Number(u.number(Value::arg(args, 1)));
        if (!u.equals(u.base_get(this, "MovieClip", "width")?, new_width))
            || (!u.equals(u.get(this, "_width")?, new_width))
        {
            u.base_set(
                this,
                "MovieClip",
                "width",
                u.set(this, "_width", new_width)?,
            )?;
        }
        if (!u.equals(u.base_get(this, "MovieClip", "height")?, new_height))
            || (!u.equals(u.get(this, "_height")?, new_height))
        {
            u.base_set(
                this,
                "MovieClip",
                "height",
                u.set(this, "_height", new_height)?,
            )?;
        }
        Ok(Undefined)
    }

    fn set_actual_scale(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scale_x = Number(u.number(Value::arg(args, 0)));
        let scale_y = Number(u.number(Value::arg(args, 1)));
        u.base_set(this, "MovieClip", "scaleX", scale_x)?;
        u.base_set(this, "MovieClip", "scaleY", scale_y)?;
        u.set(
            this,
            "_width",
            Number((u.number(u.get(this, "_originalWidth")?)) * (u.number(scale_x))),
        )?;
        u.set(
            this,
            "_height",
            Number((u.number(u.get(this, "_originalHeight")?)) * (u.number(scale_y))),
        )?;
        u.send(this, "invalidateSize", &[])?;
        Ok(Undefined)
    }

    fn handle_input(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn dispatch_event_to_game(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("__handleEvent"), u.get(this, "name")?, event],
        )?;
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[
                u.text("[CLIK UIComponent "),
                u.get(this, "name")?,
                u.text("]"),
            ]),
            Kind::String,
        ))
    }

    fn config_ui(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn draw(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn change_focus(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn before_inspector_params(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn after_inspector_params(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn init_size(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let w = Number(u.number(if u.equals(u.get(this, "_width")?, Number(0.0)) {
            u.get(this, "actualWidth")?
        } else {
            u.get(this, "_width")?
        }));
        let h = Number(u.number(if u.equals(u.get(this, "_height")?, Number(0.0)) {
            u.get(this, "actualHeight")?
        } else {
            u.get(this, "_height")?
        }));
        u.base_set(
            this,
            "MovieClip",
            "scaleX",
            u.base_set(this, "MovieClip", "scaleY", Number(1.0))?,
        )?;
        u.send(this, "setSize", &[w, h])?;
        Ok(Undefined)
    }

    fn invalidate(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rest = u.list(args.get(0..).unwrap_or_default());
        let count: Value;
        let mut i: Value;
        if u.equals(u.get(rest, "length")?, Number(0.0)) {
            u.put(u.get(this, "_invalidHash")?, u.text("all"), Flag(true))?;
        } else {
            count = Number(f64::from(u.int(u.get(rest, "length")?) as u32));
            i = Number(0.0);

            while u.compare(i, count, Comparison::Less) {
                u.iteration()?;
                u.put(u.get(this, "_invalidHash")?, u.at(rest, i)?, Flag(true))?;
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
            }
        }
        if !(u.truth(u.get(this, "_invalid")?)) {
            u.set(this, "_invalid", Flag(true))?;
            if u.get(this, "stage")?.missing() {
                u.send(
                    this,
                    "addEventListener",
                    &[
                        u.get(u.class("Event")?, "ADDED_TO_STAGE")?,
                        u.get(this, "handleStageChange")?,
                        Flag(false),
                        Number(0.0),
                        Flag(true),
                    ],
                )?;
            } else {
                u.send(
                    this,
                    "addEventListener",
                    &[
                        u.get(u.class("Event")?, "ENTER_FRAME")?,
                        u.get(this, "handleEnterFrameValidation")?,
                        Flag(false),
                        Number(0.0),
                        Flag(true),
                    ],
                )?;
                u.send(
                    this,
                    "addEventListener",
                    &[
                        u.get(u.class("Event")?, "RENDER")?,
                        u.get(this, "validateNow")?,
                        Flag(false),
                        Number(0.0),
                        Flag(true),
                    ],
                )?;
                u.send(u.get(this, "stage")?, "invalidate", &[])?;
            }
        } else if !u.get(this, "stage")?.missing() {
            u.send(u.get(this, "stage")?, "invalidate", &[])?;
        }
        Ok(Undefined)
    }

    fn stop_validation(u: &dyn Ui, this: Value) -> Reply<()> {
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "handleEnterFrameValidation")?,
                Flag(false),
            ],
        )?;
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "validateNow")?,
                Flag(false),
            ],
        )?;
        Ok(())
    }

    /// A discarded control may have been queued for layout while it was
    /// on the stage. Its final owner must detach these callbacks before
    /// releasing the data its draw method needs.
    pub(crate) fn cancel_validation(u: &dyn Ui, this: Value) -> Reply<()> {
        stop_validation(u, this)?;
        u.send(
            this,
            "removeEventListener",
            &[u.text("addedToStage"), u.get(this, "handleStageChange")?],
        )?;
        u.set(this, "_invalidHash", u.record(&[]))?;
        u.set(this, "_invalid", Flag(false))?;
        Ok(())
    }

    fn validate_now(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "initialized")?)) {
            u.set(this, "initialized", Flag(true))?;
            u.send(this, "configUI", &[])?;
        }
        stop_validation(u, this)?;
        if !(u.truth(u.get(this, "_invalid")?)) {
            return Ok(Undefined);
        }
        u.send(this, "draw", &[])?;
        u.set(this, "_invalidHash", u.record(&[]))?;
        u.set(this, "_invalid", Flag(false))?;
        Ok(Undefined)
    }

    fn is_invalid(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let rest = u.list(args.get(0..).unwrap_or_default());

        if !(u.truth(u.get(this, "_invalid")?)) {
            return Ok(Flag(false));
        }
        let count = Number(f64::from(u.int(u.get(rest, "length")?) as u32));
        if u.equals(count, Number(0.0)) {
            return Ok(Flag(u.truth(u.get(this, "_invalid")?)));
        }
        if u.truth(u.at(u.get(this, "_invalidHash")?, u.text("all"))?) {
            return Ok(Flag(true));
        }
        let mut i = Number(0.0);

        while u.compare(i, count, Comparison::Less) {
            u.iteration()?;
            if u.truth(u.at(u.get(this, "_invalidHash")?, u.at(rest, i)?)?) {
                return Ok(Flag(true));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Flag(false))
    }

    fn invalidate_size(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "invalidate", &[u.text("size")])?;
        Ok(Undefined)
    }

    fn invalidate_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "invalidate", &[u.text("data")])?;
        Ok(Undefined)
    }

    fn invalidate_state(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "invalidate", &[u.text("state")])?;
        Ok(Undefined)
    }

    fn handle_stage_change(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if u.equals(
            u.get(event, "type")?,
            u.get(u.class("Event")?, "ADDED_TO_STAGE")?,
        ) {
            u.send(
                this,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "ADDED_TO_STAGE")?,
                    u.get(this, "handleStageChange")?,
                    Flag(false),
                ],
            )?;
            u.send(
                this,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "RENDER")?,
                    u.get(this, "validateNow")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
            if !u.get(this, "stage")?.missing() {
                u.send(u.get(this, "stage")?, "invalidate", &[])?;
            }
        }
        Ok(Undefined)
    }

    fn handle_enter_frame_validation(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "validateNow", &[])?;
        Ok(Undefined)
    }

    fn get_invalid(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut key: Value;
        let lines = u.list(&[]);
        let known_types = u.list(&[
            u.text("all"),
            u.text("data"),
            u.text("renderers"),
            u.text("size"),
            u.text("state"),
        ]);
        let mut i = Number(0.0);

        while u.compare(i, u.get(known_types, "length")?, Comparison::Less) {
            u.iteration()?;
            u.send(
                lines,
                "push",
                &[u.add(&[
                    u.text("* "),
                    u.at(known_types, i)?,
                    u.text(": "),
                    Flag(u.equals(
                        u.at(u.get(this, "_invalidHash")?, u.at(known_types, i)?)?,
                        Flag(true),
                    )),
                ])],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        {
            let iteration_values = u.get(this, "_invalidHash")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                key = u.coerce(key_of, Kind::String);
                if u.truth(u.send(known_types, "indexOf", &[key])?) {
                    continue;
                }
                u.send(
                    lines,
                    "push",
                    &[u.add(&[u.text("* "), key, u.text(": true")])],
                )?;
            }
        }
        Ok(u.coerce(
            u.add(&[
                u.text("Invalid "),
                this,
                u.text(": \x0a"),
                u.send(lines, "join", &[u.text("\x0a")])?,
            ]),
            Kind::String,
        ))
    }

    fn dispatch_event_and_sound(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let ok = Flag(u.truth(u.base_send(this, "MovieClip", "dispatchEvent", &[event])?));
        Ok(Flag(u.truth(ok)))
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_width", Number(0.0))?;
        u.set(this, "_height", Number(0.0))?;
        u.set(this, "_originalWidth", Number(0.0))?;
        u.set(this, "_originalHeight", Number(0.0))?;
        u.set(this, "_focusable", Flag(true))?;
        u.set(this, "_focused", Number(0.0))?;
        u.set(this, "_mouseWheelEnabled", Flag(true))?;
        u.send(this, "preInitialize", &[])?;
        u.base_init(this, "MovieClip", &[])?;
        u.set(this, "_invalidHash", u.record(&[]))?;
        u.send(this, "initialize", &[])?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "ADDED_TO_STAGE")?,
                u.get(this, "addedToStage")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }
}

pub mod ui_component_player_icons {
    use super::*;
    pub const UI_COMPONENT_PLAYER_ICONS: Panel = Panel {
        name: "scaleform.clik.core.UIComponent",
        base: "MovieClip",
        interfaces: &[],
        shared: &[Method("generateLabelHash", generate_label_hash)],
        instance: &[
            Field("initialized", Kind::Boolean),
            Field("_invalidHash", Kind::Reference),
            Field("_invalid", Kind::Boolean),
            Field("_width", Kind::Number),
            Field("_height", Kind::Number),
            Field("_originalWidth", Kind::Number),
            Field("_originalHeight", Kind::Number),
            Field("_focusTarget", Kind::Reference),
            Field("_focusable", Kind::Boolean),
            Field("_focused", Kind::Number),
            Field("_displayFocus", Kind::Boolean),
            Field("_mouseWheelEnabled", Kind::Boolean),
            Field("_inspector", Kind::Boolean),
            Field("_labelHash", Kind::Reference),
            Field("_layoutData", Kind::Reference),
            Field("_enableInitCallback", Kind::Boolean),
            Field("constraints", Kind::Reference),
            Method("preInitialize", pre_initialize),
            Method("initialize", initialize),
            Method("addedToStage", added_to_stage),
            Read("componentInspectorSetting", get_component_inspector_setting),
            Write("componentInspectorSetting", set_component_inspector_setting),
            Read("width", get_width),
            Write("width", set_width),
            Read("height", get_height),
            Write("height", set_height),
            Read("scaleX", get_scale_x),
            Write("scaleX", set_scale_x),
            Read("scaleY", get_scale_y),
            Write("scaleY", set_scale_y),
            Read("enabled", get_enabled),
            Write("enabled", set_enabled),
            Read("visible", get_visible),
            Write("visible", set_visible),
            Read("hasFocus", get_has_focus),
            Read("focusable", get_focusable),
            Write("focusable", set_focusable),
            Read("focused", get_focused),
            Write("focused", set_focused),
            Read("displayFocus", get_display_focus),
            Write("displayFocus", set_display_focus),
            Read("focusTarget", get_focus_target),
            Write("focusTarget", set_focus_target),
            Read("layoutData", get_layout_data),
            Write("layoutData", set_layout_data),
            Read("enableInitCallback", get_enable_init_callback),
            Write("enableInitCallback", set_enable_init_callback),
            Read("actualWidth", get_actual_width),
            Read("actualHeight", get_actual_height),
            Read("actualScaleX", get_actual_scale_x),
            Read("actualScaleY", get_actual_scale_y),
            Method("setSize", set_size),
            Method("setActualSize", set_actual_size),
            Method("setActualScale", set_actual_scale),
            Method("handleInput", handle_input),
            Method("dispatchEventToGame", dispatch_event_to_game),
            Method("toString", to_string),
            Method("configUI", config_ui),
            Method("draw", draw),
            Method("changeFocus", change_focus),
            Method("beforeInspectorParams", before_inspector_params),
            Method("afterInspectorParams", after_inspector_params),
            Method("initSize", init_size),
            Method("invalidate", invalidate),
            Method("validateNow", validate_now),
            Method("isInvalid", is_invalid),
            Method("invalidateSize", invalidate_size),
            Method("invalidateData", invalidate_data),
            Method("invalidateState", invalidate_state),
            Method("handleStageChange", handle_stage_change),
            Method("handleEnterFrameValidation", handle_enter_frame_validation),
            Method("getInvalid", get_invalid),
            Method("dispatchEventAndSound", dispatch_event_and_sound),
        ],
        start: None,
        create: Some(build),
    };

    fn generate_label_hash(u: &dyn Ui, _: Value, args: &[Value]) -> Reply {
        let target = Value::arg(args, 0);

        let hash = u.record(&[]);
        if !(u.truth(target)) {
            return Ok(hash);
        }
        let labels = u.get(target, "currentLabels")?;
        let l = Number(f64::from(u.int(u.get(labels, "length")?) as u32));
        let mut i = Number(0.0);

        while u.compare(i, l, Comparison::Less) {
            u.iteration()?;
            u.put(hash, u.get(u.at(labels, i)?, "name")?, Flag(true))?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(hash)
    }

    fn pre_initialize(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn initialize(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(
            this,
            "_labelHash",
            u.send(
                u.class("scaleform.clik.core.UIComponent")?,
                "generateLabelHash",
                &[this],
            )?,
        )?;
        u.set(
            this,
            "_originalWidth",
            Number(
                (u.number(u.base_get(this, "MovieClip", "width")?))
                    / (u.number(u.base_get(this, "MovieClip", "scaleX")?)),
            ),
        )?;
        u.set(
            this,
            "_originalHeight",
            Number(
                (u.number(u.base_get(this, "MovieClip", "height")?))
                    / (u.number(u.base_get(this, "MovieClip", "scaleY")?)),
            ),
        )?;
        if u.equals(u.get(this, "_width")?, Number(0.0)) {
            u.set(this, "_width", u.base_get(this, "MovieClip", "width")?)?;
        }
        if u.equals(u.get(this, "_height")?, Number(0.0)) {
            u.set(this, "_height", u.base_get(this, "MovieClip", "height")?)?;
        }
        u.send(this, "invalidate", &[])?;
        Ok(Undefined)
    }

    fn added_to_stage(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "ADDED_TO_STAGE")?,
                u.get(this, "addedToStage")?,
                Flag(false),
            ],
        )?;
        if !(u.truth(u.get(u.class("scaleform.clik.core.CLIK")?, "initialized")?)) {
            u.send(
                u.class("scaleform.clik.core.CLIK")?,
                "initialize",
                &[u.get(this, "stage")?, this],
            )?;
        }
        if (u.truth(u.get(this, "_enableInitCallback")?))
            && (!u
                .get(
                    u.class("scaleform.gfx.Extensions")?,
                    "CLIK_addedToStageCallback",
                )?
                .missing())
        {
            u.send(
                u.class("scaleform.clik.core.CLIK")?,
                "queueInitCallback",
                &[this],
            )?;
        }
        Ok(Undefined)
    }

    fn get_component_inspector_setting(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_inspector")?)))
    }

    fn set_component_inspector_setting(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.set(this, "_inspector", value)?;
        if u.truth(value) {
            u.send(this, "beforeInspectorParams", &[])?;
        } else {
            u.send(this, "afterInspectorParams", &[])?;
        }
        Ok(Undefined)
    }

    fn get_width(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_width")?)))
    }

    fn set_width(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.send(this, "setSize", &[value, u.get(this, "_height")?])?;
        Ok(Undefined)
    }

    fn get_height(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_height")?)))
    }

    fn set_height(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.send(this, "setSize", &[u.get(this, "_width")?, value])?;
        Ok(Undefined)
    }

    fn get_scale_x(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(
            (u.number(u.get(this, "_width")?)) / (u.number(u.get(this, "_originalWidth")?)),
        ))
    }

    fn set_scale_x(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.base_set(this, "MovieClip", "scaleX", value)?;
        if u.equals(u.get(this, "rotation")?, Number(0.0)) {
            u.set(this, "width", u.base_get(this, "MovieClip", "width")?)?;
        }
        Ok(Undefined)
    }

    fn get_scale_y(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(
            (u.number(u.get(this, "_height")?)) / (u.number(u.get(this, "_originalHeight")?)),
        ))
    }

    fn set_scale_y(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        u.base_set(this, "MovieClip", "scaleY", value)?;
        if u.equals(u.get(this, "rotation")?, Number(0.0)) {
            u.set(this, "height", u.base_get(this, "MovieClip", "height")?)?;
        }
        Ok(Undefined)
    }

    fn get_enabled(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.base_get(this, "MovieClip", "enabled")?)))
    }

    fn set_enabled(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if u.equals(value, u.base_get(this, "MovieClip", "enabled")?) {
            return Ok(Undefined);
        }
        u.base_set(this, "MovieClip", "enabled", value)?;
        u.set(
            this,
            "tabEnabled",
            if !(u.truth(u.get(this, "enabled")?)) {
                Flag(false)
            } else {
                u.get(this, "_focusable")?
            },
        )?;
        u.set(this, "mouseEnabled", value)?;
        Ok(Undefined)
    }

    fn get_visible(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.base_get(this, "MovieClip", "visible")?)))
    }

    fn set_visible(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        u.base_set(this, "MovieClip", "visible", value)?;
        u.send(
            this,
            "dispatchEvent",
            &[u.construct(
                u.class("Event")?,
                &[if u.truth(value) {
                    u.text("show")
                } else {
                    u.text("hide")
                }],
            )?],
        )?;
        Ok(Undefined)
    }

    fn get_has_focus(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.compare(
            u.get(this, "_focused")?,
            Number(0.0),
            Comparison::Greater,
        )))
    }

    fn get_focusable(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_focusable")?)))
    }

    fn set_focusable(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));

        let changed = Flag(!u.equals(u.get(this, "_focusable")?, value));
        u.set(this, "_focusable", value)?;
        if (!(u.truth(u.get(this, "_focusable")?))) && (u.truth(u.get(this, "enabled")?)) {
            u.set(this, "tabEnabled", u.set(this, "tabChildren", Flag(false))?)?;
        } else if (u.truth(u.get(this, "_focusable")?)) && (u.truth(u.get(this, "enabled")?)) {
            u.set(this, "tabEnabled", Flag(true))?;
        }
        if u.truth(changed) {
            u.send(this, "changeFocus", &[])?;
        }
        Ok(Undefined)
    }

    fn get_focused(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.get(this, "_focused")?)))
    }

    fn set_focused(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Number(u.number(Value::arg(args, 0)));
        let num_focus_groups: Value;
        let num_controllers: Value;
        let mut i: Value;
        let mut is_focused: Value;
        let mut controller_mask1: Value;
        let mut j: Value;
        let mut controller_value1: Value;
        if (u.equals(value, u.get(this, "_focused")?)) || (!(u.truth(u.get(this, "_focusable")?))) {
            return Ok(Undefined);
        }
        u.set(this, "_focused", value)?;
        if u.truth(u.get(u.class("scaleform.gfx.Extensions")?, "isScaleform")?) {
            num_focus_groups = Number(f64::from(
                u.int(u.get(u.class("scaleform.gfx.FocusManager")?, "numFocusGroups")?) as u32,
            ));
            num_controllers = Number(f64::from(
                u.int(u.get(u.class("scaleform.gfx.Extensions")?, "numControllers")?) as u32,
            ));
            i = Number(0.0);

            while u.compare(i, num_focus_groups, Comparison::Less) {
                u.iteration()?;
                is_focused = Flag(!u.equals(
                    Number(f64::from(
                        u.int(Number(f64::from(
                            (u.int(u.get(this, "_focused")?)).wrapping_shr(u.int(i) as u32),
                        ))) & 1_i32,
                    )),
                    Number(0.0),
                ));
                if u.truth(is_focused) {
                    controller_mask1 = Number(u.number(u.send(
                        u.class("scaleform.gfx.FocusManager")?,
                        "getControllerMaskByFocusGroup",
                        &[i],
                    )?));
                    j = Number(0.0);

                    while u.compare(j, num_controllers, Comparison::Less) {
                        u.iteration()?;
                        controller_value1 = Flag(!u.equals(
                            Number(f64::from(
                                u.int(Number(f64::from(
                                    (u.int(controller_mask1)).wrapping_shr(u.int(j) as u32),
                                ))) & 1_i32,
                            )),
                            Number(0.0),
                        ));
                        if (u.truth(controller_value1))
                            && (!u.equals(
                                u.send(u.class("scaleform.gfx.FocusManager")?, "getFocus", &[j])?,
                                this,
                            ))
                        {
                            u.send(
                                u.class("scaleform.gfx.FocusManager")?,
                                "setFocus",
                                &[this, j],
                            )?;
                        }
                        j = Number((u.number(j)) + 1.0);
                    }
                }
                i = Number((u.number(i)) + 1.0);
            }
        } else if (!u.get(this, "stage")?.missing())
            && (u.compare(u.get(this, "_focused")?, Number(0.0), Comparison::Greater))
        {
            u.set(u.get(this, "stage")?, "focus", this)?;
        }
        u.send(this, "changeFocus", &[])?;
        Ok(Undefined)
    }

    fn get_display_focus(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_displayFocus")?)))
    }

    fn set_display_focus(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if u.equals(value, u.get(this, "_displayFocus")?) {
            return Ok(Undefined);
        }
        u.set(this, "_displayFocus", value)?;
        u.send(this, "changeFocus", &[])?;
        Ok(Undefined)
    }

    fn get_focus_target(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_focusTarget")
    }

    fn set_focus_target(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_focusTarget", value)?;
        Ok(Undefined)
    }

    fn get_layout_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.get(this, "_layoutData")
    }

    fn set_layout_data(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Value::arg(args, 0);
        u.set(this, "_layoutData", value)?;
        Ok(Undefined)
    }

    fn get_enable_init_callback(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Flag(u.truth(u.get(this, "_enableInitCallback")?)))
    }

    fn set_enable_init_callback(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let value = Flag(u.truth(Value::arg(args, 0)));
        if u.equals(value, u.get(this, "_enableInitCallback")?) {
            return Ok(Undefined);
        }
        u.set(this, "_enableInitCallback", value)?;
        if ((u.truth(u.get(this, "_enableInitCallback")?)) && (!u.get(this, "stage")?.missing()))
            && (!u
                .get(
                    u.class("scaleform.gfx.Extensions")?,
                    "CLIK_addedToStageCallback",
                )?
                .missing())
        {
            if !(u.truth(u.get(u.class("scaleform.clik.core.CLIK")?, "initialized")?)) {
                u.send(
                    u.class("scaleform.clik.core.CLIK")?,
                    "initialize",
                    &[u.get(this, "stage")?, this],
                )?;
            }
            u.send(
                u.class("scaleform.clik.core.CLIK")?,
                "queueInitCallback",
                &[this],
            )?;
        }
        Ok(Undefined)
    }

    fn get_actual_width(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.base_get(this, "MovieClip", "width")?)))
    }

    fn get_actual_height(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.base_get(this, "MovieClip", "height")?)))
    }

    fn get_actual_scale_x(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.base_get(this, "MovieClip", "scaleX")?)))
    }

    fn get_actual_scale_y(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(Number(u.number(u.base_get(this, "MovieClip", "scaleY")?)))
    }

    fn set_size(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let width = Number(u.number(Value::arg(args, 0)));
        let height = Number(u.number(Value::arg(args, 1)));
        u.set(this, "_width", width)?;
        u.set(this, "_height", height)?;
        u.send(this, "invalidateSize", &[])?;
        Ok(Undefined)
    }

    fn set_actual_size(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let new_width = Number(u.number(Value::arg(args, 0)));
        let new_height = Number(u.number(Value::arg(args, 1)));
        if (!u.equals(u.base_get(this, "MovieClip", "width")?, new_width))
            || (!u.equals(u.get(this, "_width")?, new_width))
        {
            u.base_set(
                this,
                "MovieClip",
                "width",
                u.set(this, "_width", new_width)?,
            )?;
        }
        if (!u.equals(u.base_get(this, "MovieClip", "height")?, new_height))
            || (!u.equals(u.get(this, "_height")?, new_height))
        {
            u.base_set(
                this,
                "MovieClip",
                "height",
                u.set(this, "_height", new_height)?,
            )?;
        }
        Ok(Undefined)
    }

    fn set_actual_scale(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let scale_x = Number(u.number(Value::arg(args, 0)));
        let scale_y = Number(u.number(Value::arg(args, 1)));
        u.base_set(this, "MovieClip", "scaleX", scale_x)?;
        u.base_set(this, "MovieClip", "scaleY", scale_y)?;
        u.set(
            this,
            "_width",
            Number((u.number(u.get(this, "_originalWidth")?)) * (u.number(scale_x))),
        )?;
        u.set(
            this,
            "_height",
            Number((u.number(u.get(this, "_originalHeight")?)) * (u.number(scale_y))),
        )?;
        u.send(this, "invalidateSize", &[])?;
        Ok(Undefined)
    }

    fn handle_input(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn dispatch_event_to_game(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        u.send(
            u.class("ExternalInterface")?,
            "call",
            &[u.text("__handleEvent"), u.get(this, "name")?, event],
        )?;
        Ok(Undefined)
    }

    fn to_string(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        Ok(u.coerce(
            u.add(&[
                u.text("[CLIK UIComponent "),
                u.get(this, "name")?,
                u.text("]"),
            ]),
            Kind::String,
        ))
    }

    fn config_ui(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn draw(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn change_focus(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn before_inspector_params(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn after_inspector_params(_: &dyn Ui, _: Value, _: &[Value]) -> Reply {
        Ok(Undefined)
    }

    fn init_size(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let w = Number(u.number(if u.equals(u.get(this, "_width")?, Number(0.0)) {
            u.get(this, "actualWidth")?
        } else {
            u.get(this, "_width")?
        }));
        let h = Number(u.number(if u.equals(u.get(this, "_height")?, Number(0.0)) {
            u.get(this, "actualHeight")?
        } else {
            u.get(this, "_height")?
        }));
        u.base_set(
            this,
            "MovieClip",
            "scaleX",
            u.base_set(this, "MovieClip", "scaleY", Number(1.0))?,
        )?;
        u.send(this, "setSize", &[w, h])?;
        Ok(Undefined)
    }

    fn invalidate(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let invalid_types = u.list(args.get(0..).unwrap_or_default());
        let l: Value;
        let mut i: Value;
        if u.equals(u.get(invalid_types, "length")?, Number(0.0)) {
            u.put(u.get(this, "_invalidHash")?, u.text("all"), Flag(true))?;
        } else {
            l = Number(f64::from(u.int(u.get(invalid_types, "length")?) as u32));
            i = Number(0.0);

            while u.compare(i, l, Comparison::Less) {
                u.iteration()?;
                u.put(
                    u.get(this, "_invalidHash")?,
                    u.at(invalid_types, i)?,
                    Flag(true),
                )?;
                i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
            }
        }
        if !(u.truth(u.get(this, "_invalid")?)) {
            u.set(this, "_invalid", Flag(true))?;
            if u.get(this, "stage")?.missing() {
                u.send(
                    this,
                    "addEventListener",
                    &[
                        u.get(u.class("Event")?, "ADDED_TO_STAGE")?,
                        u.get(this, "handleStageChange")?,
                        Flag(false),
                        Number(0.0),
                        Flag(true),
                    ],
                )?;
            } else {
                u.send(
                    this,
                    "addEventListener",
                    &[
                        u.get(u.class("Event")?, "ENTER_FRAME")?,
                        u.get(this, "handleEnterFrameValidation")?,
                        Flag(false),
                        Number(0.0),
                        Flag(true),
                    ],
                )?;
                u.send(
                    this,
                    "addEventListener",
                    &[
                        u.get(u.class("Event")?, "RENDER")?,
                        u.get(this, "validateNow")?,
                        Flag(false),
                        Number(0.0),
                        Flag(true),
                    ],
                )?;
                u.send(u.get(this, "stage")?, "invalidate", &[])?;
            }
        } else if !u.get(this, "stage")?.missing() {
            u.send(u.get(this, "stage")?, "invalidate", &[])?;
        }
        Ok(Undefined)
    }

    fn validate_now(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        if !(u.truth(u.get(this, "initialized")?)) {
            u.set(this, "initialized", Flag(true))?;
            u.send(this, "configUI", &[])?;
        }
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "ENTER_FRAME")?,
                u.get(this, "handleEnterFrameValidation")?,
                Flag(false),
            ],
        )?;
        u.send(
            this,
            "removeEventListener",
            &[
                u.get(u.class("Event")?, "RENDER")?,
                u.get(this, "validateNow")?,
                Flag(false),
            ],
        )?;
        if !(u.truth(u.get(this, "_invalid")?)) {
            return Ok(Undefined);
        }
        u.send(this, "draw", &[])?;
        u.set(this, "_invalidHash", u.record(&[]))?;
        u.set(this, "_invalid", Flag(false))?;
        Ok(Undefined)
    }

    fn is_invalid(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let invalid_types = u.list(args.get(0..).unwrap_or_default());

        if !(u.truth(u.get(this, "_invalid")?)) {
            return Ok(Flag(false));
        }
        let l = Number(f64::from(u.int(u.get(invalid_types, "length")?) as u32));
        if u.equals(l, Number(0.0)) {
            return Ok(Flag(u.truth(u.get(this, "_invalid")?)));
        }
        if u.truth(u.at(u.get(this, "_invalidHash")?, u.text("all"))?) {
            return Ok(Flag(true));
        }
        let mut i = Number(0.0);
        while u.compare(i, l, Comparison::Less) {
            u.iteration()?;
            if u.truth(u.at(u.get(this, "_invalidHash")?, u.at(invalid_types, i)?)?) {
                return Ok(Flag(true));
            }
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        Ok(Flag(false))
    }

    fn invalidate_size(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "invalidate", &[u.text("size")])?;
        Ok(Undefined)
    }

    fn invalidate_data(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "invalidate", &[u.text("data")])?;
        Ok(Undefined)
    }

    fn invalidate_state(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "invalidate", &[u.text("state")])?;
        Ok(Undefined)
    }

    fn handle_stage_change(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);
        if u.equals(
            u.get(event, "type")?,
            u.get(u.class("Event")?, "ADDED_TO_STAGE")?,
        ) {
            u.send(
                this,
                "removeEventListener",
                &[
                    u.get(u.class("Event")?, "ADDED_TO_STAGE")?,
                    u.get(this, "handleStageChange")?,
                    Flag(false),
                ],
            )?;
            u.send(
                this,
                "addEventListener",
                &[
                    u.get(u.class("Event")?, "RENDER")?,
                    u.get(this, "validateNow")?,
                    Flag(false),
                    Number(0.0),
                    Flag(true),
                ],
            )?;
            if !u.get(this, "stage")?.missing() {
                u.send(u.get(this, "stage")?, "invalidate", &[])?;
            }
        }
        Ok(Undefined)
    }

    fn handle_enter_frame_validation(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.send(this, "validateNow", &[])?;
        Ok(Undefined)
    }

    fn get_invalid(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        let mut n: Value;
        let inv = u.list(&[]);
        let check = u.list(&[
            u.text("all"),
            u.text("data"),
            u.text("renderers"),
            u.text("size"),
            u.text("state"),
        ]);
        let mut i = Number(0.0);
        while u.compare(i, u.get(check, "length")?, Comparison::Less) {
            u.iteration()?;
            u.send(
                inv,
                "push",
                &[u.add(&[
                    u.text("* "),
                    u.at(check, i)?,
                    u.text(": "),
                    Flag(u.equals(
                        u.at(u.get(this, "_invalidHash")?, u.at(check, i)?)?,
                        Flag(true),
                    )),
                ])],
            )?;
            i = Number(f64::from(u.int(Number((u.number(i)) + 1.0)) as u32));
        }
        {
            let iteration_values = u.get(this, "_invalidHash")?;
            for key_of in u.keys(iteration_values)? {
                u.iteration()?;
                n = u.coerce(key_of, Kind::String);
                if u.truth(u.send(check, "indexOf", &[n])?) {
                    continue;
                }
                u.send(inv, "push", &[u.add(&[u.text("* "), n, u.text(": true")])])?;
            }
        }
        Ok(u.coerce(
            u.add(&[
                u.text("Invalid "),
                this,
                u.text(": \x0a"),
                u.send(inv, "join", &[u.text("\x0a")])?,
            ]),
            Kind::String,
        ))
    }

    fn dispatch_event_and_sound(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
        let event = Value::arg(args, 0);

        let ok = Flag(u.truth(u.base_send(this, "MovieClip", "dispatchEvent", &[event])?));
        Ok(Flag(u.truth(ok)))
    }

    fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
        u.set(this, "_width", Number(0.0))?;
        u.set(this, "_height", Number(0.0))?;
        u.set(this, "_originalWidth", Number(0.0))?;
        u.set(this, "_originalHeight", Number(0.0))?;
        u.set(this, "_focusable", Flag(true))?;
        u.set(this, "_focused", Number(0.0))?;
        u.set(this, "_mouseWheelEnabled", Flag(true))?;
        u.send(this, "preInitialize", &[])?;
        u.base_init(this, "MovieClip", &[])?;
        u.set(this, "_invalidHash", u.record(&[]))?;
        u.send(this, "initialize", &[])?;
        u.send(
            this,
            "addEventListener",
            &[
                u.get(u.class("Event")?, "ADDED_TO_STAGE")?,
                u.get(this, "addedToStage")?,
                Flag(false),
                Number(0.0),
                Flag(true),
            ],
        )?;
        Ok(Undefined)
    }
}
